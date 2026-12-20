//! A "press 9" on the safety call is never lost to a database error (CON-035, CALL-019, CALL-022,
//! PRIV-016; D-4051, D-4064, D-4088, T571).
//!
//! `server`'s `voice_status` routes are compiled in with `#[path]`, as in `voice_call_plan.rs`
//! (TD-CALL-22). The step's failure is made here only: a test-created trigger on
//! `messaging.suppression` that raises, dropped before the retry; the double failure uses a closed
//! pool. The Twilio stand-in models no `Gather` or `Redirect` (D-2763), so the cases read the
//! returned TwiML. Every number is fictional.

use std::sync::Arc;

use askhava_calls::api::{
    SAFETY_KEY_LOST_ALERT, SAFETY_KEY_PATH, SAFETY_KEY_RETRY_ATTEMPTS, SAFETY_KEY_RETRY_KIND,
    SafetyCall, hangup_twiml, queue_safety_key_retry, recover_safety_key_alerts,
    run_safety_key_retry,
};
use askhava_core::api::{Claimed, Environment, Lease, ManualClock, Outcome, WorkerId, claim, fail};
use askhava_intake::api::rules::Settings as IntakeSettings;
use askhava_integration::log_capture;
use askhava_ops::api::{NewAlert, Severity, raise_alert};
use askhava_privacy::api::{NewContact, Vault, store_contact};
use axum::body::Body;
use axum::http::Request;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::Webhooks;
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// The shared Twilio webhook state, compiled in for `voice_status`.
#[path = r"../../../app/server/src/inbound_text.rs"]
#[allow(
    dead_code,
    reason = "only `Webhooks` is used; the text routes are not served here"
)]
mod inbound_text;
/// Exercise the worker's hourly recovery path in place, as in `timer_backstop`.
#[path = r"../../../app/server/src/no_handler_alert.rs"]
#[allow(dead_code, reason = "only the hourly check runs here")]
mod no_handler_alert;
/// The routes under test.
#[path = r"../../../app/server/src/voice_status.rs"]
mod voice_status;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake-auth-token";
const PHONE: &str = "+19285550181";
const PHONE_DIGITS: &str = "9285550181";

fn ts() -> Timestamp {
    "2026-11-02T17:05:00Z".parse().expect("instant")
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x53), &key(0x63), &url).expect("vault")
}

fn hooks(pool: &PgPool) -> Arc<Webhooks> {
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(ts())),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from("test-only-id-secret-not-a-real-key".to_owned()),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    })
}

/// A stored contact with the fake phone and an open critical alert about it.
async fn emergency(pool: &PgPool) -> SafetyCall {
    let mut db = pool.acquire().await.expect("connection");
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(PHONE.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let contact = store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact");
    let alert = NewAlert {
        kind: "messaging.opted_out_emergency",
        severity: Severity::Critical,
        subject: Some(("privacy.contact", contact)),
    };
    let alert = raise_alert(&mut db, &alert).await.expect("alert");
    let arrived_at = "2026-11-02T17:00:00Z".parse().expect("instant");
    SafetyCall {
        contact,
        message: Uuid::new_v4(),
        arrived_at,
        alert,
    }
}

/// Posts `params` to `url`, signed as Twilio would; the TwiML answered (always 200).
async fn post(h: &Arc<Webhooks>, url: &str, params: &[(&str, &str)]) -> String {
    let mut sorted = params.to_vec();
    sorted.sort_unstable();
    let data = sorted
        .iter()
        .fold(url.to_owned(), |acc, (k, v)| acc + k + v);
    let mut mac = Hmac::<sha1::Sha1>::new_from_slice(TOKEN.as_bytes()).expect("key");
    mac.update(data.as_bytes());
    let signature = STANDARD.encode(mac.finalize().into_bytes());
    let body: Vec<String> = params.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let request = Request::post(url.strip_prefix(BASE).expect("public base"))
        .header("X-Twilio-Signature", signature)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let answer = voice_status::routes(Arc::clone(h))
        .oneshot(request)
        .await
        .expect("answer");
    assert_eq!(answer.status(), 200);
    let bytes = axum::body::to_bytes(answer.into_body(), 1 << 16).await;
    String::from_utf8(bytes.expect("body").to_vec()).expect("utf-8")
}

const CALL_SID: (&str, &str) = ("CallSid", "CA0000000000000000000000000000071a");

fn key_url(call: &SafetyCall) -> String {
    format!("{BASE}{SAFETY_KEY_PATH}?{}", call.query())
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

async fn listed(pool: &PgPool) -> i64 {
    count(pool, "SELECT count(*) FROM messaging.suppression").await
}

/// The queued retry tasks' payloads.
async fn queued(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("SELECT payload FROM core.task WHERE kind = $1")
        .bind(SAFETY_KEY_RETRY_KIND)
        .fetch_all(pool)
        .await
        .expect("tasks")
}

async fn break_suppression(pool: &PgPool, on: bool) {
    let sql: &[&'static str] = if on {
        &[
            "CREATE FUNCTION public.t571_fail() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN RAISE EXCEPTION 'fake test failure'; END $$",
            "CREATE TRIGGER t571_fail BEFORE INSERT ON messaging.suppression \
             FOR EACH ROW EXECUTE FUNCTION public.t571_fail()",
        ]
    } else {
        &[
            "DROP TRIGGER t571_fail ON messaging.suppression",
            "DROP FUNCTION public.t571_fail()",
        ]
    };
    for statement in sql {
        sqlx::query(*statement)
            .execute(pool)
            .await
            .expect("trigger");
    }
}

async fn retry(pool: &PgPool, payload: &Value, attempts: i32) -> bool {
    let task = Claimed {
        id: sqlx::query_scalar("SELECT id FROM core.task WHERE kind = $1 AND payload = $2")
            .bind(SAFETY_KEY_RETRY_KIND)
            .bind(payload)
            .fetch_one(pool)
            .await
            .expect("queued retry"),
        kind: SAFETY_KEY_RETRY_KIND.to_owned(),
        payload: payload.clone(),
        attempts,
    };
    let done = run_safety_key_retry(pool.clone(), Some(&vault()), task, ts()).await;
    done.is_ok()
}

/// D-4051 (CON-035, PRIV-016): a 9 whose step fails on a database error is queued with IDs only
/// and answered with a hang-up; the last failed retry raises one High alert; once the database
/// works the retry lists her number, and a second run changes nothing. No log line holds her
/// phone. Fails on `main`, where the key is only logged.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_nine_lost_to_a_database_error_is_queued_and_taken(pool: PgPool) {
    let lines = log_capture::start();
    let call = emergency(&pool).await;
    break_suppression(&pool, true).await;
    let answer = post(&hooks(&pool), &key_url(&call), &[CALL_SID, ("Digits", "9")]).await;
    assert_eq!(answer, hangup_twiml());
    assert_eq!(listed(&pool).await, 0);
    let tasks = queued(&pool).await;
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["digits"], "9");
    assert!(!retry(&pool, &tasks[0], SAFETY_KEY_RETRY_ATTEMPTS).await);
    assert!(!retry(&pool, &tasks[0], SAFETY_KEY_RETRY_ATTEMPTS).await);
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = 'calls.safety_key_lost'";
    assert_eq!(SAFETY_KEY_LOST_ALERT, "calls.safety_key_lost");
    assert_eq!(count(&pool, alerts).await, 1);
    break_suppression(&pool, false).await;
    assert!(retry(&pool, &tasks[0], 1).await);
    assert_eq!(listed(&pool).await, 1);
    let events = "SELECT count(*) FROM messaging.optout_event";
    let before = count(&pool, events).await;
    assert!(retry(&pool, &tasks[0], 2).await);
    assert_eq!(
        (listed(&pool).await, count(&pool, events).await),
        (1, before)
    );
    let alert_rows =
        "SELECT count(*) FROM ops.alert alert WHERE row_to_json(alert)::text LIKE '%' || $1 || '%'";
    let in_alerts: i64 = sqlx::query_scalar(alert_rows)
        .bind(PHONE_DIGITS)
        .fetch_one(&pool)
        .await
        .expect("alerts");
    assert_eq!(in_alerts, 0);
    assert!(!tasks[0].to_string().contains(PHONE_DIGITS));
    let logged = lines.lines();
    assert!(logged.iter().any(|l| l.contains("step failed")));
    assert!(logged.iter().all(|l| !l.contains(PHONE_DIGITS)));
}

/// CON-035: a key whose step succeeds lists her number and queues nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_key_taken_at_once_queues_nothing(pool: PgPool) {
    let call = emergency(&pool).await;
    let answer = post(&hooks(&pool), &key_url(&call), &[CALL_SID, ("Digits", "9")]).await;
    assert_eq!(answer, hangup_twiml());
    assert_eq!(listed(&pool).await, 1);
    assert!(queued(&pool).await.is_empty());
}

/// D-4064: a redirected post carries `Digits` and `attempt` only in the query; the route strips
/// them before `SafetyCall::from_query` and lists her number. Fails on `main`.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_redirected_nine_in_the_query_is_taken(pool: PgPool) {
    let call = emergency(&pool).await;
    let url = format!("{}&Digits=9&attempt=1", key_url(&call));
    let answer = post(&hooks(&pool), &url, &[CALL_SID]).await;
    assert_eq!(answer, hangup_twiml());
    assert_eq!(listed(&pool).await, 1);
}

/// D-4051: when the step and the queue both fail (a closed pool) the answer is a POST redirect
/// back to the key route carrying the key, at most `KEY_ATTEMPTS` times, then the STOP line.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_double_failure_redirects_at_most_three_times(pool: PgPool) {
    let call = emergency(&pool).await;
    let closed = PgPoolOptions::new().connect_lazy_with((*pool.connect_options()).clone());
    closed.close().await;
    let h = hooks(&closed);
    let mut answer = post(&h, &key_url(&call), &[CALL_SID, ("Digits", "9")]).await;
    for attempt in 1..=voice_status::KEY_ATTEMPTS {
        assert!(answer.contains("<Pause length=\"2\"/><Redirect method=\"POST\">"));
        let url = redirect_url(&answer);
        assert_eq!(
            url,
            format!("{}&Digits=9&attempt={attempt}", key_url(&call))
        );
        answer = post(&h, &url, &[CALL_SID]).await;
    }
    assert!(!answer.contains("<Redirect"));
    assert!(answer.contains(&format!("<Say>{}</Say><Hangup/>", voice_status::STOP_LINE)));
    assert_eq!(listed(&pool).await, 0);
}

/// Read the signed target as the client would after parsing the XML.
fn redirect_url(answer: &str) -> String {
    let rest = answer.split_once("method=\"POST\">").expect("redirect").1;
    rest.split_once("</Redirect>")
        .expect("end")
        .0
        .replace("&amp;", "&")
}

/// L-1580: recover both keypad symbols through a signed redirect. A duplicate
/// callback must not audit the key again, and neither symbol opts the caller out.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn redirected_symbols_keep_their_named_key(pool: PgPool) {
    let mut call = emergency(&pool).await;
    let closed = PgPoolOptions::new().connect_lazy_with((*pool.connect_options()).clone());
    closed.close().await;
    for (key, encoded, name) in [("*", "%2A", "key_star"), ("#", "%23", "key_hash")] {
        let answer = post(
            &hooks(&closed),
            &key_url(&call),
            &[CALL_SID, ("Digits", key)],
        )
        .await;
        let url = redirect_url(&answer);
        assert_eq!(
            url,
            format!("{}&Digits={encoded}&attempt=1", key_url(&call))
        );
        for _ in 0..2 {
            assert_eq!(post(&hooks(&pool), &url, &[CALL_SID]).await, hangup_twiml());
        }
        let fields: Vec<String> = sqlx::query_scalar(
            "SELECT field FROM ops.audit_log WHERE action = 'calls.safety_call_key' AND subject_id = $1",
        )
        .bind(call.message)
        .fetch_all(&pool)
        .await
        .expect("key events");
        assert_eq!(fields, [name]);
        call.alert = Uuid::new_v4();
        call.message = Uuid::new_v4();
    }
    assert!(queued(&pool).await.is_empty());
    assert_eq!(listed(&pool).await, 0);
}

/// Fail only the key audit and its retry task so raising the High alert still works.
async fn fail_key_and_queue(pool: &PgPool) {
    for sql in [
        "CREATE FUNCTION public.fail_key() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'fake key failure'; END $$",
        "CREATE TRIGGER fail_key BEFORE INSERT ON ops.audit_log FOR EACH ROW \
         WHEN (NEW.action = 'calls.safety_call_key') EXECUTE FUNCTION public.fail_key()",
        "CREATE TRIGGER fail_retry BEFORE INSERT ON core.task FOR EACH ROW \
         WHEN (NEW.kind = 'calls.safety_key_retry') EXECUTE FUNCTION public.fail_key()",
    ] {
        sqlx::query(sql).execute(pool).await.expect("trigger");
    }
}

/// L-1580: repeated storage failures exhaust the same bound as a numeric key.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn failed_star_reaches_the_spoken_fallback_and_alert(pool: PgPool) {
    let call = emergency(&pool).await;
    fail_key_and_queue(&pool).await;
    let h = hooks(&pool);
    let mut answer = post(&h, &key_url(&call), &[CALL_SID, ("Digits", "*")]).await;
    for attempt in 1..=voice_status::KEY_ATTEMPTS {
        let url = redirect_url(&answer);
        assert_eq!(
            url,
            format!("{}&Digits=%2A&attempt={attempt}", key_url(&call))
        );
        answer = post(&h, &url, &[CALL_SID]).await;
    }
    assert!(answer.contains(&format!("<Say>{}</Say><Hangup/>", voice_status::STOP_LINE)));
    assert!(!answer.contains("<Redirect"));
    let alerts =
        "SELECT count(*) FROM ops.alert WHERE kind = 'calls.safety_key_lost' AND severity = 'high'";
    assert_eq!(count(&pool, alerts).await, 1);
}

/// PRIV-016: on a failed audit, unexpected input must not reach a URL or the queue.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn failed_non_key_is_not_echoed_or_queued(pool: PgPool) {
    let call = emergency(&pool).await;
    fail_key_and_queue(&pool).await;
    sqlx::query("DROP TRIGGER fail_retry ON core.task")
        .execute(&pool)
        .await
        .expect("restore queue");
    let answer = post(
        &hooks(&pool),
        &key_url(&call),
        &[CALL_SID, ("Digits", PHONE_DIGITS)],
    )
    .await;
    assert!(answer.contains(voice_status::STOP_LINE));
    assert!(!answer.contains("<Redirect") && !answer.contains(PHONE_DIGITS));
    assert!(queued(&pool).await.is_empty());
}

/// L-2415: claim the final attempt as a worker would.
async fn last_key_attempt(pool: &PgPool, call: &SafetyCall) -> (WorkerId, Claimed) {
    let mut db = pool.acquire().await.expect("connection");
    queue_safety_key_retry(&mut db, call, "9", ts())
        .await
        .expect("queue retry");
    sqlx::query("UPDATE core.task SET attempts = max_attempts - 1 WHERE kind = $1")
        .bind(SAFETY_KEY_RETRY_KIND)
        .execute(&mut *db)
        .await
        .expect("previous attempts");
    drop(db);
    let owner = WorkerId::new(pool).await.expect("owner");
    let task = claim(pool, owner, ts(), Lease::WORKER.length, 50)
        .await
        .expect("claim")
        .into_iter()
        .find(|task| task.kind == SAFETY_KEY_RETRY_KIND)
        .expect("key task");
    assert_eq!(task.attempts, SAFETY_KEY_RETRY_ATTEMPTS);
    (owner, task)
}

/// Run against a failed checkout or rejected alert, and record terminal failure.
async fn exhaust_key(pool: &PgPool, handler_pool: &PgPool, call: &SafetyCall) {
    let (owner, task) = last_key_attempt(pool, call).await;
    let error = run_safety_key_retry(handler_pool.clone(), Some(&vault()), task.clone(), ts())
        .await
        .expect_err("key failed");
    let outcome = fail(pool, owner, &task, ts(), error.0).await.expect("fail");
    assert_eq!(outcome, Outcome::Dead);
    assert_eq!(
        count(
            pool,
            "SELECT count(*) FROM ops.alert WHERE kind = 'calls.safety_key_lost'"
        )
        .await,
        0
    );
}

/// Even after resolution a repeated check cannot raise another alert or reapply the key.
async fn check_recovery(pool: &PgPool, call: &SafetyCall) {
    no_handler_alert::run_check(pool, Environment::Test, ts())
        .await
        .expect("hourly recovery");
    let subjects: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE ops.alert SET resolved_at = now() WHERE kind = $1 AND severity = 'high'
         AND subject_kind = 'ops.alert' RETURNING subject_id",
    )
    .bind(SAFETY_KEY_LOST_ALERT)
    .fetch_all(pool)
    .await
    .expect("resolve");
    assert_eq!(subjects, [call.alert]);
    no_handler_alert::run_check(pool, Environment::Test, ts())
        .await
        .expect("repeat");
    assert_eq!(
        count(
            pool,
            "SELECT count(*) FROM ops.alert WHERE kind = 'calls.safety_key_lost'"
        )
        .await,
        1
    );
    assert_eq!(listed(pool).await, 0);
    let exhausted = "SELECT count(*) FROM core.task WHERE kind = 'calls.safety_key_retry'
                     AND dead_at IS NOT NULL AND attempts = 8";
    assert_eq!(count(pool, exhausted).await, 1);
}

/// CON-035, OPS-004: losing checkout before the last alert is recoverable.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn recover_lost_key_after_failed_checkout(pool: PgPool) {
    let call = emergency(&pool).await;
    let closed = PgPoolOptions::new().connect_lazy_with((*pool.connect_options()).clone());
    closed.close().await;
    exhaust_key(&pool, &closed, &call).await;
    check_recovery(&pool, &call).await;
}

/// A rejected insert on the last attempt and again during recovery leaves the alert pending.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn recover_lost_key_after_failed_alert(pool: PgPool) {
    let call = emergency(&pool).await;
    break_suppression(&pool, true).await;
    sqlx::query(
        "ALTER TABLE ops.alert ADD CONSTRAINT fail_key_alert
                 CHECK (kind <> 'calls.safety_key_lost')",
    )
    .execute(&pool)
    .await
    .expect("block alert");
    exhaust_key(&pool, &pool, &call).await;
    break_suppression(&pool, false).await;
    let mut db = pool.acquire().await.expect("connection");
    assert!(recover_safety_key_alerts(&mut db).await.is_err());
    sqlx::query("ALTER TABLE ops.alert DROP CONSTRAINT fail_key_alert")
        .execute(&mut *db)
        .await
        .expect("restore alerts");
    drop(db);
    check_recovery(&pool, &call).await;
}

/// L-2415: a worker that dies after taking the key leaves a dead task but no lost key.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn expired_lease_after_taken_key_needs_no_lost_alert(pool: PgPool) {
    let call = emergency(&pool).await;
    let (_, task) = last_key_attempt(&pool, &call).await;
    let id = task.id;
    run_safety_key_retry(pool.clone(), Some(&vault()), task, ts())
        .await
        .expect("key committed");
    assert_eq!(listed(&pool).await, 1);
    let later = ts() + jiff::SignedDuration::from_mins(5);
    let reaped = askhava_core::api::reap_expired(&pool, later)
        .await
        .expect("expire");
    assert_eq!(reaped, 1);
    no_handler_alert::run_check(&pool, Environment::Test, later)
        .await
        .expect("hourly check");
    let consumed: bool = sqlx::query_scalar("SELECT terminal_alerted FROM core.task WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .expect("terminal mark");
    assert!(consumed);
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = 'calls.safety_key_lost'";
    assert_eq!(count(&pool, alerts).await, 0);
}

/// L-2441: make both deliveries reach the same audit_once advisory lock before
/// allowing either to commit. A pre-lock key audit would already have run twice.
async fn release_key_mark(mut tx: sqlx::Transaction<'_, sqlx::Postgres>) {
    use std::time::Duration;

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND NOT granted
                 AND pg_backend_pid() = ANY(pg_blocking_pids(pid))",
            )
            .fetch_one(&mut *tx)
            .await
            .expect("waiters");
            if waiting == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("both deliveries reached the mark");
    tx.commit().await.expect("release mark");
}

async fn hold_key_mark(
    pool: &PgPool,
    call: &SafetyCall,
) -> sqlx::Transaction<'static, sqlx::Postgres> {
    use askhava_calls::api::SAFETY_KEY_TAKEN_ACTION;

    let mut tx = pool.begin().await.expect("lock");
    // Same lock namespace and key as ops::api::audit_once.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 21))")
        .bind(format!(
            "{SAFETY_KEY_TAKEN_ACTION}:ops.alert:{}",
            call.alert
        ))
        .execute(&mut *tx)
        .await
        .expect("hold mark");
    tx
}

async fn assert_key_audits(pool: &PgPool, call: &SafetyCall, action: &str, expected: i64) {
    use askhava_calls::api::SAFETY_KEY_TAKEN_ACTION;

    for (id, name) in [
        (call.alert, SAFETY_KEY_TAKEN_ACTION),
        (call.message, action),
    ] {
        let rows: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = $2",
        )
        .bind(id)
        .bind(name)
        .fetch_one(pool)
        .await
        .expect("audit");
        assert_eq!(rows, expected, "{name}");
    }
}

async fn simultaneous_keys(pool: &PgPool, digits: &str, action: &str) {
    let call = emergency(pool).await;
    let tx = hold_key_mark(pool, &call).await;
    queue_safety_key_retry(&mut *pool.acquire().await.expect("db"), &call, digits, ts())
        .await
        .expect("queue retry");
    let tasks = queued(pool).await;
    let h = hooks(pool);
    let url = key_url(&call);
    let params = [CALL_SID, ("Digits", digits)];
    let (answer, done, ()) = tokio::join!(
        post(&h, &url, &params),
        retry(pool, &tasks[0], 1),
        release_key_mark(tx),
    );
    assert_eq!(answer, hangup_twiml());
    assert!(done);
    assert_key_audits(pool, &call, action, 1).await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn callback_and_retry_take_an_ordinary_key_once(pool: PgPool) {
    simultaneous_keys(&pool, "2", askhava_calls::api::SAFETY_KEY_ACTION).await;
    assert_eq!(listed(&pool).await, 0);
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn callback_and_retry_take_a_nine_once(pool: PgPool) {
    simultaneous_keys(&pool, "9", askhava_calls::api::SAFETY_STOP_ACTION).await;
    assert_eq!(listed(&pool).await, 1);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM messaging.optout_event").await,
        1
    );
}

/// A failed audit after the suppression insert rolls back the mark and the
/// opt-out event. The queued retry can then take the key exactly once.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn failed_key_audit_allows_a_clean_retry(pool: PgPool) {
    let call = emergency(&pool).await;
    sqlx::query(
        "ALTER TABLE ops.audit_log ADD CONSTRAINT block_stop CHECK (action <> 'calls.safety_call_press_9')",
    )
    .execute(&pool)
    .await
    .expect("block audit");
    let answer = post(&hooks(&pool), &key_url(&call), &[CALL_SID, ("Digits", "9")]).await;
    assert_eq!(answer, hangup_twiml());
    let marks = "SELECT count(*) FROM ops.audit_log WHERE action = 'calls.safety_call_key_taken'";
    let events = "SELECT count(*) FROM messaging.optout_event";
    assert_eq!(count(&pool, marks).await, 0);
    assert_eq!(count(&pool, events).await, 0);
    assert_eq!(listed(&pool).await, 0);
    sqlx::query("ALTER TABLE ops.audit_log DROP CONSTRAINT block_stop")
        .execute(&pool)
        .await
        .expect("restore audit");
    let tasks = queued(&pool).await;
    assert_eq!(tasks.len(), 1);
    assert!(retry(&pool, &tasks[0], 1).await);
    assert_eq!(count(&pool, marks).await, 1);
    assert_eq!(count(&pool, events).await, 1);
    assert_eq!(listed(&pool).await, 1);
}

/// L-2418: reject the completion mark itself during a queued retry. No partial
/// key effects may survive. After recovery even overlapping retry deliveries
/// of that same payload commit one mark, one key audit and a revocation only for 9.
async fn failed_mark_then_overlapping_retries(
    pool: &PgPool,
    digits: &str,
    action: &str,
    stops: i64,
) {
    let call = emergency(pool).await;
    queue_safety_key_retry(&mut *pool.acquire().await.expect("db"), &call, digits, ts())
        .await
        .expect("queue retry");
    let tasks = queued(pool).await;
    assert_eq!(tasks.len(), 1);
    sqlx::query(
        "ALTER TABLE ops.audit_log ADD CONSTRAINT block_key_mark
         CHECK (action <> 'calls.safety_call_key_taken')",
    )
    .execute(pool)
    .await
    .expect("block mark");
    assert!(!retry(pool, &tasks[0], 1).await);
    assert_key_audits(pool, &call, action, 0).await;
    let events = "SELECT count(*) FROM messaging.optout_event";
    assert_eq!((listed(pool).await, count(pool, events).await), (0, 0));
    sqlx::query("ALTER TABLE ops.audit_log DROP CONSTRAINT block_key_mark")
        .execute(pool)
        .await
        .expect("allow mark");

    let tx = hold_key_mark(pool, &call).await;
    let (first, second, ()) = tokio::join!(
        retry(pool, &tasks[0], 2),
        retry(pool, &tasks[0], 3),
        release_key_mark(tx),
    );
    assert!(first && second);
    assert_key_audits(pool, &call, action, 1).await;
    assert_eq!(
        (listed(pool).await, count(pool, events).await),
        (stops, stops)
    );
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn failed_mark_then_retries_apply_nine_once(pool: PgPool) {
    failed_mark_then_overlapping_retries(&pool, "9", askhava_calls::api::SAFETY_STOP_ACTION, 1)
        .await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn failed_mark_then_retries_apply_ordinary_key_once(pool: PgPool) {
    failed_mark_then_overlapping_retries(&pool, "2", askhava_calls::api::SAFETY_KEY_ACTION, 0)
        .await;
}

/// L-2438, CALL-022: one coded receipt survives retries and the final failure.
/// Only the successful opt-out may leave the completion and applied audits.
async fn assert_stop_receipt(pool: &PgPool, call: &SafetyCall, applied: i64) {
    let receipts: Vec<(String, Uuid, String)> = sqlx::query_as(
        "SELECT subject_kind, subject_id, field FROM ops.audit_log \
         WHERE action = 'calls.safety_stop_requested'",
    )
    .fetch_all(pool)
    .await
    .expect("receipts");
    assert_eq!(
        receipts,
        [(
            "messaging.inbox".to_owned(),
            call.message,
            "key_9".to_owned()
        )]
    );
    assert_key_audits(pool, call, askhava_calls::api::SAFETY_STOP_ACTION, applied).await;
    assert_eq!(listed(pool).await, applied);
    let events = "SELECT count(*) FROM messaging.optout_event";
    assert_eq!(count(pool, events).await, applied);
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn stop_receipt_survives_exhaustion_and_recovery(pool: PgPool) {
    let call = emergency(&pool).await;
    break_suppression(&pool, true).await;
    let answer = post(&hooks(&pool), &key_url(&call), &[CALL_SID, ("Digits", "9")]).await;
    assert_eq!(answer, hangup_twiml());
    let tasks = queued(&pool).await;
    assert_eq!(tasks.len(), 1);
    assert_stop_receipt(&pool, &call, 0).await;
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = 'calls.safety_key_lost'";
    for attempt in 1..=SAFETY_KEY_RETRY_ATTEMPTS {
        assert_eq!(count(&pool, alerts).await, 0);
        assert!(!retry(&pool, &tasks[0], attempt).await);
    }
    assert_eq!(count(&pool, alerts).await, 1);
    assert_stop_receipt(&pool, &call, 0).await;
    break_suppression(&pool, false).await;
    assert!(retry(&pool, &tasks[0], 1).await);
    assert!(retry(&pool, &tasks[0], 2).await);
    assert_stop_receipt(&pool, &call, 1).await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn stop_receipt_precedes_the_phone_lookup(pool: PgPool) {
    let mut call = emergency(&pool).await;
    call.contact = Uuid::new_v4();
    let mut db = pool.acquire().await.expect("db");
    let result = askhava_calls::api::safety_key_once(&mut db, &vault(), &call, "9", ts()).await;
    assert!(result.is_err());
    assert_stop_receipt(&pool, &call, 0).await;
}

/// A receipt-only outage must never delay an otherwise deliverable opt-out.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn stop_receipt_outage_does_not_block_revocation(pool: PgPool) {
    let call = emergency(&pool).await;
    sqlx::query(
        "ALTER TABLE ops.audit_log ADD CONSTRAINT block_receipt \
         CHECK (action <> 'calls.safety_stop_requested')",
    )
    .execute(&pool)
    .await
    .expect("block receipt");
    let answer = post(&hooks(&pool), &key_url(&call), &[CALL_SID, ("Digits", "9")]).await;
    assert_eq!(answer, hangup_twiml());
    assert_eq!(listed(&pool).await, 1);
    assert_key_audits(&pool, &call, askhava_calls::api::SAFETY_STOP_ACTION, 1).await;
    assert!(queued(&pool).await.is_empty());
}
