//! The daily purge of short-lived counters, code challenges and web chat sessions.
//! Requirements: PRIV-010, CALL-025, AI-028, SEC-055, CON-022. Decisions: D-7658.
//!
//! Hermes L-1177, L-1259, L-3301, L-1241, L-1282: `privacy.short_lived_purge` runs through
//! `laftly_server::worker_registry` over a `ManualClock`, on a pool whose every connection is the
//! app role, so the migrations' grants are what lets it delete. The layer table keeps a test crate
//! off `laftly-server` (D-736), so the composition root is compiled in place, as `session_sweep.rs`
//! does. Fake data only: random IDs and digests.

use std::path::Path;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::{Clock, Lease, MIGRATOR, ManualClock, Registry, Settings, WorkerId, claim};
use laftly_intake::api::{ChatAdmit, ChatBrowser, ChatPost, admit_chat, purge_chat_sessions};
use laftly_integration::set_app_role;
use laftly_picks::api::ConfirmSettings;
use secrecy::SecretString;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the worker registry is called here")]
mod server;
use server::short_lived_purge::{SHORT_LIVED_PURGE_KIND, schedule};
use server::*;

const HOUR: SignedDuration = SignedDuration::from_hours(1);
const DAY: SignedDuration = SignedDuration::from_hours(24);

/// The purge's instant: noon of September 23, 2026 in Arizona.
fn run_at() -> Timestamp {
    "2026-09-23T19:00:00Z".parse().expect("instant")
}

fn sql_time(at: Timestamp) -> jiff_sqlx::Timestamp {
    jiff_sqlx::Timestamp::from(at)
}

/// A pool whose every connection runs as the app role.
async fn app_pool(pool: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .after_connect(|conn, _| Box::pin(async move { set_app_role(conn).await }))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app-role pool")
}

/// The registry the `worker` binary runs, from dev stand-in settings, on `clock`.
fn registry(clock: Arc<dyn Clock>, name: &str) -> Registry {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("d7658-{name}"));
    std::fs::create_dir_all(&dir).expect("storage dir");
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        (
            "LAFTLY_DATABASE_URL",
            "postgres://fake@localhost/fake".into(),
        ),
        (
            "LAFTLY_STORAGE_BASE_URL",
            format!("file://{}", dir.display()),
        ),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-for-d7658-not-a-real-key".into(),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let stream =
        offdb_stream::OffDbStream::from_settings(&settings, pairs.clone(), clock).expect("stream");
    worker_registry(&settings, stream, (None, ConfirmSettings::default()), pairs).expect("registry")
}

/// Queues the purge a day before `at` and runs what is due at `at` as the worker would, on `app`.
async fn purge_day(app: &PgPool, at: Timestamp, name: &str) {
    let clock = Arc::new(ManualClock::new(at - DAY));
    let mut conn = app.acquire().await.expect("conn");
    for _ in 0..2 {
        schedule(&mut conn, clock.now()).await.expect("seed");
    }
    drop(conn);
    assert_eq!(pending(app).await, 1, "seeded once per day");
    clock.advance(DAY);
    let registry = registry(clock.clone(), name);
    let owner = WorkerId::new(app).await.expect("worker");
    let tasks = claim(app, owner, clock.now(), SignedDuration::from_secs(60), 50)
        .await
        .expect("claim");
    assert_eq!(tasks.len(), 1, "one purge a day");
    for task in tasks {
        registry
            .run(app, &*clock, owner, task, Lease::WORKER)
            .await
            .expect("run");
    }
}

/// The purges that wait.
async fn pending(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1 AND done_at IS NULL")
        .bind(SHORT_LIVED_PURGE_KIND)
        .fetch_one(pool)
        .await
        .expect("pending")
}

/// The one text column `sql` reads, in order.
async fn names(pool: &PgPool, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql)
        .fetch_all(pool)
        .await
        .expect("names")
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

/// One row in each count table: a PIN try and a refused LINK of Arizona day `day`, a call's try
/// recorded at `at` and an AI budget named `key` last used at `at`.
async fn counts(pool: &PgPool, (key, day): (&str, &str), at: Timestamp) {
    for sql in [
        "INSERT INTO calls.pin_try (caller_digest, key_version, pool_number, az_day, tries) \
         VALUES (sha256(gen_random_uuid()::text::bytea), 1, '+19285550190', $1::date, 2)",
        "INSERT INTO calls.link_reply_refusal (key_version, digest, az_day, refused) \
         VALUES (1, sha256(gen_random_uuid()::text::bytea), $1::date, 3)",
    ] {
        sqlx::query(sql).bind(day).execute(pool).await.expect(sql);
    }
    sqlx::query(
        "INSERT INTO calls.pin_call (call_sid, try_no, today_before, recorded_at) \
         VALUES ('CA' || replace(gen_random_uuid()::text, '-', ''), 1, 0, $1)",
    )
    .bind(sql_time(at))
    .execute(pool)
    .await
    .expect("call try");
    sqlx::query("INSERT INTO ai.call_budget (key, used, last_used_at) VALUES ($1, 5, $2)")
        .bind(key)
        .bind(sql_time(at))
        .execute(pool)
        .await
        .expect("budget");
}

/// L-1177, L-1259, L-3301 (PRIV-010, CALL-025, AI-028): the app role's daily run deletes a count of
/// the eighth Arizona day back and keeps the seventh and today's; a call's try and an AI budget go
/// an hour past 7 days and stay an hour before. A second run deletes nothing, and each run queues
/// the next day's once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn counts_are_kept_7_days_and_then_deleted(pool: PgPool) {
    let at = run_at();
    for (key, day, age) in [
        ("day:live:2026-09-23", "2026-09-23", HOUR),
        ("day:kept:2026-09-16", "2026-09-16", DAY * 7 - HOUR),
        ("day:gone:2026-09-15", "2026-09-15", DAY * 7 + HOUR),
        ("job:gone", "2026-01-01", DAY * 200),
    ] {
        counts(&pool, (key, day), at - age).await;
    }
    let app = app_pool(&pool).await;
    for run in ["first", "second"] {
        purge_day(&app, at, &format!("counts-{run}")).await;
        for sql in [
            "SELECT az_day::text FROM calls.pin_try ORDER BY az_day",
            "SELECT az_day::text FROM calls.link_reply_refusal ORDER BY az_day",
        ] {
            assert_eq!(
                names(&pool, sql).await,
                ["2026-09-16", "2026-09-23"],
                "{run}"
            );
        }
        let tries = "SELECT count(*) FROM calls.pin_call";
        assert_eq!(count(&pool, tries).await, 2, "{run}");
        let keys = "SELECT key FROM ai.call_budget ORDER BY key";
        assert_eq!(
            names(&pool, keys).await,
            ["day:kept:2026-09-16", "day:live:2026-09-23"],
            "{run}"
        );
        assert_eq!(pending(&pool).await, 1, "tomorrow's run waits, once");
        sqlx::query("DELETE FROM core.task")
            .execute(&pool)
            .await
            .expect("clear the queue for the second run");
    }
}

/// L-1177: the Arizona day decides, not the UTC one: at 11 p.m. in Arizona, already the next UTC
/// day, the seventh Arizona day back stays, and an hour later it goes. A batch smaller than the
/// table takes every old row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_arizona_day_decides_and_batches_reach_every_row(pool: PgPool) {
    let late: Timestamp = "2026-09-24T06:00:00Z".parse().expect("instant");
    for n in 0..5 {
        counts(&pool, (&format!("job:{n}"), "2026-09-16"), late).await;
    }
    let app = app_pool(&pool).await;
    let purge = laftly_calls::api::purge_counts;
    assert_eq!(purge(&app, late, 2).await, Ok(0));
    assert_eq!(
        purge(&app, late + HOUR, 2).await,
        Ok(10),
        "tries and refusals"
    );
    assert_eq!(purge(&app, late + HOUR, 2).await, Ok(0));
    let budgets = laftly_ai::api::purge_budgets;
    assert!(matches!(budgets(&app, late + DAY * 8, 2).await, Ok(5)));
    assert!(matches!(budgets(&app, late + DAY * 8, 2).await, Ok(0)));
}

/// L-1241 (PRIV-010, SEC-055, PRIV-011): a code challenge goes 30 days after it was made, used or
/// not, one of a finished "Delete my data" included; a younger one and a live one stay as they are.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn code_challenges_are_kept_30_days(pool: PgPool) {
    let at = run_at();
    for (purpose, age, used) in [
        ("homeowner_signin", SignedDuration::from_mins(5), false),
        ("data_copy", DAY * 30 - HOUR, false),
        ("data_delete", DAY * 30 + HOUR, true),
        ("homeowner_signin", DAY * 31, false),
    ] {
        sqlx::query(
            "INSERT INTO portals.code_challenge (purpose, subject_id, sent_at, used_at, tries) \
             VALUES ($1, gen_random_uuid(), $2, CASE WHEN $3 THEN $2 END, 4)",
        )
        .bind(purpose)
        .bind(sql_time(at - age))
        .bind(used)
        .execute(&pool)
        .await
        .expect("challenge");
    }
    let app = app_pool(&pool).await;
    let left = "SELECT purpose || ' ' || tries FROM portals.code_challenge ORDER BY id";
    for run in ["first", "second"] {
        purge_day(&app, at, &format!("codes-{run}")).await;
        let kept = ["homeowner_signin 4", "data_copy 4"];
        assert_eq!(names(&pool, left).await, kept, "{run}");
        sqlx::query("DELETE FROM core.task")
            .execute(&pool)
            .await
            .expect("clear the queue for the second run");
    }
    let purge = laftly_portals::api::purge_challenges;
    assert_eq!(
        purge(&app, at + DAY * 31, 1).await,
        Ok(2),
        "one row a batch"
    );
}

/// A web chat session with key `key` started at `at`; answers its ID.
async fn session(pool: &PgPool, key: &str, at: Timestamp) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO intake.web_chat_session (key_digest, browser_digest, request_source, \
         started_at) VALUES (sha256($1::bytea), sha256('browser'), 'web', $2) RETURNING id",
    )
    .bind(key.as_bytes())
    .bind(sql_time(at))
    .fetch_one(pool)
    .await
    .expect("session")
}

/// The consent record of web chat session `session`, on a request that names the session as its
/// first message, as a page with no message ID opens it; answers the record's ID.
async fn consent_of(pool: &PgPool, session: Uuid, at: Timestamp) -> Uuid {
    sqlx::query_scalar(
        "WITH h AS (INSERT INTO intake.homeowner (contact_id, created_at) \
           VALUES (gen_random_uuid(), $2) RETURNING id), \
         c AS (INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
           consent_template, consent_sent_at, opened_at) SELECT h.id, 'en', $1, \
           'consent_web', $2, $2 FROM h RETURNING id, homeowner_id) \
         INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, \
           web_chat_session, consent_version, consented_at) \
         SELECT c.homeowner_id, c.id, 'web_chat', $1, 'con_031.v1', $2 FROM c RETURNING id",
    )
    .bind(session)
    .bind(sql_time(at))
    .fetch_one(pool)
    .await
    .expect("consent record")
}

/// Each session left: its ID and whether it still has a key and a browser digest.
async fn sessions(pool: &PgPool) -> Vec<(Uuid, bool, bool)> {
    sqlx::query_as(
        "SELECT id, key_digest IS NOT NULL, browser_digest IS NOT NULL \
         FROM intake.web_chat_session ORDER BY started_at DESC, id",
    )
    .fetch_all(pool)
    .await
    .expect("sessions")
}

/// L-1282 (PRIV-010, CON-022): a session goes 7 days after it started; one a consent record names
/// keeps its row, so the record's evidence still points at something, and loses both digests; one an
/// hour younger keeps everything. A second run changes nothing, and once the consent record itself
/// is purged the next run deletes the cleared session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_chat_sessions_are_kept_7_days(pool: PgPool) {
    let at = run_at();
    let (young, old) = (at - DAY * 7 + HOUR, at - DAY * 7 - HOUR);
    let kept = session(&pool, "young", young).await;
    session(&pool, "old", old).await;
    let named = session(&pool, "named", old - HOUR).await;
    let record = consent_of(&pool, named, old).await;
    let app = app_pool(&pool).await;
    let left = vec![(kept, true, true), (named, false, false)];
    purge_day(&app, at, "chats").await;
    assert_eq!(sessions(&pool).await, left);
    assert_eq!(
        purge_chat_sessions(&app, at, 1).await,
        Ok(0),
        "a second run"
    );
    assert_eq!(sessions(&pool).await, left);
    let names_it = "SELECT count(*) FROM intake.consent_record r \
                    JOIN intake.web_chat_session s ON s.id = r.web_chat_session";
    assert_eq!(count(&pool, names_it).await, 1);
    sqlx::query("DELETE FROM intake.consent_record WHERE id = $1")
        .bind(record)
        .execute(&pool)
        .await
        .expect("the five-year purge");
    assert_eq!(purge_chat_sessions(&app, at, 1).await, Ok(1));
    assert_eq!(sessions(&pool).await, vec![(kept, true, true)]);
    let request = "SELECT first_inbox_id::text FROM intake.conversation";
    let first = named.to_string();
    assert_eq!(names(&pool, request).await, [first], "the request stays");
}

/// Several old sessions, named and unnamed, all go through batches of one row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn small_batches_reach_every_old_session(pool: PgPool) {
    let at = run_at();
    for n in 0..3 {
        session(&pool, &format!("plain-{n}"), at - DAY * 8).await;
        let named = session(&pool, &format!("named-{n}"), at - DAY * 8).await;
        consent_of(&pool, named, at - DAY * 8).await;
    }
    let app = app_pool(&pool).await;
    assert_eq!(purge_chat_sessions(&app, at, 1).await, Ok(6));
    let left = sessions(&pool).await;
    assert_eq!(left.len(), 3);
    assert!(left.iter().all(|(_, key, browser)| !key && !browser));
}

async fn post(db: &mut PgConnection, key: &SecretString, at: Timestamp) -> ChatAdmit {
    let browser = ChatBrowser {
        proof: "fake-browser-proof",
        ip: None,
        live: false,
    };
    let message = ChatPost::Message(Uuid::new_v4());
    admit_chat(db, key, browser, (message, None, at))
        .await
        .expect("admit")
}

/// L-1282 (SEC-042, D-6342): a purge during a chat changes nothing for it, and after the week the
/// same page's key opens a new session, never the old one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_live_chat_goes_on_through_a_purge(pool: PgPool) {
    let at = run_at();
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("conn");
    let key = SecretString::from("fake-page-key");
    assert_eq!(post(&mut db, &key, at).await, ChatAdmit::Go);
    let first = sessions(&pool).await;
    let soon = at + SignedDuration::from_mins(30);
    assert_eq!(purge_chat_sessions(&app, soon, 5).await, Ok(0));
    assert_eq!(post(&mut db, &key, soon).await, ChatAdmit::Go);
    assert_eq!(sessions(&pool).await, first, "the same session");
    let later = at + DAY * 7 + HOUR;
    assert_eq!(post(&mut db, &key, later).await, ChatAdmit::Fresh);
    assert_eq!(purge_chat_sessions(&app, later, 5).await, Ok(1));
    assert_eq!(post(&mut db, &key, later).await, ChatAdmit::Go);
    let second = sessions(&pool).await;
    assert_eq!(second.len(), 1);
    assert_ne!(second[0].0, first[0].0, "a new session");
}

/// D-7658: a purge that cannot delete from one table still runs that module's other tables and the
/// other modules, leaves the next day's run queued, and stays unfinished for its retry.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn one_failing_module_does_not_stop_the_others(pool: PgPool) {
    let at = run_at();
    counts(&pool, ("job:gone", "2026-01-01"), at - DAY * 9).await;
    session(&pool, "old", at - DAY * 9).await;
    sqlx::query("REVOKE DELETE ON calls.pin_try FROM laftly_app")
        .execute(&pool)
        .await
        .expect("revoke");
    let app = app_pool(&pool).await;
    purge_day(&app, at, "one-fails").await;
    assert_eq!(count(&pool, "SELECT count(*) FROM calls.pin_try").await, 1);
    let same_module = "SELECT (SELECT count(*) FROM calls.pin_call) \
                       + (SELECT count(*) FROM calls.link_reply_refusal)";
    assert_eq!(count(&pool, same_module).await, 0, "calls' other tables");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM ai.call_budget").await,
        0,
        "the others ran"
    );
    assert_eq!(sessions(&pool).await, Vec::new());
    assert_eq!(pending(&pool).await, 2, "the retry and tomorrow's run");
}

/// D-7658: a row stored before the migrations gave its table a time ages from the day they ran, so
/// the first purge never deletes it.
#[sqlx::test(migrations = false)]
async fn rows_from_before_the_migration_age_from_its_day(pool: PgPool) {
    MIGRATOR.run_to(263, &pool).await.expect("before 0265");
    for sql in [
        "INSERT INTO calls.pin_call (call_sid, try_no, today_before) \
         VALUES ('CA' || repeat('a', 32), 1, 0)",
        "INSERT INTO ai.call_budget (key, used) VALUES ('day:old:2026-01-01', 1)",
    ] {
        sqlx::query(sql).execute(&pool).await.expect(sql);
    }
    MIGRATOR.run(&pool).await.expect("the rest");
    let app = app_pool(&pool).await;
    let ran = Timestamp::now();
    let calls = laftly_calls::api::purge_counts;
    let budgets = laftly_ai::api::purge_budgets;
    for (at, gone) in [(ran + DAY * 6, 0), (ran + DAY * 8, 1)] {
        assert_eq!(calls(&app, at, 10).await, Ok(gone));
        assert!(matches!(budgets(&app, at, 10).await, Ok(n) if n == gone));
    }
}

/// D-7658: the production worker queues the first run when it starts.
#[test]
fn the_worker_seeds_the_purge() {
    let worker = include_str!("../../../app/server/src/bin/worker.rs");
    assert!(worker.contains("short_lived_purge::schedule(&mut conn, now)"));
}
