//! PICK-045, D-6737, D-6752: served quote-page picks, then the homeowner-text worker step over the
//! stored `page_pick_done` events. `server` names no other schema in a query macro, so reads go
//! through `query_to_xml` as `text_pick_route.rs` does. Fake numbers (555-01xx), names and
//! example domains only; no provider sends.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_businesses::api::{AccountStatus, create as new_business, save_business_name};
use laftly_core::api::{Clock, IdSecret, MIGRATOR, ManualClock, brand};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{JobStart, JobTextKeys, Opened, TextIn, begin_job, receive_text};
use laftly_intake::api::{job_text_step, parse_job_text};
use laftly_jobs::api::quote_token::issue;
use laftly_jobs::api::{JobStatus, move_to, record_job_facts};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use laftly_messaging::api::{MailboxKind, PostalAddress, RevokeChannel, SendWindow};
use laftly_messaging::api::{send_window, set_update_footer, suppress};
use laftly_ops::api::Actor;
use laftly_picks::api::waiting_quote;
use laftly_portals::api::{CookieJar, PickCodeKeys, csrf_token, ensure_pre_session};
use laftly_privacy::api::{NewContact, UpdateAddress, Vault, store_contact, store_update_address};
use laftly_quotes::api::{CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm};
use laftly_quotes::api::{QuoteRules, parse_quote, send_cards, shown_numbers, submit_quote};
use secrecy::SecretString;
use sqlx::{PgConnection, PgPool, types::Uuid};
use tower::ServiceExt;

const PHONE: &str = "+19285550189";
const RIGHT: &str = "424242";
const NAMES: [&str; 2] = ["Example Cooling", "Sample Air Repair"];
const HVAC: (&str, &str) = ("hvac_repair", "AC not cooling");

/// 11 a.m. in Arizona, inside the quiet-hours window.
fn now() -> Timestamp {
    Timestamp::from_second(1_794_506_400).expect("time")
}
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-t568")
}
fn link_key() -> IdSecret {
    IdSecret::new(1, secret()).expect("link key")
}
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x61), &key(0x62), &url).expect("vault")
}

/// PICK-013: a fake Verify that passes only [`RIGHT`] for [`PHONE`].
#[derive(Clone)]
struct Verify;
impl VerifyAdapter for Verify {
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        Ok("VEfake".to_owned())
    }
    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        Ok(to == PHONE && code == RIGHT)
    }
}

/// She texts in (the consent text goes first) and her request opens a job; returns both.
async fn homeowner(db: &mut PgConnection, emergency: bool) -> (Uuid, Uuid) {
    let phone = Some(SecretString::from(PHONE));
    let email = Some(SecretString::from("contact@example.test"));
    let new = NewContact {
        phone,
        email,
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    let words = "my ac stopped cooling";
    let (opt_out, help, ai_spanish) = (false, false, None);
    let inbound = Inbound {
        words,
        opt_out,
        help,
        emergency: false,
        ai_spanish,
    };
    let (inbox_id, received_at) = (Uuid::new_v4(), now());
    let msg = TextIn {
        inbox_id,
        contact,
        received_at,
        inbound,
    };
    let handled = receive_text(db, &secret(), &msg, Settings::default()).await;
    let conversation = handled.expect("open").conversation.expect("request");
    let start = JobStart {
        conversation,
        words,
        emergency,
        trade: "hvac",
        at: now(),
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    (contact, job)
}

/// A named, active business that gets the job's card and sends a firm quote at `at`.
async fn quoting(db: &mut PgConnection, job: Uuid, name: &str, at: Timestamp) -> Uuid {
    let id = new_business(db, false, now()).await.expect("business");
    save_business_name(db, id, (name, None), None)
        .await
        .expect("name");
    let (towns, classes) = (
        BTreeSet::from(["lake_havasu_city".to_owned()]),
        vec!["R-39".to_owned()],
    );
    let ticked = BTreeSet::from([(HVAC.0.to_owned(), HVAC.1.to_owned())]);
    let (status, verified, licenses) = (AccountStatus::Active, true, Holder::default());
    let able = CardBusiness {
        id,
        status,
        verified,
        towns,
        ticked,
        classes,
        licenses,
    };
    let (category, job_type) = (HVAC.0.to_owned(), HVAC.1.to_owned());
    let (license, handyman_allowed, listed) = (LicenseKind::Roc, false, true);
    let candidates = vec![Job {
        category,
        job_type,
        license,
        handyman_allowed,
        listed,
    }];
    let towns = vec![OfferTown {
        code: "lake_havasu_city".to_owned(),
        state: "AZ".to_owned(),
    }];
    let card = CardJob {
        towns,
        candidates,
        text: String::new(),
    };
    let map = ClassMap::shipped().expect("map");
    send_cards(db, map, job, &card, &[able], now())
        .await
        .expect("card");
    quote(db, (job, id), at).await;
    id
}

/// A firm fake quote from `business` on `job` at `at`.
async fn quote(db: &mut PgConnection, (job, business): (Uuid, Uuid), at: Timestamp) {
    let (notes, original) = (
        "Parts and labor included.".to_owned(),
        "325 parts and labor".to_owned(),
    );
    let price = Price::Firm(32_500);
    let form = QuoteForm {
        price,
        notes,
        original,
        ai_read: false,
        earliest_visit: None,
    };
    let (format, construction_type, handyman, certified) = (Format::Firm, true, false, false);
    let rules = QuoteRules {
        format,
        construction_type,
        license: LicenseKind::Roc,
        handyman,
        certified,
    };
    let parsed = parse_quote(form, &rules).expect("quote");
    submit_quote(db, (job, business), &parsed, at)
        .await
        .expect("saved");
}

/// The served pick routes for one job's quote page in Quotes ready, on a manual clock.
struct Journey {
    app: axum::Router,
    jar: CookieJar,
    path: String,
    clock: Arc<ManualClock>,
    job: Uuid,
    contact: Uuid,
    choices: Vec<(usize, Uuid)>,
}
impl Journey {
    async fn new(pool: &PgPool, emergency: bool) -> Self {
        let mut db = pool.acquire().await.expect("db");
        let (contact, job) = homeowner(&mut db, emergency).await;
        laftly_catalog::api::load_embedded(&mut db)
            .await
            .expect("catalog");
        let facts = record_job_facts(&mut db, job, HVAC.0, &[HVAC.1.to_owned()]).await;
        facts.expect("facts");
        let open = (JobStatus::Intake, JobStatus::Open);
        let moved = move_to(&mut db, job, open, now(), Actor::System).await;
        assert!(moved.expect("open").applied().is_some());
        let first = quoting(&mut db, job, NAMES[0], now()).await;
        let second = quoting(&mut db, job, NAMES[1], now() + SignedDuration::from_mins(1)).await;
        let shown = shown_numbers(&mut db, job).await.expect("shown numbers");
        let number = |id| {
            shown
                .iter()
                .find(|(_, b)| *b == id)
                .and_then(|(n, _)| usize::try_from(*n).ok())
        };
        let choices = vec![
            (number(first).expect("first"), first),
            (number(second).expect("second"), second),
        ];
        let token = issue(&mut db, &link_key(), job, now())
            .await
            .expect("token");
        let clock = Arc::new(ManualClock::new(now() + SignedDuration::from_mins(2)));
        let terms = (
            "test-v1".to_owned(),
            "Sample homeowner terms for tests only.",
        );
        let keys = PickCodeKeys::new(Verify, vault(), secret(), terms);
        let app = laftly_portals::api::pick_flow_routes(pool.clone(), clock.clone(), Some(keys));
        let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
        let path = format!("/q/{}", token.as_str());
        Self {
            app,
            jar,
            path,
            clock,
            job,
            contact,
            choices,
        }
    }
    /// A same-origin form post to `tail` with the pre-session CSRF token; returns the page.
    async fn post(&self, tail: &str, fields: &str) -> String {
        let cookies: Vec<_> = self
            .jar
            .iter()
            .map(|c| format!("{}={}", c.name(), c.value()))
            .collect();
        let csrf = csrf_token(&self.jar).expect("csrf");
        let request = Request::post(format!("{}{tail}", self.path))
            .header(header::HOST, "laftly.test")
            .header(header::COOKIE, cookies.join("; "))
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .header(header::ORIGIN, "https://laftly.test")
            .body(Body::from(format!("csrf={csrf}&{fields}")))
            .expect("request");
        let response = self.app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
        String::from_utf8(bytes.to_vec()).expect("html")
    }
    /// Picks quote `index` on the page, finishing with the code when one is asked for.
    async fn pick(&self, pool: &PgPool, index: usize) {
        let (number, business) = self.choices[index];
        let fields = format!("quote={number}&business={business}");
        if self
            .post("/pick", &format!("{fields}&share=yes"))
            .await
            .contains("id=\"code-sent\"")
        {
            let html = self
                .post(
                    "/code",
                    &format!("{fields}&reach=call&code={RIGHT}&send=pick"),
                )
                .await;
            assert!(!html.contains("id=\"code-error\""));
        }
        let mut db = pool.acquire().await.expect("db");
        let waiting = waiting_quote(&mut db, self.job).await.expect("waiting");
        assert_eq!(waiting, Some(number));
        self.clock.advance(SignedDuration::from_mins(2));
    }
}

/// A JSON array read through the `query_to_xml` seam.
async fn rows<T: serde::de::DeserializeOwned>(pool: &PgPool, sql: String) -> Vec<T> {
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await
    .expect("value");
    let v = v
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"");
    serde_json::from_str(&v.replace("&amp;", "&")).expect("rows")
}
async fn events(pool: &PgPool, j: &Journey) -> Vec<serde_json::Value> {
    let (job, kind) = (j.job, "jobs.homeowner_text");
    let sql = format!(
        "SELECT coalesce(json_agg(payload ORDER BY run_at), '[]')::text AS v FROM core.task \
         WHERE kind = '{kind}' AND payload->>'job' = '{job}' AND payload->>'template' = 'page_pick_done'"
    );
    rows(pool, sql).await
}
/// The stored bodies in `table`'s `column` for her and `template`.
async fn sent(
    pool: &PgPool,
    j: &Journey,
    (table, column, template): (&str, &str, &str),
) -> Vec<String> {
    let sql = format!(
        "SELECT coalesce(json_agg({column}), '[]')::text AS v FROM messaging.{table} \
         WHERE recipient_id = '{}' AND template_id = '{template}'",
        j.contact
    );
    rows(pool, sql).await
}
async fn texts(pool: &PgPool, j: &Journey) -> Vec<String> {
    sent(pool, j, ("outbox", "body", "page_pick_done")).await
}
async fn emails(pool: &PgPool, j: &Journey) -> Vec<String> {
    sent(
        pool,
        j,
        ("email_outbox", "plain", "update.page_pick_done_email"),
    )
    .await
}
/// The worker's step, twice over each stored event (a replay adds nothing).
async fn work(pool: &PgPool, j: &Journey) {
    let mut db = pool.acquire().await.expect("db");
    let keys = JobTextKeys::new(link_key(), secret(), vault());
    for payload in events(pool, j).await {
        let text = parse_job_text(&payload).expect("known template");
        for _ in 0..2 {
            job_text_step(&mut db, &keys, &text, j.clock.now())
                .await
                .expect("worker");
        }
    }
}
fn expected(name: &str) -> String {
    let short = brand().short_name();
    format!(
        "{short}: Done. {name} has your pick. We'll text you when they accept. You can still pick another quote on your page."
    )
}
/// PICK-030, CON-013: after the served pick her number opts out, with or without an update
/// address on file, before the worker runs.
async fn opt_out(pool: &PgPool, j: &Journey, address: bool) {
    let mut db = pool.acquire().await.expect("db");
    let postal = PostalAddress::new("PO Box 0146, Sample City, AZ 86400", MailboxKind::PoBox);
    set_update_footer(postal.expect("postal"));
    let at = j.clock.now();
    if address {
        let typed = UpdateAddress::parse("homeowner@example.test").expect("address");
        store_update_address(&mut db, &vault(), j.contact, &typed, at)
            .await
            .expect("stored");
    }
    let channel = (RevokeChannel::Portal, "portal");
    suppress(&mut db, &vault(), PHONE, channel, at)
        .await
        .expect("suppressed");
    let window = send_window(&mut db, &vault(), j.contact, at).await;
    assert!(matches!(window.expect("window"), SendWindow::OptedOut));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_new_page_pick_texts_done_once_naming_the_business(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    assert_eq!(events(&pool, &j).await.len(), 1);
    work(&pool, &j).await;
    assert_eq!(texts(&pool, &j).await, [expected(NAMES[0])]);
    assert!(emails(&pool, &j).await.is_empty());
}

/// L-1733, D-7632: a business with no public name still gets her the text, under a plain name.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_pick_of_a_business_with_no_public_name_still_texts_done(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    sqlx::query("DELETE FROM businesses.business_name")
        .execute(&pool)
        .await
        .expect("fixture: no public name");
    work(&pool, &j).await;
    assert_eq!(
        texts(&pool, &j).await,
        [expected("The business you picked")]
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_re_pick_texts_only_the_new_business(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    j.pick(&pool, 1).await;
    assert_eq!(events(&pool, &j).await.len(), 2);
    work(&pool, &j).await;
    assert_eq!(texts(&pool, &j).await, [expected(NAMES[1])]);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_same_quote_again_sends_nothing_more(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    work(&pool, &j).await;
    j.pick(&pool, 0).await;
    assert_eq!(events(&pool, &j).await.len(), 1);
    work(&pool, &j).await;
    assert_eq!(texts(&pool, &j).await, [expected(NAMES[0])]);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn an_emergency_pick_sends_no_done(pool: PgPool) {
    let j = Journey::new(&pool, true).await;
    j.pick(&pool, 0).await;
    assert!(events(&pool, &j).await.is_empty());
    work(&pool, &j).await;
    assert!(texts(&pool, &j).await.is_empty());
    assert!(emails(&pool, &j).await.is_empty());
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn opted_out_with_an_update_address_gets_one_email_and_no_text(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    opt_out(&pool, &j, true).await;
    work(&pool, &j).await;
    assert!(texts(&pool, &j).await.is_empty());
    let emails = emails(&pool, &j).await;
    let done = format!(
        "Done. {} has your pick. You'll see on your page when they accept.",
        NAMES[0]
    );
    assert_eq!(emails.len(), 1);
    assert!(emails[0].contains(&done), "{}", emails[0]);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn opted_out_with_no_update_address_gets_neither(pool: PgPool) {
    let j = Journey::new(&pool, false).await;
    j.pick(&pool, 0).await;
    opt_out(&pool, &j, false).await;
    work(&pool, &j).await;
    assert!(texts(&pool, &j).await.is_empty());
    assert!(emails(&pool, &j).await.is_empty());
}
