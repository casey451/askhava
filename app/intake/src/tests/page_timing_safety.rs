//! T873 (TD-INT-01, TD-INT-10, TD-INT-13, TD-INT-15, TD-INT-16; INT-002 to INT-006, INT-030,
//! INT-033, INT-037, INT-039, CON-021, TXT-023, TXT-034; D-5989, D-5997, D-6101, D-6414): the page
//! variants of the timing, night-choice and safety steps, called directly as T858 will, return
//! their words for the page and add no outbox or email row; a page warning stamps the SAFE hold
//! `warned_by` 'page' and only SAFE releases it; the text `match_reply` asks the guard
//! (`CarrierSafety` on the carrier path, `Request` otherwise); a refused INT-004 text still records
//! the hold ('none') and raises the High call-back alert, retried by a `core.task` keyed by the
//! event's inbox ID when raising fails. PostgreSQL, fake data only (fake numbers, IDs, businesses).
//!
//! "No delivery" is read from `pg_stat_xact_user_tables`, the inserts this transaction made into
//! `messaging`'s two outbox tables (rolled-back ones included), so intake's tests name no other
//! module's table (TD-SEC-10).

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{
    Acting, Checks, EMERGENCY_YES_LIFE, Event, JobTypeChoice, add_owner, apply, create,
    record_alert_answer, request_welcome, send_emergency_test, set_after_hours,
    set_emergency_emails, set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_core::api::{NewTask, WorkerId, claim, enqueue};
use laftly_messaging::api::{CALL_BACK_ALERT, Language};
use laftly_ops::api::{Actor, alert_open, export_audit};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection, PgPool};

use crate::api::{
    Asked, BEEP_TEMPLATE, CHOICE_TEMPLATE, ChatError, ChatIn, ChatSettings, Checked, CodeStep,
    HOW_SOON_TEMPLATE, NEEDED_BY_TEMPLATE, NIGHT_MANY_TEMPLATE, NIGHT_NONE_TEMPLATE, PageReply,
    SAFETY_CALL_BACK_KIND, Screened, TextIn, Trade, answer_choice, answer_how_soon_for_page,
    ask_how_soon_for_page, chat_contact, chat_message, check_code, hold_911_for_page,
    offer_emergency_choice_for_page, on_text, page_warned, receive_text, release_emergency,
    run_safety_call_back, safe_hold, screen_for_page, send_code, start_chat,
};
use crate::emergency::Hazard;
use crate::rules::{CONSENT_TEMPLATE, Inbound, SAFETY_TEMPLATE, Settings};

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const TOWN: &str = "lake_havasu_city";
const RIGHT: &str = "246810";
const DOOR: &str = "my front door is sticking badly";
const MATCHED: &str = "intake.emergency_matched";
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
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, crate::api::ChatError> {
        Ok(true)
    }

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

/// Fake test-only vault keys (base64 of 32 repeated bytes).
fn vault() -> Vault {
    let seal = SecretString::from("1:MTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTE=".to_owned());
    let index = SecretString::from("1:MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjI=".to_owned());
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&seal, &index, &url).expect("vault")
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
    let session = sqlx::query_scalar!(
        "SELECT web_chat_session FROM intake.consent_record \
         WHERE conversation_id = $1 AND channel = 'web_chat'",
        id
    )
    .fetch_one(&mut *db)
    .await
    .expect("session");
    (session.expect("session set"), id, contact.expect("set"))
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

/// Rows this transaction inserted into `messaging`'s text and email outboxes, rolled-back ones
/// included (D-5997 (d): a page step adds neither).
async fn deliveries(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT COALESCE(sum(n_tup_ins), 0)::bigint AS "n!" FROM pg_stat_xact_user_tables
           WHERE schemaname = 'messaging' AND relname IN ('outbox', 'email_outbox')"#
    )
    .fetch_one(db)
    .await
    .expect("deliveries")
}

/// The `warned_by` of request `id`'s SAFE hold still waiting, if any.
async fn stamp(db: &mut PgConnection, id: Uuid) -> Option<String> {
    let got = sqlx::query_scalar!(
        "SELECT warned_by FROM intake.emergency_event WHERE conversation_id = $1 \
         AND text_queued_at IS NOT NULL AND safe_at IS NULL",
        id
    )
    .fetch_optional(db)
    .await
    .expect("stamp");
    got.flatten()
}

/// Request `id`'s stamped (warned) emergency events.
async fn stamped(db: &mut PgConnection, id: Uuid) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM intake.emergency_event
           WHERE conversation_id = $1 AND text_queued_at IS NOT NULL"#,
        id
    )
    .fetch_one(db)
    .await
    .expect("stamped")
}

/// Request `id`'s `intake.emergency_matched` audit rows.
async fn matched(db: &mut PgConnection, id: Uuid) -> usize {
    let rows = export_audit(db, 0, 10_000).await.expect("audit");
    let ours = rows
        .iter()
        .filter(|r| r.action == MATCHED && r.subject_id == id);
    ours.count()
}

/// Her open High call-back alert (TXT-023, `messaging::api::CALL_BACK_ALERT`).
async fn alerted(db: &mut PgConnection, her: Uuid) -> bool {
    let open = alert_open(db, CALL_BACK_ALERT, ("privacy.contact", her)).await;
    open.expect("alert")
}

/// The `n`th active handyman business serving the town, ticking door repair; with `night`, its
/// owner covers after-hours emergencies (BIZ-007, D-2010).
async fn business(db: &mut PgConnection, n: u128, night: bool) {
    let b = create(db, false, at(-60)).await.expect("business");
    let member = add_owner(db, b, Uuid::from_u128(0x0873_0b00 + n), at(-60)).await;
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

/// The catalog and two handyman businesses (after-hours ones with `night`).
async fn setup(db: &mut PgConnection, night: bool) {
    load_embedded(db).await.expect("catalog");
    business(db, 0, night).await;
    business(db, 1, night).await;
}

/// Keyword path (INT-002, INT-004, INT-005, D-982): the page hold is stamped 'page' with the
/// INT-004 words; a repeated hazard (also with SAFE in it) adds no stamp and shows nothing; no
/// release or choice before SAFE; SAFE ends it, the choice follows; no outbox or email row at all.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_keyword_hold_repeat_and_safe(mut db: Db) {
    let w = web_request(&mut db, 21, 0).await;
    sqlx::query!(
        "INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) \
         SELECT homeowner_id, $2, $3, now() FROM intake.conversation WHERE id = $1",
        w.1,
        w.2,
        TOWN
    )
    .execute(&mut *db)
    .await
    .expect("her town");
    let mut tx = db.begin().await.expect("tx");
    let before = deliveries(&mut tx).await;
    let (screened, shown) = screen(&mut tx, w, (0x2101, "I smell gas", 5)).await;
    assert_eq!(
        (screened, shown),
        (Screened::Matched(Hazard::Gas), vec![SAFETY_TEMPLATE])
    );
    assert_eq!(stamp(&mut tx, w.1).await.as_deref(), Some("page"));
    assert!(page_warned(&mut tx, w.1).await.expect("page warned"));
    for (inbox, words, minute) in [
        (0x2102, "still smell gas", 6),
        (0x2103, "SAFE but still smell gas", 7),
    ] {
        let (_, shown) = screen(&mut tx, w, (inbox, words, minute)).await;
        assert!(
            shown.is_empty(),
            "nothing more while the hold waits: {shown:?}"
        );
    }
    assert_eq!(stamped(&mut tx, w.1).await, 1);
    assert_eq!(matched(&mut tx, w.1).await, 1);
    let urgent = soon(&mut tx, w, (0x2104, "1", 8)).await;
    assert_eq!(
        urgent,
        (Some("today"), true, vec![]),
        "no choice before SAFE"
    );
    let msg = text(w.2, 0x2105, "1", 9);
    let chosen = answer_choice(&mut tx, &msg, w.1).await.expect("choice");
    assert!(!chosen.released, "no release before SAFE");
    let early = release_emergency(&mut tx, w.1, at(9)).await;
    assert!(!early.expect("release"));
    assert!(safe_hold(&mut tx, w.1).await.expect("hold"));
    let (screened, shown) = screen(&mut tx, w, (0x2106, "SAFE", 10)).await;
    assert_eq!((screened, shown), (Screened::Safe, vec![]));
    assert!(!safe_hold(&mut tx, w.1).await.expect("hold"));
    assert!(!page_warned(&mut tx, w.1).await.expect("page warned"));
    let late = release_emergency(&mut tx, w.1, at(10)).await;
    assert!(late.expect("released after SAFE"));
    let msg = text(w.2, 0x2107, "SAFE", 10);
    let pair = (&HANDYMAN, Settings::default());
    let offered = offer_emergency_choice_for_page(&mut tx, (w.0, w.1), &msg, pair).await;
    assert_eq!(templates(&offered.expect("offer")), [CHOICE_TEMPLATE]);
    assert_eq!(deliveries(&mut tx).await, before);
}

/// INT-037 on the page (D-5997 (a)): the beep question is asked with the `beep_question` marker
/// and no hold; answer 2 holds with `warned_by` 'page', 1 or another answer goes on; nothing is
/// queued or emailed.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_beep_question_and_answers(mut db: Db) {
    for (k, answer, hold) in [(22, "2", true), (23, "1", false), (24, "purple", false)] {
        let w = web_request(&mut db, k, 0).await;
        let mut tx = db.begin().await.expect("tx");
        let before = deliveries(&mut tx).await;
        let inbox = u128::from(k) << 8;
        let beep = (inbox, "smoke detector keeps beeping", 5);
        let (screened, shown) = screen(&mut tx, w, beep).await;
        assert_eq!(
            (screened, shown),
            (Screened::BeepAsked, vec![BEEP_TEMPLATE])
        );
        let marker = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM intake.emergency_event WHERE conversation_id = $1
               AND matched = 'beep_question' AND warned_by IS NULL"#,
            w.1
        )
        .fetch_one(&mut *tx)
        .await
        .expect("marker");
        assert_eq!(marker, 1);
        assert_eq!(stamp(&mut tx, w.1).await, None);
        let (_, shown) = screen(&mut tx, w, (inbox + 1, answer, 6)).await;
        let held = safe_hold(&mut tx, w.1).await.expect("hold");
        assert_eq!(held, hold, "answer {answer}");
        let want: Vec<&str> = if hold { vec![SAFETY_TEMPLATE] } else { vec![] };
        assert_eq!(shown, want);
        let page = hold.then_some("page");
        assert_eq!(stamp(&mut tx, w.1).await.as_deref(), page);
        assert_eq!(deliveries(&mut tx).await, before);
    }
}

/// The question-bank gas and burning answers on the page: the hold of the answer's hazard,
/// stamped 'page', with the INT-004 words, one audit and nothing queued.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_bank_smell_holds(mut db: Db) {
    for (k, kind, hazard) in [(25, 1, "gas"), (26, 2, "smoke_fire")] {
        let w = web_request(&mut db, k, 0).await;
        let mut tx = db.begin().await.expect("tx");
        let before = deliveries(&mut tx).await;
        let msg = text(w.2, u128::from(k) << 8, "1", 5);
        let shown = hold_911_for_page(&mut tx, (w.0, w.1), &msg, kind).await;
        assert_eq!(shown.expect("hold").template, SAFETY_TEMPLATE);
        let got = sqlx::query_scalar!(
            r#"SELECT matched || ':' || warned_by AS "got!" FROM intake.emergency_event
               WHERE conversation_id = $1 AND safe_at IS NULL"#,
            w.1
        )
        .fetch_one(&mut *tx)
        .await
        .expect("event");
        assert_eq!(got, format!("{hazard}:page"));
        assert!(page_warned(&mut tx, w.1).await.expect("page warned"));
        assert_eq!(matched(&mut tx, w.1).await, 1);
        assert_eq!(deliveries(&mut tx).await, before);
    }
}

/// Another session's page turn is refused before anything is kept.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_steps_refuse_another_session(mut db: Db) {
    let w = web_request(&mut db, 27, 0).await;
    let other = web_request(&mut db, 28, 0).await;
    let wrong = (other.0, w.1);
    let msg = text(w.2, 0x2701, "I smell gas", 5);
    let page = screen_for_page(&mut db, wrong, (&msg, Asked::Other), Settings::default());
    assert!(page.await.is_err());
    let msg = text(w.2, 0x2702, "2", 5);
    let pair = (&HANDYMAN, Settings::default());
    assert!(
        answer_how_soon_for_page(&mut db, wrong, &msg, pair)
            .await
            .is_err()
    );
    let msg = text(w.2, 0x2704, "", 5);
    let asked = ask_how_soon_for_page(&mut db, wrong, &msg, Settings::default()).await;
    assert!(asked.is_err());
    let msg = text(w.2, 0x2703, "1", 5);
    let mut tx = db.begin().await.expect("tx");
    assert!(hold_911_for_page(&mut tx, wrong, &msg, 1).await.is_err());
    tx.rollback().await.expect("rollback");
    let kept = sqlx::query_scalar!(
        r#"SELECT (SELECT count(*) FROM intake.emergency_event WHERE conversation_id = $1)
           + (SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1
              AND question_id = 'how_soon') AS "n!""#,
        w.1
    )
    .fetch_one(&mut *db)
    .await
    .expect("kept");
    assert_eq!(kept, 0);
}

/// INT-030 on the page: "How soon?" is shown; answer 4 shows the day question; 2 shows nothing
/// and offers no choice; an unreadable answer reads nothing; nothing is queued.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_how_soon_and_day(mut db: Db) {
    let w = web_request(&mut db, 29, 0).await;
    let v = web_request(&mut db, 30, 0).await;
    let mut tx = db.begin().await.expect("tx");
    let before = deliveries(&mut tx).await;
    let msg = text(w.2, 0x2901, "86403", 5);
    let asked = ask_how_soon_for_page(&mut tx, (w.0, w.1), &msg, Settings::default()).await;
    assert_eq!(asked.expect("asked").template, HOW_SOON_TEMPLATE);
    let day = soon(&mut tx, w, (0x2902, "4", 6)).await;
    assert_eq!(day, (Some("by_day"), false, vec![NEEDED_BY_TEMPLATE]));
    let few = soon(&mut tx, v, (0x3001, "2", 6)).await;
    assert_eq!(few, (Some("few_days"), false, vec![]));
    let unread = soon(&mut tx, v, (0x3002, "soonish", 7)).await;
    assert_eq!(unread, (None, false, vec![]));
    assert_eq!(deliveries(&mut tx).await, before);
}

/// INT-033 night count 0 on the page: the zero line alone, the job stored as regular.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_night_zero_is_regular(mut db: Db) {
    setup(&mut db, false).await;
    let w = web_request(&mut db, 31, NIGHT).await;
    let mut tx = db.begin().await.expect("tx");
    let before = deliveries(&mut tx).await;
    let got = soon(&mut tx, w, (0x3101, "1", NIGHT + 5)).await;
    assert_eq!(got, (Some("today"), false, vec![NIGHT_NONE_TEMPLATE]));
    let regular = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM intake.intake_answer WHERE conversation_id = $1
           AND question_id = 'emergency_choice' AND choice = 'regular'"#,
        w.1
    )
    .fetch_one(&mut *tx)
    .await
    .expect("regular");
    assert_eq!(regular, 1);
    assert_eq!(deliveries(&mut tx).await, before);
}

/// INT-033 night count above 0 on the page: the count, then the choice.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_night_many_offers_the_choice(mut db: Db) {
    setup(&mut db, true).await;
    let w = web_request(&mut db, 32, NIGHT).await;
    let mut tx = db.begin().await.expect("tx");
    let before = deliveries(&mut tx).await;
    let got = soon(&mut tx, w, (0x3201, "1", NIGHT + 5)).await;
    let want = vec![NIGHT_MANY_TEMPLATE, CHOICE_TEMPLATE];
    assert_eq!(got, (Some("today"), false, want));
    assert_eq!(deliveries(&mut tx).await, before);
}

/// D-5989, D-6101: gas in her first carrier text into a web-only request (`CarrierSafety`) gets
/// the INT-004 text, then the consent text, the hold stamped 'text'; the two outbox rows show that
/// [`deliveries`] counts real queued texts, so the page tests' zero can fail.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn first_carrier_gas_into_web_request_is_safety_then_consent(mut db: Db) {
    let w = web_request(&mut db, 33, 0).await;
    let mut tx = db.begin().await.expect("tx");
    let before = deliveries(&mut tx).await;
    let msg = text(w.2, 0x3301, "I smell gas", 5);
    let got = receive_text(&mut tx, &secret(), &msg, Settings::default()).await;
    let sent = templates_of(&got.expect("carrier").texts);
    assert_eq!(sent, [SAFETY_TEMPLATE, CONSENT_TEMPLATE]);
    assert_eq!(stamp(&mut tx, w.1).await.as_deref(), Some("text"));
    let after = deliveries(&mut tx).await;
    assert_eq!(after - before, 2, "the delivery count sees queued texts");
}

fn templates_of(texts: &[crate::service::Queued]) -> Vec<&'static str> {
    texts.iter().map(|q| q.template).collect()
}

/// A page-warned hold gets no INT-004 text from her carrier hazard; her carrier SAFE ends it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_hold_gets_no_second_warning_by_text(mut db: Db) {
    let w = web_request(&mut db, 34, 0).await;
    screen(&mut db, w, (0x3401, "I smell gas", 5)).await;
    let msg = text(w.2, 0x3402, "still smell gas", 6);
    let got = receive_text(&mut db, &secret(), &msg, Settings::default()).await;
    let sent = templates_of(&got.expect("carrier").texts);
    assert!(!sent.contains(&SAFETY_TEMPLATE), "{sent:?}");
    assert_eq!(stamped(&mut db, w.1).await, 1);
    assert_eq!(stamp(&mut db, w.1).await.as_deref(), Some("page"));
    let safe = text(w.2, 0x3403, "SAFE", 7);
    let got = receive_text(&mut db, &secret(), &safe, Settings::default()).await;
    got.expect("SAFE");
    assert!(!safe_hold(&mut db, w.1).await.expect("hold"));
}

/// D-6101: a request opened by bare `on_text` has no `sms` record, so a mid-conversation 911 text
/// asks the guard with `Request` (not `CarrierSafety`) and is refused: the hold is 'none' with
/// its audit and the High call-back alert, and no card goes before SAFE.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn request_kind_refusal_holds_and_alerts(mut db: Db) {
    let her = Uuid::from_u128(0x0873_0501);
    let (id_secret, first) = (secret(), text(her, 0x0501, DOOR, 0));
    let open = on_text(&mut db, &id_secret, &first, Settings::default());
    let id = open.await.expect("open").conversation.expect("request");
    let gas = text(her, 0x0502, "I smell gas", 5);
    let got = on_text(&mut db, &secret(), &gas, Settings::default()).await;
    assert!(
        got.expect("screen").texts.is_empty(),
        "no text without a record"
    );
    assert_eq!(stamp(&mut db, id).await.as_deref(), Some("none"));
    assert_eq!(matched(&mut db, id).await, 1);
    assert!(alerted(&mut db, her).await);
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    assert!(
        !release_emergency(&mut db, id, at(9))
            .await
            .expect("release")
    );
}

/// Holds the advisory lock `raise_alert_once` takes for her call-back alert on `locker`, so a
/// raise on another connection with a short `lock_timeout` fails (D-6101's forced failure).
async fn block_alert(locker: &mut PgConnection, her: Uuid) {
    let key = format!("ops.alert:{CALL_BACK_ALERT}:privacy.contact:{her}");
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended($1::text, 21))) AS lock"#,
        key
    )
    .fetch_one(locker)
    .await
    .expect("locked");
}

/// D-5989, D-6101: a refused INT-004 text whose alert raise fails still commits the hold ('none')
/// and its audit and queues one call-back task keyed by the event's inbox ID; a replay hits the
/// same key; the task's run raises the High alert once; no release before SAFE.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refused_warning_with_failed_alert_is_retried(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = Uuid::from_u128(0x0873_0601);
    let (id_secret, first) = (secret(), text(her, 0x0600, DOOR, 0));
    let open = on_text(&mut db, &id_secret, &first, Settings::default());
    let id = open.await.expect("open").conversation.expect("request");
    let mut locker = pool.begin().await.expect("locker");
    block_alert(&mut locker, her).await;
    let gas = text(her, 0x0601, "I smell gas", 5);
    let mut tx = db.begin().await.expect("tx");
    let short = sqlx::query!("SET LOCAL lock_timeout = '200ms'");
    short.execute(&mut *tx).await.expect("timeout");
    for _ in 0..2 {
        let got = on_text(&mut tx, &secret(), &gas, Settings::default()).await;
        assert!(
            got.expect("held").texts.is_empty(),
            "no text without a record"
        );
    }
    tx.commit().await.expect("hold commits");
    locker.rollback().await.expect("unlock");
    assert_eq!(stamp(&mut db, id).await.as_deref(), Some("none"));
    assert_eq!(matched(&mut db, id).await, 1);
    assert!(
        !alerted(&mut db, her).await,
        "the forced failure raised nothing"
    );
    let owner = WorkerId::new(&pool).await.expect("worker");
    let lease = SignedDuration::from_mins(5);
    let claimed = claim(&pool, owner, Timestamp::now(), lease, 100).await;
    let mut ours = claimed.expect("claim").into_iter();
    let task = ours
        .find(|t| t.kind == SAFETY_CALL_BACK_KIND)
        .expect("one task");
    assert!(
        ours.all(|t| t.kind != SAFETY_CALL_BACK_KIND),
        "exactly one task"
    );
    assert_eq!(task.payload["inbox"], gas.inbox_id.to_string());
    let mut replay = NewTask::new(SAFETY_CALL_BACK_KIND, task.payload.clone(), at(5));
    replay.dedupe_key = Some(format!("{SAFETY_CALL_BACK_KIND}.{}", gas.inbox_id));
    let conn = db.acquire().await.expect("conn");
    assert!(
        enqueue(conn, &replay).await.expect("replay").is_none(),
        "same key"
    );
    for _ in 0..2 {
        let ran = run_safety_call_back(pool.clone(), task.clone()).await;
        ran.expect("raised");
    }
    assert!(alerted(&mut db, her).await);
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    assert!(
        !release_emergency(&mut db, id, at(9))
            .await
            .expect("release")
    );
}

/// CON-005, CON-007: web consent allows a card but the first carrier text
/// still needs its own record. An unrelated request has neither permission.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_consent_and_sms_consent_remain_distinct(mut db: Db) {
    use crate::api::{card_allowed, may_text_request};
    let (_, id, contact) = web_request(&mut db, 38, 0).await;
    assert!(
        !card_allowed(&mut db, Uuid::from_u128(0x3800))
            .await
            .expect("unknown")
    );
    assert!(card_allowed(&mut db, id).await.expect("web"));
    assert!(!may_text_request(&mut db, id).await.expect("no sms yet"));
    let msg = text(contact, 0x3801, DOOR, 5);
    let first = receive_text(&mut db, &secret(), &msg, Settings::default())
        .await
        .expect("carrier");
    assert_eq!(templates_of(&first.texts), [CONSENT_TEMPLATE]);
    assert!(may_text_request(&mut db, id).await.expect("sms"));
    assert!(card_allowed(&mut db, id).await.expect("both"));
}
