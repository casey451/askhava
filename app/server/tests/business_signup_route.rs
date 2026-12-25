//! TD-SEC-45's and TD-BIZ-49's sign-up cases (BIZ-001, BIZ-002, BIZ-016, BIZ-021, CON-019,
//! SEC-014, SEC-015, SEC-034, SEC-042, SEC-048; T302, T459, D-2128, D-3641, D-3676): the
//! assembled router with the sign-up part serves `GET /b/signup` without a session (the
//! pre-session cookie and its CSRF token, the box unticked, the channels sealed for that token,
//! the stored categories, `no-store`), and `POST /b/signup/start`: the limits first, the
//! cross-site and CSRF refusals with their security event, the consent seal, the minted mailbox,
//! the binding cookie and its MAC, the names, the pest and agency writers, the license binding and
//! name flag, the city-list contact, `no_record_contact`, an unreadable record, and no record
//! name or contact stored in any table. T460's identity steps (BIZ-002, BIZ-026, SEC-019,
//! D-3641, D-3779): refused without a verified binding cookie, out of order or after the code,
//! each code to the bound record's own contact through a fake Verify, never a posted license
//! number. T461's later steps (BIZ-016, BIZ-040, BIZ-058, SEC-014, D-3830): the service area and
//! email code refused out of order and after activation, the code emailed once to the sign-up
//! address through a recording fake provider, the per-business and per-IP send caps, the
//! activating code's cleared cookie and sign-in link, and the flagged sign-up's review screen.
//! T464's capability step (BIZ-049, BIZ-004, BIZ-007, D-3676): the first sign-in's link to it, the
//! T368 checklist behind the owner's session, the check screen, a tick outside the offer, the
//! CSRF refusals and the save through `save_capability` with after-hours held back, a member who
//! is not the owner refused with the 404 and `authz_denied`, and no link on any other sign-in.
//! Fake records are read from a temporary `file://` directory. No setting is a real key;
//! all data is fake.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use laftly_adapters::api::{
    AdapterError, CodeChannel, Email, EmailAdapter, IdempotencyKey, VerifyAdapter,
};
use laftly_businesses::api::{
    Acting, EmailCheck, InboxAnswer, Roles, Step, add_member, business, business_names,
    businesses_of_mailbox, capabilities, email_check, leave, members, review_due, signup_progress,
};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode, header};
use jiff::Timestamp;
use jiff::civil::date;
use laftly_catalog::api::{load, parse, set_category_enabled};
use laftly_core::api::{Clock, IdSecret, MIGRATOR, Settings, SystemClock, TestControl};
use laftly_licensing::api::{
    Agency, HolderInputs, PestRecordCategory, RECORD_HEADER, bound_roc_number, holder_for,
    import_city_list, import_roc_list,
};
use laftly_messaging::api::{
    DailyLimit, MailboxCodeSender, MailboxKind, SignInLinkSender, unsent_business_mailboxes,
};
use laftly_portals::api::{
    CAPABILITY_ROUTE, CODE_SEND_ROUTE, CONSENT_AGAIN, ChannelPost, CodeProblem, CookieJar,
    EMAIL_CHECK_ROUTE, EMAIL_RESEND_ROUTE, IDENTITY_CHECK_ROUTE, LETTER_ROUTE, NUMBER_OLD_ROUTE,
    PortalsError, SERVICE_AREA_ROUTE, SESSION_COOKIE, SIGNIN_LINK_ROUTE, SIGNUP_FORM_ROUTE,
    SIGNUP_ROUTE, SignIn, SignInAddress, SignInMail, csrf_token, ensure_pre_session,
    send_sign_in_link, signin_post,
};
use laftly_privacy::api::{Vault, mailbox_for, mailboxes_of};
use laftly_server::business_signin::SignInMailer;
use laftly_server::business_signup::{
    INBOX_CHECK_ROUTE, SIGNUP_COOKIE, ServedSignUp, SignupMail, bound_signup,
};
use laftly_server::{RouterParts, build_router};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

const SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const DATABASE: &str = "postgres://fake@127.0.0.1:1/none";
/// Two distinct fake 32-byte vault keys, version 1.
const SEAL: &str = "1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const INDEX: &str = "1:BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ=";

/// The fake record of `ROC100001` and the city-list row's record.
const FULL: &str = "ROC100001,Example Plumbing Co,Sample Pipes,928-555-0142,mobile,office@example.test,100 Sample Way,Lake Havasu City,86403";
const CITY_RECORD: &str = "CL-100001,Sample Yard Care LLC,Sample Yards,928-555-0150,mobile,,,,";
const ROC_LIST: &str = "license_number,class,status,issued_on\n\
ROC100001,R-37,Active,2015-06-01\nROC200001,R-37,Active,2016-01-02\n";
const CITY_LIST: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-100001,Sample Yard Care LLC,Sample Yards,Fake Owner Person,2020-02-03\n\
CL-100002,Example Window Wash,,,2021-07-08\nCL-100003,Example Window Wash,,,2022-01-01\n";

fn pairs(records: Option<&str>) -> Vec<(String, String)> {
    let base = records.map(|dir| ("LAFTLY_LICENSE_BASE_URL", format!("file://{dir}")));
    [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        ("LAFTLY_DATABASE_URL", DATABASE.to_owned()),
        ("LAFTLY_ID_SECRET", SECRET.to_owned()),
        ("VAULT_KEY", SEAL.to_owned()),
        ("VAULT_INDEX_KEY", INDEX.to_owned()),
    ]
    .into_iter()
    .chain(base)
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

/// The router as `main` assembles it, with only the sign-up part added and no license records.
fn app(pool: &PgPool) -> Router {
    app_reading(pool, None)
}

/// The router reading license records from the `file://` directory `records`, if any.
fn app_reading(pool: &PgPool, records: Option<&Records>) -> Router {
    app_coding(pool, records, None)
}

/// As [`app_reading`], the identity codes through `verify` when given (TXT-038).
fn app_coding(pool: &PgPool, records: Option<&Records>, verify: Option<&FakeVerify>) -> Router {
    let dir = records.map(|r| r.0.display().to_string());
    let pairs = pairs(dir.as_deref());
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let control = TestControl::from_settings(&settings, pairs.clone()).expect("test control");
    let signup = match verify {
        Some(fake) => ServedSignUp::with_verify(pool.clone(), pairs, fake.clone()),
        None => ServedSignUp::from_settings(pool.clone(), pairs),
    };
    let signup = signup.expect("sign-up part");
    let parts = RouterParts::from((None, None, None, None)).with_sign_up(signup);
    build_router(pool.clone(), control.router(), parts)
}

/// Stores the reviewed catalog, its categories switched on as the file says (LIC-003).
async fn store_catalog(pool: &PgPool) {
    let catalog = parse(include_str!("../../../docs/catalog/categories.yaml")).expect("catalog");
    let mut conn = pool.acquire().await.expect("connection");
    load(&mut conn, &catalog).await.expect("catalog stored");
}

/// `GET /b/signup` with no cookie: the status, the `Set-Cookie` lines, `Cache-Control` and the page.
async fn open(app: &Router) -> (StatusCode, Vec<String>, String, String) {
    let request = Request::get(SIGNUP_ROUTE)
        .header(header::HOST, "laftly.test")
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("answer");
    let status = response.status();
    let headers = response.headers();
    let cookies = headers.get_all(header::SET_COOKIE).iter();
    let cookies = cookies.filter_map(|v| v.to_str().ok().map(str::to_owned));
    let cache = headers
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok());
    let cache = cache.unwrap_or_default().to_owned();
    let cookies = cookies.collect();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    let html = String::from_utf8(body.to_vec()).expect("utf-8");
    (status, cookies, cache, html)
}

/// The value of the first hidden field `name` on `html`.
fn hidden(html: &str, name: &str) -> String {
    let at = format!("name=\"{name}\" value=\"");
    let rest = &html[html.find(&at).expect("field") + at.len()..];
    rest[..rest.find('"').expect("end")].to_owned()
}

/// The one pre-session `Set-Cookie` line, checked for every `__Host-` attribute; its `name=value`.
fn pre_session_cookie(cookies: &[String]) -> String {
    let line = cookies
        .iter()
        .find(|c| c.starts_with("__Host-laftly-pre="))
        .expect("the pre-session cookie");
    let attributes: Vec<&str> = line.split(';').map(str::trim).collect();
    for wanted in ["Secure", "HttpOnly", "SameSite=Lax", "Path=/"] {
        assert!(
            attributes.iter().any(|a| a.eq_ignore_ascii_case(wanted)),
            "SEC-042: {wanted} on {line}"
        );
    }
    assert!(
        !attributes
            .iter()
            .any(|a| a.to_ascii_lowercase().starts_with("domain=")),
        "a __Host- cookie has no Domain: {line}"
    );
    attributes[0].to_owned()
}

/// A cookie jar holding only the `name=value` pair, as the browser would send it back.
fn jar_with(pair: &str) -> CookieJar {
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, pair.parse().expect("cookie header"));
    CookieJar::from_headers(&headers)
}

fn secret() -> IdSecret {
    IdSecret::new(1, SecretString::from(SECRET.to_owned())).expect("secret")
}

/// The form's shown channels as a post would carry them, checked for `csrf`.
fn shown(html: &str, csrf: &str) -> Option<Vec<laftly_businesses::api::ConsentChannel>> {
    let fields: Vec<(String, String)> = ["consent_channels", "consent_seal"]
        .iter()
        .map(|n| ((*n).to_owned(), hidden(html, n)))
        .collect();
    ChannelPost::parse(&fields, false, (&secret(), csrf)).shown
}

/// TD-SEC-45 (BIZ-021, CON-019, SEC-042): served without a session, with the pre-session cookie,
/// its CSRF token, the box unticked, the channels sealed for that token alone and `no-store`.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_the_form_is_served_without_a_session(pool: PgPool) {
    store_catalog(&pool).await;
    let (status, cookies, cache, html) = open(&app(&pool)).await;
    assert_eq!(status, StatusCode::OK);
    let pre = pre_session_cookie(&cookies);
    assert!(
        !cookies
            .iter()
            .any(|c| c.starts_with("__Host-laftly-session"))
    );
    assert_eq!(cache, "no-store");
    assert!(html.contains("Sign up your business"));
    let csrf = hidden(&html, "csrf");
    assert_eq!(
        Some(csrf.clone()),
        csrf_token(&jar_with(&pre)),
        "SEC-042: the CSRF token derived from the pre-session cookie"
    );
    let tag = "<input type=\"checkbox\" id=\"consent\" name=\"consent\" value=\"yes\"";
    let tag_at = html.find(tag).expect("the E-SIGN box");
    let tag_end = tag_at + html[tag_at..].find('>').expect("tag end");
    assert!(
        !html[tag_at..tag_end].contains("checked"),
        "CON-019: unticked"
    );
    assert_eq!(hidden(&html, "consent_channels"), "email");
    let sealed = shown(&html, &csrf).expect("the seal verifies for the page's token");
    assert_eq!(sealed, vec![laftly_businesses::api::ConsentChannel::Email]);
    assert!(
        shown(&html, &"0".repeat(64)).is_none(),
        "not for another token"
    );
}

/// TD-SEC-45 (BIZ-021): each visit gets its own pre-session token; the stored switched-on
/// categories are listed with their "Open now" or "Coming later" label.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_the_form_lists_the_stored_categories(pool: PgPool) {
    let app = app(&pool);
    let (_, _, _, empty) = open(&app).await;
    assert!(
        !empty.contains("Open now"),
        "no stored category, none listed"
    );
    store_catalog(&pool).await;
    let (status, _, _, first) = open(&app).await;
    assert_eq!(status, StatusCode::OK);
    assert!(first.contains("Open now") || first.contains("Coming later"));
    let (_, _, _, second) = open(&app).await;
    assert_ne!(hidden(&first, "csrf"), hidden(&second, "csrf"));
}

/// A temporary `file://` directory of fake `record/<list>/<number>` files (D-2954).
struct Records(PathBuf);

impl Records {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("laftly-signup-{}", Uuid::new_v4()));
        let files = [
            ("roc", "ROC100001", format!("{RECORD_HEADER}\n{FULL}\n")),
            (
                "roc",
                "ROC200001",
                "license_number,business_name\n".to_owned(),
            ),
            (
                "city",
                "CL-100001",
                format!("{RECORD_HEADER}\n{CITY_RECORD}\n"),
            ),
        ];
        for (list, number, text) in files {
            let at = dir.join("record").join(list);
            std::fs::create_dir_all(&at).expect("fixture dir");
            std::fs::write(at.join(number), text).expect("record");
        }
        Self(dir)
    }
}

impl Drop for Records {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The catalog and the fake ROC and city lists, stored.
async fn store_lists(pool: &PgPool) {
    store_catalog(pool).await;
    let mut conn = pool.acquire().await.expect("connection");
    let day = date(2026, 11, 12);
    import_roc_list(&mut conn, day, ROC_LIST)
        .await
        .expect("roc");
    import_city_list(&mut conn, day, CITY_LIST)
        .await
        .expect("city");
}

/// What the browser holds after `GET /b/signup`: the pre-session cookie and the form's tokens.
struct Browser {
    pre: String,
    fields: Vec<(String, String)>,
}

async fn browser(app: &Router) -> Browser {
    let (_, cookies, _, html) = open(app).await;
    let fields = ["csrf", "consent_channels", "consent_seal"];
    let fields = fields.iter().map(|n| ((*n).to_owned(), hidden(&html, n)));
    Browser {
        pre: pre_session_cookie(&cookies),
        fields: fields.collect(),
    }
}

/// A typed form: an R-37 plumber with the box ticked, plus `extra`, minus any field in `drop`.
fn typed(b: &Browser, extra: &[(&str, &str)], drop: &[&str]) -> Vec<(String, String)> {
    let base = [
        ("business_name", "Example Plumbing Co"),
        ("email", "owner@example.test"),
        ("category", "plumbing_repair"),
        ("roc_number", "ROC100001"),
        ("consent", "yes"),
    ];
    let base = base.iter().filter(|(k, _)| !drop.contains(k));
    let typed = base
        .chain(extra)
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()));
    let kept = b.fields.iter().filter(|(k, _)| !drop.contains(&k.as_str()));
    kept.cloned().chain(typed).collect()
}

/// `POST /b/signup/start` with `fields`, same-origin unless `site` names another; the answer as
/// [`open`] reads it.
async fn post(
    app: &Router,
    b: &Browser,
    fields: &[(String, String)],
    site: &str,
) -> (StatusCode, Vec<String>, String, String) {
    post_to(app, (SIGNUP_FORM_ROUTE, &b.pre), fields, site).await
}

/// `POST route` with the `Cookie` header `cookie` and `fields`, from `site`: the whole answer.
async fn post_answer(
    app: &Router,
    (route, cookie): (&str, &str),
    fields: &[(String, String)],
    site: &str,
) -> axum::response::Response {
    let enc = |s: &str| {
        let keep = |c: &u8| c.is_ascii_alphanumeric() || b"-._".contains(c);
        s.bytes()
            .map(|c| {
                if keep(&c) {
                    (c as char).to_string()
                } else {
                    format!("%{c:02X}")
                }
            })
            .collect::<String>()
    };
    let body: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect();
    let request = Request::post(route)
        .header(header::HOST, "laftly.test")
        .header("sec-fetch-site", site)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    app.clone().oneshot(request).await.expect("answer")
}

/// `POST route` as [`post_answer`] does it, read as [`open`] reads an answer.
async fn post_to(
    app: &Router,
    at: (&str, &str),
    fields: &[(String, String)],
    site: &str,
) -> (StatusCode, Vec<String>, String, String) {
    let response = post_answer(app, at, fields, site).await;
    let status = response.status();
    let cookies = response.headers().get_all(header::SET_COOKIE).iter();
    let cookies = cookies
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect();
    let cache = response.headers().get(header::CACHE_CONTROL);
    let cache = cache
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (
        status,
        cookies,
        cache,
        String::from_utf8_lossy(&body).into_owned(),
    )
}

/// The sign-up a response's binding cookie names, when its MAC verifies (SEC-019).
fn signed_up(cookies: &[String]) -> Option<Uuid> {
    let line = cookies.iter().find(|c| c.starts_with(SIGNUP_COOKIE))?;
    let pair = line.split(';').next()?;
    bound_signup(&jar_with(pair), &secret())
}

fn vault() -> Vault {
    let key = |k: &str| SecretString::from(k.to_owned());
    Vault::new(&key(SEAL), &key(INDEX), &key(DATABASE)).expect("vault")
}

/// The mailboxes the vault's blind index finds for `address` (D-3262).
async fn mailboxes(pool: &PgPool, address: &str) -> Vec<Uuid> {
    let mut conn = pool.acquire().await.expect("connection");
    let found = mailboxes_of(&mut conn, &vault(), address).await;
    found.expect("lookup")
}

/// Whether `business` waits in needs review (BIZ-016, BIZ-020).
async fn in_review(pool: &PgPool, business: Uuid) -> bool {
    let mut conn = pool.acquire().await.expect("connection");
    let due = review_due(&mut conn, Timestamp::now()).await;
    due.expect("review list").contains(&business)
}

/// Every log event's fields on the test's thread (SEC-048).
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<String>>>);

struct Fields<'a>(&'a mut String);

impl Visit for Fields<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl Subscriber for Events {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        let mut line = String::new();
        event.record(&mut Fields(&mut line));
        self.0.lock().expect("events").push(line);
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// TD-SEC-45 (SEC-014, SEC-015, SEC-042, SEC-048, D-1951): the limit comes first, so a day's
/// refused posts still count; a cross-site post and a wrong CSRF token are 403s that store
/// nothing and are each logged as a `csrf_rejected` security event; once the limit is full a good
/// post stores nothing either.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_limits_and_cross_site_and_csrf_refusals(pool: PgPool) {
    clear_hour_lists(&pool).await;
    let app = app(&pool);
    let b = browser(&app).await;
    let good = typed(&b, &[], &[]);
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    let (status, ..) = post(&app, &b, &good, "cross-site").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "cross-site");
    let mut forged = typed(&b, &[], &["csrf"]);
    forged.push(("csrf".to_owned(), "0".repeat(64)));
    for _ in 0..4 {
        let (status, ..) = post(&app, &b, &forged, "same-origin").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "wrong CSRF token");
    }
    drop(guard);
    let logged = events.0.lock().expect("events").clone();
    let rejected = logged.iter().filter(|l| l.contains("\"csrf_rejected\""));
    assert_eq!(rejected.count(), 5, "SEC-048");
    let (status, cookies, ..) = post(&app, &b, &good, "same-origin").await;
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "SEC-014: the sixth"
    );
    assert_eq!(signed_up(&cookies), None);
    assert!(mailboxes(&pool, "owner@example.test").await.is_empty());
}

/// TD-SEC-45 (CON-019, D-2943, D-3725): a seal not made for this token, an untick, a refused
/// name or a category the class map refuses shows the form again (with its reason where it has
/// one) and stores nothing, not even the typed address's mailbox.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_consent_seal_and_names_refused(pool: PgPool) {
    store_lists(&pool).await;
    let app = app(&pool);
    let b = browser(&app).await;
    let other = browser(&app).await;
    let seal = other.fields.iter().find(|(n, _)| n == "consent_seal");
    let mut swapped = typed(&b, &[], &["consent_seal"]);
    swapped.push(seal.cloned().expect("the other page's seal"));
    let cases = [
        (swapped, CONSENT_AGAIN.split(',').next().expect("text")),
        (typed(&b, &[], &["consent"]), "Tick the box"),
        (
            typed(&b, &[], &["business_name"]),
            "Enter your business name.",
        ),
    ];
    for (fields, reason) in cases {
        let (status, cookies, cache, html) = post(&app, &b, &fields, "same-origin").await;
        assert_eq!((status, cache.as_str()), (StatusCode::OK, "no-store"));
        assert!(html.contains(reason), "{reason}");
        assert!(
            html.contains("value=\"ROC100001\""),
            "what was typed is kept"
        );
        assert_eq!(signed_up(&cookies), None);
    }
    let unknown = typed(&b, &[("category", "not_a_category")], &["category"]);
    let (status, cookies, cache, html) = post(&app, &b, &unknown, "same-origin").await;
    assert_eq!((status, cache.as_str()), (StatusCode::OK, "no-store"));
    assert!(html.contains("value=\"ROC100001\""), "the form again");
    assert_eq!(signed_up(&cookies), None);
    assert!(mailboxes(&pool, "owner@example.test").await.is_empty());
}

/// TD-SEC-45, TD-BIZ-49 (BIZ-001, BIZ-002, BIZ-016, SEC-019, SEC-034, D-3262, D-3641): an R-37
/// sign-up whose name agrees with its record is stored unflagged under the mailbox
/// `mailboxes_of` finds for the typed address, shows the record phone masked, `no-store`, and
/// binds the browser with a `__Host-` cookie whose MAC verifies only unaltered.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_r37_sign_up_binds_and_shows_the_masked_record_phone(pool: PgPool) {
    store_lists(&pool).await;
    let records = Records::new();
    let app = app_reading(&pool, Some(&records));
    let b = browser(&app).await;
    let (status, cookies, cache, html) = post(&app, &b, &typed(&b, &[], &[]), "same-origin").await;
    assert_eq!((status, cache.as_str()), (StatusCode::OK, "no-store"));
    assert!(
        html.contains("(•••) •••-0142"),
        "BIZ-026: the record phone, masked"
    );
    let business = signed_up(&cookies).expect("the binding verifies");
    assert!(!in_review(&pool, business).await, "BIZ-016: not flagged");
    let found = mailboxes(&pool, "owner@example.test").await;
    let mut conn = pool.acquire().await.expect("connection");
    let owners = businesses_of_mailbox(&mut conn, found[0]).await;
    assert_eq!(
        (found.len(), owners.expect("owners")),
        (1, vec![business]),
        "D-3262"
    );
    let line = cookies
        .iter()
        .find(|c| c.starts_with(SIGNUP_COOKIE))
        .expect("binding");
    let attributes: Vec<&str> = line.split(';').map(str::trim).collect();
    for wanted in [
        "Secure",
        "HttpOnly",
        "SameSite=Lax",
        "Path=/",
        "Max-Age=2592000",
    ] {
        assert!(attributes.contains(&wanted), "SEC-019: {wanted}");
    }
    assert!(!line.to_ascii_lowercase().contains("domain="));
    let other = Uuid::new_v4().to_string();
    let value = attributes[0].replacen(&business.to_string(), &other, 1);
    assert_eq!(
        bound_signup(&jar_with(&value), &secret()),
        None,
        "another ID"
    );
    let wrong = IdSecret::new(1, SecretString::from(format!("{SECRET}-x"))).expect("secret");
    assert_eq!(bound_signup(&jar_with(attributes[0]), &wrong), None);
    let made_up = format!(
        "{SIGNUP_COOKIE}={business}.{}.{}",
        "0".repeat(32),
        "0".repeat(64)
    );
    assert_eq!(bound_signup(&jar_with(&made_up), &secret()), None);
}

/// TD-BIZ-49 (BIZ-016, LIC-011, LIC-048, D-2954): a name agreeing with neither record name waits
/// in needs review (`name_mismatch`); a city-list business shows its matched row's record
/// contact; a city match with no single number waits in needs review (`no_record_contact`).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_name_flag_city_contact_and_no_record_contact(pool: PgPool) {
    store_lists(&pool).await;
    let records = Records::new();
    let app = app_reading(&pool, Some(&records));
    let city = ["business_name", "category", "roc_number"];
    let cases = [
        (
            ("Fake Fixers", "plumbing_repair"),
            &["business_name"][..],
            "-0142",
        ),
        (("Sample Yards", "house_cleaning"), &city[..], "-0150"),
        (
            ("Example Window Wash", "house_cleaning"),
            &city[..],
            "Your sign-up is saved",
        ),
    ];
    for (((name, trade), drop, shown), review) in cases.into_iter().zip([true, false, true]) {
        let b = browser(&app).await;
        let extra = [("business_name", name), ("category", trade)];
        let (status, cookies, _, html) =
            post(&app, &b, &typed(&b, &extra, drop), "same-origin").await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains(shown), "{shown}");
        let business = signed_up(&cookies).expect("signed up");
        assert_eq!(in_review(&pool, business).await, review, "{name}");
    }
}

/// TD-BIZ-49 (LIC-008, D-2954): an unreadable record, and no records configured at all, flag
/// nothing and answer 503 with `Retry-After`; the sign-up and its cookie stay.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_an_unreadable_record_changes_nothing(pool: PgPool) {
    store_lists(&pool).await;
    let records = Records::new();
    let bad = app_reading(&pool, Some(&records));
    for app in [bad, app(&pool)] {
        let b = browser(&app).await;
        let fields = typed(&b, &[("roc_number", "ROC200001")], &["roc_number"]);
        let (status, cookies, cache, _) = post(&app, &b, &fields, "same-origin").await;
        assert_eq!(
            (status, cache.as_str()),
            (StatusCode::SERVICE_UNAVAILABLE, "no-store")
        );
        let business = signed_up(&cookies).expect("signed up");
        assert!(!in_review(&pool, business).await, "no flag");
    }
}

/// TD-BIZ-49 (LIC-015, LIC-016, LIC-047, D-2711, D-2712, D-3726, PRIV-016): the pest attestation
/// with its record categories and the BTR number's license are stored through T374's writers; the
/// BTR number is never a septage hauler's ADEQ license; the stored names are the typed ones, never
/// the record's, and the record's email is no mailbox.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_pest_and_agency_writers_and_no_record_value_stored(pool: PgPool) {
    store_lists(&pool).await;
    let records = Records::new();
    let app = app_reading(&pool, Some(&records));
    let b = browser(&app).await;
    let extra = [
        ("category", "pest_control"),
        ("category", "home_inspection"),
        ("category", "septic_pumping"),
        ("pest_license", "yes"),
        ("pest_number", "PM-1234"),
        ("pest_category", "wood_destroying"),
        ("btr_number", "HI-5678"),
    ];
    let (status, cookies, _, html) = post(&app, &b, &typed(&b, &extra, &[]), "same-origin").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("-0142"));
    let business = signed_up(&cookies).expect("signed up");
    let mut conn = pool.acquire().await.expect("connection");
    let parts = holder_for(&mut conn, business, HolderInputs::default()).await;
    let holder = parts.expect("holder").holder;
    let typed = (Agency::HomeInspector, "HI-9999");
    let again = laftly_licensing::api::record_typed_agency_number(
        &mut conn,
        business,
        typed,
        laftly_ops::api::Actor::System,
    )
    .await;
    let stored = Some(laftly_licensing::api::HolderError::AlreadyRecorded);
    assert_eq!(
        again.err(),
        stored,
        "D-4310: the typed BTR number is stored"
    );
    assert!(
        !holder.agencies.contains(&Agency::HomeInspector),
        "LIC-015, D-4310"
    );
    assert!(!holder.agencies.contains(&Agency::SeptageHauler), "LIC-016");
    let pest = holder.pest.expect("LIC-047: the attestation");
    assert_eq!(pest.number(), "PM-1234");
    assert!(pest.holds(PestRecordCategory::WoodDestroying));
    assert!(!pest.holds(PestRecordCategory::WeedControl));
    let names = business_names(&mut conn, business).await.expect("names");
    let names = names.expect("stored");
    assert_eq!(names.business_name, "Example Plumbing Co");
    assert_eq!(names.trade_name, None, "the record's DBA is never stored");
    drop(conn);
    assert!(mailboxes(&pool, "office@example.test").await.is_empty());
}

/// The one right identity code of [`FakeVerify`].
const RIGHT: &str = "246810";

/// Verify: records each send's channel and digits and counts checks; only [`RIGHT`] is right.
#[derive(Clone, Default)]
struct FakeVerify(Arc<Mutex<(Vec<String>, usize)>>);

impl FakeVerify {
    fn seen(&self) -> (Vec<String>, usize) {
        self.0.lock().expect("fake").clone()
    }
}

impl VerifyAdapter for FakeVerify {
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        let digits: String = to.chars().filter(char::is_ascii_digit).collect();
        let sent = format!("{channel:?}:{digits}");
        self.0.lock().expect("fake").0.push(sent);
        Ok("VE-fake".to_owned())
    }

    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        self.0.lock().expect("fake").1 += 1;
        Ok(code == RIGHT)
    }
}

/// A stored sign-up (an R-37 plumber, `extra` added, `drop` left out): the browser, its binding
/// cookie's `name=value` and the business.
async fn signed(app: &Router, extra: &[(&str, &str)], drop: &[&str]) -> (Browser, String, Uuid) {
    let b = browser(app).await;
    let (status, cookies, ..) = post(app, &b, &typed(&b, extra, drop), "same-origin").await;
    assert_eq!(status, StatusCode::OK);
    let line = cookies.iter().find(|c| c.starts_with(SIGNUP_COOKIE));
    let pair = line.and_then(|l| l.split(';').next()).expect("binding");
    (b, pair.to_owned(), signed_up(&cookies).expect("bound"))
}

/// A step's same-site `POST` from browser `b` holding `binding` (none when empty), with its
/// CSRF token and `fields`: the status, `Cache-Control` and the page.
async fn press(
    app: &Router,
    (b, binding): (&Browser, &str),
    route: &str,
    fields: &[(&str, &str)],
) -> (StatusCode, String, String) {
    let csrf = b.fields.iter().find(|(n, _)| n == "csrf").cloned();
    let typed = fields
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()));
    let posted: Vec<(String, String)> = csrf.into_iter().chain(typed).collect();
    let cookie = [b.pre.as_str(), binding].join("; ");
    let (status, _, cache, html) = post_to(app, (route, &cookie), &posted, "same-origin").await;
    (status, cache, html)
}

/// The sign-up's stored identity step and whether its code is done (D-3779).
async fn progress(pool: &PgPool, business: Uuid) -> (Option<Step>, bool) {
    let mut conn = pool.acquire().await.expect("connection");
    let read = signup_progress(&mut conn, business)
        .await
        .expect("progress");
    (read.step(), read.code_done())
}

/// TD-SEC-45 (SEC-019, SEC-042, SEC-048, D-3641): every identity step with no binding cookie,
/// another sign-up's ID under this cookie's MAC or a made-up cookie is a bare `no-store` 403; a
/// cross-site post is refused as a `csrf_rejected` event; a removed business is refused however
/// good its cookie. None of them sends or checks a code or stores a step.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_identity_steps_refuse_a_bad_binding(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify) = (Records::new(), FakeVerify::default());
    let app = app_coding(&pool, Some(&records), Some(&verify));
    let (b, binding, business) = signed(&app, &[], &[]).await;
    let (.., stored) = signed(&app, &[], &[]).await;
    let value = binding.split_once('=').expect("value").1;
    let other = value.replacen(&business.to_string(), &stored.to_string(), 1);
    let zeros = format!("{business}.{}.{}", "0".repeat(32), "0".repeat(64));
    let bad = [
        String::new(),
        format!("{SIGNUP_COOKIE}={other}"),
        format!("{SIGNUP_COOKIE}={zeros}"),
    ];
    for route in [
        CODE_SEND_ROUTE,
        NUMBER_OLD_ROUTE,
        LETTER_ROUTE,
        IDENTITY_CHECK_ROUTE,
    ] {
        for cookie in &bad {
            let (status, cache, _) = press(&app, (&b, cookie), route, &[("code", RIGHT)]).await;
            let answer = (status, cache.as_str());
            assert_eq!(answer, (StatusCode::FORBIDDEN, "no-store"), "{route}");
        }
    }
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    let cookie = format!("{}; {binding}", b.pre);
    let csrf = b.fields.iter().find(|(n, _)| n == "csrf").cloned();
    let posted: Vec<(String, String)> = csrf.into_iter().collect();
    let (status, ..) = post_to(&app, (CODE_SEND_ROUTE, &cookie), &posted, "cross-site").await;
    drop(guard);
    assert_eq!(status, StatusCode::FORBIDDEN, "cross-site");
    let logged = events.0.lock().expect("events").clone();
    assert_eq!(
        logged
            .iter()
            .filter(|l| l.contains("\"csrf_rejected\""))
            .count(),
        1
    );
    let mut conn = pool.acquire().await.expect("connection");
    leave(&mut conn, business, Timestamp::now())
        .await
        .expect("removed");
    drop(conn);
    let (status, ..) = press(&app, (&b, &binding), CODE_SEND_ROUTE, &[]).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "D-3641: only Pending or NeedsReview"
    );
    assert_eq!((verify.seen().0.len(), verify.seen().1), (0, 0));
    assert_eq!(progress(&pool, business).await, (None, false));
    assert_eq!(
        progress(&pool, stored).await,
        (None, false),
        "the other sign-up"
    );
}

/// TD-SEC-45, L-0055 (SEC-042, SEC-048): a cross-site post is refused and recorded before its body
/// is read, so one with a field no form posts is the 403 with its event, never an unrecorded 400;
/// the same post from this site stays a 400 with none.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_a_broken_cross_site_step_is_recorded(pool: PgPool) {
    clear_hour_lists(&pool).await;
    let app = app(&pool);
    let b = browser(&app).await;
    let posted = [("made_up".to_owned(), "1".to_owned())];
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    for (n, route) in (1..).zip([SIGNUP_FORM_ROUTE, CODE_SEND_ROUTE, SERVICE_AREA_ROUTE]) {
        let (status, ..) = post_to(&app, (route, &b.pre), &posted, "cross-site").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{route}: cross-site");
        let (status, ..) = post_to(&app, (route, &b.pre), &posted, "same-origin").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{route}: same-origin");
        let logged = events.0.lock().expect("events").clone();
        let rejected = logged.iter().filter(|l| l.contains("\"csrf_rejected\""));
        assert_eq!(rejected.count(), n, "{route}: one event a refusal");
    }
    drop(guard);
}

/// TD-BIZ-49, TD-SEC-45 (BIZ-002, BIZ-016, BIZ-026, SEC-019, SEC-034, D-3641, D-3779): an R-37
/// sign-up's out-of-order letter or code check shows the contact screen and calls no Verify; after
/// a browser restart its code goes to the bound record's phone, shown masked, however another ROC
/// number is posted (no new check row); in a browser with a business session a wrong code is
/// refused and the right one goes on to the service area; then every step is refused.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_the_identity_code_goes_to_the_bound_record_phone(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify) = (Records::new(), FakeVerify::default());
    let app = app_coding(&pool, Some(&records), Some(&verify));
    let (b, binding, business) = signed(&app, &[], &[]).await;
    for route in [LETTER_ROUTE, IDENTITY_CHECK_ROUTE] {
        let (status, _, html) = press(&app, (&b, &binding), route, &[("code", RIGHT)]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            html.contains("Send the code"),
            "{route}: the contact screen again"
        );
    }
    assert_eq!(
        (verify.seen().0.len(), verify.seen().1),
        (0, 0),
        "no try used"
    );
    let restarted = browser(&app).await;
    let other_roc = [("roc_number", "ROC200001")];
    let (status, cache, html) =
        press(&app, (&restarted, &binding), CODE_SEND_ROUTE, &other_roc).await;
    assert_eq!(
        (status, cache.as_str()),
        (StatusCode::OK, "no-store"),
        "SEC-034"
    );
    assert!(html.contains("(•••) •••-0142"), "BIZ-026: masked");
    let sent = verify.seen().0;
    assert!(sent.len() == 1 && sent[0].starts_with("Sms:") && sent[0].ends_with("5550142"));
    let mut conn = pool.acquire().await.expect("connection");
    let bound = bound_roc_number(&mut conn, business).await.expect("bound");
    assert_eq!(bound.as_deref(), Some("ROC100001"), "no new check row");
    drop(conn);
    assert_eq!(progress(&pool, business).await, (Some(Step::Text), false));
    let pair = format!("{SESSION_COOKIE}=fake-business-session-value");
    let token = csrf_token(&jar_with(&pair)).expect("session token");
    let fields = vec![("csrf".to_owned(), token)];
    let session = Browser { pre: pair, fields };
    let at = (&session, binding.as_str());
    let (status, _, html) = press(&app, at, IDENTITY_CHECK_ROUTE, &[("code", "000000")]).await;
    let refused = CodeProblem::Refused
        .message()
        .split('\'')
        .next()
        .expect("text");
    assert!(
        status == StatusCode::OK && html.contains(refused),
        "A11Y-030"
    );
    let (status, _, html) = press(&app, at, IDENTITY_CHECK_ROUTE, &[("code", RIGHT)]).await;
    assert!(
        status == StatusCode::OK && html.contains("How far do you travel"),
        "BIZ-058"
    );
    assert_eq!(progress(&pool, business).await, (Some(Step::Text), true));
    let (status, ..) = press(&app, (&b, &binding), CODE_SEND_ROUTE, &[]).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "the steps close after the code"
    );
    assert_eq!((verify.seen().0.len(), verify.seen().1), (1, 2));
}

/// TD-SEC-45, TD-BIZ-49 (BIZ-002, BIZ-026, SEC-019): two sign-ups' code sends each reach only
/// their own record contact (the city-list row's phone, then the ROC record's); "That number is
/// old" shows the saved screen, and after it a send, letter or code check shows the saved screen
/// and calls no Verify (D-1712).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_a_code_send_reaches_only_its_own_record(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify) = (Records::new(), FakeVerify::default());
    let app = app_coding(&pool, Some(&records), Some(&verify));
    let city = [
        ("business_name", "Sample Yards"),
        ("category", "house_cleaning"),
    ];
    let drop = ["business_name", "category", "roc_number"];
    let (cb, city_binding, _) = signed(&app, &city, &drop).await;
    let (rb, roc_binding, _) = signed(&app, &[], &[]).await;
    let (status, ..) = press(&app, (&cb, &city_binding), CODE_SEND_ROUTE, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let (status, ..) = press(&app, (&rb, &roc_binding), CODE_SEND_ROUTE, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let sent = verify.seen().0;
    assert!(sent.len() == 2 && sent[0].ends_with("5550150") && sent[1].ends_with("5550142"));
    let (status, _, html) = press(&app, (&cb, &city_binding), NUMBER_OLD_ROUTE, &[]).await;
    assert!(status == StatusCode::OK && html.contains("Your sign-up is saved"));
    for route in [CODE_SEND_ROUTE, LETTER_ROUTE, IDENTITY_CHECK_ROUTE] {
        let (status, cache, html) =
            press(&app, (&cb, &city_binding), route, &[("code", RIGHT)]).await;
        let answer = (status, cache.as_str());
        assert_eq!(answer, (StatusCode::OK, "no-store"), "{route}");
        assert!(html.contains("Your sign-up is saved"), "D-1712: {route}");
    }
    assert_eq!(
        (verify.seen().0.len(), verify.seen().1),
        (2, 0),
        "D-1712: never the old number"
    );
}

/// The email provider: keeps each email's recipient and plain text (BIZ-040).
#[derive(Clone, Default)]
struct FakeMail(Arc<Mutex<Vec<(String, String)>>>);

impl FakeMail {
    fn sent(&self) -> Vec<(String, String)> {
        self.0.lock().expect("fake").clone()
    }
}

impl EmailAdapter for FakeMail {
    async fn send_email(&self, _: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        let mut sent = self.0.lock().expect("fake");
        sent.push((e.to.to_owned(), e.text.to_owned()));
        Ok(format!("re_fake_{}", sent.len()))
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// As [`app_coding`], the email code and the sign-in link emailed through `mail` (T461).
fn app_mailing(pool: &PgPool, records: &Records, verify: &FakeVerify, mail: &FakeMail) -> Router {
    let base = format!("file://{}", records.0.display());
    app_served(pool, &base, verify, mail)
}

/// The sign-up over `pool`, its records under `base`, its codes and emails through the fakes.
fn app_served<V, E>(pool: &PgPool, base: &str, verify: &V, mail: &E) -> Router
where
    V: VerifyAdapter + Clone + Send + Sync + 'static,
    E: EmailAdapter + Clone + Send + Sync + 'static,
{
    let mut pairs = pairs(None);
    pairs.push(("LAFTLY_LICENSE_BASE_URL".to_owned(), base.to_owned()));
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let control = TestControl::from_settings(&settings, pairs.clone()).expect("test control");
    let secret = || SecretString::from(SECRET.to_owned());
    let vault = Some(Arc::new(vault()));
    let postal = ("PO Box 1234, Faketown, AZ 00000", MailboxKind::PoBox);
    let limit = || DailyLimit::new(100, 90).expect("limit");
    let code = MailboxCodeSender::new(secret(), mail.clone(), postal, limit()).expect("code mail");
    let link = SignInLinkSender::new(secret(), mail.clone(), postal, limit()).expect("link mail");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let link = SignInMailer::new(clock, vault.clone(), Some(link));
    let mail = SignupMail::new(vault, Some(code), link);
    let signup = ServedSignUp::with_mail(pool.clone(), pairs, verify.clone(), mail);
    let parts = RouterParts::from((None, None, None, None)).with_sign_up(signup.expect("part"));
    build_router(pool.clone(), control.router(), parts)
}

/// A base ZIP and radius that parse (BIZ-058).
const AREA: [(&str, &str); 2] = [("base_zip", "86403"), ("radius", "25")];

/// The email code screen's title (BIZ-040).
const EMAIL_SCREEN: &str = "Check your email for a code";

/// Takes the identity code of the sign-up `binding` names from browser `b` (T460's steps).
async fn coded(app: &Router, at: (&Browser, &str)) {
    for (route, code) in [(CODE_SEND_ROUTE, ""), (IDENTITY_CHECK_ROUTE, RIGHT)] {
        let (status, ..) = press(app, at, route, &[("code", code)]).await;
        assert_eq!(status, StatusCode::OK, "{route}");
    }
}

/// The 6-digit code in an email's text.
fn code_in(text: &str) -> String {
    let mut words = text.split(|c: char| !c.is_ascii_digit());
    words.find(|w| w.len() == 6).expect("a code").to_owned()
}

/// The business mailboxes with a queued `messaging.email_outbox` row not sent: with every
/// queued row sent at once, a row queued without a provider call would show here.
async fn outbox(pool: &PgPool) -> usize {
    let mut conn = pool.acquire().await.expect("connection");
    let unsent = unsent_business_mailboxes(&mut conn, Timestamp::now()).await;
    unsent.expect("outbox").len()
}

/// The email code `POST` with `code` from browser `b` holding `binding`: status, `Set-Cookie`
/// lines and page.
async fn email_post(
    app: &Router,
    (b, binding): (&Browser, &str),
    code: &str,
) -> (StatusCode, Vec<String>, String) {
    let csrf = b.fields.iter().find(|(n, _)| n == "csrf").cloned();
    let fields: Vec<(String, String)> = csrf
        .into_iter()
        .chain([("code".to_owned(), code.to_owned())])
        .collect();
    let cookie = format!("{}; {binding}", b.pre);
    let (status, cookies, _, html) =
        post_to(app, (EMAIL_CHECK_ROUTE, &cookie), &fields, "same-origin").await;
    (status, cookies, html)
}

/// The business's stored status code.
async fn status_of(pool: &PgPool, id: Uuid) -> &'static str {
    let mut conn = pool.acquire().await.expect("connection");
    let found = business(&mut conn, id).await.expect("business");
    found.status.code()
}

/// Wait for `n` requests to reach their write behind the lock `conn` holds. Read live lock rows
/// on the holding connection so the test needs only three connections and no timing guess.
async fn wait_for_waiters(conn: &mut PgConnection, n: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            // The second writer can queue behind the first writer's tuple lock.
            let waiting = sqlx::query_scalar!(
                r#"WITH RECURSIVE blocked(pid) AS (
                     SELECT pg_backend_pid()
                     UNION
                     SELECT l.pid FROM pg_locks l JOIN blocked b
                       ON b.pid = ANY(pg_blocking_pids(l.pid)) WHERE NOT l.granted
                   ) SELECT count(*) AS "waiting!" FROM blocked WHERE pid <> pg_backend_pid()"#
            )
            .fetch_one(&mut *conn)
            .await
            .expect("waiting requests");
            if waiting == n {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the posts reached the locked business");
}

/// BIZ-058, PRIV-028: one area, one audit pair and one first email across overlapping posts.
#[sqlx::test(migrator = "MIGRATOR")]
async fn overlapping_signup_areas_accept_one_selection(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, id) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let other = [("base_zip", "86404"), ("radius", "31")];
    let mut hold = pool.begin().await.expect("transaction");
    assert!(
        laftly_businesses::api::lock_business_not_left(&mut hold, id)
            .await
            .expect("share lock conflicts with both writers")
    );
    let (first, second, ()) = tokio::join!(
        press(&app, at, SERVICE_AREA_ROUTE, &AREA),
        press(&app, at, SERVICE_AREA_ROUTE, &other),
        async {
            wait_for_waiters(&mut hold, 2).await;
            hold.commit().await.expect("release business");
        }
    );
    for (status, cache, html) in [first, second] {
        assert!(status == StatusCode::OK && cache == "no-store" && html.contains(EMAIL_SCREEN));
    }
    assert_eq!(mail.sent().len(), 1);
    let mut conn = pool.acquire().await.expect("connection");
    let saved = laftly_businesses::api::service_area(&mut conn, id)
        .await
        .expect("read")
        .expect("area")
        .area;
    assert!([("86403", 25), ("86404", 31)].contains(&(saved.base_zip(), saved.radius_miles())));
    let mut fields: Vec<_> =
        laftly_ops::api::export_audit(&mut conn, 0, laftly_ops::api::EXPORT_PAGE_MAX)
            .await
            .expect("area audit")
            .into_iter()
            .filter(|row| row.subject_id == id)
            .filter_map(|row| row.field)
            .filter(|field| matches!(field.as_str(), "base_zip" | "service_radius"))
            .collect();
    fields.sort_unstable();
    assert_eq!(fields, ["base_zip", "service_radius"]);
}

/// TD-SEC-45 (BIZ-016, BIZ-040, BIZ-058, SEC-004, SEC-019, D-3641): the service area and email
/// code steps are refused before identity and the email steps before the service area; the code
/// goes once, only to the sign-up address; a resend's new code stops the earlier one; the right
/// code activates, clears the binding cookie and emails one sign-in link to the owner; then every
/// step is refused and nothing more is sent.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_email_code_activates_and_sends_the_sign_in_link(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, id) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    let all = [SERVICE_AREA_ROUTE, EMAIL_CHECK_ROUTE, EMAIL_RESEND_ROUTE];
    let typed = [AREA[0], AREA[1], ("code", "000000")];
    for route in all {
        let (status, cache, _) = press(&app, at, route, &typed).await;
        assert_eq!(
            (status, cache.as_str()),
            (StatusCode::FORBIDDEN, "no-store"),
            "{route}"
        );
    }
    coded(&app, at).await;
    for route in [EMAIL_CHECK_ROUTE, EMAIL_RESEND_ROUTE] {
        let (status, ..) = press(&app, at, route, &typed).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "BIZ-058: {route} before the area"
        );
    }
    assert!(mail.sent().is_empty());
    let (status, cache, html) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert!(status == StatusCode::OK && cache == "no-store" && html.contains(EMAIL_SCREEN));
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let (status, ..) = press(&app, at, EMAIL_RESEND_ROUTE, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let sent = mail.sent();
    assert_eq!(sent.len(), 2);
    assert!(
        sent.iter().all(|(to, _)| to == "owner@example.test"),
        "BIZ-040: only there"
    );
    let (first, second) = (code_in(&sent[0].1), code_in(&sent[1].1));
    assert_ne!(first, second, "a resend sends a new code");
    let (status, cookies, html) = email_post(&app, at, &first).await;
    let refused = CodeProblem::Refused
        .message()
        .split('\'')
        .next()
        .expect("text");
    assert!(status == StatusCode::OK && html.contains(refused) && cookies.is_empty());
    assert_eq!(status_of(&pool, id).await, "pending");
    let (status, cookies, html) = email_post(&app, at, &second).await;
    assert!(
        status == StatusCode::OK && html.contains("signed up</h1>"),
        "BIZ-031"
    );
    let cleared = format!("{SIGNUP_COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=0");
    assert_eq!(
        cookies,
        vec![cleared],
        "BIZ-016: the binding cookie cleared"
    );
    assert_eq!(status_of(&pool, id).await, "active");
    let sent = mail.sent();
    assert_eq!(sent.len(), 3, "one sign-in link");
    assert!(
        sent[2].0 == "owner@example.test" && sent[2].1.contains("/b/sign-in/"),
        "SEC-004"
    );
    for route in all {
        let (status, ..) = press(&app, at, route, &typed).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "after activation: {route}");
    }
    assert_eq!(mail.sent().len(), 3);
}

/// TD-SEC-45 (BIZ-016, BIZ-020, D-3830): a flagged sign-up's right email code shows the review
/// screen (it waits for review, its status by email, no trade start line), keeps the cookie and
/// sends no sign-in link; the business waits in needs review.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_a_flagged_sign_up_waits_for_review(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let named = [("business_name", "Fake Fixers")];
    let (b, binding, id) = signed(&app, &named, &["business_name"]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    let code = code_in(&mail.sent()[0].1);
    let (status, cookies, html) = email_post(&app, at, &code).await;
    assert!(
        status == StatusCode::OK && cookies.is_empty(),
        "the cookie stays"
    );
    assert!(
        html.contains("wait for a review by hand")
            && html.contains("email you to say where yours stands")
    );
    assert!(
        !html.contains("when requests in your trade start"),
        "D-3830"
    );
    assert_eq!(mail.sent().len(), 1, "no sign-in link");
    assert_eq!(status_of(&pool, id).await, "needs_review");
}

/// TD-SEC-45 (SEC-014, SEC-025, PICK-055): a sixth send in a day for one sign-up, and an
/// eleventh in an hour from one IP, queue no outbox row, call the provider no more, show the
/// same screen and leave the earlier code working.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_email_code_sends_are_capped(pool: PgPool) {
    clear_hour_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let mut last = Vec::new();
    for resends in [5, 4] {
        let (b, binding, _) = signed(&app, &[], &[]).await;
        let at = (&b, binding.as_str());
        coded(&app, at).await;
        let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
        assert_eq!(status, StatusCode::OK);
        for _ in 0..resends {
            let before = (mail.sent().len(), outbox(&pool).await);
            let (status, _, html) = press(&app, at, EMAIL_RESEND_ROUTE, &[]).await;
            assert!(status == StatusCode::OK && html.contains(EMAIL_SCREEN));
            let after = (mail.sent().len(), outbox(&pool).await);
            let sent_before = before.0;
            if sent_before == 5 || sent_before == 9 {
                assert_eq!(
                    after, before,
                    "capped after {sent_before}: nothing queued or sent"
                );
            } else {
                assert_eq!(after.0, before.0 + 1);
            }
        }
        last.push((b, binding));
    }
    let sent = mail.sent();
    assert_eq!(
        sent.len(),
        9,
        "5 for the first sign-up, 4 before the IP cap"
    );
    let codes = [code_in(&sent[4].1), code_in(&sent[8].1)];
    for ((b, binding), code) in last.iter().zip(codes) {
        let (status, _, html) = email_post(&app, (b, binding), &code).await;
        let done = status == StatusCode::OK && html.contains("signed up</h1>");
        assert!(done, "earlier code works: {status}");
    }
}

/// Sends no link: the inbox check's owner presses the link the sign-up itself emailed (T462).
struct NoLinks;

impl SignInMail for NoLinks {
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(Vec::new())
    }

    async fn send_link(
        &self,
        _: &mut PgConnection,
        _: SignInAddress,
        _: &SecretString,
    ) -> Result<(), PortalsError> {
        Ok(())
    }
}

/// The session cookie's `name=value` after pressing the sign-in link in `text` (SEC-004).
async fn signed_in(pool: &PgPool, text: &str) -> String {
    signed_in_page(pool, text).await.0
}

/// The session cookie's `name=value` and the done screen after pressing the sign-in link in `text`.
async fn signed_in_page(pool: &PgPool, text: &str) -> (String, String) {
    let token = text.split("/b/sign-in/").nth(1).expect("a link");
    let link = format!("/b/sign-in/{}", &token[..64]);
    let routes = Router::new().route(
        SIGNIN_LINK_ROUTE,
        axum::routing::post(signin_post::<NoLinks>),
    );
    let clock = Arc::new(SystemClock);
    let app =
        SignIn::new_link_only_for_tests(pool.clone(), clock, Arc::new(NoLinks)).into_router(routes);
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let pre: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let csrf = vec![("csrf".to_owned(), csrf_token(&jar).expect("token"))];
    let (_, cookies, _, html) = post_to(&app, (&link, &pre.join("; ")), &csrf, "same-origin").await;
    let line = cookies.iter().find(|c| c.starts_with(SESSION_COOKIE));
    let session = line.and_then(|l| l.split(';').next()).expect("signed in");
    (session.to_owned(), html)
}

/// `GET` [`INBOX_CHECK_ROUTE`] with `query` and the `Cookie` header `cookie`: status,
/// `Cache-Control` and page.
async fn inbox(app: &Router, cookie: &str, query: &str) -> (StatusCode, String, String) {
    page_at(app, &format!("{INBOX_CHECK_ROUTE}{query}"), cookie).await
}

/// `GET path` with the `Cookie` header `cookie`: status, `Cache-Control` and page.
async fn page_at(app: &Router, path: &str, cookie: &str) -> (StatusCode, String, String) {
    let request = Request::get(path)
        .header(header::HOST, "laftly.test")
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("answer");
    let status = response.status();
    let cache = response.headers().get(header::CACHE_CONTROL).cloned();
    let cache = cache.and_then(|v| v.to_str().ok().map(str::to_owned));
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    let html = String::from_utf8_lossy(&body).into_owned();
    (status, cache.unwrap_or_default(), html)
}

/// The inbox check's same-site `POST` as `session` with its own token and `fields`, from `site`.
async fn inbox_post(
    app: &Router,
    session: &str,
    fields: &[(&str, &str)],
    site: &str,
) -> StatusCode {
    let csrf = csrf_token(&jar_with(session)).expect("token");
    let posted: Vec<(String, String)> = [("csrf", csrf.as_str())]
        .iter()
        .chain(fields)
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let (status, _, cache, _) = post_to(app, (INBOX_CHECK_ROUTE, session), &posted, site).await;
    assert_eq!(cache, "no-store", "SEC-034");
    status
}

/// The owner's stored inbox check, read through `businesses`' `api`.
async fn check_of(pool: &PgPool, business: Uuid) -> EmailCheck {
    let mut conn = pool.acquire().await.expect("connection");
    let team = members(&mut conn, business).await.expect("team");
    let by = Acting {
        business,
        member: team[0].id,
    };
    email_check(&mut conn, by).await.expect("check")
}

/// TD-SEC-45 (BIZ-042, SEC-004, SEC-034, SEC-042, SEC-048, D-462, D-3676): after activation the
/// inbox check is refused without a business session (the Business door's 401 linking to sign-in)
/// and served to the signed-in owner, `no-store`, with no sample pick step; a sample is sent and
/// an answer stored once per person; a cross-site or wrong-token `POST` is a 403 that changes
/// nothing and is a `csrf_rejected` security event.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_sec_45_the_inbox_check_after_activation(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, id) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    let (status, ..) = email_post(&app, at, &code_in(&mail.sent()[0].1)).await;
    assert!(status == StatusCode::OK && status_of(&pool, id).await == "active");
    let (status, cache, html) = inbox(&app, &[b.pre.as_str(), &binding].join("; "), "").await;
    assert_eq!(
        (status, cache.as_str()),
        (StatusCode::UNAUTHORIZED, "no-store")
    );
    assert!(
        html.contains("/b/sign-in") && !html.contains("sample"),
        "SEC-004"
    );
    let fields = [("step", "send_sample")];
    let status = inbox_post(&app, &b.pre, &fields, "same-origin").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "signed out sends nothing");
    assert!(!check_of(&pool, id).await.sample_sent);
    let session = signed_in(&pool, &mail.sent()[1].1).await;
    let (status, cache, html) = inbox(&app, &session, "?app=iphone").await;
    assert!(status == StatusCode::OK && cache == "no-store");
    assert!(
        html.contains("Send me a sample job card") && html.contains("value=\"iphone\" selected")
    );
    assert!(!html.contains("Send a sample pick"), "D-462");
    assert_eq!(
        inbox_post(&app, &session, &fields, "same-origin").await,
        StatusCode::SEE_OTHER
    );
    assert!(
        check_of(&pool, id).await.sample_sent,
        "BIZ-042: the sample sent"
    );
    let (_, _, html) = inbox(&app, &session, "").await;
    assert!(html.contains("Send the sample again") && html.contains("value=\"spam\""));
    for _ in 0..2 {
        let status = inbox_post(&app, &session, &[("answer", "spam")], "same-origin").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
    }
    assert_eq!(
        check_of(&pool, id).await.answer,
        Some(InboxAnswer::SpamOrJunk)
    );
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    let inboxed = [("answer", "inbox")];
    let status = inbox_post(&app, &session, &inboxed, "cross-site").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "cross-site");
    let wrong = owned(&[("csrf", &"0".repeat(64)), ("answer", "inbox")]);
    let (status, ..) = post_to(&app, (INBOX_CHECK_ROUTE, &session), &wrong, "same-origin").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "wrong CSRF token");
    drop(guard);
    let logged = events.0.lock().expect("events").clone();
    let rejected = logged.iter().filter(|l| l.contains("\"csrf_rejected\""));
    assert_eq!(rejected.count(), 2, "SEC-048");
    assert_eq!(
        check_of(&pool, id).await.answer,
        Some(InboxAnswer::SpamOrJunk),
        "unchanged"
    );
}

/// `fields` as owned pairs.
fn owned(fields: &[(&str, &str)]) -> Vec<(String, String)> {
    fields
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// The business's saved after-hours tick, when it has a saved capability row (BIZ-049, BIZ-007).
async fn saved_step(pool: &PgPool, id: Uuid) -> Option<bool> {
    let mut conn = pool.acquire().await.expect("connection");
    let found = capabilities(&mut conn, &[id]).await.expect("capabilities");
    if !found.contains_key(&id) {
        return None;
    }
    Some(business(&mut conn, id).await.expect("business").after_hours)
}

/// An activated R-37 sign-up, its pre-session cookie and the email with its sign-in link.
async fn activated(pool: &PgPool, app: &Router, mail: &FakeMail) -> (Uuid, String, String) {
    let (b, binding, id) = signed(app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(app, at).await;
    press(app, at, SERVICE_AREA_ROUTE, &AREA).await;
    let (status, ..) = email_post(app, at, &code_in(&mail.sent()[0].1)).await;
    assert!(status == StatusCode::OK && status_of(pool, id).await == "active");
    (id, b.pre, mail.sent()[1].1.clone())
}

/// The capability answers posted with `session`'s own token, plus `extra`.
fn answered(session: &str, extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let csrf = csrf_token(&jar_with(session)).expect("token");
    let base = [
        ("csrf", csrf.as_str()),
        ("job_type", "plumbing_repair:leak repair"),
        ("town", "lake_havasu_city"),
        ("largest", "none"),
        ("recurring", "no"),
        ("after_hours", "yes"),
    ];
    owned(&[&base[..], extra].concat())
}

/// TD-BIZ-49 (BIZ-049, BIZ-004, SEC-004, SEC-034, D-2709, D-3676): after activation the capability
/// step is refused without a business session; the first sign-in's done screen keeps its words and
/// links the owner with no saved step to it; it shows the T368 checklist for the R-37 license, every
/// plumbing job type ticked, `no-store`; a post to the check screen reads the answers back and
/// saves nothing.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_the_first_sign_in_links_to_the_capability_step(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (id, pre, link) = activated(&pool, &app, &mail).await;
    let (status, cache, html) = page_at(&app, CAPABILITY_ROUTE, &pre).await;
    assert_eq!(
        (status, cache.as_str()),
        (StatusCode::UNAUTHORIZED, "no-store")
    );
    assert!(html.contains("/b/sign-in") && !html.contains("leak repair"));
    let (session, done) = signed_in_page(&pool, &link).await;
    let linked = format!("href=\"{CAPABILITY_ROUTE}\"");
    assert!(
        done.contains("You're signed in") && done.contains(&linked),
        "D-3676"
    );
    let (status, cache, html) = page_at(&app, CAPABILITY_ROUTE, &session).await;
    assert!(status == StatusCode::OK && cache == "no-store");
    for job in [
        "leak repair",
        "toilet repair",
        "drain clearing",
        "faucet replacement",
    ] {
        let ticked = format!("value=\"plumbing_repair:{job}\" checked");
        assert!(html.contains(&ticked), "BIZ-049: {job} ticked");
    }
    assert!(html.contains("forms.css") && html.contains("Lake Havasu City"));
    let check = format!("{CAPABILITY_ROUTE}?step=check");
    let at = (check.as_str(), session.as_str());
    let (status, _, cache, html) = post_to(&app, at, &answered(&session, &[]), "same-origin").await;
    assert!(status == StatusCode::OK && cache == "no-store");
    assert!(
        html.contains("Save and continue") && html.contains("?step=save\""),
        "BIZ-030"
    );
    assert!(html.contains("After-hours emergency jobs: Yes"));
    assert_eq!(saved_step(&pool, id).await, None, "showing saves nothing");
}

/// TD-BIZ-49 (BIZ-049, BIZ-004, BIZ-007, SEC-042, SEC-048, D-3676): a saved tick outside the offer
/// changes nothing and shows the form again (422, D-7682); a cross-site or wrong-token save is a 403
/// and a `csrf_rejected` event that saves nothing; the save stores the step through `save_capability`
/// with after-hours held back while nobody covers, and answers 303 to the inbox check.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_the_capability_step_saves_through_save_capability(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (id, _, link) = activated(&pool, &app, &mail).await;
    let session = signed_in(&pool, &link).await;
    let save = format!("{CAPABILITY_ROUTE}?step=save");
    let at = (save.as_str(), session.as_str());
    let outside = answered(&session, &[("job_type", "electrical:panel upgrade")]);
    let (status, _, cache, html) = post_to(&app, at, &outside, "same-origin").await;
    assert!(status == StatusCode::UNPROCESSABLE_ENTITY && cache == "no-store");
    assert!(html.contains("Pick the jobs we send you") && !html.contains("panel upgrade"));
    assert!(html.contains("Nothing was saved. "), "L-3453");
    assert_eq!(saved_step(&pool, id).await, None, "BIZ-049: nothing stored");
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    let (status, ..) = post_to(&app, at, &answered(&session, &[]), "cross-site").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "cross-site");
    let mut wrong = answered(&session, &[]);
    wrong[0].1 = "0".repeat(64);
    let (status, ..) = post_to(&app, at, &wrong, "same-origin").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "wrong CSRF token");
    drop(guard);
    let logged = events.0.lock().expect("events").clone();
    let rejected = logged.iter().filter(|l| l.contains("\"csrf_rejected\""));
    assert_eq!(rejected.count(), 2, "SEC-048");
    assert_eq!(saved_step(&pool, id).await, None);
    let answer = post_answer(&app, at, &answered(&session, &[]), "same-origin").await;
    let to = answer.headers().get(header::LOCATION).cloned();
    assert_eq!(answer.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        to.as_ref().and_then(|v| v.to_str().ok()),
        Some(INBOX_CHECK_ROUTE)
    );
    assert_eq!(
        saved_step(&pool, id).await,
        Some(false),
        "BIZ-007: after-hours held back with nobody covering"
    );
    let (_, done) = link_signed_in(&pool, &mail, owner_address(&pool, id).await).await;
    assert!(done.contains("You're signed in") && !done.contains("capability-link"));
}

/// Emails `to` a fresh sign-in link through the server's [`SignInMailer`] and `mail`, then
/// presses it: the session cookie and the done screen.
async fn link_signed_in(pool: &PgPool, mail: &FakeMail, to: SignInAddress) -> (String, String) {
    let secret = SecretString::from(SECRET.to_owned());
    let postal = ("PO Box 1234, Faketown, AZ 00000", MailboxKind::PoBox);
    let limit = DailyLimit::new(100, 90).expect("limit");
    let sender = SignInLinkSender::new(secret, mail.clone(), postal, limit).expect("link mail");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let vault = Some(Arc::new(vault()));
    let mailer = SignInMailer::new(clock, vault, Some(sender));
    let mut db = pool.acquire().await.expect("connection");
    let sent = send_sign_in_link(&mut db, &mailer, to, Timestamp::now()).await;
    sent.expect("link sent");
    drop(db);
    let text = mail.sent().last().expect("a link").1.clone();
    signed_in_page(pool, &text).await
}

/// The owner of business `id`, as acting and as a sign-in address.
async fn owner_of(pool: &PgPool, id: Uuid) -> (Acting, SignInAddress) {
    let mut conn = pool.acquire().await.expect("connection");
    let team = members(&mut conn, id).await.expect("team");
    let owner = team.iter().find(|m| m.owner).expect("owner");
    let by = Acting {
        business: id,
        member: owner.id,
    };
    let to = SignInAddress {
        business: id,
        mailbox: owner.mailbox,
    };
    (by, to)
}

/// The owner of business `id`'s sign-in address.
async fn owner_address(pool: &PgPool, id: Uuid) -> SignInAddress {
    owner_of(pool, id).await.1
}

/// A member of business `id` who is not its owner, added by the owner at a fake address.
async fn teammate(pool: &PgPool, id: Uuid) -> SignInAddress {
    let (by, _) = owner_of(pool, id).await;
    let mut conn = pool.acquire().await.expect("connection");
    let mailbox = mailbox_for(&mut conn, &vault(), "crew@x.example").await;
    let mailbox = mailbox.expect("mailbox");
    let added = add_member(&mut conn, by, mailbox, Roles::BOTH, Timestamp::now()).await;
    added.expect("member");
    SignInAddress {
        business: id,
        mailbox,
    }
}

/// TD-BIZ-49 (BIZ-049, SEC-004, SEC-034, SEC-048, D-3676): a signed-in member who is not the owner
/// gets no capability link on the done screen, and the step's `GET` and `POST` answer the one 404
/// with `no-store` and an `authz_denied` event each, saving nothing.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_49_a_member_who_is_not_the_owner_gets_the_404(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (id, ..) = activated(&pool, &app, &mail).await;
    let (session, done) = link_signed_in(&pool, &mail, teammate(&pool, id).await).await;
    assert!(done.contains("You're signed in") && !done.contains("capability-link"));
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    let (status, cache, html) = page_at(&app, CAPABILITY_ROUTE, &session).await;
    assert_eq!(
        (status, cache.as_str()),
        (StatusCode::NOT_FOUND, "no-store")
    );
    assert!(!html.contains("leak repair"));
    let save = format!("{CAPABILITY_ROUTE}?step=save");
    let at = (save.as_str(), session.as_str());
    let (status, _, cache, _) = post_to(&app, at, &answered(&session, &[]), "same-origin").await;
    assert_eq!(
        (status, cache.as_str()),
        (StatusCode::NOT_FOUND, "no-store")
    );
    drop(guard);
    let logged = events.0.lock().expect("events").clone();
    let denied = logged.iter().filter(|l| l.contains("\"authz_denied\""));
    assert_eq!(denied.count(), 2, "SEC-048");
    assert_eq!(saved_step(&pool, id).await, None, "nothing saved");
}

/// Hold the route pool's sole connection on its return after the signup commits.
/// Closing that pool then refuses follow-up checkouts without changing the database.
#[derive(Default)]
struct SignupCommit {
    committed: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl SignupCommit {
    fn route_pool(self: &Arc<Self>, db: &PgPool) -> PgPool {
        let barrier = self.clone();
        sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .after_release(move |conn, _| {
                let barrier = barrier.clone();
                Box::pin(async move {
                    barrier.hold_committed(conn).await;
                    Ok(true)
                })
            })
            .connect_lazy_with(db.connect_options().as_ref().clone())
    }

    async fn hold_committed(&self, conn: &mut PgConnection) {
        let addresses = mailboxes_of(conn, &vault(), "owner@example.test")
            .await
            .expect("mailboxes");
        if let Some(&id) = addresses.first()
            && !businesses_of_mailbox(conn, id)
                .await
                .expect("owners")
                .is_empty()
        {
            self.committed.notify_one();
            self.release.notified().await;
        }
    }

    async fn interrupt(&self, pool: &PgPool) {
        self.committed.notified().await;
        let closed = pool.close();
        self.release.notify_one();
        closed.await;
    }
}

/// L-0052, SEC-019, SEC-034: the committed account and its binding survive
/// checkout loss. A later identity request can resume with that binding.
#[sqlx::test(migrator = "MIGRATOR")]
async fn signup_checkout_failure_keeps_the_committed_binding(pool: PgPool) {
    store_lists(&pool).await;
    let barrier = Arc::new(SignupCommit::default());
    let route_pool = barrier.route_pool(&pool);
    let signup = app(&route_pool);
    let b = browser(&signup).await;
    let fields = typed(
        &b,
        &[("category", "house_cleaning")],
        &["category", "roc_number"],
    );
    let submit = post(&signup, &b, &fields, "same-origin");
    let interrupted = async { tokio::join!(submit, barrier.interrupt(&route_pool)) };
    let ((status, cookies, cache, _), ()) =
        tokio::time::timeout(std::time::Duration::from_secs(10), interrupted)
            .await
            .expect("committed before checkout failure");
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(cache, "no-store");
    let business = signed_up(&cookies).expect("verified binding");
    let mailbox = mailboxes(&pool, "owner@example.test").await[0];
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(
        businesses_of_mailbox(&mut db, mailbox)
            .await
            .expect("owner"),
        [business]
    );
    let names = business_names(&mut db, business).await.expect("names");
    let names = names.expect("L-3451: stored with the sign-up");
    assert_eq!(names.business_name, "Example Plumbing Co");
    drop(db);
    let binding = cookies
        .iter()
        .find(|line| line.starts_with(SIGNUP_COOKIE))
        .and_then(|line| line.split(';').next())
        .expect("binding cookie");
    let (status, cache, html) = press(&app(&pool), (&b, binding), CODE_SEND_ROUTE, &[]).await;
    assert_eq!((status, cache.as_str()), (StatusCode::OK, "no-store"));
    assert!(html.contains("Your sign-up is saved"));
    assert!(
        in_review(&pool, business).await,
        "L-3451: the step records the match"
    );
}

/// L-0229, BIZ-049: a stale town invalidates review and direct save. Keep
/// offered ticks and send the corrected form back through the check screen.
#[sqlx::test(migrator = "MIGRATOR")]
async fn unavailable_town_requires_correction_before_capability_save(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (id, _, link) = activated(&pool, &app, &mail).await;
    let session = signed_in(&pool, &link).await;
    let fields = answered(&session, &[("town", "former_town")]);
    for step in ["check", "save"] {
        let path = format!("{CAPABILITY_ROUTE}?step={step}");
        let at = (path.as_str(), session.as_str());
        let (status, _, _, html) = post_to(&app, at, &fields, "same-origin").await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains(r#"id="towns-error""#));
        assert!(html.contains(r#"value="lake_havasu_city" checked"#));
        assert!(html.contains(&format!(r#"action="{CAPABILITY_ROUTE}?step=check""#)));
        assert!(!html.contains("former_town") && !html.contains("Save and continue"));
        assert_eq!(saved_step(&pool, id).await, None);
    }
}

/// TD-BIZ-49, BIZ-049, L-2713: reject malformed typed limits before writing the step.
#[sqlx::test(migrator = "MIGRATOR")]
async fn malformed_largest_job_keeps_the_amount_and_saves_nothing(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (id, _, link) = activated(&pool, &app, &mail).await;
    let session = signed_in(&pool, &link).await;
    let save = format!("{CAPABILITY_ROUTE}?step=save");
    let at = (save.as_str(), session.as_str());
    for amount in ["1,2", "$$12"] {
        let mut fields = answered(&session, &[("largest_amount", amount)]);
        fields
            .iter_mut()
            .find(|(k, _)| k == "largest")
            .expect("largest")
            .1 = "typed".to_owned();
        let (status, _, _, html) = post_to(&app, at, &fields, "same-origin").await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("largest-error"));
        assert!(html.contains(&format!("value=\"{amount}\"")));
        assert_eq!(saved_step(&pool, id).await, None);
    }
}

/// TD-BIZ-49 (BIZ-049, LIC-002; Hermes L-2716, review): a trade switched off while the save waits
/// is refused, and the form drawn again says nothing was saved (L-3453, D-7682) and no longer offers
/// it, so the next press can save.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_refused_capability_save_shows_the_checklist_as_it_is_now(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (id, _, link) = activated(&pool, &app, &mail).await;
    let session = signed_in(&pool, &link).await;
    let mut hold = pool.begin().await.expect("holder");
    let held = laftly_businesses::api::lock_business_not_left(&mut hold, id).await;
    assert_eq!(held, Ok(true));
    let fields = answered(&session, &[]);
    let save = format!("{CAPABILITY_ROUTE}?step=save");
    let owner = laftly_ops::api::Actor::Owner(Uuid::from_u128(17));
    let ((status, _, _, html), ()) = tokio::join!(
        post_to(&app, (&save, &session), &fields, "same-origin"),
        async {
            wait_for_waiters(&mut hold, 1).await;
            let off = set_category_enabled(&mut hold, "plumbing_repair", false, owner).await;
            assert_eq!(off, Ok(true));
            hold.commit().await.expect("switched off");
        }
    );
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "L-3453");
    assert!(html.contains("<title>Error: Pick the jobs we send you"));
    let words = "Nothing was saved. Your license does not cover some of these job types. \
                 Check the list and save again.";
    assert!(html.contains(&format!("<a href=\"#job-types\">{words}</a>")));
    assert!(html.contains(&format!("class=\"field-error\">Error: {words}</p>")));
    assert!(
        !html.contains("value=\"plumbing_repair:"),
        "not offered again"
    );
    assert_eq!(saved_step(&pool, id).await, None);
}

/// LIC-002, BIZ-021, L-1403: a stale checkbox cannot mint a mailbox. A trade the
/// owner enables despite its file default can join the waitlist without a license.
#[sqlx::test(migrator = "MIGRATOR")]
async fn signup_uses_current_category_switches(pool: PgPool) {
    use laftly_ops::api::Actor;

    store_lists(&pool).await;
    let app = app(&pool);
    let b = browser(&app).await;
    let owner = Actor::Owner(Uuid::from_u128(17));
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(
        set_category_enabled(&mut db, "plumbing_repair", false, owner).await,
        Ok(true)
    );
    let (status, cookies, _, html) = post(&app, &b, &typed(&b, &[], &[]), "same-origin").await;
    assert_eq!(status, StatusCode::OK);
    assert!(!html.contains("value=\"plumbing_repair\""));
    assert_eq!(signed_up(&cookies), None);
    assert!(mailboxes(&pool, "owner@example.test").await.is_empty());

    assert_eq!(
        set_category_enabled(&mut db, "junk_removal", true, owner).await,
        Ok(true)
    );
    let (_, _, _, html) = open(&app).await;
    assert!(html.contains("value=\"junk_removal\""));
    let fields = typed(
        &b,
        &[("category", "junk_removal")],
        &["category", "roc_number"],
    );
    let (status, _, _, html) = post(&app, &b, &fields, "same-origin").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("on the waitlist for Junk removal"));
    assert!(html.contains("everyone waiting is told at once"));
    let mailbox = mailboxes(&pool, "owner@example.test").await[0];
    let businesses = businesses_of_mailbox(&mut db, mailbox)
        .await
        .expect("owner");
    assert_eq!(businesses.len(), 1);
    let account = business(&mut db, businesses[0]).await.expect("business");
    assert_eq!(account.status.code(), "waitlist");
}

#[path = "support/clear_hour.rs"]
mod clear_hour;

/// [`store_lists`] for a test that fills an hourly or Arizona-day limit on the real clock, never
/// started just before the hour turns. At the end of the file because `kit/prompts` cites lines
/// above.
async fn clear_hour_lists(pool: &PgPool) {
    clear_hour::clear_of_the_hour().await;
    store_lists(pool).await;
}

/// BIZ-001, FEE-036, R11 (Hermes L-3317): a sign-up whose Stripe customer could not be made is
/// still stored and shows its next screen, with one warning that names no value; the Confirm press
/// makes the customer.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_failed_stripe_customer_is_logged_once_and_the_sign_up_goes_on(pool: PgPool) {
    store_lists(&pool).await;
    let records = Records::new();
    let app = app_reading(&pool, Some(&records));
    let b = browser(&app).await;
    // Other tests reach the same warning on threads that listen to nothing, which would turn it off
    // for the whole program; a listener for every thread keeps it on (D-1850).
    let _ = tracing::subscriber::set_global_default(Events::default());
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    let (status, cookies, _, html) = post(&app, &b, &typed(&b, &[], &[]), "same-origin").await;
    drop(guard);
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("(•••) •••-0142"), "the next screen");
    let business = signed_up(&cookies).expect("stored");
    let logged = events.0.lock().expect("events").clone();
    let warned: Vec<&String> = logged
        .iter()
        .filter(|l| l.contains("Stripe customer"))
        .collect();
    assert_eq!(warned.len(), 1, "{logged:?}");
    for value in [&business.to_string(), "owner@example.test", "ROC100001"] {
        assert!(!warned[0].contains(value));
    }
}

/// L-3464 (BIZ-040): one code send reads the sign-up mailbox once, so the code is opened for the
/// mailbox it is mailed to.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_code_send_reads_the_sign_up_mailbox_once(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, _) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    // As in the Stripe warning test: a listener for every thread keeps the statement log on.
    let _ = tracing::subscriber::set_global_default(Events::default());
    let events = Events::default();
    let guard = tracing::subscriber::set_default(events.clone());
    let (status, ..) = press(&app, at, EMAIL_RESEND_ROUTE, &[]).await;
    drop(guard);
    assert_eq!((status, mail.sent().len()), (StatusCode::OK, 2));
    let logged = events.0.lock().expect("events").clone();
    let read = "SELECT mailbox_id FROM businesses.signup";
    assert_eq!(logged.iter().filter(|l| l.contains(read)).count(), 1);
}

/// A pool of one connection that waits a second for it: a call made while the caller holds it
/// fails (L-3442, L-3184).
fn pool_of_one(pool: &PgPool) -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(1))
        .connect_lazy_with(pool.connect_options().as_ref().clone())
}

/// An outside service that answers only while the route holds no connection of its pool of one.
#[derive(Clone)]
struct NeedsPool<T>(PgPool, T);

impl<T> NeedsPool<T> {
    async fn free(&self) -> Result<&T, AdapterError> {
        let taken = self.0.acquire().await;
        taken.map(|_| &self.1).map_err(|_| AdapterError::NotSent)
    }
}

impl EmailAdapter for NeedsPool<FakeMail> {
    async fn send_email(&self, k: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        self.free().await?.send_email(k, e).await
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// L-3442 (BIZ-040, D-2206): the first email code and a resend go out while the route holds no
/// database connection.
#[sqlx::test(migrator = "MIGRATOR")]
async fn an_email_code_goes_out_with_no_connection_held(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, _) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let one = pool_of_one(&pool);
    let base = format!("file://{}", records.0.display());
    let app = app_served(&one, &base, &verify, &NeedsPool(one.clone(), mail.clone()));
    for (n, route) in [(1, SERVICE_AREA_ROUTE), (2, EMAIL_RESEND_ROUTE)] {
        let fields: &[(&str, &str)] = if n == 1 { &AREA } else { &[] };
        let (status, _, html) = press(&app, at, route, fields).await;
        assert!(
            status == StatusCode::OK && html.contains(EMAIL_SCREEN),
            "{route}"
        );
        assert_eq!(mail.sent().len(), n, "{route}");
    }
}

impl VerifyAdapter for NeedsPool<FakeVerify> {
    async fn send_code(
        &self,
        key: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.free().await?.send_code(key, to, channel).await
    }

    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        self.free().await?.check_code(to, code).await
    }
}

/// The outside license records on 127.0.0.1, answering the plumber's record only while a
/// connection of `one` is free, else the 500 that reads as unreadable (LIC-008); its base URL.
async fn records_needing(one: &PgPool) -> String {
    let source = NeedsPool(one.clone(), format!("{RECORD_HEADER}\n{FULL}\n"));
    let answer = move || {
        let source = source.clone();
        async move {
            let read = source.free().await.cloned();
            read.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
        }
    };
    let app = Router::new().route("/record/roc/ROC100001", axum::routing::get(answer));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await;
    let listener = listener.expect("listener");
    let at = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{at}")
}

/// L-3184 (BIZ-002, LIC-008): the form, the same form again and every identity step read the
/// outside record, and send and check the code, while the route holds no database connection.
#[sqlx::test(migrator = "MIGRATOR")]
async fn the_record_lookup_holds_no_connection(pool: PgPool) {
    store_lists(&pool).await;
    let one = pool_of_one(&pool);
    let base = records_needing(&one).await;
    let verify = NeedsPool(one.clone(), FakeVerify::default());
    let app = app_served(&one, &base, &verify, &FakeMail::default());
    let (b, binding, id) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    let cookie = format!("{}; {binding}", b.pre);
    let fields = typed(&b, &[], &[]);
    let again = post_to(&app, (SIGNUP_FORM_ROUTE, &cookie), &fields, "same-origin").await;
    assert!(again.0 == StatusCode::OK && again.3.contains("(•••) •••-0142"));
    coded(&app, at).await;
    assert_eq!(progress(&pool, id).await, (Some(Step::Text), true));
    let (b, binding, _) = signed(&app, &[], &[]).await;
    let (status, _, html) = press(&app, (&b, &binding), NUMBER_OLD_ROUTE, &[]).await;
    assert!(status == StatusCode::OK && html.contains("Your sign-up is saved"));
}

/// Mail whose provider, on the sign-in link, closes the route's pool: the business is active and
/// every read after it fails (L-3446).
#[derive(Clone)]
struct ClosesPool(PgPool, FakeMail);

impl EmailAdapter for ClosesPool {
    async fn send_email(&self, k: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        if e.text.contains("/b/sign-in/") {
            self.0.close().await;
        }
        self.1.send_email(k, e).await
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// L-3446 (BIZ-016, BIZ-031, BIZ-040, SEC-019): a right email code whose done screen could not be
/// read shows it when the same browser posts the same code again, and clears the cookie; a wrong
/// code, another step or a browser without the cookie still gets the 403, and no second sign-in
/// link goes out.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_right_email_code_posted_again_reaches_the_done_screen(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, id) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    let code = code_in(&mail.sent()[0].1);
    let one = pool_of_one(&pool);
    let base = format!("file://{}", records.0.display());
    let closing = app_served(&one, &base, &verify, &ClosesPool(one.clone(), mail.clone()));
    let (status, ..) = email_post(&closing, at, &code).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(status_of(&pool, id).await, "active");
    let wrong = if code == "000000" { "000001" } else { "000000" };
    for (at, code) in [(at, wrong), ((&b, ""), code.as_str())] {
        let (status, ..) = email_post(&app, at, code).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    for route in [SERVICE_AREA_ROUTE, EMAIL_RESEND_ROUTE] {
        let (status, ..) = press(&app, at, route, &[]).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{route}");
    }
    let (status, cookies, html) = email_post(&app, at, &code).await;
    assert!(status == StatusCode::OK && html.contains("signed up</h1>"));
    assert!(cookies.iter().any(|c| c.contains("Max-Age=0")), "cleared");
    assert_eq!(mail.sent().len(), 2, "one code, one sign-in link");
}

/// L-3446 (BIZ-016, BIZ-020): the same for a flagged sign-up: its review screen again.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_right_email_code_posted_again_shows_the_review_screen(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let named = [("business_name", "Fake Fixers")];
    let (b, binding, _) = signed(&app, &named, &["business_name"]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    let code = code_in(&mail.sent()[0].1);
    for _ in 0..2 {
        let (status, _, html) = email_post(&app, at, &code).await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("wait for a review by hand"));
    }
}

/// L-3451 (BIZ-016, LIC-008, SEC-019): a sign-up whose record could not be read is finished by
/// its own browser from any identity step: the step records the match, and the right codes make
/// the business active.
#[sqlx::test(migrator = "MIGRATOR")]
async fn an_identity_step_records_the_match_the_form_could_not(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let record = records.0.join("record").join("roc").join("ROC100001");
    let good = std::fs::read(&record).expect("record");
    std::fs::write(&record, "license_number\n").expect("bad record");
    let b = browser(&app).await;
    let (status, cookies, ..) = post(&app, &b, &typed(&b, &[], &[]), "same-origin").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    std::fs::write(&record, good).expect("good record");
    let line = cookies.iter().find(|c| c.starts_with(SIGNUP_COOKIE));
    let binding = line.and_then(|l| l.split(';').next()).expect("binding");
    let at = (&b, binding);
    coded(&app, at).await;
    let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, html) = email_post(&app, at, &code_in(&mail.sent()[0].1)).await;
    assert!(status == StatusCode::OK && html.contains("signed up</h1>"));
    let id = signed_up(&cookies).expect("bound");
    assert_eq!(status_of(&pool, id).await, "active");
}

/// D-7642 (BIZ-040, SEC-004): the request that took the right email code ended before any sign-in
/// link was made; the same code again sends the one link and shows the done screen, and a third
/// post sends no other.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_right_email_code_posted_again_sends_the_link_never_made(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, id) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    let code = code_in(&mail.sent()[0].1);
    let mailbox = mailboxes(&pool, "owner@example.test").await[0];
    let mut db = pool.acquire().await.expect("db");
    let key = SecretString::from(SECRET.to_owned());
    let to = (id, mailbox);
    let taken =
        laftly_businesses::api::confirm_mailbox(&mut db, &key, to, &code, Timestamp::now()).await;
    assert_eq!(taken, Ok(true));
    drop(db);
    assert_eq!(status_of(&pool, id).await, "active");
    for _ in 0..2 {
        let (status, _, html) = email_post(&app, at, &code).await;
        assert!(status == StatusCode::OK && html.contains("signed up</h1>"));
        let sent = mail.sent();
        assert_eq!(sent.len(), 2, "one code, one sign-in link");
        assert!(sent[1].1.contains("/b/sign-in/"));
    }
}

/// D-7642 (BIZ-040, SEC-004, SEC-014): two presses of the taken code at once, both waiting on the
/// member's link lock, send one sign-in link between them, and both show the done screen.
#[sqlx::test(migrator = "MIGRATOR")]
async fn two_presses_of_a_taken_code_send_one_link(pool: PgPool) {
    store_lists(&pool).await;
    let (records, verify, mail) = (Records::new(), FakeVerify::default(), FakeMail::default());
    let app = app_mailing(&pool, &records, &verify, &mail);
    let (b, binding, id) = signed(&app, &[], &[]).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let (status, ..) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    let code = code_in(&mail.sent()[0].1);
    let (owner, to) = owner_of(&pool, id).await;
    let mut hold = pool.begin().await.expect("transaction");
    let key = SecretString::from(SECRET.to_owned());
    let of = (id, to.mailbox);
    let taken =
        laftly_businesses::api::confirm_mailbox(&mut hold, &key, of, &code, Timestamp::now()).await;
    assert_eq!(taken, Ok(true));
    hold.commit().await.expect("code taken, no link made");
    let mut hold = pool.begin().await.expect("transaction");
    sqlx::query!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended('portals.login_link:' || $1::uuid::text, 0))) AS lock"#,
        owner.member,
    )
    .fetch_one(&mut *hold)
    .await
    .expect("the member's link lock");
    let (first, second, ()) = tokio::join!(
        email_post(&app, at, &code),
        email_post(&app, at, &code),
        async {
            wait_for_waiters(&mut hold, 2).await;
            hold.commit().await.expect("release the lock");
        }
    );
    for (status, _, html) in [first, second] {
        assert!(status == StatusCode::OK && html.contains("signed up</h1>"));
    }
    assert_eq!(mail.sent().len(), 2, "one code, one sign-in link");
}
