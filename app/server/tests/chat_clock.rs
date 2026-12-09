//! T692, D-6925, D-6957 (INT-050, D-5836): the web chat stamps its turns on the web binary's
//! composed clock. Through `build_router_with_clock` on a stopped clock 3 days ahead of system
//! time, a verified chat driven to its card stamps the number step's `code_sent_at`, the code
//! step's `web_chat` consent record and every turn's inbox time (each stored answer's
//! `answered_at`) at that instant and queues `intake.page_card_timer` due 30 minutes after it
//! (INT-050: the wait starts at the card's render); through `build_router` the same chat stamps
//! system time. Fake data only: 555-01xx numbers, a made-up name and street; the setup follows
//! `web_chat_after_code.rs`.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use askhava_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use askhava_core::api::{Clock, Environment, MIGRATOR, ManualClock, Settings};
use askhava_intake::api::rules::Settings as IntakeSettings;
use askhava_licensing::api::{ROC_HEADER, check_license, import_roc_list};
use askhava_ops::api::Actor;
use askhava_privacy::api::Vault;
use askhava_server::chat_codes::chat_keys;
use askhava_server::inbound_text::Webhooks;
use askhava_server::{RouterParts, build_router, build_router_with_clock};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

const HOST: &str = "askhava.test";
const PRE: &str = "__Host-askhava-pre";
const APPROVED: &str = r#"{"sid":"VE00000000000000000000000000000692","valid":true}"#;
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-0692";
const ROC_NUMBER: &str = "ROC900692";
const OURS: &str = "<li class=\"said-ours\">";
/// INT-050: the card's wait, in seconds.
const CARD_WAIT: i64 = 30 * 60;

fn vault_key(b: u8) -> String {
    format!("1:{}", STANDARD.encode([b; 32]))
}

fn vault() -> Vault {
    let url = SecretString::from("postgres://fake@127.0.0.1:1/none".to_owned());
    let key = |b| SecretString::from(vault_key(b));
    Vault::new(&key(0x49), &key(0x64), &url).expect("vault")
}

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

/// The assembled router with the chat's code keys over a fake Verify that approves every code;
/// on `clock` through `build_router_with_clock`, else through `build_router`.
async fn router(pool: &PgPool, clock: Option<Arc<dyn Clock>>) -> Router {
    askhava_server::catalog_start::store_catalog(pool)
        .await
        .expect("catalog");
    let verify_url = fake_verify().await;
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
        ("ASKHAVA_TWILIO_VERIFY_BASE_URL", &verify_url),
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
    let hooks = Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(Timestamp::now())),
        public_base: "https://hooks.example.test".to_owned(),
        auth_token: SecretString::from("fake_twilio_auth_token"),
        id_secret: SecretString::from(ID_SECRET.to_owned()),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    });
    let parts = RouterParts::from((Some(hooks), None, None, None)).with_chat_codes(keys);
    match clock {
        Some(clock) => build_router_with_clock(pool.clone(), Router::new(), parts, clock),
        None => build_router(pool.clone(), Router::new(), parts),
    }
}

/// One active, welcomed R-37 business serving Lake Havasu City and ticking leak repair.
async fn covered(pool: &PgPool) {
    let mut db = pool.acquire().await.expect("db");
    askhava_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let now = Timestamp::now();
    let roc = format!("{ROC_HEADER}\n{ROC_NUMBER},R-37,Active,2012-05-01\n");
    let day = now.to_zoned(jiff::tz::TimeZone::UTC).date();
    import_roc_list(&mut db, day, &roc).await.expect("roc list");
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
    apply(&mut db, b, Event::Checked(ok), Actor::System, now)
        .await
        .expect("active");
    request_welcome(&mut db, b, now).await.expect("welcome");
    welcome_sent(&mut db, b, now).await.expect("sent");
    let name = ("Sample Pipe Two LLC", None);
    save_business_name(&mut db, b, name, None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    let towns = set_towns(&mut db, b, &["lake_havasu_city"], actor).await;
    towns.expect("towns");
    let choice = JobTypeChoice::new("plumbing_repair", "leak repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(&mut db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
}

/// One browser's chat on `app`: its cookie and CSRF token.
struct Chat {
    app: Router,
    cookie: String,
    token: String,
}

impl Chat {
    async fn send(&self, method: &str, cookie: &str, form: String) -> (String, String) {
        let mut request = Request::builder()
            .method(method)
            .uri("/request")
            .header(header::HOST, HOST)
            .header("sec-fetch-site", "same-origin")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::COOKIE, cookie)
            .body(Body::from(form))
            .expect("request");
        let at = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 92)), 40_000);
        request.extensions_mut().insert(ConnectInfo(at));
        let response = self.app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status().as_u16(), 200, "status");
        let pre = response.headers().get_all(header::SET_COOKIE).iter();
        let pre = pre
            .filter_map(|c| c.to_str().ok()?.split(';').next().map(str::to_owned))
            .find(|pair| pair.starts_with(&format!("{PRE}=")))
            .unwrap_or_default();
        let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
        (String::from_utf8_lossy(&body).into_owned(), pre)
    }

    async fn post(&self, step: &str, words: &str) -> String {
        let said = if step == "code" {
            encode(&format!("you {words}"))
        } else {
            String::new()
        };
        let form = format!(
            "csrf={}&chat={:032x}&message={}&g=&said={said}&step={step}&words={}&number={}&code=123456",
            self.token,
            0x0692_u64,
            Uuid::new_v4(),
            encode(words),
            encode("+19285550192"),
        );
        self.send("POST", &self.cookie.clone(), form).await.0
    }

    /// Opens the page, verifies with a fake number and code and answers up to the card.
    async fn to_card(app: Router) -> String {
        let mut chat = Self {
            app,
            cookie: String::new(),
            token: String::new(),
        };
        let (page, cookie) = chat.send("GET", "", String::new()).await;
        let token = page.split("name=\"csrf\" value=\"").nth(1);
        chat.token = token
            .and_then(|r| r.split('"').next())
            .expect("token")
            .to_owned();
        chat.cookie = cookie;
        let first = "my kitchen sink leaks under the cabinet";
        for step in ["message", "number", "code"] {
            chat.post(step, first).await;
        }
        chat.post("message", "86403").await;
        let mut page = chat.post("message", "2").await;
        let mut answer = "leak repair";
        for _ in 0..12 {
            if page.contains("id=\"chat-photo-title\"") {
                break;
            }
            let previous = last_reply(&page).map(str::to_owned);
            page = chat.post("message", answer).await;
            answer = match (previous.as_deref() == last_reply(&page), answer) {
                (true, "1") => "not sure",
                (true, "not sure") => "under the kitchen sink",
                _ => "1",
            };
        }
        chat.post("message", "no").await;
        chat.post("message", "Jamie Sample, 42 Sample St").await
    }
}

fn encode(words: &str) -> String {
    let byte = |b: u8| match b {
        b' ' => "+".to_owned(),
        b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
        b => format!("%{b:02X}"),
    };
    words.bytes().map(byte).collect()
}

fn last_reply(page: &str) -> Option<&str> {
    page.rsplit_once(OURS)?
        .1
        .split_once("</li>")
        .map(|(line, _)| line)
}

/// The one text value of `sql` through `query_to_xml`, as `web_chat_after_code.rs` reads.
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

/// The chat's stamps in whole seconds: the number step's `code_sent_at`, the `web_chat` consent
/// record, the earliest and latest answer stamped with a turn's inbox time and the page card timer's due time.
async fn stamps(pool: &PgPool) -> [i64; 5] {
    let epoch = |e: &str| format!("SELECT floor(extract(epoch FROM {e}))::bigint::text AS v");
    let sqls = [
        format!(
            "{} FROM intake.web_chat_session",
            epoch("max(code_sent_at)")
        ),
        format!(
            "{} FROM intake.consent_record WHERE channel = 'web_chat'",
            epoch("max(consented_at)")
        ),
        format!("{} FROM intake.intake_answer", epoch("min(answered_at)")),
        format!("{} FROM intake.intake_answer", epoch("max(answered_at)")),
        format!(
            "{} FROM core.task WHERE kind = 'intake.page_card_timer'",
            epoch("max(run_at)")
        ),
    ];
    let mut out = [0; 5];
    for (slot, sql) in out.iter_mut().zip(sqls) {
        let v = value(pool, sql.clone()).await;
        *slot = v
            .parse()
            .unwrap_or_else(|_| panic!("no stamp for {sql}: {v:?}"));
    }
    out
}

/// D-6925: on the composed clock every stamp is its instant and the card is due 30 minutes on.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t692_the_chat_stamps_the_composed_clock(pool: PgPool) {
    covered(&pool).await;
    let at = Timestamp::now() + SignedDuration::from_hours(72);
    let app = router(&pool, Some(Arc::new(ManualClock::new(at)))).await;
    Chat::to_card(app).await;
    let s = at.as_second();
    assert_eq!(
        stamps(&pool).await,
        [s, s, s, s, s + CARD_WAIT],
        "composed stamps"
    );
}

/// D-6925: through `build_router` (system clock) the same chat stamps system time.
#[sqlx::test(migrator = "MIGRATOR")]
async fn t692_the_release_router_stamps_system_time(pool: PgPool) {
    covered(&pool).await;
    let before = Timestamp::now().as_second();
    Chat::to_card(router(&pool, None).await).await;
    let after = Timestamp::now().as_second();
    let [sent, consented, first, last, due] = stamps(&pool).await;
    for (name, stamp) in [
        ("sent", sent),
        ("consent", consented),
        ("first", first),
        ("last", last),
    ] {
        assert!(
            (before..=after).contains(&stamp),
            "{name} {stamp} in {before}..={after}"
        );
    }
    assert!(first <= last, "answer order");
    let due = due - CARD_WAIT;
    assert!(
        (last..=after).contains(&due),
        "card due {due} after the last turn"
    );
}
