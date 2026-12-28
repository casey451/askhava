//! TD-FEE-70 (PICK-021, PICK-053; D-2332, D-3497, D-3626, D-3627): on a fresh database, the quote
//! page's Pick for a tiers quote offers one choice per package; a page pick with no package or a
//! stale one shows the choices again and stores nothing; a page pick naming package 2 reaches the
//! Confirm page, which shows package 2 with the fee basis. The pick routes run with the page
//! pick's keys over a Verify stand-in that passes only [`CODE`]. Fake numbers, IDs and words only.

use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_core::api::{IdSecret, ManualClock};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{JobStart, Opened, TextIn, begin_job, receive_text};
use laftly_integration::{executed, one_connection};
use laftly_jobs::api::quote_token::issue;
use laftly_jobs::api::{JobStatus, move_to, record_job_facts};
use laftly_messaging::api::{SpanishRecords, spanish_template_versions, turn_spanish_on};
use laftly_ops::api::Actor;
use laftly_payments::api::pick_fee;
use laftly_portals::api::{PRE_SESSION_COOKIE, PickCodeKeys, pick_flow_routes, quote_page_routes};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

#[path = "support/confirm_page.rs"]
mod confirm_page;
use confirm_page::confirm_page_served;

/// The business that sent the tiers quote.
const TIERS_BUSINESS: Uuid = Uuid::from_u128(0xb440_0001);
const PHONE: &str = "+19285550162";
const CODE: &str = "123456";
const COOKIE: &str = "fake-pre-session-cookie-value-0440";
const DAY: &str = "2026-11-02T17:00:00Z";
const DONE: &str = "Done. The business has your pick.";

fn ts(s: &str) -> Timestamp {
    s.parse().expect("instant")
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x44), &key(0x40), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-440".to_owned())
}

/// A Verify stand-in that sends nothing and passes only [`CODE`].
#[derive(Clone, Default)]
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

/// The quote page and the pick routes with keys; `tier` is the package cookie the browser holds.
struct Page {
    app: Router,
    token: String,
    tier: Option<String>,
}

impl Page {
    fn new(pool: &PgPool, token: String) -> Self {
        Self::with_launch(pool, token, None)
    }

    /// The same with texting to homeowners launched at `launch` and no number live.
    fn with_launch(pool: &PgPool, token: String, launch: Option<Timestamp>) -> Self {
        let terms = (
            "2026-11-01".to_owned(),
            "Sample homeowner terms for tests only.",
        );
        let keys = PickCodeKeys::new(FakeVerify, vault(), secret(), terms);
        let keys = keys.with_homeowner_texting(None, launch);
        let clock = Arc::new(ManualClock::new(ts(DAY)));
        let app = pick_flow_routes(pool.clone(), clock.clone(), Some(keys))
            .merge(quote_page_routes(pool.clone(), clock));
        Self {
            app,
            token,
            tier: None,
        }
    }

    /// Posts `pairs` to `/q/<token><tail>` as the browser would, keeping a package cookie set.
    async fn post(&mut self, tail: &str, pairs: &[(&str, &str)]) -> (StatusCode, String) {
        let csrf: String = Sha256::digest(format!("laftly.csrf.pre\0{COOKIE}").as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let body = pairs.iter().fold(format!("csrf={csrf}"), |body, (k, v)| {
            format!("{body}&{k}={v}")
        });
        let mut cookies = format!("{PRE_SESSION_COOKIE}={COOKIE}");
        if let Some(tier) = &self.tier {
            cookies.push_str(&format!("; {tier}"));
        }
        let request = Request::post(format!("/q/{}{tail}", self.token))
            .header(header::HOST, "laftly.test")
            .header(header::ORIGIN, "https://laftly.test")
            .header("sec-fetch-site", "same-origin")
            .header(header::COOKIE, cookies)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .expect("request");
        let response = self.app.clone().oneshot(request).await.expect("response");
        let set = response.headers().get(header::SET_COOKIE);
        if let Some(set) = set.and_then(|v| v.to_str().ok()) {
            self.tier = set.split(';').next().map(str::to_owned);
        }
        read(response).await
    }

    /// The quote page as she sees it, with `query`.
    async fn quote_page(&self, query: &str) -> String {
        let request = Request::get(format!("/q/{}{query}", self.token))
            .header(header::HOST, "laftly.test")
            .body(Body::empty())
            .expect("request");
        read(self.app.clone().oneshot(request).await.expect("response"))
            .await
            .1
    }

    /// The card's Pick with `tier`, the final Pick, then "Finish my pick": the last answer.
    async fn pick(&mut self, tier: &str) -> (StatusCode, String) {
        let (status, body) = self.post("", &[("quote", "1"), ("tier", tier)]).await;
        if status != StatusCode::OK {
            return (status, body);
        }
        let (status, body) = self
            .post("/pick", &[("quote", "1"), ("share", "yes")])
            .await;
        if status != StatusCode::OK {
            return (status, body);
        }
        let form = [
            ("quote", "1"),
            ("code", CODE),
            ("reach", "call"),
            ("send", "pick"),
        ];
        self.post("/code", &form).await
    }
}

async fn read(response: axum::response::Response) -> (StatusCode, String) {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8(bytes.to_vec()).expect("utf8"))
}

/// A texted-in plumbing job in Quotes ready with quote #1 a tiers quote (Basic $100, Plus $800,
/// Premium $2,000) and #2 a firm $190; returns the job and its quote-page token.
async fn ready(db: &mut PgConnection) -> (Uuid, String) {
    let (conversation, words) = request(db).await;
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
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    let kinds = ["leak repair".to_owned()];
    record_job_facts(db, job, "plumbing_repair", &kinds)
        .await
        .expect("job facts");
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, ts(DAY), Actor::System).await;
        assert!(moved.expect("move").applied().is_some());
    }
    quotes(db, job).await;
    let link = IdSecret::new(1, secret()).expect("id");
    let token = issue(db, &link, job, ts(DAY)).await.expect("token");
    (job, token.as_str().to_owned())
}

/// A homeowner with a fake phone texts in: her open request and its words.
async fn request(db: &mut PgConnection) -> (Uuid, &'static str) {
    let phone = Some(SecretString::from(PHONE.to_owned()));
    let new = NewContact {
        name: None,
        phone,
        email: None,
        address: None,
        onsite_contact: None,
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let words = "my kitchen sink is leaking under the cabinet";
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
    let handled = receive_text(db, &secret(), &msg, Settings::default()).await;
    let conversation = handled.expect("open").conversation.expect("request");
    (conversation, words)
}

/// The two confirmed quotes of [`ready`] (fake wording).
async fn quotes(db: &mut PgConnection, job: Uuid) {
    sqlx::query(
        "INSERT INTO quotes.quote (job_id, business_id, format, tier_names, tier_cents, \
         amount_cents, confirm_on_site, notes, original, ai_read, confirmed, received_at) \
         VALUES ($1, $2, 'tiers', ARRAY['Basic', 'Plus', 'Premium'], \
         ARRAY[10000, 80000, 200000]::bigint[], NULL, false, '', 'Sample wording', false, true, $4), \
         ($1, $3, 'firm', NULL, NULL, 19000, false, '', 'Sample wording', false, true, $5)",
    )
    .bind(job)
    .bind(TIERS_BUSINESS)
    .bind(Uuid::from_u128(0xb440_0002))
    .bind((ts(DAY) + jiff::SignedDuration::from_mins(1)).to_sqlx())
    .bind((ts(DAY) + jiff::SignedDuration::from_mins(2)).to_sqlx())
    .execute(db)
    .await
    .expect("quotes");
}

/// The radio value of package `n` (from 1) on quote #1's card.
fn radio(page: &str, n: usize) -> String {
    let at = format!("id=\"quote-1-tier-{n}\" name=\"tier\" value=\"");
    let rest = &page[page.find(&at).expect("radio") + at.len()..];
    rest[..rest.find('"').expect("value end")].to_owned()
}

async fn picks(db: &mut PgConnection, job: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM picks.pick WHERE job_id = $1")
        .bind(job)
        .fetch_one(db)
        .await
        .expect("picks")
}

/// A11Y-030 (PICK-053, D-3629): after a failed Pick the title begins "Error: " and the focused
/// error summary is the first element in `<main>`, linking to quote #1's first package radio.
fn assert_choose_error_summary(shown: &str) {
    assert!(shown.contains("<title>Error: "), "{shown}");
    let main = shown.split("<main").nth(1).expect("main");
    let first = main.split_once('>').expect("main tag").1.trim_start();
    assert!(
        first.starts_with("<div id=\"tier-summary\" role=\"alert\" tabindex=\"-1\" autofocus>"),
        "{first}"
    );
    assert!(first.contains("<a href=\"#quote-1-tier-1\">"), "{first}");
    assert!(shown.contains("id=\"quote-1-tier-1\""), "{shown}");
    assert_eq!(shown.matches("autofocus").count(), 1, "{shown}");
}

/// TD-FEE-70 (PICK-053): quote #1's Pick offers its three packages, none preselected; the firm
/// quote #2 offers none. No package, a forged one or one the business changed since is the card
/// again with its error, and no pick is stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_70_no_or_stale_package_shows_the_choices_and_stores_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (job, token) = ready(&mut db).await;
    let mut page = Page::new(&pool, token.clone());
    let html = page.quote_page("").await;
    assert_eq!(html.matches("name=\"tier\"").count(), 3, "{html}");
    for label in ["Basic, $100.00", "Plus, $800.00", "Premium, $2,000.00"] {
        assert!(html.contains(label), "{label}");
    }
    assert!(!html.contains("checked"));
    let plus = radio(&html, 2);
    for tier in ["", "1.80000.506c7573ff", "1.70000.506c7573"] {
        let (status, _) = page.post("", &[("quote", "1"), ("tier", tier)]).await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{tier}");
    }
    assert!(
        page.tier.is_none(),
        "no package cookie for a refused package"
    );
    let shown = page.quote_page("?choose=1").await;
    assert!(shown.contains("id=\"quote-1-tier-error\""), "{shown}");
    assert_choose_error_summary(&shown);
    let clean = page.quote_page("").await;
    assert!(!clean.contains("tier-error") && !clean.contains("tier-summary"));
    assert!(!clean.contains("<title>Error: "), "{clean}");
    for (tail, form) in [("", ("tier", plus.as_str())), ("/pick", ("share", "yes"))] {
        let (status, _) = page.post(tail, &[("quote", "1"), form]).await;
        assert_eq!(status, StatusCode::OK, "{tail}");
    }
    sqlx::query("UPDATE quotes.quote SET tier_cents = ARRAY[10000, 90000, 200000]::bigint[] WHERE job_id = $1 AND format = 'tiers'")
        .bind(job)
        .execute(&mut *db)
        .await
        .expect("edit");
    let finish = [
        ("quote", "1"),
        ("code", CODE),
        ("reach", "call"),
        ("send", "pick"),
    ];
    let (status, _) = page.post("/code", &finish).await;
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "a passed code with a stale package"
    );
    let mut reviewed = finish.to_vec();
    reviewed.push(("reviewed_package", plus.as_str()));
    assert_eq!(page.post("/code", &reviewed).await.0, StatusCode::SEE_OTHER);
    let (status, _) = page
        .post("/pick", &[("quote", "1"), ("share", "yes")])
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(page.pick(&plus).await.0, StatusCode::SEE_OTHER);
    assert_eq!(picks(&mut db, job).await, 0);
}

/// TD-FEE-70 (PICK-053, PICK-021): picking package 2 (Plus, $800) stores it on the pick with the
/// $75 introduction fee by job size, and the Confirm page shows that package with the fee basis.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_70_package_two_reaches_the_confirm_page(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (job, token) = ready(&mut db).await;
    let mut page = Page::new(&pool, token);
    let plus = radio(&page.quote_page("").await, 2);
    let (status, body) = page.pick(&plus).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE), "{body}");
    let (pick, index, name, cents): (Uuid, i16, String, i64) = sqlx::query_as(
        "SELECT id, tier_index, tier_name, tier_cents FROM picks.pick WHERE job_id = $1",
    )
    .bind(job)
    .fetch_one(&mut *db)
    .await
    .expect("pick");
    assert_eq!((index, name.as_str(), cents), (1, "Plus", 80_000));
    let fee = pick_fee(&mut db, pick).await.expect("fee").expect("stored");
    assert_eq!(fee.cents, 7_500);
    drop(db);
    let confirm = confirm_page_served(&pool, (TIERS_BUSINESS, pick), ts(DAY)).await;
    assert!(
        confirm.contains("The homeowner chose: Plus, $800.00."),
        "{confirm}"
    );
    assert!(confirm.contains("Your $800.00 quote makes this a medium job."));
    assert!(confirm.contains("Confirm and pay $75"));
}

/// PICK-053, D-7712: a second tab changes the cookie after the first shows its code form.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn finish_keeps_the_package_on_its_own_code_form(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (job, token) = ready(&mut db).await;
    let mut page = Page::new(&pool, token);
    let card = page.quote_page("").await;
    let (basic, plus) = (radio(&card, 1), radio(&card, 2));
    let (status, _) = page.post("", &[("quote", "1"), ("tier", &basic)]).await;
    assert_eq!(status, StatusCode::OK);
    let (status, code) = page
        .post(
            "/pick",
            &[("quote", "1"), ("share", "yes"), ("tier", &basic)],
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(code.contains(&format!(r#"name="reviewed_package" value="{basic}""#)));
    let first = page.tier.clone();
    let (status, _) = page.post("", &[("quote", "1"), ("tier", &plus)]).await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(first, page.tier);
    let form = [
        ("quote", "1"),
        ("code", CODE),
        ("reach", "call"),
        ("send", "pick"),
        ("reviewed_package", &basic),
    ];
    let (status, body) = page.post("/code", &form).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
    let stored: (String, i64) =
        sqlx::query_as("SELECT tier_name, tier_cents FROM picks.pick WHERE job_id = $1")
            .bind(job)
            .fetch_one(&mut *db)
            .await
            .expect("pick");
    assert_eq!(stored, (String::from("Basic"), 10_000));
}

/// PICK-047, PICK-053: an automatic backup must not decide a package for the homeowner.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn only_a_quote_without_packages_can_be_an_automatic_backup(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (job, token) = ready(&mut db).await;
    let mut page = Page::new(&pool, token);
    let plus = radio(&page.quote_page("").await, 2);
    let (_, tiered) = page.post("", &[("quote", "1"), ("tier", &plus)]).await;
    assert!(tiered.contains("or reply 1 YES to get a link. Use the link to choose a package."));
    assert!(tiered.contains(r#"<option value="2">Quote #2</option>"#));

    let (_, firm) = page.post("", &[("quote", "2")]).await;
    assert!(firm.contains("Amount: $190"));
    assert!(firm.contains("or reply 2 YES</p>"));
    assert!(!firm.contains(r#"name="backup""#));

    // A stale review may still offer quote 1. It cannot bind that choice.
    let posted = [("quote", "2"), ("backup", "1"), ("share", "yes")];
    let (status, code) = page.post("/pick", &posted).await;
    assert_eq!(status, StatusCode::OK, "{code}");
    let backup = sqlx::query_scalar::<_, Option<i32>>(
        "SELECT backup_quote FROM picks.backup_choice WHERE job_id = $1 AND for_quote = 2",
    )
    .bind(job)
    .fetch_one(&mut *db)
    .await
    .expect("recorded choice");
    assert_eq!(backup, None);
}

/// PICK-002, PICK-017, PICK-053: the review step says what the quote costs: the chosen package's
/// price alone, a firm quote's amount, and both again when the share box comes back unticked. A
/// Spanish request reads it in Spanish.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_review_step_shows_what_the_quote_costs(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, token) = ready(&mut db).await;
    let mut page = Page::new(&pool, token);
    let plus = radio(&page.quote_page("").await, 2);
    let (_, chosen) = page.post("", &[("quote", "1"), ("tier", &plus)]).await;
    let (_, unticked) = page.post("/pick", &[("quote", "1")]).await;
    assert!(unticked.contains("share-error"), "{unticked}");
    for review in [&chosen, &unticked] {
        assert!(review.contains("<p>Type: Packages</p>"), "{review}");
        assert!(review.contains("<p>Amount: Plus $800</p>"), "{review}");
        assert!(!review.contains("Basic") && !review.contains("Premium"));
    }
    let (_, firm) = page.post("", &[("quote", "2")]).await;
    assert!(firm.contains("<p>Type: Firm price</p>"), "{firm}");
    assert!(firm.contains("<p>Amount: $190</p>"), "{firm}");
    speak_spanish(&mut db).await;
    let (_, spanish) = page.post("", &[("quote", "2")]).await;
    assert!(spanish.contains("<div id=\"pick-price\" lang=\"es\">"));
    assert!(spanish.contains("<p>Monto: $190</p>"), "{spanish}");
}

/// Makes every request's language Spanish and turns Spanish conversations on (TXT-039), with a
/// fake review of every Spanish template.
async fn speak_spanish(db: &mut PgConnection) {
    let records = SpanishRecords {
        reviewed_on: Some("2026-11-02".parse().expect("date")),
        reviewer: "FAKE-REVIEWER".to_owned(),
        reviewed: spanish_template_versions().expect("versions"),
        note_on: Some("2026-11-03".parse().expect("date")),
        note_reference: "FAKE-CAMPAIGN".to_owned(),
        sample: "FAKE-SAMPLE Hola, recibimos su solicitud.".to_owned(),
    };
    let on = turn_spanish_on(db, Uuid::from_u128(0x440), &records, ts(DAY)).await;
    assert!(on.is_ok(), "switch on");
    sqlx::query("UPDATE intake.conversation SET language = 'es'")
        .execute(db)
        .await
        .expect("language");
}

/// PICK-029: once texting has launched with no homeowner number live, her code goes by email, so
/// the review step promises a code and news, never a text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_review_step_promises_a_text_only_when_one_can_go(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, token) = ready(&mut db).await;
    let mut page = Page::new(&pool, token.clone());
    let (_, texted) = page.post("", &[("quote", "2")]).await;
    assert!(texted.contains("we text a 6-digit code to your phone"));
    let mut off = Page::with_launch(&pool, token, Some(ts("2026-11-01T07:00:00Z")));
    let (_, sent) = off.post("", &[("quote", "2")]).await;
    assert!(sent.contains("we send you a 6-digit code"), "{sent}");
    assert!(
        sent.contains("tell you when it's accepted") || sent.contains("tell you when it&#39;s")
    );
    let main = sent.split("<main").nth(1).expect("main");
    let steps = main.split("</form>").next().expect("form");
    assert!(!steps.contains("text you"), "{steps}");
}

/// PICK-053, D-3645, L-0516: malformed duplicates do not clear the last
/// numeric package prompt. The second quote is firm and has no packages.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn package_prompt_ignores_malformed_duplicate_choices(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (job, token) = ready(&mut db).await;
    let page = Page::new(&pool, token);
    for query in [
        "?choose=1&choose=oops",
        "?choose=oops&choose=1",
        "?choose=1&lang=es&choose=oops",
        "?lang=es&choose=2&choose=1&choose=",
    ] {
        let shown = page.quote_page(query).await;
        assert_choose_error_summary(&shown);
        assert!(shown.contains(r#"id="quote-1-tier-error""#), "{query}");
        assert!(!shown.contains(r#"id="quote-2-tier-error""#), "{query}");
    }
    for query in ["?choose=oops", "?choose=1&choose=2"] {
        let shown = page.quote_page(query).await;
        assert!(!shown.contains("tier-summary"), "{query}");
        assert!(!shown.contains("tier-error"), "{query}");
    }
    assert_eq!(picks(&mut db, job).await, 0);
}

/// PICK-013, PICK-053, L-0488 (D-7660): a Pick, on the card or the final one, reads the page's
/// quotes once and answers from them, the package check included. The final Pick's third read is
/// `picks::api::ask_backup`'s own, before it stores her backup.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0488_a_pick_reads_the_shown_quotes_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, token) = ready(&mut db).await;
    let plus = radio(&Page::new(&pool, token.clone()).quote_page("").await, 2);
    let one = one_connection(&pool).await;
    let mut page = Page::new(&one, token);
    let shown = "SELECT business_id, received_at, withdrawn_at IS NOT NULL AS \"withdrawn!\"%";
    for (reads, tail, field) in [(1, "", ("tier", &*plus)), (3, "/pick", ("share", "yes"))] {
        let (status, body) = page.post(tail, &[("quote", "1"), field]).await;
        assert_eq!(status, StatusCode::OK, "{tail}: {body}");
        assert_eq!(executed(&one, shown).await, reads, "{tail}");
    }
}
