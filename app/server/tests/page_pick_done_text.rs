//! PICK-045, D-6737, D-6752: served quote-page picks followed by the homeowner-text worker
//! step, using the actual stored event. Fake data only; no provider sends.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use askhava_businesses::api::AccountStatus;
use askhava_core::api::{Clock, Guarded, IdSecret, MIGRATOR, ManualClock, brand};
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{Answer, JobTextKeys, TextIn, job_text_step, parse_job_text, receive_text, record_answer}; // CHECK: job-text step re-exports in intake/api.rs omitted.
use askhava_jobs::api::quote_token::issue;
use askhava_jobs::api::{JobStatus, create, move_to, record_job_facts};
use askhava_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use askhava_messaging::api::{MailboxKind, PostalAddress, set_update_footer};
use askhava_ops::api::Actor;
use askhava_picks::api::waiting_quote;
use askhava_portals::api::{CookieJar, PickCodeKeys, csrf_token, ensure_pre_session, pick_flow_routes}; // CHECK: portals/api.rs omitted.
use askhava_privacy::api::{NewContact, Vault, store_contact};
use askhava_quotes::api::{CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, parse_quote, send_cards, shown_numbers, submit_quote};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use sqlx::types::Uuid;
use tower::ServiceExt;

const PHONE: &str = "+19285550189";
const RIGHT: &str = "424242";
const NAMES: [&str; 2] = ["Example Cooling A", "Example Cooling B"];
const HOST: &str = "askhava.test";

fn now() -> Timestamp {
    Timestamp::from_second(1_794_506_400).expect("11 a.m. Arizona")
}
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-t568")
}
fn link_key() -> IdSecret {
    IdSecret::new(1, secret()).expect("link key")
}
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x61), &key(0x62), &url).expect("vault")
}

/// PICK-013: one pending fake Verify proof, consumed on a correct check.
#[derive(Clone, Default)]
struct Verify(Arc<Mutex<bool>>);
impl VerifyAdapter for Verify {
    /// Record the code send, only to our synthetic destination.
    async fn send_code(&self, _: &IdempotencyKey, to: &str, channel: CodeChannel) -> Result<String, AdapterError> {
        assert_eq!(to, PHONE);
        assert_eq!(channel, CodeChannel::Sms);
        *self.0.lock().expect("pending") = true;
        Ok("VEfake".to_owned())
    }
    /// A proof can be used once only.
    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        let mut pending = self.0.lock().expect("pending");
        let ok = *pending && to == PHONE && code == RIGHT;
        if ok { *pending = false; }
        Ok(ok)
    }
}

/// A same-origin form with the browser's real pre-session CSRF token.
async fn post(app: &Router, jar: &CookieJar, path: &str, fields: &str) -> String {
    let cookies: Vec<_> = jar.iter().map(|c| format!("{}={}", c.name(), c.value())).collect();
    let csrf = csrf_token(jar).expect("csrf");
    let request = Request::post(path)
        .header(header::HOST, HOST)
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "same-origin")
        .header(header::ORIGIN, format!("https://{HOST}"))
        .body(Body::from(format!("csrf={csrf}&{fields}"))).expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.expect("body");
    String::from_utf8(bytes.to_vec()).expect("html")
}

/// A request naming the actual job, as confirm_code_pick_binding does.
async fn homeowner(db: &mut PgConnection, job: Uuid) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(PHONE)),
        address: Some(SecretString::from("12 Test St")),
        email: Some(SecretString::from("contact@example.test")),
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    let first = inbound(contact, "my ac is out");
    let opened = receive_text(db, &secret(), &first, Settings::default()).await.expect("request");
    let conversation = opened.conversation.expect("conversation");
    let consent = inbound(contact, "YES");
    receive_text(db, &secret(), &consent, Settings::default()).await.expect("sms consent"); // CHECK: verify this is the current consent-answer route/wording.
    let code = job.simple().to_string();
    let answer = Answer {
        conversation, question: "job.hvac.p0", options: Some(&[(code.as_str(), "fakejob")]),
        words: "fakejob", reply: (Uuid::new_v4(), now()),
    };
    record_answer(db, &answer).await.expect("job named");
    contact
}
fn inbound(contact: Uuid, words: &str) -> TextIn<'_> {
    TextIn { inbox_id: Uuid::new_v4(), contact, received_at: now(), inbound: Inbound {
        words, opt_out: false, help: false, emergency: false, ai_spanish: None,
    } }
}

fn able(id: Uuid) -> CardBusiness {
    CardBusiness { id, status: AccountStatus::Active, verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()], licenses: Holder::default() }
}
fn card() -> CardJob {
    CardJob { towns: vec![OfferTown { code: "lake_havasu_city".to_owned(), state: "AZ".to_owned() }],
        candidates: vec![Job { category: "hvac_repair".to_owned(), job_type: "AC not cooling".to_owned(),
            license: LicenseKind::Roc, handyman_allowed: false, listed: true }], text: String::new() }
}
async fn business(db: &mut PgConnection, name: &str) -> Uuid {
    let id = askhava_businesses::api::create(db, false, now()).await.expect("business");
    askhava_businesses::api::set_public_name(db, id, name, now()).await.expect("name"); // CHECK: public-name setter name/signature omitted.
    id
}
async fn quote(db: &mut PgConnection, job: Uuid, business: Uuid, at: Timestamp) {
    let form = QuoteForm { price: Price::Firm(32_500), notes: "Parts and labor included.".to_owned(),
        original: "325 parts and labor".to_owned(), ai_read: false, earliest_visit: None };
    let rules = QuoteRules { format: Format::Firm, construction_type: true,
        license: LicenseKind::Roc, handyman: false, certified: false };
    let parsed = parse_quote(form, &rules).expect("quote");
    submit_quote(db, (job, business), &parsed, at).await.expect("saved");
}
async fn ready(db: &mut PgConnection, emergency: bool) -> (Uuid, [Uuid; 2]) {
    let job = create(db, now(), emergency, Actor::System).await.expect("job");
    askhava_catalog::api::load_embedded(db).await.expect("catalog");
    record_job_facts(db, job, "hvac_repair", &["AC not cooling".to_owned()]).await.expect("facts");
    let moved = move_to(db, job, (JobStatus::Intake, JobStatus::Open), now(), Actor::System).await;
    assert_eq!(moved.expect("open"), Guarded::Applied(()));
    let ids = [business(db, NAMES[0]).await, business(db, NAMES[1]).await];
    let map = ClassMap::shipped().expect("map");
    send_cards(db, map, job, &card(), &[able(ids[0]), able(ids[1])], now()).await.expect("cards");
    quote(db, job, ids[0], now()).await;
    quote(db, job, ids[1], now() + SignedDuration::from_mins(1)).await;
    move_to(db, job, (JobStatus::Open, JobStatus::QuotesReady), now(), Actor::System).await.expect("ready");
    (job, ids)
}

struct Journey {
    app: Router, jar: CookieJar, path: String, clock: Arc<ManualClock>,
    job: Uuid, contact: Uuid, choices: [(usize, Uuid); 2],
}
impl Journey {
    async fn new(pool: &PgPool, emergency: bool) -> Self {
        let mut db = pool.acquire().await.expect("db");
        let (job, ids) = ready(&mut db, emergency).await;
        let contact = homeowner(&mut db, job).await;
        let token = issue(&mut db, &link_key(), job, now()).await.expect("token");
        let shown = shown_numbers(&mut db, job).await.expect("shown numbers");
        let choices = ids.map(|id| {
            let (number, _) = shown.iter().find(|(_, b)| *b == id).expect("shown business");
            (usize::try_from(*number).expect("quote number"), id)
        });
        let clock = Arc::new(ManualClock::new(now() + SignedDuration::from_mins(2)));
        let keys = PickCodeKeys::new(Verify::default(), vault(), secret(), ("test-v1".to_owned(), "Example terms"));
        let app = pick_flow_routes(pool.clone(), clock.clone(), Some(keys));
        let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
        Self { app, jar, path: format!("/q/{}", token.as_str()), clock, job, contact, choices }
    }
    async fn pick(&self, pool: &PgPool, index: usize) {
        let (number, business) = self.choices[index];
        let fields = format!("quote={number}&business={business}");
        let html = post(&self.app, &self.jar, &format!("{}/pick", self.path), &format!("{fields}&share=yes")).await;
        if html.contains("id=\"code-sent\"") {
            let form = format!("{fields}&reach=call&code={RIGHT}&send=pick");
            let html = post(&self.app, &self.jar, &format!("{}/code", self.path), &form).await;
            assert!(!html.contains("id=\"code-error\""));
        }
        let mut db = pool.acquire().await.expect("db");
        assert_eq!(waiting_quote(&mut db, self.job).await.expect("waiting"), Some(number));
        self.clock.advance(SignedDuration::from_mins(2));
    }
}

/// Read through the same query_to_xml seam as text_pick_route (server owns no table here).
async fn value(pool: &PgPool, sql: String) -> String {
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    ).fetch_one(pool).await.expect("value");
    v.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
async fn events(pool: &PgPool, job: Uuid) -> Vec<Value> {
    let sql = format!("SELECT coalesce(json_agg(payload), '[]'::json)::text AS v FROM core.task WHERE kind = 'jobs.homeowner_text' AND payload->>'job' = '{job}' AND payload->>'template' = 'page_pick_done'"); // CHECK: core.task columns/kind omitted.
    serde_json::from_str(&value(pool, sql).await).expect("event payloads")
}
/// Execute the actual registered worker's inner step twice, with persisted event payloads.
async fn work(pool: &PgPool, j: &Journey) {
    let payloads = events(pool, j.job).await;
    let mut db = pool.acquire().await.expect("db");
    let keys = JobTextKeys::new(link_key(), secret(), vault());
    for payload in &payloads {
        let text = parse_job_text(payload).expect("recognized template");
        for _ in 0..2 {
            job_text_step(&mut db, &keys, &text, j.clock.now()).await.expect("worker");
        }
    }
}
async fn texts(pool: &PgPool, j: &Journey) -> Vec<String> {
    let sql = format!("SELECT coalesce(json_agg(body), '[]'::json)::text AS v FROM messaging.outbox WHERE recipient_id = '{}' AND template_id = 'page_pick_done'", j.contact); // CHECK: text body column/storage omitted.
    serde_json::from_str(&value(pool, sql).await).expect("text bodies")
}
async fn email_count(pool: &PgPool, j: &Journey) -> usize {
    let sql = format!("SELECT count(*) AS v FROM messaging.email_outbox WHERE recipient_id = '{}' AND template_id = 'update.page_pick_done_email'", j.contact);
    value(pool, sql).await.parse().expect("count")
}
fn expected(name: &str) -> String {
    format!("{}: Done. {name} has your pick. We'll text you when they accept. You can still pick another quote on your page.", brand().short_name())
}
async fn opt_out(pool: &PgPool, j: &Journey, address: bool) {
    let mut db = pool.acquire().await.expect("db");
    let postal = PostalAddress::new("12 Test St, Example City, AZ 00000", MailboxKind::Street).expect("postal"); // CHECK: MailboxKind variant and valid postal format omitted.
    let _ = set_update_footer(postal);
    if address {
        let email = SecretString::from("homeowner@example.test");
        askhava_privacy::api::store_update_address(&mut db, &vault(), j.contact, &email, j.clock.now()).await.expect("update address"); // CHECK: actual update-address writer signature omitted.
    }
    askhava_messaging::api::suppress(&mut db, &vault(), PHONE, askhava_messaging::api::RevokeChannel::Sms, j.clock.now()).await.expect("suppressed"); // CHECK: use pick_lapsed_email.rs suppression fixture/signature (omitted).
    let window = askhava_messaging::api::send_window(&mut db, &vault(), j.contact, j.clock.now()).await.expect("window");
    assert!(matches!(window, askhava_messaging::api::SendWindow::OptedOut));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn new_pick_once(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    assert_eq!(events(&pool, j.job).await.len(), 1);
    work(&pool, &j).await;
    assert_eq!(texts(&pool, &j).await, [expected(NAMES[0])]);
    assert_eq!(email_count(&pool, &j).await, 0);
}
#[sqlx::test(migrator = "MIGRATOR")]
async fn repick_only_current_business(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    j.pick(&pool, 1).await;
    assert_eq!(events(&pool, j.job).await.len(), 2);
    work(&pool, &j).await;
    assert_eq!(texts(&pool, &j).await, [expected(NAMES[1])]);
}
#[sqlx::test(migrator = "MIGRATOR")]
async fn same_quote_again_no_extra_event(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    work(&pool, &j).await;
    j.pick(&pool, 0).await;
    assert_eq!(events(&pool, j.job).await.len(), 1);
    work(&pool, &j).await;
    assert_eq!(texts(&pool, &j).await, [expected(NAMES[0])]);
}
#[sqlx::test(migrator = "MIGRATOR")]
async fn emergency_no_done(pool: PgPool) {
    let j = Journey::new(&pool, true).await;
    j.pick(&pool, 0).await;
    assert!(events(&pool, j.job).await.is_empty());
    work(&pool, &j).await;
    assert!(texts(&pool, &j).await.is_empty());
    assert_eq!(email_count(&pool, &j).await, 0);
}
#[sqlx::test(migrator = "MIGRATOR")]
async fn opted_out_update_address_email_only(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    assert_eq!(events(&pool, j.job).await.len(), 1);
    opt_out(&pool, &j, true).await;
    work(&pool, &j).await;
    assert!(texts(&pool, &j).await.is_empty());
    assert_eq!(email_count(&pool, &j).await, 1);
}
#[sqlx::test(migrator = "MIGRATOR")]
async fn opted_out_no_update_address_neither(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    assert_eq!(events(&pool, j.job).await.len(), 1);
    opt_out(&pool, &j, false).await;
    work(&pool, &j).await;
    assert!(texts(&pool, &j).await.is_empty());
    assert_eq!(email_count(&pool, &j).await, 0);
}
