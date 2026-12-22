//! CR-PORTALS P02 — SEC-055, SEC-027, SEC-004, SEC-026; fake data only.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use askhava_adapters::api::{
    AdapterError, AdapterMode, Charge, IdempotencyKey, IntentMetadata, MaskedPool, PaymentIntent,
    PaymentsAdapter, TwilioConfig,
};
use askhava_businesses::api::{
    AccountStatus, Acting, Checks, ConfirmTerms, Event, Roles, SignUpForm, add_member, add_owner,
    apply, confirm_assent_line, record_confirm_terms, record_session_step_up, sign_up,
};
use askhava_core::api::{
    ClientIpPolicy, Clock, Guarded, MIGRATOR, ManualClock, Settings, SystemClock,
};
use askhava_intake::api::rules::{Inbound, Settings as IntakeSettings};
use askhava_intake::api::{Answer, TextIn, receive_text, record_answer};
use askhava_jobs::api::{JobStatus, create, move_to, record_job_facts};
use askhava_licensing::api::{
    ClassMap, DailyCheck, Holder, Job, LicenseKind, arizona_day, check_license, import_roc_list,
};
use askhava_ops::api::Actor;
use askhava_payments::api::{
    AUTHORIZATION_TEXT, BusinessId, IntentStripe, StripeAccount, StripeWebhook,
    accept_authorization, ensure_customer, fee_terms_in_force,
};
use askhava_picks::api::{PagePick, page_pick};
use askhava_portals::api::{
    ApprovalSecret, CodeTo, ConfirmRoute, ConfirmSettings, CookieJar, PortalsError,
    SIGNIN_LINK_ROUTE, SIGNIN_ROUTE, SecretAnswer, SignIn, SignInAddress, SignInMail,
    business_principal, csrf_token, ensure_pre_session, security_headers, set_inbox_shared,
    signin_post, signin_request,
};
use askhava_privacy::api::{NewContact, Vault, store_contact};
use askhava_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, Submitted, parse_quote,
    send_cards, submit_quote,
};
use askhava_server::release_sink::PickReleaser;
use askhava_server::{RouterParts, build_router_with_clock};
use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::middleware::from_fn;
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const HOST: &str = "askhava.test";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-t261";

/// Test harness helper.
fn now() -> Timestamp {
    Timestamp::now()
}

/// Test harness helper.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x61), &key(0x62), &url).expect("vault")
}

/// Test harness helper.
fn masked() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("ASKHAVA_APP_ENV", "dev"),
        ("ASKHAVA_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "ASKHAVA_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("ASKHAVA_MASKED_POOL_SIZE", "1"),
        ("ASKHAVA_MASKED_NUMBERS", "+15005550100"),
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
    approve: AtomicBool,
}

/// Test harness helper.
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
    /// Test stand-in implementation.
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok(format!("cus_fake{}", Uuid::new_v4().simple()))
    }

    /// Test stand-in implementation.
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    /// Test stand-in implementation.
    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        Ok(intent(id, "succeeded"))
    }

    /// Test stand-in implementation.
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

impl IntentStripe for FakeStripe {
    /// Test stand-in implementation.
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        self.creates.fetch_add(1, Ordering::SeqCst);
        Ok(format!("pi_fake{}", pick.replace('-', "")))
    }

    /// Test stand-in implementation.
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
    /// Test stand-in implementation.
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        card: &'a str,
    ) -> SecretAnswer<'a> {
        Box::pin(async move {
            let made = self.0.stripe.confirm_intent(key, intent, card).await?;
            let approve = made.status == "requires_action";
            Ok((
                made,
                approve.then(|| SecretString::from(format!("pi_{}_secret_{}", "fake261", "fake"))),
            ))
        })
    }
}

/// Test harness helper.
fn hooks<S>(pool: &PgPool, stripe: S) -> Arc<StripeWebhook<S, PickReleaser>> {
    let none: [(String, String); 0] = [];
    let clock = Arc::new(ManualClock::new(now()));
    Arc::new(StripeWebhook {
        pool: pool.clone(),
        stripe,
        secret: SecretString::from(format!("whsec_{}", "fake_t261")),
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

impl Counted {
    /// Test stand-in implementation.
    fn confirms(&self) -> usize {
        self.hooks.stripe.confirms.load(Ordering::SeqCst)
    }
}

struct Reply {
    status: u16,
}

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
    let peer = SocketAddr::from(([203, 0, 113, 9], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// Test harness helper.
async fn send(app: &Router, (method, path): (&Method, &str), jar: &CookieJar, body: &str) -> Reply {
    let request = request((method, path), jar, body);
    let response = app.clone().oneshot(request).await.expect("answer");
    Reply {
        status: response.status().as_u16(),
    }
}

/// The owner's one sign-in address; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    /// Test stand-in implementation.
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

    /// Test stand-in implementation.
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
        "&email=person%40x.example",
    );
    app.clone().oneshot(asked).await.expect("asked");
    let token = mail
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = format!("/b/sign-in/{}", token.expect("a link emailed"));
    let pressed = request((&Method::POST, &path), &jar, "");
    let response = app.oneshot(pressed).await.expect("signed in");
    let cookies: Vec<&str> = (response.headers().get_all(header::SET_COOKIE).iter())
        .filter_map(|v| v.to_str().ok()?.split(';').next())
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let mut headers = HeaderMap::new();
    let joined = cookies.join("; ").parse().expect("cookies");
    headers.insert(header::COOKIE, joined);
    CookieJar::from_headers(&headers)
}

/// Her contact and request naming `job` (fake data); returns her contact.
async fn her_request(pool: &PgPool, job: Uuid, suffix: u8) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let new = NewContact {
        name: Some(SecretString::from("Zelda")),
        phone: Some(SecretString::from(format!("+192855501{:02}", suffix))),
        email: None,
        address: Some(SecretString::from("12 Test St")),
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
    contact
}

/// Test harness helper.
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

/// A $325 firm quote, so the fee fixed at the pick is $25 (FEE-005).
async fn quoted(pool: &PgPool, business: Uuid) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, now(), false, Actor::System)
        .await
        .expect("job");
    askhava_catalog::api::load_embedded(&mut db)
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
        price: Price::Firm(32_500),
        notes: "Parts and labor included.".to_owned(),
        original: "325 parts and labor".to_owned(),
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

/// A business, its owner signed in, a quoted job and her page pick, with the card authorization
/// accepted: `(business, owner, job, pick, jar)`.
struct Picked {
    business: Uuid,
    owner: Uuid,
    pick: Uuid,
    jar: CookieJar,
}

impl Picked {
    /// Test stand-in implementation.
    fn path(&self) -> String {
        format!("/b/picks/{}/confirm", self.pick)
    }
}

/// A business; with `signup`, signed up for hvac repair by `mailbox` (its join date, FEE-010).
async fn new_business(
    pool: &PgPool,
    signup: bool,
    (secret, mailbox): (&SecretString, Uuid),
) -> Uuid {
    if signup {
        let form = SignUpForm {
            categories: vec!["hvac_repair".to_owned()],
            mailbox_id: Some(mailbox),
            heard_from: None,
            g_code: None,
        };
        let map = ClassMap::shipped().expect("map");
        let stripe = (&FakeStripe::default(), secret);
        let up = sign_up(pool, stripe, map, &form, now()).await;
        up.expect("signed up").business
    } else {
        let mut db = pool.acquire().await.expect("db");
        let made = askhava_businesses::api::create(&mut db, false, now()).await;
        made.expect("business")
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

/// [`Picked`]; with `signup`, the business signed up for hvac repair first (its join date).
async fn picked(pool: &PgPool, signup: bool) -> Picked {
    let (secret, mailbox) = (SecretString::from(ID_SECRET), Uuid::new_v4());
    let business = new_business(pool, signup, (&secret, mailbox)).await;
    let mut db = pool.acquire().await.expect("db");
    let owner = add_owner(&mut db, business, mailbox, now()).await;
    let owner = owner.expect("owner");
    eligible(&mut db, business, now()).await;
    drop(db);
    let job = quoted(pool, business).await;
    her_request(pool, job, 51).await;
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
    Picked {
        business,
        owner,
        pick,
        jar,
    }
}

/// Whether `p`'s pick has its business-terms row: a second store in a rolled-back transaction
/// stores nothing exactly then (TERMS-033).
async fn has_terms(pool: &PgPool, p: &Picked) -> bool {
    let mut tx = pool.begin().await.expect("tx");
    let line = confirm_assent_line(1);
    let terms = ConfirmTerms {
        version: 1,
        published_text: &line,
        language: "en",
    };
    let people = (p.business, p.owner);
    let stored = record_confirm_terms(&mut tx, people, p.pick, terms, now()).await;
    tx.rollback().await.expect("rollback");
    !stored.expect("terms")
}

/// Test harness helper.
fn press(card: &str) -> String {
    with_terms(format!("&press={}&payment_method={card}", Uuid::new_v4()))
}

use askhava_adapters::api::{CodeChannel, VerifyAdapter};
use askhava_portals::api::{
    ActionKind, ActionTarget, CodeAddress, CodeFuture, ConfirmCodes, PressCodes, SESSION_COOKIE,
    confirm_routes_with, mint_action_link, open_action_link,
};
use askhava_server::business_signup::IdentityCodes;

const RIGHT: &str = "424242";
/// A provider with one pending proof per fake destination, not a universal accepting oracle.
#[derive(Clone, Default)]
struct Verify {
    pending: Arc<Mutex<bool>>,
    sends: Arc<AtomicUsize>,
    checks: Arc<AtomicUsize>,
}
impl VerifyAdapter for Verify {
    /// Record a send to the test destination.
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        to: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        assert!(to == "+19285550142", "fake destination only");
        *self.pending.lock().expect("pending") = true;
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok("VEfake".to_owned())
    }
    /// Record every check, and consume a valid pending proof only once.
    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        let mut pending = self.pending.lock().expect("pending");
        let right = *pending && to == "+19285550142" && code == RIGHT;
        if right {
            *pending = false;
        }
        Ok(right)
    }
}
/// Fake address seam used by action_links_route.
struct Address;
impl CodeAddress for Address {
    /// Return one synthetic member's destination.
    fn code_to<'a>(
        &'a self,
        _: &'a mut PgConnection,
        _: Uuid,
    ) -> CodeFuture<'a, Result<CodeTo, PortalsError>> {
        Box::pin(async { Ok(CodeTo::Phone(SecretString::from("+19285550142"))) })
    }
}
/// Another real picked job for the same eligible business and member.
async fn second(pool: &PgPool, first: &Picked) -> Picked {
    let job = quoted(pool, first.business).await;
    her_request(pool, job, 52).await;
    let mut tx = pool.begin().await.expect("tx");
    let made = page_pick(&mut tx, (job, false), 1, Actor::System, now()).await;
    tx.commit().await.expect("commit");
    let PagePick::Picked(pick) = made.expect("pick") else {
        panic!("no pick")
    };
    Picked {
        business: first.business,
        owner: first.owner,
        pick,
        jar: first.jar.clone(),
    }
}
/// Set shared-inbox policy via its existing authorized API.
async fn shared(pool: &PgPool, p: &Picked) {
    let mut db = pool.acquire().await.expect("db");
    let by = Acting {
        business: p.business,
        member: p.owner,
    };
    let who = business_principal(&mut db, &p.jar, now())
        .await
        .expect("read")
        .expect("member");
    record_session_step_up(&mut db, by, who.session(), now())
        .await
        .expect("step-up");
    let phone = CodeTo::Phone(SecretString::from("+19285550142"));
    set_inbox_shared(&mut db, &who, (true, &phone), now())
        .await
        .expect("shared");
}
/// The served Confirm route with counted Stripe and the real code gate.
fn coded_confirm(pool: &PgPool, verify: Verify) -> Counted {
    let hooks = hooks(pool, FakeStripe::default());
    let route = ConfirmRoute {
        hooks: Arc::clone(&hooks),
        settings: Some(ConfirmSettings {
            publishable_key: format!("pk_test_{}", "fake261"),
            launch: now() - SignedDuration::from_hours(24 * 60),
            secret: SecretString::from(ID_SECRET),
        }),
        approval: Arc::new(FakeApproval(Arc::clone(&hooks))),
    };
    let codes = ConfirmCodes::new(verify, Address, SecretString::from(ID_SECRET));
    let app =
        confirm_routes_with(route, Some(PressCodes::new(codes))).layer(from_fn(security_headers));
    Counted { app, hooks }
}
/// SEC-055/027: a shared inbox cannot use a code sent for a different pick.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_shared_inbox_wrong_pick(pool: PgPool) {
    let a = picked(&pool, false).await;
    let b = second(&pool, &a).await;
    shared(&pool, &a).await;
    let verify = Verify::default();
    let c = coded_confirm(&pool, verify.clone());
    let path = format!("{}/code", a.path());
    assert_eq!(
        send(&c.app, (&Method::POST, &path), &a.jar, "")
            .await
            .status,
        200
    );
    assert_eq!(verify.sends.load(Ordering::SeqCst), 1);
    let body = format!("{}&code={RIGHT}", press("pm_card_visa"));
    send(&c.app, (&Method::POST, &b.path()), &b.jar, &body).await;
    let checks = verify.checks.load(Ordering::SeqCst);
    let terms = has_terms(&pool, &b).await;
    assert_eq!((checks, c.confirms(), terms), (0, 0, false));
}
/// SEC-055: correct-pick proof reaches Verify, with no need for another pick.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_shared_inbox_correct_pick(pool: PgPool) {
    let a = picked(&pool, false).await;
    shared(&pool, &a).await;
    let verify = Verify::default();
    let c = coded_confirm(&pool, verify.clone());
    let path = format!("{}/code", a.path());
    assert_eq!(
        send(&c.app, (&Method::POST, &path), &a.jar, "")
            .await
            .status,
        200
    );
    assert_eq!(verify.sends.load(Ordering::SeqCst), 1);
    let body = format!("{}&code={RIGHT}", press("pm_card_visa"));
    send(&c.app, (&Method::POST, &a.path()), &a.jar, &body).await;
    assert_eq!(verify.checks.load(Ordering::SeqCst), 1);
    assert!(has_terms(&pool, &a).await);
}
/// Action-link router from action_links_route, with the same destination-scoped fake.
fn link_app(pool: &PgPool, verify: Verify) -> Router {
    clocked_link_app(pool, verify, Arc::new(SystemClock))
}
/// The link router on `clock`, so a test can move time past a challenge's life.
fn clocked_link_app(pool: &PgPool, verify: Verify, clock: Arc<dyn Clock>) -> Router {
    let codes = ConfirmCodes::new(
        IdentityCodes::new(verify),
        Address,
        SecretString::from(ID_SECRET),
    );
    let parts = RouterParts::from((None, None, None, None)).with_confirm_link_codes(codes);
    build_router_with_clock(pool.clone(), Router::new(), parts, clock)
}
/// Mint a link to one actual pick for its member.
async fn link(pool: &PgPool, p: &Picked, expired: bool) -> String {
    let at = now();
    let span = if expired {
        (
            at - SignedDuration::from_hours(2),
            at - SignedDuration::from_hours(1),
        )
    } else {
        (at, at + SignedDuration::from_hours(2))
    };
    let target = ActionTarget {
        kind: ActionKind::Confirm,
        object: p.pick,
        member: p.owner,
        business: p.business,
    };
    let mut db = pool.acquire().await.expect("db");
    let minted = mint_action_link(&mut db, target, None, span)
        .await
        .expect("link");
    let raw = minted.expose_secret();
    raw[raw.find("/b/a/").expect("path")..].to_owned()
}
/// Check whether the action link was consumed, without exposing its token.
async fn live_link(pool: &PgPool, p: &Picked, path: &str) -> bool {
    let token = path.rsplit('/').next().expect("token");
    let mut db = pool.acquire().await.expect("db");
    open_action_link(&mut db, (ActionKind::Confirm, p.pick), token, now())
        .await
        .is_ok()
}
/// Drive a link POST and inspect only status and whether a new session cookie was returned.
async fn link_post(app: &Router, path: &str, jar: &CookieJar, form: &str) -> (u16, bool) {
    let req = request((&Method::POST, path), jar, form);
    let response = app.clone().oneshot(req).await.expect("response");
    let session = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|h| {
            h.to_str().is_ok_and(|s| {
                s.starts_with(&format!("{SESSION_COOKIE}="))
                    && !s.starts_with(&format!("{SESSION_COOKIE}=;"))
            })
        });
    (response.status().as_u16(), session)
}
/// SEC-055: other-pick code never reaches Verify nor consumes B's link, in either session mode.
async fn wrong_link(pool: PgPool, signed: bool) {
    let a = picked(&pool, false).await;
    let b = second(&pool, &a).await;
    if signed {
        shared(&pool, &a).await;
    }
    let jar = if signed {
        a.jar.clone()
    } else {
        ensure_pre_session(CookieJar::new()).expect("pre")
    };
    let verify = Verify::default();
    let app = link_app(&pool, verify.clone());
    let first = link(&pool, &a, false).await;
    let other = link(&pool, &b, false).await;
    assert_eq!(link_post(&app, &first, &jar, "").await.0, 200);
    assert_eq!(verify.sends.load(Ordering::SeqCst), 1);
    let (status, new_session) = link_post(&app, &other, &jar, &format!("&code={RIGHT}")).await;
    let checks = verify.checks.load(Ordering::SeqCst);
    assert_eq!(
        (
            checks,
            status == 303,
            new_session,
            live_link(&pool, &b, &other).await
        ),
        (0, false, false, true)
    );
}
/// SEC-055: signed-out other-pick proof.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_signed_out_wrong_pick(pool: PgPool) {
    wrong_link(pool, false).await;
}
/// SEC-027/055: shared-inbox other-pick link proof.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_shared_link_wrong_pick(pool: PgPool) {
    wrong_link(pool, true).await;
}
/// SEC-026: the correct pick signs in once, a replay signs nobody in and never checks again.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_correct_link_and_replay(pool: PgPool) {
    let a = picked(&pool, false).await;
    let verify = Verify::default();
    let app = link_app(&pool, verify.clone());
    let path = link(&pool, &a, false).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre");
    assert_eq!(link_post(&app, &path, &jar, "").await.0, 200);
    let body = format!("&code={RIGHT}");
    assert_eq!(link_post(&app, &path, &jar, &body).await, (303, true));
    assert!(!live_link(&pool, &a, &path).await);
    let new = ensure_pre_session(CookieJar::new()).expect("pre");
    assert!(!link_post(&app, &path, &new, &body).await.1);
    assert_eq!(verify.checks.load(Ordering::SeqCst), 1);
}
/// SEC-055: a used link challenge stays used, so a fresh link for the same pick and person
/// within its ten minutes never reaches Verify again nor signs anyone in.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_used_link_challenge_on_fresh_link(pool: PgPool) {
    let a = picked(&pool, false).await;
    let verify = Verify::default();
    let app = link_app(&pool, verify.clone());
    let path = link(&pool, &a, false).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre");
    assert_eq!(link_post(&app, &path, &jar, "").await.0, 200);
    let body = format!("&code={RIGHT}");
    assert_eq!(link_post(&app, &path, &jar, &body).await, (303, true));
    let fresh = link(&pool, &a, false).await;
    let new = ensure_pre_session(CookieJar::new()).expect("pre");
    let (status, session) = link_post(&app, &fresh, &new, &body).await;
    let checks = verify.checks.load(Ordering::SeqCst);
    assert_eq!((checks, status == 303, session), (1, false, false));
    assert!(live_link(&pool, &a, &fresh).await);
}
/// SEC-055: a code sent for the owner cannot be checked by another Confirm member on that pick.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_other_member_same_pick(pool: PgPool) {
    let a = picked(&pool, false).await;
    let by = Acting {
        business: a.business,
        member: a.owner,
    };
    let roles = Roles::new(false, true).expect("roles");
    let mut db = pool.acquire().await.expect("db");
    let other = add_member(&mut db, by, Uuid::new_v4(), roles, now()).await;
    drop(db);
    let b = Picked {
        business: a.business,
        owner: other.expect("member"),
        pick: a.pick,
        jar: CookieJar::new(),
    };
    let verify = Verify::default();
    let app = link_app(&pool, verify.clone());
    let jar = ensure_pre_session(CookieJar::new()).expect("pre");
    assert_eq!(
        link_post(&app, &link(&pool, &a, false).await, &jar, "")
            .await
            .0,
        200
    );
    assert_eq!(verify.sends.load(Ordering::SeqCst), 1);
    let theirs = link(&pool, &b, false).await;
    let (status, session) = link_post(&app, &theirs, &jar, &format!("&code={RIGHT}")).await;
    let checks = verify.checks.load(Ordering::SeqCst);
    assert_eq!((checks, status == 303, session), (0, false, false));
    assert!(live_link(&pool, &b, &theirs).await);
}
/// SEC-055: a sixth try (including after resend) never reaches the provider.
async fn exhausted(pool: PgPool, resend: bool) {
    let a = picked(&pool, false).await;
    let verify = Verify::default();
    let clock = Arc::new(ManualClock::new(now()));
    let app = clocked_link_app(&pool, verify.clone(), clock.clone());
    let path = link(&pool, &a, false).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre");
    assert_eq!(link_post(&app, &path, &jar, "").await.0, 200);
    for n in 0..5 {
        if n == 3 && resend {
            link_post(&app, &path, &jar, "").await;
        }
        assert_ne!(link_post(&app, &path, &jar, "&code=000000").await.0, 303);
    }
    if resend {
        clock.advance(SignedDuration::from_mins(3));
        expect_wait(&app, &path, &jar).await;
        assert_eq!(verify.sends.load(Ordering::SeqCst), 2);
    }
    let (status, session) = link_post(&app, &path, &jar, &format!("&code={RIGHT}")).await;
    assert_eq!(
        (verify.checks.load(Ordering::SeqCst), status == 303, session),
        (5, false, false)
    );
    assert!(live_link(&pool, &a, &path).await);
    if resend {
        // The refused resend must not extend the original ten-minute window.
        clock.advance(SignedDuration::from_mins(8));
        assert_eq!(link_post(&app, &path, &jar, "").await, (200, false));
        assert_eq!(verify.sends.load(Ordering::SeqCst), 3);
    }
}
/// SEC-055: local five-try limit even with permissive provider.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_link_five_tries(pool: PgPool) {
    exhausted(pool, false).await;
}
/// SEC-055: resending must not reset the live challenge's tries.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_link_resend_five_tries(pool: PgPool) {
    exhausted(pool, true).await;
}
/// SEC-026: an expired link cannot check a code or start a session.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_expired_link(pool: PgPool) {
    let a = picked(&pool, false).await;
    let verify = Verify::default();
    let app = link_app(&pool, verify.clone());
    let path = link(&pool, &a, true).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre");
    let (status, session) = link_post(&app, &path, &jar, &format!("&code={RIGHT}")).await;
    assert_ne!(status, 303);
    assert!(!session);
    assert_eq!(verify.checks.load(Ordering::SeqCst), 0);
}
/// SEC-055: a local challenge can expire even when its link remains live.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_expired_challenge(pool: PgPool) {
    let a = picked(&pool, false).await;
    let verify = Verify::default();
    let clock = Arc::new(ManualClock::new(now()));
    let app = clocked_link_app(&pool, verify.clone(), clock.clone());
    let path = link(&pool, &a, false).await;
    let jar = ensure_pre_session(CookieJar::new()).expect("pre");
    assert_eq!(link_post(&app, &path, &jar, "").await.0, 200);
    clock.advance(SignedDuration::from_mins(11));
    let (status, session) = link_post(&app, &path, &jar, &format!("&code={RIGHT}")).await;
    assert_ne!(status, 303);
    assert!(!session);
    assert_eq!(verify.checks.load(Ordering::SeqCst), 0);
    assert!(live_link(&pool, &a, &path).await);
}

/// SEC-055: local press cap survives a resend even if Verify would accept the next try.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_press_five_tries_and_resend(pool: PgPool) {
    let a = picked(&pool, false).await;
    shared(&pool, &a).await;
    let verify = Verify::default();
    let c = coded_confirm(&pool, verify.clone());
    let path = format!("{}/code", a.path());
    assert_eq!(
        send(&c.app, (&Method::POST, &path), &a.jar, "")
            .await
            .status,
        200
    );
    for n in 0..5 {
        if n == 3 {
            assert_eq!(
                send(&c.app, (&Method::POST, &path), &a.jar, "")
                    .await
                    .status,
                200
            );
        }
        let body = format!("{}&code=000000", press("pm_card_visa"));
        send(&c.app, (&Method::POST, &a.path()), &a.jar, &body).await;
    }
    expect_wait(&c.app, &path, &a.jar).await;
    let body = format!("{}&code={RIGHT}", press("pm_card_visa"));
    send(&c.app, (&Method::POST, &a.path()), &a.jar, &body).await;
    assert_eq!(verify.sends.load(Ordering::SeqCst), 2);
    assert_eq!(verify.checks.load(Ordering::SeqCst), 5);
    assert_eq!(c.confirms(), 0);
    assert!(!has_terms(&pool, &a).await);
}

/// SEC-055: a used local press challenge cannot reach Verify a second time.
#[sqlx::test(migrator = "MIGRATOR")]
async fn p02_press_replay(pool: PgPool) {
    let a = picked(&pool, false).await;
    shared(&pool, &a).await;
    let verify = Verify::default();
    let c = coded_confirm(&pool, verify.clone());
    let path = format!("{}/code", a.path());
    assert_eq!(
        send(&c.app, (&Method::POST, &path), &a.jar, "")
            .await
            .status,
        200
    );
    let body = format!("{}&code={RIGHT}", press("pm_card_visa"));
    send(&c.app, (&Method::POST, &a.path()), &a.jar, &body).await;
    assert!(has_terms(&pool, &a).await);
    assert_eq!(verify.checks.load(Ordering::SeqCst), 1);
    let charged = c.confirms();
    let replay = format!("{}&code={RIGHT}", press("pm_card_visa"));
    send(&c.app, (&Method::POST, &a.path()), &a.jar, &replay).await;
    assert_eq!(verify.checks.load(Ordering::SeqCst), 1);
    assert_eq!(c.confirms(), charged);
}

#[path = "support/confirm_post.rs"]
mod confirm_post;
use confirm_post::with_terms;

/// L-0233: the same guidance is rendered for both Confirm purposes.
async fn expect_wait(app: &Router, path: &str, jar: &CookieJar) {
    let req = request((&Method::POST, path), jar, "");
    let response = app.clone().oneshot(req).await.expect("resend");
    assert_eq!(response.status(), 200);
    let body = axum::body::to_bytes(response.into_body(), 128 * 1024)
        .await
        .expect("page");
    let html = std::str::from_utf8(&body).expect("html");
    assert!(html.contains("Wait 10 minutes before asking for a new code."));
    assert!(!html.contains("Type it below."));
}
