//! TD-SEC-14, SEC-033 (T548; D-3891, D-4258, D-5567, D-5670, D-6341, D-6791): the browser-tamper
//! test for the money and pick routes. Real signed-in business fixtures drive `build_router`
//! in-process with the real Confirm handler merged as its test route and a counted Stripe double.
//!
//! Routes (`docs/architecture.md` section 13 at claim, every money or pick route with an ID
//! segment): `/b/picks/{pick}`, `/b/picks/{pick}/confirm` (GET, POST: `press`,
//! `payment_method`), `/b/picks/{pick}/confirm/code`, `/b/picks/{pick}/cant-take` (GET, POST),
//! `/b/picks/{pick}/notices`, `/b/charges/{pick}`, `/b/jobs/{j}` and its `/withdraw` and `/quote`. Each
//! `{pick}` and `{j}` is replaced by another signed-in business's ID, a well-formed ID that
//! exists nowhere and a malformed one; a refusal is the one 404 with one `authz_denied` event
//! (the Business door), changes no pick, quote, ledger, intent, attempt or saved-card row, calls
//! no Stripe and logs no raw path. The state-forbidden cells withdraw the quote of the actor's
//! own picked job, and press and Can't take again on the actor's own pick once its lawful Can't
//! take has ended it.
//!
//! `press` is an attempt nonce (FEE-016, D-6341): a used press replays its result with no second
//! Stripe call, a new press on a paid pick answers already-paid with no new attempt, another
//! pick's press on the actor's own payable pick is a new attempt charging only that pick's stored
//! fee once and changing no other pick's rows; a non-UUID, one cent around the fee, `0` and a
//! negative are a 422. `payment_method`: a non-`pm_` value makes no attempt and no confirm; a
//! different valid card on the actor's own payable pick charges exactly the stored fee and saves
//! no card (SEC-038).
//!
//! T633 (D-6791, D-6857) adds the link-token, homeowner and complaint cells, each asserting the
//! refusal's status, no-store, no change to the pick, quote, money, job, complaint and photo rows,
//! no Stripe call, the door's one security event (none for a 422, D-5670) and no raw path logged:
//! `/b/a/quote/{object}/{token}` (another business's token, the own token on another job, an
//! expired, unknown and malformed token, an unknown job; a used link and a cancelled job),
//! `/q/{token}` with `/close`, `/code` and `/pick` (unknown and malformed tokens; the pick form's
//! `quote`, `business` and `tier` and the code step's `quote` tampered; a cancelled job),
//! `/b/not-a-fit/{object}/{token}` (another business's and an unknown job, no session),
//! `/b/sign-in/{token}` (used and unknown), `/b/complaints/{complaint}/reply` (another
//! business's, a cards-only second team member, unknown, malformed), `/h/requests/{job}/photos`
//! (another homeowner's and an unknown job; after her card is shown), `/photos/{token}` (unknown)
//! and `/help/my-data/{object}/{token}` over a real seeded link (unknown, forged, malformed). Each
//! cell set has its positive control (the own link, page or upload answers).
//!
//! T965 (D-6858) adds: a real pick through `/q/{token}/pick` and `/q/{token}/code` with the
//! Verify double (`quote`, `business`, `tier` and a money field tampered; a cancelled job); every
//! non-Quote kind on `/b/a/{kind}/{object}/{token}` with another business's token, the own token
//! on another object, an unknown, an expired token and a state-forbidden object; an expired and
//! another person's `/photos/{token}`; and the SEC-033 scan of detached-task and spawned-thread
//! logs over `log_capture::start_all_threads`.
//!
//! T598 (D-6871, D-6891) adds `/c/{token}/{answer}`, `/f/{token}`, `/q/{token}/updates` and its
//! `/confirm`, each with another person's token (a business's live action link), an unknown, a
//! malformed, a used (re-issued) and an expired token (the Link door's bare 404, no event), a 422
//! with no event and a used link's second answer changing nothing, beside a positive control; and
//! the SEC-033 planted-sentinel scan (`leak`): her real pick's codes, her update address, a phone
//! number and address typed into her feedback, and the configured secrets and keys appear in no
//! rendered page, served script, source map (built here from `app/portals/static`, since Ci
//! builds no `.js`), `Location` or logged line, and each link token only in its own link path on
//! its own page. With T548, T633 and T965 this closes TD-SEC-14.
//!
//! Left out here, with why: a card attached to another Stripe customer is refused by Stripe and
//! cannot be modelled by the stand-in, so it is unproved here (D-6341); the update confirm token
//! rides in `?confirm=` by design (D-5340), so the scan sends that confirm link and proves the
//! token sits only in its page's hidden field, in no other page, script, map or log line;
//! `/b/quote/{job}/auto-confirm` and `auto_confirm` are not served before T731; the
//! owner's `/owner/refunds/{pick}` routes sit behind the Owner door, whose refusal of a business
//! is `door_matrix.rs`'s. Fake data only.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use laftly_adapters::api::{
    AdapterError, AdapterMode, Charge, CodeChannel, IdempotencyKey, IntentMetadata, MaskedPool,
    PaymentIntent, PaymentsAdapter, TwilioConfig, VerifyAdapter,
};
use laftly_businesses::api::{
    AccountStatus, Acting, Checks, Event, NewComplaint, Roles, add_member, add_owner, apply,
    record_complaint, record_session_step_up,
};
use laftly_core::api::{
    ClientIpPolicy, Guarded, IdSecret, LinkKind, LinkSalt, ManualClock, Settings, SystemClock,
    link_token,
};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{
    Answer, JobStart, Opened, TextIn, begin_job, receive_text, record_answer,
};
use laftly_integration::log_capture;
use laftly_jobs::api::quote_token::issue;
use laftly_jobs::api::{JobStatus, create, move_to, record_job_facts};
use laftly_licensing::api::{
    ClassMap, DailyCheck, Holder, Job, LicenseKind, arizona_day, check_license, import_roc_list,
};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    AUTHORIZATION_TEXT, BusinessId, IntentStripe, StripeAccount, StripeWebhook,
    accept_authorization, ensure_customer, fee_terms_in_force,
};
use laftly_picks::api::{HoldAsk, PagePick, page_pick};
use laftly_portals::api::{
    ActionKind, ActionTarget, ApprovalSecret, ConfirmRoute, ConfirmSettings, CookieJar,
    PickCodeKeys, PortalsError, Realm, SIGNIN_LINK_ROUTE, SIGNIN_ROUTE, SecretAnswer, SignIn,
    SignInAddress, SignInMail, business_principal, confirm_routes, csrf_token, current_session,
    ensure_pre_session, mint_action_link, open_action_link, pick_flow_routes, quote_page_routes,
    signin_post, signin_request, start_session, use_action_link,
};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use laftly_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, Submitted, parse_quote,
    send_cards, submit_quote,
};
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router builder, router parts and pick releaser are called here"
)]
mod server;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use server::release_sink::PickReleaser;
use server::*;
use server::{RouterParts, build_router};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-t261";
const CLIENT_SECRET: &str = "pi_fake261_secret_fake";

/// Now for this fixture.
fn now() -> Timestamp {
    Timestamp::now()
}

/// Vault for this fixture.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x61), &key(0x62), &url).expect("vault")
}

/// Masked for this fixture.
fn masked() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let config = TwilioConfig::from_settings(&settings, pairs).expect("pool");
    config.pool().clone()
}

/// A Stripe that counts PaymentIntent creates and confirms; `approve` answers `requires_action`.
#[derive(Default)]
struct FakeStripe {
    creates: AtomicUsize,
    confirms: AtomicUsize,
    amount: AtomicUsize,
    approve: AtomicBool,
}

/// Intent for this fixture.
fn intent(id: &str, state: &str) -> PaymentIntent {
    PaymentIntent {
        id: id.to_owned(),
        status: state.to_owned(),
        amount: 2500,
        currency: "usd".to_owned(),
        customer: "cus_fake261".to_owned(),
        metadata: IntentMetadata {
            pick_id: String::new(),
        },
        livemode: Some(false),
        latest_charge: (state == "succeeded").then(|| "ch_fake261".to_owned()),
    }
}

impl PaymentsAdapter for FakeStripe {
    /// Create customer for this fixture.
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok(format!("cus_fake{}", Uuid::new_v4().simple()))
    }

    /// Create payment intent for this fixture.
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    /// Fetch payment intent for this fixture.
    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        Ok(intent(id, "succeeded"))
    }

    /// Create refund for this fixture.
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

impl IntentStripe for FakeStripe {
    /// Create intent for this fixture.
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        cents: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        self.amount.store(cents as usize, Ordering::SeqCst);
        self.creates.fetch_add(1, Ordering::SeqCst);
        Ok(format!("pi_fake{}", pick.replace('-', "")))
    }

    /// Confirm intent for this fixture.
    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        id: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        self.confirms.fetch_add(1, Ordering::SeqCst);
        let approve = self.approve.load(Ordering::SeqCst);
        Ok(intent(
            id,
            if approve {
                "requires_action"
            } else {
                "succeeded"
            },
        ))
    }
}

/// FEE-014, D-3719: the fake confirm through the counting Stripe, a bank approval's client secret
/// taken from that confirm's own answer.
struct FakeApproval(Arc<StripeWebhook<FakeStripe, PickReleaser>>);

impl ApprovalSecret for FakeApproval {
    /// Confirm keeping secret for this fixture.
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        card: &'a str,
    ) -> SecretAnswer<'a> {
        Box::pin(async move {
            let made = self.0.stripe.confirm_intent(key, intent, card).await?;
            let approve = made.status == "requires_action";
            Ok((made, approve.then(|| SecretString::from(CLIENT_SECRET))))
        })
    }
}

/// Hooks for this fixture.
fn hooks<S>(pool: &PgPool, stripe: S) -> Arc<StripeWebhook<S, PickReleaser>> {
    let none: [(String, String); 0] = [];
    let clock = Arc::new(ManualClock::new(now()));
    Arc::new(StripeWebhook {
        pool: pool.clone(),
        stripe,
        secret: SecretString::from("whsec_fake_t261"),
        account: StripeAccount {
            live: false,
            account: "acct_fake261".to_owned(),
        },
        mode: AdapterMode::StandIn,
        stand_in_host: IpAddr::V4(Ipv4Addr::LOCALHOST),
        client_ip: ClientIpPolicy::from_pairs(none).expect("policy"),
        clock: clock.clone(),
        sink: PickReleaser::new(pool.clone(), vault(), masked(), clock),
    })
}

/// A Stripe whose calls the test reads after the router took its own.
struct Counted {
    app: Router,
    hooks: Arc<StripeWebhook<FakeStripe, PickReleaser>>,
}

/// Counted for this fixture.
fn counted(pool: &PgPool, launch: Option<Timestamp>) -> Counted {
    let parts = RouterParts::from((None, None, None, None));
    counted_with(pool, launch, parts, Router::new())
}

/// The counted Stripe router with only the production parts and routes a T633 cell adds.
fn counted_with(
    pool: &PgPool,
    launch: Option<Timestamp>,
    parts: RouterParts,
    extra: Router,
) -> Counted {
    let hooks = hooks(pool, FakeStripe::default());
    let settings = launch.map(|launch| ConfirmSettings {
        publishable_key: "pk_test_fake261".to_owned(),
        launch,
        secret: SecretString::from(ID_SECRET),
    });
    let route = ConfirmRoute {
        hooks: Arc::clone(&hooks),
        settings,
        approval: Arc::new(FakeApproval(Arc::clone(&hooks))),
    };
    let app = build_router(pool.clone(), confirm_routes(route).merge(extra), parts);
    Counted { app, hooks }
}

impl Counted {
    /// Creates for this fixture.
    fn creates(&self) -> usize {
        self.hooks.stripe.creates.load(Ordering::SeqCst)
    }

    /// Confirms for this fixture.
    fn confirms(&self) -> usize {
        self.hooks.stripe.confirms.load(Ordering::SeqCst)
    }
}

struct Reply {
    status: u16,
    text: String,
    location: Option<String>,
    jar: CookieJar,
    no_store: bool,
}

/// Each request's own client address, so the per-client security-event cap never trims one.
static PEER: AtomicU32 = AtomicU32::new(1);

/// A same-site request by `jar`'s person; `body` "json" is the JSON state `GET`, else the form
/// fields after the CSRF token.
fn request((method, path): (&Method, &str), jar: &CookieJar, body: &str) -> Request<Body> {
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let json = body == "json";
    let accept = if json {
        "application/json"
    } else {
        "text/html"
    };
    let csrf = csrf_token(jar).unwrap_or_default();
    let form = if json {
        String::new()
    } else {
        format!("csrf={csrf}{body}")
    };
    let mut request = Request::builder()
        .method(method.clone())
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "same-origin")
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header(header::ACCEPT, accept)
        .body(Body::from(form))
        .expect("request");
    let [.., hi, lo] = PEER.fetch_add(1, Ordering::SeqCst).to_be_bytes();
    let peer = SocketAddr::from(([198, 18, hi, lo], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// Send for this fixture.
async fn send(app: &Router, (method, path): (&Method, &str), jar: &CookieJar, body: &str) -> Reply {
    send_request(app, request((method, path), jar, body)).await
}

/// Sends a built request; the reply keeps its status, body, set cookies and no-store mark.
async fn send_request(app: &Router, request: Request<Body>) -> Reply {
    let response = app.clone().oneshot(request).await.expect("answer");
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, 1 << 22).await.expect("body");
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let cache = parts.headers.get(header::CACHE_CONTROL);
    let location = parts.headers.get(header::LOCATION);
    Reply {
        status: parts.status.as_u16(),
        text,
        location: location.and_then(|v| v.to_str().ok()).map(str::to_owned),
        jar: response_jar(&parts.headers),
        no_store: cache.is_some_and(|v| v.to_str().is_ok_and(|s| s.contains("no-store"))),
    }
}

/// The owner's one sign-in address; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    /// Addresses for this fixture.
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

    /// Send link for this fixture.
    async fn send_link(
        &self,
        _: &mut PgConnection,
        _: SignInAddress,
        link: &SecretString,
    ) -> Result<(), PortalsError> {
        let token = link.expose_secret().rsplit('/').next().map(str::to_owned);
        *self.sent.lock().unwrap_or_else(PoisonError::into_inner) = token;
        Ok(())
    }
}

/// `to`'s person signed in through `portals`' emailed link (D-1724).
async fn signed_in(pool: &PgPool, to: SignInAddress) -> CookieJar {
    let (app, jar, path) = sign_in_link(pool, to).await;
    let pressed = request((&Method::POST, &path), &jar, "");
    let response = app.oneshot(pressed).await.expect("signed in");
    response_jar(response.headers())
}

/// The cookies a response sets, as the jar the next request sends.
fn response_jar(source: &HeaderMap) -> CookieJar {
    let cookies: Vec<&str> = (source.get_all(header::SET_COOKIE).iter())
        .filter_map(|v| v.to_str().ok()?.split(';').next())
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let mut headers = HeaderMap::new();
    let joined = cookies.join("; ").parse().expect("cookies");
    headers.insert(header::COOKIE, joined);
    CookieJar::from_headers(&headers)
}

/// A real emailed sign-in link through the recording mail and the production POST handlers:
/// the sign-in router, the pre-session jar that asked and the link's path.
async fn sign_in_link(pool: &PgPool, to: SignInAddress) -> (Router, CookieJar, String) {
    let mail = Arc::new(OneMail {
        to,
        sent: Mutex::default(),
    });
    let routes = Router::new()
        .route(SIGNIN_ROUTE, post(signin_request::<OneMail>))
        .route(SIGNIN_LINK_ROUTE, post(signin_post::<OneMail>));
    let app =
        SignIn::new_link_only_for_tests(pool.clone(), Arc::new(SystemClock), Arc::clone(&mail))
            .into_router(routes);
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let asked = request(
        (&Method::POST, SIGNIN_ROUTE),
        &jar,
        "&email=person%40example.invalid",
    );
    app.clone().oneshot(asked).await.expect("asked");
    let token = mail
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = format!("/b/sign-in/{}", token.expect("a link emailed"));
    (app, jar, path)
}

/// Her contact and request naming `job` (fake data); returns her contact.
async fn her_request(pool: &PgPool, job: Uuid, phone: &str) -> Uuid {
    her_request_ids(pool, job, phone).await.0
}

/// Her contact and request naming `job` (fake data); returns her contact and conversation.
async fn her_request_ids(pool: &PgPool, job: Uuid, phone: &str) -> (Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let new = NewContact {
        name: Some(SecretString::from("Dana Testperson")),
        phone: Some(SecretString::from(phone.to_owned())),
        email: None,
        address: Some(SecretString::from("100 Example Ave")),
        onsite_contact: None,
    };
    let contact = store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact");
    let inbound = Inbound {
        words: "my ac is out",
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound,
        received_at: now(),
    };
    let secret = SecretString::from(ID_SECRET);
    let handled = receive_text(&mut db, &secret, &text, IntakeSettings::default()).await;
    let conversation = handled.expect("request").conversation.expect("open");
    let code = job.simple().to_string();
    let answer = Answer {
        conversation,
        question: "job.hvac.p0",
        options: Some(&[(code.as_str(), "fakejob")]),
        words: "fakejob",
        reply: (Uuid::new_v4(), now()),
    };
    record_answer(&mut db, &answer).await.expect("job named");
    (contact, conversation)
}

/// Card for this fixture.
fn card(business: Uuid) -> (CardJob, CardBusiness) {
    let job = Job {
        category: "hvac_repair".to_owned(),
        job_type: "AC not cooling".to_owned(),
        license: LicenseKind::Roc,
        handyman_allowed: false,
        listed: true,
    };
    let town = OfferTown {
        code: "lake_havasu_city".to_owned(),
        state: "AZ".to_owned(),
    };
    let job = CardJob {
        towns: vec![town],
        candidates: vec![job],
        text: String::new(),
    };
    let to = CardBusiness {
        id: business,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    };
    (job, to)
}

/// A firm quote of `cents`, so the fee fixed at the pick is that size's tier (FEE-001, FEE-005).
async fn quoted(pool: &PgPool, business: Uuid, cents: u64) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, now(), false, Actor::System)
        .await
        .expect("job");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let types = ["AC not cooling".to_owned()];
    record_job_facts(&mut db, job, "hvac_repair", &types)
        .await
        .expect("facts");
    let moved = move_to(
        &mut db,
        job,
        (JobStatus::Intake, JobStatus::Open),
        now(),
        Actor::System,
    );
    assert_eq!(moved.await.expect("open"), Guarded::Applied(()));
    let (to_job, to) = card(business);
    let map = ClassMap::shipped().expect("map");
    send_cards(&mut db, map, job, &to_job, &[to], now())
        .await
        .expect("cards");
    let form = QuoteForm {
        price: Price::Firm(cents),
        notes: "Parts and labor included.".to_owned(),
        original: format!("{} parts and labor", cents / 100),
        ai_read: false,
        earliest_visit: None,
    };
    let rules = QuoteRules {
        format: Format::Firm,
        construction_type: true,
        license: LicenseKind::Roc,
        handyman: false,
        certified: false,
    };
    let quote = parse_quote(form, &rules).expect("quote");
    let saved = submit_quote(&mut db, (job, business), &quote, now()).await;
    assert_eq!(saved.expect("saved"), Submitted::Saved);
    job
}

/// A signed-in business owner and a picked job with card authorization accepted.
struct Picked {
    pick: Uuid,
    job: Uuid,
    jar: CookieJar,
}

impl Picked {
    /// Path for this fixture.
    fn path(&self) -> String {
        format!("/b/picks/{}/confirm", self.pick)
    }
}

/// A fake ROC license number, and today's fake ROC list with it Active in class R-39.
const ROC_NUMBER: &str = "ROC900039";
const ROC_LIST: &str = "license_number,class,status,issued_on\nROC900039,R-39,Active,2016-01-01\n";

/// PICK-020 (D-056, D-4897): makes `business` one that may Confirm: its account Active through
/// its sign-up checks, and one fresh Active ROC check row of a fake license number, from a list
/// dated today in Arizona (stored once, however many businesses call this).
async fn eligible(db: &mut PgConnection, business: Uuid, now: Timestamp) {
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let to = apply(db, business, Event::Checked(ok), Actor::System, now).await;
    to.expect("active");
    let listed = import_roc_list(db, arizona_day(now), ROC_LIST).await;
    listed.expect("ROC list");
    let check = check_license(db, business, ROC_NUMBER).await;
    assert_eq!(check.expect("license check"), DailyCheck::Active);
}

/// A real business that may Confirm, with its owner: business, owner member and mailbox IDs.
async fn business_owner(pool: &PgPool) -> (Uuid, Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let business = laftly_businesses::api::create(&mut db, false, now())
        .await
        .expect("business");
    let mailbox = Uuid::new_v4();
    let owner = add_owner(&mut db, business, mailbox, now()).await;
    let member = owner.expect("owner");
    eligible(&mut db, business, now()).await;
    (business, member, mailbox)
}

/// Builds a real business, owner, $325 quote ($25 fee) and pick awaiting Confirm.
async fn picked(pool: &PgPool, phone: &str) -> Picked {
    picked_at(pool, phone, 32_500).await
}

/// Builds a real business, owner, quote of `cents` and pick awaiting Confirm.
async fn picked_at(pool: &PgPool, phone: &str, cents: u64) -> Picked {
    let secret = SecretString::from(ID_SECRET);
    let (business, _, mailbox) = business_owner(pool).await;
    let job = quoted(pool, business, cents).await;
    her_request(pool, job, phone).await;
    let mut tx = pool.begin().await.expect("tx");
    let made = page_pick(&mut tx, (job, false), 1, Actor::System, now()).await;
    tx.commit().await.expect("commit");
    let PagePick::Picked(pick) = made.expect("pick") else {
        panic!("no pick")
    };
    ensure_customer(pool, &FakeStripe::default(), &secret, BusinessId(business))
        .await
        .expect("customer");
    let mut db = pool.acquire().await.expect("db");
    let terms = fee_terms_in_force(&mut db).await.expect("terms");
    let accepted = accept_authorization(
        &mut db,
        BusinessId(business),
        terms,
        AUTHORIZATION_TEXT,
        now(),
    );
    accepted.await.expect("authorization");
    let jar = signed_in(pool, SignInAddress { business, mailbox }).await;
    Picked { pick, job, jar }
}

/// Full row values (not just counts) for the pick, quote and money tables.
async fn snapshot(pool: &PgPool) -> String {
    sqlx::query_scalar(
        r#"SELECT jsonb_build_array(
        (SELECT jsonb_agg(to_jsonb(p) ORDER BY p.id) FROM picks.pick p),
        (SELECT jsonb_agg(to_jsonb(q) ORDER BY q.id) FROM quotes.quote q),
        (SELECT jsonb_agg(to_jsonb(l) ORDER BY l.id) FROM payments.ledger_entry l),
        (SELECT jsonb_agg(to_jsonb(i) ORDER BY i.pick_id) FROM payments.pick_intent i),
        (SELECT jsonb_agg(to_jsonb(a) ORDER BY a.pick_id, a.try_no) FROM payments.charge_attempt a)
    )::text"#,
    )
    .fetch_one(pool)
    .await
    .expect("snapshot")
}

/// The `authz_denied` security events recorded so far (SEC-048).
async fn denials(pool: &PgPool) -> i64 {
    let sql = "SELECT count(*) FROM portals.security_event WHERE kind = 'authz_denied'";
    let count = sqlx::query_scalar(sql).fetch_one(pool).await;
    count.expect("events")
}

/// The saved cards (SEC-038): no tamper and no one-off card adds or replaces one.
async fn saved_cards(pool: &PgPool) -> String {
    let sql = "SELECT coalesce(jsonb_agg(to_jsonb(m) ORDER BY m.stripe_payment_method_id), \
               '[]')::text FROM payments.payment_method m";
    let cards = sqlx::query_scalar(sql).fetch_one(pool).await;
    cards.expect("saved cards")
}

/// The intent row stored for `pick`: its amount in cents and its Stripe intent ID.
async fn intent_of(pool: &PgPool, pick: Uuid) -> (i64, String) {
    let sql = "SELECT amount_cents, stripe_intent_id FROM payments.pick_intent WHERE pick_id = $1";
    let row = sqlx::query_as(sql).bind(pick).fetch_one(pool).await;
    row.expect("pick intent")
}

/// One pick's own rows: the pick, its job's quotes and ledger entries, its intent and attempts.
async fn rows_of(pool: &PgPool, picked: &Picked) -> String {
    sqlx::query_scalar(
        r#"SELECT jsonb_build_array(
        (SELECT jsonb_agg(to_jsonb(p)) FROM picks.pick p WHERE p.id = $1),
        (SELECT jsonb_agg(to_jsonb(q) ORDER BY q.id) FROM quotes.quote q WHERE q.job_id = $2),
        (SELECT jsonb_agg(to_jsonb(l) ORDER BY l.id) FROM payments.ledger_entry l
          WHERE l.job_id = $2),
        (SELECT jsonb_agg(to_jsonb(i)) FROM payments.pick_intent i WHERE i.pick_id = $1),
        (SELECT jsonb_agg(to_jsonb(a) ORDER BY a.try_no) FROM payments.charge_attempt a
          WHERE a.pick_id = $1)
    )::text"#,
    )
    .bind(picked.pick)
    .bind(picked.job)
    .fetch_one(pool)
    .await
    .expect("pick rows")
}

/// `job`'s number, as the job page's `{j}` names it.
async fn job_number(pool: &PgPool, job: Uuid) -> i64 {
    let sql = "SELECT number FROM jobs.job_number WHERE job_id = $1";
    let number = sqlx::query_scalar(sql).bind(job).fetch_one(pool).await;
    number.expect("job number")
}

/// A refused tamper's status and the `authz_denied` events it records: the Business door's one
/// not-found answer, logged (SEC-019, SEC-048), or a validation refusal, not logged (D-5670).
type Want = (u16, i64);
const DENIED: Want = (404, 1);
const INVALID: Want = (422, 0);

/// SEC-033: the request leaves every tracked row, the saved cards and both Stripe counters as
/// they were, answers `want` with its events, and logs no raw path (only route templates).
async fn refuses(
    c: &Counted,
    pool: &PgPool,
    (method, path): (&Method, &str),
    (jar, body): (&CookieJar, &str),
    (status, logged): Want,
) {
    let before = (snapshot(pool).await, saved_cards(pool).await);
    let (events, calls) = (denials(pool).await, (c.creates(), c.confirms()));
    let logs = log_capture::start();
    let result = send(&c.app, (method, path), jar, body).await;
    assert_eq!(result.status, status, "{method} {path} {body}");
    assert!(
        snapshot(pool).await == before.0,
        "rows changed: {method} {path}"
    );
    assert_eq!(saved_cards(pool).await, before.1, "saved cards changed");
    let logged_now = denials(pool).await - events;
    assert_eq!(logged_now, logged, "authz_denied events: {method} {path}");
    assert_eq!((c.creates(), c.confirms()), calls, "Stripe called: {path}");
    assert!(!logs.all().contains(path), "raw path logged: {path}");
}

/// A Confirm press body with this `press` and card.
fn pressing(press: impl std::fmt::Display, card: &str) -> String {
    with_terms(format!("&press={press}&payment_method={card}"))
}

/// The confirms so far and the amount the last intent asked for, in cents.
fn charged(c: &Counted) -> (usize, usize) {
    let amount = c.hooks.stripe.amount.load(Ordering::SeqCst);
    (c.confirms(), amount)
}

/// The values a tampered `{pick}` takes: another business's pick, one that exists nowhere and a
/// malformed one.
fn foreign_picks(other: &Picked) -> [String; 3] {
    let nowhere = Uuid::new_v4().to_string();
    [other.pick.to_string(), nowhere, "not-a-pick".to_owned()]
}

/// A launch date far enough back that the Confirm page charges.
fn launched() -> Option<Timestamp> {
    Some(now() - SignedDuration::from_hours(9600))
}

/// TD-SEC-14: another signed-in business's pick, an unknown and a malformed pick ID in the
/// Confirm URL are the one logged 404 on GET and POST; the own page shows the server's fee.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_confirm_pick_id_other_and_unknown(pool: PgPool) {
    let a = picked(&pool, "+19285550181").await;
    let b = picked(&pool, "+19285550182").await;
    let c = counted(&pool, launched());
    let body = pressing(Uuid::new_v4(), "pm_card_visa");
    for pick in foreign_picks(&b) {
        let path = format!("/b/picks/{pick}/confirm");
        refuses(&c, &pool, (&Method::POST, &path), (&a.jar, &body), DENIED).await;
        refuses(&c, &pool, (&Method::GET, &path), (&a.jar, ""), DENIED).await;
    }
    let good = send(&c.app, (&Method::GET, &a.path()), &a.jar, "").await;
    assert_eq!(good.status, 200);
    assert!(good.text.contains("Confirm and pay $25"));
}

/// D-4258: each extra fee, amount or ID field is a 422 on an otherwise valid Confirm body and
/// changes nothing; the valid control charges exactly the server's fee.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_confirm_unknown_money_and_identity_fields(pool: PgPool) {
    let a = picked(&pool, "+19285550183").await;
    let c = counted(&pool, launched());
    let body = pressing(Uuid::new_v4(), "pm_card_visa");
    let fields = [
        "fee",
        "amount",
        "amount_cents",
        "cents",
        "price",
        "pick",
        "pick_id",
        "quote_id",
        "business_id",
        "job_id",
    ];
    for field in fields {
        for value in ["2499", "2501", "0", "-1", "no"] {
            let tampered = format!("{body}&{field}={value}");
            refuses(
                &c,
                &pool,
                (&Method::POST, &a.path()),
                (&a.jar, &tampered),
                INVALID,
            )
            .await;
        }
    }
    let good = send(&c.app, (&Method::POST, &a.path()), &a.jar, &body).await;
    assert_eq!(good.status, 200);
    assert_eq!(
        charged(&c),
        (1, 2500),
        "the valid control charges the server's fee"
    );
}

/// D-5567, D-5670: `press` is a UUID, not an amount: one cent around the fee, `0`, a negative
/// and a non-number are a 422 that never reaches Stripe; on another business's pick the door
/// refuses first.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_confirm_malformed_press(pool: PgPool) {
    let a = picked(&pool, "+19285550184").await;
    let b = picked(&pool, "+19285550185").await;
    let c = counted(&pool, launched());
    for press in ["2499", "2501", "0", "-1", "not-a-uuid"] {
        let body = pressing(press, "pm_card_visa");
        refuses(
            &c,
            &pool,
            (&Method::POST, &a.path()),
            (&a.jar, &body),
            INVALID,
        )
        .await;
        refuses(
            &c,
            &pool,
            (&Method::POST, &b.path()),
            (&a.jar, &body),
            DENIED,
        )
        .await;
    }
}

/// FEE-016, FEE-017, D-6341: a used press replays its result with no second Stripe call; a new
/// press on the paid pick answers already-paid with nothing new; that used press on another
/// business's own payable pick (a $1,000 quote, so a $75 fee, not the first pick's $25) is a new
/// attempt: one new intent of its own stored fee, confirmed once, and no row of the first pick
/// changed; sent to the paid pick by that business it is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_press_is_a_nonce_not_a_capability(pool: PgPool) {
    let a = picked(&pool, "+19285550186").await;
    let b = picked_at(&pool, "+19285550187", 100_000).await;
    let c = counted(&pool, launched());
    let used = pressing(Uuid::new_v4(), "pm_card_visa");
    let first = send(&c.app, (&Method::POST, &a.path()), &a.jar, &used).await;
    assert_eq!(first.status, 200);
    assert_eq!(charged(&c), (1, 2500), "one charge of the stored fee");
    let own = (&Method::POST, a.path());
    refuses(&c, &pool, (own.0, &own.1), (&a.jar, &used), (200, 0)).await;
    let fresh = pressing(Uuid::new_v4(), "pm_card_visa");
    refuses(&c, &pool, (own.0, &own.1), (&a.jar, &fresh), (200, 0)).await;
    let (paid, creates) = (rows_of(&pool, &a).await, c.creates());
    let other = send(&c.app, (&Method::POST, &b.path()), &b.jar, &used).await;
    assert_eq!(other.status, 200);
    assert_eq!(c.creates(), creates + 1, "a new intent for the second pick");
    assert_eq!(
        charged(&c),
        (2, 7500),
        "confirmed once at its own stored fee"
    );
    let own_intent = format!("pi_fake{}", b.pick.simple());
    assert_eq!(intent_of(&pool, b.pick).await, (7500, own_intent));
    assert_eq!(
        rows_of(&pool, &a).await,
        paid,
        "the first pick's rows changed"
    );
    refuses(&c, &pool, (own.0, &own.1), (&b.jar, &used), DENIED).await;
}

/// SEC-038, D-6341: a non-`pm_` card makes no attempt and no confirm; another business's pick
/// refuses any card; a different valid card on the own payable pick charges exactly the stored
/// fee and saves no card. A card attached to another customer is Stripe's refusal, unproved here.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_payment_method_cells(pool: PgPool) {
    let a = picked(&pool, "+19285550188").await;
    let b = picked(&pool, "+19285550189").await;
    let c = counted(&pool, launched());
    for card in ["card_visa", "", "PM_card_visa", "tok_visa"] {
        let body = pressing(Uuid::new_v4(), card);
        refuses(
            &c,
            &pool,
            (&Method::POST, &a.path()),
            (&a.jar, &body),
            (200, 0),
        )
        .await;
        refuses(
            &c,
            &pool,
            (&Method::POST, &b.path()),
            (&a.jar, &body),
            DENIED,
        )
        .await;
    }
    let cards = saved_cards(&pool).await;
    let other_card = pressing(Uuid::new_v4(), "pm_card_mastercard");
    let lawful = send(&c.app, (&Method::POST, &a.path()), &a.jar, &other_card).await;
    assert_eq!(lawful.status, 200);
    assert_eq!(charged(&c), (1, 2500), "exactly the stored fee");
    assert_eq!(saved_cards(&pool).await, cards, "no saved card replaced");
}

/// TD-SEC-14: every other pick URL refuses another business's, an unknown and a malformed pick,
/// GET and POST alike, as the one logged 404 that changes nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_pick_urls_other_unknown_malformed(pool: PgPool) {
    let a = picked(&pool, "+19285550190").await;
    let b = picked(&pool, "+19285550191").await;
    let c = counted(&pool, launched());
    for pick in foreign_picks(&b) {
        let cells = [
            (Method::GET, format!("/b/picks/{pick}")),
            (Method::GET, format!("/b/picks/{pick}/notices")),
            (Method::GET, format!("/b/charges/{pick}")),
            (Method::GET, format!("/b/picks/{pick}/cant-take")),
            (Method::POST, format!("/b/picks/{pick}/cant-take")),
            (Method::POST, format!("/b/picks/{pick}/confirm/code")),
        ];
        for (method, path) in &cells {
            refuses(&c, &pool, (method, path), (&a.jar, ""), DENIED).await;
        }
    }
}

/// TD-SEC-14: the job page and its withdraw and quote buttons refuse another business's job (by ID and by
/// number), an unknown and a malformed one, as the one logged 404 that changes no quote.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_job_urls_other_unknown_malformed(pool: PgPool) {
    let a = picked(&pool, "+19285550192").await;
    let b = picked(&pool, "+19285550193").await;
    let c = counted(&pool, launched());
    let number = job_number(&pool, b.job).await.to_string();
    for j in [
        b.job.to_string(),
        Uuid::new_v4().to_string(),
        "not-a-job".to_owned(),
    ] {
        let path = format!("/b/jobs/{j}");
        refuses(&c, &pool, (&Method::GET, &path), (&a.jar, ""), DENIED).await;
    }
    for j in [number, "999999999".to_owned(), "not-a-job".to_owned()] {
        for button in ["withdraw", "quote"] {
            let path = format!("/b/jobs/{j}/{button}");
            refuses(&c, &pool, (&Method::POST, &path), (&a.jar, ""), DENIED).await;
        }
    }
}

/// TD-SEC-14 (beyond the actor's rights): withdrawing the quote of the business's own picked
/// job (`EditClosed` after a pick, PICK-051, unlogged; its page is the not-found answer because
/// the fixture stores no card text), and after its lawful Can't take, Can't take again and a
/// Confirm press on the ended pick change nothing and call no Stripe.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_own_pick_state_forbids_the_step(pool: PgPool) {
    let a = picked(&pool, "+19285550194").await;
    let c = counted(&pool, launched());
    let number = job_number(&pool, a.job).await;
    let withdraw = format!("/b/jobs/{number}/withdraw");
    refuses(
        &c,
        &pool,
        (&Method::POST, &withdraw),
        (&a.jar, ""),
        (404, 0),
    )
    .await;
    let cant_take = format!("/b/picks/{}/cant-take", a.pick);
    let ended = send(&c.app, (&Method::POST, &cant_take), &a.jar, "").await;
    assert_eq!(ended.status, 303, "the lawful Can't take");
    refuses(&c, &pool, (&Method::POST, &cant_take), (&a.jar, ""), DENIED).await;
    let body = pressing(Uuid::new_v4(), "pm_card_visa");
    refuses(
        &c,
        &pool,
        (&Method::POST, &a.path()),
        (&a.jar, &body),
        (200, 0),
    )
    .await;
}

/// T633's link-token stand-in: well formed (64 lower-case hex) and issued nowhere.
const UNKNOWN_LINK: &str = "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f";

/// The job, complaint, photo and not-a-fit rows, beside [`snapshot`]'s pick, quote and money rows.
async fn extended_snapshot(pool: &PgPool) -> (String, String) {
    let extra = sqlx::query_scalar(
        r#"SELECT jsonb_build_array(
        (SELECT jsonb_agg(to_jsonb(j) ORDER BY j.id) FROM jobs.job j),
        (SELECT jsonb_agg(to_jsonb(c) ORDER BY c.id) FROM businesses.complaint c),
        (SELECT jsonb_agg(to_jsonb(f) ORDER BY f.id) FROM privacy.photo f),
        (SELECT jsonb_agg(to_jsonb(n) ORDER BY n.business_id, n.job_id)
         FROM ops.not_a_fit_answer n)
    )::text"#,
    )
    .fetch_one(pool)
    .await
    .expect("job, complaint, photo and not-a-fit snapshot");
    (snapshot(pool).await, extra)
}

/// The security events so far by kind: `auth_failed`, `authz_denied`, `csrf_rejected` (SEC-048).
async fn events(pool: &PgPool) -> [i64; 3] {
    let mut counts = [0; 3];
    for (slot, kind) in ["auth_failed", "authz_denied", "csrf_rejected"]
        .iter()
        .enumerate()
    {
        let sql = "SELECT count(*) FROM portals.security_event WHERE kind = $1";
        let count = sqlx::query_scalar(sql).bind(kind).fetch_one(pool).await;
        counts[slot] = count.expect("events");
    }
    counts
}

/// A refused link or realm tamper: its status and the one security event its door names, if any.
type Door = (u16, Option<&'static str>);

/// SEC-033: `sent` answers `status` with no-store, records exactly `event`, changes no tracked
/// row, calls no Stripe and logs neither its raw path nor its body.
async fn refuses_request(c: &Counted, pool: &PgPool, sent: Request<Body>, door: Door) -> Reply {
    let path = sent.uri().path().to_owned();
    let (before, calls) = (extended_snapshot(pool).await, (c.creates(), c.confirms()));
    let logged = events(pool).await;
    let capture = log_capture::start();
    let reply = send_request(&c.app, sent).await;
    let log = capture.all();
    assert_eq!(reply.status, door.0, "tampered route refused: {path}");
    assert!(reply.no_store, "refusal is no-store: {path}");
    assert!(
        extended_snapshot(pool).await == before,
        "rows changed: {path}"
    );
    assert_eq!((c.creates(), c.confirms()), calls, "Stripe called: {path}");
    let mut want = logged;
    let kinds = ["auth_failed", "authz_denied", "csrf_rejected"];
    if let Some(slot) = door.1.and_then(|k| kinds.iter().position(|x| *x == k)) {
        want[slot] += 1;
    }
    assert_eq!(events(pool).await, want, "security events: {path}");
    assert!(!log.contains(&path), "raw path logged: {path}");
    reply
}

/// [`refuses_request`] for a form request by `jar`'s person.
async fn link_refuses(
    c: &Counted,
    pool: &PgPool,
    (method, path): (&Method, &str),
    (jar, body): (&CookieJar, &str),
    door: Door,
) -> Reply {
    refuses_request(c, pool, request((method, path), jar, body), door).await
}

/// One side for the link cells: a signed-in owner with a firm quote on a job she asked about.
struct LinkSide {
    by: Acting,
    mailbox: Uuid,
    job: Uuid,
    jar: CookieJar,
}

/// A [`LinkSide`] whose homeowner texts from `phone` (fake).
async fn link_side(pool: &PgPool, phone: &str) -> LinkSide {
    let (business, member, mailbox) = business_owner(pool).await;
    let job = quoted(pool, business, 32_500).await;
    her_request(pool, job, phone).await;
    card_sent(pool, job).await;
    let jar = signed_in(pool, SignInAddress { business, mailbox }).await;
    let by = Acting { business, member };
    LinkSide {
        by,
        mailbox,
        job,
        jar,
    }
}

/// `job`'s sent card under its own digest, as the quote form's link page reads it (CARD-023).
async fn card_sent(pool: &PgPool, job: Uuid) {
    let text = "Fake card: AC not cooling.";
    let sql = "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place, \
               photo_ids, category, candidates, emergency, recorded_at, sent_at) VALUES \
               (gen_random_uuid(), $1, $2, $3, 'Fake Town', 'house', '{}', 'hvac_repair', \
               '{AC not cooling}', false, now(), now())";
    let digest = laftly_quotes::api::card_digest(text);
    let q = sqlx::query(sql).bind(job).bind(digest).bind(text);
    q.execute(pool).await.expect("card sent");
}

/// The ID secret the quote page's links are keyed by.
fn id_secret() -> IdSecret {
    IdSecret::new(1, SecretString::from(ID_SECRET)).expect("ID secret")
}

/// The router parts the link pages need: the vault and the quote page's keys.
fn link_parts() -> RouterParts {
    RouterParts::from((None, None, None, None))
        .with_vault(Some(vault()))
        .with_quote_page_keys(Some((vault(), id_secret())))
}

/// A Quote action link for `side`'s owner on `object`, working until `ends`; its raw token.
async fn action_token(pool: &PgPool, side: &LinkSide, object: Uuid, ends: Timestamp) -> String {
    let mut db = pool.acquire().await.expect("db");
    let target = ActionTarget {
        kind: ActionKind::Quote,
        object,
        member: side.by.member,
        business: side.by.business,
    };
    let start = ends - SignedDuration::from_hours(2);
    let link = mint_action_link(&mut db, target, None, (start, ends)).await;
    let link = link.expect("minted");
    link.expose_secret()
        .rsplit('/')
        .next()
        .expect("token")
        .to_owned()
}

/// Whether the Quote link `token` still opens on `job`.
async fn action_open(pool: &PgPool, job: Uuid, token: &str) -> bool {
    let mut db = pool.acquire().await.expect("db");
    let opened = open_action_link(&mut db, (ActionKind::Quote, job), token, now()).await;
    opened.is_ok()
}

/// A Quote action link's path.
fn action_path(job: Uuid, token: &str) -> String {
    format!("/b/a/quote/{job}/{token}")
}

/// TD-SEC-14: `/b/a/quote/{object}/{token}` with another business's token, the actor's token on
/// another job, an expired, an unknown and a malformed token, and an unknown job, is refused on
/// GET and POST and changes nothing; every live link, including another member's link bound to
/// the actor's job, still opens afterwards (a refusal uses no link).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_action_link_wrong_binding_expired_and_unknown(pool: PgPool) {
    let x = link_side(&pool, "+19285550185").await;
    let y = link_side(&pool, "+19285550186").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let ahead = now() + SignedDuration::from_hours(1);
    let mine = action_token(&pool, &x, x.job, ahead).await;
    let theirs = action_token(&pool, &y, y.job, ahead).await;
    let bound = action_token(&pool, &y, x.job, ahead).await;
    let ago = now() - SignedDuration::from_hours(1);
    let expired = action_token(&pool, &x, x.job, ago).await;
    let good = send(
        &c.app,
        (&Method::GET, &action_path(x.job, &mine)),
        &x.jar,
        "",
    )
    .await;
    assert_eq!(good.status, 200, "real quote door opens");
    let cells = [
        (x.job, theirs.as_str()),
        (y.job, mine.as_str()),
        (x.job, expired.as_str()),
        (x.job, UNKNOWN_LINK),
        (x.job, "not-a-token"),
        (Uuid::new_v4(), mine.as_str()),
    ];
    for method in [Method::GET, Method::POST] {
        for (job, token) in cells {
            let path = action_path(job, token);
            link_refuses(&c, &pool, (&method, &path), (&x.jar, ""), (404, None)).await;
        }
    }
    assert!(action_open(&pool, x.job, &mine).await, "own link kept");
    assert!(action_open(&pool, y.job, &theirs).await, "their link kept");
    assert!(action_open(&pool, x.job, &bound).await, "bound link kept");
}

/// A complaint about `side`'s business on its job, recorded at `at`.
async fn complaint_id(pool: &PgPool, side: &LinkSide, at: Timestamp) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let new = NewComplaint {
        business: side.by.business,
        job: side.job,
        kind: "no_show",
        words: "Fake complaint words",
    };
    record_complaint(&mut db, &new, at)
        .await
        .expect("complaint")
        .id
}

/// A second team member of `side`'s business with only the cards-and-quotes role, signed in.
async fn cards_only(pool: &PgPool, side: &LinkSide) -> CookieJar {
    let mailbox = Uuid::new_v4();
    let mut db = pool.acquire().await.expect("db");
    let roles = Roles::new(true, false).expect("roles");
    let added = add_member(&mut db, side.by, mailbox, roles, now()).await;
    added.expect("second team member");
    drop(db);
    let business = side.by.business;
    signed_in(pool, SignInAddress { business, mailbox }).await
}

/// TD-SEC-14: `/b/complaints/{complaint}/reply` with another business's complaint, the own
/// complaint from a cards-only second team member and an unknown or malformed complaint is the
/// Business door's logged 404; the owner's own reply is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_complaint_wrong_business_team_and_unknown(pool: PgPool) {
    let x = link_side(&pool, "+19285550187").await;
    let y = link_side(&pool, "+19285550188").await;
    let team = cards_only(&pool, &x).await;
    let mine = complaint_id(&pool, &x, now()).await.to_string();
    let theirs = complaint_id(&pool, &y, now()).await.to_string();
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let path = |id: &str| format!("/b/complaints/{id}/reply");
    let unknown = Uuid::new_v4().to_string();
    let cells = [
        (&x.jar, theirs.as_str()),
        (&team, mine.as_str()),
        (&x.jar, unknown.as_str()),
        (&x.jar, "not-a-complaint"),
    ];
    let body = "&reply=Sorry%20about%20that";
    for (jar, id) in cells {
        let at = (&Method::POST, path(id));
        link_refuses(&c, &pool, (at.0, &at.1), (jar, body), DOOR).await;
    }
    let good = send(&c.app, (&Method::POST, &path(&mine)), &x.jar, body).await;
    assert!(matches!(good.status, 200 | 303), "own reply control");
}

/// The Business door's refusal: one not-found with one `authz_denied` event (SEC-019, SEC-048).
const DOOR: Door = (404, Some("authz_denied"));

/// A complete firm quote of `dollars` with every quote fact, visiting ten days ahead (PICK-040).
fn quote_body(dollars: u32) -> String {
    let day = now() + SignedDuration::from_hours(240);
    let date = day.to_zoned(jiff::tz::TimeZone::UTC).date();
    format!(
        "&amount={dollars}&notes=Parts+and+labor+included.&trip_fee=none&parts=included\
&permit=not_needed&may_change=no&visit_date={date}&visit_part=morning&spanish=no"
    )
}

/// Marks the Quote link `token` on `job` used, as its served `POST` does (SEC-026).
async fn use_link(pool: &PgPool, job: Uuid, token: &str) {
    let mut tx = pool.begin().await.expect("tx");
    let used = use_action_link(&mut tx, (ActionKind::Quote, job), token, None, now()).await;
    used.expect("link used");
    tx.commit().await.expect("commit");
}

/// TD-SEC-14: a used Quote link no longer opens (GET), and a re-sent `POST` with a tampered
/// amount only replays its page, changing no quote; on a job whose state forbids quoting (her
/// request cancelled) the actor's own live link is refused on GET and POST.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_action_link_used_and_state_forbidden(pool: PgPool) {
    let x = link_side(&pool, "+19285550175").await;
    let y = link_side(&pool, "+19285550176").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let ahead = now() + SignedDuration::from_hours(1);
    let used = action_token(&pool, &x, x.job, ahead).await;
    use_link(&pool, x.job, &used).await;
    let path = action_path(x.job, &used);
    link_refuses(&c, &pool, (&Method::GET, &path), (&x.jar, ""), (404, None)).await;
    let tampered = &quote_body(990);
    let at = (&Method::POST, path.as_str());
    let replayed = link_refuses(&c, &pool, at, (&x.jar, tampered), (200, None)).await;
    let kept = ["value=\"990", "$990"].map(|t| replayed.text.contains(t));
    assert_eq!(kept, [false; 2], "tampered amount not kept");
    let live = action_token(&pool, &y, y.job, ahead).await;
    let mut db = pool.acquire().await.expect("db");
    let gone = (JobStatus::QuotesReady, JobStatus::Cancelled);
    let moved = move_to(&mut db, y.job, gone, now(), Actor::System).await;
    assert_eq!(moved.expect("cancelled"), Guarded::Applied(()));
    drop(db);
    let path = action_path(y.job, &live);
    let at = (&Method::POST, path.as_str());
    link_refuses(&c, &pool, at, (&y.jar, tampered), (404, None)).await;
}

/// A quote-page link for `job`, issued as the job's texts carry it; its raw token.
async fn quote_token(pool: &PgPool, job: Uuid) -> String {
    let mut db = pool.acquire().await.expect("db");
    let token = issue(&mut db, &id_secret(), job, now()).await;
    token.expect("issued").as_str().to_owned()
}

/// TD-SEC-14, SEC-033: the issued quote page opens and its log holds the route template, never
/// the token; an unknown and a malformed token are refused on the page and on its `/close`,
/// `/code` and `/pick` steps, changing nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_quote_link_unknown_and_log_redaction(pool: PgPool) {
    let x = link_side(&pool, "+19285550189").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let token = quote_token(&pool, x.job).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let capture = log_capture::start();
    let good = send(&c.app, (&Method::GET, &format!("/q/{token}")), &jar, "").await;
    assert_eq!(good.status, 200, "issued quote link opens");
    let log = capture.all();
    drop(capture);
    assert!(
        log.contains("/q/{token}"),
        "positive control: route template logged"
    );
    assert!(!log.contains(&token), "raw token in a logged URL");
    for bad in [UNKNOWN_LINK, "not-a-token"] {
        let page = format!("/q/{bad}");
        link_refuses(&c, &pool, (&Method::GET, &page), (&jar, ""), (404, None)).await;
        for (step, body) in [("close", ""), ("code", "&quote=1"), ("pick", "&quote=1")] {
            let path = format!("{page}/{step}");
            let at = (&Method::POST, path.as_str());
            link_refuses(&c, &pool, at, (&jar, body), (404, None)).await;
        }
    }
}

/// TD-SEC-14: on the homeowner's own live page, the pick form's `quote` and `business` tampered
/// (a quote number that exists nowhere, another business's ID) and the code step's `quote`
/// tampered make no pick and change nothing; on a cancelled job the
/// lawful pick of quote 1 is refused too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_quote_pick_fields_and_state_forbidden(pool: PgPool) {
    let x = link_side(&pool, "+19285550177").await;
    let y = link_side(&pool, "+19285550178").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let token = quote_token(&pool, x.job).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let other = y.by.business;
    let cells = [
        ("pick", "&quote=99".to_owned(), 303),
        ("pick", format!("&quote=1&business={other}"), 303),
        ("code", "&quote=99&code=123456".to_owned(), 303),
    ];
    for (step, body, status) in &cells {
        let path = format!("/q/{token}/{step}");
        let at = (&Method::POST, path.as_str());
        link_refuses(&c, &pool, at, (&jar, body), (*status, None)).await;
    }
    let closed = quote_token(&pool, y.job).await;
    let mut db = pool.acquire().await.expect("db");
    let gone = (JobStatus::QuotesReady, JobStatus::Cancelled);
    let moved = move_to(&mut db, y.job, gone, now(), Actor::System).await;
    assert_eq!(moved.expect("cancelled"), Guarded::Applied(()));
    drop(db);
    let path = format!("/q/{closed}/pick");
    let at = (&Method::POST, path.as_str());
    link_refuses(&c, &pool, at, (&jar, "&quote=1"), (303, None)).await;
    let path = format!("/q/{token}/pick");
    let good = send(&c.app, (&Method::POST, &path), &jar, "&quote=1").await;
    assert_eq!(good.status, 200, "own pick reaches the code step");
}

/// The radio value of package `place` (from 0) named `name` at `cents`, as the card writes it.
fn package(place: usize, name: &str, cents: u64) -> String {
    let hex: String = name.bytes().map(|b| format!("{b:02x}")).collect();
    format!("&quote=1&tier={place}.{cents}.{hex}")
}

/// TD-SEC-14, PICK-053: on a packages quote (Basic $100, Plus $800), the pick form's `tier`
/// forged to a price never offered or a place never offered goes back to the card's choices
/// (a 303), sets no package cookie and changes nothing; the final Pick then, with no package
/// cookie to use, makes no pick and changes nothing either (without Verify keys it shows the
/// review under "Nothing was picked"; the keyed code path is T965's, D-6858). The real Basic
/// package reaching the review with its cookie is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_quote_pick_forged_package(pool: PgPool) {
    let x = link_side(&pool, "+19285550179").await;
    let sql = "UPDATE quotes.quote SET format = 'tiers', amount_cents = NULL, confirmed = true, \
               tier_names = ARRAY['Basic', 'Plus'], tier_cents = ARRAY[10000, 80000]::bigint[] \
               WHERE job_id = $1";
    sqlx::query(sql)
        .bind(x.job)
        .execute(&pool)
        .await
        .expect("packages");
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let token = quote_token(&pool, x.job).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let (path, card) = (
        format!("/q/{token}"),
        format!("/q/{token}?choose=1#quote-1"),
    );
    for forged in [package(0, "Basic", 8_000), package(5, "Basic", 10_000)] {
        let at = (&Method::POST, path.as_str());
        let reply = link_refuses(&c, &pool, at, (&jar, &forged), (303, None)).await;
        assert_eq!(reply.location.as_deref(), Some(card.as_str()), "{forged}");
        assert!(reply.jar.get("__Host-laftly-tier").is_none(), "{forged}");
        let fin = format!("/q/{token}/pick");
        let at = (&Method::POST, fin.as_str());
        let body = "&quote=1&share=yes";
        link_refuses(&c, &pool, at, (&jar, body), (200, None)).await;
    }
    let good = send(
        &c.app,
        (&Method::POST, &path),
        &jar,
        &package(0, "Basic", 10_000),
    )
    .await;
    assert_eq!(good.status, 200, "real package reaches the review");
    assert!(good.jar.get("__Host-laftly-tier").is_some(), "package kept");
}

/// TD-SEC-14: `/b/not-a-fit/{object}/{token}` with the actor's live link on another business's
/// job and on an unknown job, under her session and with no session, is refused and changes
/// nothing; the own card's reply is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_not_a_fit_foreign_unknown_and_anonymous(pool: PgPool) {
    let x = link_side(&pool, "+19285550190").await;
    let y = link_side(&pool, "+19285550191").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let ahead = now() + SignedDuration::from_hours(1);
    let token = action_token(&pool, &x, x.job, ahead).await;
    let reason = format!("&reason={}", laftly_portals::api::reasons()[0].0);
    let path = |job: Uuid| format!("/b/not-a-fit/{job}/{token}");
    let nobody = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let cells = [
        (&x.jar, y.job, DOOR),
        (&x.jar, Uuid::new_v4(), DOOR),
        (&nobody, y.job, (401, None)),
    ];
    for (jar, job, door) in cells {
        let at = (&Method::POST, path(job));
        link_refuses(&c, &pool, (at.0, &at.1), (jar, &reason), door).await;
    }
    let good = send(&c.app, (&Method::POST, &path(x.job)), &x.jar, &reason).await;
    assert_eq!(good.status, 200, "own card reached");
    let sql = "SELECT count(*) FROM ops.not_a_fit_answer WHERE business_id = $1 AND job_id = $2";
    let q = sqlx::query_scalar::<_, i64>(sql)
        .bind(x.by.business)
        .bind(x.job);
    assert_eq!(
        q.fetch_one(&pool).await.expect("answers"),
        1,
        "own answer stored"
    );
}

/// The session `jar` holds, by realm, if any.
async fn session_realm(pool: &PgPool, jar: &CookieJar) -> Option<Realm> {
    let mut db = pool.acquire().await.expect("db");
    let session = current_session(&mut db, jar, now())
        .await
        .expect("session read");
    session.map(|s| s.realm())
}

/// TD-SEC-14, SEC-033: a fresh emailed sign-in link signs its owner in and logs only the route
/// template; the same link again and an unknown one sign no one in and change nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_signin_used_and_unknown_token(pool: PgPool) {
    let x = link_side(&pool, "+19285550192").await;
    let to = SignInAddress {
        business: x.by.business,
        mailbox: x.mailbox,
    };
    let (app, jar, path) = sign_in_link(&pool, to).await;
    let c = counted_with(&pool, None, link_parts(), app);
    let capture = log_capture::start();
    let good = send(&c.app, (&Method::POST, &path), &jar, "").await;
    assert!(good.status < 400, "fresh sign-in control");
    assert_eq!(session_realm(&pool, &good.jar).await, Some(Realm::Business));
    let log = capture.all();
    drop(capture);
    let token = path.rsplit('/').next().expect("emailed token");
    assert!(log.contains("/b/sign-in/{token}"), "logged route control");
    assert!(!log.contains(token), "emailed token logged");
    for dead in [path.clone(), format!("/b/sign-in/{UNKNOWN_LINK}")] {
        let at = (&Method::POST, dead.as_str());
        let reply = link_refuses(&c, &pool, at, (&jar, ""), (200, Some("auth_failed"))).await;
        assert_eq!(
            session_realm(&pool, &reply.jar).await,
            None,
            "dead link signed in"
        );
    }
}

/// The photo route's production parts (T674) over `folder`, with unreachable fake vendors.
fn photo_parts(pool: &PgPool, folder: &std::path::Path) -> RouterParts {
    let mut pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("LAFTLY_PUBLIC_BASE_URL", "https://laftly.test"),
        ("LAFTLY_ID_SECRET", ID_SECRET),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", "http://127.0.0.1:1"),
        ("LAFTLY_TWILIO_BASE_URL", "http://127.0.0.1:1"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let key = |b: u8| format!("1:{}", STANDARD.encode([b; 32]));
    pairs.push(("VAULT_KEY".to_owned(), key(0x61)));
    pairs.push(("VAULT_INDEX_KEY".to_owned(), key(0x62)));
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let hooks = webhooks(&settings, pool.clone(), pairs).expect("hooks");
    assert!(hooks.is_some(), "photo route needs real hooks");
    let base = format!("file://{}", folder.display());
    let storage = laftly_adapters::api::LocalStorage::new(&base).expect("storage");
    let secret = SecretString::from(ID_SECRET);
    let photos =
        server::homeowner_portal::PhotoParts::new(&SecretString::from(key(0x61)), storage, secret);
    RouterParts::from((hooks, None, None, None)).with_photos(Some(photos.expect("photo parts")))
}

/// A scratch photo folder, removed when dropped.
struct PhotoFolder(std::path::PathBuf);

impl PhotoFolder {
    /// A new empty folder under the system's temporary directory.
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("t633-{}", Uuid::new_v4()));
        std::fs::create_dir(&path).expect("scratch directory");
        Self(path)
    }
}

impl Drop for PhotoFolder {
    /// Removes the folder and the fake photos in it.
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("could not remove fake photo fixture: {error}");
        }
    }
}

/// A homeowner signed in to her own request: her jar, job, job number and conversation.
async fn photo_homeowner(pool: &PgPool, phone: &str) -> (CookieJar, Uuid, i64, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, now(), false, Actor::System)
        .await
        .expect("job");
    drop(db);
    let (contact, conversation) = her_request_ids(pool, job, phone).await;
    let number = job_number(pool, job).await;
    let mut db = pool.acquire().await.expect("db");
    let who = (Realm::Homeowner, contact);
    let life = SignedDuration::from_hours(24);
    let jar = start_session(&mut db, CookieJar::new(), who, life, now()).await;
    (jar.expect("session"), job, number, conversation)
}

/// A real multipart photo `POST` to `path` by `jar`'s homeowner, with T674's field names.
fn photo_post(path: &str, jar: &CookieJar) -> Request<Body> {
    const BOUNDARY: &str = "fakeboundary633";
    let image = image::GrayImage::new(400, 320);
    let mut png = std::io::Cursor::new(Vec::new());
    let written =
        image::DynamicImage::ImageLuma8(image).write_to(&mut png, image::ImageFormat::Png);
    written.expect("fake photo");
    let csrf = csrf_token(jar).expect("session CSRF");
    let part =
        |name: &str| format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"");
    let head = format!(
        "{}\r\n\r\n{csrf}\r\n{}; filename=\"fake.png\"\r\n\r\n",
        part("csrf"),
        part("photo")
    );
    let mut body = head.into_bytes();
    body.extend(png.into_inner());
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").into_bytes());
    let mut sent = request((&Method::POST, path), jar, "");
    let kind = format!("multipart/form-data; boundary={BOUNDARY}");
    sent.headers_mut()
        .insert(header::CONTENT_TYPE, kind.parse().expect("type"));
    *sent.body_mut() = Body::from(body);
    sent
}

/// Records her card for `job` as shown, which ends her photo changes (the state gate).
async fn show_card(pool: &PgPool, job: Uuid, conversation: Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let question = format!("card.{}", job.simple());
    let shown = Answer {
        conversation,
        question: &question,
        options: Some(&[("shown.fake.1", "shown")]),
        words: "shown",
        reply: (Uuid::new_v4(), now()),
    };
    record_answer(&mut db, &shown).await.expect("card shown");
}

/// The photo IDs stored for `job`.
async fn photo_ids(pool: &PgPool, job: Uuid) -> Vec<Uuid> {
    let mut db = pool.acquire().await.expect("db");
    laftly_privacy::api::job_photos(&mut db, job)
        .await
        .expect("photos")
}

/// TD-SEC-14: `/h/requests/{job}/photos` under her session with another homeowner's and an
/// unknown job is refused on GET and POST, storing no photo; once her card is shown her own
/// upload is refused by state; an unknown `/photos/{token}` is refused; her own upload and its
/// live preview link are the positive controls.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_homeowner_photo_other_unknown_and_after_card(pool: PgPool) {
    let folder = PhotoFolder::new();
    let c = counted_with(&pool, None, photo_parts(&pool, &folder.0), Router::new());
    let (jar, job, number, conversation) = photo_homeowner(&pool, "+19285550193").await;
    let (_, other, other_number, _) = photo_homeowner(&pool, "+19285550194").await;
    let path = |n| format!("/h/requests/{n}/photos");
    let own = path(number);
    for bad in [path(other_number), path(9_999_999)] {
        link_refuses(&c, &pool, (&Method::GET, &bad), (&jar, ""), (404, None)).await;
        refuses_request(&c, &pool, photo_post(&bad, &jar), (404, None)).await;
    }
    assert!(
        photo_ids(&pool, other).await.is_empty(),
        "no photo on her job"
    );
    let good = send_request(&c.app, photo_post(&own, &jar)).await;
    assert_eq!(good.status, 200, "own upload control");
    let before = photo_ids(&pool, job).await;
    assert_eq!(before.len(), 1, "own photo stored");
    let from = good.text.find("/photos/").expect("preview link");
    let live = &good.text[from..from + "/photos/".len() + 64];
    let anonymous = CookieJar::new();
    let preview = send(&c.app, (&Method::GET, live), &anonymous, "").await;
    assert_eq!(preview.status, 200, "live photo link control");
    let unknown = format!("/photos/{UNKNOWN_LINK}");
    link_refuses(
        &c,
        &pool,
        (&Method::GET, &unknown),
        (&anonymous, ""),
        (404, None),
    )
    .await;
    show_card(&pool, job, conversation).await;
    refuses_request(&c, &pool, photo_post(&own, &jar), (409, None)).await;
    assert_eq!(
        photo_ids(&pool, job).await,
        before,
        "no photo after the card"
    );
}

/// A real delete request by `contact` (its received audit row) and its stored link (PRIV-031);
/// the link's path, its token computed from the stored salt as the email carries it.
async fn data_link(pool: &PgPool, contact: Uuid) -> String {
    let mut db = pool.acquire().await.expect("db");
    let entry = laftly_ops::api::AuditEntry {
        actor: Actor::Homeowner(contact),
        action: "portals.data_delete_requested",
        subject_kind: "privacy.contact",
        subject_id: contact,
        change: laftly_ops::api::Change::Action,
    };
    let id = laftly_ops::api::audit(&mut db, &entry)
        .await
        .expect("request");
    let salt = LinkSalt::generate().expect("salt");
    let sql = "INSERT INTO portals.data_request_link (request_id, salt, sent_at) \
               VALUES ($1, $2, now())";
    let q = sqlx::query(sql).bind(id).bind(salt.as_bytes().as_slice());
    q.execute(&mut *db).await.expect("link row");
    let object = Uuid::from_u128(u128::from(id.unsigned_abs()));
    let token = link_token(&id_secret(), LinkKind::Action, object, &salt);
    format!("/help/my-data/{object}/{}", token.as_str())
}

/// The data links used and the requests confirmed so far.
async fn data_acted(pool: &PgPool) -> (i64, i64) {
    let used = "SELECT count(*) FROM portals.data_request_link WHERE used_at IS NOT NULL";
    let confirmed =
        "SELECT count(*) FROM ops.audit_log WHERE action LIKE 'portals.data_%_confirmed'";
    let used = sqlx::query_scalar(used)
        .fetch_one(pool)
        .await
        .expect("used");
    (
        used,
        sqlx::query_scalar(confirmed)
            .fetch_one(pool)
            .await
            .expect("confirmed"),
    )
}

/// TD-SEC-14: `/help/my-data/{object}/{token}` with the live link's token on an unknown request,
/// an unknown token on the live request, a forged last character and a malformed path shows only
/// the generic ended page, and its `POST` uses no link and confirms nothing; the live link's own
/// confirm page is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_data_link_unknown_forged_and_malformed(pool: PgPool) {
    let folder = PhotoFolder::new();
    let c = counted_with(&pool, None, photo_parts(&pool, &folder.0), Router::new());
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, now(), false, Actor::System)
        .await
        .expect("job");
    drop(db);
    let (contact, _) = her_request_ids(&pool, job, "+19285550179").await;
    let live = data_link(&pool, contact).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let good = send(&c.app, (&Method::GET, &live), &jar, "").await;
    assert_eq!(good.status, 200, "live data link control");
    assert!(
        good.text.contains("method=\"post\""),
        "live link offers its confirm"
    );
    let (object, token) = live
        .trim_start_matches("/help/my-data/")
        .split_once('/')
        .expect("path");
    let last = if live.ends_with('0') { "1" } else { "0" };
    let cells = [
        format!("/help/my-data/{}/{token}", Uuid::from_u128(0x0633)),
        format!("/help/my-data/{object}/{UNKNOWN_LINK}"),
        format!("{}{last}", &live[..live.len() - 1]),
        "/help/my-data/not-a-request/NOT-A-TOKEN".to_owned(),
    ];
    for path in &cells {
        let page = link_refuses(&c, &pool, (&Method::GET, path), (&jar, ""), (200, None)).await;
        assert!(page.text.contains("<html"), "generic page control");
        assert!(
            !page.text.contains("method=\"post\""),
            "dead link offers no confirm"
        );
        link_refuses(&c, &pool, (&Method::POST, path), (&jar, ""), (404, None)).await;
    }
    assert_eq!(
        data_acted(&pool).await,
        (0, 0),
        "no link used, nothing confirmed"
    );
}

/// T965's Verify double (D-6858): counts the codes sent and passes only [`VERIFY_CODE`].
#[derive(Clone, Default)]
struct FakeVerify(Arc<AtomicUsize>);

/// The one code [`FakeVerify`] passes (fake).
const VERIFY_CODE: &str = "246810";

impl VerifyAdapter for FakeVerify {
    /// Send code for this fixture.
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok("VEfake965".to_owned())
    }

    /// Check code for this fixture.
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        Ok(code == VERIFY_CODE)
    }
}

/// The quote page and the pick flow with the page pick's keys over `verify` (T246), beside the
/// counted Stripe, so a real pick is made through `/q/{token}/pick` and `/q/{token}/code`.
fn keyed_pick(pool: &PgPool, verify: &FakeVerify) -> Counted {
    let terms = laftly_core::api::homeowner_terms();
    let secret = SecretString::from(ID_SECRET);
    let keys = PickCodeKeys::new(
        verify.clone(),
        vault(),
        secret,
        (terms.0.to_owned(), terms.1),
    );
    let clock: Arc<dyn laftly_core::api::Clock> = Arc::new(SystemClock);
    let app = pick_flow_routes(pool.clone(), Arc::clone(&clock), Some(keys))
        .merge(quote_page_routes(pool.clone(), clock));
    let hooks = hooks(pool, FakeStripe::default());
    Counted { app, hooks }
}

/// "Finish my pick" on quote 1 with the passing code, a call as the contact choice and `extra`.
fn finish_body(extra: &str) -> String {
    format!("&quote=1&code={VERIFY_CODE}&reach=call&send=pick{extra}")
}

/// The picks stored for `job`: business and quote number.
async fn picks_of(pool: &PgPool, job: Uuid) -> Vec<(Uuid, i32)> {
    let sql = "SELECT business_id, quote_number FROM picks.pick WHERE job_id = $1";
    let rows = sqlx::query_as(sql).bind(job).fetch_all(pool).await;
    rows.expect("picks")
}

/// A job opened by her text from `phone` (fake), in Quotes ready with `business`'s confirmed
/// $190 firm quote as quote 1, as the page pick finds its homeowner (T246); the job.
async fn keyed_job(pool: &PgPool, phone: &str, business: Uuid) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let words = "my kitchen sink is leaking";
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(phone.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let contact = store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact");
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound,
        received_at: now(),
    };
    let secret = SecretString::from(ID_SECRET);
    let handled = receive_text(&mut db, &secret, &text, IntakeSettings::default()).await;
    let conversation = handled.expect("request").conversation.expect("open");
    let start = JobStart {
        conversation,
        words,
        emergency: false,
        trade: "plumbing",
        at: now(),
    };
    let Ok(Opened::Created(job)) = begin_job(&mut db, &start).await else {
        panic!("a new job")
    };
    keyed_quote(&mut db, job, business).await;
    job
}

/// Walks `job` to Quotes ready with `business`'s confirmed firm quote (fake wording).
async fn keyed_quote(db: &mut PgConnection, job: Uuid, business: Uuid) {
    laftly_catalog::api::load_embedded(&mut *db)
        .await
        .expect("catalog");
    let types = ["leak repair".to_owned()];
    let facts = record_job_facts(&mut *db, job, "plumbing_repair", &types).await;
    facts.expect("facts");
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(&mut *db, job, step, now(), Actor::System).await;
        assert_eq!(moved.expect("move"), Guarded::Applied(()));
    }
    let sql = "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, \
               confirm_on_site, notes, original, ai_read, confirmed, received_at) \
               VALUES ($1, $2, 'firm', 19000, false, '', 'Sample wording', false, true, now())";
    let q = sqlx::query(sql).bind(job).bind(business);
    q.execute(&mut *db).await.expect("quote");
}

/// TD-SEC-14, SEC-033 (D-4258, D-6858): with the Verify double keyed in, the final Pick's
/// `quote` (one that exists nowhere), `business` (another business's ID) and an unknown money
/// field send no code; after her lawful Pick sent one, "Finish my pick" with the passing code
/// and a tampered `quote`, `business` or money field makes no pick and changes nothing, and on
/// a cancelled job her pick is refused too. The real pick of quote 1 is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_keyed_pick_tampered_fields(pool: PgPool) {
    let (mine, other) = (business_owner(&pool).await.0, business_owner(&pool).await.0);
    let job = keyed_job(&pool, "+19285550161", mine).await;
    let verify = FakeVerify::default();
    let c = keyed_pick(&pool, &verify);
    let token = quote_token(&pool, job).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let (pick, code) = (format!("/q/{token}/pick"), format!("/q/{token}/code"));
    let picks = [
        ("&quote=99&share=yes".to_owned(), 303),
        (format!("&quote=1&share=yes&business={other}"), 303),
        ("&quote=1&share=yes&fee=1".to_owned(), 422),
    ];
    for (body, status) in &picks {
        let at = (&Method::POST, pick.as_str());
        link_refuses(&c, &pool, at, (&jar, body), (*status, None)).await;
    }
    assert_eq!(
        verify.0.load(Ordering::SeqCst),
        0,
        "a tampered pick sent a code"
    );
    let sent = send(&c.app, (&Method::POST, &pick), &jar, "&quote=1&share=yes").await;
    assert_eq!(sent.status, 200, "lawful pick reaches the code step");
    assert_eq!(verify.0.load(Ordering::SeqCst), 1, "her code sent");
    let finishes = [
        (finish_body("").replace("quote=1", "quote=99"), 303),
        (finish_body(&format!("&business={other}")), 303),
        (finish_body("&amount_cents=100"), 422),
    ];
    for (body, status) in &finishes {
        let at = (&Method::POST, code.as_str());
        link_refuses(&c, &pool, at, (&jar, body), (*status, None)).await;
    }
    keyed_pick_cancelled(&pool, &c, other, &jar).await;
    assert_eq!(
        verify.0.load(Ordering::SeqCst),
        1,
        "a refused finish or cancelled-job cell sent a code"
    );
    let good = send(&c.app, (&Method::POST, &code), &jar, &finish_body("")).await;
    assert_eq!(good.status, 200, "real pick control");
    assert_eq!(
        picks_of(&pool, job).await,
        vec![(mine, 1)],
        "own pick stored"
    );
}

/// TD-SEC-14, PICK-053 (D-4258, D-6858): keyed in, on a packages quote (Basic $100, Plus $800)
/// her final Pick with a forged `tier` (a price or a place never offered) goes back to the card,
/// "Finish my pick" with the passing code refuses the `tier` field as input (a 422) and, with no
/// package cookie, makes no pick: none of them changes anything; the real Basic
/// package, kept by its cookie, picked with the code, is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_keyed_pick_forged_package(pool: PgPool) {
    let business = business_owner(&pool).await.0;
    let job = keyed_job(&pool, "+19285550163", business).await;
    let sql = "UPDATE quotes.quote SET format = 'tiers', amount_cents = NULL, \
               tier_names = ARRAY['Basic', 'Plus'], tier_cents = ARRAY[10000, 80000]::bigint[] \
               WHERE job_id = $1";
    let q = sqlx::query(sql).bind(job);
    q.execute(&pool).await.expect("packages");
    let verify = FakeVerify::default();
    let c = keyed_pick(&pool, &verify);
    let token = quote_token(&pool, job).await;
    let mut jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let (pick, code) = (format!("/q/{token}/pick"), format!("/q/{token}/code"));
    for forged in [package(0, "Basic", 8_000), package(5, "Basic", 10_000)] {
        let body = format!("{forged}&share=yes");
        let at = (&Method::POST, pick.as_str());
        link_refuses(&c, &pool, at, (&jar, &body), (303, None)).await;
        let body = finish_body(&forged.replace("&quote=1", ""));
        let at = (&Method::POST, code.as_str());
        link_refuses(&c, &pool, at, (&jar, &body), (422, None)).await;
    }
    let at = (&Method::POST, code.as_str());
    link_refuses(&c, &pool, at, (&jar, &finish_body("")), (303, None)).await;
    assert!(
        picks_of(&pool, job).await.is_empty(),
        "a forged package made a pick"
    );
    let review = (&Method::POST, format!("/q/{token}"));
    let chosen = send(
        &c.app,
        (review.0, &review.1),
        &jar,
        &package(0, "Basic", 10_000),
    )
    .await;
    for kept in chosen.jar.iter() {
        jar = jar.add(kept.clone());
    }
    let sent = send(&c.app, (&Method::POST, &pick), &jar, "&quote=1&share=yes").await;
    assert_eq!(
        (sent.status, verify.0.load(Ordering::SeqCst)),
        (200, 1),
        "real package"
    );
    let good = send(&c.app, (&Method::POST, &code), &jar, &finish_body("")).await;
    assert_eq!(good.status, 200, "real package pick control");
    assert_eq!(
        picks_of(&pool, job).await,
        vec![(business, 1)],
        "package pick stored"
    );
}

/// The state-forbidden cell: on another homeowner's job with `business`'s quote, cancelled, the
/// lawful Pick and "Finish my pick" with the passing code make no pick and change nothing.
async fn keyed_pick_cancelled(pool: &PgPool, c: &Counted, business: Uuid, jar: &CookieJar) {
    let job = keyed_job(pool, "+19285550162", business).await;
    let closed = quote_token(pool, job).await;
    let mut db = pool.acquire().await.expect("db");
    let gone = (JobStatus::QuotesReady, JobStatus::Cancelled);
    let moved = move_to(&mut db, job, gone, now(), Actor::System).await;
    assert_eq!(moved.expect("cancelled"), Guarded::Applied(()));
    drop(db);
    for (step, body) in [
        ("pick", "&quote=1&share=yes".to_owned()),
        ("code", finish_body("")),
    ] {
        let path = format!("/q/{closed}/{step}");
        let at = (&Method::POST, path.as_str());
        link_refuses(c, pool, at, (jar, &body), (303, None)).await;
    }
    assert!(
        picks_of(pool, job).await.is_empty(),
        "no pick on a cancelled job"
    );
}

/// The non-Quote action kinds (D-6858), each with the object its link names: the pick for
/// Confirm, Hold and Ask about a charge, the business for the rest.
const OTHER_KINDS: [ActionKind; 9] = [
    ActionKind::Confirm,
    ActionKind::Hold,
    ActionKind::AskCharge,
    ActionKind::Away,
    ActionKind::Pause,
    ActionKind::Resume,
    ActionKind::Busy,
    ActionKind::LinkPhone,
    ActionKind::Approve,
];

/// `side`'s pick of its quote, made on the page, and the object a `kind` link of `side` names.
async fn kind_object(pool: &PgPool, side: &LinkSide, kind: ActionKind) -> Uuid {
    if !matches!(
        kind,
        ActionKind::Confirm | ActionKind::Hold | ActionKind::AskCharge
    ) {
        return side.by.business;
    }
    let sql = "SELECT id FROM picks.pick WHERE job_id = $1";
    let found: Option<Uuid> = sqlx::query_scalar(sql)
        .bind(side.job)
        .fetch_optional(pool)
        .await
        .expect("pick");
    if let Some(pick) = found {
        return pick;
    }
    let mut tx = pool.begin().await.expect("tx");
    let made = page_pick(&mut tx, (side.job, false), 1, Actor::System, now()).await;
    tx.commit().await.expect("commit");
    let PagePick::Picked(pick) = made.expect("pick") else {
        panic!("no pick")
    };
    pick
}

/// A `kind` link of `side`'s owner on `object`, working until `ends`; its raw token.
async fn kind_token(
    pool: &PgPool,
    side: &LinkSide,
    (kind, object): (ActionKind, Uuid),
    ends: Timestamp,
) -> String {
    let mut db = pool.acquire().await.expect("db");
    let target = ActionTarget {
        kind,
        object,
        member: side.by.member,
        business: side.by.business,
    };
    let hold = HoldAsk {
        by: Roles::new(true, true).expect("roles"),
        emergency: false,
        held: false,
        away_delayed: false,
    };
    let span = (ends - SignedDuration::from_hours(2), ends);
    let link = mint_action_link(&mut db, target, Some(hold), span).await;
    let link = link.expect("minted");
    link.expose_secret()
        .rsplit('/')
        .next()
        .expect("token")
        .to_owned()
}

/// Whether the `kind` link `token` on `object` is still unused and unexpired.
async fn kind_open(pool: &PgPool, (kind, object): (ActionKind, Uuid), token: &str) -> bool {
    let mut db = pool.acquire().await.expect("db");
    open_action_link(&mut db, (kind, object), token, now())
        .await
        .is_ok()
}

/// Records `side`'s owner as having passed a step-up code in her session now (SEC-038), so the
/// Approve and Link this phone `POST`s read their tokens.
async fn stepped_up(pool: &PgPool, side: &LinkSide) {
    let mut db = pool.acquire().await.expect("db");
    let who = business_principal(&mut db, &side.jar, now()).await;
    let session = who.expect("read").expect("signed in").session();
    let step = record_session_step_up(&mut db, side.by, session, now()).await;
    step.expect("step-up");
}

/// The `POST` body a `kind` link's page sends.
fn kind_body(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Away => "&hours=2",
        ActionKind::Busy => "&days=3",
        _ => "",
    }
}

/// TD-SEC-14, SEC-033 (D-6858): for every non-Quote kind on `/b/a/{kind}/{object}/{token}`,
/// the owner signed in, another business's token on her own object, her own token on the other
/// business's object, an unknown and an expired token are refused on GET and POST, change
/// nothing and use no link; her own live link's page is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_other_kinds_foreign_unknown_and_expired(pool: PgPool) {
    let x = link_side(&pool, "+19285550164").await;
    let y = link_side(&pool, "+19285550165").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    stepped_up(&pool, &x).await;
    let (ahead, ago) = (
        now() + SignedDuration::from_hours(1),
        now() - SignedDuration::from_hours(1),
    );
    for kind in OTHER_KINDS {
        let (mine, theirs) = (
            kind_object(&pool, &x, kind).await,
            kind_object(&pool, &y, kind).await,
        );
        let own = kind_token(&pool, &x, (kind, mine), ahead).await;
        let foreign = kind_token(&pool, &y, (kind, theirs), ahead).await;
        let expired = kind_token(&pool, &x, (kind, mine), ago).await;
        let slug = kind.slug();
        let cells = [
            (mine, foreign.as_str()),
            (theirs, own.as_str()),
            (mine, UNKNOWN_LINK),
            (mine, expired.as_str()),
        ];
        for method in [Method::GET, Method::POST] {
            for (object, token) in cells {
                let path = format!("/b/a/{slug}/{object}/{token}");
                let at = (&method, path.as_str());
                link_refuses(&c, &pool, at, (&x.jar, kind_body(kind)), (404, None)).await;
            }
        }
        let path = format!("/b/a/{slug}/{mine}/{own}");
        let good = send(&c.app, (&Method::GET, &path), &x.jar, "").await;
        assert_eq!(good.status, 200, "{slug}: own link opens");
        assert!(
            kind_open(&pool, (kind, mine), &own).await,
            "{slug}: own link kept"
        );
        assert!(
            kind_open(&pool, (kind, theirs), &foreign).await,
            "{slug}: their link kept"
        );
    }
}

/// A refused `POST` of `side`'s own live `kind` link on `object` with `body`, answering `status`
/// with no event: it changes nothing and leaves the link unused, but for Confirm, whose `POST`
/// uses its link to send her to the Confirm page (a 303), where the pick's state is judged.
async fn kind_refused(
    (c, pool): (&Counted, &PgPool),
    side: &LinkSide,
    (kind, object, token): (ActionKind, Uuid, &str),
    (body, status): (&str, u16),
) {
    let path = format!("/b/a/{}/{object}/{token}", kind.slug());
    let at = (&Method::POST, path.as_str());
    link_refuses(c, pool, at, (&side.jar, body), (status, None)).await;
    let kept = kind_open(pool, (kind, object), token).await;
    assert!(kept || kind == ActionKind::Confirm, "{path}: link used");
}

/// TD-SEC-14 (D-6858): her own live link of each non-Quote kind on an object whose state forbids
/// the step (her pick's job cancelled; Resume while not paused, Pause while paused; Away and Busy
/// beyond their limits; no phone waiting to link or approve) is refused, changes nothing and
/// stays unused; her own Pause is the positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_other_kinds_state_forbidden(pool: PgPool) {
    let x = link_side(&pool, "+19285550166").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    stepped_up(&pool, &x).await;
    let ahead = now() + SignedDuration::from_hours(1);
    let mut links = Vec::new();
    for kind in OTHER_KINDS {
        let object = kind_object(&pool, &x, kind).await;
        links.push((
            kind,
            object,
            kind_token(&pool, &x, (kind, object), ahead).await,
        ));
    }
    let mut db = pool.acquire().await.expect("db");
    let gone = (JobStatus::AwaitingConfirm, JobStatus::Cancelled);
    let moved = move_to(&mut db, x.job, gone, now(), Actor::System).await;
    assert_eq!(moved.expect("cancelled"), Guarded::Applied(()));
    drop(db);
    let refused = [
        ("", 303),
        ("", 409),
        ("", 404),
        ("&hours=9999", 422),
        // Pause: its control and its refusal while paused follow the loop.
        ("", 409),
        ("", 409),
        ("&days=999", 422),
        ("", 409),
        ("", 404),
    ];
    for ((kind, object, token), cell) in links.iter().zip(refused) {
        if *kind == ActionKind::Pause {
            continue;
        }
        kind_refused((&c, &pool), &x, (*kind, *object, token), cell).await;
    }
    let (pause, business) = (ActionKind::Pause, x.by.business);
    let own = kind_token(&pool, &x, (pause, business), ahead).await;
    let path = format!("/b/a/pause/{business}/{own}");
    let good = send(&c.app, (&Method::POST, &path), &x.jar, "").await;
    assert_eq!(good.status, 200, "own Pause control");
    let again = kind_token(&pool, &x, (pause, business), ahead).await;
    kind_refused((&c, &pool), &x, (pause, business, &again), ("", 409)).await;
}

/// `jar`'s homeowner uploads a fake photo to her request `number`; the live `/photos/{token}`
/// path its preview shows.
async fn uploaded(c: &Counted, jar: &CookieJar, number: i64) -> String {
    let path = format!("/h/requests/{number}/photos");
    let reply = send_request(&c.app, photo_post(&path, jar)).await;
    assert_eq!(reply.status, 200, "upload control");
    let from = reply.text.find("/photos/").expect("preview link");
    reply.text[from..from + "/photos/".len() + 64].to_owned()
}

/// The `privacy.photo_opened` audit rows so far (PRIV-028).
async fn photos_opened(pool: &PgPool) -> i64 {
    let sql = "SELECT count(*) FROM ops.audit_log WHERE action = 'privacy.photo_opened'";
    let count = sqlx::query_scalar(sql).fetch_one(pool).await;
    count.expect("opened")
}

/// TD-SEC-14, PRIV-028 (D-6858): `/photos/{token}` is a bearer link with no session, so another
/// person's photo is reached only by its own live token: under her session an expired token of
/// her own photo, the other homeowner's photo ID in the token's place and the other's live token
/// with a forged last character are the bare 404, open nothing and change nothing; both live
/// links are the positive controls.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_photo_link_expired_and_another_persons(pool: PgPool) {
    let folder = PhotoFolder::new();
    let c = counted_with(&pool, None, photo_parts(&pool, &folder.0), Router::new());
    let (jar, job, number, _) = photo_homeowner(&pool, "+19285550167").await;
    let (theirs, other, other_number, _) = photo_homeowner(&pool, "+19285550168").await;
    let (own, live) = (
        uploaded(&c, &jar, number).await,
        uploaded(&c, &theirs, other_number).await,
    );
    let mut db = pool.acquire().await.expect("db");
    let mine = photo_ids(&pool, job).await[0];
    let ago = now() - SignedDuration::from_hours(24);
    let expired = laftly_privacy::api::issue_link(&mut db, &id_secret(), mine, ago).await;
    drop(db);
    let last = if live.ends_with('0') { "1" } else { "0" };
    let cells = [
        laftly_privacy::api::photo_path(&expired.expect("expired link")),
        format!("/photos/{}", photo_ids(&pool, other).await[0]),
        format!("{}{last}", &live[..live.len() - 1]),
    ];
    let opened = photos_opened(&pool).await;
    for path in &cells {
        link_refuses(&c, &pool, (&Method::GET, path), (&jar, ""), (404, None)).await;
    }
    assert_eq!(
        photos_opened(&pool).await,
        opened,
        "a refused link opened a photo"
    );
    for path in [own, live] {
        let reply = send(&c.app, (&Method::GET, &path), &CookieJar::new(), "").await;
        assert_eq!(reply.status, 200, "live photo link control");
    }
    assert_eq!(photos_opened(&pool).await, opened + 2, "controls opened");
}

/// SEC-033 (D-453, D-6858): the log lines of every thread, detached tasks and spawned threads
/// included (`log_capture::start_all_threads`), while a request is served through `build_router`
/// (its request-log writer is a detached task) hold no link token: a positive control logged from
/// a blocking-pool task and from a spawned thread is found first, and a line carrying both this
/// test's own `x-request-id` and the `/photos/{token}` route template, then neither the live photo
/// token nor an unknown one this test made up appears. Only this test's unique values are matched,
/// so other tests' lines in the capture cannot change the result.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sec_033_detached_task_and_thread_logs_hold_no_token(pool: PgPool) {
    let folder = PhotoFolder::new();
    let c = counted_with(&pool, None, photo_parts(&pool, &folder.0), Router::new());
    let (jar, _, number, _) = photo_homeowner(&pool, "+19285550169").await;
    let capture = log_capture::start_all_threads();
    let live = uploaded(&c, &jar, number).await;
    let made_up = format!(
        "/photos/{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    );
    let marked = Uuid::new_v4().hyphenated().to_string();
    for path in [&live, &made_up] {
        let mut sent = request((&Method::GET, path), &CookieJar::new(), "");
        let id = header::HeaderValue::from_str(&marked).expect("request id");
        sent.headers_mut().insert("x-request-id", id);
        send_request(&c.app, sent).await;
    }
    let control = format!("t965-control-{}", Uuid::new_v4().simple());
    let (task, thread) = (control.clone(), control.clone());
    let detached = tokio::task::spawn_blocking(move || tracing::warn!(sentinel = %task, "control"));
    detached.await.expect("detached task");
    let spawned = std::thread::spawn(move || tracing::warn!(sentinel = %thread, "control"));
    spawned.join().expect("spawned thread");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let log = capture.all();
    drop(capture);
    assert_eq!(
        log.matches(&control).count(),
        2,
        "positive control: both found"
    );
    let served = log
        .lines()
        .any(|line| line.contains(&marked) && line.contains("/photos/{token}"));
    assert!(served, "positive control: own request logged");
    for path in [&live, &made_up] {
        let token = path.trim_start_matches("/photos/");
        assert!(!log.contains(token), "a link token reached a log line");
    }
}

/// T598 (D-6871): the rows the three link routes write beside [`extended_snapshot`]'s: feedback,
/// the status history, and her update channel and update address with its confirm mark.
async fn link_rows(pool: &PgPool) -> String {
    let rows = sqlx::query_scalar(
        r#"SELECT jsonb_build_array(
        (SELECT jsonb_agg(to_jsonb(f) ORDER BY to_jsonb(f)::text) FROM jobs.feedback f),
        (SELECT count(*) FROM jobs.status_history),
        (SELECT jsonb_agg(to_jsonb(u) ORDER BY to_jsonb(u)::text) FROM messaging.update_channel u),
        (SELECT jsonb_agg(to_jsonb(e) ORDER BY to_jsonb(e)::text) FROM privacy.update_email e)
    )::text"#,
    )
    .fetch_one(pool)
    .await;
    rows.expect("link route rows")
}

/// [`link_refuses`] that also holds every row the three link routes write ([`link_rows`]).
async fn route_refuses(
    c: &Counted,
    pool: &PgPool,
    at: (&Method, &str),
    sent: (&CookieJar, &str),
    door: Door,
) -> Reply {
    let before = link_rows(pool).await;
    let reply = link_refuses(c, pool, at, sent, door).await;
    assert!(
        link_rows(pool).await == before,
        "link rows changed: {}",
        at.1
    );
    reply
}

/// The arrows from Intake to Done (JOB-002); its first six end in Connected.
const TO_DONE: [JobStatus; 7] = [
    JobStatus::Intake,
    JobStatus::Open,
    JobStatus::QuotesReady,
    JobStatus::AwaitingConfirm,
    JobStatus::PaymentPending,
    JobStatus::Connected,
    JobStatus::Done,
];

/// A job the system walks along `path`, one minute a step from `start`; the job and its
/// quote-page token, which the check-in and feedback links carry too (JOB-017, TXT-034).
async fn walked(pool: &PgPool, path: &[JobStatus], start: Timestamp) -> (Uuid, String) {
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, start, false, Actor::System).await;
    let job = job.expect("job");
    for (minute, pair) in (1..).zip(path.windows(2)) {
        let at = start + SignedDuration::from_mins(minute);
        let moved = move_to(&mut db, job, (pair[0], pair[1]), at, Actor::System).await;
        assert_eq!(moved.expect("move"), Guarded::Applied(()));
    }
    drop(db);
    (job, quote_token(pool, job).await)
}

/// A job closed 40 days ago, past the token's 30 days (PICK-011); its live token.
async fn expired_link(pool: &PgPool) -> String {
    let ago = now() - SignedDuration::from_hours(24 * 40);
    walked(pool, &TO_DONE, ago).await.1
}

/// The token cells no link route may open for `side`'s homeowner: another person's (`side`'s
/// business's live action link), an unknown, a malformed, a used (`old`, replaced by a re-issue)
/// and an expired token.
async fn dead_tokens(pool: &PgPool, side: &LinkSide, old: &str) -> [String; 5] {
    let ahead = now() + SignedDuration::from_hours(1);
    [
        action_token(pool, side, side.job, ahead).await,
        UNKNOWN_LINK.to_owned(),
        "not-a-token".to_owned(),
        old.to_owned(),
        expired_link(pool).await,
    ]
}

/// Whether `job` is Done now, the one status taking feedback (JOB-017).
async fn is_done(pool: &PgPool, job: Uuid) -> bool {
    let mut db = pool.acquire().await.expect("db");
    let row = laftly_jobs::api::current(&mut db, job).await;
    row.expect("job").status.takes_feedback()
}

/// TD-SEC-14, SEC-026 (D-6871): `/c/{token}/{answer}` with another person's token, an unknown, a
/// malformed, a used (re-issued) and an expired token, and an unknown answer code on the live
/// link, is the Link door's bare 404 with no event on GET and POST, changing nothing; after the
/// lawful answer (the positive control, which records Done once) a second answer on the used
/// link shows the closed line and records nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_check_in_link_foreign_unknown_used_and_expired(pool: PgPool) {
    let x = link_side(&pool, "+19285550191").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let (job, old) = walked(&pool, &TO_DONE[..6], now()).await;
    let good = send(
        &c.app,
        (&Method::GET, &format!("/c/{old}/3-done")),
        &jar,
        "",
    )
    .await;
    assert_eq!(good.status, 200, "check-in link opens");
    let token = quote_token(&pool, job).await;
    let mut cells = dead_tokens(&pool, &x, &old)
        .await
        .map(|t| format!("/c/{t}/3-done"));
    cells[2] = format!("/c/{token}/3-problem");
    let malformed = "/c/not-a-token/3-done".to_owned();
    for method in [Method::GET, Method::POST] {
        for path in cells.iter().chain([&malformed]) {
            route_refuses(&c, &pool, (&method, path), (&jar, ""), (404, None)).await;
        }
    }
    let path = format!("/c/{token}/3-done");
    let sent = send(&c.app, (&Method::POST, &path), &jar, "").await;
    assert!(
        sent.status == 200 && sent.text.contains("Thanks."),
        "answer control"
    );
    assert!(is_done(&pool, job).await, "answer recorded Done");
    let again = format!("/c/{token}/14-no");
    let used = route_refuses(&c, &pool, (&Method::POST, &again), (&jar, ""), (200, None)).await;
    assert!(
        used.text.contains("nothing to send"),
        "used link shows the closed line"
    );
}

/// TD-SEC-14, JOB-017 (D-6871): `/f/{token}` with another person's token, an unknown, a malformed,
/// a used (re-issued) and an expired token, and the live token of a job not Done, is the bare 404
/// with no event on GET and POST, storing nothing; an empty send is a 422 with no event; after the
/// lawful send (the positive control) a second send on the used page stores nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_feedback_link_foreign_unknown_used_and_expired(pool: PgPool) {
    let x = link_side(&pool, "+19285550192").await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let (job, old) = walked(&pool, &TO_DONE, now()).await;
    let good = send(&c.app, (&Method::GET, &format!("/f/{old}")), &jar, "").await;
    assert_eq!(good.status, 200, "feedback link opens");
    let token = quote_token(&pool, job).await;
    let connected = walked(&pool, &TO_DONE[..6], now()).await.1;
    let dead = dead_tokens(&pool, &x, &old).await;
    let body = "&body=Fake+words+about+the+work.";
    for method in [Method::GET, Method::POST] {
        for t in dead.iter().chain([&connected]) {
            let path = format!("/f/{t}");
            route_refuses(&c, &pool, (&method, &path), (&jar, body), (404, None)).await;
        }
    }
    let path = format!("/f/{token}");
    route_refuses(
        &c,
        &pool,
        (&Method::POST, &path),
        (&jar, "&body="),
        (422, None),
    )
    .await;
    let sent = send(&c.app, (&Method::POST, &path), &jar, body).await;
    assert_eq!(sent.status, 200, "feedback control");
    let stored = link_rows(&pool).await;
    assert!(
        stored.contains("Fake words about the work."),
        "feedback stored"
    );
    let again = "&body=Different+fake+words.&share=yes";
    route_refuses(
        &c,
        &pool,
        (&Method::POST, &path),
        (&jar, again),
        (200, None),
    )
    .await;
}

/// The confirm token of the update address stored last (`fake`, named in a failure), as the
/// first update email's link carries it (D-5340).
async fn confirm_of(pool: &PgPool, fake: &str) -> String {
    let mut db = pool.acquire().await.expect("db");
    let sql = "SELECT contact_id FROM privacy.update_email ORDER BY stored_at DESC LIMIT 1";
    let contact: Uuid = sqlx::query_scalar(sql)
        .fetch_one(&mut *db)
        .await
        .expect(fake);
    let status = laftly_privacy::api::update_status(&mut db, contact).await;
    let status = status.expect("status").expect("her address");
    let token = link_token(&id_secret(), LinkKind::Action, status.row, &status.salt);
    token.as_str().to_owned()
}

/// Her update address stored through the served choice on `token`'s page; its confirm token.
async fn chose_email(c: &Counted, pool: &PgPool, token: &str, fake: &str) -> String {
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let path = format!("/q/{token}/updates");
    let body = format!("&choice=email&email={fake}");
    let sent = send(&c.app, (&Method::POST, &path), &jar, &body).await;
    assert_eq!(sent.status, 200, "update choice control");
    confirm_of(pool, fake).await
}

/// TD-SEC-14, TXT-018 (D-6871): `/q/{token}/updates` and its `/confirm` with another person's
/// token, an unknown, a malformed, a used (re-issued) and an expired token are the bare 404 with no
/// event, changing no channel or address; an unknown field is a 422 with no event; on her own page
/// another person's confirm token and her own used one confirm nothing. Her stored choice and her
/// own first confirm are the positive controls.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_14_update_links_foreign_unknown_used_and_expired(pool: PgPool) {
    let x = link_side(&pool, "+19285550193").await;
    let her = keyed_job(&pool, "+19285550194", x.by.business).await;
    let other = keyed_job(&pool, "+19285550195", x.by.business).await;
    let c = counted_with(&pool, None, link_parts(), Router::new());
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let old = quote_token(&pool, her).await;
    let token = quote_token(&pool, her).await;
    let mine = chose_email(&c, &pool, &token, "fake-x598@example.com").await;
    let other = quote_token(&pool, other).await;
    let theirs = chose_email(&c, &pool, &other, "fake-y598@example.com").await;
    let dead = dead_tokens(&pool, &x, &old).await;
    for t in &dead {
        for (step, body) in [
            ("updates", "&choice=text"),
            ("updates/confirm", "&confirm="),
        ] {
            let (path, body) = (format!("/q/{t}/{step}"), format!("{body}{mine}"));
            let at = (&Method::POST, path.as_str());
            route_refuses(&c, &pool, at, (&jar, &body), (404, None)).await;
        }
    }
    let confirm = format!("/q/{token}/updates/confirm");
    let post = |body: String| {
        let (c, pool, jar, confirm) = (&c, &pool, &jar, &confirm);
        async move {
            let at = (&Method::POST, confirm.as_str());
            route_refuses(c, pool, at, (jar, &body), (200, None)).await;
        }
    };
    let at = (&Method::POST, confirm.as_str());
    let fee = format!("&confirm={mine}&fee=1");
    route_refuses(&c, &pool, at, (&jar, &fee), (422, None)).await;
    post(format!("&confirm={theirs}")).await;
    let own = format!("&confirm={mine}");
    let before = link_rows(&pool).await;
    let good = send(&c.app, at, &jar, &own).await;
    assert_eq!(good.status, 200, "confirm control");
    assert!(link_rows(&pool).await != before, "own confirm recorded");
    post(own).await;
}

/// One answer kept for the SEC-033 scan: the path asked (or `log`) and its body and `Location`.
type Page = (String, String);

/// SEC-033 (D-6891): every copy of `sentinel` in `pages` outside its one authorized place.
/// `allowed` pairs the link prefix a token sits after (`/q/`) with the link path of the one page
/// it may appear on (`/q/<token>` and its own steps); a copy on any other page, in a log, not
/// right after its prefix (page text), or after a prefix that follows a `?`, `=` or `&` earlier in
/// the same URL (`/q/T?next=/q/T`, see [`in_path`]) is a leak. `None` allows no copy at all.
fn leak(sentinel: &str, allowed: Option<(&str, &str)>, pages: &[Page]) -> Vec<String> {
    let every = |text: &str| copies(sentinel, text);
    shown(sentinel, &leak_at(every, allowed, pages), pages)
}

/// Every offset of `sentinel` in `text` (non-overlapping, as `str::match_indices`).
fn copies(sentinel: &str, text: &str) -> Vec<usize> {
    text.match_indices(sentinel).map(|(at, _)| at).collect()
}

/// SEC-033: [`leak`]'s rule over the copies `hits` finds in each page's text; each leak as its
/// page's index in `pages` and its byte offset.
fn leak_at(
    hits: impl Fn(&str) -> Vec<usize>,
    allowed: Option<(&str, &str)>,
    pages: &[Page],
) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (page, (path, text)) in pages.iter().enumerate() {
        for at in hits(text) {
            let lawful = allowed
                .is_some_and(|(prefix, own)| path.starts_with(own) && in_path(text, at, prefix));
            if !lawful {
                found.push((page, at));
            }
        }
    }
    found
}

/// SEC-033: each leak as `path@offset`, the sentinel in the path shown as `<sentinel>`.
fn shown(sentinel: &str, found: &[(usize, usize)], pages: &[Page]) -> Vec<String> {
    let path = |page: usize| pages[page].0.replace(sentinel, "<sentinel>");
    found
        .iter()
        .map(|&(page, at)| format!("{}@{at}", path(page)))
        .collect()
}

/// SEC-033 (D-7447): a leak assertion's failure message: the sentinel's safe `label` and, per
/// leak of `value`, about 40 bytes of text on each side (cut on char boundaries, widened so no
/// sentinel is cut), the sentinel and every `masked` value there shown as `<sentinel>`, as the
/// path is. Empty when nothing leaked.
fn leak_context(
    (label, value): (&str, &str),
    found: &[(usize, usize)],
    pages: &[Page],
    masked: &[&str],
) -> String {
    let values: Vec<&str> = masked.iter().copied().chain([value]).collect();
    let mask = |part: &str| {
        values
            .iter()
            .fold(part.to_owned(), |p, v| p.replace(v, "<sentinel>"))
    };
    let mut lines = Vec::new();
    for &(page, at) in found {
        let (path, text) = &pages[page];
        let end = at + value.len();
        let near = (at.saturating_sub(40), end + 40);
        let (lo, hi) = widen(
            text,
            (floor_char(text, near.0), ceil_char(text, near.1)),
            &values,
        );
        let window = format!("{}<sentinel>{}", mask(&text[lo..at]), mask(&text[end..hi]));
        lines.push(format!("{label} at {}@{at}: {window:?}", mask(path)));
    }
    lines.join("\n")
}

/// The window `(lo, hi)` of `text` grown so that no copy of any of `values` crosses its edges,
/// letting [`leak_context`] mask each one whole; repeated until stable, so adjacent copies at an
/// edge are all taken in.
fn widen(text: &str, window: (usize, usize), values: &[&str]) -> (usize, usize) {
    let mut now = window;
    loop {
        let next = widen_once(text, now, values);
        if next == now {
            return now;
        }
        now = next;
    }
}

/// One pass of [`widen`] over `values`.
fn widen_once(text: &str, (mut lo, mut hi): (usize, usize), values: &[&str]) -> (usize, usize) {
    for value in values {
        for at in copies(value, text) {
            let end = at + value.len();
            if at < lo && lo < end {
                lo = at;
            }
            if at < hi && hi < end {
                hi = end;
            }
        }
    }
    (lo, hi)
}

/// The nearest char boundary of `text` at or before `at`.
fn floor_char(text: &str, at: usize) -> usize {
    (0..=at.min(text.len()))
        .rev()
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(0)
}

/// The nearest char boundary of `text` at or after `at`.
fn ceil_char(text: &str, at: usize) -> usize {
    (at.min(text.len())..=text.len())
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(text.len())
}

/// SEC-033: whether the copy at `at` in `text` sits right after `prefix`, and that prefix starts
/// the URL or attribute it is in, rather than following a `?`, `=` or `&` of the same URL (a URL
/// runs back to the last ASCII space, quote, `<`, `>`, `(` or `)`).
fn in_path(text: &str, at: usize, prefix: &str) -> bool {
    let Some(head) = text[..at].strip_suffix(prefix) else {
        return false;
    };
    let stop = |ch: char| ch.is_ascii_whitespace() || "\"'<>()".contains(ch);
    let start = head.rfind(stop).map_or(0, |i| i + 1);
    !head[start..].contains(['?', '=', '&'])
}

/// SEC-033: `leak` refuses a link token carried in a query string on its own page, and allows
/// the same token as the URL's own path there (the rule's positive control).
#[test]
fn leak_refuses_a_token_in_a_query_string_on_its_own_page() {
    let rule = Some(("/q/", "/q/T598"));
    let page = |text: &str| vec![("/q/T598".to_owned(), text.to_owned())];
    assert!(leak("T598", rule, &page("<a href=\"/q/T598/pick\">")).is_empty());
    for bad in [
        "/q/T598?next=/q/T598",
        "/x?a=1&b=/q/T598",
        "/x?to=/q/T598",
        "T598",
    ] {
        assert_eq!(leak("T598", rule, &page(bad)).len(), 1, "{bad}");
    }
}

/// Sends a same-site request and keeps its answer in `pages`; its status.
async fn kept(
    app: &Router,
    pages: &mut Vec<Page>,
    (method, path): (&Method, &str),
    (jar, body): (&CookieJar, &str),
) -> u16 {
    keep(app, pages, path, request((method, path), jar, body)).await
}

/// Sends the built `sent` for `path` and keeps its body and `Location` in `pages`; its status.
async fn keep(app: &Router, pages: &mut Vec<Page>, path: &str, sent: Request<Body>) -> u16 {
    let reply = send_request(app, sent).await;
    let location = reply.location.unwrap_or_default();
    pages.push((path.to_owned(), format!("{}\n{location}", reply.text)));
    reply.status
}

/// The served static folder the scan's app reads, built here since Ci builds no `.js`: each
/// `app/portals/static/*.ts` served as `<name>.js` with a `<name>.js.map` holding its source,
/// plus a `control.js` and `control.js.map` carrying `marker`; the file names.
fn built_statics(folder: &std::path::Path, marker: &str) -> Vec<String> {
    let repo = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/portals/static");
    let served = folder.join("portals");
    std::fs::create_dir(&served).expect("served folder");
    let mut sources = vec![(
        "control".to_owned(),
        format!("const control = \"{marker}\";\n"),
    )];
    for entry in std::fs::read_dir(repo).expect("portals static folder") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "ts") {
            let stem = path
                .file_stem()
                .expect("stem")
                .to_string_lossy()
                .into_owned();
            sources.push((stem, std::fs::read_to_string(&path).expect("script")));
        }
    }
    let mut names = Vec::new();
    for (stem, text) in sources {
        let map = serde_json::json!({"version": 3, "file": format!("{stem}.js"),
            "sources": [format!("{stem}.ts")], "sourcesContent": [text], "mappings": ""});
        std::fs::write(served.join(format!("{stem}.js")), &text).expect("script written");
        std::fs::write(served.join(format!("{stem}.js.map")), map.to_string()).expect("map");
        names.extend([format!("{stem}.js"), format!("{stem}.js.map")]);
    }
    names
}

/// The link pages' parts with the static folder served from `folder`.
fn scan_parts(folder: &std::path::Path) -> RouterParts {
    let statics = server::static_files::StaticRoot::Built(folder.to_path_buf());
    let limit = server::request_timeout::RequestTimeout::DEFAULT;
    RouterParts::from(((None, None, None, None), limit, statics))
        .with_vault(Some(vault()))
        .with_quote_page_keys(Some((vault(), id_secret())))
}

/// The wrong code she types first (fake); the code step must not show it back.
const WRONG_CODE: &str = "135792";

/// SEC-033, PICK-013: her real pick through the served code step with the Verify double, kept in
/// `pages`: a wrong code first, then [`VERIFY_CODE`], whose `POST` status is asserted; her token.
async fn plant_pick(pool: &PgPool, pages: &mut Vec<Page>) -> String {
    let business = business_owner(pool).await.0;
    let job = keyed_job(pool, "+19285550196", business).await;
    let verify = FakeVerify::default();
    let k = keyed_pick(pool, &verify);
    let token = quote_token(pool, job).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let (pick, code) = (format!("/q/{token}/pick"), format!("/q/{token}/code"));
    kept(
        &k.app,
        pages,
        (&Method::GET, &format!("/q/{token}")),
        (&jar, ""),
    )
    .await;
    let asked = kept(
        &k.app,
        pages,
        (&Method::POST, &pick),
        (&jar, "&quote=1&share=yes"),
    )
    .await;
    assert_eq!(asked, 200, "her code sent");
    let wrong = finish_body("").replace(VERIFY_CODE, WRONG_CODE);
    let missed = kept(&k.app, pages, (&Method::POST, &code), (&jar, &wrong)).await;
    assert_eq!(missed, 200, "a wrong code shows the code step again");
    let planted = kept(
        &k.app,
        pages,
        (&Method::POST, &code),
        (&jar, &finish_body("")),
    )
    .await;
    assert_eq!(planted, 200, "the POST that plants the pick code");
    assert_eq!(picks_of(pool, job).await, vec![(business, 1)], "pick made");
    kept(
        &k.app,
        pages,
        (&Method::GET, &format!("/q/{token}")),
        (&jar, ""),
    )
    .await;
    token
}

/// The contact details the scan plants through served writes (fake).
struct Planted {
    update_email: String,
    confirm: String,
    feedback: String,
    check_in: String,
}

/// SEC-033: her update address on `token`'s page, a phone number and address in her feedback,
/// and the check-in page, each through `c`'s served routes and kept in `pages`.
async fn plant_contacts(c: &Counted, pool: &PgPool, pages: &mut Vec<Page>, token: &str) -> Planted {
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let update_email = format!("fake-{}@example.com", Uuid::new_v4().simple());
    let body = format!("&choice=email&email={update_email}");
    let at = (&Method::POST, format!("/q/{token}/updates"));
    assert_eq!(
        kept(&c.app, pages, (at.0, &at.1), (&jar, &body)).await,
        200,
        "address planted"
    );
    let confirm = confirm_of(pool, &update_email).await;
    kept(
        &c.app,
        pages,
        (&Method::GET, &format!("/q/{token}")),
        (&jar, ""),
    )
    .await;
    let feedback = walked(pool, &TO_DONE, now()).await.1;
    let path = format!("/f/{feedback}");
    let words = "&body=Call+me+at+928-555-0147+or+fake598%40example.com+thanks.";
    kept(&c.app, pages, (&Method::GET, &path), (&jar, "")).await;
    assert_eq!(
        kept(&c.app, pages, (&Method::POST, &path), (&jar, words)).await,
        200
    );
    let stored = link_rows(pool).await;
    assert!(
        stored.contains("thanks.") && !stored.contains("555-0147"),
        "words scrubbed"
    );
    let check_in = walked(pool, &TO_DONE[..6], now()).await.1;
    let path = format!("/c/{check_in}/3-done");
    assert_eq!(
        kept(&c.app, pages, (&Method::GET, &path), (&jar, "")).await,
        200
    );
    Planted {
        update_email,
        confirm,
        feedback,
        check_in,
    }
}

/// Every served script and source map in `names`, kept as pages; each must be served.
async fn fetch_scripts(c: &Counted, names: &[String]) -> Vec<Page> {
    let jar = CookieJar::new();
    let mut pages = Vec::new();
    for name in names {
        let path = format!("/static/portals/{name}");
        let status = kept(&c.app, &mut pages, (&Method::GET, &path), (&jar, "")).await;
        assert_eq!(status, 200, "served: {name}");
    }
    pages
}

/// SEC-033, D-5340: her update email's confirm link `/q/{token}?confirm=<confirm>`, the one
/// request that carries the confirm token, sent with `marked` as its request ID and kept in
/// `pages`; its path.
async fn marked_confirm_page(
    c: &Counted,
    pages: &mut Vec<Page>,
    token: &str,
    confirm: &str,
    marked: &str,
) -> String {
    let path = format!("/q/{token}?confirm={confirm}");
    let mut sent = request((&Method::GET, &path), &CookieJar::new(), "");
    let id = header::HeaderValue::from_str(marked).expect("request id");
    sent.headers_mut().insert("x-request-id", id);
    assert_eq!(keep(&c.app, pages, &path, sent).await, 200, "confirm page");
    path
}

/// Where the confirm token may sit: the hidden field of its own confirm page (`quote_page.html`).
const CONFIRM_FIELD: &str = "name=\"confirm\" value=\"";

/// SEC-033's positive controls: each scan finds what it must, so a clean result means something.
/// The token sits on its own page, the confirm token in its page's hidden field, the control
/// marker in its script and map and nowhere else, and the marked request's log line holds the
/// route template.
fn scans_see(
    (token, confirm): (&str, &str),
    (pages, scripts, log): (&[Page], &[Page], &str),
    (marker, marked): (&str, &str),
) {
    assert!(
        !leak(token, None, pages).is_empty(),
        "control: token on its own page"
    );
    let field = format!("{CONFIRM_FIELD}{confirm}\"");
    assert!(
        pages
            .iter()
            .any(|(p, text)| p.contains("?confirm=") && text.contains(&field)),
        "control: confirm token in its page's hidden field"
    );
    let hits = leak(marker, None, scripts);
    assert_eq!(hits.len(), 2, "control: marker in control.js and its map");
    assert!(
        hits.iter()
            .all(|h| h.starts_with("/static/portals/control.js")),
        "{hits:?}"
    );
    let served = log
        .lines()
        .any(|l| l.contains(marked) && l.contains("/q/{token}"));
    assert!(served, "control: the marked request logged");
}

/// A [`nowhere`] sentinel (fake): a safe `label` for failure messages (its constant or field
/// name), its `value`, and whether it is a numeric `code`, counted only on digit boundaries.
struct Sentinel {
    label: &'static str,
    value: String,
    code: bool,
}

/// A sentinel that counts at every copy (not a numeric code).
fn plain(label: &'static str, value: &str) -> Sentinel {
    let value = value.to_owned();
    Sentinel {
        label,
        value,
        code: false,
    }
}

/// [`nowhere`]'s numeric code sentinels (D-7447).
fn codes() -> [Sentinel; 2] {
    [("VERIFY_CODE", VERIFY_CODE), ("WRONG_CODE", WRONG_CODE)].map(|(label, value)| Sentinel {
        label,
        value: value.to_owned(),
        code: true,
    })
}

/// SEC-033 (D-7447): every offset in `text` where `sentinel` counts as a copy. Each copy counts,
/// except that a numeric code with an ASCII digit right before or after it is part of a longer
/// number (sqlx's `elapsed_secs=0.000135792`), not the code; letters or punctuation beside it
/// still count.
fn hits(sentinel: &Sentinel, text: &str) -> Vec<usize> {
    let digit = |i: Option<usize>| {
        i.and_then(|i| text.as_bytes().get(i))
            .is_some_and(u8::is_ascii_digit)
    };
    let end = sentinel.value.len();
    copies(&sentinel.value, text)
        .into_iter()
        .filter(|&at| !sentinel.code || !(digit(at.checked_sub(1)) || digit(Some(at + end))))
        .collect()
}

/// The sentinel secrets, keys, contact details and codes that may appear nowhere (fake); the
/// confirm token has its own rule.
fn nowhere(planted: &Planted) -> Vec<Sentinel> {
    let mut all = vec![
        plain("ID_SECRET", ID_SECRET),
        plain("CLIENT_SECRET", CLIENT_SECRET),
    ];
    all.extend(codes());
    all.push(plain("VAULT_KEY", &STANDARD.encode([0x61; 32])));
    all.push(plain("VAULT_INDEX_KEY", &STANDARD.encode([0x62; 32])));
    all.extend(
        [
            ("job phone", "+19285550196"),
            ("job phone digits", "9285550196"),
            ("feedback phone", "928-555-0147"),
            ("feedback email", "fake598@example.com"),
        ]
        .map(|(label, value)| plain(label, value)),
    );
    all.push(plain("update_email", &planted.update_email));
    all
}

/// SEC-033 (D-7447): a numeric code sentinel inside a longer digit run is no copy; beside a
/// letter, space, sign, quote or line end it is, and each copy in one text is judged alone.
#[test]
fn a_code_sentinel_counts_only_on_digit_boundaries() {
    for code in codes() {
        let v = &code.value;
        for longer in [
            format!("elapsed_secs=0.000{v}"),
            format!("{v}0"),
            format!("1{v}"),
        ] {
            assert!(hits(&code, &longer).is_empty(), "{}: {longer}", code.label);
        }
        for bare in [
            format!("code {v}"),
            format!("={v}"),
            format!("{v}\n"),
            format!("x{v}y"),
            format!("\"{v}\""),
            v.clone(),
        ] {
            assert_eq!(
                hits(&code, &bare),
                vec![bare.find(v.as_str()).unwrap_or(usize::MAX)],
                "{}: {bare}",
                code.label
            );
        }
        let both = format!("elapsed_secs=0.000{v} then code {v}.");
        assert_eq!(
            hits(&code, &both),
            vec![both.rfind(v.as_str()).unwrap_or(usize::MAX)],
            "{}",
            code.label
        );
    }
    let phone = plain("job phone digits", "9285550196");
    assert_eq!(
        hits(&phone, "19285550196").len(),
        1,
        "other sentinels match as before"
    );
}

/// SEC-033 (D-7447): a leak's failure message names the sentinel by label, shows about 40 bytes
/// on each side cut on char boundaries, and masks the sentinel and every other sentinel there.
#[test]
fn a_leak_message_names_its_sentinel_and_masks_its_context() {
    let code = &codes()[1];
    let pad = "é".repeat(30);
    let text = format!("{pad} ID_SECRET-ish {ID_SECRET} sent code {WRONG_CODE} to x {pad}");
    let pages = vec![(format!("/p/{WRONG_CODE}"), text.clone())];
    let found = leak_at(|t| hits(code, t), None, &pages);
    assert_eq!(
        found,
        vec![(0, text.find(WRONG_CODE).unwrap_or(usize::MAX))]
    );
    let masked = [ID_SECRET, VERIFY_CODE];
    let message = leak_context((code.label, &code.value), &found, &pages, &masked);
    assert!(
        message.starts_with("WRONG_CODE at /p/<sentinel>@"),
        "{message}"
    );
    assert!(
        message.contains("<sentinel> sent code <sentinel> to x é"),
        "{message}"
    );
    assert!(
        !message.contains(WRONG_CODE) && !message.contains(ID_SECRET),
        "{message}"
    );
    assert!(message.len() < 140, "about 80 bytes of context: {message}");
    let cut = format!("{pad}{ID_SECRET} sent {WRONG_CODE} to {ID_SECRET}{pad}");
    let cut_page = vec![("/p".to_owned(), cut.clone())];
    let edge = (0, cut.find(WRONG_CODE).unwrap_or(usize::MAX));
    let late = leak_context(("WRONG_CODE", WRONG_CODE), &[edge], &cut_page, &[ID_SECRET]);
    let whole = "\"<sentinel> sent <sentinel> to <sentinel>\"";
    assert!(late.ends_with(whole), "edges widen: {late}");
    let split = format!("{}{WRONG_CODE}, {}", "aé".repeat(30), "aé".repeat(30));
    let split_page = vec![("/p".to_owned(), split.clone())];
    let bare = (0, split.find(WRONG_CODE).unwrap_or(usize::MAX));
    let mid = leak_context(("WRONG_CODE", WRONG_CODE), &[bare], &split_page, &[]);
    assert!(
        mid.contains("<sentinel>") && !mid.contains(WRONG_CODE),
        "edges inside an é: {mid}"
    );
    assert_eq!(
        leak_context(("WRONG_CODE", WRONG_CODE), &[], &pages, &masked),
        ""
    );
}

/// SEC-033's scans over `all` (pages, scripts and the log): no [`nowhere`] sentinel anywhere,
/// each link token only in its own link path on its own page, and the confirm token only in its
/// page's hidden field (`confirm_page`). Each failure names the value by label, with context.
fn no_leaks(all: &[Page], planted: &Planted, token: &str, confirm_page: &str) {
    let sentinels = nowhere(planted);
    let masked: Vec<&str> = sentinels.iter().map(|s| s.value.as_str()).collect();
    for sentinel in &sentinels {
        let found = leak_at(|text| hits(sentinel, text), None, all);
        let context = leak_context((sentinel.label, &sentinel.value), &found, all, &masked);
        let leaked = shown(&sentinel.value, &found, all);
        assert_eq!(leaked, Vec::<String>::new(), "sentinel leaked: {context}");
    }
    let path = |prefix: &str, link: &str| format!("{prefix}{link}");
    let token_leaked = "token leaked";
    let rules = [
        (token, "/q/", path("/q/", token), "token", token_leaked),
        (
            &*planted.feedback,
            "/f/",
            path("/f/", &planted.feedback),
            "planted.feedback",
            token_leaked,
        ),
        (
            &*planted.check_in,
            "/c/",
            path("/c/", &planted.check_in),
            "planted.check_in",
            token_leaked,
        ),
        (
            &*planted.confirm,
            CONFIRM_FIELD,
            confirm_page.to_owned(),
            "planted.confirm",
            "confirm token outside its page's hidden field",
        ),
    ];
    for (link, prefix, place, label, what) in rules {
        let found = leak_at(|text| copies(link, text), Some((prefix, &place)), all);
        let context = leak_context((label, link), &found, all, &masked);
        let leaked = shown(link, &found, all);
        assert_eq!(leaked, Vec::<String>::new(), "{what}: {context}");
    }
}

/// TD-SEC-14, SEC-033 (D-453, D-6891): sentinels planted through served writes (her real pick
/// with its code, her update address, a phone number and address typed into her feedback) with
/// the configured secrets and keys appear in no rendered page, served script, source map,
/// `Location` or logged line of any thread; each link token appears only in its own link path on
/// its own page, and the confirm token only in its confirm page's hidden field. Each scan first
/// passes its positive control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sec_033_planted_sentinels_appear_only_on_their_one_page(pool: PgPool) {
    let capture = log_capture::start_all_threads();
    let folder = PhotoFolder::new();
    let marker = format!("t598-control-{}", Uuid::new_v4().simple());
    let names = built_statics(&folder.0, &marker);
    let c = counted_with(&pool, None, scan_parts(&folder.0), Router::new());
    let mut pages = Vec::new();
    let token = plant_pick(&pool, &mut pages).await;
    let planted = plant_contacts(&c, &pool, &mut pages, &token).await;
    let scripts = fetch_scripts(&c, &names).await;
    let marked = Uuid::new_v4().hyphenated().to_string();
    let confirm_page = marked_confirm_page(&c, &mut pages, &token, &planted.confirm, &marked).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let log = capture.all();
    drop(capture);
    scans_see(
        (&token, &planted.confirm),
        (&pages, &scripts, &log),
        (&marker, &marked),
    );
    let mut all = pages;
    all.extend(scripts);
    all.push(("log".to_owned(), log));
    no_leaks(&all, &planted, &token, &confirm_page);
}

/// INT-044, CARD-013, L-0134, L-0136. Pause the decoder at its blocking thread's start.
/// A current-thread runtime runs the request itself on its caller, so this hook waits
/// only for blocking work. Build the request and warm the database pool beforehand.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn homeowner_decode_releases_the_only_slot_and_rechecks_the_card(pool: PgPool) {
    use std::time::Duration;

    let (jar, job, number, conversation) = photo_homeowner(&pool, "+19285550193").await;
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(3))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("one checkout");
    let folder = PhotoFolder::new();
    let c = counted_with(&one, None, photo_parts(&one, &folder.0), Router::new());
    let request = photo_post(&format!("/h/requests/{number}/photos"), &jar);
    let (started, mut waiting) = tokio::sync::mpsc::unbounded_channel();
    let upload = tokio::task::spawn_blocking(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .on_thread_start(move || {
                started.send(std::thread::current()).expect("decoder");
                std::thread::park_timeout(Duration::from_secs(15));
            })
            .build()
            .expect("upload runtime");
        runtime.block_on(send_request(&c.app, request)).status
    });
    let decoder = tokio::time::timeout(Duration::from_secs(8), waiting.recv())
        .await
        .expect("decode start")
        .expect("blocking thread");
    show_card(&one, job, conversation).await;
    decoder.unpark();
    assert_eq!(upload.await.expect("upload response"), 409);
    assert!(photo_ids(&pool, job).await.is_empty());
    let mut entries = std::fs::read_dir(&folder.0).expect("photo storage");
    assert!(entries.next().is_none(), "rejected upload wrote to storage");
    one.close().await;
}

/// PRIV-014, L-0136. A failed preview cannot roll back tracking of the stored object.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn homeowner_failed_preview_keeps_the_photo_for_retention(pool: PgPool) {
    let (jar, job, number, _) = photo_homeowner(&pool, "+19285550193").await;
    let folder = PhotoFolder::new();
    let c = counted_with(&pool, None, photo_parts(&pool, &folder.0), Router::new());
    sqlx::query("ALTER TABLE privacy.photo_link ADD CONSTRAINT fail_link CHECK (false)")
        .execute(&pool)
        .await
        .expect("reject preview links");
    let request = photo_post(&format!("/h/requests/{number}/photos"), &jar);
    assert_eq!(send_request(&c.app, request).await.status, 500);
    assert_eq!(photo_ids(&pool, job).await.len(), 1);
}

/// SEC-048 (D-7664): a person who hangs up while a refusal waits to be stored still leaves its one
/// `authz_denied` event: an owner page asked for with a business session, and the checklist and the
/// Confirm page asked for by a member who may not use them.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sec_048_a_hang_up_does_not_lose_a_page_refusal(pool: PgPool) {
    let side = link_side(&pool, "+19285550192").await;
    let member = cards_only(&pool, &side).await;
    let pairs = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("LAFTLY_ID_SECRET", ID_SECRET),
    ];
    let pairs = pairs.map(|(k, v)| (k.to_owned(), v.to_owned()));
    let signup = server::business_signup::ServedSignUp::from_settings(pool.clone(), pairs);
    let parts = link_parts().with_sign_up(signup.expect("sign-up part"));
    let c = counted_with(&pool, launched(), parts, Router::new());
    let before = denials(&pool).await;
    let paths = [
        "/owner/health",
        "/b/signup/capability",
        "/b/picks/x/confirm",
    ];
    for (stored, path) in (before + 1..).zip(paths) {
        let mut lock = pool.begin().await.expect("lock");
        sqlx::query("LOCK TABLE portals.security_event IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *lock)
            .await
            .expect("lock");
        let mut asked = Box::pin(send(&c.app, (&Method::GET, path), &member, ""));
        tokio::select! {
            early = &mut asked => panic!("{path}: {} before its record", early.status),
            waits = laftly_integration::wait_for_lock_waiters(&pool, 1) => assert!(waits, "{path}"),
        }
        drop(asked);
        lock.rollback().await.expect("unlock");
        for _ in 0..200 {
            if denials(&pool).await == stored {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(denials(&pool).await, stored, "{path}: the event was lost");
    }
}

#[path = "../../../app/server/tests/support/confirm_post.rs"]
mod confirm_post;
use confirm_post::with_terms;
