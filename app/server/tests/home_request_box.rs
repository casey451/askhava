//! T593 (WEB-009, WEB-012, CON-025, AI-021, A11Y-035, SEC-042, D-1515, D-3331, D-4098): the home
//! request box served by the assembled router against PostgreSQL. A hero `POST /request` (the
//! `words` field, no chat key) lands on the CON-025 start screen with her words in the chat box,
//! escaped and cut to `WORDS_MAX_CHARS`, writes no row in `intake`, `privacy`, `ai`, `messaging`,
//! `jobs` or `core`'s task table, and puts her words in no log line; a token-less or cross-site hero post
//! is refused (403); the hero post's answer and the three home paths are `no-store`; and `GET /`
//! holds every non-fixed home block of `docs/copy/site-copy.md` as today's market renders it, the
//! kicker read from `markets.yaml`. Fake words only: no name, phone or address.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_businesses::api::homeowner_texting_number;
use laftly_core::api::MIGRATOR;
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_intake::api::{
    ChatError, ChatSettings, Checked, CodeStep, IntakeError, chat_contact, check_code,
    check_code_replay, page_warned, send_code, start_chat,
};
use laftly_messaging::api::{Audience, Language, SendingNumber, switch_off, switch_on};
use laftly_ops::api::STREAM_KIND;
use laftly_privacy::api::Vault;
use laftly_server::{RouterParts, build_router, chat_codes::with_live_texting};
use laftly_site::api::{SitePages, WORDS_MAX_CHARS};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::postgres::PgConnection;
use sqlx::types::Uuid;
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const PRE: &str = "__Host-laftly-pre";
/// Fake job words with no name, number or address, and a marker no log line may hold.
const MARKER: &str = "fake-marker-t593 the pool pump hums but no water moves";
/// The three paths that answer with the home page (WEB-012).
const HOMES: [&str; 3] = ["/", "/categories", "/events"];
/// The schemas whose rows a hero post must not change, beside `core`'s task table ([`TASKS`]).
const SCHEMAS: [&str; 5] = ["intake", "privacy", "ai", "messaging", "jobs"];
/// `core`'s task table, as schema and table names.
const TASKS: (&str, &str) = ("core", "task");
/// The repository root, a run-time base; the site copy is `docs/copy/site-copy.md` under it.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// One answer: status, body, whether it is `no-store` and the pre-session cookie it set.
struct Reply {
    status: u16,
    text: String,
    no_store: bool,
    pre: Option<String>,
}

fn app(pool: &PgPool) -> Router {
    build_router(
        pool.clone(),
        Router::new(),
        RouterParts::from((None, None, None, None)),
    )
}

/// Sends `method` to `path` with `cookie`, `Sec-Fetch-Site: site` and `form`.
async fn send(
    app: &Router,
    (method, path): (&str, &str),
    (cookie, site): (&str, &str),
    form: &str,
) -> Reply {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", site)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(form.to_owned()))
        .expect("request");
    let at = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 93)), 40_000);
    request.extensions_mut().insert(ConnectInfo(at));
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status().as_u16();
    let control = response.headers().get(header::CACHE_CONTROL);
    let no_store = control.is_some_and(|v| v.to_str().is_ok_and(|v| v.contains("no-store")));
    let pre = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|c| c.to_str().ok()?.split(';').next().map(str::to_owned))
        .find(|pair| pair.starts_with(&format!("{PRE}=")));
    let body = to_bytes(response.into_body(), 1 << 21).await.expect("body");
    let text = String::from_utf8_lossy(&body).into_owned();
    Reply {
        status,
        text,
        no_store,
        pre,
    }
}

/// Opens home path `path`: its pre-session cookie pair, its request box's token and the page.
async fn opened(app: &Router, path: &str) -> (String, String, Reply) {
    let page = send(app, ("GET", path), ("", "same-origin"), "").await;
    let cookie = page.pre.clone().expect("a pre-session cookie");
    let token = page.text.split("name=\"csrf\" value=\"").nth(1);
    let token = token.and_then(|r| r.split('"').next()).expect("token");
    (cookie, token.to_owned(), page)
}

/// `raw` form-encoded: every byte but ASCII letters and digits as `%XX`.
fn encoded(raw: &str) -> String {
    raw.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The hero form: `csrf` (no field when `None`) and her words as `words`.
fn hero(csrf: Option<&str>, job: &str) -> String {
    let job = format!("words={}", encoded(job));
    csrf.map_or(job.clone(), |t| format!("csrf={t}&{job}"))
}

/// The text of the chat box (`chat-words`) in `html`, with HTML escapes undone.
fn chat_box(html: &str) -> String {
    let rest = html
        .split("id=\"chat-words\"")
        .nth(1)
        .expect("the chat box");
    let inner = rest.split_once('>').expect("its tag").1;
    let value = inner.split("</textarea>").next().expect("its end");
    // As a browser does, the first line break after the tag is dropped (L-0595).
    unescaped(value.strip_prefix('\n').unwrap_or(value))
}

fn unescaped(text: &str) -> String {
    [
        ("&lt;", "<"),
        ("&#60;", "<"),
        ("&gt;", ">"),
        ("&#62;", ">"),
        ("&quot;", "\""),
        ("&#34;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
        ("&#38;", "&"),
    ]
    .iter()
    .fold(text.to_owned(), |t, (from, to)| t.replace(from, to))
}

/// Every row count in the five schemas, by table (each count run by `query_to_xml`, so the SQL
/// is one checked statement), then the task table's ([`tasks`]).
async fn counts(pool: &PgPool) -> Vec<(String, i64)> {
    let schemas: Vec<String> = SCHEMAS.map(str::to_owned).to_vec();
    let rows = sqlx::query!(
        r#"SELECT (table_schema || '.' || table_name)::text AS "name!",
             (xpath('/row/n/text()', query_to_xml(
                 format('SELECT count(*) AS n FROM %I.%I', table_schema, table_name),
                 false, true, '')))[1]::text::bigint AS "n!"
           FROM information_schema.tables
           WHERE table_type = 'BASE TABLE' AND table_schema::text = ANY($1)
           ORDER BY 1"#,
        &schemas,
    )
    .fetch_all(pool)
    .await
    .expect("counts");
    assert!(rows.len() > 20, "the five schemas' tables were found");
    let mut all: Vec<(String, i64)> = rows.into_iter().map(|r| (r.name, r.n)).collect();
    all.push(("task table (not request log)".to_owned(), tasks(pool).await));
    all
}

/// The task table's rows other than OPS-011's request-log lines, which every request queues (route
/// template and status, never a body) from a background writer at its own pace.
async fn tasks(pool: &PgPool) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT (xpath('/row/n/text()', query_to_xml(
               format('SELECT count(*) AS n FROM %I.%I WHERE kind <> %L', $1::text, $2::text, $3::text),
               false, true, '')))[1]::text::bigint AS "n!""#,
        TASKS.0,
        TASKS.1,
        STREAM_KIND
    )
    .fetch_one(pool)
    .await
    .expect("tasks")
}

/// AI-021, A11Y-035, CON-025: a hero post writes no row, queues no task and lands on the start
/// screen (the consent text and the 18-or-older line above the chat box) with her words in the
/// chat box, escaped; a planted `<script>` comes back as text; one character over the maximum
/// comes back cut to it; the answer is `no-store` and sets no cookie beyond the pre-session one.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t593_hero_post_stores_nothing_and_fills_the_chat_box(pool: PgPool) {
    let app = app(&pool);
    let (cookie, token, _) = opened(&app, "/").await;
    let before = counts(&pool).await;
    let planted = format!("{MARKER} <script>alert(1)</script> & \"quotes\"");
    let reply = send(
        &app,
        ("POST", "/request"),
        (&cookie, "same-origin"),
        &hero(Some(&token), &planted),
    )
    .await;
    assert_eq!(reply.status, 200);
    assert!(reply.no_store, "the hero post's answer is no-store");
    assert!(
        reply.pre.is_none(),
        "no new cookie: the pre-session one is already set"
    );
    assert_eq!(
        counts(&pool).await,
        before,
        "no row written, no task queued"
    );
    assert_eq!(chat_box(&reply.text), planted);
    assert!(!reply.text.contains("<script>alert"), "the script is text");
    let brand = laftly_core::api::brand().display_name();
    let age = reply
        .text
        .find(&format!("You must be 18 or older to use {brand}."));
    let chat = reply.text.find("id=\"chat-words\"").expect("chat box");
    assert!(
        age.is_some_and(|at| at < chat),
        "the 18-or-older line is above the chat box"
    );
    assert!(
        reply
            .text
            .find("data-fixed=\"WEB-014\"")
            .is_some_and(|at| at < chat),
        "consent first"
    );
    assert!(
        reply
            .text
            .contains(&format!("maxlength=\"{WORDS_MAX_CHARS}\""))
    );
    let long = "a".repeat(WORDS_MAX_CHARS + 1);
    let cut = send(
        &app,
        ("POST", "/request"),
        (&cookie, "same-origin"),
        &hero(Some(&token), &long),
    )
    .await;
    assert_eq!(
        chat_box(&cut.text),
        "a".repeat(WORDS_MAX_CHARS),
        "cut to the maximum"
    );
    assert_eq!(counts(&pool).await, before, "still no row");
}

/// SEC-042, WEB-012: a token-less and a cross-site hero post are refused (403, no words back);
/// a hero post from `/categories` lands on the start screen like one from `/`.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t593_hero_post_needs_its_token_and_works_from_old_paths(pool: PgPool) {
    let app = app(&pool);
    let (cookie, token, _) = opened(&app, "/").await;
    for (case, form, site) in [
        ("token-less", hero(None, MARKER), "same-origin"),
        ("cross-site", hero(Some(&token), MARKER), "cross-site"),
    ] {
        let reply = send(&app, ("POST", "/request"), (&cookie, site), &form).await;
        assert_eq!(reply.status, 403, "{case}");
        assert!(!reply.text.contains(MARKER), "{case}: no words back");
    }
    let (cookie, token, _) = opened(&app, "/categories").await;
    let reply = send(
        &app,
        ("POST", "/request"),
        (&cookie, "same-origin"),
        &hero(Some(&token), MARKER),
    )
    .await;
    assert_eq!(reply.status, 200);
    assert_eq!(chat_box(&reply.text), MARKER);
}

/// The text of every log event and span field captured.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl Lines {
    fn push(&self, line: String) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line);
    }

    fn all(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The binary's one global subscriber, installed on first use. A global one, not a thread's
/// default: a callsite another test's thread registers first would otherwise stay cached as
/// "never" for this thread. Every test of this file posts only fake words, and none may log them.
fn captured() -> Lines {
    static LINES: OnceLock<Lines> = OnceLock::new();
    LINES
        .get_or_init(|| {
            let lines = Lines::default();
            tracing::subscriber::set_global_default(lines.clone()).expect("one global subscriber");
            lines
        })
        .clone()
}

/// One event's or span's fields as text.
#[derive(Default)]
struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl tracing::Subscriber for Lines {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        let mut fields = Fields::default();
        span.record(&mut fields);
        self.push(fields.0);
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        let mut fields = Fields::default();
        values.record(&mut fields);
        self.push(fields.0);
    }

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        self.push(fields.0);
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

/// PRIV-016, AI-021: under a captured subscriber, the marker posted through the hero form, a
/// token-less post and a cross-site post appears in no log line (the refusals did log).
#[sqlx::test(migrator = "MIGRATOR")]
async fn t593_her_words_reach_no_log_line(pool: PgPool) {
    let lines = captured();
    let app = app(&pool);
    let (cookie, token, _) = opened(&app, "/").await;
    let posts = [
        (hero(Some(&token), MARKER), "same-origin", 200),
        (hero(None, MARKER), "same-origin", 403),
        (hero(Some(&token), MARKER), "cross-site", 403),
    ];
    for (form, site, status) in posts {
        let reply = send(&app, ("POST", "/request"), (&cookie, site), &form).await;
        assert_eq!(reply.status, status, "{site}");
    }
    let all = lines.all();
    assert!(!all.is_empty(), "the subscriber captured the requests");
    let marker = MARKER.split(' ').next().expect("marker word");
    for line in &all {
        assert!(!line.contains(marker), "her words in a log line: {line}");
        assert!(
            !line.contains(&encoded(MARKER)),
            "her encoded words in a log line: {line}"
        );
    }
}

/// The page's text: tags dropped, escapes undone, whitespace collapsed.
fn page_text(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    let text = unescaped(&text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every line of every `## Home ·` block of the site copy not marked `fixed`.
fn home_lines() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let copy = std::fs::read_to_string(std::path::Path::new(ROOT).join("docs/copy/site-copy.md"))
        .expect("site copy");
    for line in copy.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            let home = head.starts_with("Home ·") && !head.contains("fixed)");
            current = home.then(|| head.to_owned());
        } else if let (Some(head), Some(copy)) = (&current, line.strip_prefix("> ")) {
            out.push((head.clone(), copy.trim().to_owned()));
        }
    }
    out
}

/// WEB-012, D-3331, D-4098, D-1515: `/`, `/categories` and `/events` are `no-store`; `GET /`
/// holds every non-fixed home block verbatim as today's market renders it, the kicker reads the
/// market's name and state from `markets.yaml`, and the October 28 draft is gone.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t593_home_paths_are_no_store_and_hold_the_copy(pool: PgPool) {
    let app = app(&pool);
    for path in HOMES {
        let page = send(&app, ("GET", path), ("", "same-origin"), "").await;
        assert_eq!(page.status, 200, "{path}");
        assert!(page.no_store, "{path} is no-store");
    }
    let (_, _, page) = opened(&app, "/").await;
    let text = page_text(&page.text);
    let lines = home_lines();
    assert!(lines.len() >= 15, "the home blocks were read");
    for (head, copy) in lines {
        assert!(text.contains(&copy), "{head}: {copy}");
    }
    let markets = laftly_catalog::api::markets().expect("markets");
    let market = markets.markets().first().expect("one market");
    let state = market.state_name.as_deref().expect("state_name");
    let kicker = format!("<p class=\"kicker\">{}, {state}</p>", market.name);
    assert!(page.text.contains(&kicker), "the kicker from markets.yaml");
    for gone in [
        "For homes in Lake Havasu City",
        "Get quotes from Havasu businesses without giving out your number.",
    ] {
        assert!(!text.contains(gone), "{gone}");
    }
}

fn fake_texting(at: Timestamp) -> (Option<SendingNumber>, Option<Timestamp>) {
    (
        Some(SendingNumber::parse("+19285550100").expect("fake number")),
        Some(at),
    )
}

/// TD-CON-10, T593: a hero form issued before launch cannot carry words or create records live.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t866_live_hero_post_and_message_write_nothing(pool: PgPool) {
    let owner = Uuid::new_v4();
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("connection");
    switch_off(&mut db, Audience::Homeowner, (owner, now))
        .await
        .expect("off");
    let (number, launch) = fake_texting(now);
    let pages = SitePages::default().with_homeowner_texting(number.clone(), launch);
    let keys = with_live_texting(None, (number, launch));
    let parts = RouterParts::from((None, None, None, None))
        .with_site_pages(pages)
        .with_chat_codes(keys);
    let app = build_router(pool.clone(), Router::new(), parts);
    let (cookie, token, _) = opened(&app, "/").await;
    switch_on(&mut db, Audience::Homeowner, (owner, Timestamp::now()))
        .await
        .expect("on");
    drop(db);
    let before = counts(&pool).await;
    let carry = hero(Some(&token), MARKER);
    let chat = format!(
        "csrf={token}&chat=0123456789abcdef0123456789abcdef&message={}&step=message&words=parar",
        Uuid::new_v4()
    );
    for form in [carry, chat] {
        let reply = send(&app, ("POST", "/request"), (&cookie, "same-origin"), &form).await;
        assert_eq!(reply.status, 200);
        assert!(reply.no_store);
        for stale in [
            MARKER,
            "name=\"number\"",
            "name=\"code\"",
            "name=\"said\"",
            "id=\"chat-words\"",
        ] {
            assert!(!reply.text.contains(stale));
        }
    }
    assert_eq!(
        counts(&pool).await,
        before,
        "no request, consent, suppression, vault or outbox row"
    );
}

/// Verify fake: its check commits the switch on a separate connection before answering.
struct FlipCode {
    pool: PgPool,
    owner: Uuid,
    launch: Timestamp,
    checks: AtomicUsize,
    sends: AtomicUsize,
    flip: bool,
}

impl CodeStep for FlipCode {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    async fn live_number(&self, db: &mut PgConnection) -> Result<Option<String>, ChatError> {
        homeowner_texting_number(db, fake_texting(self.launch), Timestamp::now())
            .await
            .map_err(|_| IntakeError::Database.into())
    }
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    async fn check(&self, _: &SecretString, _: &str) -> Result<bool, ChatError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        if self.flip {
            let mut db = self
                .pool
                .acquire()
                .await
                .map_err(|_| IntakeError::Database)?;
            switch_on(&mut db, Audience::Homeowner, (self.owner, Timestamp::now()))
                .await
                .map_err(|_| IntakeError::Database)?;
        }
        Ok(true)
    }
}

fn fake_vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x36), &key(0x63), &url).expect("fake vault")
}

/// D-5989: a successful Verify answer is not authorization to open after the switch flips.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t866_switch_during_verify_refuses_open_and_future_vendor_calls(pool: PgPool) {
    let now = Timestamp::now();
    let code = FlipCode {
        pool: pool.clone(),
        owner: Uuid::new_v4(),
        launch: now,
        checks: AtomicUsize::new(0),
        sends: AtomicUsize::new(0),
        flip: true,
    };
    let mut db = pool.acquire().await.expect("connection");
    switch_off(&mut db, Audience::Homeowner, (code.owner, now))
        .await
        .expect("off");
    let key = SecretString::from("0123456789abcdef0123456789abcdef".to_owned());
    let number = SecretString::from("+19285550101".to_owned());
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let vault = fake_vault();
    start_chat(&mut db, &key, None, now).await.expect("session");
    assert_eq!(
        send_code(&mut db, (&vault, &code), &key, &number, now).await,
        Ok(true)
    );
    let before = counts(&pool).await;
    let settings = ChatSettings {
        language: Language::En,
        settings: IntakeSettings::default(),
        ip: None,
    };
    let parts = (&secret, &vault, &code);
    let at = (settings, now);
    let result = check_code_replay(&mut db, parts, &key, (&number, "123456", None), at).await;
    assert!(matches!(result, Err(ChatError::TextingLive)));
    assert_eq!(
        check_code(&mut db, parts, &key, (&number, "123456"), at).await,
        Err(ChatError::TextingLive)
    );
    assert_eq!(
        send_code(&mut db, (&vault, &code), &key, &number, now).await,
        Err(ChatError::TextingLive)
    );
    assert_eq!(code.checks.load(Ordering::SeqCst), 1);
    assert_eq!(code.sends.load(Ordering::SeqCst), 1);
    assert_eq!(chat_contact(&mut db, &key).await.expect("contact"), None);
    let after = counts(&pool).await;
    let without_switch = |rows: Vec<(String, i64)>| {
        rows.into_iter()
            .filter(|(name, _)| name != "messaging.mode_state")
            .collect::<Vec<_>>()
    };
    // PRIV-032, D-7676: only the mark "typed, not proven" goes, for Verify did accept the code.
    let proven = |rows: Vec<(String, i64)>| {
        let unmarked = |(name, n): (String, i64)| {
            let marks = i64::from(name == "privacy.typed_contact");
            (name, n - marks)
        };
        rows.into_iter().map(unmarked).collect::<Vec<_>>()
    };
    assert_eq!(proven(without_switch(before)), without_switch(after));
}

/// A verified chat session whose homeowner texting went live after the code: the router, the
/// pre-session cookie, its token, the chat key and the verified request.
struct LiveVerified {
    app: Router,
    cookie: String,
    token: String,
    chat: &'static str,
    request: Uuid,
}

/// D-6929: bind `chat` to this browser through the route's first message, before the steps.
async fn bind(app: &Router, (cookie, token): (&str, &str), chat: &str) {
    let first = format!(
        "csrf={token}&chat={chat}&message={}&step=message&words=my+sink+leaks",
        Uuid::new_v4()
    );
    let _bound = send(app, ("POST", "/request"), (cookie, "same-origin"), &first).await;
}

async fn verified_then_live(pool: &PgPool) -> LiveVerified {
    let now = Timestamp::now();
    let code = FlipCode {
        pool: pool.clone(),
        owner: Uuid::new_v4(),
        launch: now,
        checks: AtomicUsize::new(0),
        sends: AtomicUsize::new(0),
        flip: false,
    };
    let mut db = pool.acquire().await.expect("connection");
    switch_off(&mut db, Audience::Homeowner, (code.owner, now))
        .await
        .expect("off");
    let parts = RouterParts::from((None, None, None, None))
        .with_chat_codes(with_live_texting(None, fake_texting(now)));
    let app = build_router(pool.clone(), Router::new(), parts);
    let (cookie, token, _) = opened(&app, "/request").await;
    let chat = "0123456789abcdef0123456789abcdef";
    let key = SecretString::from(chat.to_owned());
    let number = SecretString::from("+19285550101".to_owned());
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let vault = fake_vault();
    bind(&app, (&cookie, &token), chat).await;
    start_chat(&mut db, &key, None, now).await.expect("session");
    assert_eq!(
        send_code(&mut db, (&vault, &code), &key, &number, now).await,
        Ok(true)
    );
    let settings = ChatSettings {
        language: Language::En,
        settings: IntakeSettings::default(),
        ip: None,
    };
    let parts = (&secret, &vault, &code);
    let checked = check_code(&mut db, parts, &key, (&number, "123456"), (settings, now)).await;
    let Ok(Checked::Verified(request, _)) = checked else {
        panic!("verified: {checked:?}");
    };
    switch_on(&mut db, Audience::Homeowner, (code.owner, Timestamp::now()))
        .await
        .expect("on");
    LiveVerified {
        app,
        cookie,
        token,
        chat,
        request,
    }
}

impl LiveVerified {
    async fn say(&self, words: &str) -> Reply {
        let form = format!(
            "csrf={}&chat={}&message={}&step=message&words={words}",
            self.token,
            self.chat,
            Uuid::new_v4()
        );
        let page = send(
            &self.app,
            ("POST", "/request"),
            (&self.cookie, "same-origin"),
            &form,
        )
        .await;
        assert_eq!(page.status, 200);
        assert!(!page.text.contains("name=\"number\"") && !page.text.contains("name=\"code\""));
        page
    }
}

fn count(rows: &[(String, i64)], table: &str) -> i64 {
    rows.iter().find(|(n, _)| n == table).expect("table").1
}

/// TD-CON-36: the switched verified page can list only its bound contact, without another text.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t866_verified_stop_remains_reachable(pool: PgPool) {
    let live = verified_then_live(&pool).await;
    let before = counts(&pool).await;
    let page = live.say("STOP").await;
    assert!(page.text.contains("unsubscribed") && page.text.contains("Stop texts"));
    let after = counts(&pool).await;
    assert!(count(&after, "messaging.suppression") > count(&before, "messaging.suppression"));
    for table in ["messaging.outbox", "intake.conversation"] {
        assert_eq!(count(&before, table), count(&after, table));
    }
}

/// The rows of `table` (schema, name) whose `column` is the request `id` and that meet `filter`,
/// a fixed condition, each count run by `query_to_xml` like [`tasks`].
async fn rows_for(pool: &PgPool, table: (&str, &str), column: &str, id: Uuid, filter: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT (xpath('/row/n/text()', query_to_xml(
               format('SELECT count(*) AS n FROM %I.%I WHERE %I = %L::uuid AND %s',
                      $1::text, $2::text, $3::text, $4::uuid::text, $5::text),
               false, true, '')))[1]::text::bigint AS "n!""#,
        table.0,
        table.1,
        column,
        id,
        filter
    )
    .fetch_one(pool)
    .await
    .expect("count")
}

/// The closed, under-18-audit and answer counts for the request `id` (INT-038).
async fn under_13_counts(pool: &PgPool, id: Uuid) -> (i64, i64, i64) {
    let closed = ("intake", "conversation");
    let audit = ("ops", "audit_log");
    let answers = ("intake", "intake_answer");
    (
        rows_for(pool, closed, "id", id, "closed_at IS NOT NULL").await,
        rows_for(
            pool,
            audit,
            "subject_id",
            id,
            "action = 'intake.under_18_closed'",
        )
        .await,
        rows_for(pool, answers, "conversation_id", id, "true").await,
    )
}

/// INT-038, TD-CON-10 (D-5989 #13): a verified session that states an age under 13 after texting
/// went live gets the age reply and its request is closed, audited and its answers purged; no text.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t866_live_verified_under_13_closes_and_purges(pool: PgPool) {
    let live = verified_then_live(&pool).await;
    let outbox = count(&counts(&pool).await, "messaging.outbox");
    let page = live.say("I+am+12+years+old").await;
    assert!(page.text.contains("18"), "the INT-038 reply is shown");
    let (closed, audit, answers) = under_13_counts(&pool, live.request).await;
    assert_eq!(
        (closed, audit, answers),
        (1, 1, 0),
        "closed, audited and purged"
    );
    assert_eq!(count(&counts(&pool).await, "messaging.outbox"), outbox);
}

/// INT-004, TD-CON-10 (D-5989 #13): a verified session's 911-list message after texting went
/// live shows the INT-004 words and places the page-warned SAFE hold; no text is queued.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t866_live_verified_911_places_the_hold(pool: PgPool) {
    let live = verified_then_live(&pool).await;
    let mut db = pool.acquire().await.expect("connection");
    assert!(!page_warned(&mut db, live.request).await.expect("warned"));
    let outbox = count(&counts(&pool).await, "messaging.outbox");
    let page = live.say("I+smell+gas+in+the+kitchen").await;
    assert!(page.text.contains("911"), "the INT-004 words are shown");
    assert!(page_warned(&mut db, live.request).await.expect("warned"));
    assert_eq!(count(&counts(&pool).await, "messaging.outbox"), outbox);
}
