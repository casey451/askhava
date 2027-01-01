//! TD-SEC-74 (SEC-014, SEC-040; T646, D-4292, D-4880): the web chat's new-request limit is keyed
//! on the client IP `portals::api::security_event_client` reads from the edge's header, never on
//! the socket peer. The assembled router is served with connect info from one peer address (the
//! host's edge), under the client-IP policy as the app sets it: no `configure_security_events`
//! call here, so the default policy reads `core::api::DEFAULT_CLIENT_IP_HEADER` (`x-real-ip`),
//! as `main` does with `LAFTLY_CLIENT_IP_HEADER` unset. Each chat runs its job message, number
//! and code steps against a local fake Verify that approves every code. Verified chats from
//! eleven different clients all open; ten from one client open and its eleventh is refused with
//! the new-request limit's answer. D-7638 (L-1935): code sends are counted per number and
//! per client across chats, so a new chat buys no new codes. Fake data only: 555-01xx numbers,
//! documentation-range IPs.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, Uri, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laftly_core::api::{DEFAULT_CLIENT_IP_HEADER, MIGRATOR, Settings};
use laftly_portals::api::{
    CHAT_CODE_SENDS_PER_IP_AND_NUMBER, CHAT_CODE_SENDS_PER_NUMBER, CODE_SENDS_PER_IP,
};
use laftly_server::chat_codes::chat_keys;
use laftly_server::{RouterParts, build_router};
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

#[path = "support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

const HOST: &str = "laftly.test";
const PATH: &str = "/request";
const PRE: &str = "__Host-laftly-pre";
/// The one socket peer every request comes from: the host's edge (documentation range).
const EDGE: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
/// Fake job words with no name, number or address.
const WORDS: &str = "the+kitchen+sink+drips+under+the+cabinet";
/// The fake Verify's answer to a send and to a check of [`RIGHT`].
const APPROVED: &str = r#"{"sid":"VE00000000000000000000000000000074","valid":true}"#;
/// Its answer to a check of any code but [`RIGHT`].
const DENIED: &str = r#"{"sid":"VE00000000000000000000000000000074","valid":false}"#;
/// The one right code, and a wrong one.
const RIGHT: &str = "123456";
const WRONG: &str = "654321";
/// The page's answers to a code send and a code try past their limits.
const NO_CODE: &str = "send codes right now";
const TOO_MANY: &str = "Too many tries";
/// The page's answer for an opened request, and the new-request limit's refusal (escape-free).
const OPENED: &str = "got your request";
const REFUSED: &str = "take new requests right now";

/// How often the fake Verify was asked to send a code.
#[derive(Clone, Default)]
struct Asked {
    sends: Arc<AtomicUsize>,
}

/// The assembled router with the chat's code keys over a fake Verify, and its one cookie pair
/// and token.
struct World {
    asked: Asked,
    app: Router,
    cookie: String,
    token: String,
}

/// A fake Verify on a loopback port that approves every send and [`RIGHT`] alone, counting the sends
/// in `asked`; its base URL.
async fn fake_verify(asked: Asked) -> String {
    let verify = Router::new().fallback(move |uri: Uri, body: String| {
        let asked = asked.clone();
        async move {
            let check = uri.path().ends_with("VerificationCheck");
            asked.sends.fetch_add(usize::from(!check), Ordering::SeqCst);
            let right = !check || body.contains(RIGHT);
            let answer = if right { APPROVED } else { DENIED };
            ([(header::CONTENT_TYPE, "application/json")], answer)
        }
    });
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

/// Dev settings with the vault, `ID_SECRET` and Twilio Verify at `verify`. Fake values.
fn pairs(verify: &str) -> Vec<(String, String)> {
    let fixed = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-not-a-real-key-0074",
        ),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", verify),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
    ];
    let keys = [
        ("VAULT_KEY", vault_key(0x51)),
        ("VAULT_INDEX_KEY", vault_key(0x52)),
    ];
    fixed
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .chain(keys.into_iter().map(|(k, v)| (k.to_owned(), v)))
        .collect()
}

async fn world(pool: &PgPool) -> World {
    let asked = Asked::default();
    let pairs = pairs(&fake_verify(asked.clone()).await);
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let keys = chat_keys(&settings, pairs).expect("chat keys");
    assert!(keys.is_some(), "the chat's code keys are configured");
    let parts = RouterParts::from((None, None, None, None)).with_chat_codes(keys);
    let app = build_router(pool.clone(), Router::new(), parts);
    let page = send(&app, "GET", "", "", None).await;
    let cookie = page.1.expect("a pre-session cookie");
    let token = page.0.split("name=\"csrf\" value=\"").nth(1);
    let token = token.and_then(|rest| rest.split('"').next());
    World {
        asked,
        app,
        cookie,
        token: token.expect("token").to_owned(),
    }
}

/// Sends `method` to `/request` from the one edge peer with `cookie`, `form` and, when given,
/// `client` in the edge's client-IP header: the page and the pre-session cookie it set.
async fn send(
    app: &Router,
    method: &str,
    cookie: &str,
    form: &str,
    client: Option<IpAddr>,
) -> (String, Option<String>) {
    let mut request = Request::builder()
        .method(method)
        .uri(PATH)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", "same-origin")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie);
    if let Some(client) = client {
        request = request.header(DEFAULT_CLIENT_IP_HEADER, client.to_string());
    }
    let mut request = request.body(Body::from(form.to_owned())).expect("request");
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::new(EDGE, 40_000)));
    let response = app.clone().oneshot(request).await.expect("response");
    assert!(response.status().as_u16() < 400, "{}", response.status());
    let pre = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|c| c.to_str().ok()?.split(';').next().map(str::to_owned))
        .find(|pair| pair.starts_with(&format!("{PRE}=")));
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (String::from_utf8_lossy(&body).into_owned(), pre)
}

/// Chat `n` from `client`: its job message, its fake number (555-01xx) and a code; the last page.
async fn chat(w: &World, n: u16, client: IpAddr) -> String {
    let key = format!("{:032x}", 0x7400 + u32::from(n));
    let number = format!("928555{:04}", 100 + n);
    let mut page = String::new();
    for (i, step) in ["message", "number", "code"].into_iter().enumerate() {
        let message = format!("00000000-0000-4000-8000-0000{:04}{:04}", n, i);
        let form = format!(
            "csrf={}&chat={key}&message={message}&g=&said=&step={step}&words={WORDS}\
             &number={number}&code=123456",
            w.token
        );
        page = send(&w.app, "POST", &w.cookie, &form, Some(client)).await.0;
    }
    page
}

/// Client `n` in a documentation range, never the edge.
fn client(n: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(198, 51, 100, n))
}

/// TD-SEC-74: eleven verified chats from eleven different clients, all through the one edge
/// peer, all open: had the limit counted the peer, the eleventh would have been refused.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_74_eleven_clients_behind_one_edge_all_open(pool: PgPool) {
    let w = world(&pool).await;
    for n in 1..=11 {
        let page = chat(&w, n.into(), client(n)).await;
        assert!(page.contains(OPENED), "client {n} was not opened");
    }
}

/// TD-SEC-74: ten verified chats from one client open, and that client's eleventh is refused
/// with the new-request limit's answer, while another client behind the same edge still opens.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_74_one_clients_eleventh_request_is_refused(pool: PgPool) {
    clear_of_the_hour().await;
    let w = world(&pool).await;
    let one = client(200);
    for n in 1..=10 {
        let page = chat(&w, n, one).await;
        assert!(page.contains(OPENED), "request {n} was not opened");
    }
    let eleventh = chat(&w, 11, one).await;
    assert!(eleventh.contains(REFUSED), "the eleventh was not refused");
    assert!(!eleventh.contains(OPENED));
    assert!(chat(&w, 12, client(201)).await.contains(OPENED));
}

/// One `step` of chat `n` from `client` with a fake number and `code`; the page.
async fn step(
    w: &World,
    (n, client): (u16, IpAddr),
    step: &str,
    number: &str,
    code: &str,
) -> String {
    say(w, (n, client), WORDS, (step, number, code)).await
}

/// As [`step`], with the job's `words`.
async fn say(
    w: &World,
    (n, client): (u16, IpAddr),
    words: &str,
    (step, number, code): (&str, &str, &str),
) -> String {
    let key = format!("{:032x}", 0x7400 + u32::from(n));
    let message = Uuid::new_v4();
    let form = format!(
        "csrf={}&chat={key}&message={message}&g=&said=&step={step}&words={words}\
         &number={number}&code={code}",
        w.token
    );
    send(&w.app, "POST", &w.cookie, &form, Some(client)).await.0
}

/// SEC-014, PICK-055, L-1935, D-7638: one number gets [`CHAT_CODE_SENDS_PER_NUMBER`] codes a day,
/// whatever chats and clients ask; the next calls no Verify and says to try later. Another number
/// still gets its code, and a 911 message in the refused chat still shows the 911 text (INT-002).
#[sqlx::test(migrator = "MIGRATOR")]
async fn l1935_new_chats_buy_one_number_no_more_codes(pool: PgPool) {
    clear_of_the_hour().await;
    let w = world(&pool).await;
    let most = u8::try_from(CHAT_CODE_SENDS_PER_NUMBER.max).expect("cap");
    for n in 1..=most + 1 {
        let who = (u16::from(n), client(n));
        step(&w, who, "message", "", "").await;
        let page = step(&w, who, "number", "9285550141", "").await;
        assert_eq!(page.contains(NO_CODE), n > most, "send {n}");
    }
    assert_eq!(w.asked.sends.load(Ordering::SeqCst), usize::from(most));
    let refused = (u16::from(most) + 1, client(most + 1));
    let fire = "the+kitchen+is+on+fire";
    let page = say(&w, refused, fire, ("message", "", "")).await;
    assert!(page.contains("call 911"), "the 911 text");
    let page = step(&w, refused, "number", "9285550142", "").await;
    assert!(!page.contains(NO_CODE), "another number");
    assert_eq!(w.asked.sends.load(Ordering::SeqCst), usize::from(most) + 1);
}

/// SEC-014, L-1935, D-7638: one client gets the sign-in's [`CODE_SENDS_PER_IP`] codes an hour,
/// whatever numbers it types.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l1935_one_client_gets_the_sign_ins_codes_an_hour(pool: PgPool) {
    clear_of_the_hour().await;
    let w = world(&pool).await;
    let who = (1, client(1));
    step(&w, who, "message", "", "").await;
    for n in 1..=CODE_SENDS_PER_IP.max + 1 {
        let page = step(&w, who, "number", &format!("92855501{n:02}"), "").await;
        assert_eq!(
            page.contains(NO_CODE),
            n > CODE_SENDS_PER_IP.max,
            "send {n}"
        );
    }
    let most = usize::try_from(CODE_SENDS_PER_IP.max).expect("cap");
    assert_eq!(w.asked.sends.load(Ordering::SeqCst), most);
    let fire = "the+kitchen+is+on+fire";
    let page = say(&w, who, fire, ("message", "", "")).await;
    assert!(page.contains("call 911"), "the 911 text");
}

/// CON-025, D-7638: a homeowner who mistypes her code, asks for another, mistypes again and starts
/// a new chat still opens her request.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l1935_a_homeowner_who_mistypes_still_gets_through(pool: PgPool) {
    clear_of_the_hour().await;
    let w = world(&pool).await;
    let number = "9285550144";
    let first = (1, client(1));
    step(&w, first, "message", "", "").await;
    for _ in 0..2 {
        step(&w, first, "number", number, "").await;
        let page = step(&w, first, "code", number, WRONG).await;
        assert!(!page.contains(TOO_MANY));
    }
    let again = (2, client(1));
    step(&w, again, "message", "", "").await;
    step(&w, again, "number", number, "").await;
    let page = step(&w, again, "code", number, RIGHT).await;
    assert!(page.contains(OPENED));
}

/// SEC-014, L-1935, D-7638: one client leaves a number one of its codes for the day; its refused
/// resend keeps the code box, so the code she already has still opens her request.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l1935_one_client_leaves_her_a_code_and_a_refusal_keeps_the_box(pool: PgPool) {
    clear_of_the_hour().await;
    let w = world(&pool).await;
    let (number, first) = ("9285550145", (1, client(1)));
    let most = CHAT_CODE_SENDS_PER_IP_AND_NUMBER.max;
    step(&w, first, "message", "", "").await;
    for n in 1..=most + 1 {
        let page = step(&w, first, "number", number, "").await;
        assert_eq!(page.contains(NO_CODE), n > most, "send {n}");
        assert!(page.contains("id=\"chat-code\""), "the code box, send {n}");
    }
    let sends = usize::try_from(most).expect("cap");
    assert_eq!(w.asked.sends.load(Ordering::SeqCst), sends);
    let page = step(&w, first, "code", number, RIGHT).await;
    assert!(page.contains(OPENED), "the code she has");
    let elsewhere = (2, client(2));
    step(&w, elsewhere, "message", "", "").await;
    let page = step(&w, elsewhere, "number", number, "").await;
    assert!(!page.contains(NO_CODE), "another address");
    assert_eq!(w.asked.sends.load(Ordering::SeqCst), sends + 1);
}
