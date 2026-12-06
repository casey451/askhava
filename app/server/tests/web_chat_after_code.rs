//! T801; TD-CON-10, TD-CON-36, TD-INT-30; D-5848, D-5989: additional regression vectors; fake data only.
//!
//! TD-INT-43 and TD-AI-30 (INT-027, PRIV-008, PRIV-005, PRIV-001, AI-003, AI-020, AI-002; T649,
//! D-4294): the web chat after the code, through the assembled router's `/request` with the
//! chat's code keys over a fake Verify that approves every code. While her name-and-address
//! question is open, her chat answer lands on her own vault contact (the one the release finds by
//! her number), no kept description or intake answer holds its words and it is not asked again;
//! an age under 13 then also deletes the chat session row; LIST keeps its path. With no question
//! open a message is a step answer of web dispatch, as by text (D-6689), and no stored row holds
//! her vault name or a name she stated in an earlier turn; before the code it is scrubbed with no
//! vault name. Web dispatch opens her job, as by text (no setup job, D-6673). The question is
//! asked through the page after her ZIP (setup only). Fake data only: 555-01xx numbers, made-up
//! names and streets.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use askhava_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use askhava_licensing::api::{ROC_HEADER, check_license, import_roc_list};
use askhava_ops::api::Actor;

use askhava_core::api::{Environment, MIGRATOR, ManualClock, Settings};
use askhava_intake::api::rules::{
    Inbound, NAME_ADDRESS_TEMPLATE, Settings as IntakeSettings, UNDER_18_TEMPLATE, language_code,
};
use askhava_intake::api::{EXISTING_TEXT_TEMPLATE, TextIn, name_address_open, receive_text};
use askhava_messaging::api::{Language, render};
use askhava_privacy::api::{CONTACT_FIELDS_SET, Vault, find_by_phone};
use askhava_server::chat_codes::chat_keys;
use askhava_server::inbound_text::Webhooks;
use askhava_server::{RouterParts, build_router};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

const HOST: &str = "askhava.test";
const PATH: &str = "/request";
const PRE: &str = "__Host-askhava-pre";
/// The fake Verify's answer to both a send and a check: every code is right.
const APPROVED: &str = r#"{"sid":"VE00000000000000000000000000000649","valid":true}"#;
/// Her first message: made-up job words with no name, number or address.
const FIRST: &str = "my kitchen sink leaks under the cabinet";
/// Her made-up answer to the name-and-address question.
const ANSWER: &str = "Maria Sample, 42 Sample St";
/// The chat's fake `ASKHAVA_ID_SECRET`.
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-0649";

/// The page's line for a reply shown in the chat (D-5848: the page, never a text).
const OURS: &str = "<li class=\"said-ours\">";
/// The step answer web dispatch stores for a "sink leaks" turn (D-6689: as by text).
const LEAK_STEP: &str = "job_type.plumbing_repair=leak_repair";
/// The marker web dispatch keeps when a reply closes step 11a with nothing set (D-5997).
const UPDATES_CLOSED: &str = "web_updates_closed=yes";
/// The fake R-37 license number the covering business holds.
const ROC_NUMBER: &str = "ROC900649";

/// A fake Verify on a loopback port that approves every send and check; its base URL.
async fn fake_verify() -> String {
    let verify = Router::new()
        .fallback(|| async { ([(header::CONTENT_TYPE, "application/json")], APPROVED) });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let at = listener.local_addr().expect("addr");
    tokio::spawn(async move { axum::serve(listener, verify).await });
    format!("http://{at}")
}

/// A fake vault key, `1:` and 32 bytes of `b` in base64.
fn vault_key(b: u8) -> String {
    format!("1:{}", STANDARD.encode([b; 32]))
}

/// The vault the chat's keys hold (the same fake keys).
fn vault() -> Vault {
    let url = SecretString::from("postgres://fake@127.0.0.1:1/none".to_owned());
    let key = |b| SecretString::from(vault_key(b));
    Vault::new(&key(0x49), &key(0x64), &url).expect("vault")
}

/// The assembled router with the chat's code keys over a fake Verify.
async fn router(pool: &PgPool) -> Router {
    router_with_language(pool, false).await
}

async fn router_with_language(pool: &PgPool, spanish: bool) -> Router {
    askhava_server::catalog_start::store_catalog(pool)
        .await
        .expect("catalog");
    let verify = fake_verify().await;
    let pairs: Vec<(String, String)> = [
        ("ASKHAVA_APP_ENV", "dev"),
        ("ASKHAVA_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("ASKHAVA_ID_SECRET", ID_SECRET),
        (
            "ASKHAVA_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("ASKHAVA_TWILIO_VERIFY_BASE_URL", &verify),
        ("ASKHAVA_MASKED_POOL_SIZE", "1"),
        ("ASKHAVA_MASKED_NUMBERS", "+15005550100"),
        ("VAULT_KEY", &vault_key(0x49)),
        ("VAULT_INDEX_KEY", &vault_key(0x64)),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let keys = chat_keys(&settings, pairs).expect("chat keys");
    assert!(keys.is_some(), "the chat's code keys are configured");
    let parts =
        RouterParts::from((Some(hooks(pool, spanish)), None, None, None)).with_chat_codes(keys);
    build_router(pool.clone(), Router::new(), parts)
}

/// Explicit TD-CON-36 language setting; no outbound carrier adapter is called.
fn hooks(pool: &PgPool, spanish: bool) -> Arc<Webhooks> {
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(Timestamp::now())),
        public_base: "https://hooks.example.test".to_owned(),
        auth_token: SecretString::from("fake_twilio_auth_token"),
        id_secret: SecretString::from(ID_SECRET.to_owned()),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings {
            spanish_conversations_on: spanish,
            ..IntakeSettings::default()
        },
    })
}

/// Sends `method` to `/request` with `cookie` and `form`: the page and the cookie it set.
async fn send(app: &Router, method: &str, cookie: &str, form: String) -> (String, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(PATH)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", "same-origin")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(form))
        .expect("request");
    let at = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 49)), 40_000);
    request.extensions_mut().insert(ConnectInfo(at));
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status().as_u16(), 200, "status");
    let pre = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|c| c.to_str().ok()?.split(';').next().map(str::to_owned))
        .find(|pair| pair.starts_with(&format!("{PRE}=")))
        .unwrap_or_default();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (String::from_utf8_lossy(&body).into_owned(), pre)
}

/// One browser's verified chat: its page parts, number, vault contact and request.
struct Chat {
    app: Router,
    cookie: String,
    token: String,
    key: String,
    number: String,
    contact: Uuid,
    request: Uuid,
}

impl Chat {
    /// Opens the page for chat `n`, sends [`FIRST`], its fake number and a code.
    async fn verified(pool: &PgPool, n: u16, replay: bool) -> Self {
        let app = router(pool).await;
        let (page, cookie) = send(&app, "GET", "", String::new()).await;
        let token = page.split("name=\"csrf\" value=\"").nth(1);
        let token = token.and_then(|r| r.split('"').next()).expect("token");
        let mut chat = Self {
            app,
            cookie,
            token: token.to_owned(),
            key: format!("{:032x}", 0x0649_0000_u64 + u64::from(n)),
            number: format!("+1928555{:04}", 100 + n),
            contact: Uuid::nil(),
            request: Uuid::nil(),
        };
        for step in ["message", "number", "code"] {
            let words = if step == "code" && !replay { "" } else { FIRST };
            chat.post(step, words).await;
        }
        let row = |column: &str| {
            format!(
                "SELECT {column}::text AS v FROM intake.web_chat_session \
                 WHERE key_digest = sha256(convert_to('{}', 'UTF8'))",
                chat.key
            )
        };
        let id = |v: String| Uuid::parse_str(&v).expect("a verified session");
        chat.contact = id(value(pool, row("contact_id")).await);
        chat.request = id(value(pool, row("conversation_id")).await);
        chat
    }

    async fn post(&self, step: &str, words: &str) -> String {
        let form = format!(
            "csrf={}&chat={}&message={}&g=&said={}&step={step}&words={}&number={}&code=123456",
            self.token,
            self.key,
            Uuid::new_v4(),
            if step == "code" {
                encode(&format!("you {words}"))
            } else {
                String::new()
            },
            encode(words),
            encode(&self.number),
        );
        send(&self.app, "POST", &self.cookie, form).await.0
    }

    /// Posts `words` as one chat message: the page.
    async fn say(&self, words: &str) -> String {
        self.post("message", words).await
    }
}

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

/// Step 8: answer the real trade questions, stopping at the page's optional photo form.
/// The plumbing bank differs from the door-repair bank in web_chat_order_steps.rs.
async fn to_photo(chat: &Chat, mut page: String) {
    let mut answer = "leak repair";
    for _ in 0..12 {
        if page.contains("id=\"chat-photo-title\"") {
            return;
        }
        let previous = last_reply(&page);
        assert!(previous.is_some(), "the page must ask a trade question");
        let next = chat.say(answer).await;
        // If the question repeats, try uncertainty or a concrete location answer.
        answer = if previous == last_reply(&next) {
            match answer {
                "1" => "not sure",
                "not sure" => "under the kitchen sink",
                _ => "1",
            }
        } else {
            "1"
        };
        page = next;
    }
    assert!(
        page.contains("id=\"chat-photo-title\""),
        "the trade questions reach the photo step"
    );
}

fn last_reply(page: &str) -> Option<&str> {
    page.rsplit_once(OURS)?
        .1
        .split_once("</li>")
        .map(|(line, _)| line)
}

/// Ask on the page: the SMS helper requires SMS consent, which this request never grants.
async fn ask(pool: &PgPool, chat: &Chat) {
    chat.say("86403").await;
    // The regular path (few days), not the urgent/emergency-choice path.
    let page = chat.say("2").await;
    to_photo(chat, page).await;
    chat.say("no").await;
    let mut db = pool.acquire().await.expect("db");
    assert!(
        name_address_open(&mut db, chat.contact)
            .await
            .expect("asked"),
        "the question asked through the page"
    );
}

/// TD-INT-43: the name-and-address question is closed for her contact, so it is not asked again.
async fn not_open(pool: &PgPool, chat: &Chat) {
    let mut db = pool.acquire().await.expect("db");
    assert!(
        !name_address_open(&mut db, chat.contact)
            .await
            .expect("read"),
        "the question is closed after her answer"
    );
}

/// D-6651 (setup only, through the modules' APIs, no SQL): one active, welcomed R-37 business
/// serving Lake Havasu City and ticking leak repair, so her ZIP 86403 is covered on the page.
async fn covered(pool: &PgPool) {
    let mut db = pool.acquire().await.expect("db");
    askhava_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let day = Timestamp::now().to_zoned(jiff::tz::TimeZone::UTC).date();
    let roc = format!("{ROC_HEADER}\n{ROC_NUMBER},R-37,Active,2012-05-01\n");
    import_roc_list(&mut db, day, &roc).await.expect("roc list");
    let now = Timestamp::now();
    let b = create(&mut db, false, now).await.expect("business");
    check_license(&mut db, b, ROC_NUMBER)
        .await
        .expect("license");
    add_owner(&mut db, b, Uuid::new_v4(), now)
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let active = apply(&mut db, b, Event::Checked(ok), Actor::System, now).await;
    active.expect("active");
    request_welcome(&mut db, b, now).await.expect("welcome");
    welcome_sent(&mut db, b, now).await.expect("sent");
    let name = ("Sample Pipe One LLC", None);
    save_business_name(&mut db, b, name, None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    let town = set_towns(&mut db, b, &["lake_havasu_city"], actor).await;
    town.expect("towns");
    let choice = JobTypeChoice::new("plumbing_repair", "leak repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(&mut db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
}

/// The one text value `v` of `sql` (one row), which reads other modules' tables, run through
/// `query_to_xml` as `web_chat_stops.rs` does: `server` names no other schema in a query macro.
async fn value(pool: &PgPool, sql: String) -> String {
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await
    .expect("value");
    v.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Every kept description of `request`, and every intake answer's choice, joined.
async fn kept(pool: &PgPool, request: Uuid) -> String {
    let words = format!(
        "SELECT string_agg(words, ' | ') AS v FROM quotes.job_description \
         WHERE request_id = '{request}'"
    );
    let choices = format!(
        "SELECT string_agg(question_id || '=' || coalesce(choice, ''), ' | ') AS v \
         FROM intake.intake_answer WHERE conversation_id = '{request}'"
    );
    format!(
        "{} || {}",
        value(pool, words).await,
        value(pool, choices).await
    )
}

/// How many vault fields were set on `contact` (INT-027, PRIV-001).
async fn fields_set(pool: &PgPool, contact: Uuid) -> String {
    let sql = format!(
        "SELECT count(*)::text AS v FROM ops.audit_log WHERE subject_id = '{contact}' \
         AND action = '{CONTACT_FIELDS_SET}'"
    );
    value(pool, sql).await
}

/// TD-INT-43 (INT-027, PRIV-005, PRIV-008, PRIV-001): with the question open, the chat answer
/// sets the name and address on her own vault contact, keeps no description or intake answer
/// holding its words and is not asked again; a later message is web dispatch's answer to the
/// open step, and no stored row holds her vault name (TD-AI-30, AI-003, D-6689).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_43_the_chat_answer_lands_on_her_vault_contact(pool: PgPool) {
    covered(&pool).await;
    let chat = Chat::verified(&pool, 1, true).await;
    ask(&pool, &chat).await;
    let before = kept(&pool, chat.request).await;
    let page = chat.say(ANSWER).await;
    for needle in ["Maria", "Sample"] {
        assert!(!page.contains(needle), "the page shows no {needle}");
    }
    assert_eq!(
        fields_set(&pool, chat.contact).await,
        "2",
        "name and address set"
    );
    let question = render(NAME_ADDRESS_TEMPLATE, Language::En, false, &[]).expect("question");
    let question = question.body.split('\'').next().expect("question line");
    assert!(!page.contains(question), "the question is not asked again");
    not_open(&pool, &chat).await;
    let mut db = pool.acquire().await.expect("db");
    let found = find_by_phone(&mut db, &vault(), &chat.number).await;
    assert_eq!(
        found.expect("find"),
        Some(chat.contact),
        "the contact the release reads"
    );
    drop(db);
    let after = kept(&pool, chat.request).await;
    for needle in ["Maria", "Sample"] {
        assert!(!after.contains(needle), "kept words hold {needle}: {after}");
    }
    assert!(
        after.contains("address_contact"),
        "the question answered: {after}"
    );
    assert_ne!(before, after);
    assert!(
        !after.contains(UPDATES_CLOSED),
        "step 11a still open: {after}"
    );
    let page = chat.say("Maria Sample's sink leaks").await;
    // D-6689, INT-041, D-5997: as by text, free words on the shown card close step 11a silently
    // and get no reply; the page echoes her words with her vault name removed.
    assert!(
        page.contains("You: [removed] sink leaks"),
        "her words echoed"
    );
    assert!(!page.contains(OURS), "no reply to free words on the card");
    for needle in ["Maria", "Sample"] {
        assert!(!page.contains(needle), "the page shows no {needle}");
    }
    assert_eq!(
        fields_set(&pool, chat.contact).await,
        "2",
        "a later message is no answer"
    );
    assert!(!page.contains(question), "nor after a later message");
    not_open(&pool, &chat).await;
    let asked = format!(
        "SELECT count(*)::text AS v FROM messaging.outbox WHERE '{}' = ANY(subject_ids) \
         AND template_id = '{NAME_ADDRESS_TEMPLATE}'",
        chat.request
    );
    assert_eq!(
        value(&pool, asked).await,
        "0",
        "asked on the page only, never by text"
    );
    let later = kept(&pool, chat.request).await;
    assert!(
        later.contains(UPDATES_CLOSED),
        "a later message is dispatch's answer to step 11a: {later}"
    );
    assert!(!later.contains("Maria"), "her vault name removed: {later}");
}

/// TD-INT-43 (INT-038, INT-027): an age under 13 typed while the question is open shows
/// INT-038's reply and deletes the chat session row with the request's data.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_43_an_age_under_13_deletes_the_session_row(pool: PgPool) {
    covered(&pool).await;
    let chat = Chat::verified(&pool, 2, true).await;
    ask(&pool, &chat).await;
    let page = chat.say("I'm 11-years-old").await;
    let reply = render(UNDER_18_TEMPLATE, Language::En, false, &[]).expect("template");
    let first = reply.body.split('\'').next().expect("its words");
    assert!(page.contains(first), "INT-038's reply on the page");
    let sessions = format!(
        "SELECT count(*)::text AS v FROM intake.web_chat_session WHERE contact_id = '{}'",
        chat.contact
    );
    assert_eq!(
        value(&pool, sessions).await,
        "0",
        "no session row retains her contact"
    );
    assert_eq!(
        fields_set(&pool, chat.contact).await,
        "0",
        "no answer stored"
    );
}

/// TD-INT-43 (TXT-031, INT-027): "LIST" typed while the question is open keeps its LIST path:
/// nothing goes to the vault and the question stays open.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_int_43_list_keeps_its_path_while_the_question_is_open(pool: PgPool) {
    covered(&pool).await;
    let chat = Chat::verified(&pool, 3, true).await;
    ask(&pool, &chat).await;
    let page = chat.say("LIST").await;
    assert!(page.contains(OURS), "LIST answered on the page (D-5848)");
    let mut db = pool.acquire().await.expect("db");
    assert!(
        name_address_open(&mut db, chat.contact)
            .await
            .expect("open")
    );
    drop(db);
    assert_eq!(
        fields_set(&pool, chat.contact).await,
        "0",
        "no name or address"
    );
    let after = kept(&pool, chat.request).await;
    assert!(!after.contains("address_contact"), "still open: {after}");
}

/// TD-AI-30 (AI-020, AI-003): a name she stated in an earlier chat turn is in no row web dispatch
/// stores for a later turn (D-6689); before the code a message is scrubbed with no vault name, as today.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_ai_30_a_stated_name_is_removed_from_a_later_turn(pool: PgPool) {
    covered(&pool).await;
    let chat = Chat::verified(&pool, 4, true).await;
    chat.say("86403").await;
    chat.say("my name is Dana").await;
    chat.say("Dana's sink leaks").await;
    let later = kept(&pool, chat.request).await;
    assert!(
        later.contains(LEAK_STEP),
        "the later turn is dispatch's step answer: {later}"
    );
    assert!(!later.contains("Dana"), "the stated name removed: {later}");
    let app = router(&pool).await;
    let (page, cookie) = send(&app, "GET", "", String::new()).await;
    let token = page.split("name=\"csrf\" value=\"").nth(1);
    let token = token.and_then(|r| r.split('"').next()).expect("token");
    let form = format!(
        "csrf={token}&chat={:032x}&message={}&g=&said=&step=message&words={}",
        0x0649_9999_u64,
        Uuid::new_v4(),
        encode("Dana's sink leaks")
    );
    let (page, _) = send(&app, "POST", &cookie, form).await;
    assert!(
        page.contains("You: Dana&#39;s sink leaks"),
        "no vault name before the code"
    );
}

/// T801: open the real HTTP code flow without artificially starting a job or using the SMS API.
async fn t801_browser(pool: &PgPool, words: &str, spanish: bool) -> (Chat, String) {
    let app = router_with_language(pool, spanish).await;
    let (page, cookie) = send(&app, "GET", "", String::new()).await;
    let token = page
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .expect("csrf");
    let chat = Chat {
        app,
        cookie,
        token: token.to_owned(),
        key: format!("{:032x}", 0x801_0001_u64),
        number: "+19285550143".to_owned(),
        contact: Uuid::nil(),
        request: Uuid::nil(),
    };
    chat.post("message", words).await;
    chat.post("number", words).await;
    let checked = chat.post("code", words).await;
    (chat, checked)
}

/// T801, D-5989 #24: the actual code POST shows the Spanish-off notice once and never texts.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t801_spanish_off_notice_on_code_post_once(pool: PgPool) {
    let words = "tengo una fuga debajo del fregadero de la cocina";
    let (chat, first) = t801_browser(&pool, words, false).await;
    // The hidden said field carries the same words for the next POST; it is not a second reply.
    let first = first
        .split("<ol>")
        .nth(1)
        .and_then(|html| html.split("</ol>").next())
        .expect("visible chat transcript");
    let template = askhava_intake::api::SPANISH_NOT_YET_TEMPLATE;
    let notice = render(template, Language::Es, false, &[]).expect("TXT-041");
    let line = notice.body.split('\'').next().expect("line");
    assert_eq!(first.matches(line).count(), 1);
    let retry = chat.post("code", words).await;
    assert_eq!(
        retry.matches(line).count(),
        0,
        "no new TXT-041 on a code retry"
    );
    let next = chat.say("la cocina").await;
    assert_eq!(
        next.matches(line).count(),
        0,
        "once per request: not shown again after the next turn"
    );
    let rows: i64 = value(
        &pool,
        "SELECT count(*)::text AS v FROM messaging.outbox".to_owned(),
    )
    .await
    .parse()
    .expect("outbox");
    assert_eq!(rows, 0);
}

/// TD-CON-36: Spanish-on uses Spanish, not the Spanish-off notice; no text is queued.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t801_spanish_on_code_post(pool: PgPool) {
    let words = "tengo una fuga debajo del fregadero de la cocina";
    let (chat, first) = t801_browser(&pool, words, true).await;
    let notice = render(
        askhava_intake::api::SPANISH_NOT_YET_TEMPLATE,
        Language::Es,
        false,
        &[],
    )
    .expect("TXT-041");
    let line = notice.body.split('\'').next().expect("line");
    assert!(!first.contains(line));
    let lang = format!(
        "SELECT c.language AS v FROM intake.conversation c JOIN intake.web_chat_session s ON s.conversation_id = c.id WHERE s.key_digest = sha256(convert_to('{}', 'UTF8'))",
        chat.key
    );
    assert_eq!(value(&pool, lang).await, "es");
    assert!(!chat.post("code", words).await.contains(line));
    assert_eq!(
        value(
            &pool,
            "SELECT count(*)::text AS v FROM messaging.outbox".to_owned()
        )
        .await,
        "0"
    );
}

/// Her text from the chat's number, received as a carrier text for the chat's open request.
async fn texted(pool: &PgPool, chat: &Chat, (words, spanish): (&str, bool)) {
    let mut db = pool.acquire().await.expect("db");
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact: chat.contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: Timestamp::now(),
    };
    let settings = IntakeSettings {
        spanish_conversations_on: spanish,
        ..IntakeSettings::default()
    };
    receive_text(&mut db, &SecretString::from(ID_SECRET), &text, settings)
        .await
        .expect("her text to the request");
    drop(db);
}

/// D-5997 ruling 5: her text to the chat's request makes the next turn's page the existing-text
/// screen; its line is `language`'s and the other language's is absent; nothing more is queued.
async fn existing_text_screen(pool: &PgPool, (words, spanish): (&str, bool), language: Language) {
    let (mut chat, _) = t801_browser(pool, words, spanish).await;
    let sql = format!(
        "SELECT contact_id::text AS v FROM intake.web_chat_session \
         WHERE key_digest = sha256(convert_to('{}', 'UTF8'))",
        chat.key
    );
    chat.contact = Uuid::parse_str(&value(pool, sql).await).expect("verified");
    texted(pool, &chat, (words, spanish)).await;
    let outbox = "SELECT count(*)::text AS v FROM messaging.outbox";
    let before = value(pool, outbox.to_owned()).await;
    let page = chat.say(words).await;
    let domain = askhava_core::api::brand().domain();
    let line = |language| {
        let line = render(EXISTING_TEXT_TEMPLATE, language, true, &[]).expect("line");
        line.body.split(domain).next().expect("words").to_owned()
    };
    let other = if language == Language::Es {
        Language::En
    } else {
        Language::Es
    };
    let lang = format!("id=\"chat-existing\" lang=\"{}\"", language_code(language));
    assert!(page.contains(&lang), "the line in its language: {page}");
    assert_eq!(
        page.matches(&line(language)).count(),
        1,
        "shown once: {page}"
    );
    assert!(!page.contains(&line(other)), "not the other language");
    assert!(page.contains(&format!("href=\"/help\">{domain}/help")));
    assert_eq!(
        value(pool, outbox.to_owned()).await,
        before,
        "a page line only"
    );
}

/// TD-CON-36, D-5997 ruling 5: an English chat gets the English line.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t801_existing_text_request_english(pool: PgPool) {
    existing_text_screen(&pool, (FIRST, false), Language::En).await;
}

/// TD-CON-36, D-5997 ruling 5: a Spanish chat with Spanish on gets the Spanish draft line.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t801_existing_text_request_spanish(pool: PgPool) {
    let words = "tengo una fuga debajo del fregadero de la cocina";
    existing_text_screen(&pool, (words, true), Language::Es).await;
}

/// TD-CON-36, D-5997 ruling 5: a Spanish chat with Spanish off gets the English line.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t801_existing_text_request_spanish_off(pool: PgPool) {
    let words = "tengo una fuga debajo del fregadero de la cocina";
    existing_text_screen(&pool, (words, false), Language::En).await;
}

/// Read only the job description, not the answer log, for the EDIT privacy check.
async fn description(pool: &PgPool, request: Uuid) -> String {
    value(pool, format!("SELECT string_agg(words, ' | ') AS v FROM quotes.job_description WHERE request_id = '{request}'")).await
}

/// INT-041, D-6689: prove a real rendered card reached EDIT, then retain each scrubbed turn.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t801_edit_keeps_words_without_vault_or_stated_names(pool: PgPool) {
    covered(&pool).await;
    let chat = Chat::verified(&pool, 5, true).await;
    ask(&pool, &chat).await;
    let page = chat.say(ANSWER).await;
    assert_eq!(fields_set(&pool, chat.contact).await, "2");
    assert!(
        page.split(OURS)
            .skip(1)
            .filter_map(|line| line.split_once("</li>"))
            .any(|(line, _)| line.contains("sink leaks")),
        "the job card is rendered on the page after the address"
    );
    // Step 11a follows the rendered card; settle the update choice before EDIT.
    chat.say("SKIP").await;
    enter_edit(&pool, &chat).await;
    let before = description(&pool, chat.request).await;
    chat.say("Maria Sample's sink leaks").await;
    let after = description(&pool, chat.request).await;
    assert_ne!(before, after);
    assert!(after.matches("sink leaks").count() > before.matches("sink leaks").count());
    assert!(!after.contains("Maria") && !after.contains("Sample"));
    chat.say("my name is Dana").await;
    enter_edit(&pool, &chat).await;
    let before = description(&pool, chat.request).await;
    chat.say("Dana's sink leaks").await;
    let after = description(&pool, chat.request).await;
    assert_ne!(before, after);
    assert!(after.matches("sink leaks").count() > before.matches("sink leaks").count());
    assert!(!after.contains("Dana") && !after.contains("Maria") && !after.contains("Sample"));
}

async fn enter_edit(pool: &PgPool, chat: &Chat) {
    chat.say("EDIT").await;
    let state = format!(
        "SELECT choice AS v FROM intake.intake_answer WHERE conversation_id = '{}' AND question_id LIKE 'card.%' ORDER BY answered_at DESC LIMIT 1",
        chat.request
    );
    assert_eq!(
        value(pool, state).await,
        "edit",
        "card must be in EDIT before the new words"
    );
}
