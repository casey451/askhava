//! T916, TD-BIZ-32, BIZ-052, SEC-041, D-6165/D-6167; fake data only.
//! Feature builds use only the exact synthetic opener; default builds exercise shape refusal.
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use jiff::civil::date;
use laftly_adapters::api::{
    AdapterError, CodeChannel, Email, EmailAdapter, IdempotencyKey, VerifyAdapter,
};
use laftly_businesses::api::{LinkRefusal, ReviewSite, business, review_links};
use laftly_catalog::api::{load, parse};
use laftly_core::api::{Clock, IdSecret, MIGRATOR, SystemClock, TEST_CONTROL_COMPILED, brand};
use laftly_licensing::api::{RECORD_HEADER, import_city_list, import_roc_list};
use laftly_messaging::api::{DailyLimit, MailboxCodeSender, MailboxKind, SignInLinkSender};
use laftly_portals::api::{
    CODE_SEND_ROUTE, CookieJar, EMAIL_CHECK_ROUTE, IDENTITY_CHECK_ROUTE, SERVICE_AREA_ROUTE,
    SIGNUP_FORM_ROUTE, SIGNUP_ROUTE,
};
use laftly_privacy::api::Vault;
use laftly_server::business_signin::SignInMailer;
use laftly_server::business_signup::{SIGNUP_COOKIE, ServedSignUp, SignupMail, bound_signup};
use laftly_server::{RouterParts, build_router};
use secrecy::SecretString;
use sqlx::{PgPool, types::Uuid};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};
use tower::ServiceExt;

const SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const DATABASE: &str = "postgres://fake@127.0.0.1:1/none";
/// Two distinct fake 32-byte vault keys, version 1.
const SEAL: &str = "1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const INDEX: &str = "1:BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ=";

/// The fake record of `ROC100001` and the city-list row's record.
const FULL: &str = "ROC100001,Example Plumbing Co,Sample Pipes,928-555-0142,mobile,office@example.invalid,12 Test St,Lake Havasu City,86403";
const ROC_LIST: &str = "license_number,class,status,issued_on\n\
ROC100001,R-37,Active,2015-06-01\nROC200001,R-37,Active,2016-01-02\n";
const CITY_LIST: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-100001,Sample Yard Care LLC,Sample Yards,Fake Owner Person,2020-02-03\n\
CL-100002,Example Window Wash,,,2021-07-08\nCL-100003,Example Window Wash,,,2022-01-01\n";

/// Test fixture or adapter operation.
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
/// Stores the reviewed catalog, its categories switched on as the file says (LIC-003).
async fn store_catalog(pool: &PgPool) {
    let catalog = parse(include_str!("../../../docs/catalog/categories.yaml")).expect("catalog");
    let mut conn = pool.acquire().await.expect("connection");
    load(&mut conn, &catalog).await.expect("catalog stored");
}

/// Open the real form, preserving the browser's pre-session and consent tokens.
async fn open(app: &Router, es: bool) -> (StatusCode, Vec<String>, String, String) {
    let request = Request::get(if es {
        "/b/signup?lang=es"
    } else {
        SIGNUP_ROUTE
    })
    .header(header::HOST, "laftly.test")
    .body(Body::empty())
    .expect("request");
    read(app.clone().oneshot(request).await.expect("answer")).await
}

/// The value of the first hidden field `name` on `html`.
fn hidden(html: &str, name: &str) -> String {
    let at = format!("name=\"{name}\" value=\"");
    let rest = &html[html.find(&at).expect("field") + at.len()..];
    rest[..rest.find('"').expect("end")].to_owned()
}

/// The pre-session cookie's name/value pair, without exposing it in assertion messages.
fn pre_session_cookie(cookies: &[String]) -> String {
    cookies
        .iter()
        .find(|c| c.starts_with("__Host-laftly-pre="))
        .and_then(|c| c.split(';').next())
        .expect("pre-session")
        .to_owned()
}

/// A cookie jar holding only the `name=value` pair, as the browser would send it back.
fn jar_with(pair: &str) -> CookieJar {
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, pair.parse().expect("cookie header"));
    CookieJar::from_headers(&headers)
}

/// Test fixture or adapter operation.
fn secret() -> IdSecret {
    IdSecret::new(1, SecretString::from(SECRET.to_owned())).expect("secret")
}

/// A temporary `file://` directory of fake `record/<list>/<number>` files (D-2954).
struct Records(PathBuf);

impl Records {
    /// Test fixture or adapter operation.
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("laftly-signup-{}", Uuid::new_v4()));
        let at = dir.join("record").join("roc");
        std::fs::create_dir_all(&at).expect("fixture dir");
        std::fs::write(at.join("ROC100001"), format!("{RECORD_HEADER}\n{FULL}\n")).expect("record");
        Self(dir)
    }
}

impl Drop for Records {
    /// Test fixture or adapter operation.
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

/// Test fixture or adapter operation.
async fn browser(app: &Router, es: bool) -> Browser {
    let (status, cookies, cache, html) = open(app, es).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cache, "no-store");
    let fields = ["csrf", "consent_channels", "consent_seal"];
    let fields = fields.iter().map(|n| ((*n).to_owned(), hidden(&html, n)));
    let mut fields: Vec<_> = fields.collect();
    if es {
        fields.push(("lang".to_owned(), "es".to_owned()));
    }
    Browser {
        pre: pre_session_cookie(&cookies),
        fields,
    }
}

/// A typed form: an R-37 plumber with the box ticked, plus `extra`, minus any field in `drop`.
fn typed(b: &Browser, extra: &[(&str, &str)], drop: &[&str]) -> Vec<(String, String)> {
    let base = [
        ("business_name", "Example Plumbing Co"),
        ("email", "owner@example.invalid"),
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

/// Drive the actual route and read status, cookies, cache and response body.
async fn post_to(
    app: &Router,
    at: (&str, &str),
    fields: &[(String, String)],
    site: &str,
) -> (StatusCode, Vec<String>, String, String) {
    read(post_answer(app, at, fields, site).await).await
}

/// Extract the response without logging the body or cookie values.
async fn read(response: axum::response::Response) -> (StatusCode, Vec<String>, String, String) {
    let status = response.status();
    let cookies = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect();
    let cache = response
        .headers()
        .get(header::CACHE_CONTROL)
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

/// Test fixture or adapter operation.
fn vault() -> Vault {
    let key = |k: &str| SecretString::from(k.to_owned());
    Vault::new(&key(SEAL), &key(INDEX), &key(DATABASE)).expect("vault")
}

const RIGHT: &str = "246810";

/// Verify: records each send's channel and digits and counts checks; only [`RIGHT`] is right.
#[derive(Clone, Default)]
struct FakeVerify(Arc<Mutex<(Vec<String>, usize)>>);

impl VerifyAdapter for FakeVerify {
    /// Test fixture or adapter operation.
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

    /// Test fixture or adapter operation.
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        self.0.lock().expect("fake").1 += 1;
        Ok(code == RIGHT)
    }
}

/// Test fixture or adapter operation.
async fn signed(app: &Router, extra: &[(&str, &str)], drop: &[&str]) -> (Browser, String, Uuid) {
    let b = browser(app, false).await;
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

/// Fake mail captures delivery for the activation path.
#[derive(Clone, Default)]
struct FakeMail(Arc<Mutex<Vec<(String, String)>>>);

impl FakeMail {
    /// Test fixture or adapter operation.
    fn sent(&self) -> Vec<(String, String)> {
        self.0.lock().expect("fake").clone()
    }
}

impl EmailAdapter for FakeMail {
    /// Test fixture or adapter operation.
    async fn send_email(&self, _: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        let mut sent = self.0.lock().expect("fake");
        sent.push((e.to.to_owned(), e.text.to_owned()));
        Ok(format!("re_fake_{}", sent.len()))
    }

    /// Test fixture or adapter operation.
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// The email code and sign-in link are delivered through fake mail (T461).
fn app_mailing(pool: &PgPool, records: &Records, verify: &FakeVerify, mail: &FakeMail) -> Router {
    let pairs = pairs(Some(&records.0.display().to_string()));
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
    build_router(pool.clone(), Router::new(), parts)
}

/// A base ZIP and radius that parse (BIZ-058).
const AREA: [(&str, &str); 2] = [("base_zip", "86403"), ("radius", "25")];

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

/// Submit the email code using the same browser and binding.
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

/// The fixture opener's links, the brand's short name read from the brand file (D-1932).
static FIXTURE: LazyLock<[String; 3]> = LazyLock::new(|| {
    let slug = brand().short_name().to_ascii_lowercase();
    let at = [
        "https://g.page/",
        "https://www.yelp.com/biz/",
        "https://www.yelp.com/biz/",
    ];
    let end = ["open", "open", "closed"];
    [0, 1, 2].map(|i| format!("{}{slug}-fixture-{}", at[i], end[i]))
});
static GOOGLE: LazyLock<&str> = LazyLock::new(|| FIXTURE[0].as_str());
static YELP: LazyLock<&str> = LazyLock::new(|| FIXTURE[1].as_str());
static CLOSED: LazyLock<&str> = LazyLock::new(|| FIXTURE[2].as_str());

/// Read the typed saved pair and the field-only audit, not the submitted form.
async fn assert_links(pool: &PgPool, id: Uuid, google: Option<&str>, yelp: Option<&str>) {
    let mut db = pool.acquire().await.expect("db");
    let links = review_links(&mut db, id).await.expect("links");
    assert_eq!(links.google(), google);
    assert_eq!(links.yelp(), yelp);
    drop(db);
    let rows = count(
        pool,
        &format!("SELECT count(*) AS v FROM businesses.review_link WHERE business_id = '{id}'"),
    )
    .await;
    let audit = count(pool, &format!("SELECT count(*) AS v FROM ops.audit_log WHERE subject_id = '{id}' AND action = 'businesses.field_changed' AND field = 'review_links' AND from_status IS NULL AND to_status IS NULL")).await;
    let expected = if google.is_some() || yelp.is_some() {
        1
    } else {
        0
    };
    assert_eq!((rows, audit), (expected, expected));
}

/// Every persistent object the refused signup must leave untouched.
async fn counts(pool: &PgPool) -> (i64, i64, i64, i64, i64, i64, i64) {
    let from = |t: &str| format!("SELECT count(*) AS v FROM {t}");
    (
        count(pool, &from("businesses.business")).await,
        count(pool, &from("businesses.team_member")).await,
        count(pool, &from("businesses.esign_consent")).await,
        count(pool, &from("payments.customer")).await,
        count(pool, &from("privacy.business_mailbox")).await,
        count(pool, &from("businesses.review_link")).await,
        count(pool, &from("ops.audit_log WHERE field = 'review_links'")).await,
    )
}

/// The one count `v` of `sql`, which reads other modules' tables, run through `query_to_xml` as
/// `owner_settings_errors.rs` does: `server` names no other schema in a query macro (SEC-029).
async fn count(pool: &PgPool, sql: &str) -> i64 {
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await
    .expect("count");
    v.parse().expect("count value")
}

/// Extract the opening tag without printing posted contact values.
fn tag<'a>(html: &'a str, id: &str) -> &'a str {
    let marker = format!("id=\"{id}\"");
    let at = html.find(&marker).expect("field id");
    let start = html[..at].rfind('<').expect("tag start");
    let end = at + html[at..].find('>').expect("tag end");
    &html[start..end]
}

/// Rejected POST must be accessible and retain the checked choices, without any binding.
async fn refused(
    app: &Router,
    pool: &PgPool,
    b: &Browser,
    extra: &[(&str, &str)],
    field: &str,
) -> String {
    let before = counts(pool).await;
    let (status, cookies, cache, html) = post(app, b, &typed(b, extra, &[]), "same-origin").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cache, "no-store");
    assert!(signed_up(&cookies).is_none());
    assert!(!cookies.iter().any(|c| c.starts_with(SIGNUP_COOKIE)));
    assert!(tag(&html, field).contains("aria-invalid=\"true\""));
    assert!(tag(&html, field).contains(&format!("{field}-error")));
    assert!(html.contains(&format!("href=\"#{field}\"")));
    assert!(tag(&html, "consent").contains(" checked"));
    assert!(tag(&html, "cat-plumbing_repair").contains(" checked"));
    assert_eq!(counts(pool).await, before);
    html
}

/// Create the licensed signup fixture and retain its records for the test lifetime.
async fn fixture_with_records(pool: &PgPool) -> (Router, FakeMail, Records) {
    store_lists(pool).await;
    let records = Records::new();
    let mail = FakeMail::default();
    let app = app_mailing(pool, &records, &FakeVerify::default(), &mail);
    (app, mail, records)
}

/// Both links survive the real identity, service area and email-code activation.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_served_pair_survives_activation(pool: PgPool) {
    if !TEST_CONTROL_COMPILED {
        return;
    } // No network in a default build.
    let (app, mail, _records) = fixture_with_records(&pool).await;
    let (b, binding, id) =
        signed(&app, &[("google_link", *GOOGLE), ("yelp_link", *YELP)], &[]).await;
    assert_links(&pool, id, Some(*GOOGLE), Some(*YELP)).await;
    let at = (&b, binding.as_str());
    coded(&app, at).await;
    let (status, _, _) = press(&app, at, SERVICE_AREA_ROUTE, &AREA).await;
    assert_eq!(status, StatusCode::OK);
    let sent = mail.sent();
    assert_eq!(sent.len(), 1);
    let code = code_in(&sent[0].1);
    let (status, _, html) = email_post(&app, at, &code).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("signed up</h1>"));
    assert_eq!(status_of(&pool, id).await, "active");
    assert_links(&pool, id, Some(*GOOGLE), Some(*YELP)).await;
}

/// Optional links never force the other site or create a blank link row.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_google_only(pool: PgPool) {
    if !TEST_CONTROL_COMPILED {
        return;
    }
    let (app, _, _records) = fixture_with_records(&pool).await;
    let (_, _, id) = signed(&app, &[("google_link", *GOOGLE), ("yelp_link", "")], &[]).await;
    assert_links(&pool, id, Some(*GOOGLE), None).await;
}

/// Optional links never force the other site or create a blank link row.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_yelp_only(pool: PgPool) {
    if !TEST_CONTROL_COMPILED {
        return;
    }
    let (app, _, _records) = fixture_with_records(&pool).await;
    let (_, _, id) = signed(&app, &[("google_link", ""), ("yelp_link", *YELP)], &[]).await;
    assert_links(&pool, id, None, Some(*YELP)).await;
}

/// Optional links never force the other site or create a blank link row.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_both_blank(pool: PgPool) {
    let (app, _, _records) = fixture_with_records(&pool).await;
    let (_, _, id) = signed(&app, &[("google_link", "  "), ("yelp_link", "")], &[]).await;
    assert_links(&pool, id, None, None).await;
}

/// Shape refusal requires neither a compiled opener nor a network call.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_wrong_host_nested_url_phone_refused(pool: PgPool) {
    let (app, _, _records) = fixture_with_records(&pool).await;
    let b = browser(&app, false).await;
    for value in [
        "https://example.invalid/place",
        "https://g.page/https://example.invalid",
        "https://g.page/9285550142",
    ] {
        let html = refused(&app, &pool, &b, &[("google_link", value)], "google-link").await;
        assert!(tag(&html, "google-link").contains(value));
        assert!(html.contains(LinkRefusal::WrongSite(ReviewSite::Google).reason()));
    }
}

/// A well-shaped but closed second site refuses the whole signup; correction works.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_closed_yelp_and_corrected_retry(pool: PgPool) {
    if !TEST_CONTROL_COMPILED {
        return;
    }
    let (app, _, _records) = fixture_with_records(&pool).await;
    let mut b = browser(&app, false).await;
    let html = refused(
        &app,
        &pool,
        &b,
        &[("google_link", *GOOGLE), ("yelp_link", *CLOSED)],
        "yelp-link",
    )
    .await;
    assert!(tag(&html, "google-link").contains(*GOOGLE));
    assert!(tag(&html, "yelp-link").contains(*CLOSED));
    assert!(html.contains("That page didn"));
    for (name, value) in &mut b.fields {
        *value = hidden(&html, name);
    }
    let (status, cookies, _, _) = post(
        &app,
        &b,
        &typed(&b, &[("google_link", *GOOGLE), ("yelp_link", "")], &[]),
        "same-origin",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_links(
        &pool,
        signed_up(&cookies).expect("corrected binding"),
        Some(*GOOGLE),
        None,
    )
    .await;
}

/// Spanish refusal must stay on the same accessible field, not fall back to English.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_spanish_refusal(pool: PgPool) {
    if !TEST_CONTROL_COMPILED {
        return;
    }
    let (app, _, _records) = fixture_with_records(&pool).await;
    let b = browser(&app, true).await;
    let html = refused(
        &app,
        &pool,
        &b,
        &[("google_link", *GOOGLE), ("yelp_link", *CLOSED)],
        "yelp-link",
    )
    .await;
    assert!(html.contains("lang=\"es\""));
    assert!(!html.contains("That page didn"));
    let marker = "id=\"yelp-link-error\"";
    let error = &html[html.find(marker).expect("localized error")..];
    let text = error
        .split_once('>')
        .expect("error tag")
        .1
        .split_once('<')
        .expect("error text")
        .0;
    assert_eq!(
        text.trim(),
        "No pudimos abrir esa página. Revise el enlace o déjelo en blanco."
    );
}

/// A well-shaped URL outside the exact fake allowlist must not be accepted.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_32_altered_fixture_and_swapped_site_refused(pool: PgPool) {
    if !TEST_CONTROL_COMPILED {
        return;
    }
    let (app, _, _records) = fixture_with_records(&pool).await;
    let b = browser(&app, false).await;
    let _ = refused(
        &app,
        &pool,
        &b,
        &[("google_link", "https://g.page/laftly-fixture-open-extra")],
        "google-link",
    )
    .await;
    let _ = refused(
        &app,
        &pool,
        &b,
        &[("google_link", *YELP), ("yelp_link", *GOOGLE)],
        "google-link",
    )
    .await;
}

/// L-3451, D-7642 (BIZ-052, SEC-019): the same form with its links posted again by its own browser
/// is the same sign-up; without the Yelp link it is another one.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l3451_the_same_links_again_keep_one_sign_up(pool: PgPool) {
    if !TEST_CONTROL_COMPILED {
        return;
    } // No network in a default build.
    let (app, _mail, _records) = fixture_with_records(&pool).await;
    let links = [("google_link", *GOOGLE), ("yelp_link", *YELP)];
    let (b, binding, _) = signed(&app, &links, &[]).await;
    let at = format!("{}; {binding}", b.pre);
    for (extra, made) in [(&links[..], 1), (&links[..1], 2)] {
        let fields = typed(&b, extra, &[]);
        let (status, ..) = post_to(&app, (SIGNUP_FORM_ROUTE, &at), &fields, "same-origin").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(counts(&pool).await.0, made);
    }
}
