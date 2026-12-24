//! T901, TD-INT-64, TD-INT-43, TD-CON-36; INT-038, PRIV-007, PRIV-008, CON-025;
//! D-6047, D-4292, D-4726. Assembled `/request` for turns, real intake code APIs with
//! a counting Verify double as in web_chat_stops.rs. Fake data only.
//! Assumes migration 0223 names its boolean `age_stopped` (the goal does not name it).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use laftly_core::api::{Environment, ManualClock};
use laftly_intake::api::rules::{
    Inbound, SAFETY_TEMPLATE, Settings as IntakeSettings, UNDER_18_TEMPLATE,
};
use laftly_intake::api::{
    ChatAnswer, ChatError, ChatIn, ChatSettings, Checked, CodeStep, RawReply, TextIn, chat_message,
    check_code, receive_raw_reply, send_code, start_chat,
};
use laftly_messaging::api::{CONFIRMATION_TEMPLATE, Language, render};
use laftly_privacy::api::Vault;
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router builder, router parts and inbound webhooks are called here"
)]
mod server;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use server::inbound_text::Webhooks;
use server::*;
use server::{RouterParts, build_router};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const PATH: &str = "/request";
const PRE: &str = "__Host-laftly-pre";
/// Made-up job words for the first message before the code.
const FIRST: &str = "the kitchen sink drips under the cabinet";

/// Constructs the fake vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x36), &key(0x63), &url).expect("vault")
}

/// Returns a fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Sets the intake language switch.
fn settings(spanish: bool) -> IntakeSettings {
    IntakeSettings {
        spanish_conversations_on: spanish,
        ..IntakeSettings::default()
    }
}

/// A code step that sends nothing and takes any code (the page's real one is Twilio Verify).
struct FakeCode;

/// Counts attempts that actually reach Verify.
#[derive(Default)]
struct CountCode {
    sends: AtomicUsize,
    checks: AtomicUsize,
}

impl CodeStep for CountCode {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Records a send.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    /// Records a check, accepting the fake code.
    async fn check(&self, _: &SecretString, _: &str) -> Result<bool, ChatError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        Ok(true)
    }
}

impl CodeStep for FakeCode {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Accepts a fake send.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        Ok(())
    }

    /// Accepts a fake code.
    async fn check(&self, _: &SecretString, _: &str) -> Result<bool, ChatError> {
        Ok(true)
    }
}

/// The assembled router over `pool` with the intake switches `spanish` sets.
fn router(pool: &PgPool, spanish: bool) -> Router {
    let hooks = Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(Timestamp::now())),
        public_base: "https://hooks.example.test".to_owned(),
        auth_token: SecretString::from("fake_twilio_auth_token"),
        id_secret: secret(),
        vault: vault(),
        environment: Environment::Test,
        intake: settings(spanish),
    });
    build_router(
        pool.clone(),
        Router::new(),
        RouterParts::from((Some(hooks), None, None, None)),
    )
}

/// One browser's chat: its cookie, form token and chat key.
struct Chat {
    app: Router,
    cookie: String,
    token: String,
    key: String,
}

/// Drives the assembled route with the browser cookie.
async fn send(app: &Router, method: &str, cookie: &str, form: String) -> (u16, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(PATH)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", "same-origin")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(form))
        .expect("request");
    let at = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 36)), 40_000);
    request.extensions_mut().insert(ConnectInfo(at));
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status().as_u16();
    let cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|c| c.to_str().ok()?.split(';').next().map(str::to_owned))
        .find(|pair| pair.starts_with(&format!("{PRE}=")))
        .unwrap_or_default();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    let text = String::from_utf8_lossy(&body).into_owned();
    (
        status,
        if method == "GET" {
            cookie + "\n" + &text
        } else {
            text
        },
    )
}

/// Opens the page for chat key `n` (32 hex digits).
async fn open(app: &Router, n: u32) -> Chat {
    let (_, page) = send(app, "GET", "", String::new()).await;
    let (cookie, page) = page.split_once('\n').expect("a cookie line");
    let token = page.split("name=\"csrf\" value=\"").nth(1);
    let token = token.and_then(|r| r.split('"').next()).expect("token");
    Chat {
        app: app.clone(),
        cookie: cookie.to_owned(),
        token: token.to_owned(),
        key: format!("{:032x}", 0xc036_0000_u64 + u64::from(n)),
    }
}

/// Encodes one form field.
fn encode(words: &str) -> String {
    words
        .bytes()
        .map(|b| match b {
            b' ' => "+".to_owned(),
            b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

impl Chat {
    /// Posts `words` as one chat message and answers the page.
    async fn say(&self, words: &str) -> String {
        let form = format!(
            "csrf={}&chat={}&message={}&g=&said=&step=message&words={}",
            self.token,
            self.key,
            Uuid::new_v4(),
            encode(words)
        );
        let (status, page) = send(&self.app, "POST", &self.cookie, form).await;
        assert_eq!(status, 200, "chat status");
        page
    }

    /// Passes the code for `number` (seeded on the owner `pool`); the request and texts queued.
    async fn verify(
        &self,
        pool: &PgPool,
        number: &str,
        intake: IntakeSettings,
    ) -> (Uuid, Vec<&'static str>) {
        let mut conn = pool.acquire().await.expect("connection");
        let (key, number) = (
            SecretString::from(self.key.clone()),
            SecretString::from(number.to_owned()),
        );
        let (vault, now) = (vault(), Timestamp::now());
        start_chat(&mut conn, &key, None, now)
            .await
            .expect("session");
        let sent = send_code(&mut conn, (&vault, &FakeCode), &key, &number, now).await;
        assert_eq!(sent, Ok(true), "code sent");
        let chat = ChatSettings {
            language: Language::En,
            settings: intake,
            ip: None,
        };
        let keys = (&secret(), &vault, &FakeCode);
        let checked = check_code(&mut conn, keys, &key, (&number, "123456"), (chat, now)).await;
        match checked.expect("check") {
            Checked::Verified(id, queued) => (id, queued.iter().map(|q| q.template).collect()),
            other => panic!("not verified: {other:?}"),
        }
    }
}

/// The lines the page shows as ours, unescaped.
fn ours(page: &str) -> Vec<String> {
    let brand = format!("{}: ", laftly_core::api::brand().display_name());
    page.split("<li class=\"said-ours\">")
        .skip(1)
        .filter_map(|li| li.split("</li>").next())
        .map(|li| {
            li.strip_prefix(brand.as_str())
                .unwrap_or(li)
                .replace("&#39;", "'")
                .replace("&#x27;", "'")
                .replace("&#34;", "\"")
                .replace("&quot;", "\"")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&")
        })
        .collect()
}

/// Detects the mobile number prompt.
fn asks_number(page: &str) -> bool {
    page.contains("id=\"chat-number-hint\"")
}

/// Renders the expected public template.
fn body(template: &str, language: Language, spanish_on: bool) -> String {
    render(template, language, spanish_on, &[])
        .expect("template")
        .body
}

/// Finds the contact of the session without reading clear contact data.
async fn contact(pool: &PgPool, chat: &Chat) -> Uuid {
    sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE key_digest = sha256(convert_to($1, 'UTF8'))")
        .bind(&chat.key).fetch_one(pool).await.expect("contact")
}

/// Checks the persisted marker without requiring query-macro metadata for migration 0223.
async fn marker(pool: &PgPool, chat: &Chat) -> (bool, bool) {
    sqlx::query_as("SELECT age_stopped, contact_id IS NULL FROM intake.web_chat_session WHERE key_digest = sha256(convert_to($1, 'UTF8'))")
        .bind(&chat.key).fetch_one(pool).await.expect("marker")
}

/// Counts every session still linked to this contact.
async fn attached(pool: &PgPool, id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM intake.web_chat_session WHERE contact_id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("sessions")
}

/// Number of requests: an attempted verification must not open any.
async fn requests(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM intake.conversation")
        .fetch_one(pool)
        .await
        .expect("requests")
}

/// An ordinary message after a stop must still show the age line, not ask for a number.
async fn still_stopped(chat: &Chat) {
    let page = chat.say(FIRST).await;
    assert_eq!(
        ours(&page),
        vec![body(UNDER_18_TEMPLATE, Language::En, false)]
    );
    assert!(!asks_number(&page));
}

/// A blocked browser cannot even reach the Verify adapter, while a fresh one can.
async fn barred(pool: &PgPool, words: &str, sent_before_stop: bool) {
    let app = router(pool, false);
    let chat = open(&app, 1).await;
    if sent_before_stop {
        chat.say(FIRST).await;
    }
    let key = SecretString::from(chat.key.clone());
    let phone = SecretString::from("+19285550191");
    let code = CountCode::default();
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let v = vault();
    if sent_before_stop {
        assert_eq!(
            send_code(&mut db, (&v, &code), &key, &phone, now).await,
            Ok(true)
        );
    }
    let page = chat.say(words).await;
    assert_eq!(
        ours(&page),
        vec![body(UNDER_18_TEMPLATE, Language::En, false)]
    );
    let before = requests(pool).await;
    send_and_check_refused(&mut db, (&v, &code), (&key, &phone), now).await;
    assert_eq!(
        code.sends.load(Ordering::SeqCst),
        usize::from(sent_before_stop)
    );
    assert_eq!(code.checks.load(Ordering::SeqCst), 0);
    assert_eq!(requests(pool).await, before);
    assert_eq!(marker(pool, &chat).await, (true, true));
    still_stopped(&chat).await;
    drop(db);
    fresh_works(pool, &app, before).await;
}

/// A stopped session's code request and code check are both refused.
async fn send_and_check_refused(
    db: &mut PgConnection,
    (v, code): (&Vault, &CountCode),
    (key, phone): (&SecretString, &SecretString),
    now: Timestamp,
) {
    let cfg = ChatSettings {
        language: Language::En,
        settings: settings(false),
        ip: None,
    };
    let sent = send_code(&mut *db, (v, code), key, phone, now).await;
    assert!(!matches!(sent, Ok(true)), "stopped send accepted");
    let checked = check_code(
        &mut *db,
        (&secret(), v, code),
        key,
        (phone, "123456"),
        (cfg, now),
    )
    .await;
    assert!(
        !matches!(checked, Ok(Checked::Verified(..))),
        "stopped check accepted"
    );
}

/// A fresh browser after a stop asks the number, verifies and opens one request, unmarked.
async fn fresh_works(pool: &PgPool, app: &Router, before: i64) {
    let fresh = open(app, 2).await;
    assert!(asks_number(&fresh.say(FIRST).await));
    fresh.verify(pool, "+19285550192", settings(false)).await;
    assert_eq!(requests(pool).await, before + 1);
    assert!(!marker(pool, &fresh).await.0);
}

/// TD-INT-64: stated age before any code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_age_before_code_bars_session(pool: PgPool) {
    barred(&pool, "I'm 11", false).await;
}

/// TD-INT-64: a school form before a code, including an already-issued code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_school_before_check_bars_session(pool: PgPool) {
    barred(&pool, "I'm in 8th grade", true).await;
}

/// TD-INT-64: a school form as the first message bars the session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_school_first_message_bars_session(pool: PgPool) {
    barred(&pool, "I'm in 8th grade", false).await;
}

/// TD-INT-64: already-issued code cannot bypass a later stated age.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_age_after_send_before_check_bars_session(pool: PgPool) {
    barred(&pool, "I'm 11", true).await;
}

/// Creates two independently keyed, verified browsers for the same fake contact.
async fn two(pool: &PgPool) -> (Chat, Chat, Uuid) {
    let app = router(pool, false);
    let a = open(&app, 1).await;
    let b = open(&app, 2).await;
    for c in [&a, &b] {
        c.say(FIRST).await;
        c.verify(pool, "+19285550193", settings(false)).await;
    }
    let id = contact(pool, &a).await;
    assert_eq!(contact(pool, &b).await, id);
    assert_eq!(attached(pool, id).await, 2);
    (a, b, id)
}

/// TD-INT-64/43: post-code under-13 preserves only the detached current marker.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_under_13_web_deletes_other_sessions(pool: PgPool) {
    let (a, b, id) = two(&pool).await;
    assert_eq!(
        ours(&a.say("I'm 11").await),
        vec![body(UNDER_18_TEMPLATE, Language::En, false)]
    );
    assert_eq!(marker(&pool, &a).await, (true, true));
    assert_eq!(attached(&pool, id).await, 0);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.web_chat_session WHERE key_digest = sha256(convert_to($1, 'UTF8'))")
        .bind(&b.key).fetch_one(&pool).await.expect("other session");
    assert_eq!(n, 0);
    let before = requests(&pool).await;
    let queued = outbox_count(&pool).await;
    still_stopped(&a).await;
    refuses_codes(&pool, &a, "+19285550193").await;
    assert_eq!(marker(&pool, &a).await, (true, true));
    assert_eq!(requests(&pool).await, before);
    assert_eq!(outbox_count(&pool).await, queued);
}

/// TD-INT-64: SMS intake's public service also deletes all linked web sessions.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_sms_under_13_deletes_web_sessions(pool: PgPool) {
    let (_, _, id) = two(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    // D-6683: through the carrier webhook's intake call (`receive_raw_reply`), her first text
    // records the request's `sms` consent (CON-031), so the second one reaches the age stop.
    for words in ["The sink still leaks", "I'm 11"] {
        let raw = SecretString::from(words.to_owned());
        let keys = RawReply {
            raw: &raw,
            vault: &vault(),
        };
        receive_raw_reply(
            &mut db,
            &secret(),
            (&carrier_text(id, words), keys),
            (settings(false), &[]),
        )
        .await
        .expect("SMS intake");
    }
    let sms: i64 =
        sqlx::query_scalar("SELECT count(*) FROM intake.consent_record WHERE channel = 'sms'")
            .fetch_one(&pool)
            .await
            .expect("sms consent");
    assert_eq!(sms, 1, "the stop keeps the consent record (INT-038)");
    assert_eq!(attached(&pool, id).await, 0);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.web_chat_session")
        .fetch_one(&pool)
        .await
        .expect("sessions");
    assert_eq!(n, 0);
}

/// A carrier text from `contact` (fake words only).
fn carrier_text(contact: Uuid, words: &str) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        received_at: Timestamp::now(),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
    }
}

/// TD-INT-64: emergency words take precedence; the age stop remains in force.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_emergency_first_after_code(pool: PgPool) {
    let (a, _, id) = two(&pool).await;
    let shown = ours(&a.say("I'm 11 and I smell gas").await);
    assert_eq!(
        shown,
        vec![
            body(SAFETY_TEMPLATE, Language::En, false),
            body(UNDER_18_TEMPLATE, Language::En, false)
        ]
    );
    assert_eq!(marker(&pool, &a).await, (true, true));
    assert_eq!(attached(&pool, id).await, 0);
    still_stopped(&a).await;
}

/// TD-INT-64, INT-004, D-385, D-6716: gas words after a pre-code stop show INT-004's words
/// first, then the age line; a message without them shows the age line alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_emergency_first_after_stop(pool: PgPool) {
    let app = router(&pool, false);
    let chat = open(&app, 1).await;
    chat.say("I'm 11").await;
    let shown = ours(&chat.say("I smell gas in the kitchen").await);
    assert_eq!(
        shown,
        vec![
            body(SAFETY_TEMPLATE, Language::En, false),
            body(UNDER_18_TEMPLATE, Language::En, false)
        ]
    );
    assert_eq!(marker(&pool, &chat).await, (true, true));
    still_stopped(&chat).await;
    // TD-INT-67, D-7628: the 911 words follow this message, the age line the session.
    let shown = ours(&chat.say("huele a gas").await);
    assert_eq!(
        shown,
        vec![
            body(SAFETY_TEMPLATE, Language::Es, false),
            body(UNDER_18_TEMPLATE, Language::En, false)
        ]
    );
}

/// TD-INT-64, PRIV-008, D-6716: the detached marker keeps the first message's language code, so
/// later messages get the Spanish age line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_spanish_kept_after_stop(pool: PgPool) {
    let app = router(&pool, true);
    let chat = open(&app, 1).await;
    let spanish = body(UNDER_18_TEMPLATE, Language::Es, true);
    assert_eq!(
        ours(&chat.say("tengo 11 años").await),
        vec![spanish.clone()]
    );
    assert_eq!(ours(&chat.say("the sink drips").await), vec![spanish]);
    assert_eq!(marker(&pool, &chat).await, (true, true));
}

/// Counts suppression listings on `channel` for the session's contact.
async fn listed(pool: &PgPool, chat: &Chat, channel: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM intake.web_chat_session w \
         JOIN privacy.contact_index i ON i.contact_id = w.contact_id \
         JOIN messaging.suppression s ON s.index_version = i.key_version AND s.digest = i.digest \
         JOIN messaging.optout_event e ON e.id = s.event_id \
         WHERE w.key_digest = sha256(convert_to($1, 'UTF8')) AND e.channel = $2",
    )
    .bind(&chat.key)
    .bind(channel)
    .fetch_one(pool)
    .await
    .expect("listings")
}

/// TD-CON-36, TD-INT-64, CON-008, CON-010, D-6716: a verified 13 to 17 stop keeps her contact,
/// and "STOP" afterwards still lists her number with CON-009's words, never the age line, both
/// through `chat_message` (the age bar comes after the opt-out) and through the router.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_stop_after_teen_stop_opts_out(pool: PgPool) {
    let app = router(&pool, false);
    let chat = open(&app, 1).await;
    chat.say(FIRST).await;
    chat.verify(&pool, "+19285550196", settings(false)).await;
    chat.say("I'm 15").await;
    assert_eq!(listed(&pool, &chat, "web_chat").await, 0);
    let queued = outbox_count(&pool).await;
    let confirm = body(CONFIRMATION_TEMPLATE, Language::En, false);
    let mut db = pool.acquire().await.expect("db");
    let msg = ChatIn {
        message_id: Uuid::new_v4(),
        words: "STOP",
        received_at: Timestamp::now(),
    };
    let key = SecretString::from(chat.key.clone());
    let direct = chat_message(&mut db, &secret(), &key, &msg, settings(false)).await;
    assert_eq!(
        direct,
        Ok(ChatAnswer::Shown(CONFIRMATION_TEMPLATE, confirm.clone()))
    );
    assert_eq!(listed(&pool, &chat, "web_chat").await, 1);
    drop(db);
    assert_eq!(ours(&chat.say("STOP").await), vec![confirm]);
    assert!(listed(&pool, &chat, "web_chat").await >= 1);
    assert_eq!(outbox_count(&pool).await, queued);
    assert_eq!(marker(&pool, &chat).await, (true, false));
    still_stopped(&chat).await;
}

/// K10: a stopped session never reaches Verify again or opens another request.
async fn refuses_codes(pool: &PgPool, chat: &Chat, number: &str) {
    let key = SecretString::from(chat.key.clone());
    let number = SecretString::from(number.to_owned());
    let code = CountCode::default();
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let vault = vault();
    let cfg = ChatSettings {
        language: Language::En,
        settings: settings(false),
        ip: None,
    };
    for _ in 0..2 {
        let sent = send_code(&mut db, (&vault, &code), &key, &number, now).await;
        assert!(!matches!(sent, Ok(true)));
        let done = check_code(
            &mut db,
            (&secret(), &vault, &code),
            &key,
            (&number, "123456"),
            (cfg, now),
        )
        .await
        .expect("stopped check");
        assert!(matches!(done, Checked::Stopped(UNDER_18_TEMPLATE, _)));
    }
    assert_eq!(code.sends.load(Ordering::SeqCst), 0);
    assert_eq!(code.checks.load(Ordering::SeqCst), 0);
}

async fn outbox_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox")
        .fetch_one(pool)
        .await
        .expect("outbox")
}

/// K10: 13–17 closes the request, retains its contact and blocks even the Verified shortcut.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn verified_teen_remains_stopped(pool: PgPool) {
    let app = router(&pool, false);
    let chat = open(&app, 1).await;
    chat.say(FIRST).await;
    let (request, _) = chat.verify(&pool, "+19285550194", settings(false)).await;
    let id = contact(&pool, &chat).await;
    let before = requests(&pool).await;
    let queued = outbox_count(&pool).await;
    assert_eq!(
        ours(&chat.say("I'm 15").await),
        vec![body(UNDER_18_TEMPLATE, Language::En, false)]
    );
    assert_eq!(marker(&pool, &chat).await, (true, false));
    assert_eq!(contact(&pool, &chat).await, id);
    let closed: bool =
        sqlx::query_scalar("SELECT closed_at IS NOT NULL FROM intake.conversation WHERE id = $1")
            .bind(request)
            .fetch_one(&pool)
            .await
            .expect("closed");
    assert!(closed);
    still_stopped(&chat).await;
    refuses_codes(&pool, &chat, "+19285550194").await;
    assert_eq!(requests(&pool).await, before);
    assert_eq!(outbox_count(&pool).await, queued);
    assert_eq!(marker(&pool, &chat).await, (true, false));
    let fresh = open(&app, 2).await;
    assert!(asks_number(&fresh.say(FIRST).await));
    fresh.verify(&pool, "+19285550195", settings(false)).await;
    assert_eq!(requests(&pool).await, before + 1);
    assert!(!marker(&pool, &fresh).await.0);
}

/// Counts the request's answers (`true`) or consent records (`false`) (fake data only).
async fn rows_of(pool: &PgPool, answers: bool, request: Uuid) -> i64 {
    let sql = if answers {
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1"
    } else {
        "SELECT count(*) FROM intake.consent_record WHERE conversation_id = $1"
    };
    sqlx::query_scalar(sql)
        .bind(request)
        .fetch_one(pool)
        .await
        .expect("rows")
}

/// INT-038, PRIV-007, D-6717: "I'm 15" then "actually I'm 12" on a verified page session turns the
/// kept row into the one detached marker, leaves no session on her contact and purges the request
/// data sender-wide, keeping the consent record.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_64_under_13_after_teen_stop_purges(pool: PgPool) {
    let (a, b, id) = two(&pool).await;
    let request: Uuid = sqlx::query_scalar("SELECT id FROM intake.conversation")
        .fetch_one(&pool)
        .await
        .expect("request");
    a.say("86403").await;
    assert!(rows_of(&pool, true, request).await > 0, "her ZIP answer");
    let consent = rows_of(&pool, false, request).await;
    assert!(consent > 0);
    let line = vec![body(UNDER_18_TEMPLATE, Language::En, false)];
    assert_eq!(ours(&a.say("I'm 15").await), line);
    assert_eq!(marker(&pool, &a).await, (true, false));
    assert_eq!(ours(&a.say("actually I'm 12").await), line);
    assert_eq!(marker(&pool, &a).await, (true, true));
    assert_eq!(attached(&pool, id).await, 0);
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM intake.web_chat_session WHERE key_digest = sha256(convert_to($1, 'UTF8'))",
    )
    .bind(&b.key)
    .fetch_one(&pool)
    .await
    .expect("other session");
    assert_eq!(left, 0);
    let markers: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.web_chat_session")
        .fetch_one(&pool)
        .await
        .expect("sessions");
    assert_eq!(markers, 1, "one detached marker stays");
    assert_eq!(rows_of(&pool, true, request).await, 0);
    assert_eq!(rows_of(&pool, false, request).await, consent);
    still_stopped(&a).await;
    refuses_codes(&pool, &a, "+19285550193").await;
}

/// A provider check pauses after invocation until the test releases it.
#[derive(Default)]
struct BlockedCode {
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl CodeStep for BlockedCode {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        Ok(())
    }

    async fn check(&self, _: &SecretString, _: &str) -> Result<bool, ChatError> {
        self.entered.notify_one();
        self.release.notified().await;
        Ok(true)
    }
}

/// K10: a check started before a stop cannot open a request after the stop commits.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn verify_in_flight_cannot_open_after_age_stop(pool: PgPool) {
    let app = router(&pool, false);
    let chat = open(&app, 1).await;
    chat.say(FIRST).await;
    let key = SecretString::from(chat.key.clone());
    let number = SecretString::from("+19285550196");
    let code = BlockedCode::default();
    let now = Timestamp::now();
    let vault = vault();
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(
        send_code(&mut db, (&vault, &code), &key, &number, now).await,
        Ok(true)
    );
    let cfg = ChatSettings {
        language: Language::En,
        settings: settings(false),
        ip: None,
    };
    let before = requests(&pool).await;
    let queued = outbox_count(&pool).await;
    let id_secret = secret();
    let checking = check_code(
        &mut db,
        (&id_secret, &vault, &code),
        &key,
        (&number, "123456"),
        (cfg, now),
    );
    let stopping = async {
        code.entered.notified().await;
        let page = chat.say("I'm 11").await;
        assert_eq!(
            ours(&page),
            vec![body(UNDER_18_TEMPLATE, Language::En, false)]
        );
        assert_eq!(marker(&pool, &chat).await, (true, true));
        code.release.notify_one();
    };
    let (done, ()) = tokio::time::timeout(std::time::Duration::from_secs(15), async {
        tokio::join!(checking, stopping)
    })
    .await
    .expect("Verify/stop barrier completed");
    assert!(matches!(done, Ok(Checked::Stopped(UNDER_18_TEMPLATE, _))));
    assert_eq!(requests(&pool).await, before);
    assert_eq!(outbox_count(&pool).await, queued);
    assert_eq!(marker(&pool, &chat).await, (true, true));
}

/// L-1595, INT-038: the safety reply comes first and a range spanning 13
/// stops this session without triggering the under-13 purge.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn emergency_before_spaced_minor_age_range(pool: PgPool) {
    let (a, _, _) = two(&pool).await;
    let shown = ours(&a.say("I'm 12 / 13 years old and I smell gas").await);
    assert_eq!(
        shown,
        vec![
            body(SAFETY_TEMPLATE, Language::En, false),
            body(UNDER_18_TEMPLATE, Language::En, false)
        ]
    );
    assert_eq!(marker(&pool, &a).await, (true, false));
}
