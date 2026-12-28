//! T718 / TD-INT-55 (D-4441, D-5553, D-6037): two-job intake, approvals and per-job state.
//! Fake data only. Real raw reply, persisted tasks and production worker composition.
use jiff::civil::date;
use laftly_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_core::api::Claimed;
use laftly_intake::api::rules::NAME_ADDRESS_TEMPLATE;
use laftly_intake::api::{
    CARD_LINK_TEMPLATE, CARD_SHOWN_TEMPLATE, CARD_TIMER_KIND, CARDS_APPROVED_KIND, CardsOutKeys,
    HOW_SOON_TEMPLATE, LOOK_ASK_TEMPLATE, LOOK_DESCRIBE_TEMPLATE, NOT_COVERED_TEMPLATE,
    PHOTO_ASK_TEMPLATE, TRADE_QUESTION_TEMPLATE, restart_after_start, run_cards_approved_at,
};
use laftly_integration::set_app_role;
use laftly_licensing::api::{ROC_HEADER, import_city_list, import_roc_list};
use laftly_messaging::api::{OutboxSender, SendingNumber, run_send_due};
use laftly_ops::api::Actor;
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Mutex;
const TOWN: &str = "lake_havasu_city";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\nCL-7301,Sample Hinge One LLC,,,2019-03-04\nCL-7302,Sample Hinge Two LLC,,,2019-03-04\n";
const ROC_NUMBER: &str = "ROC900137";
const DOOR: (bool, (&str, &str)) = (true, ("handyman", "door repair"));
const TOILET: (bool, (&str, &str)) = (false, ("plumbing_repair", "toilet repair"));
const TWO: &str = "the front door sticks and the toilet runs";
const ADDRESS: &str = "Zelda 12 Test St";
const Q: &str = TRADE_QUESTION_TEMPLATE;
const CARDS: &str = "SELECT count(*) FROM quotes.job_card WHERE job_id = $1";
/// The fixed test clock, in minutes from 11 AM Arizona.
fn at(minute: i64) -> Timestamp {
    az("2026-11-02T11:00:00-07:00") + SignedDuration::from_mins(minute)
}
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
    let input = msg(her, words, at, id);
    let raw = SecretString::from(words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    match receive_raw_reply(db, &secret(), (&input, keys), (Settings::default(), &[]))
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
/// The catalog, the fake city and ROC lists, `businesses` (signed up as `handyman` or holding
/// R-37, each ticking its job type and serving the town), then the app role.
async fn setup(db: &mut PgConnection, businesses: &[(bool, (&str, &str))]) -> Vec<Uuid> {
    load_embedded(db).await.expect("catalog");
    import_city_list(db, date(2026, 11, 1), CITY)
        .await
        .expect("city list");
    let roc = format!("{ROC_HEADER}\n{ROC_NUMBER},R-37,Active,2012-05-01\n");
    import_roc_list(db, date(2026, 11, 1), &roc)
        .await
        .expect("roc list");
    let mut ids = Vec::new();
    for (n, (handyman, ticked)) in businesses.iter().enumerate() {
        ids.push(business(db, n, *handyman, *ticked).await);
    }
    set_app_role(db).await.expect("SET ROLE laftly_app");
    ids
}

/// The `n`th active, welcomed business serving the town, ticking `ticked`: a handyman matched on
/// the city list (LIC-031), else an R-37 holder with an Active check.
async fn business(db: &mut PgConnection, n: usize, handyman: bool, ticked: (&str, &str)) -> Uuid {
    let b = create(db, false, at(0)).await.expect("business");
    let signup = "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
                  VALUES ($1, $2, now(), ARRAY['handyman'])";
    let check = "INSERT INTO licensing.license_check (business_id, source, license_number, \
                 list_date, status, checked_at) VALUES ($1, 'roc', $2, '2026-11-01', 'active', now())";
    let (sql, value) = if handyman {
        (signup, Uuid::from_u128(0x710000 + n as u128).to_string())
    } else {
        (check, ROC_NUMBER.to_owned())
    };
    let bound = sqlx::query(sql).bind(b);
    let bound = if handyman {
        bound.bind(Uuid::parse_str(&value).expect("uuid"))
    } else {
        bound.bind(value)
    };
    bound.execute(&mut *db).await.expect("license");
    add_owner(db, b, Uuid::from_u128(0x720000 + n as u128), at(0))
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, b, Event::Checked(ok), Actor::System, at(0))
        .await
        .expect("active");
    request_welcome(db, b, at(0)).await.expect("welcome");
    welcome_sent(db, b, at(0)).await.expect("sent");
    let name = ["Sample Hinge One LLC", "Sample Hinge Two LLC"][n % 2];
    save_business_name(db, b, (name, None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = JobTypeChoice::new(ticked.0, ticked.1);
    let allowed: BTreeSet<_> = [choice.clone()].into();
    set_job_types(db, b, &[choice], &allowed, actor)
        .await
        .expect("job types");
    b
}

/// An SMS step at the fixed clock.
async fn sent(db: &mut PgConnection, her: Uuid, words: &str, minute: i64) -> Vec<&'static str> {
    post(db, her, words, at(minute), 0x718000 + minute as u128).await
}
/// Job link recorded by the actual dispatcher.
async fn linked(db: &mut PgConnection, req: Uuid, name: &str) -> Uuid {
    let value: String = sqlx::query_scalar(
        "SELECT choice FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2",
    )
    .bind(req)
    .bind(name)
    .fetch_one(db)
    .await
    .expect("job link");
    value.parse().expect("job ID")
}
/// Start two jobs, using either the actual ALSO offer or the SPLIT marker pattern of TD-INT-54.
async fn open(db: &mut PgConnection, split: bool) -> (Uuid, Uuid, Uuid, Uuid, Vec<&'static str>) {
    let her = contact(db, 171).await;
    // Both paths start with a real two-trade reading and stored candidate sets.
    sent(db, her, TWO, 0).await;
    let req = request(db, her).await;
    if split {
        sqlx::query("INSERT INTO intake.intake_answer (conversation_id,question_id,choice,answered_at) VALUES ($1,'split_offer','plumbing_repair',$2)")
            .bind(req).bind(at(0).to_sqlx()).execute(&mut *db).await.expect("split offer");
    }
    sent(db, her, if split { "SPLIT" } else { "ALSO" }, 1).await;
    let first = linked(db, req, "job.handyman.none").await;
    let second = linked(db, req, "job.plumbing_repair.none").await;
    let zip = sent(db, her, "86403", 2).await;
    (her, req, first, second, zip)
}
/// Complete the first job's regular questions and address, using the established TD-INT-47 sequence.
async fn first_card(db: &mut PgConnection, her: Uuid) {
    let steps = ["2", "door repair", "1", "not sure", "it sticks at the top"];
    let mut got = Vec::new();
    for (minute, words) in (3..).zip(steps) {
        got = sent(db, her, words, minute).await;
    }
    assert!(got.contains(&PHOTO_ASK_TEMPLATE), "first photo question");
    assert!(
        sent(db, her, "no", 8)
            .await
            .contains(&NAME_ADDRESS_TEMPLATE)
    );
    let shown = sent(db, her, ADDRESS, 9).await;
    assert!(shown.contains(&CARD_SHOWN_TEMPLATE) || shown.contains(&CARD_LINK_TEMPLATE));
}
/// Counts bank answers for a particular key (the first job uses the legacy prefix).
async fn bank(db: &mut PgConnection, req: Uuid, key: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2 AND choice IS NOT NULL AND inbox_id IS NOT NULL")
        .bind(req).bind(key).fetch_one(db).await.expect("bank answers")
}
/// Count one request's SMS templates by recipient.
async fn texts(db: &mut PgConnection, her: Uuid, template: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id = $2",
    )
    .bind(her)
    .bind(template)
    .fetch_one(db)
    .await
    .expect("texts")
}
/// Complete plumbing's independent bank, photo and card without a second address.
async fn second_card(db: &mut PgConnection, her: Uuid) {
    let answers = ["2", "5", "1", "1", "the tank keeps filling"];
    let mut got = Vec::new();
    for (minute, words) in (21..).zip(answers) {
        got = sent(db, her, words, minute).await;
    }
    assert!(got.contains(&PHOTO_ASK_TEMPLATE), "second photo question");
    let shown = sent(db, her, "no", 26).await;
    assert!(!shown.contains(&NAME_ADDRESS_TEMPLATE));
    assert!(shown.contains(&CARD_SHOWN_TEMPLATE) || shown.contains(&CARD_LINK_TEMPLATE));
}
/// Run the real cards-out handler for every persisted approval event.
async fn release(pool: &PgPool) {
    release_with(pool, vault).await;
}

async fn release_with(pool: &PgPool, keys: fn() -> Vault) {
    let rows: Vec<(i64, Value)> =
        sqlx::query_as("SELECT id,payload FROM core.task WHERE kind=$1 ORDER BY id")
            .bind(CARDS_APPROVED_KIND)
            .fetch_all(pool)
            .await
            .expect("approvals");
    for (id, payload) in rows {
        let task = Claimed {
            id,
            kind: CARDS_APPROVED_KIND.to_owned(),
            payload,
            attempts: 1,
        };
        run_cards_approved_at(
            pool.clone(),
            Arc::new(CardsOutKeys::new(secret(), keys())),
            task,
            at(30),
        )
        .await
        .expect("cards out");
    }
}
/// Read actual recipient IDs rather than asserting just an approval count.
async fn holders(db: &mut PgConnection, job: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT business_id FROM quotes.job_card WHERE job_id = $1 ORDER BY business_id",
    )
    .bind(job)
    .fetch_all(db)
    .await
    .expect("holders")
}
/// ALSO: request-wide steps once, bank answers and release order isolated by job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_also_independent_questions_photos_and_cards(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let businesses = setup(&mut db, &[DOOR, TOILET]).await;
    let (her, req, first, second, zip) = open(&mut db, false).await;
    assert_ne!(first, second);
    assert!(zip.contains(&HOW_SOON_TEMPLATE));
    first_card(&mut db, her).await;
    assert_eq!(count(&mut db, CARDS, first).await, 0);
    assert_eq!(count(&mut db, CARDS, second).await, 0);
    assert_eq!(bank(&mut db, req, "bank.details").await, 1);
    let key = format!("bank.{}.details", second.simple());
    assert_eq!(bank(&mut db, req, &key).await, 0);
    assert!(sent(&mut db, her, "SEND", 20).await.contains(&Q));
    let state: String = sqlx::query_scalar("SELECT choice FROM intake.intake_answer WHERE conversation_id=$1 AND question_id=$2 ORDER BY answered_at DESC,id DESC LIMIT 1")
        .bind(req).bind(format!("card.{}", first.simple())).fetch_one(&mut *db).await.expect("approval state");
    assert!(state.starts_with("sent.") && state.len() == 37);
    release(&pool).await;
    assert_eq!(holders(&mut db, first).await, [businesses[0]]);
    assert!(holders(&mut db, second).await.is_empty());
    second_card(&mut db, her).await;
    photo_markers(&mut db, req, second).await;
    assert_eq!(bank(&mut db, req, &key).await, 1);
    assert_eq!(bank(&mut db, req, "bank.details").await, 1);
    assert_eq!(texts(&mut db, her, HOW_SOON_TEMPLATE).await, 1);
    assert_eq!(texts(&mut db, her, NAME_ADDRESS_TEMPLATE).await, 1);
    assert_eq!(texts(&mut db, her, PHOTO_ASK_TEMPLATE).await, 2);
    assert!(holders(&mut db, second).await.is_empty());
    sent(&mut db, her, "SEND", 27).await;
    release(&pool).await;
    assert_eq!(holders(&mut db, second).await, [businesses[1]]);
}
/// First-job stage keys are unchanged; the second job has independent stage rows.
async fn photo_markers(db: &mut PgConnection, req: Uuid, second: Uuid) {
    for marker in ["photo_ask", "photo_done"] {
        let key = format!("photo.{}.{marker}", second.simple());
        for question in [marker, key.as_str()] {
            let n: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 AND question_id=$2",
            )
            .bind(req)
            .bind(question)
            .fetch_one(&mut *db)
            .await
            .expect("photo stage marker");
            assert_eq!(n, 1, "{question}");
        }
    }
}

/// SPLIT: approving the first card begins the second, never an implicit second approval.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_split_starts_second_only_after_first_send(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, TOILET]).await;
    let (her, req, _, second, _) = open(&mut db, true).await;
    first_card(&mut db, her).await;
    let key = format!("bank.{}.fixture", second.simple());
    assert_eq!(bank(&mut db, req, &key).await, 0);
    assert!(sent(&mut db, her, "SEND", 20).await.contains(&Q));
    assert_eq!(
        bank(&mut db, req, &key).await,
        0,
        "SEND is not a bank answer"
    );
    second_card(&mut db, her).await;
    assert_eq!(texts(&mut db, her, PHOTO_ASK_TEMPLATE).await, 2);
    assert_eq!(texts(&mut db, her, NAME_ADDRESS_TEMPLATE).await, 1);
}
/// All approval words must start the second question in the approving turn.
async fn approval(pool: PgPool, word: &str) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, TOILET]).await;
    let (her, req, _, second, _) = open(&mut db, false).await;
    first_card(&mut db, her).await;
    assert!(sent(&mut db, her, word, 20).await.contains(&Q));
    let key = format!("bank.{}.fixture", second.simple());
    assert_eq!(bank(&mut db, req, &key).await, 0);
}
/// OK approval.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_ok(pool: PgPool) {
    approval(pool, "OK").await;
}
/// YES approval.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_yes(pool: PgPool) {
    approval(pool, "YES").await;
}
/// ENVIAR approval.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_enviar(pool: PgPool) {
    approval(pool, "ENVIAR").await;
}
/// A second trade without coverage is skipped instead of asked or approved.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_not_covered_second_is_skipped(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR]).await;
    let (her, _, _, second, zip) = open(&mut db, false).await;
    assert!(zip.contains(&NOT_COVERED_TEMPLATE));
    first_card(&mut db, her).await;
    assert!(!sent(&mut db, her, "SEND", 20).await.contains(&Q));
    release(&pool).await;
    assert!(holders(&mut db, second).await.is_empty());
    assert_eq!(texts(&mut db, her, PHOTO_ASK_TEMPLATE).await, 1);
}
/// INT-032: the second job takes over without waiting for an impossible first approval.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn uncovered_first_continues_second(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[TOILET]).await;
    let (her, req, first, second, zip) = open(&mut db, false).await;
    assert!(zip.contains(&NOT_COVERED_TEMPLATE));
    assert!(zip.contains(&HOW_SOON_TEMPLATE));
    assert!(sent(&mut db, her, "2", 3).await.contains(&Q));
    assert!(sent(&mut db, her, "2", 4).await.contains(&Q));
    let key = format!("bank.{}.fixture", second.simple());
    assert_eq!(bank(&mut db, req, &key).await, 1);
    assert_eq!(bank(&mut db, req, "bank.what").await, 0);
    assert!(holders(&mut db, first).await.is_empty());
}
/// INT-032: a category switched off between ALSO and ZIP must not absorb a live job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn disabled_first_continues_second(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, TOILET]).await;
    let her = contact(&mut db, 171).await;
    sent(&mut db, her, TWO, 0).await;
    let req = request(&mut db, her).await;
    sent(&mut db, her, "ALSO", 1).await;
    let second = linked(&mut db, req, "job.plumbing_repair.none").await;
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner role");
    let owner = Actor::Owner(Uuid::from_u128(0x0e1));
    laftly_catalog::api::set_category_enabled(&mut db, "handyman", false, owner)
        .await
        .expect("off");
    set_app_role(&mut db).await.expect("app role");
    let zip = sent(&mut db, her, "86403", 2).await;
    assert!(zip.contains(&NOT_COVERED_TEMPLATE));
    assert!(zip.contains(&HOW_SOON_TEMPLATE));
    assert!(sent(&mut db, her, "2", 3).await.contains(&Q));
    second_card_after_refusal(&mut db, her).await;
    assert_eq!(texts(&mut db, her, NAME_ADDRESS_TEMPLATE).await, 1);
    let card = laftly_intake::api::pending_card(&mut db, second)
        .await
        .expect("second job")
        .expect("shown");
    assert!(card.contains("Toilet") && !card.contains("Door repair"));
    sent(&mut db, her, "SEND", 20).await;
    release(&pool).await;
    assert_eq!(holders(&mut db, second).await.len(), 1);
}

async fn second_card_after_refusal(db: &mut PgConnection, her: Uuid) {
    let steps = ["2", "5", "1", "1", "the tank keeps filling", "no", ADDRESS];
    for (minute, words) in (4..).zip(steps) {
        sent(db, her, words, minute).await;
    }
}

/// START re-asks the open question without recording a bank answer for the second job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_start_reasks_the_second_job(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, TOILET]).await;
    let (her, req, _, second, _) = open(&mut db, false).await;
    first_card(&mut db, her).await;
    sent(&mut db, her, "SEND", 20).await;
    let start = msg(her, "START", at(21), 0x718099);
    restart_after_start(&mut db, &secret(), &start, Settings::default())
        .await
        .expect("START");
    let body: String = sqlx::query_scalar("SELECT body FROM messaging.outbox WHERE recipient_id=$1 AND template_id=$2 ORDER BY created_at DESC,id DESC LIMIT 1")
        .bind(her).bind(Q).fetch_one(&mut *db).await.expect("question");
    assert!(body.to_lowercase().contains("plumb"), "second trade named");
    let answers: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 AND starts_with(question_id,$2) AND inbox_id IS NOT NULL")
        .bind(req).bind(format!("bank.{}.", second.simple())).fetch_one(&mut *db).await.expect("second bank answers");
    assert_eq!(answers, 0, "START is an ask, not a bank answer");
    assert_eq!(
        bank(&mut db, req, &format!("bank.{}.fixture", second.simple())).await,
        0
    );
}
/// The SMS delivery watch and timer event for the first job.
async fn timer(db: &mut PgConnection, first: Uuid, watch: bool) -> (i64, Value) {
    sqlx::query_as("SELECT id,payload FROM core.task WHERE kind=$1 AND payload->>'job'=$2 AND (payload->>'watch')::boolean=$3 ORDER BY id DESC LIMIT 1")
        .bind(CARD_TIMER_KIND).bind(first.to_string()).bind(watch).fetch_one(db).await.expect("timer")
}
/// A night approval uses the real registered handler; replay cannot duplicate the second question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_timer_continuation_held_and_idempotent(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, TOILET]).await;
    let (her, req, first, second, _) = open(&mut db, false).await;
    first_card(&mut db, her).await;
    let (watch_id, watch) = timer(&mut db, first, true).await;
    let outbox: Uuid = watch["outbox"].as_str().expect("id").parse().expect("uuid");
    let delivered = at(570);
    sqlx::query("UPDATE messaging.outbox SET status='sent',sent_at=$2,body=NULL,provider_sid='SM'||repeat('a',32) WHERE id=$1")
        .bind(outbox).bind(delivered.to_sqlx()).execute(&mut *db).await.expect("sent");
    run_task(&pool, watch_id, delivered).await;
    let (id, _) = timer(&mut db, first, false).await;
    let before = texts(&mut db, her, Q).await;
    let before_nonexempt: i64 = sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_id=$1 AND template_id=$2 AND quiet_exempt_until IS NULL")
        .bind(her).bind(Q).fetch_one(&mut *db).await.expect("nonexempt before");
    run_task(&pool, id, at(600)).await;
    assert_eq!(texts(&mut db, her, Q).await, before + 1);
    // A queued nonexempt question is held by the sender, not at initial enqueue.
    let nonexempt: i64 = sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_id=$1 AND template_id=$2 AND quiet_exempt_until IS NULL")
        .bind(her).bind(Q).fetch_one(&mut *db).await.expect("nonexempt");
    assert_eq!(nonexempt, before_nonexempt + 1);
    assert_eq!(
        laftly_messaging::api::send_window(&mut db, &vault(), her, at(600))
            .await
            .expect("window"),
        laftly_messaging::api::SendWindow::Hold {
            until: az("2026-11-03T08:00:00-07:00")
        }
    );
    assert_eq!(asked_marker(&mut db, req, second).await, (1, 1));
    let row = second_question(&mut db, req, second).await;
    let carrier = Carrier::default();
    deliver(&pool, &carrier, az("2026-11-03T07:59:00-07:00")).await;
    assert_eq!(
        outbox_status(&mut db, row).await,
        "queued",
        "held before 8 a.m."
    );
    replay_task(&pool, id, at(600)).await;
    assert_eq!(texts(&mut db, her, Q).await, before + 1);
    assert_eq!(asked_marker(&mut db, req, second).await, (1, 1));
    assert_eq!(second_question(&mut db, req, second).await, row);
    deliver(&pool, &carrier, az("2026-11-03T08:00:00-07:00")).await;
    assert_ne!(
        outbox_status(&mut db, row).await,
        "queued",
        "sent at 8 a.m."
    );
    let first_bank = bank_rows(&mut db, req, "bank.%").await;
    let second_key = format!("bank.{}.%", second.simple());
    assert_eq!(bank_rows(&mut db, req, &second_key).await, 0);
    post(
        &mut db,
        her,
        "2",
        az("2026-11-03T08:05:00-07:00"),
        0x718_0999,
    )
    .await;
    assert_eq!(
        bank_rows(&mut db, req, &second_key).await,
        1,
        "lands on job two"
    );
    assert_eq!(bank_rows(&mut db, req, "bank.%").await, first_bank + 1);
}
/// The `second_asked.<job>` marker rows and how many carry no inbox ID.
async fn asked_marker(db: &mut PgConnection, req: Uuid, job: Uuid) -> (i64, i64) {
    sqlx::query_as("SELECT count(*), count(*) FILTER (WHERE inbox_id IS NULL) FROM intake.intake_answer WHERE conversation_id=$1 AND question_id=$2")
        .bind(req).bind(format!("second_asked.{}", job.simple())).fetch_one(db).await.expect("marker")
}
/// The one outbox row of the second job's first question, keyed on the request and the job.
async fn second_question(db: &mut PgConnection, req: Uuid, job: Uuid) -> Uuid {
    let rows: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM messaging.outbox WHERE template_id=$1 AND subject_ids=$2",
    )
    .bind(Q)
    .bind(vec![req, job])
    .fetch_all(db)
    .await
    .expect("second question");
    assert_eq!(rows.len(), 1, "one row under the job and step key");
    rows[0]
}
/// An outbox row's status.
async fn outbox_status(db: &mut PgConnection, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM messaging.outbox WHERE id=$1")
        .bind(id)
        .fetch_one(db)
        .await
        .expect("status")
}
/// Bank answer rows (with an inbox ID) whose key matches `like`.
async fn bank_rows(db: &mut PgConnection, req: Uuid, like: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 AND question_id LIKE $2 AND inbox_id IS NOT NULL AND choice IS NOT NULL")
        .bind(req).bind(like).fetch_one(db).await.expect("bank rows")
}
/// A fake carrier: records only the idempotency key, never a body or number.
#[derive(Clone, Default)]
struct Carrier(Arc<Mutex<Vec<String>>>);
impl SmsAdapter for Carrier {
    /// Accepts every text with a fake message SID.
    async fn send_text(
        &self,
        key: &IdempotencyKey,
        _to: &str,
        _from: &str,
        _body: &str,
    ) -> Result<SentText, AdapterError> {
        let mut calls = self.0.lock().expect("lock");
        calls.push(key.as_str().to_owned());
        Ok(SentText {
            sid: format!("SM{:032}", calls.len()),
            status: "queued".to_owned(),
        })
    }
}
/// Runs the real homeowner sender once at `now` (fake carrier, manual clock).
async fn deliver(pool: &PgPool, carrier: &Carrier, now: Timestamp) {
    let numbers = (SendingNumber::parse("+19285550100").ok(), None);
    let clock = Arc::new(ManualClock::new(now));
    let sender =
        OutboxSender::new((secret(), vault()), carrier.clone(), numbers, clock).expect("sender");
    let task = Claimed {
        id: 1,
        kind: "messaging.send_due".to_owned(),
        payload: serde_json::json!({}),
        attempts: 1,
    };
    run_send_due(pool.clone(), Arc::new(sender), task)
        .await
        .expect("send due");
}
/// Emergency choice: step 11 advances directly, not through a regular card review.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_emergency_address_advances_to_second(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, TOILET]).await;
    let (her, _, _, _, _) = open(&mut db, false).await;
    sent(&mut db, her, "1", 3).await;
    let mut got = sent(&mut db, her, "Emergency", 4).await;
    for minute in 5..14 {
        if got.contains(&PHOTO_ASK_TEMPLATE) {
            break;
        }
        got = sent(&mut db, her, "1", minute).await;
    }
    assert!(got.contains(&PHOTO_ASK_TEMPLATE));
    assert!(
        sent(&mut db, her, "no", 14)
            .await
            .contains(&NAME_ADDRESS_TEMPLATE)
    );
    let after = sent(&mut db, her, ADDRESS, 15).await;
    assert!(after.contains(&Q));
    assert!(!after.contains(&CARD_SHOWN_TEMPLATE));
    assert!(!after.contains(&CARD_LINK_TEMPLATE));
}
/// Labelled setup (D-6325 L02): the request's two real linked jobs (ALSO) are read as the design
/// trade `painting`, as TD-INT-49's design case plants it, so both jobs share one design trade.
async fn same_design(db: &mut PgConnection, req: Uuid) {
    sqlx::query("UPDATE intake.intake_answer SET choice='painting' WHERE conversation_id=$1 AND question_id='trade_reading'")
        .bind(req).execute(&mut *db).await.expect("trade readings");
    sqlx::query("UPDATE intake.intake_answer SET question_id='job.painting.none' WHERE conversation_id=$1 AND question_id LIKE 'job.%.none'")
        .bind(req).execute(&mut *db).await.expect("job links");
}
/// Answers "1" until the photo question comes, from `minute`; returns the next free minute.
async fn to_photos(db: &mut PgConnection, her: Uuid, mut minute: i64) -> i64 {
    for _ in 0..12 {
        let got = sent(db, her, "1", minute).await;
        minute += 1;
        if got.contains(&PHOTO_ASK_TEMPLATE) {
            return minute;
        }
    }
    panic!("no photo question");
}
/// Each job's own photo, look and describe steps: the photo "no", the look "no", a description.
async fn look_steps(db: &mut PgConnection, her: Uuid, minute: i64) -> Vec<&'static str> {
    assert_eq!(sent(db, her, "no", minute).await, [LOOK_ASK_TEMPLATE]);
    assert_eq!(
        sent(db, her, "no", minute + 1).await,
        [LOOK_DESCRIBE_TEMPLATE]
    );
    sent(db, her, "light gray, matte", minute + 2).await
}
/// Counts one marker row of the request.
async fn marker(db: &mut PgConnection, req: Uuid, key: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 AND question_id=$2",
    )
    .bind(req)
    .bind(key)
    .fetch_one(db)
    .await
    .expect("marker")
}
/// INT-044, INT-045 (D-6037, D-6605): two jobs of the same design trade each get their own photo,
/// look and describe steps, the second only after the first job's card is approved.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_same_design_trade_jobs_each_get_their_steps(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, TOILET]).await;
    let (her, req, first, second, _) = open(&mut db, false).await;
    assert_ne!(first, second);
    same_design(&mut db, req).await;
    sent(&mut db, her, "2", 3).await;
    let minute = to_photos(&mut db, her, 4).await;
    assert_eq!(
        look_steps(&mut db, her, minute).await,
        [NAME_ADDRESS_TEMPLATE]
    );
    let shown = sent(&mut db, her, ADDRESS, 30).await;
    assert!(shown.contains(&CARD_SHOWN_TEMPLATE) || shown.contains(&CARD_LINK_TEMPLATE));
    let second_keys: Vec<String> = [
        "photo_ask",
        "photo_done",
        "look_ask",
        "look_done",
        "look_describe",
        "look_described",
    ]
    .iter()
    .map(|m| format!("photo.{}.{m}", second.simple()))
    .collect();
    for key in &second_keys {
        assert_eq!(
            marker(&mut db, req, key).await,
            0,
            "job two not started: {key}"
        );
    }
    assert!(sent(&mut db, her, "SEND", 31).await.contains(&Q));
    let minute = to_photos(&mut db, her, 32).await;
    let last = look_steps(&mut db, her, minute).await;
    assert!(last.contains(&CARD_SHOWN_TEMPLATE) || last.contains(&CARD_LINK_TEMPLATE));
    for (legacy, key) in [
        "photo_ask",
        "photo_done",
        "look_ask",
        "look_done",
        "look_describe",
        "look_described",
    ]
    .iter()
    .zip(&second_keys)
    {
        assert_eq!(marker(&mut db, req, legacy).await, 1, "{legacy}");
        assert_eq!(marker(&mut db, req, key).await, 1, "{key}");
    }
    assert_eq!(texts(&mut db, her, LOOK_ASK_TEMPLATE).await, 2);
    assert_eq!(texts(&mut db, her, LOOK_DESCRIBE_TEMPLATE).await, 2);
    assert_eq!(texts(&mut db, her, NAME_ADDRESS_TEMPLATE).await, 1);
}
// TD-INT-49's route and picture fixture, reused for a carrier picture on job two (D-6605).
#[path = "intake_order_photos.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "the route fixture and the composition root each load inbound_text.rs"
)]
mod fixture;
/// Runs every due picture task once through the real handler at fixture `minute`.
async fn run_pictures(kit: &fixture::Kit, minute: i64) {
    for (id, payload) in fixture::due(kit, minute).await {
        let task = Claimed {
            id,
            kind: laftly_intake::api::PICTURE_TEXT_KIND.to_owned(),
            payload,
            attempts: 1,
        };
        let keys = Arc::clone(&kit.keys);
        laftly_intake::api::run_picture_text_at(kit.pool.clone(), keys, task, fixture::at(minute))
            .await
            .expect("picture task");
    }
}
/// Her texts `words`, one a minute from `minute`, through the signed inbound route.
async fn route_texts(kit: &fixture::Kit, words: &[&str], minute: i64) {
    for (m, words) in (minute..).zip(words) {
        let sid = fixture::mm(700 + u32::try_from(m).expect("minute"));
        let posted = fixture::picture(kit, (&sid, words), &[], m).await;
        assert_eq!(posted.as_u16(), 200);
    }
}
/// INT-044 (D-6605): a carrier picture sent at the second job's photo step is stored on the
/// second job, never the first (`intake.conversation.job_id`).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_55_second_job_picture_binds_to_the_second_job(pool: PgPool) {
    let mut conn = pool.acquire().await.expect("db").detach();
    setup(&mut conn, &[DOOR, TOILET]).await;
    let mut kit = fixture::make_kit(&pool, conn, 718, false).await;
    route_texts(&kit, &[TWO, "ALSO", "86403"], 0).await;
    let req = request(&mut kit.db, kit.her).await;
    let first = linked(&mut kit.db, req, "job.handyman.none").await;
    let second = linked(&mut kit.db, req, "job.plumbing_repair.none").await;
    let to_card = [
        "2",
        "door repair",
        "1",
        "not sure",
        "it sticks at the top",
        "no",
        ADDRESS,
    ];
    route_texts(&kit, &to_card, 3).await;
    route_texts(&kit, &["SEND"], 20).await;
    assert_eq!(fixture::texts(&kit, PHOTO_ASK_TEMPLATE).await, 1);
    route_texts(&kit, &["2", "5", "1", "1", "the tank keeps filling"], 21).await;
    assert_eq!(
        fixture::texts(&kit, PHOTO_ASK_TEMPLATE).await,
        2,
        "job two's photo step"
    );
    let (message, media) = (fixture::mm(30), fixture::me(30));
    let url = fixture::media_url(&message, &media);
    let posted = fixture::picture(&kit, (&message, "here"), &[&url], 30).await;
    assert_eq!(posted.as_u16(), 200);
    kit.serve(&media, fixture::png(640, 480));
    run_pictures(&kit, 31).await;
    let jobs: Vec<Uuid> = sqlx::query_scalar("SELECT job_id FROM privacy.photo")
        .fetch_all(&pool)
        .await
        .expect("photos");
    assert_eq!(jobs, [second], "stored on job two");
    assert_ne!(first, second);
}

#[path = "intake_order_second_job/no_quotes.rs"]
mod no_quotes;

/// TD-CON-11: the raw SMS reply repeats the question once, with the disclosure
/// in front. It leaves the ZIP open and the next answer does not repeat the line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn who_is_this_precedes_the_open_question(pool: PgPool) {
    use laftly_intake::api::{ZIP_QUESTION_TEMPLATE, disclosure};
    use laftly_messaging::api::Language;
    let mut db = pool.acquire().await.expect("connection");
    setup(&mut db, &[DOOR, DOOR]).await;
    let her = contact(&mut db, 178).await;
    let first = sent(&mut db, her, "my front door is sticking badly", 0).await;
    assert!(first.contains(&ZIP_QUESTION_TEMPLATE));
    let line = disclosure(Language::En, false).expect("disclosure");
    let again = sent(&mut db, her, "Who is this?", 1).await;
    assert_eq!(again, [ZIP_QUESTION_TEMPLATE]);
    let texts: Vec<String> = sqlx::query_scalar(
        "SELECT body FROM messaging.outbox WHERE recipient_id=$1 AND template_id=$2",
    )
    .bind(her)
    .bind(ZIP_QUESTION_TEMPLATE)
    .fetch_all(&mut *db)
    .await
    .expect("ZIP texts");
    assert_eq!(texts.len(), 2);
    let zip = texts
        .iter()
        .find(|s| !s.starts_with(&line))
        .expect("original question");
    assert!(texts.contains(&format!("{line}\n{zip}")));
    assert!(
        sent(&mut db, her, "86403", 2)
            .await
            .contains(&HOW_SOON_TEMPLATE)
    );
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM messaging.outbox WHERE recipient_id=$1 AND template_id='consent'",
            her
        )
        .await,
        1
    );
}
