//! T873 (TD-INT-01, TD-INT-10, TD-INT-13, TD-INT-15, TD-INT-16; INT-002 to INT-006, INT-030,
//! INT-033, INT-037, INT-039, TXT-023, TXT-034; D-5989, D-5997, D-6101): the page variants of the
//! timing, night-choice and safety steps show their words on the web chat page and queue no
//! homeowner text or email; a page warning stamps the SAFE hold `warned_by` 'page' and only SAFE
//! releases it; a refused INT-004 text still records the hold ('none') and raises the High
//! call-back alert, retried by a `core.task` keyed by the event's inbox ID when raising fails.
//! PostgreSQL, fake data only (fake numbers, IDs and businesses).

use std::collections::BTreeSet;

use askhava_businesses::api::{
    Acting, Checks, EMERGENCY_YES_LIFE, Event, JobTypeChoice, add_owner, apply, create,
    record_alert_answer, request_welcome, save_business_name, send_emergency_test, set_after_hours,
    set_emergency_emails, set_job_types, set_towns, welcome_sent,
};
use askhava_catalog::api::load_embedded;
use askhava_core::api::Claimed;
use askhava_intake::api::rules::{CONSENT_TEMPLATE, Hazard, Inbound, SAFETY_TEMPLATE, Settings};
use askhava_intake::api::{
    Asked, BEEP_TEMPLATE, CHOICE_TEMPLATE, ChatError, ChatIn, ChatSettings, Checked, CodeStep,
    HOW_SOON_TEMPLATE, NEEDED_BY_TEMPLATE, NIGHT_MANY_TEMPLATE, NIGHT_NONE_TEMPLATE, PageReply,
    SAFETY_CALL_BACK_KIND, Screened, TextIn, Trade, answer_choice, answer_how_soon_for_page,
    ask_how_soon_for_page, chat_contact, chat_message, check_code, hold_911_for_page,
    offer_emergency_choice_for_page, page_warned, receive_text, release_emergency,
    run_safety_call_back, safe_hold, screen_for_page, send_code, start_chat,
};
use askhava_integration::set_app_role;
use askhava_licensing::api::import_city_list;
use askhava_messaging::api::{CALL_BACK_ALERT, Language};
use askhava_ops::api::Actor;
use askhava_privacy::api::Vault;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::date;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const TOWN: &str = "lake_havasu_city";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Sample Fixit One LLC,,,2019-03-04\nCL-7302,Sample Fixit Two LLC,,,2019-03-04\n";
const NAMES: [&str; 2] = ["One", "Two"];
const RIGHT: &str = "246810";
const DOOR: &str = "my front door is sticking badly";
/// 21:55 Arizona on the tests' clock, which starts at 11:00.
const NIGHT: i64 = 655;
const HANDYMAN: Trade<'static> = Trade {
    category: "handyman",
    town: TOWN,
    label: "handyman",
};

/// The fake Verify step: the right code is [`RIGHT`].
struct FakeVerify;

impl CodeStep for FakeVerify {
    /// Stand-in verification send: no provider is called.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Accepts only the fixture code.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// `minute` minutes after 11:00 Arizona on a fixed day.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T18:00:00Z".parse().expect("instant");
    start + SignedDuration::from_mins(minute)
}

fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// A message from `contact` with inbox ID `inbox` at `minute`.
fn text(contact: Uuid, inbox: u128, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(inbox),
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

/// A web request: (chat session, request, her contact).
type Web = (Uuid, Uuid, Uuid);

/// Opens a web-chat request through the right code for fake number 928 555 01`k` at `minute`.
async fn web_request(db: &mut PgConnection, k: u8, minute: i64) -> Web {
    let (secret, vault) = (secret(), vault());
    start_chat(db, &key(k), None, at(minute))
        .await
        .expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(u128::from(k)),
        words: DOOR,
        received_at: at(minute + 1),
    };
    let chat = chat_message(db, &secret, &key(k), &first, Settings::default()).await;
    chat.expect("message");
    let number = SecretString::from(format!("928-555-01{k:02}"));
    let sent = send_code(db, (&vault, &FakeVerify), &key(k), &number, at(minute + 2)).await;
    sent.expect("send");
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let parts = (&secret, &vault, &FakeVerify);
    let checked = check_code(db, parts, &key(k), (&number, RIGHT), (s, at(minute + 3))).await;
    let Checked::Verified(id, _) = checked.expect("check") else {
        panic!("not verified");
    };
    let contact = chat_contact(db, &key(k)).await.expect("contact");
    let session: Uuid = sqlx::query_scalar(
        "SELECT web_chat_session FROM intake.consent_record \
         WHERE conversation_id = $1 AND channel = 'web_chat'",
    )
    .bind(id)
    .fetch_one(db)
    .await
    .expect("session");
    (session, id, contact.expect("set"))
}

/// The page screen of `words` at `minute` (inbox ID from `inbox`).
async fn screen(
    db: &mut PgConnection,
    w: Web,
    (inbox, words, minute): (u128, &str, i64),
) -> (Screened, Vec<&'static str>) {
    let msg = text(w.2, inbox, words, minute);
    let got = screen_for_page(db, (w.0, w.1), (&msg, Asked::Other), Settings::default()).await;
    let got = got.expect("page screen");
    (got.screened, templates(&got.replies))
}

/// The page "How soon?" answer `words` at `minute`.
async fn soon(
    db: &mut PgConnection,
    w: Web,
    (inbox, words, minute): (u128, &str, i64),
) -> (Option<&'static str>, bool, Vec<&'static str>) {
    let msg = text(w.2, inbox, words, minute);
    let got = answer_how_soon_for_page(db, (w.0, w.1), &msg, (&HANDYMAN, Settings::default()));
    let got = got.await.expect("page answer");
    (got.read, got.choice_after_safe, templates(&got.replies))
}

fn templates(replies: &[PageReply]) -> Vec<&'static str> {
    replies.iter().map(|r| r.template).collect()
}

async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}

/// Every homeowner outbox row and email row (D-5997 (d): a page hold adds neither).
async fn deliveries(db: &mut PgConnection) -> (i64, i64) {
    let texts = "SELECT count(*) FROM messaging.outbox WHERE recipient_kind = 'homeowner' AND $1::uuid IS NOT NULL";
    let emails = "SELECT count(*) FROM messaging.email_outbox WHERE recipient_kind = 'homeowner' AND $1::uuid IS NOT NULL";
    (
        count(db, texts, Uuid::nil()).await,
        count(db, emails, Uuid::nil()).await,
    )
}

/// The `warned_by` of request `id`'s SAFE hold still waiting, if any.
async fn stamp(db: &mut PgConnection, id: Uuid) -> Option<String> {
    sqlx::query_scalar(
        "SELECT warned_by FROM intake.emergency_event WHERE conversation_id = $1 \
         AND text_queued_at IS NOT NULL AND safe_at IS NULL",
    )
    .bind(id)
    .fetch_optional(db)
    .await
    .expect("stamp")
}

const STAMPED: &str = "SELECT count(*) FROM intake.emergency_event WHERE conversation_id = $1 \
                       AND text_queued_at IS NOT NULL";
const CARDS: &str = "SELECT count(*) FROM quotes.shown_card WHERE $1::uuid IS NOT NULL";
const MATCHED: &str = "SELECT count(*) FROM ops.audit_log WHERE action = 'intake.emergency_matched' \
                       AND subject_id = $1";

/// Her open High call-back alerts (TXT-023, `messaging::api::CALL_BACK_ALERT`).
async fn alerts(db: &mut PgConnection, her: Uuid) -> i64 {
    let sql = "SELECT count(*) FROM ops.alert WHERE subject_kind = 'privacy.contact' \
               AND subject_id = $1 AND kind = $2 AND severity = 'high' AND resolved_at IS NULL";
    let n = sqlx::query_scalar(sql)
        .bind(her)
        .bind(CALL_BACK_ALERT)
        .fetch_one(db)
        .await;
    n.expect("alerts")
}

/// The `n`th (0 or 1) active, welcomed handyman business serving the town, ticking door repair;
/// with `night`, its owner covers after-hours emergencies (BIZ-007, D-2010).
async fn business(db: &mut PgConnection, n: usize, night: bool) {
    let b = create(db, false, at(-60)).await.expect("business");
    sqlx::query(
        "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, $2, now(), ARRAY['handyman'])",
    )
    .bind(b)
    .bind(Uuid::new_v4())
    .execute(&mut *db)
    .await
    .expect("signed up as a handyman");
    let member = add_owner(db, b, Uuid::new_v4(), at(-60)).await;
    let owner = Acting {
        business: b,
        member: member.expect("owner"),
    };
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let checked = apply(db, b, Event::Checked(ok), Actor::System, at(-60)).await;
    checked.expect("active");
    request_welcome(db, b, at(-60)).await.expect("welcome");
    welcome_sent(db, b, at(-60)).await.expect("sent");
    let name = format!("Sample Fixit {} LLC", NAMES[n]);
    let named = save_business_name(db, b, (&name, None), None).await;
    named.expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = JobTypeChoice::new("handyman", "door repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
    if night {
        let on = set_emergency_emails(db, owner, true, at(-59)).await;
        on.expect("on");
        send_emergency_test(db, owner, at(-59)).await.expect("test");
        let yes = record_alert_answer(db, owner, true, at(-59)).await;
        yes.expect("yes");
        let life = (at(-58), EMERGENCY_YES_LIFE);
        set_after_hours(db, b, true, life).await.expect("tick");
    }
}

/// The catalog, the fake city list and both handyman businesses (after-hours ones with `night`),
/// then the app role.
async fn setup(db: &mut PgConnection, night: bool) {
    load_embedded(db).await.expect("catalog");
    let listed = import_city_list(db, date(2026, 11, 1), CITY).await;
    listed.expect("city list");
    business(db, 0, night).await;
    business(db, 1, night).await;
    set_app_role(db).await.expect("SET ROLE askhava_app");
}

/// Keyword path (INT-002, INT-004, INT-005, D-982): the page hold is stamped 'page' with the
/// INT-004 words; a repeated hazard (also with SAFE in it) adds no stamp and shows nothing; no card,
/// release or choice before SAFE; SAFE ends it, the choice follows and Emergency is stored; no
/// homeowner text or email at any point.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_keyword_hold_repeat_and_safe(mut db: Db) {
    let w = web_request(&mut db, 21, 0).await;
    sqlx::query(
        "INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) \
         SELECT homeowner_id, $2, $3, now() FROM intake.conversation WHERE id = $1",
    )
    .bind(w.1)
    .bind(w.2)
    .bind(TOWN)
    .execute(&mut *db)
    .await
    .expect("her town");
    let before = deliveries(&mut db).await;
    let (screened, shown) = screen(&mut db, w, (0x2101, "I smell gas", 5)).await;
    assert_eq!(
        (screened, shown),
        (Screened::Matched(Hazard::Gas), vec![SAFETY_TEMPLATE])
    );
    assert_eq!(stamp(&mut db, w.1).await.as_deref(), Some("page"));
    assert!(page_warned(&mut db, w.1).await.expect("page warned"));
    for (inbox, words, minute) in [
        (0x2102, "still smell gas", 6),
        (0x2103, "SAFE but still smell gas", 7),
    ] {
        let (_, shown) = screen(&mut db, w, (inbox, words, minute)).await;
        assert!(
            shown.is_empty(),
            "nothing more while the hold waits: {shown:?}"
        );
    }
    assert_eq!(count(&mut db, STAMPED, w.1).await, 1);
    assert_eq!(count(&mut db, MATCHED, w.1).await, 1);
    let urgent = soon(&mut db, w, (0x2104, "1", 8)).await;
    assert_eq!(
        urgent,
        (Some("today"), true, vec![]),
        "no choice before SAFE"
    );
    let msg = text(w.2, 0x2105, "1", 9);
    let chosen = answer_choice(&mut db, &msg, w.1).await.expect("choice");
    assert!(!chosen.released, "no release before SAFE");
    assert!(
        !release_emergency(&mut db, w.1, at(9))
            .await
            .expect("release")
    );
    assert!(safe_hold(&mut db, w.1).await.expect("hold"));
    assert_eq!(count(&mut db, CARDS, w.1).await, 0);
    let (screened, shown) = screen(&mut db, w, (0x2106, "SAFE", 10)).await;
    assert_eq!((screened, shown), (Screened::Safe, vec![]));
    assert!(!safe_hold(&mut db, w.1).await.expect("hold"));
    assert!(!page_warned(&mut db, w.1).await.expect("page warned"));
    assert!(
        release_emergency(&mut db, w.1, at(10))
            .await
            .expect("released after SAFE")
    );
    let msg = text(w.2, 0x2107, "SAFE", 10);
    let offered = offer_emergency_choice_for_page(
        &mut db,
        (w.0, w.1),
        &msg,
        (&HANDYMAN, Settings::default()),
    );
    assert_eq!(templates(&offered.await.expect("offer")), [CHOICE_TEMPLATE]);
    assert_eq!(deliveries(&mut db).await, before);
}

/// INT-037 on the page (D-5997 (a)): the beep question is asked with the `beep_question` marker
/// and no hold; answer 2 holds with `warned_by` 'page', 1 or no answer goes on; nothing queued.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_beep_question_and_answers(mut db: Db) {
    for (k, answer, hold) in [(22, "2", true), (23, "1", false), (24, "purple", false)] {
        let w = web_request(&mut db, k, 0).await;
        let before = deliveries(&mut db).await;
        let inbox = u128::from(k) << 8;
        let (screened, shown) =
            screen(&mut db, w, (inbox, "smoke detector keeps beeping", 5)).await;
        assert_eq!(
            (screened, shown),
            (Screened::BeepAsked, vec![BEEP_TEMPLATE])
        );
        let marker = "SELECT count(*) FROM intake.emergency_event WHERE conversation_id = $1 \
                      AND matched = 'beep_question' AND warned_by IS NULL";
        assert_eq!(count(&mut db, marker, w.1).await, 1);
        assert_eq!(stamp(&mut db, w.1).await, None);
        let (_, shown) = screen(&mut db, w, (inbox + 1, answer, 6)).await;
        assert_eq!(
            safe_hold(&mut db, w.1).await.expect("hold"),
            hold,
            "answer {answer}"
        );
        let want: Vec<&str> = if hold { vec![SAFETY_TEMPLATE] } else { vec![] };
        assert_eq!(shown, want);
        assert_eq!(stamp(&mut db, w.1).await.is_some(), hold);
        assert_eq!(deliveries(&mut db).await, before);
    }
}

/// The question-bank gas and burning answers on the page: the hold of the answer's hazard,
/// stamped 'page', with the INT-004 words and nothing queued.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_bank_smell_holds(mut db: Db) {
    for (k, kind, hazard) in [(25, 1, "gas"), (26, 2, "smoke_fire")] {
        let w = web_request(&mut db, k, 0).await;
        let before = deliveries(&mut db).await;
        let msg = text(w.2, u128::from(k) << 8, "1", 5);
        let mut tx = db.begin().await.expect("tx");
        let shown = hold_911_for_page(&mut tx, (w.0, w.1), &msg, kind)
            .await
            .expect("hold");
        tx.commit().await.expect("commit");
        assert_eq!(shown.template, SAFETY_TEMPLATE);
        let sql = "SELECT matched || ':' || warned_by FROM intake.emergency_event \
                   WHERE conversation_id = $1 AND safe_at IS NULL";
        let got: String = sqlx::query_scalar(sql)
            .bind(w.1)
            .fetch_one(&mut *db)
            .await
            .expect("event");
        assert_eq!(got, format!("{hazard}:page"));
        assert_eq!(count(&mut db, MATCHED, w.1).await, 1);
        assert_eq!(deliveries(&mut db).await, before);
    }
}

/// Another session's page turn is refused before anything is kept.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_steps_refuse_another_session(mut db: Db) {
    let w = web_request(&mut db, 27, 0).await;
    let other = web_request(&mut db, 28, 0).await;
    let wrong = (other.0, w.1, w.2);
    let msg = text(w.2, 0x2701, "I smell gas", 5);
    let page = screen_for_page(
        &mut db,
        (wrong.0, wrong.1),
        (&msg, Asked::Other),
        Settings::default(),
    );
    assert!(page.await.is_err());
    let msg = text(w.2, 0x2702, "2", 5);
    let page = answer_how_soon_for_page(
        &mut db,
        (wrong.0, wrong.1),
        &msg,
        (&HANDYMAN, Settings::default()),
    );
    assert!(page.await.is_err());
    let msg = text(w.2, 0x2703, "1", 5);
    let mut tx = db.begin().await.expect("tx");
    assert!(
        hold_911_for_page(&mut tx, (wrong.0, wrong.1), &msg, 1)
            .await
            .is_err()
    );
    tx.rollback().await.expect("rollback");
    let kept = "SELECT (SELECT count(*) FROM intake.emergency_event WHERE conversation_id = $1) \
                + (SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 \
                AND question_id = 'how_soon')";
    assert_eq!(count(&mut db, kept, w.1).await, 0);
}

/// INT-030 on the page: "How soon?" is shown; answer 4 shows the day question; 2 shows nothing
/// and offers no choice; nothing queued.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_how_soon_and_day(mut db: Db) {
    let w = web_request(&mut db, 29, 0).await;
    let v = web_request(&mut db, 30, 0).await;
    let before = deliveries(&mut db).await;
    let msg = text(w.2, 0x2901, "86403", 5);
    let asked = ask_how_soon_for_page(&mut db, (w.0, w.1), &msg, Settings::default()).await;
    assert_eq!(asked.expect("asked").template, HOW_SOON_TEMPLATE);
    assert_eq!(
        soon(&mut db, w, (0x2902, "4", 6)).await,
        (Some("by_day"), false, vec![NEEDED_BY_TEMPLATE])
    );
    assert_eq!(
        soon(&mut db, v, (0x3001, "2", 6)).await,
        (Some("few_days"), false, vec![])
    );
    assert_eq!(
        soon(&mut db, v, (0x3002, "soonish", 7)).await,
        (None, false, vec![])
    );
    assert_eq!(deliveries(&mut db).await, before);
}

/// INT-033 night count 0 on the page: the zero line alone, the job stored as regular.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_night_zero_is_regular(mut db: Db) {
    setup(&mut db, false).await;
    let w = web_request(&mut db, 31, NIGHT).await;
    let before = deliveries(&mut db).await;
    let got = soon(&mut db, w, (0x3101, "1", NIGHT + 5)).await;
    assert_eq!(got, (Some("today"), false, vec![NIGHT_NONE_TEMPLATE]));
    let regular = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 \
                   AND question_id = 'emergency_choice' AND choice = 'regular'";
    assert_eq!(count(&mut db, regular, w.1).await, 1);
    assert_eq!(deliveries(&mut db).await, before);
}

/// INT-033 night count above 0 on the page: the count, then the choice.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_night_many_offers_the_choice(mut db: Db) {
    setup(&mut db, true).await;
    let w = web_request(&mut db, 32, NIGHT).await;
    let before = deliveries(&mut db).await;
    let got = soon(&mut db, w, (0x3201, "1", NIGHT + 5)).await;
    assert_eq!(
        got,
        (
            Some("today"),
            false,
            vec![NIGHT_MANY_TEMPLATE, CHOICE_TEMPLATE]
        )
    );
    assert_eq!(deliveries(&mut db).await, before);
}

/// D-5989: gas in her first carrier text into a web-only request gets the INT-004 text, then the
/// consent text, the hold stamped 'text'.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn first_carrier_gas_into_web_request_is_safety_then_consent(mut db: Db) {
    let w = web_request(&mut db, 33, 0).await;
    let msg = text(w.2, 0x3301, "I smell gas", 5);
    let got = receive_text(&mut db, &secret(), &msg, Settings::default())
        .await
        .expect("carrier");
    let sent: Vec<_> = got.texts.iter().map(|q| q.template).collect();
    assert_eq!(sent, [SAFETY_TEMPLATE, CONSENT_TEMPLATE]);
    assert_eq!(stamp(&mut db, w.1).await.as_deref(), Some("text"));
}

/// A page-warned hold gets no INT-004 text from her carrier hazard; her carrier SAFE ends it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_hold_gets_no_second_warning_by_text(mut db: Db) {
    let w = web_request(&mut db, 34, 0).await;
    screen(&mut db, w, (0x3401, "I smell gas", 5)).await;
    let msg = text(w.2, 0x3402, "still smell gas", 6);
    let got = receive_text(&mut db, &secret(), &msg, Settings::default())
        .await
        .expect("carrier");
    assert!(!got.texts.iter().any(|q| q.template == SAFETY_TEMPLATE));
    assert_eq!(count(&mut db, STAMPED, w.1).await, 1);
    assert_eq!(stamp(&mut db, w.1).await.as_deref(), Some("page"));
    let safe = text(w.2, 0x3403, "SAFE", 7);
    receive_text(&mut db, &secret(), &safe, Settings::default())
        .await
        .expect("SAFE");
    assert!(!safe_hold(&mut db, w.1).await.expect("hold"));
}

/// A carrier-opened request `contact` whose consent records are then removed, so a `Request`
/// text has no record (the CON-021 refusal); returns the request.
async fn unconsented(db: &mut PgConnection, contact: Uuid) -> Uuid {
    let msg = text(contact, contact.as_u128() << 8, "my sink is leaking", 0);
    let opened = receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("open");
    let id = opened.conversation.expect("request");
    sqlx::query("DELETE FROM intake.consent_record WHERE conversation_id = $1")
        .bind(id)
        .execute(&mut *db)
        .await
        .expect("no record");
    id
}

/// D-5989, D-6101: a refused INT-004 text whose alert raise fails still commits the hold ('none')
/// and its audit and queues one call-back task keyed by the event's inbox ID; a replay hits the
/// same key; the task's run raises the High alert once; no card goes before SAFE.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn refused_warning_with_failed_alert_is_retried(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = Uuid::from_u128(0x0555_0601);
    let id = unconsented(&mut db, her).await;
    sqlx::raw_sql(
        "CREATE FUNCTION public.no_alert() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'forced'; END $$; \
         CREATE TRIGGER no_alert BEFORE INSERT ON ops.alert FOR EACH ROW \
         EXECUTE FUNCTION public.no_alert();",
    )
    .execute(&mut *db)
    .await
    .expect("forced failure");
    let gas = text(her, 0x0601, "I smell gas", 5);
    for _ in 0..2 {
        let got = receive_text(&mut db, &secret(), &gas, Settings::default())
            .await
            .expect("held");
        assert!(got.texts.is_empty(), "no text without a record");
    }
    assert_eq!(stamp(&mut db, id).await.as_deref(), Some("none"));
    assert_eq!(count(&mut db, MATCHED, id).await, 1);
    assert_eq!(alerts(&mut db, her).await, 0);
    let task: (i64, String, serde_json::Value) =
        sqlx::query_as("SELECT id, dedupe_key, payload FROM core.task WHERE kind = $1")
            .bind(SAFETY_CALL_BACK_KIND)
            .fetch_one(&mut *db)
            .await
            .expect("one task");
    assert_eq!(task.1, format!("{SAFETY_CALL_BACK_KIND}.{}", gas.inbox_id));
    assert_eq!(task.2["inbox"], gas.inbox_id.to_string());
    sqlx::raw_sql("DROP TRIGGER no_alert ON ops.alert")
        .execute(&mut *db)
        .await
        .expect("drop");
    let claimed = Claimed {
        id: task.0,
        kind: SAFETY_CALL_BACK_KIND.to_owned(),
        payload: task.2,
        attempts: 2,
    };
    for _ in 0..2 {
        run_safety_call_back(pool.clone(), claimed.clone())
            .await
            .expect("raised");
    }
    assert_eq!(alerts(&mut db, her).await, 1);
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    assert!(
        !release_emergency(&mut db, id, at(9))
            .await
            .expect("release")
    );
    assert_eq!(count(&mut db, CARDS, id).await, 0);
}
