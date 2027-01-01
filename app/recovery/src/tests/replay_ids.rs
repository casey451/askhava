//! Tests the replay against the texting stand-in and a fake list of Stripe charges.
//!
//! A text sent before the restore is found by its contents and marked sent, never sent again. A
//! text that fits two rows is listed for the owner. An unreachable Stripe is waited for. Fake data
//! only.
//! Test design: TD-OPS-04.
//! Requirements: OPS-015, OPS-016, OPS-017.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, IdempotencyKey, SmsAdapter, SmsSentLog, TwilioConfig, TwilioSms, twilio_clients,
};
use laftly_core::api::Settings;
use laftly_messaging::api::{
    LaunchChannel, Line, Lines, NewText, Relation, SendingNumber, enqueue,
};
use laftly_payments::api::{ChargePage, Rebuilt, StripeCharge};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::api::{CHARGE_MARGIN, ChargeSource, ItemKind, ReplayItem, ReplaySources, Retry, replay};
use crate::models::RecoveryError;
use crate::replay::tally;

const FROM: &str = "+15005550006";
/// The stand-in's other sending number, not in [`lines`].
const OTHER_FROM: &str = "+12025550199";
const HER: &str = "+15005550142";
const HIM: &str = "+15005550177";
const QUICK: Retry = Retry {
    tries: 3,
    wait: Duration::from_millis(5),
};

/// The stand-in server on a port it picked itself, killed on drop.
struct StandIn(Child, String);

impl Drop for StandIn {
    fn drop(&mut self) {
        let _killed = self.0.kill();
        let _reaped = self.0.wait();
    }
}

fn stand_in() -> StandIn {
    let mut child = Command::new("python3")
        .args(["-m", "stand_ins.server", "--port", "0"])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3 stand-in");
    let mut line = String::new();
    BufReader::new(child.stdout.take().expect("stdout"))
        .read_line(&mut line)
        .expect("listening line");
    let base = line.trim_end().strip_prefix("stand-ins listening on ");
    let base = base.expect("listening").to_owned();
    StandIn(child, base)
}

fn sms(base: &str) -> TwilioSms {
    let api = format!("{base}/twilio");
    let pool: Vec<String> = (0..10).map(|i| format!("+1500555{:04}", 100 + i)).collect();
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "ci"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_NUMBERS", &pool.join(",")),
        ("LAFTLY_TWILIO_BASE_URL", &api),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", &api),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let config = TwilioConfig::from_settings(&settings, pairs).expect("config");
    twilio_clients(&config).expect("clients").0
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-for-tests".to_owned())
}

fn vault() -> Vault {
    let key = |k: &str| SecretString::from(format!("1:{k}"));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    let (a, b) = ("UVFR".repeat(10) + "UVE=", "YWFh".repeat(10) + "YWE=");
    Vault::new(&key(&a), &key(&b), &url).expect("vault")
}

fn lines() -> Lines {
    let line = |n: Option<&str>| {
        Line::at_launch(
            LaunchChannel::Sms,
            n.and_then(|n| SendingNumber::parse(n).ok()),
        )
    };
    Lines {
        homeowner: line(Some(FROM)),
        business: line(None),
    }
}

/// A homeowner with `phone`, stored in the vault.
async fn contact(pool: &PgPool, phone: &str) -> Uuid {
    let new = NewContact {
        name: Some(SecretString::from("Fake Homeowner".to_owned())),
        phone: Some(SecretString::from(phone.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let mut db = pool.acquire().await.expect("connection");
    store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact")
}

/// One queued text to `who`, as the restored outbox holds it.
async fn queued(pool: &PgPool, (who, body): (Uuid, &str), n: u128) -> Uuid {
    let text = NewText {
        template_id: "first_quote",
        subject: &[Uuid::from_u128(n)],
        recipient: who,
        relation: Relation::OpenRequest,
        body,
    };
    let mut db = pool.acquire().await.expect("connection");
    enqueue(&mut db, &secret(), &text).await.expect("queued").0
}

/// Stripe's list: unreachable for the first `fails` calls, then `pages` one after another, each
/// page's cursor its last charge's ID; the `since` asked for is kept.
struct FakeStripe {
    calls: AtomicU32,
    fails: u32,
    pages: Vec<Vec<StripeCharge>>,
    since: Mutex<Option<Timestamp>>,
}

fn fake_stripe(fails: u32, pages: Vec<Vec<StripeCharge>>) -> FakeStripe {
    FakeStripe {
        calls: AtomicU32::new(0),
        fails,
        pages,
        since: Mutex::new(None),
    }
}

impl ChargeSource for FakeStripe {
    async fn list_page(
        &self,
        since: Timestamp,
        after: Option<&str>,
        _: usize,
    ) -> Result<ChargePage, AdapterError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) < self.fails {
            return Err(AdapterError::NotSent);
        }
        *self.since.lock().expect("since") = Some(since);
        let last = |p: &Vec<StripeCharge>| p.last().map(|c| c.id.clone());
        let at = match after {
            None => 0,
            Some(id) => {
                1 + self
                    .pages
                    .iter()
                    .position(|p| last(p).as_deref() == Some(id))
                    .expect("cursor")
            }
        };
        let charges = self.pages.get(at).cloned().unwrap_or_default();
        let next = (at + 1 < self.pages.len())
            .then(|| last(&self.pages[at]))
            .flatten();
        Ok(ChargePage { charges, next })
    }
}

/// Stripe's record of a charge for fake pick 9, refunded by `refunded` cents.
fn charge(id: &str, refunded: i64) -> StripeCharge {
    StripeCharge {
        id: id.to_owned(),
        payment_intent: "pi_fake1".to_owned(),
        pick: Some(Uuid::from_u128(9)),
        amount_cents: 7500,
        refunded_cents: refunded,
        dispute: None,
        balance_transaction: String::new(),
        fee_cents: 0,
    }
}

/// The restored backup's time.
fn restored() -> Timestamp {
    Timestamp::now() - SignedDuration::from_hours(1)
}

async fn run(
    pool: &PgPool,
    (sms, stripe): (&TwilioSms, &FakeStripe),
) -> Result<crate::api::ReplayReport, RecoveryError> {
    run_on(pool, (sms, stripe), lines()).await
}

async fn run_on(
    pool: &PgPool,
    (sms, stripe): (&TwilioSms, &FakeStripe),
    lines: Lines,
) -> Result<crate::api::ReplayReport, RecoveryError> {
    let vault = vault();
    let from = ReplaySources {
        sms,
        stripe,
        vault: &vault,
        lines: &lines,
        charges_since: restored(),
        retry: QUICK,
    };
    let mut db = pool.acquire().await.expect("connection");
    replay(&mut db, &from, Timestamp::now()).await
}

/// TD-OPS-04 (OPS-017, D-2764, D-3155): a text Twilio sent whose outbox row the restore lost as
/// `queued` is found without any key filter and marked sent, never resent; a second run changes
/// nothing; a row Twilio has no text for is left to the sender.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_04_a_text_sent_before_the_restore_is_found_and_not_resent(pool: PgPool) {
    let server = stand_in();
    let sms = sms(&server.1);
    let (her, him) = (contact(&pool, HER).await, contact(&pool, HIM).await);
    queued(&pool, (her, "Fake quote one"), 1).await;
    queued(&pool, (him, "Fake quote two"), 2).await;
    let key = IdempotencyKey::derive(&secret(), "sms.send", &["fake-row-1"]);
    let sent = sms.send_text(&key, HER, FROM, "Fake quote one").await;
    sent.expect("sent before the restore");
    let stripe = fake_stripe(0, Vec::new());
    let first = run(&pool, (&sms, &stripe)).await.expect("replay");
    assert_eq!((first.texts_marked, first.texts_unsent), (1, 1));
    assert!(first.items.is_empty());
    let again = run(&pool, (&sms, &stripe)).await.expect("second replay");
    assert_eq!((again.texts_marked, again.texts_unsent), (0, 1));
    assert_ne!(first.run, again.run);
    let day = SignedDuration::from_hours(24);
    let window = (Timestamp::now() - day, Timestamp::now() + day);
    let log = sms.list_sent(None, window).await.expect("sent log");
    assert_eq!(log.len(), 1, "nothing was sent twice");
}

/// TD-OPS-04 (OPS-017, D-2764): one listed text that fits two outbox rows is listed for the owner
/// for both and resends neither.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_04_an_ambiguous_match_is_listed_for_casey_and_not_resent(pool: PgPool) {
    let server = stand_in();
    let sms = sms(&server.1);
    let body = "Fake same body";
    let her = contact(&pool, HER).await;
    let a = queued(&pool, (her, body), 3).await;
    let key = IdempotencyKey::derive(&secret(), "sms.send", &["fake-row-3"]);
    sms.send_text(&key, HER, FROM, body).await.expect("sent");
    let b = queued(&pool, (her, body), 4).await;
    let stripe = fake_stripe(0, Vec::new());
    let report = run(&pool, (&sms, &stripe)).await.expect("replay");
    assert_eq!(report.texts_marked, 0);
    for row in [a, b] {
        let it = ReplayItem {
            kind: ItemKind::TextAmbiguous,
            subject: row.to_string(),
        };
        assert!(report.items.contains(&it));
        let again = run(&pool, (&sms, &stripe)).await.expect("repeat replay");
        assert!(again.items.contains(&it));
        let mut conn = pool.acquire().await.expect("fresh sender");
        let destination = laftly_messaging::api::To::Homeowner {
            vault: &vault(),
            relation: Relation::OpenRequest,
        };
        let result =
            laftly_messaging::api::send(&mut conn, (&secret(), &sms), row, (destination, FROM))
                .await
                .expect("direct send");
        assert!(result.is_none());
    }
}

/// TD-OPS-04 (OPS-017, L-2251): the whole account's sent log is asked for, so a text that went out
/// from a number no longer set is listed for the owner, not left to be sent again; with no number set
/// every row is listed for him and Twilio is not asked.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_04_a_changed_or_unset_number_never_calls_a_text_unsent(pool: PgPool) {
    let server = stand_in();
    let sms_client = sms(&server.1);
    let her = contact(&pool, HER).await;
    let row = queued(&pool, (her, "Fake quote one"), 5).await;
    let key = IdempotencyKey::derive(&secret(), "sms.send", &["fake-row-5"]);
    let sent = sms_client
        .send_text(&key, HER, OTHER_FROM, "Fake quote one")
        .await;
    sent.expect("sent from the older number");
    let stripe = fake_stripe(0, Vec::new());
    let checked = [ReplayItem {
        kind: ItemKind::TextAmbiguous,
        subject: row.to_string(),
    }];
    let report = run(&pool, (&sms_client, &stripe)).await.expect("replay");
    assert_eq!((report.texts_marked, report.texts_unsent), (0, 0));
    assert_eq!(report.items, checked);
    let unset = Lines {
        homeowner: Line::at_launch(LaunchChannel::Sms, None),
        business: Line::at_launch(LaunchChannel::Sms, None),
    };
    let unreachable = sms("http://127.0.0.1:1");
    let report = run_on(&pool, (&unreachable, &stripe), unset)
        .await
        .expect("replay");
    assert_eq!((report.texts_marked, report.texts_unsent), (0, 0));
    assert_eq!(report.items, checked);
}

/// TD-OPS-04 (OPS-016, D-3889): Stripe unreachable is waited for and retried; an unmatched and a
/// refunded charge are booked nowhere and flagged in `recovery.replay_item`, which the app role
/// cannot change; Stripe unreachable through every retry fails the run.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_04_stripe_is_retried_and_unmatched_charges_are_flagged(pool: PgPool) {
    let server = stand_in();
    let sms = sms(&server.1);
    let charges = vec![
        charge("ch_fakeunmatched", 0),
        charge("ch_fakerefunded", 7500),
    ];
    let stripe = fake_stripe(2, vec![charges]);
    let report = run(&pool, (&sms, &stripe)).await.expect("replay");
    assert_eq!((report.charges_booked, report.charges_already), (0, 0));
    let flagged = |kind, subject: &str| ReplayItem {
        kind,
        subject: subject.to_owned(),
    };
    assert_eq!(
        report.items,
        [
            flagged(ItemKind::ChargeUnmatched, "ch_fakeunmatched"),
            flagged(ItemKind::ChargeRefunded, "ch_fakerefunded")
        ]
    );
    let mut db = pool.acquire().await.expect("connection");
    sqlx::query!("SET ROLE laftly_app")
        .execute(&mut *db)
        .await
        .expect("role");
    let kinds = sqlx::query_scalar!("SELECT kind FROM recovery.replay_item ORDER BY kind")
        .fetch_all(&mut *db)
        .await
        .expect("items");
    assert_eq!(kinds, ["charge_refunded", "charge_unmatched"]);
    let edit = sqlx::query!("UPDATE recovery.replay_item SET subject = 'ch_other'")
        .execute(&mut *db)
        .await;
    assert!(edit.is_err(), "append-only");
    let down = fake_stripe(u32::MAX, Vec::new());
    let failed = run(&pool, (&sms, &down)).await;
    assert_eq!(failed.err(), Some(RecoveryError::Vendor));
}

/// TD-OPS-04 (OPS-016, D-3753): charges on every page of Stripe's list reach
/// `rebuild_charge`, and the list starts `CHARGE_MARGIN` before the restored backup's time.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_04_every_page_is_replayed_from_before_the_backup(pool: PgPool) {
    let server = stand_in();
    let sms = sms(&server.1);
    let pages = vec![
        vec![charge("ch_FakeT110One", 0)],
        vec![charge("ch_FakeT110Two", 7500)],
    ];
    let stripe = fake_stripe(0, pages);
    let report = run(&pool, (&sms, &stripe)).await.expect("replay");
    let subjects: Vec<&str> = report.items.iter().map(|i| i.subject.as_str()).collect();
    assert_eq!(subjects, ["ch_FakeT110One", "ch_FakeT110Two"]);
    let asked = stripe.since.lock().expect("since").expect("listed");
    let margin = restored().duration_since(asked);
    assert!(margin >= CHARGE_MARGIN && margin < CHARGE_MARGIN + SignedDuration::from_mins(1));
}

/// TD-OPS-04 (OPS-016, D-4292): a lost charge `rebuild_charge` books counts as booked, and the
/// same charge on a second run, `AlreadyBooked`, counts as already held, never as booked again.
#[test]
fn td_ops_04_booked_then_already_booked_are_counted_apart() {
    let mut report = crate::api::ReplayReport::default();
    tally(&mut report, Rebuilt::Booked);
    assert_eq!((report.charges_booked, report.charges_already), (1, 0));
    tally(&mut report, Rebuilt::AlreadyBooked);
    assert_eq!((report.charges_booked, report.charges_already), (1, 1));
    assert!(report.items.is_empty());
}

/// JOB-024. The backup need not contain any outbox row for jobs created after it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn replay_reserves_texted_numbers_even_with_an_empty_outbox(pool: PgPool) {
    let server = stand_in();
    let sms = sms(&server.1);
    let stripe = fake_stripe(0, Vec::new());
    for (id, body) in [
        ("one", "Laftly: Request 1234 is closed."),
        (
            "two",
            "Laftly: Las solicitudes 1235, 1240 y 1492 están cerradas.",
        ),
        ("three", "Laftly: Your code is 987654."),
    ] {
        let key = IdempotencyKey::derive(&secret(), "sms.send", &[id]);
        sms.send_text(&key, HER, FROM, body).await.expect("sent");
    }
    for _ in 0..2 {
        run(&pool, (&sms, &stripe)).await.expect("replay");
    }
    let mut db = pool.acquire().await.expect("connection");
    let id = laftly_jobs::api::create(
        &mut db,
        Timestamp::now(),
        false,
        laftly_ops::api::Actor::System,
    )
    .await
    .expect("next job");
    assert_eq!(
        laftly_jobs::api::job_number(&mut db, id)
            .await
            .expect("job number"),
        1493
    );
}
