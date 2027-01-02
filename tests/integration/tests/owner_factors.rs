//! TD-SEC-06, TD-SEC-22, TD-SEC-34 (SEC-005, SEC-006, SEC-007, SEC-034, SEC-042, SEC-043, SEC-048,
//! D-098; Hermes L-0437): the owner's "Sign-in methods" page through the assembled router, every
//! request as the app role. An authenticator counts only once a code from it is typed, so a press
//! alone never brings the paper recovery codes to life; a wrong, late or repeated code registers
//! nothing; a method is removed only while two stay, two presses at once included; each change
//! needs a factor from the last 5 minutes, ends the other sessions, and leaves one audit row and
//! one High alert. The passkey half is in `app/server/tests/owner_auth_limits.rs`. Fake data only.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

#[path = "../../../app/server/tests/support/clear_hour.rs"]
mod clear_hour;
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router builder and router parts are called here"
)]
mod server;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, HeaderValue, Request, header};
use clear_hour::clear_of_the_hour;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use laftly_integration::set_app_role;
use laftly_portals::api::{
    CookieJar, OwnerAuth, SecondFactor, bootstrap_owner, csrf_token, owner_sign_in,
};
use laftly_privacy::api::Vault;
use secrecy::{ExposeSecret, SecretString};
use server::*;
use sha1::Sha1;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use totp_rs::Secret;
use tower::ServiceExt;

const TOKEN: &str = "fake-factors-bootstrap-token-0123456789";
const PASSWORD: &str = "fake factors owner pass phrase";
const PAGE: &str = "/owner/security";
const START: &str = "/owner/security/authenticator";
const CONFIRM: &str = "/owner/security/authenticator/confirm";
const REMOVE: &str = "/owner/security/remove";
const POSTS: [&str; 5] = [
    "/owner/security/passkey/options",
    "/owner/security/passkey",
    START,
    CONFIRM,
    REMOVE,
];

type Jar = BTreeMap<String, String>;

struct World {
    app: Router,
    pool: PgPool,
    secret: Vec<u8>,
    codes: Vec<SecretString>,
}

/// The bootstrapped owner and the app over connections of the app role; no vault when `!sealed`.
async fn world(pool: &PgPool, sealed: bool) -> World {
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let made = bootstrap_owner(&mut db, (Some(TOKEN), &vault()), PASSWORD, now).await;
    let made = made.expect("bootstrap");
    let app_pool = PgPoolOptions::new()
        .max_connections(4)
        .after_connect(|conn, _| Box::pin(set_app_role(conn)))
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("app role pool");
    let parts = RouterParts::from((None, None, None, None)).with_vault(sealed.then(vault));
    World {
        app: build_router(app_pool, Router::new(), parts),
        pool: pool.clone(),
        secret: raw(made.totp_secret.expose_secret()),
        codes: made.recovery_codes,
    }
}

fn vault() -> Vault {
    use base64::Engine as _;
    let key = |b: u8| {
        let text = base64::engine::general_purpose::STANDARD.encode([b; 32]);
        SecretString::from(format!("1:{text}"))
    };
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x39), &key(0x93), &url).expect("vault")
}

fn raw(base32: &str) -> Vec<u8> {
    let secret = Secret::try_from_base32(base32).expect("base32");
    secret.as_bytes().to_vec()
}

/// RFC 6238's 6-digit SHA-1 code for `secret` at `at`.
fn totp_code(secret: &[u8], at: Timestamp) -> String {
    let step = u64::try_from(at.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

fn wrong_code(secret: &[u8]) -> String {
    let now = Timestamp::now();
    let step = |k: i64| totp_code(secret, now + SignedDuration::from_secs(30 * k));
    let near: Vec<String> = (-2..=2).map(step).collect();
    let mut tries = (0..100).map(|n| format!("{:06}", 100_000 + n));
    tries.find(|c| !near.contains(c)).expect("a wrong code")
}

/// Signs the owner in `mins` minutes ago with `factor`, whose freshness runs from then.
async fn try_sign_in(w: &World, factor: SecondFactor<'_>, mins: i64) -> Option<Jar> {
    try_sign_in_at(
        w,
        factor,
        Timestamp::now() - SignedDuration::from_mins(mins),
    )
    .await
}

/// Signs the owner in at `at` with `factor`.
async fn try_sign_in_at(w: &World, factor: SecondFactor<'_>, at: Timestamp) -> Option<Jar> {
    let mut db = w.pool.acquire().await.expect("db");
    let auth = OwnerAuth::new("laftly.test", "https://laftly.test")
        .expect("party")
        .with_vault(Some(Arc::new(vault())));
    let jar = owner_sign_in(&mut db, CookieJar::new(), (PASSWORD, factor), &auth, at).await;
    let pairs = |jar: CookieJar| {
        jar.iter()
            .map(|c| (c.name().to_owned(), c.value().to_owned()))
            .collect()
    };
    jar.ok().map(pairs)
}

async fn owner_ago(w: &World, mins: i64) -> Jar {
    let code = totp_code(
        &w.secret,
        Timestamp::now() - SignedDuration::from_mins(mins),
    );
    let jar = try_sign_in(w, SecondFactor::Totp(&code), mins).await;
    jar.expect("owner signed in")
}

fn cookies(jar: &Jar) -> String {
    let all: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    all.join("; ")
}

fn csrf(jar: &Jar) -> String {
    let mut headers = HeaderMap::new();
    let value = HeaderValue::from_str(&cookies(jar)).expect("cookie");
    headers.insert(header::COOKIE, value);
    csrf_token(&CookieJar::from_headers(&headers)).unwrap_or_default()
}

/// A request from `site` with `jar`'s cookies; its status and body, always `no-store`.
async fn send(
    w: &World,
    (method, path, site): (&str, &str, &str),
    jar: &Jar,
    body: String,
) -> (u16, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "laftly.test")
        .header(header::ORIGIN, "https://laftly.test")
        .header("sec-fetch-site", site)
        .header(header::COOKIE, cookies(jar))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request");
    let peer = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9)), 40_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = w.app.clone().oneshot(request).await.expect("response");
    let cache = response.headers().get(header::CACHE_CONTROL).cloned();
    assert!(
        cache.is_some_and(|v| v.to_str().is_ok_and(|s| s.contains("no-store"))),
        "{path} no-store"
    );
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn get(w: &World, path: &str, jar: &Jar) -> (u16, String) {
    send(w, ("GET", path, "same-origin"), jar, String::new()).await
}

async fn post(w: &World, path: &str, jar: &Jar, fields: &str) -> (u16, String) {
    let body = format!("csrf={}{fields}", csrf(jar));
    send(w, ("POST", path, "same-origin"), jar, body).await
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let rest = text.split_once(start).expect("start").1;
    rest.split_once(end).expect("end").0
}

/// Presses "Add an authenticator app": the confirm form's challenge and the key shown.
async fn started(w: &World, jar: &Jar) -> (String, Vec<u8>) {
    let (status, page) = post(w, START, jar, "").await;
    assert_eq!(status, 200, "{page}");
    let key = between(&page, "<p id=\"new-key\">", "</p>").to_owned();
    assert!(
        key.split(' ').all(|g| g.len() <= 4),
        "groups of four: {key}"
    );
    let challenge = between(&page, "name=\"challenge\" value=\"", "\"").to_owned();
    (challenge, raw(&key.replace(' ', "")))
}

/// Adds one authenticator through the routes; its secret.
async fn added(w: &World, jar: &Jar) -> Vec<u8> {
    let (challenge, secret) = started(w, jar).await;
    let code = totp_code(&secret, Timestamp::now());
    let fields = format!("&challenge={challenge}&code={code}");
    let (status, page) = post(w, CONFIRM, jar, &fields).await;
    assert_eq!(status, 200, "{page}");
    assert!(page.contains("Added. You now have"), "{page}");
    secret
}

async fn number(w: &World, sql: &'static str) -> i64 {
    let n = sqlx::query_scalar(sql).fetch_one(&w.pool).await;
    n.expect("number")
}

async fn factors(w: &World) -> i64 {
    number(w, "SELECT count(*) FROM portals.owner_factor").await
}

/// The methods' row IDs, oldest first.
async fn ids(w: &World) -> Vec<String> {
    let sql = "SELECT id::text FROM portals.owner_factor ORDER BY created_at, id";
    let ids = sqlx::query_scalar(sql).fetch_all(&w.pool).await;
    ids.expect("ids")
}

/// How many `authz_denied` events, audit rows and High alerts of `action` there are.
async fn trail(w: &World, action: &str) -> (i64, i64) {
    let sql = "SELECT (SELECT count(*) FROM ops.audit_log WHERE action = $1), \
               (SELECT count(*) FROM ops.alert WHERE kind = $1 AND severity = 'high')";
    let row = sqlx::query_as(sql).bind(action).fetch_one(&w.pool).await;
    row.expect("trail")
}

const DENIED: &str = "SELECT count(*) FROM portals.security_event WHERE kind = 'authz_denied'";

/// SEC-006, SEC-034, SEC-042, SEC-043, SEC-048: no session, a cross-site post, a wrong CSRF token
/// and a factor over 5 minutes old are each refused on every route, and change nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_route_is_the_owners_alone_and_needs_a_fresh_factor(pool: PgPool) {
    let w = world(&pool, true).await;
    assert_eq!(get(&w, PAGE, &Jar::new()).await.0, 401);
    let stale = owner_ago(&w, 6).await;
    let (status, page) = get(&w, PAGE, &stale).await;
    assert_eq!(status, 200, "reading needs no fresh factor");
    assert!(page.contains("You have only one sign-in method."), "{page}");
    assert!(page.contains("Paper recovery codes left: 10."), "{page}");
    let some = "&challenge=&factor=";
    for path in POSTS {
        let only = match path {
            CONFIRM => "&challenge=x&code=123456",
            REMOVE => "&factor=x",
            "/owner/security/passkey" => "&challenge=x&passkey=x",
            _ => "",
        };
        let forged = send(
            &w,
            ("POST", path, "cross-site"),
            &stale,
            format!("csrf={}{only}", csrf(&stale)),
        );
        assert_eq!(forged.await.0, 403, "{path} cross-site");
        let no_token = send(
            &w,
            ("POST", path, "same-origin"),
            &stale,
            format!("csrf=wrong{some}"),
        );
        assert!(
            (400..=422).contains(&no_token.await.0),
            "{path} without its token"
        );
        let before = number(&w, DENIED).await;
        assert_eq!(post(&w, path, &stale, only).await.0, 401, "{path} stale");
        assert_eq!(number(&w, DENIED).await, before + 1, "{path} one event");
    }
    assert_eq!(factors(&w).await, 1);
    assert_eq!(
        number(&w, "SELECT count(*) FROM portals.owner_challenge").await,
        0
    );
}

/// SEC-007, L-0437: showing a key registers nothing and wakes no recovery code; its right code
/// does both, once, and the owner home stops warning.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_authenticator_counts_only_after_its_first_code(pool: PgPool) {
    let w = world(&pool, true).await;
    let other = owner_ago(&w, 4).await;
    let jar = owner_ago(&w, 2).await;
    let warning = "id=\"one-factor\"";
    assert!(get(&w, "/owner/home", &jar).await.1.contains(warning));
    let (challenge, secret) = started(&w, &jar).await;
    assert_eq!(factors(&w).await, 1, "a press alone adds nothing");
    let paper = SecondFactor::RecoveryCode(w.codes[0].expose_secret());
    assert!(try_sign_in(&w, paper, 0).await.is_none(), "codes still off");
    let stored: String = sqlx::query_scalar("SELECT state::text FROM portals.owner_challenge")
        .fetch_one(&pool)
        .await
        .expect("state");
    let plain = secret.iter().map(u8::to_string).collect::<Vec<_>>();
    assert!(!stored.contains(&plain.join(", ")), "sealed only");
    let code = totp_code(&secret, Timestamp::now());
    let fields = format!("&challenge={challenge}&code={code}");
    let (status, page) = post(&w, CONFIRM, &jar, &fields).await;
    assert_eq!(status, 200, "{page}");
    assert!(
        page.contains("Added. You now have 2 sign-in methods."),
        "{page}"
    );
    assert!(!page.contains("id=\"too-few\""));
    assert!(!page.contains("id=\"new-key\""), "the key is shown once");
    assert_eq!(factors(&w).await, 2);
    assert_eq!(trail(&w, "portals.owner_factor_added").await, (1, 1));
    assert_eq!(get(&w, PAGE, &other).await.0, 401, "other sessions ended");
    let home = get(&w, "/owner/home", &jar).await;
    assert_eq!(home.0, 200, "this session stays");
    assert!(!home.1.contains(warning));
    assert!(
        home.1
            .contains("A sign-in method was added to your account"),
        "{}",
        home.1
    );
    let repeat = post(&w, CONFIRM, &jar, &fields).await;
    assert_eq!(repeat.0, 400, "one use");
    assert_eq!(factors(&w).await, 2);
    for (round, works) in [(1, true), (2, false)] {
        let paper = SecondFactor::RecoveryCode(w.codes[0].expose_secret());
        let signed = try_sign_in(&w, paper, 0).await.is_some();
        assert_eq!(signed, works, "recovery code, round {round}");
    }
    assert!(
        get(&w, PAGE, &jar)
            .await
            .1
            .contains("Paper recovery codes left: 9.")
    );
}

/// SEC-007, L-0437: a wrong code uses up the key and a key past 5 minutes registers nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_wrong_or_late_code_registers_nothing(pool: PgPool) {
    let w = world(&pool, true).await;
    let jar = owner_ago(&w, 2).await;
    let (challenge, secret) = started(&w, &jar).await;
    let right = totp_code(&secret, Timestamp::now());
    for code in [wrong_code(&secret), right] {
        let fields = format!("&challenge={challenge}&code={code}");
        let (status, page) = post(&w, CONFIRM, &jar, &fields).await;
        assert_eq!(status, 400, "{page}");
        assert!(page.contains("<title>Error: Sign-in methods"), "{page}");
        assert!(page.contains("href=\"#add-authenticator\""), "{page}");
    }
    let (challenge, secret) = started(&w, &jar).await;
    sqlx::query("UPDATE portals.owner_challenge SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .expect("late");
    let code = totp_code(&secret, Timestamp::now());
    let fields = format!("&challenge={challenge}&code={code}");
    assert_eq!(post(&w, CONFIRM, &jar, &fields).await.0, 400, "too late");
    assert_eq!(factors(&w).await, 1);
    assert_eq!(trail(&w, "portals.owner_factor_added").await, (0, 0));
}

/// SEC-007, SEC-043: with two methods nothing can be removed; with three one can, and it signs in
/// no more.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_method_is_removed_only_while_two_stay(pool: PgPool) {
    let w = world(&pool, true).await;
    let jar = owner_ago(&w, 2).await;
    added(&w, &jar).await;
    let first = ids(&w).await.remove(0);
    let fields = format!("&factor={first}");
    let before = number(&w, DENIED).await;
    let (status, page) = post(&w, REMOVE, &jar, &fields).await;
    assert_eq!(status, 400);
    assert!(page.contains("You must keep at least two."), "{page}");
    assert_eq!(number(&w, DENIED).await, before + 1);
    assert_eq!(factors(&w).await, 2);
    let third = added(&w, &jar).await;
    let (status, page) = post(&w, REMOVE, &jar, &fields).await;
    assert_eq!(status, 200, "{page}");
    assert!(
        page.contains("Removed. You now have 2 sign-in methods."),
        "{page}"
    );
    assert_eq!(trail(&w, "portals.owner_factor_removed").await, (1, 1));
    assert!(!ids(&w).await.contains(&first));
    let gone = totp_code(&w.secret, Timestamp::now());
    assert!(
        try_sign_in(&w, SecondFactor::Totp(&gone), 0)
            .await
            .is_none()
    );
    let kept = totp_code(&third, Timestamp::now() + SignedDuration::from_secs(30));
    let kept = SecondFactor::Totp(&kept);
    assert!(try_sign_in(&w, kept, 0).await.is_some());
    let again = post(&w, REMOVE, &jar, &fields).await;
    assert_eq!(again.0, 400);
    assert!(again.1.contains("already removed"), "{}", again.1);
}

/// SEC-007: two removes at once leave two methods, never one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn two_removes_at_once_leave_two_methods(pool: PgPool) {
    let w = world(&pool, true).await;
    let jar = owner_ago(&w, 2).await;
    added(&w, &jar).await;
    added(&w, &jar).await;
    let ids = ids(&w).await;
    let (a, b) = (format!("&factor={}", ids[0]), format!("&factor={}", ids[1]));
    let (one, two) = tokio::join!(post(&w, REMOVE, &jar, &a), post(&w, REMOVE, &jar, &b));
    let mut statuses = [one.0, two.0];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 400]);
    assert_eq!(factors(&w).await, 2);
}

/// L-0393: with no vault keys an authenticator is refused in plain words and a passkey is offered.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn without_vault_keys_only_a_passkey_can_be_added(pool: PgPool) {
    let w = world(&pool, false).await;
    let jar = owner_ago(&w, 2).await;
    let (status, page) = post(&w, START, &jar, "").await;
    assert_eq!(status, 400);
    assert!(page.contains("missing its vault keys"), "{page}");
    let (status, options) = post(&w, POSTS[0], &jar, "").await;
    assert_eq!(status, 200, "{options}");
    assert!(options.contains("\"challenge\""), "{options}");
}

/// Signs the owner in now with paper code `n`.
async fn by_paper(w: &World, n: usize) -> Jar {
    let paper = SecondFactor::RecoveryCode(w.codes[n].expose_secret());
    try_sign_in(w, paper, 0).await.expect("paper code")
}

/// Shows a key and confirms it with its first code and paper code `n`; the answer and the key.
async fn recover(w: &World, jar: &Jar, n: usize) -> ((u16, String), Vec<u8>) {
    let (challenge, secret) = started(w, jar).await;
    let first = totp_code(&secret, Timestamp::now());
    let paper = w.codes[n].expose_secret();
    let fields = format!("&challenge={challenge}&code={first}&recovery_code={paper}");
    (post(w, CONFIRM, jar, &fields).await, secret)
}

/// The world with two working methods, as SEC-007 needs for paper codes.
async fn two_methods(pool: &PgPool) -> (World, Jar) {
    let w = world(pool, true).await;
    let jar = owner_ago(&w, 2).await;
    added(&w, &jar).await;
    (w, jar)
}

const USED: &str = "SELECT count(*) FROM portals.owner_recovery_code WHERE used_at IS NOT NULL";

/// SEC-007, SEC-043, D-7680: a second paper code adds a method that works for nothing until 24
/// hours pass, while the session's factor stays stale and the other sessions end.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn two_paper_codes_add_a_method_that_waits_a_day(pool: PgPool) {
    let (w, before) = two_methods(&pool).await;
    let jar = by_paper(&w, 0).await;
    assert_eq!(
        trail(&w, "portals.owner_signed_in_by_recovery").await,
        (1, 0)
    );
    assert!(get(&w, PAGE, &jar).await.1.contains("id=\"recovery\""));
    let ((status, page), secret) = recover(&w, &jar, 1).await;
    assert_eq!(status, 200, "{page}");
    assert!(page.contains("It does not work yet"), "{page}");
    assert!(page.contains("Does not work until"), "{page}");
    assert_eq!(number(&w, USED).await, 2, "both codes are spent");
    let action = "portals.owner_factor_added_by_recovery";
    assert_eq!(trail(&w, action).await, (1, 1));
    assert_eq!(get(&w, PAGE, &before).await.0, 401, "other sessions ended");
    let home = get(&w, "/owner/home", &jar).await.1;
    assert!(home.contains("id=\"method-waiting\""), "{home}");
    let last = ids(&w).await.pop().expect("the new method");
    let remove = post(&w, REMOVE, &jar, &format!("&factor={last}")).await;
    assert_eq!(remove.0, 401, "the session's factor stays stale");
    let ahead = |secs| Timestamp::now() + SignedDuration::from_secs(secs);
    let day = 24 * 60 * 60;
    for (secs, works) in [(day - 60, false), (day + 60, true)] {
        let at = ahead(secs);
        let code = totp_code(&secret, at);
        let factor = SecondFactor::Totp(&code);
        let signed = try_sign_in_at(&w, factor, at).await.is_some();
        assert_eq!(signed, works, "{secs} seconds on");
    }
}

/// SEC-007, D-7680: a used or wrong second code, a stale session no paper code started and a
/// session past its 30 minutes add nothing and spend nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_bad_second_code_or_a_late_session_adds_nothing(pool: PgPool) {
    let (w, _) = two_methods(&pool).await;
    let jar = by_paper(&w, 0).await;
    let ((status, page), _) = recover(&w, &jar, 0).await;
    assert_eq!(status, 400, "the sign-in's own code is used up");
    assert!(page.contains("Nothing was added."), "{page}");
    let (challenge, secret) = started(&w, &jar).await;
    let wrong = wrong_code(&secret);
    let paper = w.codes[1].expose_secret();
    let fields = format!("&challenge={challenge}&code={wrong}&recovery_code={paper}");
    assert_eq!(post(&w, CONFIRM, &jar, &fields).await.0, 400);
    assert_eq!(
        number(&w, USED).await,
        1,
        "a wrong device code spends no paper"
    );
    let (challenge, secret) = started(&w, &jar).await;
    sqlx::query("UPDATE portals.session SET created_at = created_at - interval '31 minutes'")
        .execute(&pool)
        .await
        .expect("later");
    let first = totp_code(&secret, Timestamp::now());
    let fields = format!("&challenge={challenge}&code={first}&recovery_code={paper}");
    assert_eq!(post(&w, CONFIRM, &jar, &fields).await.0, 401, "too late");
    assert_eq!(post(&w, START, &jar, "").await.0, 401);
    assert_eq!(factors(&w).await, 2);
    assert_eq!(number(&w, USED).await, 1);
}

/// SEC-020, D-7680: a sixth try at a second code ends the session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn second_codes_cannot_be_guessed(pool: PgPool) {
    let (w, _) = two_methods(&pool).await;
    let jar = by_paper(&w, 0).await;
    let fields = "&challenge=x&code=123456&recovery_code=fake";
    clear_of_the_hour().await;
    for _ in 0..5 {
        assert_eq!(post(&w, CONFIRM, &jar, fields).await.0, 400);
    }
    assert_eq!(post(&w, CONFIRM, &jar, fields).await.0, 401);
    assert_eq!(get(&w, PAGE, &jar).await.0, 401, "the session ended");
}

/// D-7680: a second recovery add replaces the waiting method; a waiting one is no second method
/// and can always be removed by a session with a fresh factor.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn one_method_waits_and_a_fresh_factor_removes_it(pool: PgPool) {
    let (w, _) = two_methods(&pool).await;
    let jar = by_paper(&w, 0).await;
    let ((status, _), _) = recover(&w, &jar, 1).await;
    assert_eq!(status, 200);
    let old = ids(&w).await.pop().expect("waiting");
    let ((status, _), _) = recover(&w, &jar, 2).await;
    assert_eq!(status, 200);
    let now = ids(&w).await;
    assert_eq!(now.len(), 3, "one waits");
    assert!(!now.contains(&old), "the first one is gone");
    let fresh = owner_ago(&w, 0).await;
    let working = post(&w, REMOVE, &fresh, &format!("&factor={}", now[0])).await;
    assert_eq!(working.0, 400, "a waiting method is not a second one");
    let gone = post(&w, REMOVE, &fresh, &format!("&factor={}", now[2])).await;
    assert_eq!(gone.0, 200, "{}", gone.1);
    assert_eq!(factors(&w).await, 2);
}

const CHANGE: &str = "/owner/security/password";
const NEW: &str = "another fake owner pass phrase";

/// Signs in with `password` and a current code; whether that worked.
async fn password_works(w: &World, password: &str, secs_ahead: i64) -> bool {
    let at = Timestamp::now() + SignedDuration::from_secs(secs_ahead);
    let code = totp_code(&w.secret, at);
    let mut db = w.pool.acquire().await.expect("db");
    let auth = OwnerAuth::new("laftly.test", "https://laftly.test")
        .expect("party")
        .with_vault(Some(Arc::new(vault())));
    let factor = SecondFactor::Totp(&code);
    let jar = owner_sign_in(&mut db, CookieJar::new(), (password, factor), &auth, at).await;
    jar.is_ok()
}

fn change_fields(current: &str, new: &str, again: &str) -> String {
    format!("&current={current}&new={new}&again={again}").replace(' ', "+")
}

const FAILED: &str = "SELECT count(*) FROM portals.security_event WHERE kind = 'auth_failed'";

/// SEC-043, D-7686: the right current password changes it: the old one stops working, the other
/// sessions end and this one stays, with one audit row and one High alert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_owner_changes_his_password(pool: PgPool) {
    let w = world(&pool, true).await;
    let other = owner_ago(&w, 4).await;
    let jar = owner_ago(&w, 2).await;
    let (status, page) = get(&w, CHANGE, &jar).await;
    assert_eq!(status, 200);
    assert!(page.contains("name=\"current\"") && page.contains("Use at least 15 characters."));
    let (status, page) = post(&w, CHANGE, &jar, &change_fields(PASSWORD, NEW, NEW)).await;
    assert_eq!(status, 200, "{page}");
    assert!(page.contains("Password changed."), "{page}");
    assert!(!page.contains("fake"), "no field is filled in again");
    assert_eq!(trail(&w, "portals.owner_password_changed").await, (1, 1));
    assert_eq!(get(&w, PAGE, &other).await.0, 401, "other sessions ended");
    let home = get(&w, "/owner/home", &jar).await;
    assert_eq!(home.0, 200, "this session stays");
    assert!(
        home.1.contains("Your owner password was changed."),
        "{}",
        home.1
    );
    assert!(!password_works(&w, PASSWORD, 0).await);
    assert!(password_works(&w, NEW, 30).await);
}

/// SEC-020, SEC-043, SEC-048, D-7686: what is wrong with the new password alone costs no try; a wrong
/// current password is one `auth_failed` event and a try, and the sixth try ends the session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_refused_password_change_changes_nothing(pool: PgPool) {
    let w = world(&pool, true).await;
    let jar = owner_ago(&w, 2).await;
    let breached = "12345678901234567890";
    for _ in 0..2 {
        for (new, again, field) in [
            (NEW, "another fake owner pass phrasE", "again"),
            ("fourteen chars", "fourteen chars", "new"),
            (breached, breached, "new"),
        ] {
            let fields = change_fields("fake wrong pass phrase", new, again);
            let (status, page) = post(&w, CHANGE, &jar, &fields).await;
            assert_eq!(status, 400, "{page}");
            assert!(page.contains(&format!("href=\"#{field}\"")), "{page}");
        }
    }
    assert_eq!(number(&w, FAILED).await, 0);
    clear_of_the_hour().await;
    let same = post(
        &w,
        CHANGE,
        &jar,
        &change_fields(PASSWORD, PASSWORD, PASSWORD),
    )
    .await;
    assert!(
        same.1.contains("That is your current password."),
        "{}",
        same.1
    );
    let wrong = change_fields("fake wrong pass phrase", NEW, NEW);
    for n in 1..=4 {
        let (status, page) = post(&w, CHANGE, &jar, &wrong).await;
        assert_eq!(status, 400);
        assert!(page.contains("The current password is wrong."), "{page}");
        assert_eq!(number(&w, FAILED).await, n);
    }
    let sixth = post(&w, CHANGE, &jar, &change_fields(PASSWORD, NEW, NEW)).await;
    assert_eq!(sixth.0, 401, "the limit ends the session");
    assert_eq!(get(&w, PAGE, &jar).await.0, 401);
    assert_eq!(trail(&w, "portals.owner_password_changed").await, (0, 0));
    assert!(password_works(&w, PASSWORD, 0).await);
}

/// SEC-006, SEC-034, SEC-042, SEC-043, D-7686: the owner alone, with a fresh factor; a paper-code
/// session is told why and gets no form.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_password_change_needs_the_owner_and_a_fresh_factor(pool: PgPool) {
    let (w, jar) = two_methods(&pool).await;
    let fields = change_fields(PASSWORD, NEW, NEW);
    assert_eq!(get(&w, CHANGE, &Jar::new()).await.0, 401);
    let forged = format!("csrf={}{fields}", csrf(&jar));
    let forged = send(&w, ("POST", CHANGE, "cross-site"), &jar, forged).await;
    assert_eq!(forged.0, 403);
    let unsigned = format!("csrf=wrong{fields}");
    let unsigned = send(&w, ("POST", CHANGE, "same-origin"), &jar, unsigned).await;
    assert!((400..=422).contains(&unsigned.0), "{}", unsigned.0);
    let paper = by_paper(&w, 0).await;
    let (status, page) = get(&w, CHANGE, &paper).await;
    assert_eq!(status, 200);
    assert!(
        page.contains("You signed in with a recovery code."),
        "{page}"
    );
    assert!(!page.contains("name=\"current\""));
    assert_eq!(post(&w, CHANGE, &paper, &fields).await.0, 401);
    sqlx::query("UPDATE portals.owner_session SET factor_at = now() - interval '6 minutes'")
        .execute(&pool)
        .await
        .expect("stale");
    assert_eq!(post(&w, CHANGE, &jar, &fields).await.0, 401);
    assert_eq!(trail(&w, "portals.owner_password_changed").await, (0, 0));
}
