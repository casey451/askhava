//! T929 / M01; TD-FEE-08, FEE-011, FEE-014, FEE-036; D-6225, D-151, D-1422.
//! Real Confirm route with an in-process T928-shaped fake Stripe (no network), fake data only.
//! The late review flag is one `payments.shared_card_free_win` `ops.alert` about the business
//! whose card save matched another winner's card (T929, D-6265).

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use askhava_adapters::api::{
    AdapterError, AdapterMode, CardFacts, CardRead, Charge, ConfirmedIntent, IdempotencyKey,
    IntentMetadata, PaymentIntent, PaymentsAdapter, SetUpIntent,
};
use askhava_businesses::api::{
    Acting, Checks, EmailCheckError, EntityValues, Event, SignUpForm, add_owner, apply,
    hand_entity_keys, record_session_step_up, sign_up,
};
use askhava_core::api::{ClientIpPolicy, Guarded, MIGRATOR, SystemClock};
use askhava_intake::api::rules::{Inbound, Settings as IntakeSettings};
use askhava_intake::api::{Answer as TextAnswer, TextIn, receive_text, record_answer};
use askhava_integration::log_capture;
use askhava_jobs::api::{JobStatus, create, move_to, record_job_facts};
use askhava_licensing::api::{
    ClassMap, DailyCheck, Holder, Job, LicenseKind, arizona_day, check_license, import_roc_list,
};
use askhava_ops::api::Actor;
use askhava_payments::api::{
    AUTHORIZATION_TEXT, BusinessId, EntityKey, EntityKind, FreeWinError, IntentStripe, Releasable,
    ReleaseError, ReleaseSink, StripeAccount, StripeWebhook, accept_authorization,
    fee_terms_in_force, record_card_fingerprint,
};
use askhava_picks::api::{PagePick, page_pick};
use askhava_portals::api::{
    Answer, ApprovalSecret, ConfirmRoute, ConfirmSettings, CookieJar, PortalsError,
    SIGNIN_LINK_ROUTE, SIGNIN_ROUTE, SecretAnswer, SignIn, SignInAddress, SignInMail,
    confirm_routes, csrf_token, current_session, ensure_pre_session, signin_post, signin_request,
};
use askhava_privacy::api::{NewContact, Vault, store_contact};
use askhava_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, QuoteForm, QuoteRules, Submitted, parse_quote,
    send_cards, submit_quote,
};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-t929";
const SHARED: &str = "fakeFingerprintShared929";
const OTHER: &str = "fakeFingerprintOther929";
const PM_A: &str = "pm_A";
const PM_B: &str = "pm_B";
const PM_C: &str = "pm_C";
static PHONE: AtomicUsize = AtomicUsize::new(0);

/// Route clock, matching T541's current-day ROC fixture.
fn now() -> Timestamp {
    Timestamp::now()
}

/// No external release; the real route still writes the payment decision.
struct Sink;
impl ReleaseSink for Sink {
    /// Accept the real release proof without sending messages.
    async fn release(&self, _: Releasable) -> Result<(), ReleaseError> {
        Ok(())
    }
}

/// In-process fake Stripe state, shaped like T928's promised card reads; no network.
#[derive(Default)]
struct Wire {
    intents: Mutex<HashMap<String, PaymentIntent>>,
    charges: Mutex<HashMap<String, String>>,
    setups: AtomicUsize,
    paid: AtomicUsize,
}

/// The fake Stripe the payments code and the Confirm route reach; fake IDs only.
#[derive(Clone, Default)]
struct FakeStripe {
    wire: Arc<Wire>,
}

/// Distinct method IDs share a fingerprint only for the two same-card vectors.
fn fingerprint(pm: &str) -> &'static str {
    match pm {
        PM_A | PM_B => SHARED,
        PM_C => OTHER,
        _ => panic!("unknown fake method"),
    }
}

impl FakeStripe {
    /// Open an intent keeping the actual amount, customer and pick metadata.
    fn open(&self, customer: &str, amount: u32, pick: &str) -> PaymentIntent {
        let id = format!("pi_{}", Uuid::new_v4().simple());
        let intent = PaymentIntent {
            id: id.clone(),
            status: "requires_payment_method".to_owned(),
            amount: i64::from(amount),
            currency: "usd".to_owned(),
            customer: customer.to_owned(),
            metadata: IntentMetadata {
                pick_id: pick.to_owned(),
            },
            livemode: Some(false),
            latest_charge: None,
        };
        let mut intents = self.wire.intents.lock().expect("intents");
        intents.insert(id, intent.clone());
        intent
    }

    /// Successful charge, unique ID and the actual method attached to the intent.
    fn charge(&self, id: &str, pm: &str) -> PaymentIntent {
        let mut intents = self.wire.intents.lock().expect("intents");
        let intent = intents.get_mut(id).expect("intent");
        let charge = format!("ch_{}", Uuid::new_v4().simple());
        let mut charges = self.wire.charges.lock().expect("charges");
        charges.insert(charge.clone(), pm.to_owned());
        intent.status = "succeeded".to_owned();
        intent.latest_charge = Some(charge);
        self.wire.paid.fetch_add(1, Ordering::SeqCst);
        intent.clone()
    }

    /// The card read of a `pm_…` or of a charge's method, with its fingerprint.
    fn card_read(&self, id: &str) -> CardRead {
        let pm = if id.starts_with("pm_") {
            id.to_owned()
        } else {
            self.wire.charges.lock().expect("charges")[id].clone()
        };
        let facts = CardFacts {
            method_type: "card".to_owned(),
            brand: "visa".to_owned(),
            last4: "4242".to_owned(),
        };
        let fingerprint = Some(SecretString::from(fingerprint(&pm)));
        CardRead { facts, fingerprint }
    }
}

impl PaymentsAdapter for FakeStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok(format!("cus_{}", Uuid::new_v4().simple()))
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        charge: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Ok(self.open(charge.customer, charge.amount_cents, charge.pick_id))
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        Ok(self.wire.intents.lock().expect("intents")[id].clone())
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

impl IntentStripe for FakeStripe {
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        customer: &str,
        amount_cents: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        Ok(self.open(customer, amount_cents, pick).id)
    }

    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        id: &str,
        pm: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        Ok(self.charge(id, pm))
    }
}

/// The Confirm route's Stripe calls; no fabricated CardFacts field.
impl ApprovalSecret for FakeStripe {
    /// On-session confirmation; a succeeded intent carries no client secret.
    fn confirm_keeping_secret<'a>(
        &'a self,
        _: &'a IdempotencyKey,
        id: &'a str,
        pm: &'a str,
    ) -> SecretAnswer<'a> {
        let intent = self.charge(id, pm);
        Box::pin(async move { Ok((intent, None)) })
    }
    /// Saving confirmation naming the charged `pm_…`.
    fn confirm_saving<'a>(
        &'a self,
        _: &'a IdempotencyKey,
        id: &'a str,
        pm: &'a str,
    ) -> Answer<'a, ConfirmedIntent> {
        let intent = self.charge(id, pm);
        let payment_method = Some(pm.to_owned());
        Box::pin(async move {
            Ok(ConfirmedIntent {
                intent,
                client_secret: None,
                payment_method,
            })
        })
    }
    /// Card read without the fingerprint.
    fn read_card<'a>(&'a self, id: &'a str) -> Answer<'a, CardFacts> {
        let read = self.card_read(id);
        Box::pin(async move { Ok(read.facts) })
    }
    /// Card read with the fingerprint, as server's `StripeApproval` (T929).
    fn read_card_with_fingerprint<'a>(&'a self, id: &'a str) -> Answer<'a, CardRead> {
        let read = self.card_read(id);
        Box::pin(async move { Ok(read) })
    }
    /// Zero-dollar SetupIntent: saves a card without charging or consuming a free win.
    fn set_up_card<'a>(
        &'a self,
        _: &'a IdempotencyKey,
        _: &'a [(&'a str, &'a str)],
        pm: &'a str,
    ) -> Answer<'a, SetUpIntent> {
        self.wire.setups.fetch_add(1, Ordering::SeqCst);
        let payment_method = Some(pm.to_owned());
        Box::pin(async move {
            Ok(SetUpIntent {
                status: "succeeded".to_owned(),
                payment_method,
            })
        })
    }
}

/// One test's fake Stripe and its recorded state.
struct Server {
    stripe: FakeStripe,
    wire: Arc<Wire>,
}

/// A fresh fake Stripe for one test.
async fn server() -> Server {
    let stripe = FakeStripe::default();
    let wire = Arc::clone(&stripe.wire);
    Server { stripe, wire }
}

/// Real Confirm routes, same wiring as T541 with the in-process fake Stripe.
fn route(pool: &PgPool, stripe: &FakeStripe) -> Router {
    let none: [(String, String); 0] = [];
    let hooks = Arc::new(StripeWebhook {
        pool: pool.clone(),
        stripe: stripe.clone(),
        secret: SecretString::from("whsec_fake929"),
        account: StripeAccount {
            live: false,
            account: "acct_fake929".to_owned(),
        },
        mode: AdapterMode::StandIn,
        stand_in_host: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        client_ip: ClientIpPolicy::from_pairs(none).expect("policy"),
        clock: Arc::new(SystemClock),
        sink: Sink,
    });
    confirm_routes(ConfirmRoute {
        hooks,
        settings: Some(ConfirmSettings {
            publishable_key: "pk_test_fake929".to_owned(),
            launch: now() - SignedDuration::from_hours(24),
            secret: SecretString::from(ID_SECRET),
        }),
        approval: Arc::new(stripe.clone()),
    })
}

/// A same-site form post (or `GET` with an empty `body`) by `jar`'s person.
fn request((method, path): (&Method, &str), jar: &CookieJar, body: &str) -> Request<Body> {
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let csrf = csrf_token(jar).unwrap_or_default();
    let mut request = Request::builder()
        .method(method.clone())
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "same-origin")
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header(header::ACCEPT, "application/json")
        .body(Body::from(format!("csrf={csrf}{body}")))
        .expect("request");
    let peer = std::net::SocketAddr::from(([203, 0, 113, 41], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// The status and body of `p`'s press with `body` after the CSRF token.
async fn press(app: &Router, p: &Picked, body: &str) -> (u16, String) {
    let path = format!("/b/picks/{}/confirm", p.pick);
    let request = request((&Method::POST, &path), &p.jar, &with_terms(body.to_owned()));
    let response = app.clone().oneshot(request).await.expect("answer");
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 1 << 22).await.expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

/// Ticked.
fn ticked(card: &str) -> String {
    format!(
        "&press={}&payment_method={card}&save_card=yes",
        Uuid::new_v4()
    )
}

/// The owner's one sign-in address; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    /// Addresses.
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

    /// Send link.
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

/// `to`'s person signed in through `portals`' emailed link.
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
        "&email=person%40example.invalid",
    );
    app.clone().oneshot(asked).await.expect("asked");
    let token = mail
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = format!("/b/sign-in/{}", token.expect("a link emailed"));
    let response = app
        .oneshot(request((&Method::POST, &path), &jar, ""))
        .await
        .expect("signed in");
    let cookies: Vec<&str> = (response.headers().get_all(header::SET_COOKIE).iter())
        .filter_map(|v| v.to_str().ok()?.split(';').next())
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, cookies.join("; ").parse().expect("cookies"));
    CookieJar::from_headers(&headers)
}

/// Vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x41), &key(0x42), &url).expect("vault")
}

/// Her contact and request naming `job` (fake data).
async fn her_request(pool: &PgPool, job: Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let new = NewContact {
        name: Some(SecretString::from("Zelda Testperson")),
        phone: Some(SecretString::from(format!(
            "+1928555{:04}",
            100 + PHONE.fetch_add(1, Ordering::SeqCst) % 100
        ))),
        email: None,
        address: Some(SecretString::from("12 Test St, Lake Havasu City")),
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
    let answer = TextAnswer {
        conversation,
        question: "job.hvac.p0",
        options: Some(&[(code.as_str(), "fakejob")]),
        words: "fakejob",
        reply: (Uuid::new_v4(), now()),
    };
    record_answer(&mut db, &answer).await.expect("job named");
}

/// The hvac card for `business` in Lake Havasu City.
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
    let to = CardBusiness {
        id: business,
        status: askhava_businesses::api::AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    };
    let job = CardJob {
        towns: vec![town],
        candidates: vec![job],
        text: String::new(),
    };
    (job, to)
}

/// A $325 firm quote by `business`, so the fee fixed at the pick is $25 (FEE-005).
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

/// SEC-038, D-5314: records that `by` passed a Verify code at `at` in the session of `jar`.
async fn stepped_up(
    db: &mut PgConnection,
    (by, jar): (Acting, &CookieJar),
    at: Timestamp,
) -> Result<(), EmailCheckError> {
    let signed = current_session(db, jar, now()).await.expect("read");
    let id = signed.expect("signed in").id();
    record_session_step_up(db, by, id, at).await
}

/// A business, its owner signed in and her pick of its quote, the authorization accepted.
struct Picked {
    business: Uuid,
    owner: Uuid,
    pick: Uuid,
    job: Uuid,
    jar: CookieJar,
}

/// The business's ROC license on today's list and its four distinct (or shared-owner) keys.
async fn licensed_keys(db: &mut PgConnection, id: Uuid, n: u8, shared_owner: bool) {
    let secret = SecretString::from(ID_SECRET);
    let roc = format!("ROC90003{n}");
    let list = "license_number,class,status,issued_on\nROC900031,R-39,Active,2016-01-01\nROC900032,R-39,Active,2016-01-01\n";
    import_roc_list(db, arizona_day(now()), list)
        .await
        .expect("list");
    assert_eq!(
        check_license(db, id, &roc).await.expect("license"),
        DailyCheck::Active
    );
    let city = format!("fake city entity {n}");
    let contact = SecretString::from(format!("owner{n}@example.invalid"));
    let name = SecretString::from(if shared_owner {
        "Zelda Shared".to_owned()
    } else {
        format!("Zelda Owner {n}")
    });
    hand_entity_keys(
        &mut *db,
        &secret,
        id,
        &EntityValues {
            roc: Some(&roc),
            city_entity: Some(&city),
            identity_contact: Some(&contact),
            owner_name: Some(&name),
        },
    )
    .await
    .expect("keys");
}

/// Sign-up fixture; real entity key handoff with distinct values for each business.
async fn business(
    pool: &PgPool,
    stripe: &FakeStripe,
    n: u8,
    shared_owner: bool,
) -> (Uuid, Uuid, Uuid) {
    let secret = SecretString::from(ID_SECRET);
    let mailbox = Uuid::new_v4();
    let form = SignUpForm {
        categories: vec!["hvac_repair".to_owned()],
        mailbox_id: Some(mailbox),
        heard_from: None,
        g_code: None,
    };
    let id = sign_up(
        pool,
        (stripe, &secret),
        ClassMap::shipped().expect("map"),
        &form,
        now(),
    )
    .await
    .expect("signup")
    .business;
    let mut db = pool.acquire().await.expect("db");
    let owner = add_owner(&mut db, id, mailbox, now()).await.expect("owner");
    apply(
        &mut db,
        id,
        Event::Checked(Checks {
            code_done: true,
            match_passed: true,
            flagged: false,
        }),
        Actor::System,
        now(),
    )
    .await
    .expect("active");
    licensed_keys(&mut db, id, n, shared_owner).await;
    let terms = fee_terms_in_force(&mut db).await.expect("terms");
    accept_authorization(&mut db, BusinessId(id), terms, AUTHORIZATION_TEXT, now())
        .await
        .expect("authorization");
    (id, owner, mailbox)
}

/// Use the normal quote and pick, with a test-only fee-free catalog flag for an earlier $0 job.
async fn picked(pool: &PgPool, account: (Uuid, Uuid, Uuid), free: bool) -> Picked {
    let (business, owner, mailbox) = account;
    let job = quoted(pool, business).await;
    her_request(pool, job).await;
    let mut tx = pool.begin().await.expect("tx");
    if free {
        // Local catalog fixture, not an app change: resolves through the real fee-at-pick path.
        let changed = sqlx::query("UPDATE catalog.job_type SET fee_free = true WHERE name = 'AC not cooling' AND category_id = (SELECT id FROM catalog.category WHERE code = 'hvac_repair')").execute(&mut *tx).await.expect("fee-free fixture");
        assert_eq!(changed.rows_affected(), 1);
    }
    let PagePick::Picked(pick) = page_pick(&mut tx, (job, false), 1, Actor::System, now())
        .await
        .expect("pick")
    else {
        panic!("expected pick")
    };
    if free {
        sqlx::query("UPDATE catalog.job_type SET fee_free = false WHERE name = 'AC not cooling' AND category_id = (SELECT id FROM catalog.category WHERE code = 'hvac_repair')").execute(&mut *tx).await.expect("restore fixture");
    }
    tx.commit().await.expect("commit");
    let jar = signed_in(pool, SignInAddress { business, mailbox }).await;
    Picked {
        business,
        owner,
        pick,
        job,
        jar,
    }
}

/// Durable ledger result for this job/business; no assertion exposes a Stripe identifier.
async fn ledger(pool: &PgPool, p: &Picked) -> Vec<(String, i64)> {
    sqlx::query_as("SELECT kind, amount_cents FROM payments.ledger_entry WHERE job_id = $1 AND business_id = $2 ORDER BY seq")
        .bind(p.job).bind(p.business).fetch_all(pool).await.expect("ledger")
}

/// Read the fingerprint digests, not a card's plaintext.
async fn fingerprints(pool: &PgPool, business: Uuid) -> Vec<String> {
    sqlx::query_scalar("SELECT digest FROM payments.entity_key WHERE business_id = $1 AND kind = 'card-fingerprint' ORDER BY digest")
        .bind(business).fetch_all(pool).await.expect("entity keys")
}

/// Expected keyed digest from the already-public entity key API.
fn digest(fp: &str) -> String {
    EntityKey::new(
        &SecretString::from(ID_SECRET),
        EntityKind::CardFingerprint,
        fp,
    )
    .expect("key")
    .digest()
    .to_owned()
}

/// Assert a real saved card exists (setup must not depend on the newly required fingerprint).
async fn save(pool: &PgPool, app: &Router, p: &Picked, pm: &str) {
    let (status, reply) = press(app, p, &ticked(pm)).await;
    assert_eq!(status, 200);
    assert!(
        reply.contains("saved for next time")
            || (reply.contains("as soon as Stripe confirms it.")
                && !reply.contains("couldn't save")),
        "card save response"
    );
    let found: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM payments.payment_method WHERE business_id = $1 AND stripe_payment_method_id = $2)")
        .bind(p.business).bind(pm).fetch_one(pool).await.expect("method");
    assert!(found, "method saved");
}

/// Confirm a pick, with a payment method only when the test supplies one.
async fn confirm(app: &Router, p: &Picked, pm: Option<&str>) {
    let mut body = format!("&press={}", Uuid::new_v4());
    if let Some(pm) = pm {
        body.push_str(&format!("&payment_method={pm}"));
    }
    assert_eq!(press(app, p, &body).await.0, 200);
}

/// Confirm ledger kind and amount, without sensitive response or log content.
async fn expect_ledger(pool: &PgPool, p: &Picked, kind: &str, amount: i64) {
    assert_eq!(ledger(pool, p).await, vec![(kind.to_owned(), amount)]);
}

/// Assert claim belongs to the business which actually received the free win.
async fn claim(pool: &PgPool, fp: &str) -> Option<Uuid> {
    sqlx::query_scalar("SELECT business_id FROM payments.free_win_claim WHERE kind = 'card-fingerprint' AND digest = $1")
        .bind(digest(fp)).fetch_optional(pool).await.expect("claim")
}

/// The same fingerprint on two independently saved methods yields one free win and one $25 charge.
#[sqlx::test(migrator = "MIGRATOR")]
/// Td fee 08 same card only one free win.
async fn td_fee_08_same_card_only_one_free_win(pool: PgPool) {
    let s = server().await;
    let a = business(&pool, &s.stripe, 1, false).await;
    let b = business(&pool, &s.stripe, 2, false).await;
    let app = route(&pool, &s.stripe);
    let logs = log_capture::start();
    for (account, pm) in [(a, PM_A), (b, PM_B)] {
        let first = picked(&pool, account, true).await;
        save(&pool, &app, &first, pm).await;
        expect_ledger(&pool, &first, "fee-free-job-type", 0).await;
    }
    let one = picked(&pool, a, false).await;
    let two = picked(&pool, b, false).await;
    confirm(&app, &one, Some(PM_A)).await;
    confirm(&app, &two, Some(PM_B)).await;
    expect_ledger(&pool, &one, "free-first-win", 0).await;
    expect_ledger(&pool, &two, "charge", 2500).await;
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 1);
    assert!(
        fingerprints(&pool, a.0).await == [digest(SHARED)],
        "A keyed digest"
    );
    assert!(
        fingerprints(&pool, b.0).await == [digest(SHARED)],
        "B keyed digest"
    );
    assert_eq!(claim(&pool, SHARED).await, Some(a.0));
    let wins: Vec<(Uuid, i64)> =
        sqlx::query_as("SELECT business_id, waived_cents FROM payments.free_win")
            .fetch_all(&pool)
            .await
            .expect("wins");
    assert_eq!(wins, [(a.0, 2500)]);
    clean_logs(&logs);
}

/// Distinct cards are allowed; same last four does not mean shared card.
#[sqlx::test(migrator = "MIGRATOR")]
/// Td fee 08 distinct cards each get win.
async fn td_fee_08_distinct_cards_each_get_win(pool: PgPool) {
    let s = server().await;
    let app = route(&pool, &s.stripe);
    for (n, pm, fp) in [(1, PM_A, SHARED), (2, PM_C, OTHER)] {
        let a = business(&pool, &s.stripe, n, false).await;
        let first = picked(&pool, a, true).await;
        save(&pool, &app, &first, pm).await;
        let next = picked(&pool, a, false).await;
        confirm(&app, &next, None).await;
        expect_ledger(&pool, &next, "free-first-win", 0).await;
        assert!(
            fingerprints(&pool, a.0).await == [digest(fp)],
            "keyed digest"
        );
        assert_eq!(claim(&pool, fp).await, Some(a.0));
    }
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 0);
}

/// FEE-036 revised ruling: no card required, but a shared owner key still blocks the next win.
#[sqlx::test(migrator = "MIGRATOR")]
/// Td fee 08 no card confirm and other keys still gate.
async fn td_fee_08_no_card_confirm_and_other_keys_still_gate(pool: PgPool) {
    let s = server().await;
    let app = route(&pool, &s.stripe);
    let a = business(&pool, &s.stripe, 1, true).await;
    let b = business(&pool, &s.stripe, 2, true).await;
    let one = picked(&pool, a, false).await;
    let two = picked(&pool, b, false).await;
    confirm(&app, &one, None).await;
    expect_ledger(&pool, &one, "free-first-win", 0).await;
    confirm(&app, &two, None).await;
    assert!(
        ledger(&pool, &two).await.is_empty(),
        "no card and no second waiver"
    );
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 0);
    assert_eq!(s.wire.setups.load(Ordering::SeqCst), 0);
    assert!(fingerprints(&pool, a.0).await.is_empty());
    assert!(fingerprints(&pool, b.0).await.is_empty());
    let claims: Vec<Uuid> = sqlx::query_scalar(
        "SELECT business_id FROM payments.free_win_claim WHERE kind = 'owner-name'",
    )
    .fetch_all(&pool)
    .await
    .expect("owner claim");
    assert_eq!(claims, [a.0]);
    let cards: i64 = sqlx::query_scalar("SELECT count(*) FROM payments.payment_method")
        .fetch_one(&pool)
        .await
        .expect("cards");
    assert_eq!(cards, 0);
    confirm(&app, &two, Some(PM_C)).await;
    expect_ledger(&pool, &two, "charge", 2500).await;
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 1);
    assert!(
        fingerprints(&pool, b.0).await.is_empty(),
        "unticked payment saves no key"
    );
}

/// A late card match is recorded and must not retroactively bill either prior win.
#[sqlx::test(migrator = "MIGRATOR")]
/// Td fee 08 late shared card records without charge.
async fn td_fee_08_late_shared_card_records_without_charge(pool: PgPool) {
    let s = server().await;
    let app = route(&pool, &s.stripe);
    let a = business(&pool, &s.stripe, 1, false).await;
    let b = business(&pool, &s.stripe, 2, false).await;
    let one = picked(&pool, a, false).await;
    let two = picked(&pool, b, false).await;
    confirm(&app, &one, None).await;
    confirm(&app, &two, None).await;
    let first = picked(&pool, a, true).await;
    let second = picked(&pool, b, true).await;
    let logs = log_capture::start();
    save(&pool, &app, &first, PM_A).await;
    save(&pool, &app, &second, PM_B).await;
    assert!(fingerprints(&pool, a.0).await == [digest(SHARED)], "A key");
    assert!(fingerprints(&pool, b.0).await == [digest(SHARED)], "B key");
    assert_eq!(claim(&pool, SHARED).await, Some(a.0));
    expect_ledger(&pool, &one, "free-first-win", 0).await;
    expect_ledger(&pool, &two, "free-first-win", 0).await;
    expect_ledger(&pool, &first, "fee-free-job-type", 0).await;
    expect_ledger(&pool, &second, "fee-free-job-type", 0).await;
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 0);
    let flagged: Vec<(String, Uuid)> = sqlx::query_as("SELECT subject_kind, subject_id FROM ops.alert WHERE kind = 'payments.shared_card_free_win'")
        .fetch_all(&pool).await.expect("review alert");
    assert_eq!(
        flagged,
        [("businesses.business".to_owned(), b.0)],
        "one review flag"
    );
    let mut db = pool.acquire().await.expect("db");
    let (secret, again) = (SecretString::from(ID_SECRET), SecretString::from(SHARED));
    let again = record_card_fingerprint(&mut db, &secret, BusinessId(b.0), &again).await;
    assert_eq!(again, Ok(true), "still a match");
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.alert WHERE kind = 'payments.shared_card_free_win'",
    )
    .fetch_one(&pool)
    .await
    .expect("alerts");
    assert_eq!(open, 1, "one open review flag, not one per save");
    clean_logs(&logs);
}

/// Changed card after Verify step-up records its new key and retains the historical key.
#[sqlx::test(migrator = "MIGRATOR")]
/// Td fee 08 changed card records new and keeps old key.
async fn td_fee_08_changed_card_records_new_and_keeps_old_key(pool: PgPool) {
    let s = server().await;
    let app = route(&pool, &s.stripe);
    let a = business(&pool, &s.stripe, 1, false).await;
    let first = picked(&pool, a, true).await;
    save(&pool, &app, &first, PM_A).await;
    let next = picked(&pool, a, true).await;
    let mut db = pool.acquire().await.expect("db");
    let by = Acting {
        business: next.business,
        member: next.owner,
    };
    stepped_up(
        &mut db,
        (by, &next.jar),
        now() - SignedDuration::from_secs(1),
    )
    .await
    .expect("step up");
    drop(db);
    let logs = log_capture::start();
    save(&pool, &app, &next, PM_C).await;
    let mut want = vec![digest(SHARED), digest(OTHER)];
    want.sort();
    assert!(
        fingerprints(&pool, a.0).await == want,
        "historical and new keys"
    );
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 0);
    clean_logs(&logs);
}

/// Paid Confirm uses the charge's trusted fingerprint, not the posted method or last four.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_fee_08_paid_new_card_records_charge_fingerprint(pool: PgPool) {
    let s = server().await;
    let app = route(&pool, &s.stripe);
    let a = business(&pool, &s.stripe, 1, false).await;
    let first = picked(&pool, a, false).await;
    confirm(&app, &first, None).await;
    expect_ledger(&pool, &first, "free-first-win", 0).await;
    let next = picked(&pool, a, false).await;
    let logs = log_capture::start();
    save(&pool, &app, &next, PM_A).await;
    expect_ledger(&pool, &next, "charge", 2500).await;
    assert!(
        fingerprints(&pool, a.0).await == [digest(SHARED)],
        "charge fingerprint digest"
    );
    assert_eq!(claim(&pool, SHARED).await, Some(a.0));
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 1);
    clean_logs(&logs);
}

/// Paid card change, following a free win, must record the replacement's charge fingerprint.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_fee_08_paid_change_records_charge_fingerprint(pool: PgPool) {
    let s = server().await;
    let app = route(&pool, &s.stripe);
    let a = business(&pool, &s.stripe, 1, false).await;
    let first = picked(&pool, a, false).await;
    save(&pool, &app, &first, PM_A).await;
    expect_ledger(&pool, &first, "free-first-win", 0).await;
    let next = picked(&pool, a, false).await;
    let mut db = pool.acquire().await.expect("db");
    let by = Acting {
        business: next.business,
        member: next.owner,
    };
    stepped_up(
        &mut db,
        (by, &next.jar),
        now() - SignedDuration::from_secs(1),
    )
    .await
    .expect("step up");
    drop(db);
    let logs = log_capture::start();
    save(&pool, &app, &next, PM_C).await;
    expect_ledger(&pool, &next, "charge", 2500).await;
    let mut want = vec![digest(SHARED), digest(OTHER)];
    want.sort();
    assert!(
        fingerprints(&pool, a.0).await == want,
        "historical and new keys"
    );
    assert_eq!(claim(&pool, OTHER).await, Some(a.0));
    assert_eq!(s.wire.paid.load(Ordering::SeqCst), 1);
    clean_logs(&logs);
}

/// The record call itself: a blank fingerprint writes nothing; a business with no win is never
/// flagged, and its recorded key then blocks its own free first win (FEE-011, D-6225).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_fee_08_record_card_fingerprint_edges(pool: PgPool) {
    let s = server().await;
    let app = route(&pool, &s.stripe);
    let a = business(&pool, &s.stripe, 1, false).await;
    let b = business(&pool, &s.stripe, 2, false).await;
    let secret = SecretString::from(ID_SECRET);
    let shared = SecretString::from(SHARED);
    let mut db = pool.acquire().await.expect("db");
    let blank = SecretString::from(" ");
    let blank = record_card_fingerprint(&mut db, &secret, BusinessId(b.0), &blank).await;
    assert_eq!(blank, Err(FreeWinError::EmptyKey));
    assert!(
        fingerprints(&pool, b.0).await.is_empty(),
        "blank writes nothing"
    );
    let one = picked(&pool, a, false).await;
    confirm(&app, &one, None).await;
    let lone = record_card_fingerprint(&mut db, &secret, BusinessId(a.0), &shared).await;
    assert_eq!(lone, Ok(false), "no other business has the card");
    let unwon = record_card_fingerprint(&mut db, &secret, BusinessId(b.0), &shared).await;
    assert_eq!(unwon, Ok(false), "only a winner is flagged");
    let two = picked(&pool, b, false).await;
    confirm(&app, &two, None).await;
    assert!(ledger(&pool, &two).await.is_empty(), "no second waiver");
    let alerts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.alert WHERE kind = 'payments.shared_card_free_win'",
    )
    .fetch_one(&pool)
    .await
    .expect("alerts");
    assert_eq!(alerts, 0);
}

/// No raw fingerprint, payment method, or digest in captured log fields.
fn clean_logs(logs: &log_capture::Capture) {
    let all = logs.all();
    for value in [
        SHARED.to_owned(),
        OTHER.to_owned(),
        PM_A.to_owned(),
        PM_B.to_owned(),
        PM_C.to_owned(),
        digest(SHARED),
        digest(OTHER),
    ] {
        assert!(
            !all.contains(&value),
            "sensitive card identifier in captured logs"
        );
    }
}

#[path = "../../../app/server/tests/support/confirm_post.rs"]
mod confirm_post;
use confirm_post::with_terms;
