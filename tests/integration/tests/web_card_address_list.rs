//! T875, INT-027, INT-041, INT-043, INT-038, TXT-031. Fake data only.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff::civil::date;
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_intake::api::rules::{
    AgeStop, Inbound, NAME_ADDRESS_TEMPLATE, SAFETY_TEMPLATE, Settings, UNDER_18_TEMPLATE,
};
use laftly_intake::api::{
    CardIn, ChatError, ChatIn, ChatSettings, Checked, CodeStep, JobStart, NOT_COVERED_TEMPLATE,
    Opened, PageCard, RawReply, Taken, TextIn, answer_name_address_for_page,
    ask_name_address_for_page, begin_job, card_digest, chat_contact, chat_message, check_code,
    send_code, show_built_card_for_page, show_card_step_for_page, start_chat, web_dispatch,
    web_dispatch_with_secret,
};
use laftly_integration::set_app_role;
use laftly_licensing::api::import_city_list;
use laftly_messaging::api::Language;
use laftly_ops::api::Actor;
use laftly_privacy::api::Vault;
use laftly_quotes::api::{CardParts, Place, stored_card};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use std::collections::BTreeSet;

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

    /// Accept a fake send.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Accept only the fake code.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// Fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Fake vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Fixed test instant.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

/// Fake session key.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// Session `k`'s fake number, 928 555 01xx.
fn phone(k: u8) -> String {
    format!("928-555-01{k:02}")
}

/// Fake inbound message, after the verified session.
fn text_in(contact: Uuid, words: &str) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(contact.as_u128() + 1),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(5),
    }
}

/// A verified web-chat request on fake number `phone(k)`: (request, session, contact).
async fn web(db: &mut PgConnection, k: u8, words: &str) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    let session = start_chat(db, &key(k), None, at(0)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x8570_0000 + u128::from(k)),
        words,
        received_at: at(1),
    };
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    chat_message(db, &secret, &key(k), &first, s.settings)
        .await
        .expect("message");
    let number = SecretString::from(phone(k));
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
    let contact = chat_contact(db, &key(k))
        .await
        .expect("contact query")
        .expect("contact");
    (request, session, contact)
}

/// Area completion fixture, created after the request opened.
async fn area_done(db: &mut PgConnection, request: Uuid, contact: Uuid) {
    sqlx::query!(
        r#"INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) SELECT homeowner_id, $2, 'lake_havasu_city', opened_at + interval '1 minute' FROM intake.conversation WHERE id = $1"#,
        request,
        contact
    )
        .execute(db)
        .await
        .expect("property");
}

/// Count all outbox records in the isolated database.
async fn outbox(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM messaging.outbox"#)
        .fetch_one(db)
        .await
        .expect("outbox")
}

/// Count the real once/re-ask marker.
async fn markers(db: &mut PgConnection, request: Uuid) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'name_address_asked'"#,
        request
    )
    .fetch_one(&mut *db)
    .await
    .expect("count")
}

/// Open a job through intake; keeps the retention fixture current even on a later claim date.
async fn job_of(db: &mut PgConnection, request: Uuid) -> Uuid {
    let start = JobStart {
        conversation: request,
        words: "my kitchen sink is leaking",
        emergency: false,
        trade: "plumbing",
        at: at(4),
    };
    match begin_job(db, &start).await.expect("job") {
        Opened::Created(job) | Opened::Existing(job) => job,
        Opened::Refused => panic!("job refused"),
    }
}

/// A raw page turn: unique message ID and timestamp; raw text stays in the vault argument.
async fn raw_turn(
    db: &mut PgConnection,
    ids: (Uuid, Uuid, Uuid),
    words: &str,
    minute: i64,
) -> laftly_intake::api::PageNameAddress {
    let (request, session, contact) = ids;
    let mut msg = text_in(contact, words);
    msg.inbox_id = Uuid::new_v4();
    msg.received_at = at(minute);
    let raw = SecretString::from(words.to_owned());
    answer_name_address_for_page(
        db,
        (session, request),
        (
            &msg,
            RawReply {
                raw: &raw,
                vault: &vault(),
            },
        ),
        Settings::default(),
    )
    .await
    .expect("page raw turn")
}

async fn ready(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    let ids = web(db, k, "my sink leaks").await;
    area_done(db, ids.0, ids.2).await;
    job_of(db, ids.0).await;
    let msg = text_in(ids.2, "next");
    ask_name_address_for_page(db, ids.1, &msg, ids.0, true)
        .await
        .expect("ask")
        .expect("reply");
    ids
}

async fn count_marker(db: &mut PgConnection, request: Uuid, marker: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2",
    )
    .bind(request)
    .bind(marker)
    .fetch_one(db)
    .await
    .expect("marker")
}

/// Safety, SAFE, first miss, stored address: no homeowner outbox or card delivery.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn raw_address_reasks_and_stores_without_card(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 71).await;
    let before = outbox(&mut db).await;
    let hit = raw_turn(&mut db, ids, "I smell gas", 6).await;
    assert_eq!(hit.replies[0].template, SAFETY_TEMPLATE);
    assert_eq!(hit.taken, None);
    let safe = raw_turn(&mut db, ids, "SAFE", 7).await;
    assert_eq!(safe.replies[0].template, NAME_ADDRESS_TEMPLATE);
    assert_eq!(markers(&mut db, ids.0).await, 2);
    let miss = raw_turn(&mut db, ids, "Testa", 8).await;
    assert_eq!(miss.taken, Some(Taken::Again));
    assert_eq!(miss.replies[0].template, NAME_ADDRESS_TEMPLATE);
    assert_eq!(markers(&mut db, ids.0).await, 3);
    let stored = raw_turn(&mut db, ids, "Testa 12 Sample Street", 9).await;
    assert_eq!(stored.taken, Some(Taken::Stored(ids.2)));
    assert!(stored.replies.is_empty());
    assert_eq!(count_marker(&mut db, ids.0, "address_contact").await, 1);
    assert!(
        laftly_quotes::api::unsent_cards(&mut db, ids.0)
            .await
            .expect("cards")
            .is_empty()
    );
    assert_eq!(outbox(&mut db).await, before);
}

/// Rows of `table` (`intake_answer` or `consent_record`) for the request; never reads words.
async fn rows(db: &mut PgConnection, table: &str, request: Uuid) -> i64 {
    let sql = match table {
        "intake_answer" => "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1",
        _ => "SELECT count(*) FROM intake.consent_record WHERE conversation_id = $1",
    };
    sqlx::query_scalar(sql)
        .bind(request)
        .fetch_one(db)
        .await
        .expect("rows")
}

/// An under-13 stop purges the session and the request's answers through T874's purge, keeps
/// the consent record and stores no raw address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn raw_under_13_forgets_session(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 72).await;
    assert!(rows(&mut db, "intake_answer", ids.0).await > 0);
    let before = outbox(&mut db).await;
    let stop = raw_turn(&mut db, ids, "I am 12 years old", 6).await;
    assert_eq!(stop.age, Some(AgeStop::Under13));
    assert!(stop.replies.iter().any(|r| r.template == UNDER_18_TEMPLATE));
    assert_eq!(stop.taken, None);
    let sessions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM intake.web_chat_session WHERE id = $1 AND contact_id IS NULL AND age_stopped")
            .bind(ids.1)
            .fetch_one(&mut *db)
            .await
            .expect("session");
    assert_eq!(sessions, 1);
    assert_eq!(rows(&mut db, "intake_answer", ids.0).await, 0);
    assert_eq!(rows(&mut db, "consent_record", ids.0).await, 1);
    assert_eq!(outbox(&mut db).await, before);
}

/// A 13-17 stop closes the request, keeps its markers and consent record, and texts nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn raw_under_18_closes_and_keeps_markers(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 75).await;
    let before = outbox(&mut db).await;
    let stop = raw_turn(&mut db, ids, "I am 15 years old", 6).await;
    assert_eq!(stop.age, Some(AgeStop::Under18));
    assert!(stop.replies.iter().any(|r| r.template == UNDER_18_TEMPLATE));
    assert_eq!(stop.taken, None);
    let closed: bool =
        sqlx::query_scalar("SELECT closed_at IS NOT NULL FROM intake.conversation WHERE id = $1")
            .bind(ids.0)
            .fetch_one(&mut *db)
            .await
            .expect("closed");
    assert!(closed);
    assert!(markers(&mut db, ids.0).await > 0);
    assert_eq!(rows(&mut db, "consent_record", ids.0).await, 1);
    assert_eq!(count_marker(&mut db, ids.0, "address_contact").await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

/// A prepared card is committed, but page presentation and the timer are T860's.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_card_keeps_revision_without_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 73).await;
    let job = job_of(&mut db, ids.0).await;
    let before = outbox(&mut db).await;
    let card = CardIn {
        conversation: ids.0,
        job,
        category: "plumbing".to_owned(),
        candidates: vec![],
        parts: CardParts {
            category: "Plumbing".to_owned(),
            town: "Lake Havasu City".to_owned(),
            place: Place::House,
            description: String::new(),
            answers: vec![],
            timing: None,
            danger: None,
            photos: vec![],
            concept: None,
        },
    };
    let built = show_built_card_for_page(&mut db, (ids.1, ids.2), &card, at(6))
        .await
        .expect("build")
        .expect("card");
    let kept = stored_card(&mut db, job, &card_digest(built.text()))
        .await
        .expect("read")
        .expect("revision");
    assert_eq!(kept.card, built);
    assert_eq!(outbox(&mut db).await, before);
    assert_eq!(
        count_marker(&mut db, ids.0, &format!("card.{}", job.simple())).await,
        0
    );
}

async fn list_turn(
    db: &mut PgConnection,
    ids: (Uuid, Uuid, Uuid),
    word: &str,
    minute: i64,
) -> laftly_intake::api::WebTurn {
    let mut msg = text_in(ids.2, word);
    msg.inbox_id = Uuid::new_v4();
    msg.received_at = at(minute);
    let settings = Settings {
        spanish_conversations_on: true,
        ..Settings::default()
    };
    web_dispatch(db, (ids.1, ids.0), &msg, settings)
        .await
        .expect("LIST page")
}

/// No quotes: LIST is a command, not a name/address, and keeps the question open.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn list_none_and_held_list_lead(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 74).await;
    let before = outbox(&mut db).await;
    let listed = list_turn(&mut db, ids, "LISTA", 6).await;
    assert_eq!(
        listed
            .replies
            .iter()
            .map(|r| r.template)
            .collect::<Vec<_>>(),
        ["web_list_none", NAME_ADDRESS_TEMPLATE]
    );
    assert!(listed.replies[0].body.contains("Aún no hay cotizaciones."));
    assert_eq!(count_marker(&mut db, ids.0, "address_contact").await, 0);
    assert!(
        laftly_intake::api::name_address_open(&mut db, ids.2)
            .await
            .expect("open")
    );
    raw_turn(&mut db, ids, "I smell gas", 7).await;
    let held = list_turn(&mut db, ids, "LIST", 8).await;
    assert_eq!(held.replies[0].template, SAFETY_TEMPLATE);
    assert_eq!(held.replies[1].template, "web_list_none");
    assert_eq!(outbox(&mut db).await, before);
}

/// A confirmed, unwithdrawn fake quote (the same fixture shape as quote_texts.rs).
async fn quote(db: &mut PgConnection, job: Uuid) {
    sqlx::query("INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site, notes, original, ai_read, confirmed, received_at) VALUES ($1, $2, 'firm', 20000, false, '', '', false, true, now())")
        .bind(job).bind(Uuid::new_v4()).execute(db).await.expect("quote");
}

/// One quoted job needs the real T859 secret-bearing route, never a session or job ID.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn list_one_private_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 75).await;
    let job = job_of(&mut db, ids.0).await;
    quote(&mut db, job).await;
    let before = outbox(&mut db).await;
    let input = ChatIn {
        message_id: Uuid::new_v4(),
        words: "LIST",
        received_at: at(6),
    };
    let settings = Settings {
        spanish_conversations_on: true,
        ..Settings::default()
    };
    let turn = web_dispatch_with_secret(&mut db, &secret(), &key(75), &input, settings)
        .await
        .expect("LIST page");
    assert_eq!(turn.replies.len(), 1);
    assert_eq!(turn.replies[0].template, "web_list_link");
    assert!(turn.replies[0].body.contains("/q/"));
    assert!(!turn.replies[0].body.contains(&job.to_string()));
    assert!(!turn.replies[0].body.contains(&ids.1.to_string()));
    assert_eq!(outbox(&mut db).await, before);
}

/// The entry without the ID secret refuses a single quote, rolling back all turn writes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn list_one_without_secret_refuses(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 77).await;
    let job = job_of(&mut db, ids.0).await;
    quote(&mut db, job).await;
    let before = outbox(&mut db).await;
    let answers = "SELECT count(*) FROM intake.intake_answer";
    let before_answers: i64 = sqlx::query_scalar(answers)
        .fetch_one(&mut *db)
        .await
        .expect("answers before LIST");
    let mut msg = text_in(ids.2, "LIST");
    msg.inbox_id = Uuid::new_v4();
    msg.received_at = at(6);
    let settings = Settings {
        spanish_conversations_on: true,
        ..Settings::default()
    };
    let result = web_dispatch(&mut db, (ids.1, ids.0), &msg, settings).await;
    assert!(result.is_err());
    assert_eq!(outbox(&mut db).await, before);
    let after_answers: i64 = sqlx::query_scalar(answers)
        .fetch_one(&mut *db)
        .await
        .expect("answers after LIST");
    assert_eq!(after_answers, before_answers);
}

/// Several quoted jobs ask which request rather than treating LIST as a question answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn list_several_asks_which(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = ready(&mut db, 76).await;
    let first = job_of(&mut db, ids.0).await;
    let start = JobStart {
        conversation: ids.0,
        words: "repair my broken air conditioner",
        emergency: false,
        trade: "hvac_repair",
        at: at(5),
    };
    let Opened::Created(second) = begin_job(&mut db, &start).await.expect("second") else {
        panic!("second job")
    };
    quote(&mut db, first).await;
    quote(&mut db, second).await;
    let before = outbox(&mut db).await;
    let turn = list_turn(&mut db, ids, "LIST", 6).await;
    assert_eq!(turn.replies.len(), 1);
    assert_eq!(turn.replies[0].template, "quote_list_which");
    assert_eq!(count_marker(&mut db, ids.0, "address_contact").await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

const TOWN: &str = "lake_havasu_city";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7321,Sample Fixit One LLC,,,2019-03-04\nCL-7322,Sample Fixit Two LLC,,,2019-03-04\n";

/// An active, welcomed fake handyman business serving the town, ticking door repair.
async fn business(db: &mut PgConnection, name: &str) {
    business_for(db, name, ("handyman", "door repair")).await;
}

/// An active, welcomed fake business serving the town in one trade, ticking one job type.
async fn business_for(db: &mut PgConnection, name: &str, (trade, job_type): (&str, &str)) {
    let b = create(db, false, at(-60)).await.expect("business");
    sqlx::query(
        "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, $2, now(), ARRAY[$3])",
    )
    .bind(b)
    .bind(Uuid::new_v4())
    .bind(trade)
    .execute(&mut *db)
    .await
    .expect("signed up as a handyman");
    add_owner(db, b, Uuid::new_v4(), at(-60))
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let checked = apply(db, b, Event::Checked(ok), Actor::System, at(-60)).await;
    checked.expect("active");
    request_welcome(db, b, at(-60)).await.expect("welcome");
    welcome_sent(db, b, at(-60)).await.expect("sent");
    save_business_name(db, b, (name, None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = JobTypeChoice::new(trade, job_type);
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
}

/// Catalog, fake city list, two fake businesses, app role; then a page request answered up to
/// a stored raw address. Returns (request, session, contact).
async fn address_stored(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    load_embedded(db).await.expect("catalog");
    let listed = import_city_list(db, date(2026, 11, 1), CITY).await;
    listed.expect("city list");
    business(db, "Sample Fixit One LLC").await;
    business(db, "Sample Fixit Two LLC").await;
    set_app_role(db).await.expect("SET ROLE laftly_app");
    let ids = web(db, k, "my front door is sticking badly").await;
    // The first page turn asks the ZIP; her answers then follow the page order (TD-INT-30).
    let words = [
        "86403",
        "86403",
        "door repair",
        "2",
        "door repair",
        "1",
        "not sure",
    ];
    let last = ["it sticks at the top", "no"];
    for (minute, word) in (5..).zip(words.into_iter().chain(last)) {
        list_turn(db, ids, word, minute).await;
    }
    assert!(markers(db, ids.0).await > 0, "name/address asked");
    let stored = raw_turn(db, ids, "Testa 12 Sample Street", 20).await;
    assert_eq!(stored.taken, Some(Taken::Stored(ids.2)));
    ids
}

/// Fixed-SQL count.
async fn count(db: &mut PgConnection, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect("count")
}

/// The page card step for request `ids` at `minute`.
async fn page_card(db: &mut PgConnection, ids: (Uuid, Uuid, Uuid), minute: i64) -> PageCard {
    let mut msg = text_in(ids.2, "");
    msg.inbox_id = Uuid::new_v4();
    msg.received_at = at(minute);
    show_card_step_for_page(db, ids.1, (&msg, ids.0))
        .await
        .expect("page card")
}

/// INT-041, D-5997: the page step commits the card revision with no shown state, no card timer
/// and no homeowner text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_card_step_commits_revision_without_shown_state(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = address_stored(&mut db, 76).await;
    let before = outbox(&mut db).await;
    let PageCard::Built(job, built) = page_card(&mut db, ids, 21).await else {
        panic!("card not built")
    };
    let kept = stored_card(&mut db, job, &card_digest(built.text()))
        .await
        .expect("read")
        .expect("revision");
    assert_eq!(kept.card, built);
    assert_eq!(
        count_marker(&mut db, ids.0, &format!("card.{}", job.simple())).await,
        0
    );
    let timers = "SELECT count(*) FROM core.task WHERE kind = 'intake.card_timer'";
    assert_eq!(count(&mut db, timers).await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-004, INT-041: during a 911 hold the page step builds no card and queues nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_card_step_skips_while_held(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = address_stored(&mut db, 77).await;
    let hold = list_turn(&mut db, ids, "I smell gas", 21).await;
    assert!(hold.replies.iter().any(|r| r.template == SAFETY_TEMPLATE));
    let before = outbox(&mut db).await;
    let card = page_card(&mut db, ids, 22).await;
    assert_eq!(card, PageCard::Skipped);
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM quotes.shown_card").await,
        0
    );
    let timers = "SELECT count(*) FROM core.task WHERE kind = 'intake.card_timer'";
    assert_eq!(count(&mut db, timers).await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

/// A fake moving request on the page answered up to a stored raw address, with one fake mover
/// serving the town. Returns (request, session, contact).
async fn mover_stored(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    load_embedded(db).await.expect("catalog");
    let listed = import_city_list(db, date(2026, 11, 1), CITY).await;
    listed.expect("city list");
    business_for(db, "Sample Fixit One LLC", ("local_moving", "in-town move")).await;
    set_app_role(db).await.expect("SET ROLE laftly_app");
    let ids = web(db, k, "Need movers next week").await;
    let words = [
        "86403",
        "86403",
        "Need movers next week",
        "2",
        "1",
        "1",
        "1",
        "1",
        "no",
    ];
    for (minute, word) in (5..).zip(words) {
        list_turn(db, ids, word, minute).await;
    }
    assert!(markers(db, ids.0).await > 0, "name/address asked");
    let stored = raw_turn(db, ids, "Testa 12 Sample Street", 20).await;
    assert_eq!(stored.taken, Some(Taken::Stored(ids.2)));
    ids
}

/// LIC-017, INT-041 (D-5997): kept words naming a move out of Arizona, picked up after the
/// address, refuse the page card through the shared routing refusal: the not-covered page reply,
/// no card revision stored, no card timer and no homeowner text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_card_step_refuses_a_move_out_of_arizona(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids = mover_stored(&mut db, 78).await;
    sqlx::query(
        "INSERT INTO quotes.job_description (request_id, job_id, message_id, words, recorded_at) \
         SELECT id, job_id, $2, 'the truck goes to Vegas', now() FROM intake.conversation \
         WHERE id = $1",
    )
    .bind(ids.0)
    .bind(Uuid::new_v4())
    .execute(&mut *db)
    .await
    .expect("kept words");
    let before = outbox(&mut db).await;
    let PageCard::Replies(replies) = page_card(&mut db, ids, 21).await else {
        panic!("card not refused")
    };
    let templates: Vec<_> = replies.iter().map(|r| r.template).collect();
    assert_eq!(templates, [NOT_COVERED_TEMPLATE]);
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM quotes.shown_card").await,
        0
    );
    let timers = "SELECT count(*) FROM core.task WHERE kind = 'intake.card_timer'";
    assert_eq!(count(&mut db, timers).await, 0);
    assert_eq!(outbox(&mut db).await, before);
}
