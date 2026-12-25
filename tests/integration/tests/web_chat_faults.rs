//! The web chat at `/request` when the database fails (L-3364, L-2465, L-2467, D-7652, D-7681;
//! CON-025, AI-026, A11Y-030, INT-002, INT-004, PRIV-016), served by the assembled router against PostgreSQL: a failed read of
//! the texting number logs one warning that holds none of her words, and a message whose turn fails
//! comes back in the box and joins the chat once, when it is answered; a failed read of the AI
//! switch shows AI-026's line. Fake job words only.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, header};
use jiff::Timestamp;
use laftly_core::api::{Environment, MIGRATOR};
use laftly_messaging::api::{Audience, SendingNumber, switch_off};
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// The composition root, `app/server/src/lib.rs`, compiled into this test crate (D-6551, D-736).
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router, its parts and the chat's texting number are called here"
)]
mod server;
use server::chat_codes::with_live_texting;
use server::*;

#[path = "support/site_warnings.rs"]
mod site_warnings;

const HOST: &str = "laftly.test";
const PRE: &str = "__Host-laftly-pre";
/// Fake job words with a marker no log line may hold.
const MARKER: &str = "fakemarker the sink drips";

/// Sends `method` to `/request` with `cookie` and `form`: the status, page and cookie it set.
async fn send(app: &Router, method: &str, cookie: &str, form: String) -> (u16, String, String) {
    send_to(app, (method, "/request"), cookie, form).await
}

/// [`send`] to `path`.
async fn send_to(
    app: &Router,
    (method, path): (&str, &str),
    cookie: &str,
    form: String,
) -> (u16, String, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", "same-origin")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(form))
        .expect("request");
    let at = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 52)), 40_000);
    request.extensions_mut().insert(ConnectInfo(at));
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status().as_u16();
    let pre = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|c| c.to_str().ok()?.split(';').next().map(str::to_owned))
        .find(|pair| pair.starts_with(&format!("{PRE}=")))
        .unwrap_or_default();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8_lossy(&body).into_owned(), pre)
}

/// The value of the hidden field `name` in `page`.
fn hidden<'a>(page: &'a str, name: &str) -> &'a str {
    let value = page
        .split_once(&format!("name=\"{name}\" value=\""))
        .and_then(|(_, rest)| rest.split_once('"'));
    value.expect("the hidden field").0
}

/// L-3364, D-5989: the texting number's read fails: the page, the home box's post and a chat
/// message are a 503, each with exactly one warning, which names the first step that failed and never
/// holds her words.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_failed_texting_number_read_is_logged_once(pool: PgPool) {
    let (warnings, _guard) = site_warnings::capture();
    let number = SendingNumber::parse("+19285550100").expect("fake number");
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("db");
    switch_off(&mut db, Audience::Homeowner, (Uuid::new_v4(), now))
        .await
        .expect("off");
    let keys = with_live_texting(None, (Some(number), Some(now)));
    let parts = RouterParts::from((None, None, None, None)).with_chat_codes(keys);
    let app = build_router(pool.clone(), Router::new(), parts);
    let (_, page, cookie) = send(&app, "GET", "", String::new()).await;
    let home = format!("csrf={}&words={}", hidden(&page, "csrf"), plus(MARKER));
    let id = Uuid::new_v4();
    let chat = format!("{home}&chat={:032x}&message={id}&step=message", 1);
    sqlx::query("ALTER TABLE messaging.mode_state RENAME TO mode_state_gone")
        .execute(&pool)
        .await
        .expect("rename");
    warnings.take();
    for (method, form, step) in [
        ("GET", String::new(), "page state"),
        ("POST", home, "home box screen"),
        ("POST", chat, "admission"),
    ] {
        let (status, _, _) = send(&app, method, &cookie, form).await;
        assert_eq!(status, 503, "{step}");
        let lines = warnings.take();
        assert_eq!(lines.len(), 1, "{step}: {lines:?}");
        assert!(lines[0].contains(step), "{lines:?}");
        assert!(!lines[0].contains("fakemarker"), "{lines:?}");
    }
}

/// AI-026, L-2467: while the AI switch is off the page has no AI line; once the switch can't be read
/// the page still shows, with the line, since the AI may be on by now, and logs one warning.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l2467_an_unread_ai_switch_shows_the_ai_line_and_is_logged_once(pool: PgPool) {
    const LINE: &str = "An AI service helps word our questions.";
    let (warnings, _guard) = site_warnings::capture();
    let parts = RouterParts::from((None, None, None, None)).with_environment(Environment::Live);
    let app = build_router(pool.clone(), Router::new(), parts);
    warnings.take();
    let (status, page, _) = send(&app, "GET", "", String::new()).await;
    assert_eq!((status, page.contains(LINE)), (200, false));
    assert!(warnings.take().is_empty());
    sqlx::query("ALTER TABLE ai.switch_history RENAME TO switch_history_gone")
        .execute(&pool)
        .await
        .expect("rename");
    let (status, page, _) = send(&app, "GET", "", String::new()).await;
    assert_eq!((status, page.contains(LINE)), (200, true));
    let lines = warnings.take();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("AI switch"), "{lines:?}");
}

/// L-3364, INT-047: a link's source code that can't be read is logged once, and the page shows.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_failed_source_code_read_is_logged_once(pool: PgPool) {
    let (warnings, _guard) = site_warnings::capture();
    let parts = RouterParts::from((None, None, None, None));
    let app = build_router(pool.clone(), Router::new(), parts);
    sqlx::query("ALTER TABLE businesses.source_code RENAME TO source_code_gone")
        .execute(&pool)
        .await
        .expect("rename");
    warnings.take();
    let link = ("GET", "/request?g=fakecode");
    let (status, page, _) = send_to(&app, link, "", String::new()).await;
    assert_eq!((status, hidden(&page, "g")), (200, ""));
    let lines = warnings.take();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("source code") && !lines[0].contains("fakecode"));
}

fn plus(words: &str) -> String {
    words.replace(' ', "+")
}

/// L-2465, A11Y-030, INT-002, INT-004: a message whose turn fails is back in the box and not in
/// the chat, so the message she sends again is there once; a 911 message sent again is screened.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_failed_message_joins_the_chat_only_when_it_is_answered(pool: PgPool) {
    let parts = RouterParts::from((None, None, None, None));
    let app = build_router(pool.clone(), Router::new(), parts);
    let (_, page, cookie) = send(&app, "GET", "", String::new()).await;
    let token = hidden(&page, "csrf").to_owned();
    for (n, words, answered) in [
        (1, "my sink leaks", "name=\"number\""),
        (2, "I smell gas in the kitchen", "call 911"),
    ] {
        let say = |said: &str| {
            let id = Uuid::new_v4();
            let (said, words) = (plus(said), plus(words));
            format!(
                "csrf={token}&chat={n:032x}&message={id}&said={said}&step=message&words={words}"
            )
        };
        sqlx::query(
            "ALTER TABLE intake.web_chat_session ADD CONSTRAINT fake_fault \
             CHECK (first_message_id IS NULL) NOT VALID",
        )
        .execute(&pool)
        .await
        .expect("fault");
        let (status, failed, _) = send(&app, "POST", &cookie, say("")).await;
        assert_eq!(status, 200);
        assert!(failed.contains("Something went wrong on our side."));
        assert!(
            failed.contains(&format!(">\n{words}</textarea>")),
            "{words}"
        );
        assert_eq!(hidden(&failed, "said"), "", "not in the chat yet");
        sqlx::query("ALTER TABLE intake.web_chat_session DROP CONSTRAINT fake_fault")
            .execute(&pool)
            .await
            .expect("fault over");
        let again = say(hidden(&failed, "said"));
        let (_, page, _) = send(&app, "POST", &cookie, again).await;
        assert!(page.contains(answered), "{words}");
        let hers = format!("you {words}");
        let times = hidden(&page, "said").matches(&hers).count();
        assert_eq!(times, 1, "in the chat once");
    }
}
