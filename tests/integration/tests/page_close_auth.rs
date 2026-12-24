//! T824 — TD-JOB-05, TXT-034, CON-005, D-6086, D-6091, D-5848. Fake data only.
//! Public page close API, copied verified session fixtures, manual clock and exact state checks.
//! Checked queries require the worker to prepare SQLx test-target metadata.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    Closing, JobStart, Opened, TextIn, answer_close, begin_job, receive_text,
};
use laftly_jobs::api::{current, job_number};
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

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laftly_intake::api::{
    CLOSE_WHICH_TEMPLATE, ChatError, ChatIn, ChatSettings, Checked, CodeStep, IntakeError,
    JOB_CLOSED_TEMPLATE, JOBS_CLOSED_TEMPLATE, answer_close_for_page, chat_message, check_code,
    send_code, start_chat,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;

const RIGHT: &str = "246810";

/// The fake code step: [`RIGHT`] is the right code; nothing leaves the test.
struct FakeVerify;

impl CodeStep for FakeVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Send.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Check.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// Vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Key.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// A verified web-chat request: (request, session, contact), copied from guarded_direct_callers.
async fn web(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    let (language, settings) = (Language::En, Settings::default());
    let session = start_chat(db, &key(k), None, at(0)).await.expect("start");
    let words = "my sink leaks";
    let first = ChatIn {
        message_id: Uuid::from_u128(0x8930_1000 + u128::from(k)),
        words,
        received_at: at(1),
    };
    let s = ChatSettings {
        language,
        settings,
        ip: None,
    };
    chat_message(db, &secret, &key(k), &first, settings)
        .await
        .expect("message");
    let number = SecretString::from(format!("928-555-01{k:02}"));
    send_code(db, (&vault, &FakeVerify), &key(k), &number, at(2))
        .await
        .expect("send");
    let checked = check_code(
        db,
        (&secret, &vault, &FakeVerify),
        &key(k),
        (&number, RIGHT),
        (s, at(3)),
    )
    .await
    .expect("check");
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    let contact: Uuid = sqlx::query_scalar!(
        r#"SELECT contact_id AS "contact_id!" FROM intake.web_chat_session WHERE id = $1"#,
        session
    )
    .fetch_one(&mut *db)
    .await
    .expect("contact");
    (request, session, contact)
}

/// A legitimate page ask with two open jobs.
async fn web_asked(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid, Vec<(Uuid, i64)>) {
    let (request, session, contact) = web(db, k).await;
    let jobs = jobs(db, request).await;
    let done = answer_close_for_page(db, session, &text(contact, "never mind", 10))
        .await
        .expect("ask");
    assert_eq!(done.0, Closing::Which(jobs.iter().map(|j| j.1).collect()));
    let page = done.1.expect("page");
    assert_eq!(
        (page.conversation, page.template),
        (request, CLOSE_WHICH_TEMPLATE)
    );
    choices(db, request, &["asked"]).await;
    (request, session, contact, jobs)
}

/// Read the real consent record for the request.
async fn consent(db: &mut PgConnection, request: Uuid, channel: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intake.consent_record
        WHERE conversation_id = $1 AND channel = $2"#,
        request,
        channel
    )
    .fetch_one(db)
    .await
    .expect("consent")
}

/// Run one denied vector; exact snapshot includes both parties and all marks, jobs and effects.
async fn denied(db: &mut PgConnection, session: Uuid, contact: Uuid, words: &str, minute: i64) {
    let before = snapshot(db).await;
    let done = answer_close_for_page(db, session, &text(contact, words, minute)).await;
    assert_eq!(done.err(), Some(IntakeError::UnknownRequest));
    assert!(snapshot(db).await == before, "denied page changed state");
}

/// Isolated authorization vector: separate test per session kind and reply.
async fn denied_waiting(pool: PgPool, kind: &str, vector: &str) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact, jobs) = if kind == "sms" {
        let (_, session, _) = web(&mut db, 61).await;
        let contact = Uuid::from_u128(0x82461);
        let (request, jobs) = asked(&mut db, contact).await;
        assert_eq!(consent(&mut db, request, "sms").await, 1);
        (request, session, contact, jobs)
    } else {
        let (request, session, contact, jobs) = web_asked(&mut db, 62).await;
        let wrong = if kind == "other" {
            web(&mut db, 63).await.1
        } else {
            Uuid::from_u128(0x82499)
        };
        assert_ne!(wrong, session);
        (request, wrong, contact, jobs)
    };
    let number = jobs[1].1.to_string();
    let words = if vector == "number" {
        number.as_str()
    } else {
        vector
    };
    denied(&mut db, session, contact, words, 11).await;
    assert!(open(&mut db, request).await);
    choices(&mut db, request, &["asked"]).await;
}

/// wrong session: worded must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_wrong_session_worded(pool: PgPool) {
    denied_waiting(pool, "wrong", "the sink still drips").await;
}

/// wrong session: all must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_wrong_session_all(pool: PgPool) {
    denied_waiting(pool, "wrong", "ALL").await;
}

/// wrong session: number must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_wrong_session_number(pool: PgPool) {
    denied_waiting(pool, "wrong", "number").await;
}

/// sms session: worded must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_sms_session_worded(pool: PgPool) {
    denied_waiting(pool, "sms", "the sink still drips").await;
}

/// sms session: all must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_sms_session_all(pool: PgPool) {
    denied_waiting(pool, "sms", "ALL").await;
}

/// sms session: number must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_sms_session_number(pool: PgPool) {
    denied_waiting(pool, "sms", "number").await;
}

/// other session: worded must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_other_session_worded(pool: PgPool) {
    denied_waiting(pool, "other", "the sink still drips").await;
}

/// other session: all must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_other_session_all(pool: PgPool) {
    denied_waiting(pool, "other", "ALL").await;
}

/// other session: number must not mutate the pending question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_other_session_number(pool: PgPool) {
    denied_waiting(pool, "other", "number").await;
}

/// A genuine session can drop the question on a worded reply, without queuing a text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn right_session_drops_waiting_question(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact, jobs) = web_asked(&mut db, 64).await;
    let before = outbox(&mut db).await;
    let done = answer_close_for_page(&mut db, session, &text(contact, "the sink still drips", 11))
        .await
        .expect("reply");
    assert_eq!(done, (Closing::Nothing, None));
    choices(&mut db, request, &["asked", "dropped"]).await;
    assert!(open(&mut db, request).await);
    for (job, _) in jobs {
        assert_eq!(status(&mut db, job).await, "intake");
    }
    assert_eq!(outbox(&mut db).await, before);
}

/// The global outbox count in the isolated test DB.
async fn outbox(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM messaging.outbox"#)
        .fetch_one(db)
        .await
        .expect("outbox")
}

/// Correct session: number closes only one job, explicit close finishes the request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn right_session_answers_number_and_closes_last_job(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact, jobs) = web_asked(&mut db, 65).await;
    let before = outbox(&mut db).await;
    let number = jobs[1].1.to_string();
    let done = answer_close_for_page(&mut db, session, &text(contact, &number, 11))
        .await
        .expect("reply");
    assert_eq!(done.0, Closing::Closed(vec![jobs[1].1]));
    let page = done.1.expect("page");
    assert_eq!(
        (page.conversation, page.template),
        (request, JOB_CLOSED_TEMPLATE)
    );
    assert!(open(&mut db, request).await);
    assert_eq!(status(&mut db, jobs[0].0).await, "intake");
    let words = format!("CLOSE {}", jobs[0].1);
    let done = answer_close_for_page(&mut db, session, &text(contact, &words, 12))
        .await
        .expect("reply");
    assert_eq!(done.0, Closing::Closed(vec![jobs[0].1]));
    let page = done.1.expect("page");
    assert_eq!(
        (page.conversation, page.template),
        (request, JOB_CLOSED_TEMPLATE)
    );
    assert!(!open(&mut db, request).await);
    choices(&mut db, request, &["asked", "answered"]).await;
    assert_eq!(outbox(&mut db).await, before);
}

/// Correct session: ALL closes both and a later page turn is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn right_session_all_closes_and_closed_request_refuses(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact, jobs) = web_asked(&mut db, 66).await;
    let before = outbox(&mut db).await;
    let done = answer_close_for_page(&mut db, session, &text(contact, "ALL", 11))
        .await
        .expect("reply");
    assert_eq!(done.0, Closing::Closed(jobs.iter().map(|j| j.1).collect()));
    let page = done.1.expect("page");
    assert_eq!(
        (page.conversation, page.template),
        (request, JOBS_CLOSED_TEMPLATE)
    );
    assert!(!open(&mut db, request).await);
    choices(&mut db, request, &["asked", "answered"]).await;
    for (job, _) in jobs {
        assert_eq!(status(&mut db, job).await, "cancelled");
    }
    assert_eq!(outbox(&mut db).await, before);
    denied(&mut db, session, contact, "ALL", 12).await;
}

/// A verified session cannot close a request for a contact with no open request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn absent_request_refuses(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, session, _) = web(&mut db, 67).await;
    denied(&mut db, session, Uuid::from_u128(0x82468), "ALL", 11).await;
}

/// Expiry on the authorized page path is the same inclusive boundary as SMS.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn right_session_expired_all_changes_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact, _) = web_asked(&mut db, 68).await;
    let before = snapshot(&mut db).await;
    let done = answer_close_for_page(&mut db, session, &text(contact, "ALL", 1450))
        .await
        .expect("reply");
    assert_eq!(done, (Closing::Nothing, None));
    assert!(snapshot(&mut db).await == before, "expiry changed state");
    choices(&mut db, request, &["asked"]).await;
}

/// Valid page opt-out and HELP retain no-op behavior; wrong session is rejected first.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_scope_does_not_bypass_authorization(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, session, contact, _) = web_asked(&mut db, 69).await;
    let before = snapshot(&mut db).await;
    for (words, minute) in [("cancel", 11), ("HELP", 12)] {
        let mut msg = text(contact, words, minute);
        msg.inbound.opt_out = words == "cancel";
        msg.inbound.help = words == "HELP";
        let good = answer_close_for_page(&mut db, session, &msg)
            .await
            .expect("scope");
        assert_eq!(good, (Closing::Nothing, None));
        let bad = answer_close_for_page(&mut db, Uuid::from_u128(9), &msg).await;
        assert_eq!(bad.err(), Some(IntakeError::UnknownRequest));
        assert!(snapshot(&mut db).await == before, "scope changed state");
    }
}

/// A real carrier takeover revokes the original page session's mutation authority.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refuses_original_session_after_sms_takeover(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact, jobs) = web_asked(&mut db, 70).await;
    let first = text(contact, "it drips under the cabinet", 11);
    let handled = receive_text(&mut db, &secret(), &first, Settings::default())
        .await
        .expect("carrier takeover");
    assert_eq!(handled.conversation, Some(request));
    assert_eq!(consent(&mut db, request, "web_chat").await, 1);
    assert_eq!(consent(&mut db, request, "sms").await, 1);
    let fresh = answer_close(&mut db, &secret(), &text(contact, "never mind", 12))
        .await
        .expect("SMS ask");
    assert_eq!(fresh.0, Closing::Which(jobs.iter().map(|j| j.1).collect()));
    let number = jobs[1].1.to_string();
    for (words, minute) in [
        ("the sink still drips", 13),
        ("ALL", 14),
        (number.as_str(), 15),
    ] {
        denied(&mut db, session, contact, words, minute).await;
    }
    assert!(open(&mut db, request).await);
}

/// Waits (bounded) until backend `pid` is blocked by backend `holder`, as `consent_races.rs` does.
async fn blocked_by(pool: &PgPool, pid: i32, holder: i32) {
    for _ in 0..200 {
        let blocked: bool = sqlx::query_scalar("SELECT $2 = ANY (pg_blocking_pids($1))")
            .bind(pid)
            .bind(holder)
            .fetch_one(pool)
            .await
            .expect("pg_blocking_pids");
        if blocked {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the page close never waited on the request lock");
}

/// A request closed after the page call found it, while it waits on the request lock, is refused
/// by `lock_conversation` (D-6091): no mark, no cancel.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn request_closed_while_page_waits_refuses(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact, jobs) = web_asked(&mut db, 71).await;
    let backend = "SELECT pg_backend_pid()";
    let mut holder = pool.begin().await.expect("holder");
    let holder_pid: i32 = sqlx::query_scalar(backend)
        .fetch_one(&mut *holder)
        .await
        .expect("pid");
    sqlx::query("UPDATE intake.conversation SET closed_at = $2 WHERE id = $1")
        .bind(request)
        .bind(at(11).to_sqlx())
        .execute(&mut *holder)
        .await
        .expect("close");
    let mut conn = pool.acquire().await.expect("conn");
    let pid: i32 = sqlx::query_scalar(backend)
        .fetch_one(&mut *conn)
        .await
        .expect("pid");
    let waiting = tokio::spawn(async move {
        answer_close_for_page(&mut conn, session, &text(contact, "ALL", 12)).await
    });
    blocked_by(&pool, pid, holder_pid).await;
    holder.commit().await.expect("commit");
    let done = waiting.await.expect("task");
    assert_eq!(done.err(), Some(IntakeError::UnknownRequest));
    choices(&mut db, request, &["asked"]).await;
    for (job, _) in jobs {
        assert_eq!(status(&mut db, job).await, "intake");
    }
}

/// L-1634: while the page waits for the homeowner, the homeowner-first
/// writer must still be able to take the request lock without waiting.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_close_locks_homeowner_before_request(pool: PgPool) {
    let mut db = pool.acquire().await.expect("page");
    let (request, session, contact, jobs) = web_asked(&mut db, 72).await;
    let mut holder = pool.begin().await.expect("homeowner writer");
    sqlx::query("SELECT id FROM intake.homeowner WHERE contact_id = $1 FOR UPDATE")
        .bind(contact)
        .fetch_one(&mut *holder)
        .await
        .expect("lock homeowner");
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *db)
        .await
        .expect("page backend");
    let number = jobs[0].1.to_string();
    let page = tokio::spawn(async move {
        answer_close_for_page(&mut db, session, &text(contact, &number, 11)).await
    });
    let done = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let blocked = "SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))";
        while !sqlx::query_scalar::<_, bool>(blocked)
            .bind(pid)
            .fetch_one(&mut *holder)
            .await
            .expect("observe homeowner wait")
        {
            tokio::task::yield_now().await;
        }
        sqlx::query("SELECT id FROM intake.conversation WHERE id = $1 FOR UPDATE NOWAIT")
            .bind(request)
            .fetch_one(&mut *holder)
            .await
            .expect("page must not yet hold the request lock");
        holder
            .commit()
            .await
            .expect("release homeowner and request");
        page.await.expect("page task").expect("close")
    })
    .await
    .expect("page close completes after the writer");
    assert_eq!(done.0, Closing::Closed(vec![jobs[0].1]));
    let mut db = pool.acquire().await.expect("check");
    assert_eq!(status(&mut db, jobs[0].0).await, "cancelled");
    assert_eq!(status(&mut db, jobs[1].0).await, "intake");
    assert!(open(&mut db, request).await);
    choices(&mut db, request, &["asked", "answered"]).await;
}
