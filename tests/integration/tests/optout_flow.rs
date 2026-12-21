//! The opt-out flow on a fresh database (TD-CON-05, TD-CON-13, TD-CON-20; CON-009, CON-013 to
//! CON-017, CON-030, CON-035).
//!
//! Proves through `messaging::api` alone that a STOP by text lists the number at once with its
//! channel and time and nothing else goes to it, even when the carrier has no block, until the
//! provider's START (`OptOutType=START`); that "yes" and an unmatched "Start." re-subscribe nothing;
//! that two opt-outs at once and an earlier listing never add a second confirmation; that the app queues exactly one bare CON-009 confirmation,
//! only for words the provider did not answer, which goes within 5 minutes and never later; that
//! not even the HELP reply goes (D-5280); that a later message sends nothing and an emergency in it raises a
//! critical alert; that a 21610 refusal blocks the row and is never retried; and that while
//! texting is paused an opt-out is recorded at once and never confirmed by a later text. The
//! provider's own replies are the fake Twilio's (T167). All numbers and data are fake.

use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
use askhava_core::api::Claimed;
use askhava_messaging::api::{
    InboundText, Language, NewText, OutboxError, Outcome, ProviderKeyword, Relation,
    SUPPRESSION_RECOVERY_KIND, To, enqueue, on_inbound_text, render, run_suppression_recovery,
    send, send_checked,
};
use askhava_ops::api::{Actor, Switch, set_switch};
use askhava_privacy::api::{NewContact, Vault, store_contact};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection, PgPool};

const FROM: &str = "+19285550100";
const NOW: i64 = 1_793_000_000;

/// A fake carrier with no block of its own; a configured refusal returns its vendor code.
#[derive(Clone, Default)]
struct FakeCarrier {
    sent: Arc<Mutex<Vec<(String, String)>>>,
    refusal: Option<i64>,
}

impl SmsAdapter for FakeCarrier {
    async fn send_text(
        &self,
        _key: &IdempotencyKey,
        to: &str,
        _from: &str,
        body: &str,
    ) -> Result<SentText, AdapterError> {
        let mut sent = self.sent.lock().expect("lock");
        sent.push((to.to_owned(), body.to_owned()));
        if let Some(code) = self.refusal {
            return Err(AdapterError::Vendor {
                status: 400,
                code: Some(code),
            });
        }
        Ok(SentText {
            sid: format!("SM{:032}", sent.len()),
            status: "queued".to_owned(),
        })
    }
}

impl FakeCarrier {
    fn calls(&self) -> usize {
        self.sent.lock().expect("lock").len()
    }
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-for-tests".to_owned())
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x52), &key(0x62), &url).expect("vault")
}

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(NOW + secs).expect("time")
}

async fn contact(db: &mut PgConnection, vault: &Vault, phone: &str) -> Uuid {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(phone.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    store_contact(db, vault, &new).await.expect("contact")
}

/// One inbound text from `phone` (contact `her`), as the inbox handler would pass it.
fn inbound<'a>(
    her: Uuid,
    phone: &'a str,
    text: &'a str,
    provider: ProviderKeyword,
) -> InboundText<'a> {
    InboundText {
        inbox_id: Uuid::from_u128(0x1b0),
        contact: her,
        relation: Relation::OpenRequest,
        phone,
        text,
        provider,
        emergency: false,
    }
}

async fn on(db: &mut PgConnection, vault: &Vault, msg: &InboundText<'_>, secs: i64) -> Outcome {
    on_inbound_text(db, (&secret(), vault), msg, at(secs))
        .await
        .expect("inbound")
}

/// Queues template `template` for contact `her` about `job`.
async fn queue(db: &mut PgConnection, her: Uuid, template: &str, job: u128) -> Uuid {
    let new = NewText {
        template_id: template,
        subject: &[Uuid::from_u128(job)],
        recipient: her,
        relation: Relation::OpenRequest,
        body: "Ask Hava: fake body",
    };
    enqueue(db, &secret(), &new).await.expect("queued").0
}

async fn try_send(
    db: &mut PgConnection,
    (carrier, vault): (&FakeCarrier, &Vault),
    id: Uuid,
    secs: i64,
) -> Result<Option<SentText>, OutboxError> {
    let to = To::Homeowner {
        vault,
        relation: Relation::OpenRequest,
    };
    send_checked(db, (&secret(), carrier, vault), id, (to, FROM), at(secs)).await
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

/// TD-CON-20, CON-035, CON-013, CON-015, CON-030: STOP by text lists the number at once with its
/// channel and time; nothing goes to it, though the carrier has no block; "yes" re-subscribes
/// nothing; START does, and texts go again.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_20_stop_lists_the_number_and_nothing_goes_until_start(pool: PgPool) {
    let (vault, carrier) = (vault(), FakeCarrier::default());
    let mut db = pool.acquire().await.expect("connection");
    let phone = "+19285550142";
    let her = contact(&mut db, &vault, phone).await;
    let stop = inbound(her, phone, "STOP", ProviderKeyword::OptOut);
    let none = Outcome::OptedOut {
        confirmation: None,
        email: false,
        alert: None,
    };
    assert_eq!(
        on(&mut db, &vault, &stop, 0).await,
        none,
        "the provider confirmed it"
    );
    let (channel, detected, effective): (String, String, i64) = sqlx::query_as(
        "SELECT channel, detected, extract(epoch FROM effective_at)::bigint FROM messaging.optout_event",
    )
    .fetch_one(&pool)
    .await
    .expect("event");
    assert_eq!(
        (channel.as_str(), detected.as_str(), effective),
        ("text", "word:stop", NOW)
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.outbox").await,
        0
    );
    let quote = queue(&mut db, her, "first_quote", 1).await;
    let refused = try_send(&mut db, (&carrier, &vault), quote, 10).await;
    assert_eq!(refused.err(), Some(OutboxError::Suppressed));
    let yes = inbound(her, phone, "yes", ProviderKeyword::None);
    assert_eq!(
        on(&mut db, &vault, &yes, 20).await,
        Outcome::Suppressed { alert: None }
    );
    let refused = try_send(&mut db, (&carrier, &vault), quote, 30).await;
    assert_eq!(refused.err(), Some(OutboxError::Suppressed));
    assert_eq!(carrier.calls(), 0, "nothing reached the carrier");
    let start = inbound(her, phone, "START", ProviderKeyword::Start);
    assert_eq!(on(&mut db, &vault, &start, 40).await, Outcome::Resubscribed);
    assert!(
        try_send(&mut db, (&carrier, &vault), quote, 50)
            .await
            .expect("sent")
            .is_some()
    );
    let events = "SELECT count(*) FROM messaging.optout_event WHERE action = 'start'";
    assert_eq!(count(&pool, events).await, 1);
}

/// TD-CON-05, CON-009, CON-013, CON-016, CON-017: a word the provider does not answer gets
/// exactly one bare CON-009 confirmation from the app within 5 minutes; afterwards nothing goes,
/// not even the HELP reply (D-5280); a later message sends nothing and an emergency in it raises a
/// critical alert.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_one_confirmation_then_nothing_until_start(pool: PgPool) {
    let (vault, carrier) = (vault(), FakeCarrier::default());
    let mut db = pool.acquire().await.expect("connection");
    let phone = "+19285550143";
    let her = contact(&mut db, &vault, phone).await;
    let opt_out = inbound(her, phone, "Opt out", ProviderKeyword::None);
    let Outcome::OptedOut {
        confirmation: Some(confirmation),
        email: false,
        alert: None,
    } = on(&mut db, &vault, &opt_out, 0).await
    else {
        panic!("the app confirms a word the provider does not answer");
    };
    let again = inbound(her, phone, "STOP", ProviderKeyword::OptOut);
    on(&mut db, &vault, &again, 30).await;
    let once = try_send(&mut db, (&carrier, &vault), confirmation, 60).await;
    assert!(once.expect("sent").is_some());
    let twice = try_send(&mut db, (&carrier, &vault), confirmation, 90).await;
    assert_eq!(twice, Ok(None), "sent once");
    let con_009 = render("opt_out_confirmation", Language::En, false, &[]).expect("text");
    let sent = carrier.sent.lock().expect("lock").clone();
    assert_eq!(
        sent,
        vec![(phone.to_owned(), con_009.body)],
        "one bare confirmation"
    );
    let help = queue(&mut db, her, "help_reply", 2).await;
    let no_help = try_send(&mut db, (&carrier, &vault), help, 3_600).await;
    assert_eq!(no_help.err(), Some(OutboxError::Suppressed), "D-5280");
    let other = queue(&mut db, her, "first_quote", 3).await;
    let refused = try_send(&mut db, (&carrier, &vault), other, 3_600).await;
    assert_eq!(refused.err(), Some(OutboxError::Suppressed));
    let mut gas = inbound(her, phone, "I smell gas", ProviderKeyword::None);
    gas.emergency = true;
    let Outcome::Suppressed { alert: Some(_) } = on(&mut db, &vault, &gas, 3_700).await else {
        panic!("an emergency from a listed number raises an alert");
    };
    let mut stop_gas = inbound(her, phone, "STOP", ProviderKeyword::OptOut);
    stop_gas.emergency = true;
    let Outcome::OptedOut { alert: Some(_), .. } = on(&mut db, &vault, &stop_gas, 3_710).await
    else {
        panic!("an emergency in an opt-out from a listed number raises an alert");
    };
    let critical = "SELECT count(*) FROM ops.alert WHERE severity = 'critical'";
    assert_eq!(count(&pool, critical).await, 2);
    assert_eq!(carrier.calls(), 1, "no text but the confirmation (D-5280)");
    let punctuated = inbound(her, phone, "Start.", ProviderKeyword::None);
    assert_eq!(
        on(&mut db, &vault, &punctuated, 3_750).await,
        Outcome::Suppressed { alert: None },
        "the provider did not match it, so its block stays and so does the listing"
    );
    let start = inbound(her, phone, "unstop", ProviderKeyword::Start);
    assert_eq!(
        on(&mut db, &vault, &start, 3_800).await,
        Outcome::Resubscribed
    );
}

/// TD-CON-05, CON-009, CON-013: a confirmation queued for an earlier listing never goes once the
/// number re-subscribed and opted out again; only the current listing's confirmation does.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_only_the_current_listings_confirmation_goes(pool: PgPool) {
    let (vault, carrier) = (vault(), FakeCarrier::default());
    let mut db = pool.acquire().await.expect("connection");
    let phone = "+19285550148";
    let her = contact(&mut db, &vault, phone).await;
    let opt_out = inbound(her, phone, "opt-out", ProviderKeyword::None);
    let Outcome::OptedOut {
        confirmation: Some(first),
        ..
    } = on(&mut db, &vault, &opt_out, 0).await
    else {
        panic!("the app confirms the first opt-out");
    };
    let start = inbound(her, phone, "START", ProviderKeyword::Start);
    assert_eq!(on(&mut db, &vault, &start, 10).await, Outcome::Resubscribed);
    let Outcome::OptedOut {
        confirmation: Some(second),
        ..
    } = on(&mut db, &vault, &opt_out, 20).await
    else {
        panic!("the app confirms the new opt-out");
    };
    let stale = try_send(&mut db, (&carrier, &vault), first, 30).await;
    assert_eq!(stale.err(), Some(OutboxError::Suppressed));
    let current = try_send(&mut db, (&carrier, &vault), second, 30).await;
    assert!(current.expect("sent").is_some());
    assert_eq!(
        carrier.calls(),
        1,
        "one confirmation for the current listing"
    );
}

/// TD-CON-05, CON-009: two opt-outs from one number at once queue one confirmation: the second
/// waits on the first's uncommitted listing and, finding the number listed, sends none.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_two_opt_outs_at_once_queue_one_confirmation(pool: PgPool) {
    let vault = vault();
    let (mut first_db, mut second_db) = (
        pool.acquire().await.expect("connection"),
        pool.acquire().await.expect("connection"),
    );
    let phone = "+19285550149";
    let her = contact(&mut first_db, &vault, phone).await;
    let opt_out = inbound(her, phone, "Opt out", ProviderKeyword::None);
    let mut open = first_db.begin().await.expect("transaction");
    let Outcome::OptedOut {
        confirmation: Some(_),
        ..
    } = on(&mut open, &vault, &opt_out, 0).await
    else {
        panic!("the first opt-out is confirmed");
    };
    let commit_later = async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        open.commit().await.expect("commit");
    };
    let (second, ()) = tokio::join!(on(&mut second_db, &vault, &opt_out, 1), commit_later);
    let none = Outcome::OptedOut {
        confirmation: None,
        email: false,
        alert: None,
    };
    assert_eq!(second, none, "the concurrent opt-out sends none");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.outbox").await,
        1
    );
}

/// TD-CON-05, CON-009, CON-030: a confirmation not sent within 5 minutes never goes; a Spanish
/// phrase is confirmed in Spanish by the app; a Spanish provider word ("parar") gets none from
/// the app, the provider having replied in Spanish.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_13_spanish_and_late_confirmations(pool: PgPool) {
    let (vault, carrier) = (vault(), FakeCarrier::default());
    let mut db = pool.acquire().await.expect("connection");
    let (phone, other) = ("+19285550144", "+19285550145");
    let her = contact(&mut db, &vault, phone).await;
    let spanish = inbound(
        her,
        phone,
        "Ya no quiero mensajes, gracias",
        ProviderKeyword::None,
    );
    let Outcome::OptedOut {
        confirmation: Some(confirmation),
        ..
    } = on(&mut db, &vault, &spanish, 0).await
    else {
        panic!("the app confirms a Spanish phrase");
    };
    let body: String = sqlx::query_scalar("SELECT body FROM messaging.outbox WHERE id = $1")
        .bind(confirmation)
        .fetch_one(&pool)
        .await
        .expect("row");
    let es = render("opt_out_confirmation", Language::Es, false, &[]).expect("text");
    assert_eq!(body, es.body);
    let late = try_send(&mut db, (&carrier, &vault), confirmation, 301).await;
    assert_eq!(
        late.err(),
        Some(OutboxError::Suppressed),
        "never a late confirmation"
    );
    let him = contact(&mut db, &vault, other).await;
    let parar = inbound(him, other, "PARAR", ProviderKeyword::OptOut);
    let none = Outcome::OptedOut {
        confirmation: None,
        email: false,
        alert: None,
    };
    assert_eq!(on(&mut db, &vault, &parar, 0).await, none);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.outbox").await,
        1
    );
    assert_eq!(carrier.calls(), 0);
}

/// TD-CON-13, CON-030: while texting is paused an opt-out is recorded at once, the caller is told
/// to confirm by email, and no confirmation text is queued, so none goes when texting returns.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_13_an_opt_out_while_texting_is_paused_is_never_confirmed_by_text(pool: PgPool) {
    let vault = vault();
    let mut db = pool.acquire().await.expect("connection");
    let phone = "+19285550146";
    let her = contact(&mut db, &vault, phone).await;
    set_switch(&mut db, Switch::Texting, true, Actor::System)
        .await
        .expect("paused");
    let msg = inbound(her, phone, "remove me from this", ProviderKeyword::None);
    let email = Outcome::OptedOut {
        confirmation: None,
        email: true,
        alert: None,
    };
    assert_eq!(on(&mut db, &vault, &msg, 0).await, email);
    set_switch(&mut db, Switch::Texting, false, Actor::System)
        .await
        .expect("on");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.suppression").await,
        1
    );
    let detected =
        "SELECT count(*) FROM messaging.optout_event WHERE detected = 'phrase:en.remove_me'";
    assert_eq!(count(&pool, detected).await, 1);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.outbox").await,
        0
    );
}

/// TD-CON-05, CON-014: a send the carrier refuses with 21610 lists the number, blocks the row and
/// is never retried, by the checked send or the raw outbox send.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_a_21610_refusal_is_never_retried(pool: PgPool) {
    let vault = vault();
    let carrier = FakeCarrier {
        refusal: Some(21610),
        ..FakeCarrier::default()
    };
    let mut db = pool.acquire().await.expect("connection");
    let her = contact(&mut db, &vault, "+19285550147").await;
    let id = queue(&mut db, her, "first_quote", 4).await;
    let blocked = try_send(&mut db, (&carrier, &vault), id, 0).await;
    assert_eq!(blocked.err(), Some(OutboxError::Blocked));
    let (status, body): (String, Option<String>) =
        sqlx::query_as("SELECT status, body FROM messaging.outbox WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("row");
    assert_eq!((status.as_str(), body), ("blocked", None));
    let carrier_events = "SELECT count(*) FROM messaging.optout_event WHERE channel = 'carrier'";
    assert_eq!(count(&pool, carrier_events).await, 1);
    let again = try_send(&mut db, (&carrier, &vault), id, 60).await;
    assert_eq!(again.err(), Some(OutboxError::Suppressed));
    let to = To::Homeowner {
        vault: &vault,
        relation: Relation::OpenRequest,
    };
    let raw = send(&mut db, (&secret(), &carrier), id, (to, FROM)).await;
    assert_eq!(raw, Ok(None), "a blocked row is never claimed");
    assert_eq!(carrier.calls(), 1, "never retried");
}

/// TD-CON-05: stop the first worker at the carrier event insert, after the refusal but
/// before it can commit suppression. A second worker must see a row it cannot claim.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_no_claim_while_21610_is_being_recorded(pool: PgPool) {
    let vault = vault();
    let carrier = FakeCarrier {
        refusal: Some(21610),
        ..FakeCarrier::default()
    };
    let mut db = pool.acquire().await.expect("connection");
    let her = contact(&mut db, &vault, "+19285550147").await;
    let id = queue(&mut db, her, "first_quote", 4).await;
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *db)
        .await
        .expect("worker pid");
    let mut lock = pool.begin().await.expect("begin");
    sqlx::query("LOCK TABLE messaging.optout_event IN SHARE MODE")
        .execute(&mut *lock)
        .await
        .expect("pause event inserts");
    let compete = async {
        let mut other = pool.acquire().await.expect("second worker");
        let accepting = FakeCarrier::default();
        for _ in 0..200 {
            let waiting: bool =
                sqlx::query_scalar("SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))")
                    .bind(pid)
                    .fetch_one(&mut *lock)
                    .await
                    .expect("blocking worker");
            if waiting {
                let second = try_send(&mut other, (&accepting, &vault), id, 1).await;
                assert_eq!(second, Ok(None));
                assert_eq!(accepting.calls(), 0);
                lock.commit().await.expect("resume");
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("carrier event insert never waited");
    };
    let (first, ()) = tokio::join!(try_send(&mut db, (&carrier, &vault), id, 0), compete);
    assert_eq!(first, Err(OutboxError::Blocked));
    assert_eq!(carrier.calls(), 1);
}

/// TD-CON-05: the carrier refuses the text but the suppression event cannot be stored.
/// Exercise both a successful durable handoff and a failure of the recovery store too.
async fn fail_carrier_event(pool: &PgPool, recovery_available: bool) -> Uuid {
    let vault = vault();
    let mut db = pool.acquire().await.expect("connection");
    let her = contact(&mut db, &vault, "+19285550147").await;
    let id = queue(&mut db, her, "first_quote", 4).await;
    let carrier = FakeCarrier {
        refusal: Some(21610),
        ..FakeCarrier::default()
    };
    let mut lock = pool.begin().await.expect("begin");
    sqlx::query("LOCK TABLE messaging.optout_event IN SHARE MODE")
        .execute(&mut *lock)
        .await
        .expect("pause event inserts");
    if !recovery_available {
        sqlx::query("LOCK TABLE messaging.suppression_recovery IN SHARE MODE")
            .execute(&mut *lock)
            .await
            .expect("pause recovery inserts");
    }
    sqlx::query("SET lock_timeout = '100ms'")
        .execute(&mut *db)
        .await
        .expect("fail the blocked insert");
    let result = try_send(&mut db, (&carrier, &vault), id, 0).await;
    lock.rollback().await.expect("release lock");
    let status: String = sqlx::query_scalar("SELECT status FROM messaging.outbox WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("outbox state");
    assert_carrier_alert(pool, recovery_available).await;
    if recovery_available {
        assert_eq!(result, Err(OutboxError::Blocked));
        assert_eq!(status, "blocked");
    } else {
        assert_eq!(result, Err(OutboxError::Database));
        assert_eq!(status, "sending");
    }
    let to = To::Homeowner {
        vault: &vault,
        relation: Relation::OpenRequest,
    };
    let again = send(&mut db, (&secret(), &carrier), id, (to, FROM)).await;
    assert_eq!(again, Ok(None));
    assert_eq!(carrier.calls(), 1);
    her
}

async fn assert_carrier_alert(pool: &PgPool, recovery_available: bool) {
    let alerts = "SELECT count(*) FROM ops.alert
                  WHERE kind = 'messaging.carrier_opt_out_failed' AND severity = 'high'
                    AND subject_kind IS NULL AND subject_id IS NULL AND resolved_at IS NULL";
    assert_eq!(count(pool, alerts).await, i64::from(!recovery_available));
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_21610_persistence_failure_is_not_retryable(pool: PgPool) {
    fail_carrier_event(&pool, false).await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_21610_deferred_suppression_recovers_once(pool: PgPool) {
    let her = fail_carrier_event(&pool, true).await;
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.text_retry").await,
        0
    );
    let vault = vault();
    let mut db = pool.acquire().await.expect("connection");
    let next = queue(&mut db, her, "first_quote", 5).await;
    let carrier = FakeCarrier::default();
    let pending = try_send(&mut db, (&carrier, &vault), next, 1).await;
    assert_eq!(pending, Err(OutboxError::Suppressed));
    let events = "SELECT count(*) FROM messaging.optout_event WHERE channel = 'carrier'";
    assert_eq!(count(&pool, events).await, 0);
    let (id, payload) = sqlx::query_as("SELECT id, payload FROM core.task WHERE kind = $1")
        .bind(SUPPRESSION_RECOVERY_KIND)
        .fetch_one(&pool)
        .await
        .expect("recovery task");
    let task = Claimed {
        id,
        kind: SUPPRESSION_RECOVERY_KIND.to_owned(),
        payload,
        attempts: 1,
    };
    for _ in 0..2 {
        run_suppression_recovery(pool.clone(), task.clone())
            .await
            .expect("recover");
    }
    assert_eq!(count(&pool, events).await, 1);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.suppression").await,
        1
    );
    let result = try_send(&mut db, (&carrier, &vault), next, 60).await;
    assert_eq!(result, Err(OutboxError::Suppressed));
    assert_eq!(carrier.calls(), 0);
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_ordinary_refusal_remains_retryable(pool: PgPool) {
    let vault = vault();
    let mut db = pool.acquire().await.expect("connection");
    let her = contact(&mut db, &vault, "+19285550147").await;
    let other = queue(&mut db, her, "first_quote", 5).await;
    let mut carrier = FakeCarrier {
        refusal: Some(21211),
        ..FakeCarrier::default()
    };
    let refused = try_send(&mut db, (&carrier, &vault), other, 60).await;
    assert_eq!(refused, Err(OutboxError::Carrier));
    carrier.refusal = None;
    let retried = try_send(&mut db, (&carrier, &vault), other, 120).await;
    assert!(retried.expect("retry").is_some());
}

/// L-2506: isolate event failure while help intake still works. An unavailable
/// recovery store must not change the public receipt or leak the phone.
async fn fail_help_event(pool: &PgPool, phone: &str, recovery: bool) {
    use askhava_portals::api::{HelpFormScreen, help_form_page, send_help_form};
    let mut db = pool.acquire().await.expect("connection");
    let mut lock = pool.begin().await.expect("begin");
    sqlx::query("LOCK TABLE messaging.optout_event IN SHARE MODE")
        .execute(&mut *lock)
        .await
        .expect("pause event inserts");
    if !recovery {
        sqlx::query("LOCK TABLE messaging.suppression_recovery IN SHARE MODE")
            .execute(&mut *lock)
            .await
            .expect("pause recovery inserts");
    }
    sqlx::query("SET lock_timeout = '100ms'")
        .execute(&mut *db)
        .await
        .expect("timeout");
    let result = send_help_form(
        &mut db,
        &vault(),
        ("No more texts please.", Some(phone)),
        at(0),
    )
    .await;
    lock.rollback().await.expect("unlock");
    assert_eq!(result, Ok(HelpFormScreen::OptedOut));
    let page = help_form_page(result.expect("receipt")).expect("page");
    assert!(page.contains("received your request") && page.contains("reply STOP"));
    assert!(!page.contains("stopped texting") && !page.contains(phone));
    let requests = askhava_ops::api::open_help_requests(&mut db)
        .await
        .expect("requests");
    assert_eq!(requests.len(), 1);
    let payloads: Vec<String> = sqlx::query_scalar("SELECT payload::text FROM core.task")
        .fetch_all(&mut *db)
        .await
        .expect("tasks");
    assert!(payloads.iter().all(|p| !p.contains(&phone[2..])));
}

async fn help_recovery(pool: &PgPool) -> Claimed {
    let (id, payload): (i64, serde_json::Value) =
        sqlx::query_as("SELECT id, payload FROM core.task WHERE kind = $1")
            .bind(SUPPRESSION_RECOVERY_KIND)
            .fetch_one(pool)
            .await
            .expect("recovery queued");
    assert_eq!(payload.as_object().expect("object").len(), 1);
    Uuid::parse_str(payload["request"].as_str().expect("id")).expect("uuid");
    Claimed {
        id,
        kind: SUPPRESSION_RECOVERY_KIND.to_owned(),
        payload,
        attempts: 1,
    }
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_opt_out_replays_once_and_respects_start(pool: PgPool) {
    let (vault, carrier) = (vault(), FakeCarrier::default());
    let mut db = pool.acquire().await.expect("db");
    let phone = "+19285550142";
    let her = contact(&mut db, &vault, phone).await;
    fail_help_event(&pool, phone, true).await;
    let task = help_recovery(&pool).await;
    let id = queue(&mut db, her, "first_quote", 9).await;
    assert_eq!(
        try_send(&mut db, (&carrier, &vault), id, 1).await,
        Err(OutboxError::Suppressed)
    );
    for _ in 0..2 {
        run_suppression_recovery(pool.clone(), task.clone())
            .await
            .expect("replay");
    }
    let events = "SELECT count(*) FROM messaging.optout_event WHERE channel = 'help_form'";
    assert_eq!(count(&pool, events).await, 1);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.suppression_recovery").await,
        0
    );
    let start = inbound(her, phone, "START", ProviderKeyword::Start);
    assert_eq!(on(&mut db, &vault, &start, 2).await, Outcome::Resubscribed);
    run_suppression_recovery(pool.clone(), task)
        .await
        .expect("duplicate");
    assert!(
        try_send(&mut db, (&carrier, &vault), id, 3)
            .await
            .expect("sent")
            .is_some()
    );
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn start_before_help_recovery_lifts_pending_hold(pool: PgPool) {
    let (vault, carrier) = (vault(), FakeCarrier::default());
    let mut db = pool.acquire().await.expect("db");
    let phone = "+19285550142";
    let her = contact(&mut db, &vault, phone).await;
    fail_help_event(&pool, phone, true).await;
    let task = help_recovery(&pool).await;
    let start = inbound(her, phone, "START", ProviderKeyword::Start);
    assert_eq!(on(&mut db, &vault, &start, 2).await, Outcome::Resubscribed);
    run_suppression_recovery(pool.clone(), task)
        .await
        .expect("replay");
    let events = "SELECT count(*) FROM messaging.optout_event WHERE channel = 'help_form' AND action = 'opt_out'";
    assert_eq!(count(&pool, events).await, 1);
    let starts = "SELECT count(*) FROM messaging.optout_event WHERE action = 'start'";
    assert_eq!(count(&pool, starts).await, 1);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.suppression_recovery").await,
        0
    );
    let id = queue(&mut db, her, "first_quote", 9).await;
    assert!(
        try_send(&mut db, (&carrier, &vault), id, 3)
            .await
            .expect("sent")
            .is_some()
    );
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_opt_out_escalates_double_failure(pool: PgPool) {
    fail_help_event(&pool, "+19285550142", false).await;
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind='portals.help_opt_out_failed' AND subject_id IS NULL";
    assert_eq!(count(&pool, alerts).await, 1);
}

/// CON-022: if START committed between the failed write and the durable handoff,
/// preserve the original request in history without blocking any more messages.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn start_before_defer_keeps_opt_out_evidence_only(pool: PgPool) {
    let (vault, carrier) = (vault(), FakeCarrier::default());
    let mut db = pool.acquire().await.expect("db");
    let phone = "+19285550142";
    let her = contact(&mut db, &vault, phone).await;
    // START records a change only for an already listed number.
    let source = (
        askhava_messaging::api::RevokeChannel::Portal,
        "portal:switch",
    );
    assert!(
        askhava_messaging::api::suppress(&mut db, &vault, phone, source, at(-60))
            .await
            .expect("prior portal opt-out")
    );
    let start = inbound(her, phone, "START", ProviderKeyword::Start);
    assert_eq!(on(&mut db, &vault, &start, 2).await, Outcome::Resubscribed);
    fail_help_event(&pool, phone, true).await;
    let task = help_recovery(&pool).await;
    let id = queue(&mut db, her, "first_quote", 9).await;
    assert!(
        try_send(&mut db, (&carrier, &vault), id, 3)
            .await
            .expect("sent")
            .is_some()
    );
    run_suppression_recovery(pool.clone(), task)
        .await
        .expect("replay");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.suppression").await,
        0
    );
    let events = "SELECT count(*) FROM messaging.optout_event WHERE channel='help_form' AND action='opt_out'";
    assert_eq!(count(&pool, events).await, 1);
    let starts = "SELECT count(*) FROM messaging.optout_event WHERE action='start'";
    assert_eq!(count(&pool, starts).await, 1);
}

/// L-2280, CON-010, CON-035: a time slot alone leaves the conversation open,
/// an explicit revocation lists the number and a slot request cannot lift it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_05_slot_request_keeps_the_current_suppression_state(pool: PgPool) {
    let vault = vault();
    let mut db = pool.acquire().await.expect("connection");
    let phone = "+19285550142";
    let her = contact(&mut db, &vault, phone).await;
    let slot = inbound(
        her,
        phone,
        "Can you take me off the 3pm slot",
        ProviderKeyword::None,
    );
    assert_eq!(on(&mut db, &vault, &slot, 0).await, Outcome::Open);
    let both = inbound(
        her,
        phone,
        "Can you take me off the 3pm slot and stop texting me",
        ProviderKeyword::None,
    );
    assert!(matches!(
        on(&mut db, &vault, &both, 60).await,
        Outcome::OptedOut {
            confirmation: Some(_),
            ..
        }
    ));
    assert_eq!(
        on(&mut db, &vault, &slot, 120).await,
        Outcome::Suppressed { alert: None }
    );
}
