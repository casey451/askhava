//! T824 — TD-JOB-05, JOB-019/021, D-5367, D-5585, D-5657, D-5848. Fake data only.
//! Manual clock tests exercise the real SMS close service, preserving the earlier consent guard.
//! New checked SQL queries need workspace test-target SQLx metadata prepared by the worker.

use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    Closing, JobStart, Opened, TextIn, answer_close, begin_job, receive_text,
};
use askhava_jobs::api::{current, job_number};
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// A fixed test-only key.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Manual clock, independent of wall time.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_793_000_000 + minute * 60).expect("time")
}

/// A unique fake inbound event.
fn text(contact: Uuid, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(
            contact
                .as_u128()
                .wrapping_mul(10000)
                .wrapping_add(minute.unsigned_abs() as u128),
        ),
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

/// Open two jobs using the same public path as close_which_expiry.rs.
async fn jobs(db: &mut PgConnection, request: Uuid) -> Vec<(Uuid, i64)> {
    let mut jobs = Vec::new();
    for (minute, trade) in (1..).zip(["plumbing", "hvac"]) {
        let start = JobStart {
            conversation: request,
            words: "my kitchen sink is leaking and the AC is warm",
            emergency: false,
            trade,
            at: at(minute),
        };
        let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
            panic!("a new job");
        };
        jobs.push((job, job_number(db, job).await.expect("number")));
    }
    jobs
}

/// Open a real SMS request and two jobs, then ask at minute ten.
async fn asked(db: &mut PgConnection, contact: Uuid) -> (Uuid, Vec<(Uuid, i64)>) {
    let msg = text(contact, "my kitchen sink is leaking under the cabinet", 0);
    let request = receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("open")
        .conversation
        .expect("request");
    let jobs = jobs(db, request).await;
    let (done, queued) = answer_close(db, &secret(), &text(contact, "never mind", 10))
        .await
        .expect("ask");
    assert_eq!(done, Closing::Which(jobs.iter().map(|j| j.1).collect()));
    assert!(queued.is_some());
    (request, jobs)
}

/// Exact persisted marks, including ID and time, ordered deterministically.
async fn marks(db: &mut PgConnection, request: Uuid) -> Vec<(Uuid, Option<String>, String)> {
    sqlx::query!(
        r#"SELECT id, choice, answered_at::text AS "time!"
        FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'close_which'
        ORDER BY answered_at, id"#,
        request
    )
    .fetch_all(db)
    .await
    .expect("marks")
    .into_iter()
    .map(|r| (r.id, r.choice, r.time))
    .collect()
}

/// The current request's open flag.
async fn open(db: &mut PgConnection, request: Uuid) -> bool {
    sqlx::query_scalar!(
        r#"SELECT closed_at IS NULL AS "open!" FROM intake.conversation
        WHERE id = $1"#,
        request
    )
    .fetch_one(db)
    .await
    .expect("request")
}

/// Assert exact status of one job via the public API.
async fn status(db: &mut PgConnection, job: Uuid) -> &'static str {
    current(db, job).await.expect("job").status.code()
}

/// Exact global state of relevant tables in the isolated test DB, no contact values printed.
async fn snapshot(db: &mut PgConnection) -> String {
    sqlx::query_scalar!(
        r#"SELECT jsonb_build_array(
        (SELECT jsonb_agg(to_jsonb(c) ORDER BY id) FROM intake.conversation c),
        (SELECT jsonb_agg(to_jsonb(a) ORDER BY id) FROM intake.intake_answer a),
        (SELECT jsonb_agg(to_jsonb(j) ORDER BY id) FROM jobs.job j),
        (SELECT jsonb_agg(to_jsonb(h) ORDER BY id) FROM jobs.status_history h),
        (SELECT jsonb_agg(to_jsonb(a) ORDER BY id) FROM ops.audit_log a),
        (SELECT jsonb_agg(to_jsonb(o) ORDER BY id) FROM messaging.outbox o)
    )::text AS "state!""#
    )
    .fetch_one(db)
    .await
    .expect("snapshot")
}

/// Verify exact ordered mark choices.
async fn choices(db: &mut PgConnection, request: Uuid, expected: &[&str]) {
    let rows = marks(db, request).await;
    let actual: Vec<_> = rows
        .iter()
        .map(|r| r.1.as_deref().expect("choice"))
        .collect();
    assert_eq!(actual, expected);
}

/// Within 23 hours, ALL answers the waiting question and closes both jobs.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_job_05_all_still_works_at_23_hours(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x82401);
    let (request, jobs) = asked(&mut db, contact).await;
    let done = answer_close(&mut db, &secret(), &text(contact, "ALL", 1390))
        .await
        .expect("reply");
    assert_eq!(done.0, Closing::Closed(jobs.iter().map(|j| j.1).collect()));
    assert!(done.1.is_some());
    assert!(!open(&mut db, request).await);
    for (job, _) in jobs {
        assert_eq!(status(&mut db, job).await, "cancelled");
    }
    choices(&mut db, request, &["asked", "answered"]).await;
}

/// Check an expired reply on a fresh fixture: neither state nor any side effect changes.
async fn expired(pool: PgPool, elapsed: i64, vector: &str) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x82402);
    let (request, jobs) = asked(&mut db, contact).await;
    let number = jobs[1].1.to_string();
    let words = if vector == "actual" {
        number.as_str()
    } else {
        vector
    };
    let before = snapshot(&mut db).await;
    let done = answer_close(&mut db, &secret(), &text(contact, words, 10 + elapsed))
        .await
        .expect("reply");
    assert_eq!(done, (Closing::Nothing, None));
    assert!(
        snapshot(&mut db).await == before,
        "expired reply changed state"
    );
    choices(&mut db, request, &["asked"]).await;
    assert!(open(&mut db, request).await);
}

/// At 1440 minutes, all does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_all_at_1440_minutes(pool: PgPool) {
    expired(pool, 1440, "ALL").await;
}

/// At 1440 minutes, literal two does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_literal_two_at_1440_minutes(pool: PgPool) {
    expired(pool, 1440, "2").await;
}

/// At 1440 minutes, real open number does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_real_open_number_at_1440_minutes(pool: PgPool) {
    expired(pool, 1440, "actual").await;
}

/// At 1440 minutes, worded reply does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_worded_reply_at_1440_minutes(pool: PgPool) {
    expired(pool, 1440, "the sink still drips").await;
}

/// At 1441 minutes, all does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_all_at_1441_minutes(pool: PgPool) {
    expired(pool, 1441, "ALL").await;
}

/// At 1441 minutes, literal two does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_literal_two_at_1441_minutes(pool: PgPool) {
    expired(pool, 1441, "2").await;
}

/// At 1441 minutes, real open number does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_real_open_number_at_1441_minutes(pool: PgPool) {
    expired(pool, 1441, "actual").await;
}

/// At 1441 minutes, worded reply does not answer or drop the old question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_worded_reply_at_1441_minutes(pool: PgPool) {
    expired(pool, 1441, "the sink still drips").await;
}

/// The real number is valid one second before the inclusive boundary.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn real_number_one_second_before_expiry(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x82403);
    let (request, jobs) = asked(&mut db, contact).await;
    let number = jobs[1].1.to_string();
    let mut msg = text(contact, &number, 1450);
    msg.received_at -= jiff::SignedDuration::from_secs(1);
    let done = answer_close(&mut db, &secret(), &msg).await.expect("reply");
    assert_eq!(done.0, Closing::Closed(vec![jobs[1].1]));
    assert_eq!(status(&mut db, jobs[0].0).await, "intake");
    assert_eq!(status(&mut db, jobs[1].0).await, "cancelled");
    choices(&mut db, request, &["asked", "answered"]).await;
}

/// Explicit CLOSE ALL remains valid after expiry but does not answer the old mark.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn explicit_close_all_survives_expiry(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x82404);
    let (request, jobs) = asked(&mut db, contact).await;
    let done = answer_close(&mut db, &secret(), &text(contact, "CLOSE ALL", 1451))
        .await
        .expect("close");
    assert_eq!(done.0, Closing::Closed(jobs.iter().map(|j| j.1).collect()));
    assert!(!open(&mut db, request).await);
    choices(&mut db, request, &["asked"]).await;
}

/// Explicit numbered CLOSE remains valid after expiry.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn explicit_numbered_close_survives_expiry(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x82405);
    let (request, jobs) = asked(&mut db, contact).await;
    let words = format!("CLOSE {}", jobs[1].1);
    let done = answer_close(&mut db, &secret(), &text(contact, &words, 1451))
        .await
        .expect("close");
    assert_eq!(done.0, Closing::Closed(vec![jobs[1].1]));
    assert_eq!(status(&mut db, jobs[0].0).await, "intake");
    assert_eq!(status(&mut db, jobs[1].0).await, "cancelled");
    assert!(open(&mut db, request).await);
    choices(&mut db, request, &["asked"]).await;
}

/// A new cancel intent starts a new 24-hour window.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn fresh_ask_restarts_timer(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x82406);
    let (request, jobs) = asked(&mut db, contact).await;
    let done = answer_close(&mut db, &secret(), &text(contact, "never mind", 1451))
        .await
        .expect("ask again");
    assert_eq!(done.0, Closing::Which(jobs.iter().map(|j| j.1).collect()));
    choices(&mut db, request, &["asked", "asked"]).await;
    let done = answer_close(&mut db, &secret(), &text(contact, "ALL", 2831))
        .await
        .expect("reply");
    assert_eq!(done.0, Closing::Closed(jobs.iter().map(|j| j.1).collect()));
    choices(&mut db, request, &["asked", "asked", "answered"]).await;
    assert!(!open(&mut db, request).await);
}

/// Opt-out and HELP cannot modify a pending close question.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn cancel_alone_and_help_remain_no_ops(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x82407);
    let (request, _) = asked(&mut db, contact).await;
    let before = snapshot(&mut db).await;
    for (words, minute) in [("cancel", 11), ("HELP", 12)] {
        let mut msg = text(contact, words, minute);
        msg.inbound.opt_out = words == "cancel";
        msg.inbound.help = words == "HELP";
        assert_eq!(
            answer_close(&mut db, &secret(), &msg).await.expect("reply"),
            (Closing::Nothing, None)
        );
        assert!(snapshot(&mut db).await == before, "scope changed state");
    }
    choices(&mut db, request, &["asked"]).await;
}
