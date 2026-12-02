//! T933 — TD-CALL-05, TD-CALL-27; C08; D-6225, D-6295, D-4338, D-4398.
//! Real jobs close producer and calls task handler; fake data only.

use askhava_adapters::api::{MaskedPool, TwilioConfig};
use askhava_businesses::api::{Acting, Roles, SenderLink, TeamError, add_member, add_owner};
use askhava_calls::api::{CloseReason, Connected, assign_number, close_line, run_close_line};
use askhava_core::api::{Claimed, Guarded, HandlerError};
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    JobStart, Opened, RawReply, Reply, TextIn, begin_job, close_from_page, receive_raw_reply,
};
use askhava_jobs::api::rules::{CheckIn, Contact};
use askhava_jobs::api::{
    Answer, Inbound as CheckInbound, JobStatus, LINE_CLOSE_KIND, answer_check_in, current,
    job_number, move_to,
};
use askhava_messaging::api::{OutboxError, sender_add};
use askhava_ops::api::Actor;
use askhava_privacy::api::{NewContact, Vault, store_contact};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

const POOL_NUMBER: &str = "+15005550100";
const TO_RELEASE: [JobStatus; 3] = [
    JobStatus::Open,
    JobStatus::QuotesReady,
    JobStatus::AwaitingConfirm,
];
const TO_CONNECTED: [JobStatus; 2] = [JobStatus::PaymentPending, JobStatus::Connected];

/// Fixed clock in minutes.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_793_000_000 + minute * 60).expect("time")
}

/// Fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Fake test vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x62), &key(0x63), &url).expect("vault")
}

/// A masked pool of one fake number, so every line is on it.
fn masked() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("ASKHAVA_APP_ENV", "dev"),
        ("ASKHAVA_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "ASKHAVA_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("ASKHAVA_MASKED_POOL_SIZE", "1"),
        ("ASKHAVA_MASKED_NUMBERS", POOL_NUMBER),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = askhava_core::api::Settings::from_pairs(pairs.clone()).expect("settings");
    TwilioConfig::from_settings(&settings, pairs)
        .expect("pool")
        .pool()
        .clone()
}

/// The composition's sender-directory link (D-963), with the test vault.
struct Directory(Vault);

impl SenderLink for Directory {
    /// Links a fake number through the sender directory.
    async fn link(
        &self,
        db: &mut PgConnection,
        business_line: (Uuid, Uuid),
        number: &SecretString,
    ) -> Result<(), TeamError> {
        sender_add(db, &self.0, business_line, number.expose_secret())
            .await
            .map_err(|e| match e {
                OutboxError::BadPhone => TeamError::BadPhone,
                _ => TeamError::Database,
            })
    }
}

/// Case `n`'s business with a linked owner and a confirm/billing member.
async fn business(db: &mut PgConnection, n: u8) -> Uuid {
    let mailbox = |m: u128| Uuid::from_u128(m + u128::from(n) * 0x100);
    let b = askhava_businesses::api::create(db, false, at(0))
        .await
        .expect("business");
    let owner = add_owner(db, b, mailbox(0xa0), at(0)).await.expect("owner");
    let by = Acting {
        business: b,
        member: owner,
    };
    let billing = Roles::new(false, true).expect("roles");
    add_member(db, by, mailbox(0xa1), billing, at(0))
        .await
        .expect("member");
    let phone = SecretString::from(format!("+1928555018{n}"));
    askhava_businesses::api::link_phone(db, &Directory(vault()), (by, true), &phone, at(0))
        .await
        .expect("main phone");
    b
}

/// A fake inbound text.
fn text(contact: Uuid, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(contact.as_u128() ^ (0x662_0000 + minute.unsigned_abs() as u128)),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    }
}

/// The reply to `msg` through the route's entry.
async fn reply(db: &mut PgConnection, msg: &TextIn<'_>) -> Reply {
    let raw = SecretString::from(msg.inbound.words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    receive_raw_reply(db, &secret(), (msg, keys), (Settings::default(), &[]))
        .await
        .expect("reply")
}

/// One fake homeowner's job, its request open: (her contact, job, job number, business).
struct Case {
    her: Uuid,
    job: Uuid,
    number: i64,
    business: Uuid,
}

/// Case `n` (0 to 9): her request and one plumbing job, walked along `path` by hand; her fake
/// phone ends in 9 and `n`.
async fn case(db: &mut PgConnection, path: &[JobStatus], n: u8) -> Case {
    let new = NewContact {
        phone: Some(SecretString::from(format!("+192855501{}", 90 + n))),
        ..NewContact::default()
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let first = text(her, "my kitchen sink is leaking under the cabinet", 1);
    let Reply::Handled(handled) = reply(db, &first).await else {
        panic!("a first text opens a request");
    };
    let start = JobStart {
        conversation: handled.conversation.expect("request"),
        words: "my kitchen sink is leaking under the cabinet",
        emergency: false,
        trade: "plumbing",
        at: at(2),
    };
    let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
        panic!("a new job");
    };
    walk(db, job, path).await;
    let number = job_number(db, job).await.expect("number");
    let business = business(db, n).await;
    Case {
        her,
        job,
        number,
        business,
    }
}

/// Moves `job` along `path` by hand, each move applied.
async fn walk(db: &mut PgConnection, job: Uuid, path: &[JobStatus]) {
    for &to in path {
        let from = current(db, job).await.expect("job").status;
        let moved = move_to(db, job, (from, to), at(3), Actor::System).await;
        assert_eq!(moved, Ok(Guarded::Applied(())), "{from:?} to {to:?}");
    }
}

/// Opens the case's masked line at `when`; its ID.
async fn open_line(db: &mut PgConnection, c: &Case, when: Timestamp) -> Uuid {
    let connected = Connected {
        job: c.job,
        homeowner: c.her,
        business: c.business,
    };
    assign_number(db, &masked(), connected, when)
        .await
        .expect("line")
        .id()
}

/// Read actual persisted tasks, retaining their IDs and dedupe keys.
async fn queued(db: &mut PgConnection, job: Uuid) -> Vec<(i64, Value, String)> {
    sqlx::query_as(
        "SELECT id, payload, dedupe_key FROM core.task WHERE kind = $1 \
         AND payload->>'job' = $2 ORDER BY id",
    )
    .bind(LINE_CLOSE_KIND)
    .bind(job.to_string())
    .fetch_all(db)
    .await
    .expect("queued closes")
}

/// Runs the real handler using an actual task ID and a chosen payload.
async fn run(pool: &PgPool, id: i64, payload: Value, attempts: i32) -> Result<(), HandlerError> {
    run_close_line(
        pool.clone(),
        Claimed {
            id,
            kind: LINE_CLOSE_KIND.to_owned(),
            payload,
            attempts,
        },
        at(60),
    )
    .await
}

/// Counts open rows, independently of the runner result.
async fn is_open(db: &mut PgConnection, line: Uuid) -> bool {
    sqlx::query_scalar("SELECT closed_at IS NULL FROM calls.number_pool WHERE id = $1")
        .bind(line)
        .fetch_one(db)
        .await
        .expect("line exists")
}

/// Counts cancelled notices addressed to the business (not just a particular line).
async fn notices(db: &mut PgConnection, business: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = 'messaging.business_notice' \
         AND payload->>'template' = 'line_closed_cancelled' AND payload->>'business' = $1",
    )
    .bind(business.to_string())
    .fetch_one(db)
    .await
    .expect("notices")
}

/// The line's close audit actions.
async fn closes(db: &mut PgConnection, line: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT action FROM ops.audit_log WHERE subject_id = $1 \
         AND action LIKE 'calls.line_closed_%' ORDER BY id",
    )
    .bind(line)
    .fetch_all(db)
    .await
    .expect("audit")
}

/// A real day-3 NO on email contact reopens quote selection and queues a close.
async fn no_show(db: &mut PgConnection, c: &Case, when: Timestamp) {
    let inbound = CheckInbound {
        inbox: Uuid::from_u128(0x933_0001),
        safety: false,
    };
    let answer = (Answer::No, CheckIn::Day3, Contact::Email);
    let result = answer_check_in(db, c.job, answer, inbound, (when, Actor::Homeowner(c.her)))
        .await
        .expect("NO");
    assert!(result.applied().is_some());
    assert_eq!(
        current(db, c.job).await.expect("job").status,
        JobStatus::QuotesReady
    );
}

/// Creates a replacement for the same job with a distinct, real fixture business.
async fn replacement(db: &mut PgConnection, c: &Case, when: Timestamp) -> (Uuid, Uuid) {
    let b = business(db, 1).await;
    let connected = Connected {
        job: c.job,
        homeowner: c.her,
        business: b,
    };
    let line = assign_number(db, &masked(), connected, when)
        .await
        .expect("replacement")
        .id();
    (line, b)
}

/// Asserts the cancellation side effects are exactly once.
async fn cancelled_once(db: &mut PgConnection, line: Uuid, business: Uuid) {
    assert!(!is_open(db, line).await);
    assert_eq!(closes(db, line).await, [CloseReason::Cancelled.action()]);
    assert_eq!(notices(db, business).await, 1);
    let sent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = 'messaging.business_notice' \
         AND payload->>'template' = 'line_closed_cancelled' \
         AND payload->>'line' = $1 AND payload->>'business' = $2",
    )
    .bind(line.to_string())
    .bind(business.to_string())
    .fetch_one(&mut *db)
    .await
    .expect("line notice");
    assert_eq!(sent, 1);
}

/// The real producer commits the mover's timestamp, not the worker clock; rollback queues nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_producer_uses_mover_time_and_rolls_back(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let c = case(&mut db, &TO_RELEASE, 0).await;
    let mut tx = db.begin().await.expect("transaction");
    assert_eq!(close_from_page(&mut tx, c.job, at(10)).await, Ok(true));
    assert_eq!(queued(&mut tx, c.job).await.len(), 1);
    tx.rollback().await.expect("rollback");
    assert!(queued(&mut db, c.job).await.is_empty());
    let now = at(11);
    assert_eq!(close_from_page(&mut db, c.job, now).await, Ok(true));
    let tasks = queued(&mut db, c.job).await;
    assert_eq!(tasks.len(), 1);
    let payload = &tasks[0].1;
    let parsed = payload["queued_at"]
        .as_str()
        .and_then(|v| v.parse::<Timestamp>().ok());
    assert_eq!(parsed, Some(now), "producer must carry mover time");
}

/// A real NO, re-pick and cancel produce separate generations; stale A cannot close B.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_two_moves_close_only_their_generation(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let c = case(&mut db, &[TO_RELEASE.as_slice(), &TO_CONNECTED].concat(), 0).await;
    let a = open_line(&mut db, &c, at(5)).await;
    no_show(&mut db, &c, at(10)).await;
    let first = queued(&mut db, c.job).await;
    assert_eq!(first.len(), 1);
    assert_eq!(
        close_line(&mut db, (c.job, c.number), CloseReason::NoShow, at(10)).await,
        Ok(Some(a))
    );
    walk(
        &mut db,
        c.job,
        &[&[JobStatus::AwaitingConfirm], TO_CONNECTED.as_slice()].concat(),
    )
    .await;
    let (b, b_business) = replacement(&mut db, &c, at(11)).await;
    assert_ne!(a, b);
    assert_eq!(close_from_page(&mut db, c.job, at(12)).await, Ok(true));
    let tasks = queued(&mut db, c.job).await;
    assert_eq!(tasks.len(), 2);
    assert_ne!(tasks[0].2, tasks[1].2);
    assert_eq!(tasks[0], first[0]);
    run(&pool, tasks[0].0, tasks[0].1.clone(), 1)
        .await
        .expect("stale close");
    assert!(is_open(&mut db, b).await, "stale A close must leave B open");
    assert_eq!(notices(&mut db, b_business).await, 0);
    assert!(closes(&mut db, b).await.is_empty());
    run(&pool, tasks[1].0, tasks[1].1.clone(), 1)
        .await
        .expect("B close");
    cancelled_once(&mut db, b, b_business).await;
    run(&pool, tasks[1].0, tasks[1].1.clone(), 2)
        .await
        .expect("B retry");
    cancelled_once(&mut db, b, b_business).await;
    assert_eq!(closes(&mut db, a).await, [CloseReason::NoShow.action()]);
    assert_eq!(notices(&mut db, c.business).await, 0);
}

/// A stale cancel must not send its notice to a replacement business. The late replacement is
/// injected through assign_number after a terminal cancel to model the adverse handler input.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_stale_cancel_cannot_notify_replacement_business(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let c = case(&mut db, &TO_RELEASE, 0).await;
    let a = open_line(&mut db, &c, at(5)).await;
    assert_eq!(close_from_page(&mut db, c.job, at(10)).await, Ok(true));
    let tasks = queued(&mut db, c.job).await;
    assert_eq!(tasks.len(), 1);
    assert_eq!(
        close_line(&mut db, (c.job, c.number), CloseReason::NoShow, at(10)).await,
        Ok(Some(a))
    );
    let (b, b_business) = replacement(&mut db, &c, at(11)).await;
    run(&pool, tasks[0].0, tasks[0].1.clone(), 1)
        .await
        .expect("stale cancel");
    assert_eq!(
        notices(&mut db, b_business).await,
        0,
        "no stale cancel notice"
    );
    assert!(is_open(&mut db, b).await);
    assert!(closes(&mut db, b).await.is_empty());
    assert_eq!(closes(&mut db, a).await, [CloseReason::NoShow.action()]);
}

/// Real cancel task, with an explicitly versioned payload for isolating handler boundary tests
/// from the producer change. An old payload is made by removing the field, never by mocking calls.
async fn boundary(pool: PgPool, offset: i64, field: Option<Value>, should_close: bool, bad: bool) {
    let mut db = pool.acquire().await.expect("db");
    let c = case(&mut db, &TO_RELEASE, 0).await;
    let line = open_line(&mut db, &c, at(10) + SignedDuration::from_secs(offset)).await;
    assert_eq!(close_from_page(&mut db, c.job, at(10)).await, Ok(true));
    let tasks = queued(&mut db, c.job).await;
    assert_eq!(tasks.len(), 1);
    let (id, mut payload, _) = tasks.into_iter().next().expect("task");
    match field {
        Some(value) => {
            payload["queued_at"] = value;
        }
        None => {
            payload.as_object_mut().expect("object").remove("queued_at");
        }
    }
    let result = run(&pool, id, payload.clone(), 1).await;
    if should_close {
        result.expect("close");
        cancelled_once(&mut db, line, c.business).await;
        run(&pool, id, payload, 2).await.expect("retry");
        cancelled_once(&mut db, line, c.business).await;
    } else {
        assert!(
            is_open(&mut db, line).await,
            "out-of-bound or malformed close must not mutate line"
        );
        assert_eq!(notices(&mut db, c.business).await, 0);
        assert!(closes(&mut db, line).await.is_empty());
        if bad {
            assert_eq!(
                result,
                Err(HandlerError("calls close-line payload is malformed"))
            );
        } else {
            result.expect("valid no-op");
        }
    }
}

/// TD-CALL-05: assignment equal to queue time is eligible.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_equal_queue_time_closes(pool: PgPool) {
    boundary(pool, 0, Some(json!(at(10).to_string())), true, false).await;
}

/// TD-CALL-05: the grace bound includes exactly five seconds.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_five_seconds_is_inclusive(pool: PgPool) {
    boundary(pool, 5, Some(json!(at(10).to_string())), true, false).await;
}

/// TD-CALL-05: six seconds is outside the grace, even though the worker runs much later.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_six_seconds_is_outside_grace(pool: PgPool) {
    boundary(pool, 6, Some(json!(at(10).to_string())), false, false).await;
}

/// Legacy queued work has no generation bound, including a replacement outside the grace.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_legacy_payload_closes_once(pool: PgPool) {
    boundary(pool, 60, None, true, false).await;
}

/// A malformed present timestamp is a bad payload, never a legacy fallback.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_malformed_timestamp_closes_nothing(pool: PgPool) {
    boundary(pool, 0, Some(json!("not-a-timestamp")), false, true).await;
}

/// A present JSON null is not an absent field.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_null_timestamp_closes_nothing(pool: PgPool) {
    boundary(pool, 0, Some(Value::Null), false, true).await;
}

/// A replacement inside the accepted grace may close; only its own business receives notice.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_replacement_within_grace_closes_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let c = case(&mut db, &TO_RELEASE, 0).await;
    let a = open_line(&mut db, &c, at(5)).await;
    assert_eq!(close_from_page(&mut db, c.job, at(10)).await, Ok(true));
    let tasks = queued(&mut db, c.job).await;
    assert_eq!(tasks.len(), 1);
    assert_eq!(
        close_line(&mut db, (c.job, c.number), CloseReason::NoShow, at(10)).await,
        Ok(Some(a))
    );
    let (b, business) = replacement(&mut db, &c, at(10) + SignedDuration::from_secs(3)).await;
    run(&pool, tasks[0].0, tasks[0].1.clone(), 1)
        .await
        .expect("within grace");
    cancelled_once(&mut db, b, business).await;
    run(&pool, tasks[0].0, tasks[0].1.clone(), 2)
        .await
        .expect("retry");
    cancelled_once(&mut db, b, business).await;
    assert_eq!(notices(&mut db, c.business).await, 0);
    assert_eq!(closes(&mut db, a).await, [CloseReason::NoShow.action()]);
}

/// A number is not a timestamp.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_wrong_type_closes_nothing(pool: PgPool) {
    boundary(pool, 0, Some(json!(42)), false, true).await;
}

/// A valid timestamp whose cutoff overflows fails closed.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn c08_cutoff_overflow_closes_nothing(pool: PgPool) {
    boundary(
        pool,
        0,
        Some(json!(Timestamp::MAX.to_string())),
        false,
        true,
    )
    .await;
}
