//! Every message about a job carries the same quote-page link until it is shut off on purpose.
//! Requirements: SEC-037, PICK-010, PICK-011, PICK-028. Decisions: D-7605.
//!
//! `live_or_issue` gives back the job's live token; a revoked, replaced or old-key one never comes
//! back; senders racing for one job end with one shared token; and through the real job-text
//! sender the first link still opens after a second linked text is queued. Fake data only.

use std::sync::Arc;
use std::time::Duration;

use askhava_core::api::{IdSecret, LinkToken, ManualClock, brand};
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    JobStart, JobText, JobTextKeys, JobTextStep, Opened, TextIn, begin_job, job_text_step,
    receive_text,
};
use askhava_jobs::api::quote_token::{TokenError, issue, live_or_issue, resolve, revoke};
use askhava_jobs::api::{JobStatus, create, current, move_to};
use askhava_ops::api::Actor;
use askhava_portals::api::quote_page_routes;
use askhava_privacy::api::{NewContact, Vault, store_contact};
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tokio::task::JoinHandle;
use tower::ServiceExt;

/// 10:00 in Arizona, inside the texting window.
fn day() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("instant")
}

fn text_secret() -> SecretString {
    SecretString::from("fake-id-secret-for-tests-00000001".to_owned())
}

fn secret() -> IdSecret {
    IdSecret::new(1, text_secret()).expect("secret")
}

/// The secret after an `ID_SECRET` change, as `version`.
fn rotated(version: u16) -> IdSecret {
    let key = SecretString::from("fake-id-secret-for-tests-00000002".to_owned());
    IdSecret::new(version, key).expect("secret")
}

async fn new_job(db: &mut PgConnection) -> Uuid {
    create(db, day(), false, Actor::System).await.expect("job")
}

async fn link(db: &mut PgConnection, key: &IdSecret, job: Uuid) -> LinkToken {
    live_or_issue(db, key, job, day()).await.expect("token")
}

/// How many token rows `job` has, and how many `quote_token_issued` audit rows.
async fn counts(db: &mut PgConnection, job: Uuid) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM jobs.quote_token WHERE job_id = $1), \
         (SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 \
          AND action = 'quote_token_issued')",
    )
    .bind(job)
    .fetch_one(db)
    .await
    .expect("counts")
}

/// What `GET /q/<token>` answers at `now`.
async fn opens(pool: &PgPool, token: &LinkToken, now: Timestamp) -> StatusCode {
    let request = Request::get(format!("/q/{}", token.as_str()))
        .header(header::HOST, "askhava.test")
        .body(Body::empty())
        .expect("request");
    quote_page_routes(pool.clone(), Arc::new(ManualClock::new(now)) as _)
        .oneshot(request)
        .await
        .expect("response")
        .status()
}

/// SEC-037, PICK-010: a second message gets the first one's token, writing nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_second_message_carries_the_same_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let job = new_job(&mut db).await;
    let first = link(&mut db, &secret(), job).await;
    assert_eq!(link(&mut db, &secret(), job).await, first);
    assert_eq!(resolve(&mut db, &first).await, Ok(Some(job)));
    assert_eq!(counts(&mut db, job).await, (1, 1));
    let other = new_job(&mut db).await;
    assert_ne!(link(&mut db, &secret(), other).await, first);
}

/// SEC-037, TD-SEC-16: a link shut off or replaced on purpose stays dead; the next message
/// carries a new one after a revoke, and the replacement after an explicit issue.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_link_shut_off_on_purpose_never_comes_back(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let job = new_job(&mut db).await;
    let first = link(&mut db, &secret(), job).await;
    assert_eq!(revoke(&mut db, job, day()).await, Ok(true));
    let second = link(&mut db, &secret(), job).await;
    assert_ne!(second, first);
    let third = issue(&mut db, &secret(), job, day()).await.expect("issue");
    assert_eq!(link(&mut db, &secret(), job).await, third);
    for dead in [&first, &second] {
        assert_eq!(resolve(&mut db, dead).await, Ok(None));
    }
    assert_eq!(resolve(&mut db, &third).await, Ok(Some(job)));
}

/// SEC-037: after an `ID_SECRET` change, under a new version or the same one, the next message
/// issues a token under the new key and revokes the old row; later messages reuse the new one.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_changed_secret_replaces_the_link_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    for version in [1, 2] {
        let job = new_job(&mut db).await;
        let old = link(&mut db, &secret(), job).await;
        let new = link(&mut db, &rotated(version), job).await;
        assert_ne!(new, old, "version {version}");
        assert_eq!(link(&mut db, &rotated(version), job).await, new);
        assert_eq!(resolve(&mut db, &old).await, Ok(None));
        assert_eq!(resolve(&mut db, &new).await, Ok(Some(job)));
        assert_eq!(counts(&mut db, job).await, (2, 2));
    }
}

/// Starts a message for `job` on its own connection.
fn sender(pool: &PgPool, key: IdSecret, job: Uuid) -> JoinHandle<Result<LinkToken, TokenError>> {
    let pool = pool.clone();
    tokio::spawn(async move {
        let mut db = pool.acquire().await.expect("db");
        live_or_issue(&mut db, &key, job, day()).await
    })
}

/// Waits, up to 10 seconds, until a session in this test's database waits on a lock.
async fn until_blocked(pool: &PgPool) {
    for _ in 0..200 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity \
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .expect("activity");
        if waiting > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no session waited on a lock");
}

/// SEC-037: two first messages at once; the one that loses the one-live-token race returns the
/// winner's token instead of failing, and issues its own when the winner rolls back.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn the_loser_of_a_first_issue_race_shares_the_winners_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    for commits in [true, false] {
        let job = new_job(&mut db).await;
        let mut first = pool.begin().await.expect("tx");
        let won = link(&mut first, &secret(), job).await;
        let second = sender(&pool, secret(), job);
        until_blocked(&pool).await;
        if commits {
            first.commit().await.expect("commit");
        } else {
            first.rollback().await.expect("rollback");
        }
        let got = second.await.expect("join").expect("token");
        assert_eq!(got == won, commits);
        assert_eq!(resolve(&mut db, &got).await, Ok(Some(job)));
        assert_eq!(counts(&mut db, job).await, (1, 1));
    }
}

/// SEC-037: a message that waited while another session replaced the live row returns that
/// replacement; it never revokes it. Once for an explicit issue, once for a changed secret.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_message_waiting_on_a_replacement_never_revokes_it(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    for key in [secret(), rotated(2)] {
        let job = new_job(&mut db).await;
        let old = link(&mut db, &secret(), job).await;
        let mut first = pool.begin().await.expect("tx");
        let new = if key.version() == 1 {
            issue(&mut first, &key, job, day()).await.expect("issue")
        } else {
            link(&mut first, &key, job).await
        };
        let second = sender(&pool, key, job);
        until_blocked(&pool).await;
        first.commit().await.expect("commit");
        assert_eq!(second.await.expect("join"), Ok(new.clone()));
        assert_eq!(resolve(&mut db, &new).await, Ok(Some(job)));
        assert_eq!(resolve(&mut db, &old).await, Ok(None));
        assert_eq!(counts(&mut db, job).await, (2, 2));
    }
}

/// SEC-037: a message that waited on a revoke carries a new link, never the revoked one.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_message_waiting_on_a_revoke_gets_a_new_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let job = new_job(&mut db).await;
    let old = link(&mut db, &secret(), job).await;
    let mut first = pool.begin().await.expect("tx");
    assert_eq!(revoke(&mut first, job, day()).await, Ok(true));
    let second = sender(&pool, secret(), job);
    until_blocked(&pool).await;
    first.commit().await.expect("commit");
    let new = second.await.expect("join").expect("token");
    assert_ne!(new, old);
    assert_eq!(resolve(&mut db, &old).await, Ok(None));
    assert_eq!(resolve(&mut db, &new).await, Ok(Some(job)));
}

/// PICK-011: a message sent after the job closed carries the same link and doesn't extend it: it
/// opens until 30 days after the close.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_closed_jobs_link_still_ends_30_days_after_the_close(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let job = new_job(&mut db).await;
    let token = link(&mut db, &secret(), job).await;
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::Cancelled),
    ] {
        let moved = move_to(&mut db, job, step, day(), Actor::System).await;
        assert!(moved.expect("move").applied().is_some());
    }
    let end = day() + SignedDuration::from_hours(30 * 24);
    let last = end - SignedDuration::from_secs(1);
    let late = live_or_issue(&mut db, &secret(), job, last).await;
    assert_eq!(late, Ok(token.clone()));
    assert_eq!(opens(&pool, &token, last).await, StatusCode::OK);
    assert_eq!(opens(&pool, &token, end).await, StatusCode::NOT_FOUND);
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x54), &key(0x64), &url).expect("vault")
}

/// A homeowner who texted in and has a job with quotes ready.
async fn quotes_ready(db: &mut PgConnection) -> Uuid {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from("+19285550141".to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let words = "my kitchen sink is leaking under the cabinet";
    let msg = TextIn {
        inbox_id: Uuid::new_v4(),
        contact: store_contact(db, &vault(), &new).await.expect("contact"),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: day(),
    };
    let handled = receive_text(db, &text_secret(), &msg, Settings::default()).await;
    let start = JobStart {
        conversation: handled.expect("open").conversation.expect("request"),
        words,
        emergency: false,
        trade: "plumbing",
        at: day(),
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, day(), Actor::System).await;
        assert!(moved.expect("move").applied().is_some());
    }
    job
}

/// Sends `template` through the job-text step, marks it accepted by the carrier and returns the
/// token its link carried.
async fn sent_link(
    db: &mut PgConnection,
    (job, version): (Uuid, i32),
    (template, values): (&'static str, serde_json::Value),
) -> LinkToken {
    let text = JobText {
        job,
        version,
        template,
        values,
    };
    let keys = JobTextKeys::new(secret(), text_secret(), vault());
    let step = job_text_step(db, &keys, &text, day()).await;
    let Ok(JobTextStep::Queued(row)) = step else {
        panic!("{template} queued: {step:?}");
    };
    let body: String = sqlx::query_scalar("SELECT body FROM messaging.outbox WHERE id = $1")
        .bind(row.outbox_id)
        .fetch_one(&mut *db)
        .await
        .expect("body");
    sqlx::query(
        "UPDATE messaging.outbox SET status = 'sent', sent_at = now(), body = NULL, \
         provider_sid = 'SM11111111111111111111111111111111' WHERE id = $1",
    )
    .bind(row.outbox_id)
    .execute(db)
    .await
    .expect("carrier accepted");
    let prefix = format!("https://{}/q/", brand().domain());
    let (_, rest) = body.split_once(&prefix).expect("quote link");
    LinkToken::parse(rest.get(..64).expect("token")).expect("token")
}

/// SEC-037, PICK-010, TXT-016, TXT-042: the link in her first-quote text still opens her page
/// after the all-quotes-in text goes, and both texts carry the same link.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn her_first_link_still_opens_after_the_next_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let job = quotes_ready(&mut db).await;
    let version = current(&mut db, job).await.expect("job").version;
    let one = ("first_quote", serde_json::json!({"job": 1001}));
    let first = sent_link(&mut db, (job, version), one).await;
    assert_eq!(opens(&pool, &first, day()).await, StatusCode::OK);
    let counts = serde_json::json!({"job": 1001, "quoted": 2, "count": 3});
    let second = sent_link(&mut db, (job, version), ("all_quotes_in", counts)).await;
    assert_eq!(second, first);
    assert_eq!(opens(&pool, &first, day()).await, StatusCode::OK);
}
