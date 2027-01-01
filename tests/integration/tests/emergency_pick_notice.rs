//! L-1477, D-7403 (PICK-037, PICK-044, PICK-019, D-1503, D-1828): the pick notice through the
//! worker's real composition, `worker_registry`'s `picks.pick_made` and `messaging.business_notice`
//! handlers with the server's own send-time checks, not a fake `accept_by`. An EMERGENCY pick's
//! first email goes at the send with "Accept by" 60 clock minutes on; a normal pick's goes with its
//! business-hour end; a pick that moved on gets nothing and the task is done; a failed read of the
//! pick fails the task so the queue tries again, never drops the notice. Every name, number,
//! mailbox and ID is fake. The layer table lets a test crate depend on modules but not on
//! `laftly-server` (D-736), and `server`'s own tests may not write other modules' tables, so the
//! composition root is compiled in place here, as `emergency_notices.rs` does (D-2853, D-3096).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{AccountStatus, add_owner, create};
use laftly_core::api::{
    Clock, Lease, MIGRATOR, ManualClock, Outcome, Registry, Settings, WorkerId, claim,
};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{JobStart, Opened, TextIn, begin_job, receive_text};
use laftly_jobs::api::{JobStatus, TIMER_KIND, current, move_to, record_job_facts};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use laftly_messaging::api::BUSINESS_NOTICE_KIND;
use laftly_ops::api::Actor;
use laftly_picks::api::{CONFIRM_ENDS_KIND, ConfirmSettings, PICK_MADE_KIND, PagePick, page_pick};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use laftly_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, parse_quote,
    send_cards, submit_quote,
};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the worker registry is called here")]
mod server;
use server::*;

const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-l1477";
const FAKE_DB: &str = "postgres://fake@127.0.0.1:1/none";
const POSTAL: &str = "PO Box 0000, Lake Havasu City, AZ 86403";
/// 10:00 a.m. Arizona on a Monday: the pick.
const PICKED: &str = "2026-11-02T17:00:00Z";
/// 10:02 a.m. Arizona: the worker sends the notice.
const SENT: &str = "2026-11-02T17:02:00Z";
/// 9:00 p.m. Arizona the same day: a night pick.
const NIGHT: &str = "2026-11-03T04:00:00Z";
const OWNER: Uuid = Uuid::from_u128(0x1477_0e01);

fn ts(s: &str) -> Timestamp {
    s.parse().expect("instant")
}

fn key(byte: u8) -> String {
    format!("1:{}", STANDARD.encode([byte; 32]))
}

/// Dev stand-in settings with the footer's postal line, so the notice sender is registered.
fn pairs() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("l1477");
    std::fs::create_dir_all(&dir).expect("storage dir");
    [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        ("LAFTLY_DATABASE_URL", FAKE_DB.into()),
        ("LAFTLY_ID_SECRET", ID_SECRET.into()),
        ("LAFTLY_POSTAL_ADDRESS", POSTAL.into()),
        (
            "LAFTLY_STORAGE_BASE_URL",
            format!("file://{}", dir.display()),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

/// The production worker registry on `clock`.
fn registry(clock: Arc<dyn Clock>) -> Registry {
    let pairs = pairs();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let stream = offdb_stream::OffDbStream::from_settings(&settings, pairs.clone(), clock);
    let parts = (None, ConfirmSettings::default());
    worker_registry(&settings, stream.expect("stream"), parts, pairs).expect("registry")
}

/// Claims the one queued task, which must be of `kind` (`run_pick_notice` queues the notice at
/// system time, so the claim looks up to then), and runs it on the worker's `clock`.
async fn run_one(pool: &PgPool, registry: &Registry, clock: &ManualClock, kind: &str) -> Outcome {
    let owner = WorkerId::new(pool).await.expect("worker");
    let by = Timestamp::now().max(clock.now());
    let lease = SignedDuration::from_secs(60);
    let mut tasks = claim(pool, owner, by, lease, 5).await.expect("claim");
    assert_eq!(tasks.len(), 1, "one task due");
    let task = tasks.remove(0);
    assert_eq!(task.kind, kind);
    let ran = registry.run(pool, clock, owner, task, Lease::WORKER).await;
    ran.expect("run")
}

/// Her request with its AC job (an emergency when `emergency`) opened by `begin_job`; the job.
async fn her_job(pool: &PgPool, emergency: bool, at: Timestamp) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let vault = Vault::new(&key(0x41).into(), &key(0x42).into(), &FAKE_DB.into());
    let new = NewContact {
        name: Some(SecretString::from("Sample Homeowner")),
        phone: Some(SecretString::from("+19285550147")),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let contact = store_contact(&mut db, &vault.expect("vault"), &new).await;
    let inbound = Inbound {
        words: "my ac is out",
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact: contact.expect("contact"),
        inbound,
        received_at: at,
    };
    let secret = SecretString::from(ID_SECRET.to_owned());
    let handled = receive_text(&mut db, &secret, &text, IntakeSettings::default()).await;
    let start = JobStart {
        conversation: handled.expect("request").conversation.expect("open"),
        words: "my ac is out",
        emergency,
        trade: "hvac",
        at,
    };
    let Ok(Opened::Created(job)) = begin_job(&mut db, &start).await else {
        panic!("a new job");
    };
    job
}

/// The job as matching reads it: AC repair in Lake Havasu City.
fn card() -> CardJob {
    let candidate = Job {
        category: "hvac_repair".to_owned(),
        job_type: "AC not cooling".to_owned(),
        license: LicenseKind::Roc,
        handyman_allowed: false,
        listed: true,
    };
    let town = OfferTown {
        code: "lake_havasu_city".to_owned(),
        state: "AZ".to_owned(),
    };
    CardJob {
        towns: vec![town],
        candidates: vec![candidate],
        text: String::new(),
    }
}

/// An active, verified R-39 business serving the town that ticked the job type.
fn shop(business: Uuid) -> CardBusiness {
    CardBusiness {
        id: business,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    }
}

/// A $325 firm quote.
fn quote() -> laftly_quotes::api::Quote {
    let form = QuoteForm {
        price: Price::Firm(32_500),
        notes: "Parts and labor included.".to_owned(),
        original: "325 parts and labor included".to_owned(),
        ai_read: false,
        earliest_visit: None,
    };
    let rules = QuoteRules {
        format: Format::Firm,
        construction_type: true,
        license: LicenseKind::Roc,
        handyman: false,
        certified: false,
    };
    parse_quote(form, &rules).expect("quote")
}

/// `job` opened, carded to `business` and quoted by it at `at`.
async fn quoted(pool: &PgPool, (business, job): (Uuid, Uuid), at: Timestamp) {
    let mut db = pool.acquire().await.expect("db");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let types = ["AC not cooling".to_owned()];
    record_job_facts(&mut db, job, "hvac_repair", &types)
        .await
        .expect("facts");
    let open = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(&mut db, job, open, at, Actor::System).await;
    assert!(moved.expect("open").applied().is_some());
    let map = ClassMap::shipped().expect("map");
    send_cards(&mut db, map, job, &card(), &[shop(business)], at)
        .await
        .expect("cards");
    submit_quote(&mut db, (job, business), &quote(), at)
        .await
        .expect("quoted");
    sent_card(&mut db, job, at).await;
}

/// `job`'s card as intake stores it, marked sent at `at`: the town and category the pick email
/// names (PICK-037).
async fn sent_card(db: &mut sqlx::PgConnection, job: Uuid, at: Timestamp) {
    let text = format!("Fake AC card for {job}");
    sqlx::query(
        "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place, \
         photo_ids, category, candidates, emergency, recorded_at, sent_at) VALUES ($1, $2, $3, \
         $4, 'Lake Havasu City', 'house', '{}', 'hvac_repair', '{}', false, $5::timestamptz, $5::timestamptz)",
    )
    .bind(Uuid::new_v4())
    .bind(job)
    .bind(laftly_quotes::api::card_digest(&text))
    .bind(&text)
    .bind(at.to_string())
    .execute(db)
    .await
    .expect("sent card");
}

/// A business whose owner reads mailbox [`OWNER`] quotes her job (an emergency when `emergency`),
/// which is picked on the page at `at`; the queue keeps only the tasks of the kinds in `keep`. The
/// job and the pick.
async fn made(pool: &PgPool, emergency: bool, at: Timestamp, keep: &[&str]) -> (Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let business = create(&mut db, false, at).await.expect("business");
    add_owner(&mut db, business, OWNER, at)
        .await
        .expect("owner");
    drop(db);
    let job = her_job(pool, emergency, at).await;
    quoted(pool, (business, job), at).await;
    let mut tx = pool.begin().await.expect("tx");
    let pick = page_pick(&mut tx, (job, false), 1, Actor::System, at).await;
    let Ok(PagePick::Picked(pick)) = pick else {
        panic!("a page pick");
    };
    sqlx::query("DELETE FROM core.task WHERE kind <> ALL($1)")
        .bind(keep)
        .execute(&mut *tx)
        .await
        .expect("only the kept kinds left");
    tx.commit().await.expect("commit");
    (job, pick)
}

/// [`made`] at [`PICKED`]; the worker then runs `picks.pick_made`, which queues the pick notice.
/// The pick.
async fn picked(pool: &PgPool, registry: &Registry, clock: &ManualClock, emergency: bool) -> Uuid {
    let (_, pick) = made(pool, emergency, ts(PICKED), &[PICK_MADE_KIND]).await;
    let made = run_one(pool, registry, clock, PICK_MADE_KIND).await;
    assert!(matches!(made, Outcome::Done));
    pick
}

/// The subjects of the pick emails stored for [`OWNER`].
async fn pick_emails(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT subject FROM messaging.email_outbox WHERE recipient_id = $1 \
         AND template_id LIKE 'pick_notice%' ORDER BY queued_at",
    )
    .bind(OWNER)
    .fetch_all(pool)
    .await
    .expect("outbox")
}

/// The pick notice for a pick picked at 10:00 a.m. (an emergency when `emergency`), sent by the
/// real composition at 10:02 a.m.: the task's outcome and the owner's stored subjects.
async fn sent_notice(pool: &PgPool, emergency: bool) -> (Outcome, Vec<String>) {
    let clock = Arc::new(ManualClock::new(ts(PICKED)));
    let registry = registry(Arc::clone(&clock) as Arc<dyn Clock>);
    picked(pool, &registry, &clock, emergency).await;
    clock.set(ts(SENT));
    let ran = run_one(pool, &registry, &clock, BUSINESS_NOTICE_KIND).await;
    (ran, pick_emails(pool).await)
}

/// L-1477 (PICK-044, PICK-037, TD-PICK-26): an EMERGENCY pick's first email goes at the send, with
/// the EMERGENCY subject and "Accept by" 60 clock minutes after it (11:02 a.m.); on main the real
/// composition turned `notice_sent`'s "no business-hour window" into "moved on" and sent nothing.
/// L-3350, D-7580: the enforced end, the Confirm-end task's and `jobs`' timer's, is that 11:02.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l1477_an_emergency_pick_email_goes_at_the_send(pool: PgPool) {
    let (ran, subjects) = sent_notice(&pool, true).await;
    assert!(matches!(ran, Outcome::Done), "{ran:?}");
    assert_eq!(
        subjects.len(),
        1,
        "the first EMERGENCY pick email: {subjects:?}"
    );
    assert!(subjects[0].contains("EMERGENCY"), "{}", subjects[0]);
    assert!(
        subjects[0].contains("Accept by 11:02 a.m. Arizona time"),
        "{}",
        subjects[0]
    );
    let shown = [ts("2026-11-02T18:02:00Z")];
    assert_eq!(open_tasks(&pool, CONFIRM_ENDS_KIND).await, shown);
    assert_eq!(open_tasks(&pool, TIMER_KIND).await, shown);
}

/// Control (PICK-019, D-1503): a normal pick's email goes at the send with its 4 business hours'
/// end, 2:02 p.m., through the same composition.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l1477_a_normal_pick_email_keeps_its_business_hour_end(pool: PgPool) {
    let (ran, subjects) = sent_notice(&pool, false).await;
    assert!(matches!(ran, Outcome::Done), "{ran:?}");
    assert_eq!(subjects.len(), 1, "{subjects:?}");
    assert!(!subjects[0].contains("EMERGENCY"), "{}", subjects[0]);
    assert!(
        subjects[0].contains("Accept by 2:02 p.m. Arizona time"),
        "{}",
        subjects[0]
    );
}

/// D-1503, PICK-035: the pick notice of a pick that no longer waits at the send (an emergency
/// when `emergency`): no email, and the task is done, since there is nothing to try again.
async fn moved_on(pool: &PgPool, emergency: bool) {
    let clock = Arc::new(ManualClock::new(ts(PICKED)));
    let registry = registry(Arc::clone(&clock) as Arc<dyn Clock>);
    let pick = picked(pool, &registry, &clock, emergency).await;
    sqlx::query("UPDATE picks.pick SET status = 'expired', ended_at = picked_at WHERE id = $1")
        .bind(pick)
        .execute(pool)
        .await
        .expect("ended before the send");
    clock.set(ts(SENT));
    let ran = run_one(pool, &registry, &clock, BUSINESS_NOTICE_KIND).await;
    assert!(matches!(ran, Outcome::Done), "{ran:?}");
    assert!(pick_emails(pool).await.is_empty());
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l1477_an_emergency_pick_that_moved_on_gets_nothing(pool: PgPool) {
    moved_on(&pool, true).await;
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l1477_a_normal_pick_that_moved_on_gets_nothing(pool: PgPool) {
    moved_on(&pool, false).await;
}

/// L-1477: when the pick cannot be read at the send (an emergency when `emergency`), the notice
/// task fails and stays queued for the queue to try again, with no email; on main the failure was
/// taken for "moved on" and the notice dropped for good.
async fn failed_read(pool: &PgPool, emergency: bool) {
    let clock = Arc::new(ManualClock::new(ts(PICKED)));
    let registry = registry(Arc::clone(&clock) as Arc<dyn Clock>);
    picked(pool, &registry, &clock, emergency).await;
    sqlx::query("ALTER TABLE picks.pick RENAME TO pick_unreadable")
        .execute(pool)
        .await
        .expect("the pick table cannot be read");
    clock.set(ts(SENT));
    let ran = run_one(pool, &registry, &clock, BUSINESS_NOTICE_KIND).await;
    assert!(matches!(ran, Outcome::Retry(_)), "{ran:?}");
    let left = "SELECT count(*) FROM core.task WHERE kind = $1 AND done_at IS NULL \
                AND dead_at IS NULL";
    let open: i64 = sqlx::query_scalar(left)
        .bind(BUSINESS_NOTICE_KIND)
        .fetch_one(pool)
        .await
        .expect("queue");
    assert_eq!(open, 1, "kept to try again");
    assert!(pick_emails(pool).await.is_empty());
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l1477_a_failed_read_retries_an_emergency_notice(pool: PgPool) {
    failed_read(&pool, true).await;
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l1477_a_failed_read_retries_a_normal_notice(pool: PgPool) {
    failed_read(&pool, false).await;
}

/// The run times of the open tasks of `kind`, soonest first.
async fn open_tasks(pool: &PgPool, kind: &str) -> Vec<Timestamp> {
    let rows: Vec<jiff_sqlx::Timestamp> = sqlx::query_scalar(
        "SELECT run_at FROM core.task WHERE kind = $1 AND done_at IS NULL ORDER BY run_at",
    )
    .bind(kind)
    .fetch_all(pool)
    .await
    .expect("queue");
    rows.into_iter().map(|t| t.to_jiff()).collect()
}

/// Sets the clock to `at` and runs every task due then, as the worker would, until none is.
async fn run_due(pool: &PgPool, registry: &Registry, clock: &ManualClock, at: &str) {
    clock.set(ts(at));
    let owner = WorkerId::new(pool).await.expect("worker");
    let lease = SignedDuration::from_secs(60);
    loop {
        let tasks = claim(pool, owner, clock.now(), lease, 50).await;
        let tasks = tasks.expect("claim");
        if tasks.is_empty() {
            return;
        }
        for task in tasks {
            let run = registry.run(pool, clock, owner, task, Lease::WORKER).await;
            run.expect("run");
        }
    }
}

/// `job`'s status and `pick`'s.
async fn statuses(pool: &PgPool, (job, pick): (Uuid, Uuid)) -> (&'static str, String) {
    let mut db = pool.acquire().await.expect("db");
    let status = current(&mut db, job).await.expect("job").status.code();
    let pick = sqlx::query_scalar("SELECT status FROM picks.pick WHERE id = $1")
        .bind(pick)
        .fetch_one(&mut *db)
        .await
        .expect("pick");
    (status, pick)
}

/// Turns on after-hours emergencies and the owner's "Emergency emails at any hour" (BIZ-007,
/// BIZ-037) at the one business.
async fn ticked(pool: &PgPool) {
    let on = "WITH b AS (UPDATE businesses.business SET after_hours = true) \
              INSERT INTO businesses.emergency_switch (member_id, business_id, switch_on) \
              SELECT id, business_id, true FROM businesses.team_member WHERE is_owner";
    let done = sqlx::query(on).execute(pool).await.expect("switch");
    assert_eq!(done.rows_affected(), 1);
}

/// An emergency picked at `picked` of a business that ticked after-hours when `night`, with its
/// tasks first run at `run`: the worker, its clock, the job and pick.
async fn noticed(
    pool: &PgPool,
    night: bool,
    (picked, run): (&str, &str),
) -> (Registry, Arc<ManualClock>, (Uuid, Uuid)) {
    let clock = Arc::new(ManualClock::new(ts(picked)));
    let registry = registry(Arc::clone(&clock) as Arc<dyn Clock>);
    let ids = made(pool, true, ts(picked), &[PICK_MADE_KIND, TIMER_KIND]).await;
    if night {
        ticked(pool).await;
    }
    run_due(pool, &registry, &clock, run).await;
    notice_due(pool, run).await;
    run_due(pool, &registry, &clock, run).await;
    (registry, clock, ids)
}

/// `run_pick_notice` queues the notice at system time; here the worker's clock, `at`, is that time.
async fn notice_due(pool: &PgPool, at: &str) {
    sqlx::query("UPDATE core.task SET run_at = $1::timestamptz WHERE kind = $2")
        .bind(at)
        .bind(BUSINESS_NOTICE_KIND)
        .execute(pool)
        .await
        .expect("due now");
}

/// An emergency picked at 9 p.m. ([`NIGHT`]) of a business that ticked after-hours when `night`,
/// with its first notice run then (held to 8 a.m. unless `night`): the worker, its clock, the job
/// and pick.
async fn picked_at_night(pool: &PgPool, night: bool) -> (Registry, Arc<ManualClock>, (Uuid, Uuid)) {
    let (registry, clock, ids) = noticed(pool, night, (NIGHT, NIGHT)).await;
    let held = open_tasks(pool, BUSINESS_NOTICE_KIND).await;
    let morning = [ts("2026-11-03T15:00:00Z")];
    assert_eq!(held, if night { &[][..] } else { &morning[..] });
    (registry, clock, ids)
}

/// L-3350 (PICK-044, BIZ-007, D-7580): a business that ticked after-hours emergencies keeps 60
/// clock minutes from a 9 p.m. pick, so the job is back in Quotes ready at 10 p.m., not 9 a.m.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l3350_a_ticked_business_does_not_hold_a_night_pick_until_morning(pool: PgPool) {
    let (registry, clock, ids) = picked_at_night(&pool, true).await;
    run_due(&pool, &registry, &clock, "2026-11-03T04:59:59Z").await;
    let waits = ("awaiting_confirm", "awaiting_confirm".to_owned());
    assert_eq!(statuses(&pool, ids).await, waits, "until 10 p.m.");
    run_due(&pool, &registry, &clock, "2026-11-03T05:00:00Z").await;
    assert_eq!(statuses(&pool, ids).await.0, "quotes_ready");
}

/// L-3350, L-3353, L-3356 (PICK-044, QH-005, D-7580): an emergency picked at 9 p.m. of a business
/// without after-hours, whose notice is held to 8 a.m., still waits then; the notice, sent by a late worker at 8:05 a.m., says
/// "Accept by 9:05 a.m.", and the pick ends at 9:05 a.m., not before.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l3350_a_9_pm_emergency_pick_waits_for_its_morning_notice(pool: PgPool) {
    let (registry, clock, ids) = picked_at_night(&pool, false).await;
    let waits = ("awaiting_confirm", "awaiting_confirm".to_owned());
    run_due(&pool, &registry, &clock, "2026-11-03T14:59:59Z").await;
    assert_eq!(statuses(&pool, ids).await, waits, "waits all night");
    assert!(pick_emails(&pool).await.is_empty(), "nobody told yet");
    run_due(&pool, &registry, &clock, "2026-11-03T15:05:00Z").await;
    let subjects = pick_emails(&pool).await;
    assert_eq!(subjects.len(), 1, "{subjects:?}");
    let accept_by = "Accept by 9:05 a.m. Arizona time";
    assert!(subjects[0].contains(accept_by), "{}", subjects[0]);
    run_due(&pool, &registry, &clock, "2026-11-03T16:04:59Z").await;
    assert_eq!(statuses(&pool, ids).await, waits, "until 9:05 a.m.");
    run_due(&pool, &registry, &clock, "2026-11-03T16:05:00Z").await;
    let ended = ("quotes_ready", "expired".to_owned());
    assert_eq!(statuses(&pool, ids).await, ended);
}

/// A "Confirm and billing" member's mailbox who never switched night emails on.
const DAY_ONLY: Uuid = Uuid::from_u128(0x1477_0e02);

/// D-2011 (4), PICK-044, QH-004, BIZ-037: a 9 p.m. emergency pick of a business that ticked
/// after-hours emergencies is emailed at once, "Accept by 10 p.m.", to the person switched on and
/// to nobody else; nothing more goes at 8 a.m., and the pick ends at 10 p.m.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d2011_a_ticked_business_is_told_of_a_night_pick_at_once(pool: PgPool) {
    let (registry, clock, ids) = picked_at_night(&pool, true).await;
    let subjects = pick_emails(&pool).await;
    assert_eq!(subjects.len(), 1, "{subjects:?}");
    for words in ["EMERGENCY", "Accept by 10 p.m. Arizona time"] {
        assert!(subjects[0].contains(words), "{}", subjects[0]);
    }
    run_due(&pool, &registry, &clock, "2026-11-03T04:59:59Z").await;
    let waits = ("awaiting_confirm", "awaiting_confirm".to_owned());
    assert_eq!(statuses(&pool, ids).await, waits, "until 10 p.m.");
    run_due(&pool, &registry, &clock, "2026-11-03T05:00:00Z").await;
    let ended = ("quotes_ready", "expired".to_owned());
    assert_eq!(statuses(&pool, ids).await, ended);
    let before = pick_emails(&pool).await.len();
    run_due(&pool, &registry, &clock, "2026-11-03T15:05:00Z").await;
    assert_eq!(pick_emails(&pool).await.len(), before, "nothing at 8 a.m.");
}

/// Who is emailed, at `sent`, an emergency picked at `at` of a business ticked after-hours whose owner is
/// switched on and whose other "Confirm and billing" member, [`DAY_ONLY`], is not.
async fn emailed(pool: &PgPool, (at, sent): (&str, &str)) -> Vec<Uuid> {
    let clock = Arc::new(ManualClock::new(ts(sent)));
    let registry = registry(Arc::clone(&clock) as Arc<dyn Clock>);
    made(pool, true, ts(at), &[PICK_MADE_KIND]).await;
    ticked(pool).await;
    sqlx::query(
        "INSERT INTO businesses.team_member (business_id, mailbox_id, is_owner, \
         cards_and_quotes, confirm_and_billing, added_at) \
         SELECT id, $1, false, false, true, now() FROM businesses.business",
    )
    .bind(DAY_ONLY)
    .execute(pool)
    .await
    .expect("member");
    for kind in [PICK_MADE_KIND, BUSINESS_NOTICE_KIND] {
        let ran = run_one(pool, &registry, &clock, kind).await;
        assert!(matches!(ran, Outcome::Done), "{kind}");
    }
    sqlx::query_scalar(
        "SELECT recipient_id FROM messaging.email_outbox \
         WHERE template_id LIKE 'pick_notice%' ORDER BY recipient_id",
    )
    .fetch_all(pool)
    .await
    .expect("outbox")
}

/// QH-004, BIZ-037: at night the email goes only to the people switched on.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d2011_a_member_not_switched_on_is_not_emailed_at_night(pool: PgPool) {
    assert_eq!(emailed(&pool, (NIGHT, NIGHT)).await, [OWNER]);
}

/// BIZ-037, PICK-037: by day the same business's notice goes to everyone who can confirm.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d2011_by_day_everyone_who_can_confirm_is_emailed(pool: PgPool) {
    assert_eq!(emailed(&pool, (PICKED, PICKED)).await, [OWNER, DAY_ONLY]);
}

/// 7:59:30 p.m. Arizona: a day pick whose notice may run after 8 p.m.
const BEFORE_8: &str = "2026-11-03T02:59:30Z";

/// D-7599 (PICK-044, QH-004): a pick made at 7:59:30 p.m. of a business without after-hours, whose
/// notice runs at 8:00:20 p.m., is emailed at once; it waits 60 minutes from that send, with no
/// reminder and nothing more at 8 a.m.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d7599_a_pick_just_before_8_pm_is_told_at_once(pool: PgPool) {
    let sent = "2026-11-03T03:00:20Z";
    let (registry, clock, ids) = noticed(&pool, false, (BEFORE_8, sent)).await;
    let subjects = pick_emails(&pool).await;
    assert_eq!(subjects.len(), 1, "{subjects:?}");
    assert!(subjects[0].contains("EMERGENCY"), "{}", subjects[0]);
    assert!(subjects[0].contains("Accept by 9 p.m."), "{}", subjects[0]);
    assert!(open_tasks(&pool, BUSINESS_NOTICE_KIND).await.is_empty());
    let waits = ("awaiting_confirm", "awaiting_confirm".to_owned());
    run_due(&pool, &registry, &clock, "2026-11-03T04:00:19Z").await;
    assert_eq!(statuses(&pool, ids).await, waits, "until 9:00:20 p.m.");
    run_due(&pool, &registry, &clock, "2026-11-03T04:00:20Z").await;
    let ended = ("quotes_ready", "expired".to_owned());
    assert_eq!(statuses(&pool, ids).await, ended);
    run_due(&pool, &registry, &clock, "2026-11-03T15:05:00Z").await;
    assert_eq!(pick_emails(&pool).await.len(), 1, "nothing at 8 a.m.");
}

/// D-7599: the last second the notice of a 7:59:30 p.m. pick still goes at once, 8:09:30 p.m.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d7599_ten_minutes_after_the_pick_it_still_goes(pool: PgPool) {
    noticed(&pool, false, (BEFORE_8, "2026-11-03T03:09:30Z")).await;
    assert_eq!(pick_emails(&pool).await.len(), 1);
}

/// D-7599: one second later it is held to 8 a.m.; the pick still ends at the time the homeowner was
/// given, 60 minutes from the pick, and its morning copy is dropped.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d7599_past_ten_minutes_it_is_held_and_the_pick_ends_on_time(pool: PgPool) {
    let late = "2026-11-03T03:09:31Z";
    let (registry, clock, ids) = noticed(&pool, false, (BEFORE_8, late)).await;
    let held = open_tasks(&pool, BUSINESS_NOTICE_KIND).await;
    assert_eq!(held, [ts("2026-11-03T15:00:00Z")], "held to 8 a.m.");
    run_due(&pool, &registry, &clock, "2026-11-03T03:59:30Z").await;
    assert_eq!(statuses(&pool, ids).await.0, "quotes_ready");
    run_due(&pool, &registry, &clock, "2026-11-03T15:05:00Z").await;
    assert_eq!(statuses(&pool, ids).await.1, "expired");
    assert!(
        pick_emails(&pool).await.is_empty(),
        "no notice of an ended pick"
    );
    assert!(open_tasks(&pool, BUSINESS_NOTICE_KIND).await.is_empty());
}

/// D-7599: the worker was down from 7:50 to 9:10 p.m.: no email at night, and the pick has ended.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d7599_after_an_outage_nothing_goes_at_night(pool: PgPool) {
    let run = ("2026-11-03T02:50:00Z", "2026-11-03T04:10:00Z");
    let (registry, clock, ids) = noticed(&pool, false, run).await;
    run_due(&pool, &registry, &clock, "2026-11-03T15:05:00Z").await;
    assert!(pick_emails(&pool).await.is_empty());
    let ended = ("quotes_ready", "expired".to_owned());
    assert_eq!(statuses(&pool, ids).await, ended);
    let told: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE payload->>'template' = 'pick_lapsed'",
    )
    .fetch_one(&pool)
    .await
    .expect("her text");
    assert_eq!(told, 1, "the homeowner is told once");
}

/// D-7599, D-7591: at a business that ticked after-hours the same late notice still goes only to the
/// people switched on.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d7599_a_ticked_business_still_emails_only_its_night_people(pool: PgPool) {
    let run = (BEFORE_8, "2026-11-03T03:00:20Z");
    assert_eq!(emailed(&pool, run).await, [OWNER]);
}

/// D-7599, BIZ-007: a business that ticked after-hours but whose tick is suspended counts as not
/// ticked, so its late notice goes to everyone who gets picks.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d7599_a_suspended_tick_is_told_at_once_too(pool: PgPool) {
    let clock = Arc::new(ManualClock::new(ts(BEFORE_8)));
    let registry = registry(Arc::clone(&clock) as Arc<dyn Clock>);
    made(&pool, true, ts(BEFORE_8), &[PICK_MADE_KIND]).await;
    ticked(&pool).await;
    sqlx::query("UPDATE businesses.business SET after_hours_suspended_at = now()")
        .execute(&pool)
        .await
        .expect("suspended");
    let sent = "2026-11-03T03:00:20Z";
    run_due(&pool, &registry, &clock, sent).await;
    notice_due(&pool, sent).await;
    run_due(&pool, &registry, &clock, sent).await;
    assert_eq!(pick_emails(&pool).await.len(), 1);
}

/// L-3149 (PICK-037, D-491): the worker lost the finished `picks.pick_made` task and runs it again
/// after the job's emergency flag turned from `first` to its opposite: still one notice task.
async fn one_notice_after_a_flip(pool: &PgPool, first: bool, old_key: bool) {
    let clock = Arc::new(ManualClock::new(ts(PICKED)));
    let registry = registry(Arc::clone(&clock) as Arc<dyn Clock>);
    let pick = picked(pool, &registry, &clock, first).await;
    if old_key {
        let template = if first {
            "pick_notice_emergency"
        } else {
            "pick_notice"
        };
        sqlx::query("UPDATE core.task SET dedupe_key = $1 WHERE kind = $2")
            .bind(format!("{BUSINESS_NOTICE_KIND}.{template}.{pick}"))
            .bind(BUSINESS_NOTICE_KIND)
            .execute(pool)
            .await
            .expect("queued before the change");
    }
    for sql in [
        "UPDATE jobs.job SET emergency = NOT emergency",
        "UPDATE core.task SET done_at = NULL, lease_owner = NULL, lease_until = NULL \
         WHERE kind = 'picks.pick_made'",
    ] {
        let done = sqlx::query(sql).execute(pool).await.expect("again");
        assert_eq!(done.rows_affected(), 1, "{sql}");
    }
    notice_due(pool, "2099-01-01T00:00:00Z").await;
    let again = run_one(pool, &registry, &clock, PICK_MADE_KIND).await;
    assert!(matches!(again, Outcome::Done));
    assert_eq!(open_tasks(pool, BUSINESS_NOTICE_KIND).await.len(), 1);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l3149_a_rerun_after_the_job_became_an_emergency_queues_one_notice(pool: PgPool) {
    one_notice_after_a_flip(&pool, false, false).await;
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l3149_a_rerun_after_the_flag_was_cleared_queues_one_notice(pool: PgPool) {
    one_notice_after_a_flip(&pool, true, false).await;
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l3149_a_normal_notice_queued_before_the_change_is_not_repeated(pool: PgPool) {
    one_notice_after_a_flip(&pool, false, true).await;
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn l3149_an_emergency_notice_queued_before_the_change_is_not_repeated(pool: PgPool) {
    one_notice_after_a_flip(&pool, true, true).await;
}
