//! The page ZIP step runs the web-request check before it stores anything (T893; TXT-034,
//! CON-005, CON-021, INT-049, INT-022, TXT-039; D-6038, D-6039, D-6089; TD-INT-38).
//!
//! A wrong session, an `sms` request, another web request, another contact or a closed request
//! gets `UnknownRequest` and no property, answer, audit or outbox row; finding 9's Spanish ZIP
//! texts. Fixtures copied from `guarded_direct_callers.rs`. Fake data only.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, IntakeError, TextIn, ZIP_AGAIN_TEMPLATE,
    ZIP_QUESTION_TEMPLATE, ZipPlace, ZipStep, answer_zip, answer_zip_for_page, ask_zip,
    ask_zip_for_page, chat_message, check_code, place_zip, receive_text, send_code, start_chat,
    zip_body,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const RIGHT: &str = "246810";
/// An in-area ZIP (Lake Havasu City), an out-of-area one and a reply with no ZIP.
const REPLIES: [&str; 3] = ["86403", "86401", "not sure"];
const SPANISH: Settings = Settings {
    spanish_conversations_on: true,
    safety_call_on: false,
};
/// Spanish conversations off, as `Settings::default()`.
const OFF: Settings = Settings {
    spanish_conversations_on: false,
    safety_call_on: false,
};
const EN: (Language, Settings) = (Language::En, OFF);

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

    /// Send.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Check.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// Secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// At.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

/// Key.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// Text in.
fn text_in(contact: Uuid, words: &str, n: u128) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(
            contact
                .as_u128()
                .wrapping_mul(100)
                .wrapping_add(n)
                .wrapping_add(0x8930_0000),
        ),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(10 + i64::try_from(n).expect("small")),
    }
}

/// A verified web-chat request on fake number 928-555-01`k` in `language` with `settings`:
/// (request, session, contact). Copied from `guarded_direct_callers.rs:92` (language added).
async fn web(
    db: &mut PgConnection,
    k: u8,
    (language, settings): (Language, Settings),
) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    let session = start_chat(db, &key(k), None, at(0)).await.expect("start");
    let words = ["my sink leaks", "mi lavabo gotea"][usize::from(language == Language::Es)];
    let first = ChatIn {
        message_id: Uuid::from_u128(0x8930_1000 + u128::from(k)),
        words,
        received_at: at(1),
    };
    let s = ChatSettings {
        language,
        settings,
        ip: None,
    };
    chat_message(db, &secret, &key(k), &first, settings)
        .await
        .expect("message");
    let number = SecretString::from(format!("928-555-01{k:02}"));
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
    let contact: Uuid =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(&mut *db)
            .await
            .expect("contact");
    (request, session, contact)
}

/// A text-opened request of `contact` (its own `sms` record, T856), opened by `words`.
async fn sms(db: &mut PgConnection, contact: Uuid, (words, settings): (&str, Settings)) -> Uuid {
    let msg = text_in(contact, words, 0);
    let handled = receive_text(db, &secret(), &msg, settings)
        .await
        .expect("open");
    handled.conversation.expect("request")
}

/// Rows in `intake.property`, `intake.intake_answer`, `ops.audit_log` and `messaging.outbox`.
async fn counts(db: &mut PgConnection) -> (i64, i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM intake.property), (SELECT count(*) FROM intake.intake_answer), \
         (SELECT count(*) FROM ops.audit_log), (SELECT count(*) FROM messaging.outbox)",
    )
    .fetch_one(db)
    .await
    .expect("counts")
}

/// Open.
async fn open(db: &mut PgConnection, request: Uuid) -> bool {
    sqlx::query_scalar("SELECT closed_at IS NULL FROM intake.conversation WHERE id = $1")
        .bind(request)
        .fetch_one(db)
        .await
        .expect("open")
}

/// The ZIP step markers of `request` (`intake_answer.question_id` `zip`, `zip_step.rs:52`).
async fn markers(db: &mut PgConnection, request: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'zip'")
        .bind(request)
        .fetch_one(db)
        .await
        .expect("markers")
}

/// Exact rows from all tables whose mutation is forbidden, including request close timestamps.
async fn snapshot(db: &mut PgConnection) -> String {
    sqlx::query_scalar(
        "SELECT jsonb_build_array(\
        (SELECT jsonb_agg(to_jsonb(p) ORDER BY id) FROM intake.property p), \
        (SELECT jsonb_agg(to_jsonb(a) ORDER BY id) FROM intake.intake_answer a), \
        (SELECT jsonb_agg(to_jsonb(c) ORDER BY id) FROM intake.conversation c), \
        (SELECT jsonb_agg(to_jsonb(a) ORDER BY id) FROM ops.audit_log a), \
        (SELECT jsonb_agg(to_jsonb(o) ORDER BY id) FROM messaging.outbox o))::text",
    )
    .fetch_one(db)
    .await
    .expect("snapshot")
}

/// Every page ZIP reply and page ask returns UnknownRequest without any state mutation.
async fn refused(db: &mut PgConnection, (request, session, contact): (Uuid, Uuid, Uuid)) {
    let before = snapshot(db).await;
    let was_open = open(db, request).await;
    let prior_markers = markers(db, request).await;
    for (n, words) in (1..).zip(REPLIES) {
        let msg = text_in(contact, words, n);
        let step = answer_zip_for_page(db, session, (&msg, request), OFF).await;
        assert_eq!(step, Err(IntakeError::UnknownRequest), "{words}");
        assert!(snapshot(db).await == before, "denied reply changed state");
        assert_eq!(open(db, request).await, was_open, "{words}");
    }
    let ask = text_in(contact, "hello", 9);
    let page = ask_zip_for_page(db, session, (&ask, request), OFF).await;
    assert_eq!(page, Err(IntakeError::UnknownRequest));
    assert!(snapshot(db).await == before, "denied ask changed state");
    assert_eq!(markers(db, request).await, prior_markers);
}

/// D-6038: an unknown session cannot mutate a web request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn wrong_session_stores_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 61, EN).await;
    refused(&mut db, (request, Uuid::from_u128(0x8930_0099), contact)).await;
}

/// D-6038: even a valid session cannot mutate an SMS-only request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sms_request_stores_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, session, _) = web(&mut db, 62, EN).await;
    let texter = Uuid::from_u128(0x8930_0062);
    let request = sms(&mut db, texter, ("my sink leaks", OFF)).await;
    refused(&mut db, (request, session, texter)).await;
}

/// D-6038: another verified session cannot mutate the first web request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn another_web_session_stores_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 63, EN).await;
    let (other_request, other, _) = web(&mut db, 64, EN).await;
    refused(&mut db, (request, other, contact)).await;
    assert!(open(&mut db, other_request).await);
}

/// D-6039, D-6089: the right session with another fake contact as the sender is refused, the
/// ask too, with no `zip` marker; no race test is written or claimed.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_right_session_from_another_contact_stores_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, _) = web(&mut db, 65, EN).await;
    let (_, _, neighbour) = web(&mut db, 66, EN).await;
    refused(&mut db, (request, session, neighbour)).await;
    refused(&mut db, (request, session, Uuid::from_u128(0x8930_0F00))).await;
    assert!(open(&mut db, request).await);
}

/// D-6039, D-6089 (lock_conversation's `false` branch): after its out-of-area page reply closes
/// the request, every page ZIP and the page ask are refused and store nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_closed_request_refuses_every_later_page_zip(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 67, EN).await;
    let far = text_in(contact, "86401", 20);
    let out = answer_zip_for_page(&mut db, session, (&far, request), OFF).await;
    assert!(matches!(out, Ok(ZipStep::OutOfArea(Some(_)))), "{out:?}");
    assert!(!open(&mut db, request).await);
    refused(&mut db, (request, session, contact)).await;
}

/// D-6038: the right session's in-area ZIP stores one property (town and ZIP as `place_zip`
/// gives) and queues nothing; the right session's ask writes one `zip` marker.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_right_sessions_in_area_zip_stores_one_property(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 68, EN).await;
    let before = counts(&mut db).await;
    let ask = text_in(contact, "hello", 30);
    let page = ask_zip_for_page(&mut db, session, (&ask, request), OFF).await;
    assert_eq!(page.expect("asked").template, ZIP_QUESTION_TEMPLATE);
    assert_eq!(markers(&mut db, request).await, 1);
    let msg = text_in(contact, "86403", 31);
    let step = answer_zip_for_page(&mut db, session, (&msg, request), OFF).await;
    let ZipPlace::Town { town, .. } = place_zip("86403").expect("place") else {
        panic!("86403 is in the area")
    };
    assert!(matches!(step, Ok(ZipStep::Stored(ZipPlace::Town { town: ref t, .. })) if *t == town));
    let stored: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT p.contact_id, p.town, p.zip FROM intake.property p JOIN intake.conversation c \
         ON c.homeowner_id = p.homeowner_id WHERE c.id = $1",
    )
    .bind(request)
    .fetch_all(&mut *db)
    .await
    .expect("property");
    assert_eq!(stored, vec![(contact, town, Some("86403".to_owned()))]);
    let after = counts(&mut db).await;
    assert_eq!(
        (after.0, after.3),
        (before.0 + 1, before.3),
        "one property, no text"
    );
    assert!(open(&mut db, request).await);
}

/// The bodies of `request`'s ZIP texts in the outbox, oldest first (as `cards_out.rs:785`).
async fn zip_bodies(db: &mut PgConnection, request: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT body FROM messaging.outbox WHERE $1 = ANY(subject_ids) \
         AND template_id LIKE 'zip_%' ORDER BY created_at, id",
    )
    .bind(request)
    .fetch_all(db)
    .await
    .expect("outbox")
}

/// The ZIP ask and re-ask bodies of a Spanish request under `settings`: by text (read back from
/// the outbox) and on the page (with no new outbox row). Request `k`'s chat and contact `her`.
async fn zip_texts(
    db: &mut PgConnection,
    settings: Settings,
    (k, her): (u8, u128),
) -> [Vec<String>; 2] {
    let (her, s) = (Uuid::from_u128(her), secret());
    let by_text = sms(db, her, ("Hola, mi lavabo gotea mucho", SPANISH)).await;
    ask_zip(db, &s, (&text_in(her, "", 40), by_text), settings)
        .await
        .expect("ask");
    let again = answer_zip(db, &s, (&text_in(her, "no sé", 41), by_text), settings).await;
    assert!(matches!(again, Ok(ZipStep::AskedAgain(_))), "{again:?}");
    let (request, session, contact) = web(db, k, (Language::Es, SPANISH)).await;
    let before = counts(db).await.3;
    let ask = ask_zip_for_page(db, session, (&text_in(contact, "", 42), request), settings).await;
    let reply = text_in(contact, "no sé", 43);
    let Ok(ZipStep::AskedAgain(re)) =
        answer_zip_for_page(db, session, (&reply, request), settings).await
    else {
        panic!("asked again")
    };
    assert_eq!(counts(db).await.3, before, "the page queues nothing");
    [
        zip_bodies(db, by_text).await,
        vec![ask.expect("asked").body, re.body],
    ]
}

/// Finding 9 (INT-049, TXT-039): a Spanish request gets the Spanish ZIP question and re-ask by
/// text and the same bodies on the page; with Spanish conversations off both are English.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_spanish_request_gets_the_spanish_zip_ask_and_re_ask(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let body = |l, on| {
        [ZIP_QUESTION_TEMPLATE, ZIP_AGAIN_TEMPLATE]
            .map(|t| zip_body(t, l, on))
            .to_vec()
    };
    let (spanish, english) = (body(Language::Es, true), body(Language::En, false));
    assert_ne!(spanish, english);
    let on = zip_texts(&mut db, SPANISH, (69, 0x8930_0E50)).await;
    assert_eq!(on, [spanish.clone(), spanish]);
    let off = zip_texts(&mut db, OFF, (70, 0x8930_0E51)).await;
    assert_eq!(off, [english.clone(), english]);
}

/// A denied ask writes no marker even before any ZIP reply is attempted.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn denied_ask_has_no_zip_marker(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 71, EN).await;
    let (_, _, other) = web(&mut db, 72, EN).await;
    let before = counts(&mut db).await;
    let msg = text_in(other, "hello", 80);
    assert_eq!(
        ask_zip_for_page(&mut db, session, (&msg, request), OFF).await,
        Err(IntakeError::UnknownRequest)
    );
    assert_eq!(counts(&mut db).await, before);
    let far = text_in(contact, "86401", 81);
    assert!(matches!(
        answer_zip_for_page(&mut db, session, (&far, request), OFF).await,
        Ok(ZipStep::OutOfArea(Some(_)))
    ));
    let before = counts(&mut db).await;
    let ask = text_in(contact, "hello", 82);
    assert_eq!(
        ask_zip_for_page(&mut db, session, (&ask, request), OFF).await,
        Err(IntakeError::UnknownRequest)
    );
    assert_eq!(counts(&mut db).await, before);
    assert!(!open(&mut db, request).await);
}

/// Missing request and valid session still return UnknownRequest on all page entry points.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn missing_request_stores_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, session, contact) = web(&mut db, 73, EN).await;
    let missing = Uuid::from_u128(0x8930_ffff);
    let before = snapshot(&mut db).await;
    for (n, words) in (90..).zip(REPLIES) {
        let msg = text_in(contact, words, n);
        assert_eq!(
            answer_zip_for_page(&mut db, session, (&msg, missing), OFF).await,
            Err(IntakeError::UnknownRequest)
        );
        assert!(
            snapshot(&mut db).await == before,
            "missing request mutation"
        );
    }
    let msg = text_in(contact, "hello", 99);
    assert_eq!(
        ask_zip_for_page(&mut db, session, (&msg, missing), OFF).await,
        Err(IntakeError::UnknownRequest)
    );
    assert!(
        snapshot(&mut db).await == before,
        "missing request ask mutation"
    );
}

/// INT-022, L-1865: while a page ZIP waits on the homeowner, a caller following
/// job-opening order must still be able to lock the conversation.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn out_of_area_page_waits_for_homeowner_before_request(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 67, EN).await;
    let far = text_in(contact, "86401", 20);
    let waiter: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *db)
        .await
        .expect("pid");
    let mut tx = pool.begin().await.expect("transaction");
    sqlx::query("SELECT id FROM intake.homeowner WHERE contact_id = $1 FOR UPDATE")
        .bind(contact)
        .fetch_one(&mut *tx)
        .await
        .expect("homeowner lock");
    let writer = async {
        loop {
            let waiting: bool =
                sqlx::query_scalar("SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))")
                    .bind(waiter)
                    .fetch_one(&mut *tx)
                    .await
                    .expect("lock wait");
            if waiting {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        sqlx::query("SELECT id FROM intake.conversation WHERE id = $1 FOR UPDATE NOWAIT")
            .bind(request)
            .fetch_one(&mut *tx)
            .await
            .expect("page did not lock the request first");
        tx.commit().await.expect("release");
    };
    let (out, released) = tokio::join!(
        answer_zip_for_page(&mut db, session, (&far, request), OFF),
        tokio::time::timeout(std::time::Duration::from_secs(10), writer),
    );
    released.expect("page waited on homeowner");
    assert!(matches!(out, Ok(ZipStep::OutOfArea(Some(_)))), "{out:?}");
    assert!(!open(&mut db, request).await);
}
