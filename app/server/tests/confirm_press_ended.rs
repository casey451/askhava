//! T746 — FEE-021, FEE-020, PICK-044; TD-FEE-24, TD-FEE-56; D-6040, D-6117.
//! Real served Confirm handlers, production PickReleaser, fake data only.
//! BLOCKED: full build_router with a fake IntentStripe; RouterParts only accepts the concrete
//! StripePayments adapter. This is the existing confirm_route.rs generic served-route harness.
//! Adapter callbacks impose deterministic ordering, with no sleeps or timing assumptions.
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::middleware::from_fn;
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, AdapterMode, Charge, IdempotencyKey, IntentMetadata, MaskedPool, PaymentIntent,
    PaymentsAdapter, StripePayments, TwilioConfig,
};
use laftly_businesses::api::{AccountStatus, Checks, Event, add_owner, apply};
use laftly_core::api::{
    Claimed, ClientIpPolicy, Guarded, MIGRATOR, ManualClock, Settings, WorkerId, claim,
};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{Answer, TextIn, receive_text, record_answer};
use laftly_jobs::api::{JobStatus, create, current, move_to, record_job_facts};
use laftly_licensing::api::{
    ClassMap, DailyCheck, Holder, Job, LicenseKind, arizona_day, check_license, import_roc_list,
};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    AUTHORIZATION_TEXT, BusinessId, CardFixWindow, ChargeError, IntentStripe, LATE_KIND,
    LATE_SUCCESS_ALERT, PickNow, Press, StripeAccount, StripeWebhook, accept_authorization,
    card_fix_window, end_pick_intent, ensure_customer, fee_terms_in_force, open_intent, pick_fee,
};
use laftly_picks::api::{PagePick, PendingEnd, end_pending, page_pick};
use laftly_portals::api::{
    ApprovalSecret, ConfirmRoute, ConfirmSettings, CookieJar, PortalsError, SIGNIN_LINK_ROUTE,
    SIGNIN_ROUTE, SecretAnswer, SignIn, SignInAddress, SignInMail, confirm_routes, csrf_token,
    ensure_pre_session, security_headers, signin_post, signin_request,
};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use laftly_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, Submitted, parse_quote,
    send_cards, submit_quote,
};
use laftly_server::release_sink::PickReleaser;
use laftly_server::{RouterParts, build_router};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use tower::ServiceExt;
const HOST: &str = "laftly.test";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-t746-money";

/// 22:00 Arizona fixture time for both the route and sign-in. Read once, so a test that runs
/// across 5 p.m. in Arizona, when the UTC day changes, keeps one time (D-7661).
fn now() -> Timestamp {
    static NOW: OnceLock<Timestamp> = OnceLock::new();
    *NOW.get_or_init(|| {
        // 05:00 UTC is 22:00 in Arizona, on the preceding local day.
        let seconds = Timestamp::now().as_second();
        Timestamp::from_second(seconds.div_euclid(86_400) * 86_400 + 18_000).expect("fixture time")
    })
}

/// Fake vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x61), &key(0x62), &url).expect("vault")
}

/// Fake masked-number pool.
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

/// A fake intent for the known fixed $25 fee.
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

/// Production sink and fake Stripe on a manual clock.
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

/// Drive the served route and require a successful HTTP response.
async fn send(
    app: &Router,
    (method, path): (&Method, &str),
    jar: &CookieJar,
    body: &str,
) -> String {
    let response = app
        .clone()
        .oneshot(request((method, path), jar, body))
        .await
        .expect("answer");
    assert_eq!(response.status().as_u16(), 200, "served Confirm response");
    let bytes = to_bytes(response.into_body(), 1 << 22).await.expect("body");
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The owner's one sign-in address; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    /// Return the fixture mailbox.
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

    /// Capture the fake sign-in link.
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
    let app = SignIn::new_link_only_for_tests(
        pool.clone(),
        Arc::new(ManualClock::new(now())),
        Arc::clone(&mail),
    )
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
async fn her_request(pool: &PgPool, job: Uuid) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let new = NewContact {
        name: Some(SecretString::from("Zelda Fakename")),
        phone: Some(SecretString::from("+19285550185")),
        email: Some(SecretString::from("zelda@example.invalid")),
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

/// The eligible HVAC card fixture.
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
async fn quoted(pool: &PgPool, business: Uuid, emergency: bool) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, now(), emergency, Actor::System)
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

/// Every queued task, claimed once.
async fn tasks(pool: &PgPool) -> Vec<Claimed> {
    let owner = WorkerId::new(pool).await.expect("worker");
    let later = now() + SignedDuration::from_hours(24 * 30);
    let claimed = claim(pool, owner, later, SignedDuration::from_secs(60), 1000).await;
    claimed.expect("claim")
}

/// The tasks of `kind` naming `pick` in their payload.
fn naming(tasks: &[Claimed], kind: &str, pick: Uuid) -> usize {
    let pick = pick.to_string();
    let named = |t: &&Claimed| t.kind == kind && t.payload.to_string().contains(&pick);
    tasks.iter().filter(named).count()
}

/// The POST fields of a unique press.
fn press(card: &str) -> String {
    with_terms(format!("&press={}&payment_method={card}", Uuid::new_v4()))
}

/// The deterministic ordering to enforce inside the fake Stripe call.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    Open,
    EndBeforeStore,
    EndAfterStore,
    EndBeforeStoreError,
    Decline,
}

/// A real waiting pick, its job and the signed-in business.
struct Picked {
    job: Uuid,
    pick: Uuid,
    jar: CookieJar,
}

impl Picked {
    /// Actual Confirm endpoint.
    fn path(&self) -> String {
        format!("/b/picks/{}/confirm", self.pick)
    }
}

/// Seed an active, licensed owner and a charged pick; emergency is the real job flag.
async fn picked(pool: &PgPool, emergency: bool) -> Picked {
    let mailbox = Uuid::new_v4();
    let mut db = pool.acquire().await.expect("db");
    let business = laftly_businesses::api::create(&mut db, false, now())
        .await
        .expect("business");
    add_owner(&mut db, business, mailbox, now())
        .await
        .expect("owner");
    eligible(&mut db, business, now()).await;
    drop(db);
    let job = quoted(pool, business, emergency).await;
    her_request(pool, job).await;
    let mut tx = pool.begin().await.expect("tx");
    let made = page_pick(&mut tx, (job, false), 1, Actor::System, now())
        .await
        .expect("pick");
    tx.commit().await.expect("commit");
    let PagePick::Picked(pick) = made else {
        panic!("pick expected")
    };
    let stripe = FakeStripe::new(pool, (job, pick), Order::Open);
    ensure_customer(
        pool,
        &stripe,
        &SecretString::from(ID_SECRET),
        BusinessId(business),
    )
    .await
    .expect("customer");
    let mut db = pool.acquire().await.expect("db");
    let terms = fee_terms_in_force(&mut db).await.expect("terms");
    accept_authorization(
        &mut db,
        BusinessId(business),
        terms,
        AUTHORIZATION_TEXT,
        now(),
    )
    .await
    .expect("authorization");
    drop(db);
    let jar = signed_in(pool, SignInAddress { business, mailbox }).await;
    Picked { job, pick, jar }
}

/// Observe the pick's intent without leaving a mutation: the public end API in a rolled-back tx.
async fn intent_open(pool: &PgPool, pick: Uuid) -> bool {
    let mut tx = pool.begin().await.expect("tx");
    let open = end_pick_intent(&mut tx, pick, now()).await.expect("intent");
    tx.rollback().await.expect("rollback");
    open
}

/// D-6305, D-6417: the stored `payments.pick_intent.emergency` flag is read here through its one
/// effect, the card-fix window `card_fix_window` gives after a decline (`payments` reads that
/// column alone to pick the clock); TD-SEC-10 keeps another module's schema out of this file's SQL.
/// The intent is stored once (`ON CONFLICT DO NOTHING`), so with one create a GET-first window is
/// the GET's stored flag.
async fn stored_window(pool: &PgPool, pick: Uuid) -> Timestamp {
    let mut db = pool.acquire().await.expect("db");
    let CardFixWindow::Running(due) = card_fix_window(&mut db, pick).await.expect("window") else {
        panic!("running window expected")
    };
    due
}

/// Real close order: final job then its pending-pick end, committed before Stripe returns.
async fn finish_job(pool: &PgPool, (job, pick): (Uuid, Uuid)) {
    let mut tx = pool.begin().await.expect("close tx");
    let status = current(&mut tx, job).await.expect("job").status;
    let moved = move_to(
        &mut tx,
        job,
        (status, JobStatus::Cancelled),
        now(),
        Actor::System,
    )
    .await
    .expect("final");
    assert!(moved.applied().is_some(), "job must move to final");
    end_pending(
        &mut tx,
        (pick, job),
        PendingEnd::JobFinal,
        (Actor::System, now()),
    )
    .await
    .expect("end pick");
    tx.commit().await.expect("close committed");
}

/// Fake Stripe holds the exact callback boundary and counts creates and confirms.
struct FakeStripe {
    pool: PgPool,
    ids: (Uuid, Uuid),
    order: Order,
    creates: AtomicUsize,
    confirms: AtomicUsize,
}

impl FakeStripe {
    /// New fake with no calls yet.
    fn new(pool: &PgPool, ids: (Uuid, Uuid), order: Order) -> Self {
        Self {
            pool: pool.clone(),
            ids,
            order,
            creates: AtomicUsize::new(0),
            confirms: AtomicUsize::new(0),
        }
    }
}

impl PaymentsAdapter for FakeStripe {
    /// Return a unique fake customer ID.
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok(format!("cus_fake{}", Uuid::new_v4().simple()))
    }

    /// The direct charge API is not the Confirm path.
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    /// A repeat read returns the same terminal state.
    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        Ok(intent(
            id,
            if self.order == Order::Decline {
                "requires_payment_method"
            } else {
                "succeeded"
            },
        ))
    }

    /// Refund work must be queued; this test does not run the worker.
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

impl IntentStripe for FakeStripe {
    /// End in the gap after the press, before the intent is stored, when requested.
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        self.creates.fetch_add(1, Ordering::SeqCst);
        assert_eq!(Uuid::parse_str(pick).expect("pick id"), self.ids.1);
        if matches!(
            self.order,
            Order::EndBeforeStore | Order::EndBeforeStoreError
        ) {
            assert!(
                !intent_open(&self.pool, self.ids.1).await,
                "intent stored before create returned"
            );
            finish_job(&self.pool, self.ids).await;
            if self.order == Order::EndBeforeStoreError {
                return Err(AdapterError::NotSent);
            }
        }
        Ok(format!("pi_fake{}", self.ids.1.simple()))
    }

    /// End in the other order: intent already stored, success not yet recorded.
    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        id: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        self.confirms.fetch_add(1, Ordering::SeqCst);
        if self.order == Order::EndAfterStore {
            assert!(
                intent_open(&self.pool, self.ids.1).await,
                "missing stored intent"
            );
            finish_job(&self.pool, self.ids).await;
        }
        let state = if self.order == Order::Decline {
            "requires_payment_method"
        } else {
            "succeeded"
        };
        Ok(intent(id, state))
    }
}

/// Approval adapter delegates to the same fake, as the production catcher's public seam expects.
struct FakeApproval(Arc<StripeWebhook<FakeStripe, PickReleaser>>);

impl ApprovalSecret for FakeApproval {
    /// Return the fake's confirmation result; no bank secret in these cases.
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        card: &'a str,
    ) -> SecretAnswer<'a> {
        Box::pin(async move { Ok((self.0.stripe.confirm_intent(key, intent, card).await?, None)) })
    }
}

/// The actual portal Confirm routes, middleware, sink and injectable adapter.
fn served(
    pool: &PgPool,
    p: &Picked,
    order: Order,
) -> (Router, Arc<StripeWebhook<FakeStripe, PickReleaser>>) {
    let hooks = hooks(pool, FakeStripe::new(pool, (p.job, p.pick), order));
    let settings = ConfirmSettings {
        publishable_key: "pk_test_fake746".to_owned(),
        launch: now() - SignedDuration::from_hours(24 * 400),
        secret: SecretString::from(ID_SECRET),
    };
    let route = ConfirmRoute {
        hooks: hooks.clone(),
        settings: Some(settings),
        approval: Arc::new(FakeApproval(hooks.clone())),
    };
    (
        confirm_routes(route).layer(from_fn(security_headers)),
        hooks,
    )
}

/// Run the payment without a preceding GET so the first intent is opened by POST itself.
async fn ended_order(pool: &PgPool, order: Order) {
    let p = picked(pool, false).await;
    let (app, hooks) = served(pool, &p, order);
    let body = press("pm_card_visa");
    send(&app, (&Method::POST, &p.path()), &p.jar, &body).await;
    assert_eq!(hooks.stripe.creates.load(Ordering::SeqCst), 1);
    assert_eq!(
        hooks.stripe.confirms.load(Ordering::SeqCst),
        1,
        "success must reach recorder"
    );
    assert!(
        !intent_open(pool, p.pick).await,
        "intent left open on ended pick"
    );
    // Replaying the same press cannot produce another charge or refund.
    send(&app, (&Method::POST, &p.path()), &p.jar, &body).await;
    assert_eq!(hooks.stripe.confirms.load(Ordering::SeqCst), 1);
    assert_eq!(
        naming(&tasks(pool).await, LATE_KIND, p.pick),
        1,
        "one late-success refund task"
    );
    let mut db = pool.acquire().await.expect("db");
    let status = current(&mut db, p.job).await.expect("job").status;
    let cancelled = JobStatus::Cancelled.code();
    assert_eq!(status.code(), cancelled);
    let alerts = laftly_ops::api::waiting_alerts(&mut db)
        .await
        .expect("alerts");
    assert_eq!(alerts.iter().filter(|a| a.subject.kind == LATE_SUCCESS_ALERT
        && a.subject.subject_id == Some(p.pick)).count(), 1, "one late-success alert");
}

/// D-6040(a): the close precedes PaymentIntent storage, then Stripe succeeds.
#[sqlx::test(migrator = "MIGRATOR")]
async fn ended_during_create_refunds_late_success_exactly_once(pool: PgPool) {
    ended_order(&pool, Order::EndBeforeStore).await;
}

/// TD-FEE-56: the other ordering, after intent storage but before recording success.
#[sqlx::test(migrator = "MIGRATOR")]
async fn ended_after_intent_store_refunds_late_success_exactly_once(pool: PgPool) {
    ended_order(&pool, Order::EndAfterStore).await;
}

/// D-6040(a) error path: a close followed by a create refusal leaves no intent or refund.
#[sqlx::test(migrator = "MIGRATOR")]
async fn ended_during_failed_create_has_no_late_refund(pool: PgPool) {
    let p = picked(&pool, false).await;
    let (app, hooks) = served(&pool, &p, Order::EndBeforeStoreError);
    send(
        &app,
        (&Method::POST, &p.path()),
        &p.jar,
        &press("pm_card_visa"),
    )
    .await;
    assert_eq!(hooks.stripe.creates.load(Ordering::SeqCst), 1);
    assert_eq!(hooks.stripe.confirms.load(Ordering::SeqCst), 0);
    assert!(!intent_open(&pool, p.pick).await);
    assert_eq!(naming(&tasks(&pool).await, LATE_KIND, p.pick), 0);
}

/// D-6040(a) negative control: open pick is not ended, and no late-success refund is queued.
#[sqlx::test(migrator = "MIGRATOR")]
async fn open_pick_success_leaves_intent_open_and_no_late_refund(pool: PgPool) {
    let p = picked(&pool, false).await;
    let (app, hooks) = served(&pool, &p, Order::Open);
    send(
        &app,
        (&Method::POST, &p.path()),
        &p.jar,
        &press("pm_card_visa"),
    )
    .await;
    assert_eq!(hooks.stripe.confirms.load(Ordering::SeqCst), 1);
    assert!(intent_open(&pool, p.pick).await);
    assert_eq!(naming(&tasks(&pool).await, LATE_KIND, p.pick), 0);
}

/// Observe the decline window via the public payment reader, not a mocked clock calculation.
async fn decline_window(pool: &PgPool, emergency: bool, get_first: bool) -> Timestamp {
    let p = picked(pool, emergency).await;
    let (app, hooks) = served(pool, &p, Order::Decline);
    if get_first {
        let page = send(&app, (&Method::GET, &p.path()), &p.jar, "").await;
        assert!(page.contains("<h2>Card</h2>"));
        assert_eq!(hooks.stripe.creates.load(Ordering::SeqCst), 1);
        assert!(intent_open(pool, p.pick).await);
    }
    let reply = send(
        &app,
        (&Method::POST, &p.path()),
        &p.jar,
        &press("pm_card_visa"),
    )
    .await;
    assert!(reply.contains("declined"));
    assert_eq!(hooks.stripe.creates.load(Ordering::SeqCst), 1);
    assert_eq!(hooks.stripe.confirms.load(Ordering::SeqCst), 1);
    stored_window(pool, p.pick).await
}

/// TD-FEE-24 and PICK-044: POST-created emergency intent gets 60 wall-clock minutes at 22:00.
#[sqlx::test(migrator = "MIGRATOR")]
async fn emergency_post_decline_uses_wall_clock(pool: PgPool) {
    let due = decline_window(&pool, true, false).await;
    assert_eq!(due, now() + SignedDuration::from_hours(1));
}

/// D-6117 F2: GET-created emergency intent survives POST and still gets 60 clock minutes.
#[sqlx::test(migrator = "MIGRATOR")]
async fn emergency_get_then_post_decline_uses_wall_clock(pool: PgPool) {
    let due = decline_window(&pool, true, true).await;
    assert_eq!(due, now() + SignedDuration::from_hours(1));
}

/// FEE-020 negative control: an ordinary job at 22:00 still uses the business clock (09:00).
#[sqlx::test(migrator = "MIGRATOR")]
async fn ordinary_get_then_post_decline_uses_business_clock(pool: PgPool) {
    let due = decline_window(&pool, false, true).await;
    assert_eq!(due, now() + SignedDuration::from_hours(11));
}

// BLOCKED: direct 95% branch measurement of the not-yet-created picks::press_end helper,
// including missing pick and non-Stripe errors, requires its implementation
// and an agreed public API test seam. No nonexistent API is imported by this draft.

/// FEE-021: a missing pick has no intent to end and is a safe no-op.
#[sqlx::test(migrator = "MIGRATOR")]
async fn missing_pick_is_a_noop(pool: PgPool) {
    let mut tx = pool.begin().await.expect("transaction");
    laftly_picks::api::end_intent_if_ended(&mut tx, Uuid::nil(), now())
        .await
        .expect("missing pick");
    tx.commit().await.expect("commit");
}

/// PICK-044, D-6305: use the production concrete Stripe adapter and the assembled router.
#[sqlx::test(migrator = "MIGRATOR")]
async fn assembled_emergency_get_then_post_stores_wall_clock_flag(pool: PgPool) {
    let p = picked(&pool, true).await;
    let stripe = Router::new()
        .route(
            "/stripe/v1/payment_intents",
            post(|| async {
                axum::Json(serde_json::json!({
                    "id": "pi_fake746", "status": "requires_payment_method",
                    "client_secret": "pi_fake746_secret_fake"
                }))
            }),
        )
        .route(
            "/stripe/v1/payment_intents/pi_fake746/confirm",
            post(|| async {
                axum::Json(serde_json::json!({
                    "id": "pi_fake746", "status": "requires_payment_method",
                    "amount": 2500, "currency": "usd", "customer": "cus_fake261",
                    "metadata": {"pick_id": ""}, "livemode": false
                }))
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener");
    let base = format!("http://{}/stripe", listener.local_addr().expect("address"));
    let server = tokio::spawn(async move { axum::serve(listener, stripe).await.expect("serve") });
    let adapter =
        StripePayments::new(&base, SecretString::from("sk_test_fake746")).expect("Stripe adapter");
    let parts = RouterParts::from((None, None, None, Some(hooks(&pool, adapter))))
        .with_confirm_settings(
            "pk_test_fake746".to_owned(),
            now() - SignedDuration::from_hours(24 * 400),
            SecretString::from(ID_SECRET),
        );
    let app = build_router(pool.clone(), Router::new(), parts);
    let page = send(&app, (&Method::GET, &p.path()), &p.jar, "").await;
    assert!(page.contains("<h2>Card</h2>"));
    assert!(!page.contains("pi_fake746_secret_fake"));
    assert!(
        intent_open(&pool, p.pick).await,
        "the GET stored the intent"
    );
    let reply = send(
        &app,
        (&Method::POST, &p.path()),
        &p.jar,
        &press("pm_card_visa"),
    )
    .await;
    assert!(reply.contains("declined"));
    let due = stored_window(&pool, p.pick).await;
    assert_eq!(due, now() + SignedDuration::from_hours(1));
    server.abort();
}

/// The Stripe of [`a_press_after_the_keys_life_confirms_the_listed_intent`]: it refuses every
/// create, lists one intent of `pick` and confirms it.
fn listing_stripe(pick: Uuid) -> Router {
    let intent = move |state: &str| {
        serde_json::json!({
            "id": "pi_fake620", "status": state, "amount": 2500, "currency": "usd",
            "customer": "cus_fake261", "metadata": {"pick_id": pick.to_string()},
            "livemode": false
        })
    };
    let listed = move || async move {
        let data = [intent("requires_payment_method")];
        axum::Json(serde_json::json!({"object": "list", "data": data, "has_more": false}))
    };
    Router::new()
        .route(
            "/stripe/v1/payment_intents",
            axum::routing::get(listed)
                .post(|| async { axum::http::StatusCode::INTERNAL_SERVER_ERROR }),
        )
        .route(
            "/stripe/v1/payment_intents/pi_fake620/confirm",
            post(move || async move { axum::Json(intent("requires_payment_method")) }),
        )
}

/// FEE-047, D-7671 (Hermes L-0620): a pick whose first create was lost 30 hours ago; the press,
/// through the page's own wrapper of the Stripe client, confirms the intent Stripe lists for the
/// pick and creates none.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_press_after_the_keys_life_confirms_the_listed_intent(pool: PgPool) {
    let p = picked(&pool, false).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener");
    let base = format!("http://{}/stripe", listener.local_addr().expect("address"));
    let stripe = listing_stripe(p.pick);
    let server = tokio::spawn(async move { axum::serve(listener, stripe).await.expect("serve") });
    let adapter =
        StripePayments::new(&base, SecretString::from("sk_test_fake620")).expect("Stripe adapter");
    let mut db = pool.acquire().await.expect("db");
    let fee = pick_fee(&mut db, p.pick).await.expect("read").expect("fee");
    drop(db);
    let first = Press {
        pick: p.pick,
        business: fee.business,
        job: fee.job,
        amount_cents: u32::try_from(fee.cents).expect("cents"),
        payment_method: "",
        press: Uuid::nil(),
        emergency: false,
        now: PickNow::Payable,
    };
    let secret = SecretString::from(ID_SECRET);
    let lost = now() - SignedDuration::from_hours(30);
    let opened = open_intent(&pool, &adapter, &secret, &first, lost).await;
    assert_eq!(opened, Err(ChargeError::Stripe));
    assert!(!intent_open(&pool, p.pick).await);
    let parts = RouterParts::from((None, None, None, Some(hooks(&pool, adapter))))
        .with_confirm_settings(
            "pk_test_fake620".to_owned(),
            now() - SignedDuration::from_hours(24 * 400),
            secret,
        );
    let app = build_router(pool.clone(), Router::new(), parts);
    let card = press("pm_card_visa");
    let reply = send(&app, (&Method::POST, &p.path()), &p.jar, &card).await;
    assert!(reply.contains("declined"), "{reply}");
    assert!(intent_open(&pool, p.pick).await);
    server.abort();
}

#[path = "support/confirm_post.rs"]
mod confirm_post;
use confirm_post::with_terms;
