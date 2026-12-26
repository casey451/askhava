//! T873, TD-INT-01/10/13/15/16, D-5989, D-5997, D-6101, D-6145; fake data only.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::rules::{HURT_TEMPLATE, Inbound, SAFETY_TEMPLATE, Settings};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, PageReply, TextIn, chat_contact,
    chat_message, check_code, check_code_replay, safe_hold, send_code, start_chat, web_dispatch,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;
type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
use std::collections::BTreeSet;

use jiff::civil::date;
use laftly_businesses::api::{
    Acting, Checks, EMERGENCY_YES_LIFE, Event, JobTypeChoice, add_owner, apply, create,
    record_alert_answer, request_welcome, save_business_name, send_emergency_test, set_after_hours,
    set_emergency_emails, set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_integration::set_app_role;
use laftly_licensing::api::import_city_list;
use laftly_ops::api::Actor;
const TOWN: &str = "lake_havasu_city";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Sample Fixit One LLC,,,2019-03-04\nCL-7302,Sample Fixit Two LLC,,,2019-03-04\n";
const NAMES: [&str; 2] = ["One", "Two"];
const RIGHT: &str = "246810";

/// The fake Verify step: the right code is [`RIGHT`].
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

    /// Stand-in verification send: no provider is called.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Accept only the fixture code.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// Test fixture or assertion helper.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Test fixture or assertion helper.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Test fixture or assertion helper.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T18:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

/// Test fixture or assertion helper.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// A carrier text from `contact` with inbox ID `inbox` at `minute`.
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

/// Opens a web-chat request through the right code for fake number 928 555 01`k`; returns the
/// request and her vault contact.
async fn web_request(db: &mut PgConnection, k: u8, words: &str) -> (Uuid, Uuid, Uuid) {
    web_request_at(db, k, words, 0).await
}

/// Open and verify the page close to the turn time, including night fixtures.
async fn web_request_at(
    db: &mut PgConnection,
    k: u8,
    words: &str,
    minute: i64,
) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    start_chat(db, &key(k), None, at(minute))
        .await
        .expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(u128::from(k)),
        words,
        received_at: at(minute + 1),
    };
    chat_message(db, &secret, &key(k), &first, Settings::default())
        .await
        .expect("message");
    let number = SecretString::from(format!("928-555-01{k:02}"));
    send_code(db, (&vault, &FakeVerify), &key(k), &number, at(minute + 2))
        .await
        .expect("send");
    let checked = verify_fixture(db, (&secret, &vault, &number), (k, words, minute)).await;
    let Checked::Verified(id, _) = checked else {
        panic!("not verified");
    };
    let contact = chat_contact(db, &key(k))
        .await
        .expect("contact")
        .expect("set");
    let session: Uuid = sqlx::query_scalar("SELECT web_chat_session FROM intake.consent_record WHERE conversation_id=$1 AND channel='web_chat'")
        .bind(id).fetch_one(db).await.expect("session");
    (session, id, contact)
}

/// D-6440: only the three coverage-dependent timing fixtures replay their description.
async fn verify_fixture(
    db: &mut PgConnection,
    (secret, vault, number): (&SecretString, &Vault, &SecretString),
    (k, words, minute): (u8, &str, i64),
) -> Checked {
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    if matches!(k, 29..=31) {
        let raw = SecretString::from(words.to_owned());
        let (checked, replies) = check_code_replay(
            db,
            (secret, vault, &FakeVerify),
            &key(k),
            (number, RIGHT, Some(&raw)),
            (s, at(minute + 3)),
        )
        .await
        .expect("replay");
        assert_eq!(
            templates(&replies),
            [laftly_intake::api::ZIP_QUESTION_TEMPLATE]
        );
        checked
    } else {
        check_code(
            db,
            (secret, vault, &FakeVerify),
            &key(k),
            (number, RIGHT),
            (s, at(minute + 3)),
        )
        .await
        .expect("check")
    }
}

/// Real page dispatch using T864 draft's public signature; no direct internal calls.
async fn page(
    db: &mut PgConnection,
    ids: (Uuid, Uuid, Uuid),
    words: &str,
    minute: i64,
) -> Vec<PageReply> {
    let (session, request, contact) = ids;
    let msg = text(contact, Uuid::new_v4().as_u128(), words, minute);
    web_dispatch(db, (session, request), &msg, Settings::default())
        .await
        .expect("page")
        .replies
}
/// Reply template codes, not rendered contact values.
fn templates(replies: &[PageReply]) -> Vec<&str> {
    replies.iter().map(|r| r.template).collect()
}
/// Count table rows with fixed SQL only.
async fn count(db: &mut PgConnection, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect("count")
}
/// Homeowner SMS/email counters after the code step.
async fn deliveries(db: &mut PgConnection) -> (i64, i64) {
    (
        count(
            db,
            "SELECT count(*) FROM messaging.outbox WHERE recipient_kind='homeowner'",
        )
        .await,
        count(
            db,
            "SELECT count(*) FROM messaging.email_outbox WHERE recipient_kind='homeowner'",
        )
        .await,
    )
}
/// Active warning stamp; repeated events without a stamp are allowed.
async fn stamp(db: &mut PgConnection, id: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT warned_by FROM intake.emergency_event WHERE conversation_id=$1 AND text_queued_at IS NOT NULL AND safe_at IS NULL")
        .bind(id).fetch_optional(db).await.expect("stamp")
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
    set_app_role(db).await.expect("SET ROLE laftly_app");
}

/// Page gas hold persists, repeated hazards do not restamp, and only SAFE releases.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_keyword_hold_and_safe(mut db: Db) {
    let ids = web_request(&mut db, 21, "my sink leaks").await;
    let before = deliveries(&mut db).await;
    let gas = page(&mut db, ids, "smell gas", 5).await;
    assert_eq!(templates(&gas).first(), Some(&SAFETY_TEMPLATE));
    assert_eq!(stamp(&mut db, ids.1).await.as_deref(), Some("page"));
    for (minute, phrase) in [
        (6, "smell gas"),
        (7, "SAFE but still smell gas"),
        (8, "SEND"),
        // INT-025, D-7635: a bare ok keeps the hold, and the page says again to reply SAFE.
        (10, "ok"),
        (11, "yes thanks"),
        (12, "I'm ok but my son isn't"),
    ] {
        let shown = page(&mut db, ids, phrase, minute).await;
        assert_eq!(templates(&shown), [SAFETY_TEMPLATE], "{phrase}");
        assert!(safe_hold(&mut db, ids.1).await.expect("hold"));
    }
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.emergency_event WHERE text_queued_at IS NOT NULL"
        )
        .await,
        1
    );
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM quotes.shown_card").await,
        0
    );
    page(&mut db, ids, "SAFE", 13).await;
    assert!(!safe_hold(&mut db, ids.1).await.expect("hold"));
    assert_eq!(deliveries(&mut db).await, before);
}

/// INT-004, INT-005, INT-025 (D-7690): a person trapped gets the person-hurt words on the page, repeated
/// above every reply until SAFE; a gas report, after SAFE or in the same hold, gets the general words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_person_hurt_repeats_its_own_words(mut db: Db) {
    let ids = web_request(&mut db, 27, "my sink leaks").await;
    let before = deliveries(&mut db).await;
    let hurt = page(&mut db, ids, "my dad is trapped under the deck", 5).await;
    assert_eq!(templates(&hurt).first(), Some(&HURT_TEMPLATE));
    assert_eq!(stamp(&mut db, ids.1).await.as_deref(), Some("page"));
    for (minute, phrase) in [(6, "he is hurt"), (7, "SEND"), (8, "he's ok now")] {
        let shown = page(&mut db, ids, phrase, minute).await;
        assert_eq!(templates(&shown), [HURT_TEMPLATE], "{phrase}");
        assert!(safe_hold(&mut db, ids.1).await.expect("hold"));
    }
    page(&mut db, ids, "everyone is safe", 9).await;
    assert!(!safe_hold(&mut db, ids.1).await.expect("hold"));
    let gas = page(&mut db, ids, "now I smell gas", 10).await;
    assert_eq!(templates(&gas).first(), Some(&SAFETY_TEMPLATE));
    page(&mut db, ids, "SAFE", 11).await;
    page(&mut db, ids, "my dad is trapped again", 12).await;
    for (minute, words) in [(13, "I smell gas too"), (14, "he is hurt")] {
        let shown = page(&mut db, ids, words, minute).await;
        assert_eq!(templates(&shown), [SAFETY_TEMPLATE], "{words}");
    }
    assert_eq!(deliveries(&mut db).await, before);
}

/// INT-037: alarm answer holds; chirp and non-answer never stamp an alarm hold.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_beep_answers(mut db: Db) {
    for (k, answer, hold) in [(22, "2", true), (23, "1", false), (24, "purple", false)] {
        let ids = web_request(&mut db, k, "my sink leaks").await;
        let before = deliveries(&mut db).await;
        let asked = page(&mut db, ids, "smoke detector beeping", 5).await;
        assert!(templates(&asked).contains(&laftly_intake::api::BEEP_TEMPLATE));
        assert_eq!(stamp(&mut db, ids.1).await, None);
        let got = page(&mut db, ids, answer, 6).await;
        assert_eq!(safe_hold(&mut db, ids.1).await.expect("hold"), hold);
        if hold {
            assert_eq!(templates(&got).first(), Some(&SAFETY_TEMPLATE));
            assert_eq!(stamp(&mut db, ids.1).await.as_deref(), Some("page"));
        }
        assert_eq!(deliveries(&mut db).await, before);
    }
}

/// Page authorization rejects another session before any answer or hold is kept.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_wrong_session_rolls_back(mut db: Db) {
    let ids = web_request(&mut db, 25, "my sink leaks").await;
    let other = web_request(&mut db, 26, "my sink leaks").await;
    let before = deliveries(&mut db).await;
    let sql = "SELECT count(*) FROM intake.intake_answer";
    let answers = count(&mut db, sql).await;
    let msg = text(ids.2, 0x90001, "smell gas", 5);
    assert!(
        web_dispatch(&mut db, (other.0, ids.1), &msg, Settings::default())
            .await
            .is_err()
    );
    assert_eq!(count(&mut db, sql).await, answers);
    assert_eq!(stamp(&mut db, ids.1).await, None);
    assert_eq!(deliveries(&mut db).await, before);
}

/// D-5989: first carrier hazard on web-only request remains safety then consent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn first_carrier_web_only_safety_then_consent(mut db: Db) {
    let ids = web_request(&mut db, 27, "my sink leaks").await;
    let msg = text(ids.2, 0x90002, "smell gas", 5);
    let got = laftly_intake::api::receive_text(&mut db, &secret(), &msg, Settings::default())
        .await
        .expect("carrier");
    let codes: Vec<_> = got.texts.iter().map(|q| q.template).collect();
    assert_eq!(
        &codes[..2],
        &[
            SAFETY_TEMPLATE,
            laftly_intake::api::rules::consent_template(Settings::default().safety_call_on)
        ]
    );
    assert_eq!(stamp(&mut db, ids.1).await.as_deref(), Some("text"));
}

/// A page warning is not sent again by the carrier path; carrier SAFE clears it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_hold_blocks_text_warning(mut db: Db) {
    let ids = web_request(&mut db, 28, "my sink leaks").await;
    page(&mut db, ids, "smell gas", 5).await;
    let msg = text(ids.2, 0x90003, "smell gas", 6);
    let got = laftly_intake::api::receive_text(&mut db, &secret(), &msg, Settings::default())
        .await
        .expect("carrier");
    assert!(!got.texts.iter().any(|q| q.template == SAFETY_TEMPLATE));
    assert_eq!(stamp(&mut db, ids.1).await.as_deref(), Some("page"));
    let safe = text(ids.2, 0x90004, "SAFE", 7);
    laftly_intake::api::receive_text(&mut db, &secret(), &safe, Settings::default())
        .await
        .expect("SAFE");
    assert!(!safe_hold(&mut db, ids.1).await.expect("hold"));
}

/// Answer 4 asks date and stores a weekday on the real page seam.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_how_soon_and_date(mut db: Db) {
    setup(&mut db, false).await;
    let ids = web_request(&mut db, 29, "my front door is sticking badly").await;
    let before = deliveries(&mut db).await;
    let zip = page(&mut db, ids, "86403", 5).await;
    assert!(templates(&zip).contains(&laftly_intake::api::HOW_SOON_TEMPLATE));
    let date = page(&mut db, ids, "4", 6).await;
    assert!(templates(&date).contains(&laftly_intake::api::NEEDED_BY_TEMPLATE));
    page(&mut db, ids, "Wednesday", 7).await;
    let code: String = sqlx::query_scalar("SELECT choice FROM intake.intake_answer WHERE conversation_id=$1 AND question_id='needed_by'")
        .bind(ids.1).fetch_one(&mut *db).await.expect("day");
    assert_eq!(code, "wed");
    assert_eq!(deliveries(&mut db).await, before);
}

/// Night zero and above use the existing after-hours business fixture, never SMS.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_night_zero(mut db: Db) {
    setup(&mut db, false).await;
    let ids = web_request_at(&mut db, 30, "my front door is sticking badly", 655).await;
    let before = deliveries(&mut db).await;
    page(&mut db, ids, "86403", 660).await;
    let got = page(&mut db, ids, "1", 661).await;
    assert!(templates(&got).contains(&laftly_intake::api::NIGHT_NONE_TEMPLATE));
    assert!(!templates(&got).contains(&laftly_intake::api::CHOICE_TEMPLATE));
    assert_eq!(deliveries(&mut db).await, before);
}

/// Positive night coverage offers the choice following the count.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_night_many(mut db: Db) {
    setup(&mut db, true).await;
    let ids = web_request_at(&mut db, 31, "my front door is sticking badly", 655).await;
    let before = deliveries(&mut db).await;
    page(&mut db, ids, "86403", 660).await;
    let got = page(&mut db, ids, "1", 661).await;
    let codes = templates(&got);
    let n = codes
        .iter()
        .position(|t| *t == laftly_intake::api::NIGHT_MANY_TEMPLATE)
        .expect("night count");
    assert_eq!(codes.get(n + 1), Some(&laftly_intake::api::CHOICE_TEMPLATE));
    assert_eq!(deliveries(&mut db).await, before);
}
/// INT-004, INT-005: a 911-list description replayed at the code POST starts one page-warned
/// SAFE hold, so the next page answer gets only the INT-004 words, not the ZIP step (D-6533).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn replay_hazard_starts_page_hold(mut db: Db) {
    let (secret, vault, k, words) = (secret(), vault(), 32, "I smell gas");
    start_chat(&mut db, &key(k), None, at(0))
        .await
        .expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(u128::from(k)),
        words,
        received_at: at(1),
    };
    chat_message(&mut db, &secret, &key(k), &first, Settings::default())
        .await
        .expect("message");
    let number = SecretString::from(format!("928-555-01{k:02}"));
    send_code(&mut db, (&vault, &FakeVerify), &key(k), &number, at(2))
        .await
        .expect("send");
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let raw = SecretString::from(words.to_owned());
    let (checked, replies) = check_code_replay(
        &mut db,
        (&secret, &vault, &FakeVerify),
        &key(k),
        (&number, RIGHT, Some(&raw)),
        (s, at(3)),
    )
    .await
    .expect("replay");
    let Checked::Verified(id, _) = checked else {
        panic!("not verified");
    };
    assert_eq!(templates(&replies).first(), Some(&SAFETY_TEMPLATE));
    let held: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.emergency_event WHERE conversation_id=$1 AND warned_by='page' AND safe_at IS NULL")
        .bind(id).fetch_one(&mut *db).await.expect("held");
    assert_eq!(held, 1);
    let contact = chat_contact(&mut db, &key(k))
        .await
        .expect("contact")
        .expect("set");
    let session: Uuid = sqlx::query_scalar("SELECT web_chat_session FROM intake.consent_record WHERE conversation_id=$1 AND channel='web_chat'")
        .bind(id).fetch_one(&mut *db).await.expect("session");
    let next = page(&mut db, (session, id, contact), "86403", 5).await;
    assert_eq!(templates(&next), [SAFETY_TEMPLATE]);
}
// BLOCKED: T873 bank safety and alert-retry tests need the landed page bank and task handler APIs.
// BLOCKED: emergency choice release through page after SAFE requires predecessor wiring.
