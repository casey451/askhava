//! T906; TD-INT-65, INT-038 (D-6062, D-6087, D-6090, D-6102). Fake data only.
//! Real concurrent PostgreSQL sessions; observe lock waits, never sleep.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::rules::{AgeStop, Inbound, Settings};
use laftly_intake::api::{
    JobStart, Opened, RawReply, Reply, TextIn, answer_close, begin_job, receive_raw_reply,
    stop_if_under_18,
};
use laftly_jobs::api::{JobStatus, current};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
const LEAK: &str = "my kitchen sink is leaking under the cabinet";

/// Fixed fake clock.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_793_000_000 + minute * 60).expect("time")
}

/// Fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x57), &key(0x58), &url).expect("vault")
}

/// Fake contact with a reserved 555 phone.
async fn contact(db: &mut Db, n: u8) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(format!("+192855501{n:02}"))),
        name: Some(SecretString::from("Zelda Canary".to_owned())),
        address: Some(SecretString::from("12 Test St".to_owned())),
        ..NewContact::default()
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// A deterministic inbound ID for replay.
fn text(who: Uuid, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(who.as_u128() ^ (0x899_0000 + minute as u128)),
        contact: who,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: words.contains("gas"),
            ai_spanish: None,
        },
        received_at: at(minute),
    }
}

/// Real raw-reply entry used by the SMS route.
async fn reply(db: &mut Db, msg: &TextIn<'_>) -> Reply {
    let raw = SecretString::from(msg.inbound.words.to_owned());
    let v = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &v,
    };
    receive_raw_reply(db, &secret(), (msg, keys), (Settings::default(), &[]))
        .await
        .expect("reply")
}

/// A real open request before a descriptive message has opened a job.
async fn request(db: &mut Db, who: Uuid, minute: i64) -> Uuid {
    let Reply::Handled(got) = reply(db, &text(who, "plumbing", minute)).await else {
        panic!("first reply");
    };
    let req = got.conversation.expect("request");
    assert_eq!(
        count(
            db,
            "SELECT count(*) FROM intake.request_job WHERE conversation_id = $1",
            req
        )
        .await,
        0,
    );
    req
}

/// Real job creation.
async fn job(db: &mut Db, req: Uuid, trade: &str, minute: i64) -> Uuid {
    let start = JobStart {
        conversation: req,
        words: LEAK,
        emergency: false,
        trade,
        at: at(minute),
    };
    let Opened::Created(id) = begin_job(db, &start).await.expect("job") else {
        panic!("new job");
    };
    id
}

/// Scalar count for a single fake identifier.
async fn count(db: &mut Db, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(&mut **db)
        .await
        .expect("count")
}

/// Seed an answer that is not a job link.
async fn answer(db: &mut Db, req: Uuid) {
    sqlx::query("INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) VALUES ($1, 'how_soon', 'today', now())")
        .bind(req)
        .execute(&mut **db)
        .await
        .expect("answer");
}

/// Read all remaining answer rows.
async fn answers(db: &mut Db, req: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1",
        req,
    )
    .await
}

/// Count age replies independently of the returned queue handle.
async fn age_replies(db: &mut Db, who: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id = 'under_18'",
        who,
    )
    .await
}

/// Read durable close state.
async fn closed(db: &mut Db, req: Uuid) -> bool {
    sqlx::query_scalar("SELECT closed_at IS NOT NULL FROM intake.conversation WHERE id = $1")
        .bind(req)
        .fetch_one(&mut **db)
        .await
        .expect("closed")
}

/// Seed a historical close with the same removal of job links as the real closer.
async fn historical_close(db: &mut Db, req: Uuid) {
    for sql in [
        "UPDATE intake.conversation SET closed_at = opened_at WHERE id = $1",
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1 AND question_id LIKE 'job.%'",
    ] {
        sqlx::query(sql)
            .bind(req)
            .execute(&mut **db)
            .await
            .expect("historical close");
    }
    assert!(closed(db, req).await);
}

/// Test-only status fixture; not an operation under test.
async fn status(db: &mut Db, id: Uuid, value: JobStatus) {
    sqlx::query("UPDATE jobs.job SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(value.code())
        .execute(&mut **db)
        .await
        .expect("status fixture");
}

/// Assert the public stop result, including a replay of a closed request.
async fn stop(db: &mut Db, who: Uuid, req: Uuid, words: &str, minute: i64, tier: AgeStop) {
    let msg = text(who, words, minute);
    let got = stop_if_under_18(db, &secret(), &msg, req, false)
        .await
        .expect("stop");
    assert_eq!(got.map(|(s, _)| s), Some(tier));
}

use laftly_jobs::api::move_to;
use laftly_ops::api::{Actor, alerts_to_push, record_push};
use sqlx::{Acquire, PgPool};
use std::time::{Duration, Instant};

/// Get the backend PID before spawning the operation.
async fn pid(db: &mut Db) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **db)
        .await
        .expect("pid")
}

/// Observe B waiting on A, not an unrelated lock. Deadline includes diagnostics (F26).
async fn wait_blocked(pool: &PgPool, a: i32, b: i32) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let waiting: bool = sqlx::query_scalar(
            "SELECT $1 = ANY(pg_blocking_pids($2)) AND EXISTS (SELECT 1 FROM pg_locks WHERE pid = $2 AND NOT granted AND locktype IN ('transactionid', 'tuple'))",
        )
        .bind(a)
        .bind(b)
        .fetch_one(pool)
        .await
        .expect("lock wait");
        if waiting {
            return;
        }
        if Instant::now() >= deadline {
            let locks: Vec<String> = sqlx::query_scalar(
                "SELECT row_to_json(l)::text FROM pg_locks l WHERE pid IN ($1, $2)",
            )
            .bind(a)
            .bind(b)
            .fetch_all(pool)
            .await
            .expect("lock diagnostics");
            panic!("no observed wait: {locks:?}");
        }
        tokio::task::yield_now().await;
    }
}

/// A bounded join, not a sleep.
async fn finish<T>(task: tokio::task::JoinHandle<T>) -> T {
    tokio::time::timeout(Duration::from_secs(10), task)
        .await
        .expect("race deadline")
        .expect("task")
}

/// Check durable final request state and under-13 purge, including non-vacuous answer fixture.
async fn settled(db: &mut Db, req: Uuid, who: Uuid) {
    assert!(closed(db, req).await);
    assert_eq!(answers(db, req).await, 0);
    assert_eq!(age_replies(db, who).await, 1);
    let fields: (bool, bool, bool) = sqlx::query_as(
        "SELECT name IS NULL, address IS NULL, phone IS NOT NULL FROM privacy.contact WHERE id = $1",
    )
    .bind(who)
    .fetch_one(&mut **db)
    .await
    .expect("vault fields");
    assert_eq!(fields, (true, true, true));
}

/// Both lock orders for the real closer and the age stop.
async fn closer_race(pool: PgPool, stop_first: bool) {
    let mut a = pool.acquire().await.expect("A");
    let mut b = pool.acquire().await.expect("B");
    let (ap, bp) = (pid(&mut a).await, pid(&mut b).await);
    let who = contact(&mut a, 41).await;
    let req = request(&mut a, who, 0).await;
    let j = job(&mut a, req, "plumbing", 1).await;
    answer(&mut a, req).await;
    let mut tx = a.begin().await.expect("outer A");
    if stop_first {
        let got = stop_if_under_18(&mut tx, &secret(), &text(who, "I'm 11", 10), req, false)
            .await
            .expect("stop");
        assert!(got.is_some());
    } else {
        answer_close(&mut tx, &secret(), &text(who, "CLOSE ALL", 10))
            .await
            .expect("close");
    }
    let task = tokio::spawn(async move {
        if stop_first {
            let (_, queued) = answer_close(&mut b, &secret(), &text(who, "CLOSE ALL", 11))
                .await
                .expect("close");
            assert!(queued.is_none());
        } else {
            stop(&mut b, who, req, "I'm 11", 11, AgeStop::Under13).await;
        }
    });
    wait_blocked(&pool, ap, bp).await;
    tx.commit().await.expect("commit A");
    finish(task).await;
    settled(&mut a, req, who).await;
    assert!(current(&mut a, j).await.expect("job").status.is_final());
}

/// Closer first; stop waits.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_close_then_the_stop_still_purges(pool: PgPool) {
    closer_race(pool, false).await;
}

/// Stop first; closer waits.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_the_stop_then_a_close_finds_it_closed(pool: PgPool) {
    closer_race(pool, true).await;
}

/// Begin or split reads open before A commits the stop; B must re-read after the wait.
async fn begin_race(pool: PgPool, split: bool) {
    let mut a = pool.acquire().await.expect("A");
    let mut b = pool.acquire().await.expect("B");
    let (ap, bp) = (pid(&mut a).await, pid(&mut b).await);
    let who = contact(&mut a, 42).await;
    let req = request(&mut a, who, 0).await;
    answer(&mut a, req).await;
    let mut tx = a.begin().await.expect("outer A");
    let got = stop_if_under_18(&mut tx, &secret(), &text(who, "I'm 11", 10), req, false)
        .await
        .expect("stop");
    assert!(got.is_some());
    let task = tokio::spawn(async move {
        let start = JobStart {
            conversation: req,
            words: LEAK,
            emergency: false,
            trade: "plumbing",
            at: at(11),
        };
        if split {
            laftly_intake::api::split_request(&mut b, "SPLIT", &start)
                .await
                .expect("split")
        } else {
            begin_job(&mut b, &start).await.expect("begin")
        }
    });
    wait_blocked(&pool, ap, bp).await;
    tx.commit().await.expect("commit A");
    assert_eq!(finish(task).await, Opened::Refused);
    settled(&mut a, req, who).await;
    no_job_opened(&mut a, req).await;
}

/// The refused begin or split left no job link, no `job_id` and no job at all.
async fn no_job_opened(a: &mut Db, req: Uuid) {
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM intake.request_job WHERE conversation_id = $1",
            req
        )
        .await,
        0,
    );
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM intake.conversation WHERE id = $1 AND job_id IS NOT NULL",
            req,
        )
        .await,
        0,
    );
    let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs.job")
        .fetch_one(&mut **a)
        .await
        .expect("all jobs");
    assert_eq!(jobs, 0);
}

/// Job creation waits on stop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_begin_job_waiting_on_the_stop_opens_no_job(pool: PgPool) {
    begin_race(pool, false).await;
}

/// Job creation waits on stop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_split_request_waiting_on_the_stop_opens_no_job(pool: PgPool) {
    begin_race(pool, true).await;
}

/// Drive a real guarded move against the stop while the job row is locked.
async fn moved_race(pool: PgPool, from: JobStatus, to: JobStatus, other: bool) {
    let mut a = pool.acquire().await.expect("A");
    let mut b = pool.acquire().await.expect("B");
    let (ap, bp) = (pid(&mut a).await, pid(&mut b).await);
    let who = contact(&mut a, 43).await;
    let first = request(&mut a, who, 0).await;
    let j = job(&mut a, first, "plumbing", 1).await;
    let req = if other {
        historical_close(&mut a, first).await;
        request(&mut a, who, 3).await
    } else {
        first
    };
    answer(&mut a, req).await;
    status(&mut a, j, from).await;
    let mut tx = a.begin().await.expect("outer A");
    assert!(
        move_to(&mut tx, j, (from, to), at(5), Actor::System)
            .await
            .expect("move")
            .applied()
            .is_some(),
    );
    // I06: the cancellation session sees the old, eligible committed status while A holds the move.
    assert_eq!(
        current(&mut b, j).await.expect("committed job").status,
        from
    );
    assert_eq!(
        current(&mut tx, j).await.expect("uncommitted job").status,
        to
    );
    let task = tokio::spawn(async move {
        let (words, tier) = if other {
            ("I'm 15", AgeStop::Under18)
        } else {
            ("I'm 11", AgeStop::Under13)
        };
        stop(&mut b, who, req, words, 10, tier).await;
    });
    wait_blocked(&pool, ap, bp).await;
    tx.commit().await.expect("commit A");
    finish(task).await;
    assert_moved_race(&mut a, (req, who, j), to, other).await;
}

/// Check the original moved-race outcomes after both transactions have committed.
async fn assert_moved_race(
    db: &mut Db,
    (req, who, j): (Uuid, Uuid, Uuid),
    to: JobStatus,
    other: bool,
) {
    assert!(closed(db, req).await);
    assert_eq!(age_replies(db, who).await, 1);
    if other {
        assert_eq!(current(db, j).await.expect("paid").status, to);
        assert_eq!(alerts(db, j).await, 0);
    } else {
        settled(db, req, who).await;
        assert_eq!(
            current(db, j).await.expect("job").status.code(),
            "cancelled"
        );
        assert_eq!(
            count(
                db,
                "SELECT count(*) FROM core.task WHERE kind = 'calls.close_line' AND payload->>'job' = $1::uuid::text AND payload->>'reason' = 'cancelled'",
                j,
            )
            .await,
            1,
        );
    }
}

/// Read after race Open → QuotesReady.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_moved_on_cancel_is_read_again(pool: PgPool) {
    moved_race(pool, JobStatus::Open, JobStatus::QuotesReady, false).await;
}

/// Read after race QuotesReady → AwaitingConfirm.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_quotes_ready_to_awaiting_confirm_cycle_is_cancelled_on_the_re_read(
    pool: PgPool,
) {
    moved_race(
        pool,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
        false,
    )
    .await;
}

/// Read after race AwaitingConfirm → PaymentPending.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_job_on_another_request_turned_paid_is_left(pool: PgPool) {
    moved_race(
        pool,
        JobStatus::AwaitingConfirm,
        JobStatus::PaymentPending,
        true,
    )
    .await;
}

/// Count just the open alert for this job with its exact severity and subject kind.
async fn alerts(db: &mut Db, j: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM ops.alert WHERE kind = 'intake.age_stop_job_open' AND subject_kind = 'jobs.job' AND subject_id = $1 AND severity = 'high' AND resolved_at IS NULL",
        j,
    )
    .await
}

/// F23/F24: count each attempted UPDATE before acquiring its target row lock.
/// A row trigger suppresses cancels; a statement trigger gates the last retry for a real peer move.
async fn refuse_cancel(db: &mut Db, last: Option<JobStatus>) {
    sqlx::query("CREATE SEQUENCE public.t906_attempts")
        .execute(&mut **db)
        .await
        .expect("sequence");
    sqlx::query("CREATE TABLE public.t906_config (last_n bigint)")
        .execute(&mut **db)
        .await
        .expect("config table");
    let n = last.map(|_| i64::try_from(JobStatus::ALL.len() + 1).expect("n"));
    sqlx::query("INSERT INTO public.t906_config (last_n) VALUES ($1)")
        .bind(n)
        .execute(&mut **db)
        .await
        .expect("config");
    sqlx::query("CREATE FUNCTION public.t906_count() RETURNS trigger LANGUAGE plpgsql AS $$ DECLARE n bigint; target bigint; BEGIN IF current_setting('t906.peer', true) IS DISTINCT FROM 'yes' THEN n := nextval('public.t906_attempts'); SELECT last_n INTO target FROM public.t906_config; IF n = target THEN PERFORM pg_advisory_xact_lock(90665); END IF; END IF; RETURN NULL; END $$")
        .execute(&mut **db)
        .await
        .expect("counter function");
    sqlx::query("CREATE TRIGGER t906_count BEFORE UPDATE ON jobs.job FOR EACH STATEMENT EXECUTE FUNCTION public.t906_count()")
        .execute(&mut **db)
        .await
        .expect("counter trigger");
    sqlx::query("CREATE FUNCTION public.t906_refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.status = 'cancelled' AND OLD.status <> 'cancelled' THEN RETURN NULL; END IF; RETURN NEW; END $$")
        .execute(&mut **db)
        .await
        .expect("refusal function");
    sqlx::query("CREATE TRIGGER t906_refuse BEFORE UPDATE ON jobs.job FOR EACH ROW EXECUTE FUNCTION public.t906_refuse()")
        .execute(&mut **db)
        .await
        .expect("refusal trigger");
}

/// F23: a real committed peer move on the last attempt, outside the losing move's savepoint.
/// The statement trigger waits before locking the target row; the sequence signals the peer.
async fn last_move(pool: &PgPool, j: Uuid, last: JobStatus) -> tokio::task::JoinHandle<()> {
    let mut tx = pool.begin().await.expect("peer transaction");
    sqlx::query("SET LOCAL t906.peer = 'yes'")
        .execute(&mut *tx)
        .await
        .expect("peer marker");
    sqlx::query("SELECT pg_advisory_xact_lock(90665)")
        .execute(&mut *tx)
        .await
        .expect("peer barrier");
    tokio::spawn(async move {
        let deadline = Instant::now() + Duration::from_secs(10);
        let target = i64::try_from(JobStatus::ALL.len() + 1).expect("n");
        loop {
            let n: i64 = sqlx::query_scalar("SELECT last_value FROM public.t906_attempts")
                .fetch_one(&mut *tx)
                .await
                .expect("peer counter");
            if n == target {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "last retry was never reached: {n}"
            );
            tokio::task::yield_now().await;
        }
        let moved =
            sqlx::query("UPDATE jobs.job SET status = $2 WHERE id = $1 AND status = 'open'")
                .bind(j)
                .bind(last.code())
                .execute(&mut *tx)
                .await
                .expect("peer status change");
        assert_eq!(moved.rows_affected(), 1);
        tx.commit().await.expect("commit peer move");
    })
}

/// The first attempt is not a retry (draft reading of F24).
async fn attempts(db: &mut Db) -> i64 {
    sqlx::query_scalar("SELECT last_value FROM public.t906_attempts")
        .fetch_one(&mut **db)
        .await
        .expect("attempts")
}

/// Prepare one run-out job and a second request only for the other-request case.
async fn run_out(
    db: &mut Db,
    pool: &PgPool,
    last: Option<JobStatus>,
    other: bool,
    tier: AgeStop,
) -> (Uuid, Uuid, Uuid) {
    let who = contact(db, 44).await;
    let first = request(db, who, 0).await;
    let j = job(db, first, "plumbing", 1).await;
    let req = if other {
        historical_close(db, first).await;
        request(db, who, 3).await
    } else {
        first
    };
    answer(db, req).await;
    status(db, j, JobStatus::Open).await;
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs.job")
        .fetch_one(&mut **db)
        .await
        .expect("job count");
    assert_eq!(total, 1);
    refuse_cancel(db, last).await;
    let peer = match last {
        Some(status) => Some(last_move(pool, j, status).await),
        None => None,
    };
    let words = match tier {
        AgeStop::Under13 => "I'm 11",
        AgeStop::Under18 => "I'm 15",
    };
    stop(db, who, req, words, 10, tier).await;
    if let Some(peer) = peer {
        finish(peer).await;
    }
    match tier {
        AgeStop::Under13 => settled(db, req, who).await,
        AgeStop::Under18 => {
            assert!(closed(db, req).await);
            assert_eq!(age_replies(db, who).await, 1);
            let kept = count(
                db,
                "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'how_soon'",
                req,
            ).await;
            assert_eq!(kept, 1, "ages 13 to 17 keep the intake answer");
        }
    }
    let retries = JobStatus::ALL.len() as i64;
    assert_eq!(attempts(db).await - 1, retries);
    (who, req, j)
}

/// F24 run-out retry bound.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_retries_run_out_the_stop_commits_with_one_alert(pool: PgPool) {
    let mut db = pool.acquire().await.expect("test db");
    let (_, _, j) = run_out(&mut db, &pool, None, false, AgeStop::Under13).await;
    assert_eq!(
        current(&mut db, j).await.expect("job").status.code(),
        "open"
    );
    assert_eq!(alerts(&mut db, j).await, 1);
}

/// D-6090 replay while alert open.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_the_same_inbound_again_raises_no_second_alert(pool: PgPool) {
    let mut db = pool.acquire().await.expect("test db");
    let (who, req, j) = run_out(&mut db, &pool, None, false, AgeStop::Under13).await;
    assert_eq!(alerts(&mut db, j).await, 1);
    stop(&mut db, who, req, "I'm 11", 10, AgeStop::Under13).await;
    assert_eq!(alerts(&mut db, j).await, 1);
    assert_eq!(age_replies(&mut db, who).await, 1);
}

/// F23 last retry changes eligibility.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_job_final_at_the_last_retry_raises_none(pool: PgPool) {
    let mut db = pool.acquire().await.expect("test db");
    let (_, _, j) = run_out(
        &mut db,
        &pool,
        Some(JobStatus::Closed),
        false,
        AgeStop::Under13,
    )
    .await;
    assert_eq!(
        current(&mut db, j).await.expect("job").status.code(),
        "closed"
    );
    assert_eq!(alerts(&mut db, j).await, 0);
}

/// INT-038, F23: ages 13 to 17 leave a potentially paid job on another request alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_job_payment_pending_on_another_request_at_the_last_retry_raises_none(
    pool: PgPool,
) {
    let mut db = pool.acquire().await.expect("test db");
    let (_, _, j) = run_out(
        &mut db,
        &pool,
        Some(JobStatus::PaymentPending),
        true,
        AgeStop::Under18,
    )
    .await;
    assert_eq!(
        current(&mut db, j).await.expect("job").status.code(),
        "payment_pending"
    );
    assert_eq!(alerts(&mut db, j).await, 0);
}

/// INT-038, F23: under 13 the same job still requires cancellation. If the final
/// attempt loses the race, the purge commits and the open job needs one alert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_under_13_payment_pending_on_another_request_at_the_last_retry_alerts(
    pool: PgPool,
) {
    let mut db = pool.acquire().await.expect("test db");
    let (_, _, j) = run_out(
        &mut db,
        &pool,
        Some(JobStatus::PaymentPending),
        true,
        AgeStop::Under13,
    )
    .await;
    assert_eq!(
        current(&mut db, j).await.expect("job").status,
        JobStatus::PaymentPending
    );
    assert_eq!(alerts(&mut db, j).await, 1);
}

/// F23 last retry changes eligibility.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_a_job_payment_pending_on_the_stopped_request_at_the_last_retry_alerts(
    pool: PgPool,
) {
    let mut db = pool.acquire().await.expect("test db");
    let (_, _, j) = run_out(
        &mut db,
        &pool,
        Some(JobStatus::PaymentPending),
        false,
        AgeStop::Under13,
    )
    .await;
    assert_eq!(
        current(&mut db, j).await.expect("job").status.code(),
        "payment_pending"
    );
    assert_eq!(alerts(&mut db, j).await, 1);
}

/// D-6087 push at once and dedupe.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_the_alert_pushes_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("test db");
    let (_, _, j) = run_out(&mut db, &pool, None, false, AgeStop::Under13).await;
    let pushed = alerts_to_push(&mut db, at(20)).await.expect("push read");
    let matching: Vec<_> = pushed
        .iter()
        .filter(|a| a.kind == "intake.age_stop_job_open" && a.subject_id == Some(j))
        .collect();
    assert_eq!(matching.len(), 1);
    let id = matching[0].id;
    record_push(&mut db, id, at(20)).await.expect("record push");
    assert!(
        !alerts_to_push(&mut db, at(21))
            .await
            .expect("push read")
            .iter()
            .any(|a| a.id == id)
    );
}

/// Order dispatch in-flight reply.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_an_order_dispatch_reply_waiting_on_the_stop_queues_nothing(pool: PgPool) {
    let mut a = pool.acquire().await.expect("A");
    let mut b = pool.acquire().await.expect("B");
    let (ap, bp) = (pid(&mut a).await, pid(&mut b).await);
    let who = contact(&mut a, 45).await;
    let req = request(&mut a, who, 0).await;
    answer(&mut a, req).await;
    let before = count(
        &mut a,
        "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1",
        who,
    )
    .await;
    let mut tx = a.begin().await.expect("outer A");
    let got = stop_if_under_18(&mut tx, &secret(), &text(who, "I'm 11", 10), req, false)
        .await
        .expect("stop");
    assert!(got.is_some());
    let task = tokio::spawn(async move {
        let _ = reply(&mut b, &text(who, "plumbing", 11)).await;
    });
    wait_blocked(&pool, ap, bp).await;
    tx.commit().await.expect("commit A");
    finish(task).await;
    settled(&mut a, req, who).await;
    assert_eq!(
        count(
            &mut a,
            "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1",
            who
        )
        .await,
        before + 1,
    );
    assert_eq!(
        count(
            &mut a,
            "SELECT count(*) FROM intake.request_job WHERE conversation_id = $1",
            req
        )
        .await,
        0,
    );
}

/// D-6521: a carrier reply waits behind either the age stop or the ordinary closer.
async fn closed_carrier_race(
    pool: &PgPool,
    db: &mut Db,
    (who, req): (Uuid, Uuid),
    (words, under_13, minute): (&'static str, bool, i64),
) -> Reply {
    let mut b = pool.acquire().await.expect("B");
    let (ap, bp) = (pid(db).await, pid(&mut b).await);
    let mut tx = db.begin().await.expect("outer A");
    if under_13 {
        let got = stop_if_under_18(&mut tx, &secret(), &text(who, "I'm 11", minute), req, false)
            .await
            .expect("stop");
        assert!(got.is_some());
    } else {
        answer_close(&mut tx, &secret(), &text(who, "CLOSE ALL", minute))
            .await
            .expect("close");
    }
    let before = reply_rows(&mut tx, who).await;
    let task = tokio::spawn(async move { reply(&mut b, &text(who, words, minute + 1)).await });
    wait_blocked(pool, ap, bp).await;
    tx.commit().await.expect("commit A");
    let got = finish(task).await;
    assert!(closed(db, req).await);
    if words == "DONE" && matches!(&got, Reply::Handled(_)) {
        assert_eq!(reply_rows(db, who).await, before);
    }
    got
}

/// Snapshot rows affected by ordinary intake dispatch, including the closer's own writes.
async fn reply_rows(db: &mut sqlx::PgConnection, who: Uuid) -> (i64, i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1), (SELECT count(*) FROM intake.intake_answer a JOIN intake.conversation c ON c.id = a.conversation_id JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1), (SELECT count(*) FROM intake.consent_record r JOIN intake.homeowner h ON h.id = r.homeowner_id WHERE h.contact_id = $1), (SELECT count(*) FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1)")
        .bind(who)
        .fetch_one(db)
        .await
        .expect("reply rows")
}

/// Count the sender's queued messages, independent of the returned reply.
async fn outbox(db: &mut Db, who: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1",
        who,
    )
    .await
}

/// D-6521, CON-005: web-only consent fixture, without creating a second consent record.
async fn web_only(db: &mut Db, req: Uuid) {
    let changed = sqlx::query("UPDATE intake.consent_record SET channel = 'web_chat', inbox_id = NULL, web_chat_session = $2 WHERE conversation_id = $1 AND channel = 'sms'")
        .bind(req)
        .bind(Uuid::new_v4())
        .execute(&mut **db)
        .await
        .expect("web-only fixture");
    assert_eq!(changed.rows_affected(), 1);
}

/// D-6766, CON-005: `settled` for a web-only request: the stop queues no SMS age text.
async fn settled_web_only(db: &mut Db, req: Uuid, who: Uuid) {
    assert!(closed(db, req).await);
    assert_eq!(answers(db, req).await, 0);
    assert_eq!(age_replies(db, who).await, 0);
    let fields: (bool, bool, bool) = sqlx::query_as(
        "SELECT name IS NULL, address IS NULL, phone IS NOT NULL FROM privacy.contact WHERE id = $1",
    )
    .bind(who)
    .fetch_one(&mut **db)
    .await
    .expect("vault fields");
    assert_eq!(fields, (true, true, true));
}

/// TD-INT-65, INT-038, CON-005: stale first carrier text cannot add consent or intake.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_first_carrier_text_waiting_on_stop_keeps_web_only_consent(pool: PgPool) {
    let mut db = pool.acquire().await.expect("A");
    let who = contact(&mut db, 46).await;
    let req = request(&mut db, who, 0).await;
    web_only(&mut db, req).await;
    answer(&mut db, req).await;
    let before = outbox(&mut db, who).await;
    closed_carrier_race(&pool, &mut db, (who, req), ("plumbing", true, 10)).await;
    settled_web_only(&mut db, req, who).await;
    assert_eq!(outbox(&mut db, who).await, before);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.request_job WHERE conversation_id = $1",
            req
        )
        .await,
        0
    );
    assert_eq!(count(&mut db, "SELECT count(*) FROM intake.consent_record WHERE conversation_id = $1 AND channel = 'sms'", req).await, 0);
    assert_eq!(count(&mut db, "SELECT count(*) FROM intake.consent_record WHERE conversation_id = $1 AND channel = 'web_chat'", req).await, 1);
}

/// TD-INT-65, INT-002, INT-004, INT-038: a 911 match is not discarded on a close.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_safety_text_waiting_on_stop_is_screened_as_first_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("A");
    let who = contact(&mut db, 47).await;
    let req = request(&mut db, who, 0).await;
    answer(&mut db, req).await;
    let got = closed_carrier_race(&pool, &mut db, (who, req), ("gas smell", true, 10)).await;
    let Reply::Handled(handled) = got else {
        panic!("safety reply");
    };
    assert_eq!(
        handled.texts.first().expect("safety").template,
        "emergency_911"
    );
    settled(&mut db, req, who).await;
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.emergency_event WHERE conversation_id = $1",
            req
        )
        .await,
        0
    );
    assert_eq!(count(&mut db, "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id = 'emergency_911'", who).await, 1);
}

/// TD-INT-65, INT-002, INT-038, PRIV-007: emergency before the explicit age stop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_safety_and_age_waiting_on_closer_purge_all_requests(pool: PgPool) {
    let mut db = pool.acquire().await.expect("A");
    let who = contact(&mut db, 48).await;
    let req = request(&mut db, who, 0).await;
    let j = job(&mut db, req, "plumbing", 1).await;
    answer(&mut db, req).await;
    let got =
        closed_carrier_race(&pool, &mut db, (who, req), ("gas smell, I'm 11", false, 10)).await;
    let Reply::Handled(handled) = got else {
        panic!("safety reply");
    };
    assert_eq!(
        handled.texts.first().expect("safety").template,
        "emergency_911"
    );
    assert_eq!(handled.texts.last().expect("age").template, "under_18");
    settled(&mut db, req, who).await;
    assert!(current(&mut db, j).await.expect("job").status.is_final());
    assert_eq!(count(&mut db, "SELECT count(*) FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1 AND c.closed_at IS NULL", who).await, 0);
    assert_eq!(count(&mut db, "SELECT count(*) FROM intake.intake_answer a JOIN intake.conversation c ON c.id = a.conversation_id JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1", who).await, 0);
}

/// A connected job on an older request, either due or too recent for a check-in.
async fn connected_fixture(db: &mut Db, who: Uuid, due: bool) -> Uuid {
    let old = request(db, who, 0).await;
    let j = job(db, old, "plumbing", 1).await;
    let path = [
        JobStatus::Intake,
        JobStatus::Open,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
        JobStatus::PaymentPending,
        JobStatus::Connected,
    ];
    let minute = if due { 2 } else { 4 * 24 * 60 - 1 };
    for pair in path.windows(2) {
        let moved = move_to(db, j, (pair[0], pair[1]), at(minute), Actor::System).await;
        assert!(moved.expect("connected fixture").applied().is_some());
    }
    historical_close(db, old).await;
    j
}

/// TD-INT-65, JOB-015: check-in is still offered first on a stale ordinary reply.
async fn done_race(pool: PgPool, due: bool) {
    let mut db = pool.acquire().await.expect("A");
    let who = contact(&mut db, 49).await;
    let j = connected_fixture(&mut db, who, due).await;
    let minute = 4 * 24 * 60;
    let req = request(&mut db, who, minute).await;
    job(&mut db, req, "plumbing", minute + 1).await;
    let got = closed_carrier_race(&pool, &mut db, (who, req), ("DONE", false, minute + 2)).await;
    let recorded = count(&mut db, "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'jobs.check_in_answer' AND field = 'day3_done'", j).await;
    if due {
        assert_eq!(got, Reply::CheckedIn(j));
        assert_eq!(recorded, 1);
        assert_eq!(
            current(&mut db, j).await.expect("done").status.code(),
            "done"
        );
    } else {
        let Reply::Handled(handled) = got else {
            panic!("dropped reply");
        };
        assert!(handled.texts.is_empty());
        assert!(handled.conversation.is_none());
        assert_eq!(recorded, 0);
        assert_eq!(
            current(&mut db, j).await.expect("connected").status.code(),
            "connected"
        );
        assert_eq!(count(&mut db, "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND inbox_id IS NOT NULL AND question_id = 'heard'", req).await, 0);
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_done_waiting_on_closer_is_recorded(pool: PgPool) {
    done_race(pool, true).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_done_without_due_check_in_is_dropped(pool: PgPool) {
    done_race(pool, false).await;
}

/// A verified chat with its raw-reply question open, using a test-only session fixture.
async fn chat_fixture(db: &mut Db, who: Uuid, req: Uuid, key: &SecretString) {
    let session = laftly_intake::api::start_chat(db, key, None, at(0))
        .await
        .expect("chat");
    sqlx::query("UPDATE intake.web_chat_session SET contact_id = $1, conversation_id = $2, verified_at = now(), code_sent_at = now() WHERE id = $3")
        .bind(who).bind(req).bind(session).execute(&mut **db).await.expect("verified fixture");
    sqlx::query("INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) VALUES ($1, 'name_address_asked', 'asked', now())")
        .bind(req).execute(&mut **db).await.expect("raw reply fixture");
}

/// TD-INT-65, D-6521, D-6832: a chat reply never enters `reply_in` (carrier only), so it takes
/// none of that path's locks or outbox writes; its one homeowner wait is the chat turn's own
/// (`web_chat::still_open`, homeowner then request), and it ends as a page answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_65_chat_reply_never_enters_reply_in(pool: PgPool) {
    use laftly_intake::api::{ChatAnswer, ChatIn, chat_raw_message};
    let mut a = pool.acquire().await.expect("A");
    let mut b = pool.acquire().await.expect("B");
    let who = contact(&mut a, 50).await;
    let req = request(&mut a, who, 0).await;
    let key = SecretString::from("test-only-chat-key".to_owned());
    web_only(&mut a, req).await;
    chat_fixture(&mut a, who, req, &key).await;
    sqlx::query("UPDATE intake.consent_record SET web_chat_session = (SELECT id FROM intake.web_chat_session WHERE conversation_id = $1) WHERE conversation_id = $1")
        .bind(req).execute(&mut *a).await.expect("web consent on this session");
    let before = outbox(&mut a, who).await;
    let (ap, bp) = (pid(&mut a).await, pid(&mut b).await);
    let mut tx = a.begin().await.expect("homeowner transaction");
    sqlx::query("SELECT id FROM intake.homeowner WHERE contact_id = $1 FOR UPDATE")
        .bind(who)
        .fetch_one(&mut *tx)
        .await
        .expect("homeowner lock");
    let task = tokio::spawn(async move {
        let msg = ChatIn {
            message_id: Uuid::new_v4(),
            words: "gas smell",
            received_at: at(10),
        };
        let raw = SecretString::from(msg.words.to_owned());
        let v = vault();
        let raw = RawReply {
            raw: &raw,
            vault: &v,
        };
        chat_raw_message(
            &mut b,
            (&secret(), &key),
            (&msg, (raw, &[])),
            Settings::default(),
        )
        .await
        .expect("chat reply")
    });
    wait_blocked(&pool, ap, bp).await;
    tx.rollback().await.expect("release lock");
    let got = finish(task).await;
    assert!(matches!(got, ChatAnswer::Page(_)));
    assert_eq!(outbox(&mut a, who).await, before);
}
