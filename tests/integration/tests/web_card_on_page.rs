//! T860 (INT-041, TXT-032, CON-007, TXT-034, CON-021; TD-TXT-25; D-5848,
//! D-5989, D-5995, D-5997, D-6037, D-6101, D-6146). Fake data only.
//! Prepared verified page dispatch follows T864/T858/T875 drafts; never switches the served chat.
//! The fixture acknowledges a successful server render; the served route remains T801-owned.
use jiff::civil::date;
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_core::api::Claimed;
use laftly_intake::api::rules::{NAME_ADDRESS_TEMPLATE, SAFETY_TEMPLATE};
use laftly_intake::api::{
    CARD_EDIT_TEMPLATE, CARD_SHOWN_TEMPLATE, CARD_TIMER_KIND, CARDS_APPROVED_KIND, CardIn,
    CardsOutKeys, ChatError, ChatIn, ChatSettings, Checked, CodeStep, PAGE_CARD_TIMER_KIND,
    PageReply, RawReply, TRADE_QUESTION_TEMPLATE, chat_contact, chat_message, check_code_replay,
    reshow_page_card, run_cards_approved_at, run_page_card_timer_at, safe_hold, send_code,
    show_built_card_for_page, start_chat, web_dispatch, web_dispatch_rendered,
};
use laftly_integration::set_app_role;
use laftly_licensing::api::{ROC_HEADER, import_city_list, import_roc_list};
use laftly_messaging::api::{Language, UpdateChannel, set_update_channel};
use laftly_ops::api::Actor;
use laftly_privacy::api::{UpdateAddress, mark_update_bounced, store_update_address};
use laftly_quotes::api::{CardParts, NOT_UPDATE_TEXTS, Place, Shape, UPDATE_TEXTS, scan};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
const TOWN: &str = "lake_havasu_city";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\nCL-7301,Sample Hinge One LLC,,,2019-03-04\nCL-7302,Sample Hinge Two LLC,,,2019-03-04\n";
const ROC_NUMBER: &str = "ROC900137";
const DOOR: (bool, (&str, &str)) = (true, ("handyman", "door repair"));
const FIRST: &str = "my front door is sticking badly";
const TOILET: (bool, (&str, &str)) = (false, ("plumbing_repair", "toilet repair"));
const TWO: &str = "the front door sticks and the toilet runs";
const ADDRESS: &str = "Zelda 12 Test St";
const RIGHT: &str = "246810";
const NOTICE: &str = "cards_out_web";
/// A fixed page/worker clock in minutes after 11:00 Arizona.
fn at(minute: i64) -> Timestamp {
    az("2026-11-02T11:00:00-07:00") + SignedDuration::from_mins(minute)
}
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_intake::api::TextIn;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_privacy::api::Vault;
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
/// An ID-scoped scalar count; SQL must be a literal.
async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}
/// The fake code step: the right code is [`RIGHT`]; every call is counted.
#[derive(Default)]
struct FakeVerify {
    sends: AtomicUsize,
    checks: AtomicUsize,
}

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

    /// Fake delivery, never contacts a vendor.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    /// Fake verification, fixed code.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        Ok(code == RIGHT)
    }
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

/// A verified session and its own request, contact and first job.
#[derive(Clone, Copy)]
struct Page {
    session: Uuid,
    req: Uuid,
    her: Uuid,
    job: Uuid,
}
/// Open the real page fixture from T864's draft, replaying the homeowner's pre-code description.
async fn open(db: &mut PgConnection) -> Page {
    open_with(db, FIRST).await
}
/// [`open`] with the given pre-code description.
async fn open_with(db: &mut PgConnection, said_first: &str) -> Page {
    let key = SecretString::from("fake-session-key-t860".to_owned());
    let phone = SecretString::from("+19285550181".to_owned());
    let fake = FakeVerify::default();
    let session = start_chat(db, &key, None, at(0)).await.expect("session");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x860001),
        words: said_first,
        received_at: at(1),
    };
    chat_message(db, &secret(), &key, &first, Settings::default())
        .await
        .expect("message");
    send_code(db, (&vault(), &fake), &key, &phone, at(2))
        .await
        .expect("code");
    let said = SecretString::from(format!("you {said_first}"));
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let (checked, _) = check_code_replay(
        db,
        (&secret(), &vault(), &fake),
        &key,
        (&phone, RIGHT, Some(&said)),
        (settings, at(3)),
    )
    .await
    .expect("verified");
    let Checked::Verified(req, _) = checked else {
        panic!("verified request")
    };
    let her = chat_contact(db, &key)
        .await
        .expect("contact result")
        .expect("contact");
    let job = sqlx::query_scalar("SELECT job_id FROM intake.conversation WHERE id=$1")
        .bind(req)
        .fetch_one(db)
        .await
        .expect("first job");
    Page {
        session,
        req,
        her,
        job,
    }
}
/// Prepared verified dispatch with an explicit successful render completion.
async fn turn(
    db: &mut PgConnection,
    p: Page,
    words: &str,
    minute: i64,
    id: u128,
) -> Vec<PageReply> {
    let input = msg(p.her, words, at(minute), id);
    let raw = SecretString::from(words.to_owned());
    let (turn, _) = web_dispatch_rendered(
        db,
        (p.session, p.req),
        (
            &input,
            RawReply {
                raw: &raw,
                vault: &vault(),
            },
            &secret(),
        ),
        Settings::default(),
        |_| Ok(((), at(minute))),
    )
    .await
    .expect("page turn");
    turn.replies
}
/// A turn through the same verified page, with a distinct message ID.
async fn page(db: &mut PgConnection, p: Page, words: &str, minute: i64) -> Vec<PageReply> {
    turn(db, p, words, minute, 0x860100 + minute as u128).await
}
/// Homeowner carrier outbox baseline (only after verification).
async fn outbox(db: &mut PgConnection, p: Page) -> i64 {
    count(db, "SELECT count(*) FROM messaging.outbox WHERE recipient_kind='homeowner' AND recipient_id=$1", p.her).await
}
/// Advance to the open name/address question using the existing TD-INT-47 sequence.
async fn to_address(db: &mut PgConnection, p: Page) {
    let mut last = Vec::new();
    for (minute, words) in (4..).zip([
        "86403",
        "2",
        "door repair",
        "1",
        "not sure",
        "it sticks at the top",
        "no",
    ]) {
        last = page(db, p, words, minute).await;
    }
    assert!(
        last.iter().any(|r| r.template == NAME_ADDRESS_TEMPLATE),
        "address question is open"
    );
}
/// The card follows durable address storage. Do not require adjacency; T878 may add step 11a.
async fn address_card(db: &mut PgConnection, p: Page, address: &str) -> Vec<PageReply> {
    let lines = page(db, p, address, 11).await;
    let stored: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 \
         AND question_id='address_contact' AND choice=$2",
    )
    .bind(p.req)
    .bind(p.her.simple().to_string())
    .fetch_one(&mut *db)
    .await
    .expect("stored address contact");
    assert_eq!(stored, 1, "address stored");
    assert!(
        lines
            .iter()
            .any(|r| r.template == CARD_SHOWN_TEMPLATE || r.body.contains("door is sticking")),
        "card returned on page"
    );
    assert!(
        lines
            .iter()
            .all(|r| !r.body.contains("12 Test St") && !r.body.contains("Zelda")),
        "no contact echo"
    );
    lines
}
/// All timer rows for this job, including SMS legacy timers; snapshot identity and due time.
async fn timers(db: &mut PgConnection, p: Page) -> Vec<(i64, String, jiff_sqlx::Timestamp)> {
    sqlx::query_as("SELECT id,kind,run_at FROM core.task WHERE payload->>'job'=$1 AND kind LIKE '%card%timer%' ORDER BY id")
        .bind(p.job.to_string()).fetch_all(db).await.expect("timers")
}
/// Actual approved events for this job.
async fn approvals(db: &mut PgConnection, p: Page) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind=$1 AND payload->>'job'=$2")
        .bind(CARDS_APPROVED_KIND)
        .bind(p.job.to_string())
        .fetch_one(db)
        .await
        .expect("approvals")
}
/// An authorized web address results in the card, with no new SMS homeowner rows.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_card_follows_stored_address_without_outbox(
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    to_address(&mut db, p).await;
    assert!(timers(&mut db, p).await.is_empty());
    let lines = address_card(&mut db, p, ADDRESS).await;
    let card = &lines
        .iter()
        .find(|r| r.template == CARD_SHOWN_TEMPLATE)
        .expect("card")
        .body;
    for text in ["Door repair", "How many items or spots?", "Not sure"] {
        assert!(card.contains(text));
    }
    assert!(!card.contains("it sticks at the top"));
    assert_eq!(outbox(&mut db, p).await, base);
    assert_eq!(approvals(&mut db, p).await, 0);
}
/// D-6146: address-screen context precedes the general 911 screen; fake street with smoke token.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_address_smoke_word_is_not_a_911_hold(
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    to_address(&mut db, p).await;
    // D-6632: an invented street with D-6146's smoke stem in place of a real street name.
    let lines = address_card(&mut db, p, "Zelda 12 Smoke Test St").await;
    assert!(!lines.iter().any(|r| r.template == SAFETY_TEMPLATE));
    assert!(!safe_hold(&mut db, p.req).await.expect("hold"));
    assert_eq!(outbox(&mut db, p).await, base);
}
/// Keeping a card without ever rendering it does not start either timer or approve the card.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_kept_card_never_rendered_has_no_timer(
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    let parts = CardParts {
        category: "Handyman".to_owned(),
        town: "Lake Havasu City".to_owned(),
        place: Place::House,
        description: String::new(),
        answers: Vec::new(),
        timing: None,
        danger: None,
        photos: Vec::new(),
        concept: None,
    };
    let input = CardIn {
        conversation: p.req,
        job: p.job,
        parts,
        category: "handyman".to_owned(),
        candidates: vec!["door repair".to_owned()],
    };
    // Keeping the card alone is not a successful page render.
    show_built_card_for_page(&mut db, (p.session, p.her), &input, at(5))
        .await
        .expect("kept card");
    assert!(timers(&mut db, p).await.is_empty());
    assert_eq!(approvals(&mut db, p).await, 0);
    assert_eq!(outbox(&mut db, p).await, base);
}
/// Rendered current revision gets a distinct page timer due 30 minutes after render.
async fn shown(db: &mut PgConnection, p: Page) -> Vec<(i64, String, jiff_sqlx::Timestamp)> {
    to_address(db, p).await;
    address_card(db, p, ADDRESS).await;
    let rows = timers(db, p).await;
    assert_eq!(rows.len(), 1);
    assert_ne!(rows[0].1, CARD_TIMER_KIND);
    assert_eq!(rows[0].2.to_jiff(), at(41));
    rows
}
/// D-6101: same address POST after success re-shows the card; timer ID/due unchanged.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_address_replay_keeps_original_timer(
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    let original = shown(&mut db, p).await;
    let replay = turn(&mut db, p, ADDRESS, 12, 0x860100 + 11).await;
    assert!(
        replay
            .iter()
            .any(|r| r.template == CARD_SHOWN_TEMPLATE || r.body.contains("door is sticking"))
    );
    assert_eq!(timers(&mut db, p).await, original);
    assert_eq!(outbox(&mut db, p).await, base);
}
/// SEND applies once to the shown revision without an SMS outbox.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_send_approves_shown_revision_once(
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    shown(&mut db, p).await;
    assert_eq!(approvals(&mut db, p).await, 0);
    let lines = page(&mut db, p, "SEND", 12).await;
    assert!(
        lines
            .iter()
            .any(|r| r.template == laftly_intake::api::PAGE_APPROVED)
    );
    assert_eq!(approvals(&mut db, p).await, 1);
    turn(&mut db, p, "SEND", 13, 0x860100 + 12).await;
    assert_eq!(approvals(&mut db, p).await, 1);
    assert_eq!(outbox(&mut db, p).await, base);
}
/// INT-041, INT-043: page SEND on a two-job request asks the second job's first question in
/// the same turn (as the SMS SEND path does), and SEND is never kept as that question's answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_send_asks_second_job_first_question(
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
) {
    setup(&mut db, &[DOOR, TOILET]).await;
    let p = open_with(&mut db, TWO).await;
    let base = outbox(&mut db, p).await;
    page(&mut db, p, "ALSO", 3).await;
    to_address(&mut db, p).await;
    address_card(&mut db, p, ADDRESS).await;
    let answers = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 \
                   AND question_id LIKE 'bank.%' AND choice IS NOT NULL";
    let before = count(&mut db, answers, p.req).await;
    let sent = page(&mut db, p, "SEND", 12).await;
    assert_eq!(approvals(&mut db, p).await, 1);
    assert!(
        sent.iter().any(|r| r.template == TRADE_QUESTION_TEMPLATE),
        "second job's first question shown on the page: {:?}",
        sent.iter().map(|r| r.template).collect::<Vec<_>>()
    );
    assert_eq!(
        count(&mut db, answers, p.req).await,
        before,
        "SEND kept as no answer"
    );
    assert_eq!(outbox(&mut db, p).await, base);
}
/// EDIT asks on page, stores no approval, and the changed card needs its own revision.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_edit_does_not_queue_ask_edit_text(
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    shown(&mut db, p).await;
    let edit = page(&mut db, p, "EDIT", 12).await;
    assert!(edit.iter().any(|r| r.template == CARD_EDIT_TEMPLATE));
    assert_eq!(approvals(&mut db, p).await, 0);
    let changed = page(&mut db, p, "the top hinge is loose too", 13).await;
    assert!(changed.iter().any(|r| r.body.contains("hinge is loose")));
    assert_eq!(approvals(&mut db, p).await, 0);
    assert_eq!(outbox(&mut db, p).await, base);
}
/// Cards-out handler consumes the real approval event, not a planted page notice.
async fn cards_out(pool: &PgPool, p: Page) {
    let (id, payload): (i64, Value) = sqlx::query_as("SELECT id,payload FROM core.task WHERE kind=$1 AND payload->>'job'=$2 ORDER BY id DESC LIMIT 1")
        .bind(CARDS_APPROVED_KIND).bind(p.job.to_string()).fetch_one(pool).await.expect("approval");
    let task = Claimed {
        id,
        kind: CARDS_APPROVED_KIND.to_owned(),
        payload,
        attempts: 1,
    };
    run_cards_approved_at(
        pool.clone(),
        Arc::new(CardsOutKeys::new(secret(), vault())),
        task,
        at(14),
    )
    .await
    .expect("cards out");
}
/// Durable notice data, as written by the worker and not reconstructed from browser text.
type Notice = (
    i64,
    bool,
    Option<jiff_sqlx::Timestamp>,
    Option<jiff_sqlx::Timestamp>,
);
/// Fetch the durable notice rows created by migration 0221.
async fn notices(db: &mut PgConnection, p: Page) -> Vec<Notice> {
    sqlx::query_as("SELECT count::bigint,mail_on_file,held_until,shown_at FROM intake.page_notice WHERE job=$1 ORDER BY kind")
        .bind(p.job).fetch_all(db).await.expect("notices")
}
/// Get one approved web job before cards-out; test may change update channel before the worker.
async fn approved(db: &mut PgConnection) -> (Page, i64) {
    setup(db, &[DOOR, DOOR]).await;
    let p = open(db).await;
    let base = outbox(db, p).await;
    shown(db, p).await;
    page(db, p, "SEND", 12).await;
    assert_eq!(approvals(db, p).await, 1);
    (p, base)
}
/// Worker after browser response; repeat worker preserves count; authorized next turn displays once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_notice_is_durable_original_and_shown_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (p, base) = approved(&mut db).await;
    assert!(notices(&mut db, p).await.is_empty());
    let ids = (p.session, p.req, p.her);
    let key = secret();
    let before = (&key, at(13), Settings::default());
    let waiting = laftly_intake::api::render_page_notices(&mut db, ids, before, |_| Ok(()));
    assert!(waiting.await.expect("worker has not run").is_none());
    cards_out(&pool, p).await;
    let pending = notices(&mut db, p).await;
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].0, 2);
    assert!(!pending[0].1);
    assert!(pending[0].3.is_none());
    cards_out(&pool, p).await;
    assert_eq!(notices(&mut db, p).await, pending);
    let args = (&key, at(15), Settings::default());
    let failed = laftly_intake::api::render_page_notices(&mut db, ids, args, |_| {
        Err::<(), _>(laftly_intake::api::IntakeError::Template)
    })
    .await;
    assert!(failed.is_err());
    assert_eq!(notices(&mut db, p).await, pending);
    let next = laftly_intake::api::render_page_notices(&mut db, ids, args, |turn| {
        Ok(turn.replies.clone())
    })
    .await
    .expect("render without a new answer")
    .expect("delivery result");
    assert_eq!(next.iter().filter(|r| r.template == NOTICE).count(), 1);
    let body = &next
        .iter()
        .find(|r| r.template == NOTICE)
        .expect("notice")
        .body;
    assert!(body.contains("Your quotes will show on your quote page:"));
    let displayed = notices(&mut db, p).await;
    assert_eq!(displayed[0].0, pending[0].0);
    assert!(displayed[0].3.is_some());
    assert!(
        !page(&mut db, p, "anything else", 16)
            .await
            .iter()
            .any(|r| r.template == NOTICE)
    );
    assert_eq!(notices(&mut db, p).await, displayed);
    assert_eq!(outbox(&mut db, p).await, base);
}
/// Wrong session cannot display or stamp the notice, while the correct session can.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_notice_requires_verified_current_session(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (p, base) = approved(&mut db).await;
    cards_out(&pool, p).await;
    let pending = notices(&mut db, p).await;
    let wrong = msg(p.her, "show me", at(15), 0x860777);
    let denied = web_dispatch(
        &mut db,
        (Uuid::from_u128(0x860bad), p.req),
        &wrong,
        Settings::default(),
    )
    .await;
    assert!(denied.is_err());
    assert_eq!(notices(&mut db, p).await, pending);
    assert!(
        page(&mut db, p, "anything else", 16)
            .await
            .iter()
            .any(|r| r.template == NOTICE)
    );
    assert_eq!(outbox(&mut db, p).await, base);
}
/// D-5848, TXT-032: a request that switched to texts before the worker gets the text path, so
/// no page notice is written.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_sms_switch_writes_no_page_notice(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (p, _) = approved(&mut db).await;
    sqlx::query(
        "INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, inbox_id, \
         consent_version, consented_at) SELECT homeowner_id, id, 'sms', gen_random_uuid(), \
         'con_031.v1', $2 FROM intake.conversation WHERE id = $1",
    )
    .bind(p.req)
    .bind(jiff_sqlx::ToSqlx::to_sqlx(at(13)))
    .execute(&mut *db)
    .await
    .expect("sms consent");
    cards_out(&pool, p).await;
    assert!(notices(&mut db, p).await.is_empty());
}
/// Update-address and channel state are snapshotted at write, not reconstructed at display.
async fn email_case(pool: PgPool, channel: UpdateChannel, bounced: bool, expected: bool) {
    let mut db = pool.acquire().await.expect("db");
    let (p, base) = approved(&mut db).await;
    let address = UpdateAddress::parse("zelda@example.invalid").expect("fake email");
    let row = store_update_address(&mut db, &vault(), p.her, &address, at(13))
        .await
        .expect("stored update address");
    set_update_channel(&mut db, p.her, channel, at(13))
        .await
        .expect("channel");
    if bounced {
        mark_update_bounced(&mut db, row, at(13))
            .await
            .expect("bounce");
    }
    cards_out(&pool, p).await;
    let saved = notices(&mut db, p).await;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].1, expected);
    set_update_channel(
        &mut db,
        p.her,
        if expected {
            UpdateChannel::Text
        } else {
            UpdateChannel::Both
        },
        at(15),
    )
    .await
    .expect("change channel");
    cards_out(&pool, p).await;
    assert_eq!(notices(&mut db, p).await, saved);
    let shown = page(&mut db, p, "anything else", 16).await;
    let body = &shown
        .iter()
        .find(|r| r.template == NOTICE)
        .expect("notice")
        .body;
    assert_eq!(
        body.contains("We'll email you when the first quote comes in."),
        expected
    );
    assert_eq!(
        body.contains("Your quotes will show on your quote page:"),
        !expected
    );
    assert_eq!(outbox(&mut db, p).await, base);
}
/// Email channel, not bounced.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_email_channel_snapshot(pool: PgPool) {
    email_case(pool, UpdateChannel::Email, false, true).await;
}
/// Both channel, not bounced.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_both_channel_snapshot(pool: PgPool) {
    email_case(pool, UpdateChannel::Both, false, true).await;
}
/// A bounced update address is not on file for this copy decision.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_bounced_email_snapshot(pool: PgPool) {
    email_case(pool, UpdateChannel::Email, true, false).await;
}
/// An address with Text channel does not qualify for email wording.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_text_channel_snapshot(pool: PgPool) {
    email_case(pool, UpdateChannel::Text, false, false).await;
}
/// Every page-added reply must lead with the INT-004 warning while page SAFE is pending.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_hold_warning_leads_added_replies(mut db: sqlx::pool::PoolConnection<sqlx::Postgres>) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    to_address(&mut db, p).await;
    let alarm = page(&mut db, p, "I smell gas in the kitchen", 11).await;
    assert_eq!(alarm.first().map(|r| r.template), Some(SAFETY_TEMPLATE));
    let held = page(&mut db, p, ADDRESS, 12).await;
    assert_eq!(held.first().map(|r| r.template), Some(SAFETY_TEMPLATE));
    assert_eq!(approvals(&mut db, p).await, 0);
    assert_eq!(outbox(&mut db, p).await, base);
}
/// Capped homeowner update registry and actual TD-TXT-25 scan.
#[test]
fn cards_out_web_template_is_capped_and_passes_scan() {
    assert_eq!(
        UPDATE_TEXTS
            .iter()
            .filter(|(key, _)| *key == NOTICE)
            .count(),
        1
    );
    assert!(
        UPDATE_TEXTS
            .iter()
            .any(|(key, shape)| *key == NOTICE && *shape == Shape::Capped)
    );
    assert!(!NOT_UPDATE_TEXTS.contains(&NOTICE));
    assert!(scan().expect("update scan").is_empty());
}
/// A failed render must roll back the stored address, show marker and timer together.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_failed_render_never_starts_timer(mut db: sqlx::pool::PoolConnection<sqlx::Postgres>) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    to_address(&mut db, p).await;
    let input = msg(p.her, ADDRESS, at(11), 0x860abc);
    let raw = SecretString::from(ADDRESS.to_owned());
    let failed = web_dispatch_rendered::<()>(
        &mut db,
        (p.session, p.req),
        (
            &input,
            RawReply {
                raw: &raw,
                vault: &vault(),
            },
            &secret(),
        ),
        Settings::default(),
        |_| Err(laftly_intake::api::IntakeError::Template),
    )
    .await;
    assert!(failed.is_err());
    assert!(timers(&mut db, p).await.is_empty());
    assert_eq!(approvals(&mut db, p).await, 0);
    let retry = turn(&mut db, p, ADDRESS, 11, 0x860abc).await;
    assert!(retry.iter().any(|r| r.template == CARD_SHOWN_TEMPLATE));
    let rows = timers(&mut db, p).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].2.to_jiff(), at(41));
    assert_eq!(outbox(&mut db, p).await, base);
}

/// Read the actual timer payload for the current job, without fabricating a timer.
async fn page_timer_task(db: &mut PgConnection, p: Page) -> Claimed {
    let (id, payload): (i64, Value) = sqlx::query_as(
        "SELECT id,payload FROM core.task WHERE kind=$1 AND payload->>'job'=$2 \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(PAGE_CARD_TIMER_KIND)
    .bind(p.job.to_string())
    .fetch_one(db)
    .await
    .expect("page timer task");
    Claimed {
        id,
        kind: PAGE_CARD_TIMER_KIND.to_owned(),
        payload,
        attempts: 1,
    }
}

/// INT-041: a re-show never queues or resets a timer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_explicit_reshow_keeps_timer(mut db: sqlx::pool::PoolConnection<sqlx::Postgres>) {
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let original = shown(&mut db, p).await;
    let replies = reshow_page_card(&mut db, (p.session, p.req), p.her, Settings::default())
        .await
        .expect("re-show");
    assert!(replies.iter().any(|r| r.template == CARD_SHOWN_TEMPLATE));
    assert_eq!(timers(&mut db, p).await, original);
    assert_eq!(approvals(&mut db, p).await, 0);
}

/// INT-041: the worker acts at the render deadline, not one second before it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_timer_boundary_and_retry(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    to_address(&mut db, p).await;
    let input = msg(p.her, ADDRESS, at(11), 0x860abc);
    let raw = SecretString::from(ADDRESS.to_owned());
    web_dispatch_rendered(
        &mut db,
        (p.session, p.req),
        (
            &input,
            RawReply {
                raw: &raw,
                vault: &vault(),
            },
            &secret(),
        ),
        Settings::default(),
        |_| Ok(((), at(13))),
    )
    .await
    .expect("successful render");
    let rows = timers(&mut db, p).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].2.to_jiff(), at(43));
    let task = page_timer_task(&mut db, p).await;
    run_page_card_timer_at(pool.clone(), task, at(43) - SignedDuration::from_secs(1))
        .await
        .expect("before deadline");
    assert_eq!(approvals(&mut db, p).await, 0);
    let task = page_timer_task(&mut db, p).await;
    run_page_card_timer_at(pool.clone(), task, at(43))
        .await
        .expect("at deadline");
    assert_eq!(approvals(&mut db, p).await, 1);
    let task = page_timer_task(&mut db, p).await;
    run_page_card_timer_at(pool.clone(), task, at(44))
        .await
        .expect("retry");
    assert_eq!(approvals(&mut db, p).await, 1);
    assert_eq!(outbox(&mut db, p).await, base);
}

/// INT-041: an old revision's timer cannot approve an edited card.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_stale_timer_cannot_approve_edit(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    shown(&mut db, p).await;
    let old = page_timer_task(&mut db, p).await;
    page(&mut db, p, "EDIT", 12).await;
    let changed = page(&mut db, p, "the top hinge is loose too", 13).await;
    assert!(changed.iter().any(|r| r.body.contains("hinge is loose")));
    let rows = timers(&mut db, p).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].2.to_jiff(), at(43));
    run_page_card_timer_at(pool.clone(), old, at(41))
        .await
        .expect("stale timer");
    assert_eq!(approvals(&mut db, p).await, 0);
    let current = page_timer_task(&mut db, p).await;
    run_page_card_timer_at(pool.clone(), current, at(43))
        .await
        .expect("current timer");
    assert_eq!(approvals(&mut db, p).await, 1);
}

/// INT-041, L-1921: a rendered page card cannot auto-send after the request closes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_timer_retires_after_request_close(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let original = shown(&mut db, p).await;
    let timer = page_timer_task(&mut db, p).await;
    let closed = laftly_intake::api::close_from_page(&mut db, p.job, at(12)).await;
    assert_eq!(closed, Ok(true));
    run_page_card_timer_at(pool, timer, at(41))
        .await
        .expect("timer");
    assert_eq!(approvals(&mut db, p).await, 0);
    assert_eq!(timers(&mut db, p).await, original);
}

/// Connect the verified fixture's job, with a released pick and its masked line.
async fn caller_fixture(db: &mut PgConnection, mail: bool) -> (Page, Uuid) {
    use jiff_sqlx::ToSqlx;
    use laftly_jobs::api::{JobStatus, current, move_to};

    let business = setup(db, &[DOOR]).await[0];
    let p = open(db).await;
    shown(db, p).await;
    page(db, p, "SEND", 12).await;
    let states = [
        JobStatus::Intake,
        JobStatus::Open,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
        JobStatus::PaymentPending,
        JobStatus::Connected,
    ];
    let start = current(db, p.job).await.expect("job").status;
    for pair in states.windows(2).skip_while(|s| s[0] != start) {
        let step = (pair[0], pair[1]);
        let _ = move_to(db, p.job, step, at(13), Actor::System)
            .await
            .expect("move");
    }
    let pick: Uuid = sqlx::query_scalar("INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, picked_at) VALUES ($1, $2, 1, 'page', 'paid', $3) RETURNING id")
        .bind(p.job).bind(business).bind(at(13).to_sqlx()).fetch_one(&mut *db).await.expect("pick");
    sqlx::query("INSERT INTO picks.release (pick_id, job_id, business_id, basis, released_at, contact_id, mail_chosen) VALUES ($1, $2, $3, 'paid', $4, $5, $6)")
        .bind(pick).bind(p.job).bind(business).bind(at(13).to_sqlx()).bind(p.her).bind(mail)
        .execute(&mut *db).await.expect("release");
    sqlx::query("INSERT INTO calls.number_pool (job_id, homeowner_id, business_id, pool_number, shared, assigned_at) VALUES ($1, $2, $3, '+19285550199', false, $4)")
        .bind(p.job).bind(p.her).bind(business).bind(at(13).to_sqlx()).execute(&mut *db).await.expect("line");
    (p, pick)
}

/// The notice follows the verified request and its active masked line. It is never sent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_only_caller_notice_ends_with_the_line(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (p, _) = caller_fixture(&mut db, false).await;
    let before = outbox(&mut db, p).await;
    let wrong = web_dispatch(
        &mut db,
        (Uuid::new_v4(), p.req),
        &msg(p.her, "hello", at(14), 3100),
        Settings::default(),
    )
    .await;
    assert!(wrong.is_err());
    let replies = page(&mut db, p, "anything else", 15).await;
    let notice = replies
        .iter()
        .find(|r| r.template == laftly_intake::api::WEB_CALL_NOTICE)
        .expect("caller");
    assert!(notice.body.contains("Sample Hinge One"));
    assert!(notice.body.contains("+19285550199"));
    assert!(notice.body.contains("call them back"));
    sqlx::query("UPDATE calls.number_pool SET closed_at = assigned_at + interval '3 minutes' WHERE job_id = $1")
        .bind(p.job).execute(&pool).await.expect("closed");
    let next = page(&mut db, p, "anything else", 17).await;
    assert!(
        !next
            .iter()
            .any(|r| r.template == laftly_intake::api::WEB_CALL_NOTICE)
    );
    assert_eq!(outbox(&mut db, p).await, before);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM messaging.email_outbox WHERE recipient_id = $1",
            p.her
        )
        .await,
        0
    );
}

/// A homeowner who asked for email contact sees that promise instead of a call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_only_caller_notice_respects_email_contact(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (p, _) = caller_fixture(&mut db, true).await;
    let replies = page(&mut db, p, "anything else", 15).await;
    let notice = replies
        .iter()
        .find(|r| r.template == laftly_intake::api::WEB_CALL_NOTICE)
        .expect("notice");
    assert!(notice.body.contains("Sample Hinge One"));
    assert!(notice.body.contains("email you"));
    assert!(!notice.body.contains("+19285550199"));
}

/// CON-034: the verified chat answers a common question without consuming the open step.
/// Following up about the same problem opens help. A CLOSE command still works.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_help_then_close_stays_on_the_page(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    let help = page(&mut db, p, "HELP", 4).await;
    assert_eq!(help[0].template, "web_help");
    let cost = page(&mut db, p, "Does it cost anything?", 5).await;
    assert_eq!(cost[0].template, laftly_messaging::api::COST_ANSWER);
    let follow = page(&mut db, p, "I still need help", 6).await;
    assert_eq!(follow[0].template, "web_help_sent");
    let done = page(&mut db, p, "CLOSE", 7).await;
    assert_eq!(done[0].template, laftly_intake::api::JOB_CLOSED_TEMPLATE);
    assert_eq!(outbox(&mut db, p).await, base);
}

/// JOB-019: do not treat CERRAR as a name or street.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn close_at_the_address_step_ends_the_request(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    setup(&mut db, &[DOOR, DOOR]).await;
    let p = open(&mut db).await;
    let base = outbox(&mut db, p).await;
    to_address(&mut db, p).await;
    let number = laftly_jobs::api::job_number(&mut db, p.job)
        .await
        .expect("number");
    let close = format!("CERRAR {number}");
    assert!(!laftly_intake::api::hides_as_address(&close, &close));
    let done = page(&mut db, p, &close, 11).await;
    assert_eq!(done[0].template, laftly_intake::api::JOB_CLOSED_TEMPLATE);
    assert!(timers(&mut db, p).await.is_empty());
    assert_eq!(outbox(&mut db, p).await, base);
}
