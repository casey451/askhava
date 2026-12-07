//! T863; TD-PICK-13 and TD-PICK-76; D-5848, D-5997, D-050. Served pick routes,
//! fake Verify, fixed clock, fake data only. T862 capture via existing read_inbound_for.

use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use askhava_core::api::{Clock, IdSecret, ManualClock};
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    JobStart, Opened, TextIn, answer_opted_out_pick, begin_job, receive_text,
};
use askhava_jobs::api::quote_token::issue;
use askhava_jobs::api::{JobStatus, move_to, record_job_facts};
use askhava_messaging::api::{RevokeChannel, SendingNumber, suppress};
use askhava_ops::api::Actor;
use askhava_picks::api::{OptedOutYes, record_terms_line};
use askhava_portals::api::{
    CODE_SENDS_PER_IP, PRE_SESSION_COOKIE, PickCodeKeys, admit_code_send, pick_flow_routes,
    quote_page_routes,
};
use askhava_privacy::api::{
    InboundWords, NewContact, UpdateAddress, Vault, read_inbound_for, store_contact,
    store_update_address,
};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const PHONE: &str = "+19285550151";
const CODE: &str = "123456";
const COOKIE: &str = "fake-pre-session-cookie-value-0001";
const DAY: &str = "2026-11-02T17:00:00Z";
const TERMS_TEXT: &str = "Sample homeowner terms for tests only.";
const DONE: &str = "Done. The business has your pick.";

/// Ts.
fn ts(s: &str) -> Timestamp {
    s.parse().expect("instant")
}

/// Vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x46), &key(0x56), &url).expect("vault")
}

/// Secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-246".to_owned())
}

/// A Verify stand-in: counts sends and passes only [`CODE`].
#[derive(Clone, Default)]
struct FakeVerify {
    sent: Arc<Mutex<Vec<(String, CodeChannel)>>>,
    checked: Arc<Mutex<Vec<String>>>,
}

impl VerifyAdapter for FakeVerify {
    /// Send code.
    async fn send_code(
        &self,
        _key: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.sent
            .lock()
            .expect("lock")
            .push((to.to_owned(), channel));
        Ok("VEfake".to_owned())
    }

    /// Check code.
    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        self.checked.lock().expect("lock").push(to.to_owned());
        Ok(code == CODE
            && self
                .sent
                .lock()
                .expect("lock")
                .last()
                .is_some_and(|(dest, _)| dest == to))
    }
}

/// The page under test: the pick routes with keys over `verify`, and the quote page.
struct Page {
    app: Router,
    verify: FakeVerify,
    clock: Arc<ManualClock>,
    token: String,
}

impl Page {
    /// New.
    fn new(pool: &PgPool, token: String) -> Self {
        Self::with_gate(pool, token, None)
    }

    /// Configures a reached Gate C with no homeowner sender (web-and-email).
    fn with_gate(pool: &PgPool, token: String, gate: Option<Timestamp>) -> Self {
        Self::with_line(pool, token, (None, gate))
    }

    /// Configures the homeowner sender and the Gate C date as `server` does from the settings.
    fn with_line(
        pool: &PgPool,
        token: String,
        (number, gate): (Option<SendingNumber>, Option<Timestamp>),
    ) -> Self {
        let verify = FakeVerify::default();
        let terms = ("2026-11-01".to_owned(), TERMS_TEXT);
        let keys = PickCodeKeys::new(verify.clone(), vault(), secret(), terms)
            .with_homeowner_texting(number, gate);
        let clock = Arc::new(ManualClock::new(ts(DAY)));
        let app = pick_flow_routes(pool.clone(), clock.clone(), Some(keys))
            .merge(quote_page_routes(pool.clone(), clock.clone()));
        Self {
            app,
            verify,
            clock,
            token,
        }
    }

    /// Sends.
    fn sends(&self) -> usize {
        self.verify.sent.lock().expect("lock").len()
    }

    /// Posts `pairs` to `/q/<token><tail>` as the browser would; returns status and body.
    async fn post(&self, tail: &str, pairs: &[(&str, &str)]) -> (StatusCode, String) {
        let csrf: String = Sha256::digest(format!("askhava.csrf.pre\0{COOKIE}").as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut body = format!("csrf={csrf}");
        for (k, v) in pairs {
            body.push_str(&format!("&{k}={v}"));
        }
        let request = Request::post(format!("/q/{}{tail}", self.token))
            .header(header::HOST, "askhava.test")
            .header(header::ORIGIN, "https://askhava.test")
            .header("sec-fetch-site", "same-origin")
            .header(header::COOKIE, format!("{PRE_SESSION_COOKIE}={COOKIE}"))
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .expect("request");
        read(self.app.clone().oneshot(request).await.expect("response")).await
    }

    /// The final Pick of quote `n` (the code step).
    async fn pick(&self, n: &str) -> String {
        self.clock.advance(jiff::SignedDuration::from_secs(1));
        let (status, body) = self.post("/pick", &[("quote", n), ("share", "yes")]).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// "Finish my pick" on quote `n` with `code` and a call as the contact choice.
    async fn finish(&self, n: &str, code: &str) -> (StatusCode, String) {
        let form = [
            ("quote", n),
            ("code", code),
            ("reach", "call"),
            ("send", "pick"),
        ];
        self.post("/code", &form).await
    }
}

/// Read.
async fn read(response: axum::response::Response) -> (StatusCode, String) {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8(bytes.to_vec()).expect("utf8"))
}

/// A homeowner texts in, gets a plumbing job in Quotes ready with `quotes` confirmed quotes and a
/// quote-page token; returns the request, the job and the token.
async fn ready(db: &mut PgConnection, quotes: u128) -> (Uuid, Uuid, String) {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(PHONE.to_owned())),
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
    facts(db, job).await;
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, ts(DAY), Actor::System).await;
        assert!(moved.expect("move").applied().is_some());
    }
    for n in 1..=quotes {
        quote(db, job, n).await;
    }
    let link = IdSecret::new(1, secret()).expect("id");
    let token = issue(db, &link, job, ts(DAY)).await.expect("token");
    (her, job, token.as_str().to_owned())
}

/// Stores the catalog and records `job`'s facts, plumbing repair and leak repair: not fee-free,
/// the default visit tier, one-time (FEE-005, D-2331).
async fn facts(db: &mut PgConnection, job: Uuid) {
    askhava_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    let types = ["leak repair".to_owned()];
    record_job_facts(db, job, "plumbing_repair", &types)
        .await
        .expect("job facts");
}

/// Business `n` quotes on `job`, confirmed, arriving `n` minutes in (fake wording).
async fn quote(db: &mut PgConnection, job: Uuid, n: u128) {
    sqlx::query(
        "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site, \
         notes, original, ai_read, confirmed, received_at) \
         VALUES ($1, $2, 'firm', 19000, false, '', 'Sample wording', false, true, $3)",
    )
    .bind(job)
    .bind(business(n))
    .bind((ts(DAY) + jiff::SignedDuration::from_mins(i64::try_from(n).expect("small"))).to_sqlx())
    .execute(db)
    .await
    .expect("quote");
}

/// Business.
fn business(n: u128) -> Uuid {
    Uuid::from_u128(0xb246 + n)
}

const EMAIL: &str = "zelda@example.invalid";
const REPLACEMENT: &str = "zelda2@example.invalid";

/// Capture an address by the actual conversation reader, not the quote page or vault contact.
async fn capture(db: &mut PgConnection, her: Uuid, address: &str) {
    let words = InboundWords {
        emergency: &[],
        opt_out: &["stop"],
        help: &["help"],
        start: &["start"],
    };
    let raw = format!("my email is {address}");
    read_inbound_for(db, &vault(), her, &raw, &words)
        .await
        .expect("capture");
}

/// Place the fake verified number on the actual opt-out list.
async fn opted_out(db: &mut PgConnection) {
    suppress(
        db,
        &vault(),
        PHONE,
        (RevokeChannel::Portal, "portal"),
        ts(DAY),
    )
    .await
    .expect("suppress");
}

/// Count all outbound rows for the homeowner, excluding preexisting setup traffic by comparison.
async fn traffic(db: &mut PgConnection, her: Uuid) -> (i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1), (SELECT count(*) FROM messaging.email_outbox WHERE recipient_id = $1)").bind(her).fetch_one(db).await.expect("traffic")
}

/// Assert the Verify recipient and channel without exposing contact values in diagnostics.
fn sent_to(page: &Page, address: &str, channel: CodeChannel) {
    let sent = page.verify.sent.lock().expect("lock");
    assert_eq!(sent.len(), 1);
    assert!(sent[0].0 == address, "wrong Verify destination");
    assert_eq!(sent[0].1, channel);
}

/// An opted-out homeowner receives the code only at the captured conversation address.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_opted_out_conversation_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    opted_out(&mut db).await;
    let before = traffic(&mut db, her).await;
    let page = Page::new(&pool, token);
    let body = page.pick("2").await;
    sent_to(&page, EMAIL, CodeChannel::Email);
    assert!(!body.contains("Call me with the code instead"));
    assert!(!body.contains("We texted a 6-digit code"));
    assert!(body.to_lowercase().contains("email"));
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
    assert_eq!(traffic(&mut db, her).await, before);
}

/// D-6325: replacing the address voids the outstanding code until a fresh send.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_replaced_address_does_not_retarget_check(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    opted_out(&mut db).await;
    let page = Page::new(&pool, token);
    page.pick("2").await;
    sent_to(&page, EMAIL, CodeChannel::Email);
    capture(&mut db, her, REPLACEMENT).await;
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.contains(DONE));
    assert!(page.verify.checked.lock().expect("lock").is_empty());
    page.clock.advance(jiff::SignedDuration::from_secs(1));
    let (status, body) = page.post("/code", &[("quote", "2"), ("send", "new")]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("emailed"));
    {
        let sent = page.verify.sent.lock().expect("lock");
        assert_eq!(sent.len(), 2);
        assert!(sent[1].0 == REPLACEMENT);
        assert_eq!(sent[1].1, CodeChannel::Email);
    }
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
    let checked = page.verify.checked.lock().expect("lock");
    assert_eq!(checked.len(), 1);
    assert!(checked[0] == REPLACEMENT);
}

/// An update address typed on the quote page never receives a pick code; no call is offered.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_quote_page_address_is_not_a_conversation_address(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    let addr = UpdateAddress::parse(EMAIL).expect("fake address");
    store_update_address(&mut db, &vault(), her, &addr, ts(DAY))
        .await
        .expect("store update address");
    opted_out(&mut db).await;
    let before = traffic(&mut db, her).await;
    let page = Page::new(&pool, token);
    let body = page.pick("2").await;
    assert_eq!(page.sends(), 0);
    assert!(!body.contains("Call me with the code instead"));
    assert!(!body.contains("type=\"email\""));
    assert_eq!(traffic(&mut db, her).await, before);
}

/// Opt-out with no address: page refuses a code but the real text-pick entry still works.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_76_opted_out_no_address_still_accepts_yes(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, job, token) = ready(&mut db, 2).await;
    opted_out(&mut db).await;
    let before = traffic(&mut db, her).await;
    let early = Page::new(&pool, token.clone()).pick("2").await;
    assert!(
        early.contains("can&#39;t text your phone right now"),
        "{early}"
    );
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    let body = page.pick("2").await;
    assert_eq!(page.sends(), 0);
    assert!(!body.contains("Call me with the code instead"));
    assert!(!body.contains("type=\"email\""));
    assert!(body.contains("can&#39;t send your code here"));
    record_terms_line(
        &mut db,
        (job, Uuid::from_u128(0x0008_6311)),
        "fake:en:000000000000",
        ts(DAY),
    )
    .await
    .expect("terms line");
    let picked = answer_opted_out_pick(&mut db, her, "2 YES", ts(DAY))
        .await
        .expect("yes");
    assert!(matches!(picked, Some(OptedOutYes::Picked(_))));
    assert_eq!(traffic(&mut db, her).await, before);
}

/// Before Gate C, the existing unconfigured page fixture still uses Verify SMS.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_76_before_gate_c_sms_pin(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, _, token) = ready(&mut db, 2).await;
    let page = Page::new(&pool, token);
    let body = page.pick("2").await;
    sent_to(&page, PHONE, CodeChannel::Sms);
    assert!(body.contains("We texted a 6-digit code to your phone."));
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
}
/// TD-PICK-76: texting unavailable, no address, explicit call and no messages.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_76_tapped_call_without_address(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    let before = traffic(&mut db, her).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    let body = page.pick("2").await;
    assert!(body.contains("Call me with the code instead"));
    assert!(!body.contains("type=\"email\""));
    assert_eq!(page.sends(), 0);
    let (status, body) = page
        .post("/code", &[("quote", "2"), ("send", "call")])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("We called your phone"));
    sent_to(&page, PHONE, CodeChannel::Call);
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
    assert_eq!(traffic(&mut db, her).await, before);
}

/// TD-PICK-13: after Gate C, an unavailable sender uses the conversation email.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_web_email_mode(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    let before = traffic(&mut db, her).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    let body = page.pick("2").await;
    sent_to(&page, EMAIL, CodeChannel::Email);
    assert!(body.contains("We emailed you"));
    assert!(body.contains("Send a new code by email"));
    assert!(!body.contains("code from our text"));
    let (_, body) = page.finish("2", "").await;
    assert!(body.contains("Enter the 6-digit code from our email"));
    assert!(page.verify.checked.lock().expect("lock").is_empty());
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
    assert_eq!(traffic(&mut db, her).await, before);
}

/// TD-PICK-76: a tapped call after 9 p.m. is refused without an email field.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_76_call_quiet_hours(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    let before = traffic(&mut db, her).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    assert!(
        page.pick("2")
            .await
            .contains("Call me with the code instead")
    );
    page.clock
        .advance(jiff::SignedDuration::from_secs(11 * 3600));
    let (status, body) = page
        .post("/code", &[("quote", "2"), ("send", "call")])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("can&#39;t place the call"));
    assert!(body.contains("/help"));
    assert!(!body.contains("type=\"email\""));
    assert_eq!(page.sends(), 0);
    assert_eq!(traffic(&mut db, her).await, before);
}

/// The fake homeowner line (a 555 number) configured as the live sender.
fn line() -> Option<SendingNumber> {
    Some(SendingNumber::parse("+19285550100").expect("fake number"))
}

/// Records the homeowner line's state as the owner portal's stored row does (TXT-021, TXT-024).
async fn line_state(db: &mut PgConnection, on: bool, state: &str) {
    let since = (state != "working").then(|| ts(DAY).to_sqlx());
    sqlx::query(
        "INSERT INTO messaging.mode_state (audience, texting_on, line_state, suspended_since, \
         launch_channel, actor_id, changed_at) VALUES ('homeowner', $1, $2, $3, 'sms', $4, now())",
    )
    .bind(on)
    .bind(state)
    .bind(since)
    .bind(Uuid::from_u128(0x0a))
    .execute(db)
    .await
    .expect("line state");
}

/// PICK-029, TXT-021, TXT-024, D-5848: after Gate C, with the homeowner line in `(on, state)`,
/// the code goes by `channel` (email to her conversation address, or the Verify SMS on a working
/// line) and the pick completes with no text or email row for her.
async fn line_case(pool: &PgPool, (on, state): (bool, &str), channel: CodeChannel) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    line_state(&mut db, on, state).await;
    let before = traffic(&mut db, her).await;
    let page = Page::with_line(pool, token, (line(), Some(ts(DAY))));
    let body = page.pick("2").await;
    let email = channel == CodeChannel::Email;
    sent_to(&page, if email { EMAIL } else { PHONE }, channel);
    assert_eq!(body.contains("We emailed you"), email, "{state}");
    assert_eq!(body.contains("We texted a 6-digit code"), !email, "{state}");
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE), "{state}");
    assert_eq!(traffic(&mut db, her).await, before);
}

/// TXT-021: the homeowner texting switch is off.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_switched_off_line_emails(pool: PgPool) {
    line_case(&pool, (false, "working"), CodeChannel::Email).await;
}

/// TXT-024: the homeowner number is suspended.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_suspended_line_emails(pool: PgPool) {
    line_case(&pool, (true, "suspended"), CodeChannel::Email).await;
}

/// TXT-024, D-5848: restored but not yet switched back on is paused, treated as suspended.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_paused_line_emails(pool: PgPool) {
    line_case(&pool, (true, "restored"), CodeChannel::Email).await;
}

/// The opposite branch: a working, switched-on line after Gate C keeps the Verify SMS.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_live_line_keeps_the_sms(pool: PgPool) {
    line_case(&pool, (true, "working"), CodeChannel::Sms).await;
}

/// D-6325: a mode flip alone never voids a code; the check follows the attempt's email channel.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_mode_flip_keeps_the_emailed_code(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    line_state(&mut db, false, "working").await;
    let page = Page::with_line(&pool, token, (line(), Some(ts(DAY))));
    page.pick("2").await;
    sent_to(&page, EMAIL, CodeChannel::Email);
    line_state(&mut db, true, "working").await;
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
    let checked = page.verify.checked.lock().expect("lock");
    assert_eq!(checked.len(), 1);
    assert!(checked[0] == EMAIL, "checked at the emailed address");
}

/// TD-PICK-76, PICK-055: at the voice cap (3 calls to her number today) the tapped call is not
/// placed; the page says so, points to the help page and shows no email field.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_76_call_voice_cap(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    let before = traffic(&mut db, her).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    assert!(
        page.pick("2")
            .await
            .contains("Call me with the code instead")
    );
    let mut placed = 0;
    let body = loop {
        page.clock.advance(jiff::SignedDuration::from_mins(2));
        let (status, body) = page
            .post("/code", &[("quote", "2"), ("send", "call")])
            .await;
        assert_eq!(status, StatusCode::OK);
        if !body.contains("We called your phone") {
            break body;
        }
        placed += 1;
        assert!(placed <= 3, "a fourth call was placed");
    };
    assert_eq!(placed, 3);
    assert!(body.contains("can&#39;t place the call"));
    assert!(body.contains("/help"));
    assert!(!body.contains("type=\"email\""));
    assert_eq!(page.sends(), 3);
    assert_eq!(traffic(&mut db, her).await, before);
}

/// Fills the SEC-014 per-IP send limit for the page's client IP (no forwarding header: the peer,
/// unspecified in a `oneshot`), at the page clock the route counts on.
async fn fill_ip_limit(pool: &PgPool, page: &Page) {
    let ip = std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED);
    for _ in 0..CODE_SENDS_PER_IP.max {
        admit_code_send(pool, (ip, None), (page.clock.now(), i32::MAX))
            .await
            .expect("admit");
    }
}

/// PICK-029, PICK-013, SEC-014, D-6749: at the per-IP limit in web-and-email mode a new email code
/// shows the daily-limit line with the form, like the SMS path, and her emailed code still works.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_email_mode_ip_limit_keeps_the_form(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    assert!(page.pick("2").await.contains("We emailed you"));
    fill_ip_limit(&pool, &page).await;
    let (status, body) = page.post("/code", &[("quote", "2"), ("send", "new")]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains("sent as many codes as we can today"),
        "{body}"
    );
    assert!(!body.contains("You haven&#39;t picked a quote yet"));
    assert!(body.contains("name=\"code\""));
    assert!(body.contains("Send a new code by email"));
    assert_eq!(page.sends(), 1);
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(DONE));
}

/// TD-PICK-76, SEC-014, D-6749: the plain call offer sends nothing, so the per-IP limit does not
/// take it away; only the tapped call is counted.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_76_call_offer_not_counted(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, _, token) = ready(&mut db, 2).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    fill_ip_limit(&pool, &page).await;
    assert!(
        page.pick("2")
            .await
            .contains("Call me with the code instead")
    );
    let (status, body) = page
        .post("/code", &[("quote", "2"), ("send", "call")])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("can&#39;t place the call"));
    assert_eq!(page.sends(), 0);
}

/// TD-PICK-13, CON-029 (D-6749): after Gate C in web-and-email mode a homeowner-paused job
/// gets no code, and its refusal never says "text".
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_paused_job_after_gate_c_never_says_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, job, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    sqlx::query(
        "INSERT INTO intake.homeowner_pause (conversation_id, job_id, inbox_id, paused_at) \
         SELECT id, $1, gen_random_uuid(), now() FROM intake.conversation",
    )
    .bind(job)
    .execute(&mut *db)
    .await
    .expect("pause");
    let before = traffic(&mut db, her).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    let body = page.pick("2").await;
    assert_eq!(page.sends(), 0);
    assert!(!body.to_lowercase().contains("text"), "{body}");
    assert!(!body.contains("Finish my pick"));
    assert_eq!(traffic(&mut db, her).await, before);
}

/// PICK-029, TXT-034 (D-6807): in web-and-email mode a capped email send leaves no attempt; the
/// Finish that follows (no code to check) never tells her to use a code "from our text".
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_13_capped_email_then_finish_never_says_our_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (her, _, token) = ready(&mut db, 2).await;
    capture(&mut db, her, EMAIL).await;
    let page = Page::with_gate(&pool, token, Some(ts(DAY)));
    fill_ip_limit(&pool, &page).await;
    let body = page.pick("2").await;
    assert!(body.contains("Send a new code by email"), "{body}");
    assert_eq!(page.sends(), 0);
    let (status, body) = page.finish("2", CODE).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.contains(DONE));
    assert!(body.contains("name=\"code\""), "{body}");
    assert!(!body.contains("from our text"), "{body}");
    assert!(body.contains("the 6-digit code we sent you"), "{body}");
    assert_eq!(page.sends(), 0);
    assert!(page.verify.checked.lock().expect("lock").is_empty());
}
