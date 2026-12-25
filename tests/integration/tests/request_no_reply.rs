//! T719 / TD-INT-56 (INT-019, INT-049, QH-001, JOB-005; D-4441, D-6037).
//! Fake data only. Drive raw replies, then claim the real request wait via the production registry.
//! Discover the persisted wait by request ID and step, not an invented handler name.
use laftly_catalog::api::load_embedded;
use laftly_intake::api::{NO_REPLY_KIND, hear};
use laftly_integration::set_app_role;
use laftly_messaging::api::{RevokeChannel, suppress};
use laftly_quotes::api::{NOT_UPDATE_TEXTS, UPDATE_TEXTS};
const REMIND: &str = "request_reminder";
const CLOSE: &str = "request_closed_no_reply";
const LINKS: &str = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 AND question_id LIKE 'job.%'";
const AUDITS: &str = "SELECT count(*) FROM ops.audit_log WHERE subject_id=$1";
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{Handled, RawReply, Reply, TextIn, receive_raw_reply};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
/// A fake ID secret matching the worker fixture.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-000".to_owned())
}
/// Fake vault keys matching the worker fixture.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0), &key(4), &url).expect("vault")
}
/// A fixed Arizona instant.
fn az(s: &str) -> Timestamp {
    s.parse().expect("instant")
}
/// The fake homeowner's stored contact.
async fn contact(db: &mut PgConnection, n: u32) -> Uuid {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(format!("+1928555{n:04}"))),
        email: None,
        address: None,
        onsite_contact: None,
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}
/// An inbound turn, with a unique fake message ID.
fn msg(her: Uuid, words: &str, at: Timestamp, id: u128) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(id),
        contact: her,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at,
    }
}
/// The real raw-reply entry, returning its queued template IDs.
async fn post(
    db: &mut PgConnection,
    her: Uuid,
    words: &str,
    at: Timestamp,
    id: u128,
) -> Vec<&'static str> {
    post_named(db, her, (words, at, id), &[]).await
}
/// [`post`] with the businesses' public names, so a LIST on a quoted job can be answered.
async fn post_named(
    db: &mut PgConnection,
    her: Uuid,
    (words, at, id): (&str, Timestamp, u128),
    names: &[(Uuid, String)],
) -> Vec<&'static str> {
    let input = msg(her, words, at, id);
    let raw = SecretString::from(words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    match receive_raw_reply(db, &secret(), (&input, keys), (Settings::default(), names))
        .await
        .expect("reply")
    {
        Reply::Handled(Handled { texts, .. }) | Reply::NameAddress(_, Handled { texts, .. }) => {
            texts.iter().map(|q| q.template).collect()
        }
        Reply::Listed(texts) => texts.iter().map(|q| q.template).collect(),
        _ => panic!("expected handled reply"),
    }
}
/// The newest request for this contact.
async fn request(db: &mut PgConnection, her: Uuid) -> Uuid {
    sqlx::query_scalar("SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1 ORDER BY c.opened_at DESC LIMIT 1")
        .bind(her).fetch_one(db).await.expect("request")
}
/// An ID-scoped scalar count; SQL must be a literal.
async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}
use laftly_core::api::{
    Clock, Lease, ManualClock, Outcome, Registry, Settings as CoreSettings, WorkerId, claim,
};
use laftly_picks::api::ConfirmSettings;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
/// The production composition root, as in task_registry.rs.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only worker registration is needed")]
mod server;
use server::*;
/// Ten distinct fake numbers in the 555-01xx fiction range.
const NUMBERS: &str = "+19285550100,+19285550101,+19285550102,+19285550103,+19285550104,\
+19285550105,+19285550106,+19285550107,+19285550108,+19285550109";

/// Stand-in settings in dev that turn every conditional registration on.
fn stand_in_pairs(storage: &Path) -> Vec<(String, String)> {
    let base = format!("file://{}", storage.display());
    let pairs = [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        (
            "LAFTLY_DATABASE_URL",
            "postgres://fake@localhost/fake".into(),
        ),
        ("LAFTLY_STORAGE_BASE_URL", base),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-not-a-real-key-000".into(),
        ),
        ("VAULT_KEY", format!("1:{}=", "A".repeat(43))),
        ("VAULT_INDEX_KEY", format!("1:{}BAQ=", "BAQE".repeat(10))),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000".into(),
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token".into()),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001".into(),
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "10".into()),
        ("LAFTLY_MASKED_NUMBERS", NUMBERS.into()),
    ];
    pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// The registry the `worker` binary runs, built by the same function from stand-in settings.
fn production_registry(clock: Arc<dyn Clock>) -> Registry {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("t10-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("storage dir");
    let pairs = stand_in_pairs(&dir);
    let settings = CoreSettings::from_pairs(pairs.clone()).expect("settings");
    let stream =
        offdb_stream::OffDbStream::from_settings(&settings, pairs.clone(), clock).expect("stream");
    let texts = job_text_keys(&settings, &stream.id_secret, pairs.clone())
        .expect("keys")
        .map(Arc::new);
    let parts = (texts, ConfirmSettings::default());
    worker_registry(&settings, stream, parts, pairs).expect("registry")
}

/// Claims and runs only the selected persisted task through the production registry.
async fn run_task(pool: &PgPool, id: i64, now: Timestamp) {
    let clock = Arc::new(ManualClock::new(now));
    let registry = production_registry(clock.clone());
    let owner = WorkerId::new(pool).await.expect("worker");
    let tasks = claim(pool, owner, now, Lease::WORKER.length, 1000)
        .await
        .expect("claim");
    let mut selected = None;
    for task in tasks {
        if task.id == id {
            selected = Some(task);
        } else {
            // Isolated test database: return unrelated work without consuming its attempt.
            sqlx::query("UPDATE core.task SET lease_owner=NULL, lease_until=NULL, attempts=attempts-1 WHERE id=$1")
                .bind(task.id).execute(pool).await.expect("release unrelated claim");
        }
    }
    let task = selected.expect("selected due task");
    assert_eq!(
        registry
            .run(pool, clock.as_ref(), owner, task, Lease::WORKER)
            .await
            .expect("run"),
        Outcome::Done
    );
}
/// Replays a completed task by making the same durable row claimable again.
async fn replay_task(pool: &PgPool, id: i64, now: Timestamp) {
    sqlx::query(
        "UPDATE core.task SET done_at = NULL, lease_owner = NULL, lease_until = NULL WHERE id = $1",
    )
    .bind(id)
    .execute(pool)
    .await
    .expect("replay row");
    run_task(pool, id, now).await;
}
/// Create a request without a job, through a real carrier text.
async fn open(db: &mut PgConnection, first: &str, from: Timestamp) -> (Uuid, Uuid) {
    load_embedded(db).await.expect("catalog");
    set_app_role(db).await.expect("app role");
    let her = contact(db, 173).await;
    post(db, her, first, from, 0x719001).await;
    let req = request(db, her).await;
    assert_eq!(count(db, LINKS, req).await, 0, "no job yet");
    (her, req)
}
/// Locate actual request wait tasks by their ID-only payload and step, independent of kind naming.
async fn steps(db: &mut PgConnection, req: Uuid, step: &str) -> Vec<(i64, jiff_sqlx::Timestamp)> {
    sqlx::query_as("SELECT id,run_at FROM core.task WHERE payload->>'step'=$2 AND NOT (payload ? 'job') AND EXISTS (SELECT 1 FROM jsonb_each_text(payload) p WHERE p.value=$1::uuid::text) ORDER BY run_at,id")
        .bind(req).bind(step).fetch_all(db).await.expect("waits")
}
/// A single task at an exact due instant; duplicated generations fail here.
async fn due(db: &mut PgConnection, req: Uuid, step: &str, at: Timestamp) -> i64 {
    let ids: Vec<_> = steps(db, req, step)
        .await
        .into_iter()
        .filter(|(_, time)| time.to_jiff() == at)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(ids.len(), 1, "one wait at the required instant");
    ids[0]
}
/// Counts or reads the two request-level outbox texts by recipient and key.
async fn bodies(db: &mut PgConnection, her: Uuid, template: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT body FROM messaging.outbox WHERE recipient_id=$1 AND template_id=$2 ORDER BY id",
    )
    .bind(her)
    .bind(template)
    .fetch_all(db)
    .await
    .expect("texts")
}
/// Actual closed timestamp, if any.
async fn closed(db: &mut PgConnection, req: Uuid) -> Option<Timestamp> {
    let time: Option<jiff_sqlx::Timestamp> =
        sqlx::query_scalar("SELECT closed_at FROM intake.conversation WHERE id=$1")
            .bind(req)
            .fetch_one(db)
            .await
            .expect("request");
    time.map(|t| t.to_jiff())
}
/// No request wait text has been queued.
async fn nothing(db: &mut PgConnection, her: Uuid) {
    assert!(bodies(db, her, REMIND).await.is_empty());
    assert!(bodies(db, her, CLOSE).await.is_empty());
}
/// Exact 24h/72h schedule from a two-word trade before ZIP, replay both real handlers.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_two_word_before_zip_reminder_and_close_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let remind_at = from + SignedDuration::from_hours(24);
    let close_at = from + SignedDuration::from_hours(72);
    let remind = due(&mut db, req, "remind", remind_at).await;
    let close = due(&mut db, req, "close", close_at).await;
    nothing(&mut db, her).await;
    let baseline = count(&mut db, AUDITS, req).await;
    run_task(&pool, remind, remind_at).await;
    replay_task(&pool, remind, remind_at).await;
    assert_eq!(bodies(&mut db, her, REMIND).await.len(), 1);
    assert!(closed(&mut db, req).await.is_none());
    run_task(&pool, close, close_at).await;
    replay_task(&pool, close, close_at).await;
    assert_eq!(closed(&mut db, req).await, Some(close_at));
    let texts = bodies(&mut db, her, CLOSE).await;
    assert_eq!(texts.len(), 1);
    assert!(texts[0].ends_with("Text us any time and we'll start again."));
    assert_eq!(count(&mut db, AUDITS, req).await, baseline + 1);
    assert_close_audit(&mut db, req).await;
    assert_eq!(count(&mut db, LINKS, req).await, 0);
}
/// TD-INT-69 (INT-019, INT-025, D-7635): a request with no job whose 911 text waits for SAFE is
/// reminded of that, not of her last question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_a_request_in_a_hold_is_reminded_of_safe(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "I smell something like rotten eggs", from).await;
    let remind_at = from + SignedDuration::from_hours(24);
    let remind = due(&mut db, req, "remind", remind_at).await;
    run_task(&pool, remind, remind_at).await;
    assert!(bodies(&mut db, her, REMIND).await.is_empty());
    assert_eq!(
        bodies(&mut db, her, "safe_reminder").await,
        ["Laftly: Your request is waiting. Reply SAFE when everyone is safe."]
    );
}
/// TD-INT-69 (INT-019, INT-025, D-7649): a second hold in one request is a new wait with a reminder of
/// its own, once, though SAFE expired the first hold's.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_each_hold_of_a_request_is_reminded_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "I smell something like rotten eggs", from).await;
    let sent = "SELECT count(*) FROM messaging.outbox WHERE template_id = 'safe_reminder' \
                AND subject_ids[1] = $1";
    let remind_at = from + SignedDuration::from_hours(24);
    let remind = due(&mut db, req, "remind", remind_at).await;
    run_task(&pool, remind, remind_at).await;
    replay_task(&pool, remind, remind_at).await;
    assert_eq!(count(&mut db, sent, req).await, 1);
    let safe_at = remind_at + SignedDuration::from_mins(5);
    post(&mut db, her, "we're safe", safe_at, 0x764901).await;
    let gas_at = remind_at + SignedDuration::from_mins(10);
    post(&mut db, her, "I smell gas again", gas_at, 0x764902).await;
    // The wait SAFE started finds the hazard after it and starts the one that counts.
    let stale_at = safe_at + SignedDuration::from_hours(24);
    let stale = due(&mut db, req, "remind", stale_at).await;
    run_task(&pool, stale, stale_at).await;
    let again_at = gas_at + SignedDuration::from_hours(24);
    let again = due(&mut db, req, "remind", again_at).await;
    run_task(&pool, again, again_at).await;
    replay_task(&pool, again, again_at).await;
    assert_eq!(count(&mut db, sent, req).await, 2, "one for each hold");
    let waiting = "SELECT count(*) FROM messaging.outbox WHERE template_id = 'safe_reminder' \
                   AND subject_ids[1] = $1 AND status = 'queued'";
    assert_eq!(count(&mut db, waiting, req).await, 1);
}
/// A no-trade request after its ZIP has a new wait from the heard ZIP, not the opening instant.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_no_trade_after_zip_restarts_wait(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "can you help me out today", from).await;
    let reply = from + SignedDuration::from_hours(1);
    post(&mut db, her, "86403", reply, 0x719002).await;
    assert_eq!(count(&mut db, LINKS, req).await, 0);
    let old = due(
        &mut db,
        req,
        "remind",
        from + SignedDuration::from_hours(24),
    )
    .await;
    let new = due(
        &mut db,
        req,
        "remind",
        reply + SignedDuration::from_hours(24),
    )
    .await;
    let old_close = due(&mut db, req, "close", from + SignedDuration::from_hours(72)).await;
    let new_close = due(
        &mut db,
        req,
        "close",
        reply + SignedDuration::from_hours(72),
    )
    .await;
    run_task(&pool, old, from + SignedDuration::from_hours(24)).await;
    nothing(&mut db, her).await;
    run_task(&pool, new, reply + SignedDuration::from_hours(24)).await;
    assert_eq!(bodies(&mut db, her, REMIND).await.len(), 1);
    run_task(&pool, old_close, from + SignedDuration::from_hours(72)).await;
    assert!(closed(&mut db, req).await.is_none());
    run_task(&pool, new_close, reply + SignedDuration::from_hours(72)).await;
    assert_eq!(
        closed(&mut db, req).await,
        Some(reply + SignedDuration::from_hours(72))
    );
    assert_eq!(bodies(&mut db, her, CLOSE).await.len(), 1);
}
/// Night reminder is due at 08:00; close is exact 72h, Tell waits until the next window.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_night_reminder_and_held_close_tell(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T21:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let morning = az("2026-11-04T08:00:00-07:00");
    let end = from + SignedDuration::from_hours(72);
    let tell_at = az("2026-11-06T08:00:00-07:00");
    let remind = due(&mut db, req, "remind", morning).await;
    let close = due(&mut db, req, "close", end).await;
    run_task(&pool, remind, morning).await;
    assert_eq!(bodies(&mut db, her, REMIND).await.len(), 1);
    run_task(&pool, close, end).await;
    assert_eq!(closed(&mut db, req).await, Some(end));
    assert!(bodies(&mut db, her, CLOSE).await.is_empty());
    let tell = due(&mut db, req, "tell", tell_at).await;
    run_task(&pool, tell, tell_at).await;
    replay_task(&pool, tell, tell_at).await;
    assert_eq!(bodies(&mut db, her, CLOSE).await.len(), 1);
}
/// A heard row that bypassed the walker is reconciled by the old real task (D-6037).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_stale_wait_recovers_latest_heard(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let later = from + SignedDuration::from_hours(1);
    let heard = msg(her, "still here", later, 0x719003);
    hear(&mut db, req, &heard)
        .await
        .expect("heard without walker");
    let old = due(
        &mut db,
        req,
        "remind",
        from + SignedDuration::from_hours(24),
    )
    .await;
    run_task(&pool, old, from + SignedDuration::from_hours(24)).await;
    nothing(&mut db, her).await;
    due(
        &mut db,
        req,
        "remind",
        later + SignedDuration::from_hours(24),
    )
    .await;
    due(
        &mut db,
        req,
        "close",
        later + SignedDuration::from_hours(72),
    )
    .await;
}
/// D-6458: a LIST with no quoted job is not answered, so it is heard like any reply and restarts
/// the wait: one new remind and close generation from the LIST's time, the old one superseded.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_unanswered_list_restarts_wait(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let before = steps(&mut db, req, "remind").await;
    let closes = steps(&mut db, req, "close").await;
    assert_eq!(before.len(), 1);
    assert_eq!(closes.len(), 1);
    post(
        &mut db,
        her,
        "LIST",
        from + SignedDuration::from_mins(5),
        0x719004,
    )
    .await;
    let heard = from + SignedDuration::from_mins(5);
    assert_eq!(steps(&mut db, req, "remind").await.len(), 2);
    assert_eq!(steps(&mut db, req, "close").await.len(), 2);
    let remind = due(
        &mut db,
        req,
        "remind",
        heard + SignedDuration::from_hours(24),
    )
    .await;
    let close = due(
        &mut db,
        req,
        "close",
        heard + SignedDuration::from_hours(72),
    )
    .await;
    let (old_remind, old_close) = (before[0].0, closes[0].0);
    run_task(&pool, old_remind, from + SignedDuration::from_hours(24)).await;
    run_task(&pool, old_close, from + SignedDuration::from_hours(72)).await;
    nothing(&mut db, her).await;
    assert!(
        closed(&mut db, req).await.is_none(),
        "old generation superseded"
    );
    run_task(&pool, remind, heard + SignedDuration::from_hours(24)).await;
    assert_eq!(bodies(&mut db, her, REMIND).await.len(), 1);
    run_task(&pool, close, heard + SignedDuration::from_hours(72)).await;
    assert_eq!(
        closed(&mut db, req).await,
        Some(heard + SignedDuration::from_hours(72))
    );
}
/// Business `n` quotes on `job` (fake business; the card sent first, as `intake_timeouts.rs`).
async fn quote(db: &mut PgConnection, job: Uuid, n: u128, at: Timestamp) {
    use laftly_licensing::api::LicenseKind;
    use laftly_quotes::api::{DayPart, Format, Price, QuoteForm, QuoteRules, parse_quote};
    sqlx::query("INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) VALUES ($1, $2, false, $3)")
        .bind(job).bind(Uuid::from_u128(n)).bind(at.to_sqlx()).execute(&mut *db).await.expect("card");
    let form = QuoteForm {
        price: Price::Firm(19_000),
        notes: String::new(),
        original: "Sample wording".to_owned(),
        ai_read: false,
        earliest_visit: Some((jiff::civil::date(2026, 11, 9), DayPart::Evening)),
    };
    let rules = QuoteRules {
        format: Format::Firm,
        construction_type: false,
        license: LicenseKind::None,
        handyman: false,
        certified: false,
    };
    let checked = parse_quote(form, &rules).expect("quote");
    let job_business = (job, Uuid::from_u128(n));
    let saved = laftly_quotes::api::submit_quote(db, job_business, &checked, at).await;
    assert!(saved.is_ok());
}
/// D-6458, D-6037: a LIST answered from a quoted job ends the reply before `hear`, so it writes
/// no heard row and adds no request-wait step.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_answered_list_writes_no_heard_row(pool: PgPool) {
    use laftly_intake::api::{JobStart, Opened, begin_job};
    use laftly_jobs::api::{JobStatus, move_to};
    use laftly_ops::api::Actor;
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let start = JobStart {
        conversation: req,
        words: "my front door sticks badly",
        emergency: false,
        trade: "handyman",
        at: from + SignedDuration::from_mins(1),
    };
    let Opened::Created(job) = begin_job(&mut db, &start).await.expect("job") else {
        panic!("new job")
    };
    let open_at = from + SignedDuration::from_mins(2);
    let status = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(&mut db, job, status, open_at, Actor::System).await;
    assert!(moved.expect("open").applied().is_some());
    quote(&mut db, job, 1, from + SignedDuration::from_mins(3)).await;
    const HEARD: &str = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 AND question_id='heard'";
    let heard = count(&mut db, HEARD, req).await;
    let (reminds, closes) = (
        steps(&mut db, req, "remind").await,
        steps(&mut db, req, "close").await,
    );
    let names = vec![(Uuid::from_u128(1), "Sample Business 1".to_owned())];
    let at = from + SignedDuration::from_mins(10);
    let listed = post_named(&mut db, her, ("LIST", at, 0x719040), &names).await;
    assert!(!listed.is_empty(), "the LIST is answered");
    assert_eq!(count(&mut db, HEARD, req).await, heard, "no heard row");
    assert_eq!(steps(&mut db, req, "remind").await, reminds);
    assert_eq!(steps(&mut db, req, "close").await, closes);
}
/// A new job makes old request-level tasks no-ops; its own waits are still present.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_job_opening_ends_request_wait(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let job_at = from + SignedDuration::from_mins(5);
    // Use the real begin_job API rather than planting a job row; coverage is not this vector.
    let start = laftly_intake::api::JobStart {
        conversation: req,
        words: "my front door sticks badly",
        emergency: false,
        trade: "handyman",
        at: job_at,
    };
    let opened = laftly_intake::api::begin_job(&mut db, &start)
        .await
        .expect("job");
    let laftly_intake::api::Opened::Created(job) = opened else {
        panic!("new job")
    };
    let own: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind=$1 AND payload->>'job'=$2")
            .bind(NO_REPLY_KIND)
            .bind(job.to_string())
            .fetch_one(&mut *db)
            .await
            .expect("job wait");
    assert!(own >= 2);
    let reminder = from + SignedDuration::from_hours(24);
    let close = from + SignedDuration::from_hours(72);
    let r = due(&mut db, req, "remind", reminder).await;
    let c = due(&mut db, req, "close", close).await;
    run_task(&pool, r, reminder).await;
    run_task(&pool, c, close).await;
    nothing(&mut db, her).await;
    assert!(closed(&mut db, req).await.is_none());
}
/// A test-owner fixture revokes a specific request's consent; no plaintext is touched.
async fn remove_consent(db: &mut PgConnection, req: Uuid) {
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    sqlx::query("DELETE FROM intake.consent_record WHERE conversation_id=$1")
        .bind(req)
        .execute(&mut *db)
        .await
        .expect("missing consent fixture");
    set_app_role(db).await.expect("app role");
}
/// Both old tasks may execute but must not queue either text after missing consent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_missing_consent_sends_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    remove_consent(&mut db, req).await;
    run_both(&pool, &mut db, req, from).await;
    nothing(&mut db, her).await;
    assert_eq!(
        closed(&mut db, req).await,
        Some(from + SignedDuration::from_hours(72))
    );
}
/// Run persisted daytime reminder and close at exact due times.
async fn run_both(pool: &PgPool, db: &mut PgConnection, req: Uuid, from: Timestamp) {
    for (step, hours) in [("remind", 24), ("close", 72)] {
        let now = from + SignedDuration::from_hours(hours);
        let id = due(db, req, step, now).await;
        run_task(pool, id, now).await;
    }
}
/// Suppression after scheduling must prevent both wait texts (strict no-enqueue contract).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_opted_out_contact_sends_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    suppress(
        &mut db,
        &vault(),
        "+19285550173",
        (RevokeChannel::Text, "stop"),
        from + SignedDuration::from_mins(1),
    )
    .await
    .expect("suppressed");
    run_both(&pool, &mut db, req, from).await;
    nothing(&mut db, her).await;
}
/// A manually closed request is not owned by the wait even at the same timestamp.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_closed_request_gets_no_wait_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let at = from + SignedDuration::from_mins(1);
    sqlx::query("UPDATE intake.conversation SET closed_at=$2 WHERE id=$1")
        .bind(req)
        .bind(at.to_sqlx())
        .execute(&mut *db)
        .await
        .expect("manual close");
    run_both(&pool, &mut db, req, from).await;
    nothing(&mut db, her).await;
    assert_eq!(closed(&mut db, req).await, Some(at));
}
/// Consent and opt-out must be checked again when the held closing text is due.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_held_tell_rechecks_consent(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T21:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let end = from + SignedDuration::from_hours(72);
    let close = due(&mut db, req, "close", end).await;
    run_task(&pool, close, end).await;
    let tell_at = az("2026-11-06T08:00:00-07:00");
    let tell = due(&mut db, req, "tell", tell_at).await;
    remove_consent(&mut db, req).await;
    run_task(&pool, tell, tell_at).await;
    assert!(bodies(&mut db, her, CLOSE).await.is_empty());
    assert_eq!(closed(&mut db, req).await, Some(end));
}
/// Both wait templates are non-update texts and never also in UPDATE_TEXTS.
#[test]
fn td_int_56_template_registry() {
    for key in [REMIND, CLOSE] {
        assert_eq!(NOT_UPDATE_TEXTS.iter().filter(|&&k| k == key).count(), 1);
        assert!(!UPDATE_TEXTS.iter().any(|(k, _)| *k == key));
    }
}

/// One audit row's actor kind, actor, subject kind, statuses and field.
type AuditRow = (
    String,
    Option<Uuid>,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);
/// JOB-005, PRIV-028: the request close has one fixed-code, IDs-only system audit.
async fn assert_close_audit(db: &mut PgConnection, req: Uuid) {
    let rows: Vec<AuditRow> =
        sqlx::query_as("SELECT actor_kind, actor_id, subject_kind, from_status, to_status, field FROM ops.audit_log WHERE subject_id=$1 AND action='intake.request_closed_no_reply'")
            .bind(req).fetch_all(db).await.expect("close audit");
    assert_eq!(
        rows,
        vec![(
            "system".into(),
            None,
            "intake.conversation".into(),
            None,
            None,
            None
        )]
    );
}

struct Verify;
impl laftly_intake::api::CodeStep for Verify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    async fn send(&self, _: &SecretString, _: &str) -> Result<(), laftly_intake::api::ChatError> {
        Ok(())
    }
    async fn check(
        &self,
        _: &SecretString,
        code: &str,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(code == "246810")
    }
}

/// D-6325 L04: actual verified web request, using the same fake number as the earlier SMS.
async fn open_web(db: &mut PgConnection, at: Timestamp) -> Uuid {
    use laftly_intake::api::{
        ChatIn, ChatSettings, Checked, chat_message, check_code_replay, send_code, start_chat,
    };
    let key = SecretString::from("fake-request-wait-session".to_owned());
    let number = SecretString::from("+19285550173".to_owned());
    let raw = SecretString::from("sticky door".to_owned());
    start_chat(db, &key, None, at).await.expect("start");
    let msg = ChatIn {
        message_id: Uuid::from_u128(0x719006),
        words: "sticky door",
        received_at: at,
    };
    chat_message(db, &secret(), &key, &msg, Settings::default())
        .await
        .expect("description");
    send_code(db, (&vault(), &Verify), &key, &number, at)
        .await
        .expect("code");
    let settings = ChatSettings {
        language: laftly_messaging::api::Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let (checked, _) = check_code_replay(
        db,
        (&secret(), &vault(), &Verify),
        &key,
        (&number, "246810", Some(&raw)),
        (settings, at),
    )
    .await
    .expect("verified");
    let Checked::Verified(req, _) = checked else {
        panic!("not verified")
    };
    req
}

/// CON-005, CON-021, INT-019: earlier SMS consent never authorizes a different web request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_web_request_needs_its_own_sms(pool: PgPool) {
    use laftly_intake::api::may_text_request;
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, old) = open(&mut db, "sticky door", from).await;
    let end = from + SignedDuration::from_hours(72);
    let task = due(&mut db, old, "close", end).await;
    run_task(&pool, task, end).await;
    assert!(may_text_request(&mut db, old).await.expect("old SMS"));
    let start = from + SignedDuration::from_hours(96);
    let req = open_web(&mut db, start).await;
    assert_ne!(old, req);
    assert_eq!(request(&mut db, her).await, req);
    assert!(!may_text_request(&mut db, req).await.expect("web only"));
    let baseline = bodies(&mut db, her, CLOSE).await.len();
    let remind = start + SignedDuration::from_hours(24);
    let id = due(&mut db, req, "remind", remind).await;
    run_task(&pool, id, remind).await;
    assert!(bodies(&mut db, her, REMIND).await.is_empty());
    assert_eq!(bodies(&mut db, her, CLOSE).await.len(), baseline);
    let reply = remind + SignedDuration::from_hours(1);
    post(&mut db, her, "not sure", reply, 0x719007).await;
    assert!(may_text_request(&mut db, req).await.expect("own inbound"));
    run_both(&pool, &mut db, req, reply).await;
    assert_eq!(bodies(&mut db, her, REMIND).await.len(), 1);
    assert_eq!(bodies(&mut db, her, CLOSE).await.len(), baseline + 1);
}

#[derive(Default)]
struct Carrier(AtomicUsize);
impl laftly_adapters::api::SmsAdapter for Carrier {
    async fn send_text(
        &self,
        _: &laftly_adapters::api::IdempotencyKey,
        _: &str,
        _: &str,
        _: &str,
    ) -> Result<laftly_adapters::api::SentText, laftly_adapters::api::AdapterError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(laftly_adapters::api::SentText {
            sid: "SM00000000000000000000000000000001".into(),
            status: "queued".into(),
        })
    }
}

/// D-6325 L05: consent survives STOP, held Tell queues nothing, and a pre-STOP row cannot deliver.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_held_tell_rechecks_suppression(pool: PgPool) {
    use laftly_messaging::api::{OutboxError, Relation, To, send_checked};
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T21:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let morning = az("2026-11-04T08:00:00-07:00");
    let remind = due(&mut db, req, "remind", morning).await;
    run_task(&pool, remind, morning).await;
    let outbox: Uuid = sqlx::query_scalar(
        "SELECT id FROM messaging.outbox WHERE recipient_id=$1 AND template_id=$2",
    )
    .bind(her)
    .bind(REMIND)
    .fetch_one(&mut *db)
    .await
    .expect("real queued reminder");
    let end = from + SignedDuration::from_hours(72);
    let close = due(&mut db, req, "close", end).await;
    run_task(&pool, close, end).await;
    let tell_at = az("2026-11-06T08:00:00-07:00");
    let tell = due(&mut db, req, "tell", tell_at).await;
    suppress(
        &mut db,
        &vault(),
        "+19285550173",
        (RevokeChannel::Text, "stop"),
        end + SignedDuration::from_mins(1),
    )
    .await
    .expect("STOP");
    assert!(
        laftly_intake::api::may_text_request(&mut db, req)
            .await
            .expect("consent remains")
    );
    run_task(&pool, tell, tell_at).await;
    assert!(bodies(&mut db, her, CLOSE).await.is_empty());
    let carrier = Carrier::default();
    let vault = vault();
    let to = To::Homeowner {
        vault: &vault,
        relation: Relation::OpenRequest,
    };
    let sent = send_checked(
        &mut db,
        (&secret(), &carrier, &vault),
        outbox,
        (to, "+19285550100"),
        tell_at,
    )
    .await;
    assert_eq!(sent, Err(OutboxError::Suppressed));
    assert_eq!(carrier.0.load(Ordering::Relaxed), 0);
    assert_eq!(closed(&mut db, req).await, Some(end));
    assert_close_audit(&mut db, req).await;
}
/// Waits until another backend is blocked on a row lock, or fails after five seconds.
async fn until_blocked(pool: &PgPool) {
    for _ in 0..100 {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE wait_event_type='Lock' AND datname=current_database()")
            .fetch_one(pool).await.expect("activity");
        if n > 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the close step never waited on the homeowner lock");
}
/// Review fix: an inbound reply holding the homeowner lock never deadlocks the close step,
/// because the step locks the homeowner before the conversation, as every intake path does.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_56_close_step_locks_homeowner_before_request(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let from = az("2026-11-02T10:00:00-07:00");
    let (her, req) = open(&mut db, "sticky door", from).await;
    let close_at = from + SignedDuration::from_hours(72);
    let close = due(&mut db, req, "close", close_at).await;
    let mut reply = pool.begin().await.expect("reply tx");
    sqlx::query("SELECT h.id FROM intake.homeowner h JOIN intake.conversation c ON c.homeowner_id=h.id WHERE c.id=$1 FOR UPDATE OF h")
        .bind(req).fetch_one(&mut *reply).await.expect("homeowner lock");
    let worker = tokio::spawn({
        let pool = pool.clone();
        async move { run_task(&pool, close, close_at).await }
    });
    until_blocked(&pool).await;
    sqlx::query("SET LOCAL lock_timeout = '3s'")
        .execute(&mut *reply)
        .await
        .expect("timeout");
    sqlx::query("SELECT id FROM intake.conversation WHERE id=$1 FOR UPDATE")
        .bind(req)
        .fetch_one(&mut *reply)
        .await
        .expect("conversation still free for the reply");
    reply.commit().await.expect("reply commits");
    worker.await.expect("close step completes");
    assert_eq!(closed(&mut db, req).await, Some(close_at));
    assert_eq!(bodies(&mut db, her, CLOSE).await.len(), 1);
}
