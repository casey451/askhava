//! TERMS-016, PICK-016 (L-0496): the terms acceptance a page pick stores names the Terms line the review step showed beside the final
//! Pick, in that page's language. A Spanish request with Spanish conversations on sees "Al elegir,
//! usted acepta los Términos" and stores that line with language `es`; an English request stores
//! the English line with `en`. The browser posts the review and code forms exactly as the pages
//! render them (their hidden fields), plus her own choices. Fake numbers (555-01xx), IDs, codes and
//! words only.

use std::sync::Arc;

use askhava_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use askhava_core::api::{IdSecret, ManualClock};
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{JobStart, Opened, TextIn, begin_job, receive_text};
use askhava_jobs::api::quote_token::issue;
use askhava_jobs::api::{JobStatus, move_to, record_job_facts};
use askhava_messaging::api::{SpanishRecords, spanish_template_versions, turn_spanish_on};
use askhava_ops::api::Actor;
use askhava_portals::api::{PRE_SESSION_COOKIE, PickCodeKeys, pick_flow_routes};
use askhava_privacy::api::{NewContact, Vault, store_contact};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const CODE: &str = "123456";
const COOKIE: &str = "fake-pre-session-cookie-value-0496";
const DAY: &str = "2026-11-02T17:00:00Z";
const BUSINESS: Uuid = Uuid::from_u128(0xb496);
const SPANISH: &str = "Hola, necesito ayuda, mi lavabo gotea";
const ENGLISH: &str = "my kitchen sink is leaking under the cabinet";

fn ts(s: &str) -> Timestamp {
    s.parse().expect("instant")
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x49), &key(0x46), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-496".to_owned())
}

/// A Verify stand-in that passes only [`CODE`].
#[derive(Clone)]
struct FakeVerify;

impl VerifyAdapter for FakeVerify {
    async fn send_code(
        &self,
        _key: &IdempotencyKey,
        _to: &str,
        _channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        Ok("VEfake".to_owned())
    }

    async fn check_code(&self, _to: &str, code: &str) -> Result<bool, AdapterError> {
        Ok(code == CODE)
    }
}

/// A request opened by `words` from `phone` with Spanish conversations on, one plumbing job in Quotes ready
/// holding [`BUSINESS`]'s confirmed quote; its quote-page link.
async fn ready(db: &mut PgConnection, words: &str, phone: &str) -> String {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(phone.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: Uuid::new_v4(),
        contact: her,
        inbound,
        received_at: ts(DAY),
    };
    let settings = Settings {
        spanish_conversations_on: true,
        ..Settings::default()
    };
    let handled = receive_text(db, &secret(), &msg, settings).await;
    let conversation = handled.expect("open").conversation.expect("request");
    let start = JobStart {
        conversation,
        words,
        emergency: false,
        trade: "plumbing",
        at: ts(DAY),
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    askhava_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    let types = ["leak repair".to_owned()];
    record_job_facts(db, job, "plumbing_repair", &types)
        .await
        .expect("job facts");
    quoted(db, job).await;
    let link = IdSecret::new(1, secret()).expect("id");
    let token = issue(db, &link, job, ts(DAY)).await.expect("token");
    token.as_str().to_owned()
}

/// [`BUSINESS`], active and named.
async fn business(db: &mut PgConnection) {
    for sql in [
        "INSERT INTO businesses.business (id, status, created_at, status_changed_at) \
         VALUES ($1, 'active', now(), now())",
        "INSERT INTO businesses.business_name (business_id, business_name, changed_at) \
         VALUES ($1, 'Sample Pipe Co 496', now())",
    ] {
        let query = sqlx::query(sql).bind(BUSINESS);
        query.execute(&mut *db).await.expect("business");
    }
}

/// Moves `job` to Quotes ready holding [`BUSINESS`]'s one confirmed quote.
async fn quoted(db: &mut PgConnection, job: Uuid) {
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, ts(DAY), Actor::System).await;
        assert!(moved.expect("move").applied().is_some());
    }
    sqlx::query(
        "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, \
         confirm_on_site, notes, original, ai_read, confirmed, received_at) \
         VALUES ($1, $2, 'firm', 19000, false, '', 'Sample wording', false, true, $3)",
    )
    .bind(job)
    .bind(BUSINESS)
    .bind((ts(DAY) + SignedDuration::from_mins(1)).to_sqlx())
    .execute(&mut *db)
    .await
    .expect("quote");
}

/// Turns Spanish conversations on with a fake review of every Spanish template.
async fn spanish_on(db: &mut PgConnection) {
    let records = SpanishRecords {
        reviewed_on: Some("2026-11-02".parse().expect("date")),
        reviewer: "FAKE-L0496-REVIEWER".to_owned(),
        reviewed: spanish_template_versions().expect("versions"),
        note_on: Some("2026-11-03".parse().expect("date")),
        note_reference: "FAKE-L0496-CAMPAIGN".to_owned(),
        sample: "FAKE-L0496-SAMPLE Hola, recibimos su solicitud.".to_owned(),
    };
    let on = turn_spanish_on(db, Uuid::from_u128(0x496), &records, ts(DAY)).await;
    assert!(on.is_ok(), "switch on");
}

/// Posts `pairs` to `/q/<token><tail>` as the browser does; the page it answers.
async fn post(app: &Router, uri: String, pairs: &[(String, String)]) -> String {
    let body: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", v.replace(' ', "+")))
        .collect();
    let request = Request::post(uri)
        .header(header::HOST, "askhava.test")
        .header(header::ORIGIN, "https://askhava.test")
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, format!("{PRE_SESSION_COOKIE}={COOKIE}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), 200, "{pairs:?}");
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    String::from_utf8(bytes.to_vec()).expect("utf8")
}

/// The hidden fields of the form on `page` whose opening tag ends with `opening`, as the browser
/// would post them.
fn hidden(page: &str, opening: &str) -> Vec<(String, String)> {
    let start = page.find(opening).expect("the form");
    let form = &page[start..];
    let form = &form[..form.find("</form>").expect("form end")];
    form.split("<input type=\"hidden\" name=\"")
        .skip(1)
        .map(|field| {
            let (name, rest) = field.split_once("\" value=\"").expect("value");
            let value = rest.split_once('"').expect("end").0;
            (name.to_owned(), value.to_owned())
        })
        .collect()
}

/// The Terms line's words as the review page shows them, tags dropped.
fn terms_line(page: &str) -> String {
    let at = page.find("id=\"terms-line\"").expect("terms line");
    let line = &page[at..];
    let line = &line[line.find('>').expect("open") + 1..line.find("</p>").expect("close")];
    let words = line.replace("<a href=\"/terms\">", "").replace("</a>", "");
    words.trim().to_owned()
}

/// The review of quote #1, then the final Pick and "Finish my pick" as the pages render them;
/// the Terms line the review showed.
async fn pick_through_the_pages(pool: &PgPool, token: &str) -> String {
    let keys = PickCodeKeys::new(FakeVerify, vault(), secret(), ("2026-11-01".into(), "x"));
    let clock = Arc::new(ManualClock::new(ts(DAY)));
    let app = pick_flow_routes(pool.clone(), clock, Some(keys));
    let csrf: String = Sha256::digest(format!("askhava.csrf.pre\0{COOKIE}").as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let open = [
        ("csrf".to_owned(), csrf),
        ("quote".to_owned(), "1".to_owned()),
        ("business".to_owned(), BUSINESS.to_string()),
    ];
    let review = post(&app, format!("/q/{token}"), &open).await;
    let shown = terms_line(&review);
    let mut final_pick = hidden(&review, "/pick\" novalidate>");
    final_pick.push(("share".to_owned(), "yes".to_owned()));
    let code_step = post(&app, format!("/q/{token}/pick"), &final_pick).await;
    let mut finish = hidden(&code_step, "/code\" novalidate>");
    for (k, v) in [("code", CODE), ("reach", "call"), ("send", "pick")] {
        finish.push((k.to_owned(), v.to_owned()));
    }
    let done = post(&app, format!("/q/{token}/code"), &finish).await;
    assert!(done.contains("Done. The business has your pick."), "{done}");
    shown
}

/// The stored acceptances' (language, assent line).
async fn accepted(db: &mut PgConnection) -> Vec<(String, String)> {
    sqlx::query_as("SELECT language, assent_line FROM intake.terms_acceptance")
        .fetch_all(db)
        .await
        .expect("acceptances")
}

/// TERMS-016, PICK-016 (L-0496): a Spanish request's review shows the Spanish Terms line, and the
/// acceptance stores that line with language `es`, not the English line she never saw.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_spanish_page_pick_stores_the_spanish_terms_line(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    business(&mut db).await;
    let token = ready(&mut db, SPANISH, "+19285550196").await;
    spanish_on(&mut db).await;
    let shown = pick_through_the_pages(&pool, &token).await;
    assert_eq!(shown, "Al elegir, usted acepta los Términos");
    let want = vec![("es".to_owned(), shown)];
    assert_eq!(accepted(&mut db).await, want, "the line she was shown");
}

/// TERMS-016 class guard (L-0496): in either language the stored assent line is the very line the
/// review page showed, and the stored language is that page's.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn every_stored_assent_line_is_the_line_the_page_showed(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    business(&mut db).await;
    spanish_on(&mut db).await;
    let asks = [
        (ENGLISH, "+19285550197", "en"),
        (SPANISH, "+19285550198", "es"),
    ];
    for (words, phone, language) in asks {
        sqlx::query("DELETE FROM intake.terms_acceptance")
            .execute(&mut *db)
            .await
            .expect("fresh");
        let token = ready(&mut db, words, phone).await;
        let shown = pick_through_the_pages(&pool, &token).await;
        let want = vec![(language.to_owned(), shown)];
        assert_eq!(accepted(&mut db).await, want, "{language}");
    }
}
