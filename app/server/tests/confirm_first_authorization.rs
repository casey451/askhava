//! The served Confirm press records a new business's first card authorization (T567; FEE-007,
//! FEE-015, FEE-036; D-6725).
//!
//! No test here seeds a `payments.card_authorization` row: a business with none presses Confirm
//! (paid, or $0 for a free first win) and the press itself stores one row holding the
//! `AUTHORIZATION_TEXT` the page renders, at the version of the terms in force; a later press adds
//! none; after a fee-mode switch the old pick ends as before and a new pick's press stores the new
//! version; a Stripe customer failure stores nothing and charges nothing. Every name, phone, key
//! and ID is fake.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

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
    PaymentsAdapter, TwilioConfig,
};
use laftly_businesses::api::{AccountStatus, Checks, Event, SignUpForm, add_owner, apply, sign_up};
use laftly_core::api::{ClientIpPolicy, Guarded, MIGRATOR, ManualClock, Settings, SystemClock};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{JobStart, Opened, TextIn, begin_job, receive_text};
use laftly_jobs::api::{JobStatus, move_to, record_job_facts};
use laftly_licensing::api::{
    ClassMap, DailyCheck, Holder, Job, LicenseKind, arizona_day, check_license, import_roc_list,
};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    AUTHORIZATION_TEXT, FeeMode, IntentStripe, StripeAccount, StripeWebhook, fee_terms_in_force,
    switch_fee_mode,
};
use laftly_picks::api::{PagePick, page_pick};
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
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-t567";

fn now() -> Timestamp {
    Timestamp::now()
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x71), &key(0x72), &url).expect("vault")
}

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
    TwilioConfig::from_settings(&settings, pairs)
        .expect("pool")
        .pool()
        .clone()
}

/// A Stripe that counts PaymentIntent confirms; with `down`, customer creation fails.
#[derive(Default)]
struct FakeStripe {
    confirms: AtomicUsize,
    down: bool,
}

fn intent(id: &str, state: &str) -> PaymentIntent {
    PaymentIntent {
        id: id.to_owned(),
        status: state.to_owned(),
        amount: 2500,
        currency: "usd".to_owned(),
        customer: "cus_fake567".to_owned(),
        metadata: IntentMetadata {
            pick_id: String::new(),
        },
        livemode: Some(false),
        latest_charge: (state == "succeeded").then(|| "ch_fake567".to_owned()),
    }
}

impl PaymentsAdapter for FakeStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        if self.down {
            return Err(AdapterError::NotSent);
        }
        Ok(format!("cus_fake{}", Uuid::new_v4().simple()))
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        Ok(intent(id, "succeeded"))
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

impl IntentStripe for FakeStripe {
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        Ok(format!("pi_fake{}", pick.replace('-', "")))
    }

    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        id: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        self.confirms.fetch_add(1, Ordering::SeqCst);
        Ok(intent(id, "succeeded"))
    }
}

/// The fake confirm through the counting Stripe; no bank approval.
struct FakeApproval(Arc<StripeWebhook<FakeStripe, PickReleaser>>);

impl ApprovalSecret for FakeApproval {
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        card: &'a str,
    ) -> SecretAnswer<'a> {
        Box::pin(async move { Ok((self.0.stripe.confirm_intent(key, intent, card).await?, None)) })
    }
}

/// The served Confirm routes and the Stripe whose confirms the test reads.
struct Served {
    app: Router,
    hooks: Arc<StripeWebhook<FakeStripe, PickReleaser>>,
}

impl Served {
    fn confirms(&self) -> usize {
        self.hooks.stripe.confirms.load(Ordering::SeqCst)
    }
}

fn served(pool: &PgPool, launch: Timestamp, down: bool) -> Served {
    let none: [(String, String); 0] = [];
    let clock = Arc::new(ManualClock::new(now()));
    let hooks = Arc::new(StripeWebhook {
        pool: pool.clone(),
        stripe: FakeStripe {
            down,
            ..FakeStripe::default()
        },
        secret: SecretString::from("whsec_fake_t567"),
        account: StripeAccount {
            live: false,
            account: "acct_fake567".to_owned(),
        },
        mode: AdapterMode::StandIn,
        stand_in_host: IpAddr::V4(Ipv4Addr::LOCALHOST),
        client_ip: ClientIpPolicy::from_pairs(none).expect("policy"),
        clock: clock.clone(),
        sink: PickReleaser::new(pool.clone(), vault(), masked(), clock),
    });
    let settings = ConfirmSettings {
        publishable_key: "pk_test_fake567".to_owned(),
        launch,
        secret: SecretString::from(ID_SECRET),
    };
    let route = ConfirmRoute {
        hooks: Arc::clone(&hooks),
        settings: Some(settings),
        approval: Arc::new(FakeApproval(Arc::clone(&hooks))),
    };
    let app = confirm_routes(route).layer(from_fn(security_headers));
    Served { app, hooks }
}

/// A same-site request by `jar`'s person; `body` is the form fields after the CSRF token.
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
        .header(header::ACCEPT, "text/html")
        .body(Body::from(format!("csrf={csrf}{body}")))
        .expect("request");
    let peer = SocketAddr::from(([203, 0, 113, 9], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// The answer's body text.
async fn send(
    app: &Router,
    (method, path): (&Method, &str),
    jar: &CookieJar,
    body: &str,
) -> String {
    let request = request((method, path), jar, body);
    let response = app.clone().oneshot(request).await.expect("answer");
    let bytes = to_bytes(response.into_body(), 1 << 22).await.expect("body");
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The owner's one sign-in address; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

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
    headers.insert(header::COOKIE, cookies.join("; ").parse().expect("cookies"));
    CookieJar::from_headers(&headers)
}

/// A fake phone no earlier call in this program gave: a random one can come twice in one test.
fn next_phone() -> SecretString {
    static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 10_000;
    SecretString::from(format!("+1928555{n:04}"))
}

/// Her fake contact and AC request, its job opened by `begin_job`.
async fn her_job(db: &mut PgConnection) -> Uuid {
    let new = NewContact {
        name: Some(SecretString::from("Dana Testperson")),
        phone: Some(next_phone()),
        email: None,
        address: Some(SecretString::from("100 Example Way, Lake Havasu City")),
        onsite_contact: None,
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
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
    let handled = receive_text(db, &secret, &text, IntakeSettings::default()).await;
    let conversation = handled.expect("request").conversation.expect("open");
    let start = JobStart {
        conversation,
        words: "my ac is out",
        emergency: false,
        trade: "hvac",
        at: now(),
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    job
}

/// The card offer of an AC job in Lake Havasu City to `business`.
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

/// A new job quoted $325 firm by `business` (a $25 fee, FEE-005) and her page pick of it.
async fn pick_of(pool: &PgPool, business: Uuid) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let job = her_job(&mut db).await;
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
    let mut tx = pool.begin().await.expect("tx");
    let made = page_pick(&mut tx, (job, false), 1, Actor::System, now()).await;
    tx.commit().await.expect("commit");
    let PagePick::Picked(pick) = made.expect("pick") else {
        panic!("no pick")
    };
    pick
}

/// A new eligible business (with `signup`, signed up for hvac repair: its join date, FEE-010; else
/// with no Stripe customer), its signed-in owner's jar, and no card authorization row.
async fn business(pool: &PgPool, signup: bool) -> (Uuid, CookieJar) {
    let mailbox = Uuid::new_v4();
    let business = if signup {
        let form = SignUpForm {
            categories: vec!["hvac_repair".to_owned()],
            mailbox_id: Some(mailbox),
            heard_from: None,
            g_code: None,
        };
        let stripe = (&FakeStripe::default(), &SecretString::from(ID_SECRET));
        let up = sign_up(
            pool,
            stripe,
            ClassMap::shipped().expect("map"),
            &form,
            now(),
        )
        .await;
        up.expect("signed up").business
    } else {
        let mut db = pool.acquire().await.expect("db");
        laftly_businesses::api::create(&mut db, false, now())
            .await
            .expect("business")
    };
    let mut db = pool.acquire().await.expect("db");
    add_owner(&mut db, business, mailbox, now())
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let to = apply(&mut db, business, Event::Checked(ok), Actor::System, now()).await;
    to.expect("active");
    let list = "license_number,class,status,issued_on\nROC900567,R-39,Active,2016-01-01\n";
    import_roc_list(&mut db, arizona_day(now()), list)
        .await
        .expect("ROC list");
    let check = check_license(&mut db, business, "ROC900567").await;
    assert_eq!(check.expect("license check"), DailyCheck::Active);
    let jar = signed_in(pool, SignInAddress { business, mailbox }).await;
    (business, jar)
}

/// The business's stored card authorizations: `(version, text)`, in version order. Read through
/// the `query_to_xml` helper other server tests use for a table another module owns (TD-SEC-10:
/// no query macro here names that schema); base64 keeps the text free of XML escaping.
async fn rows(pool: &PgPool, business: Uuid) -> Vec<(i32, String)> {
    let sql = format!(
        "SELECT encode(convert_to(coalesce(json_agg(json_build_array(version, text) \
         ORDER BY version)::text, '[]'), 'UTF8'), 'base64') AS v \
         FROM payments.card_authorization WHERE business_id = '{business}'"
    );
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await
    .expect("rows");
    let packed: String = v.split_whitespace().collect();
    let json = STANDARD.decode(packed).expect("base64");
    serde_json::from_slice(&json).expect("rows json")
}

/// The version of the fee terms in force.
async fn version(pool: &PgPool) -> i32 {
    let mut db = pool.acquire().await.expect("db");
    let terms = fee_terms_in_force(&mut db).await.expect("terms");
    terms.authorization_version()
}

fn path(pick: Uuid) -> String {
    format!("/b/picks/{pick}/confirm")
}

fn press(card: &str) -> String {
    with_terms(format!("&press={}&payment_method={card}", Uuid::new_v4()))
}

/// The page shows the text the press stores; the template escapes `'`.
fn shows_text(page: &str) -> bool {
    page.contains(&AUTHORIZATION_TEXT.replace('\'', "&#39;"))
}

fn a_year_ago() -> Timestamp {
    now() - SignedDuration::from_hours(24 * 400)
}

/// FEE-015, FEE-036, D-6725: a new business's paid press is charged and stores exactly one row
/// with the page's text byte for byte at the terms' version; its next pick's press adds none.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_new_business_paid_press_records_the_shown_authorization_once(pool: PgPool) {
    let (business, jar) = business(&pool, false).await;
    let pick = pick_of(&pool, business).await;
    let s = served(&pool, a_year_ago(), false);
    let page = send(&s.app, (&Method::GET, &path(pick)), &jar, "").await;
    assert!(
        page.contains("Confirm and pay $25") && shows_text(&page),
        "{page}"
    );
    assert!(rows(&pool, business).await.is_empty(), "nothing seeded");
    let first = send(
        &s.app,
        (&Method::POST, &path(pick)),
        &jar,
        &press("pm_card_visa"),
    )
    .await;
    assert!(
        !first.contains("\"ended\"") && !first.contains("try_later"),
        "{first}"
    );
    assert_eq!(s.confirms(), 1, "charged");
    let one = vec![(version(&pool).await, AUTHORIZATION_TEXT.to_owned())];
    assert_eq!(rows(&pool, business).await, one);
    let next = pick_of(&pool, business).await;
    send(&s.app, (&Method::GET, &path(next)), &jar, "").await;
    send(
        &s.app,
        (&Method::POST, &path(next)),
        &jar,
        &press("pm_card_visa"),
    )
    .await;
    assert_eq!(s.confirms(), 2, "the next pick is charged too");
    assert_eq!(rows(&pool, business).await, one, "no second row");
}

/// FEE-036, FEE-010: a new business's $0 free first win is confirmed by "Confirm" alone and stores
/// one authorization row.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_free_first_win_press_is_confirmed_with_one_row(pool: PgPool) {
    let (business, jar) = business(&pool, true).await;
    let pick = pick_of(&pool, business).await;
    let s = served(&pool, now() - SignedDuration::from_hours(24), false);
    let page = send(&s.app, (&Method::GET, &path(pick)), &jar, "").await;
    assert!(
        page.contains(">Confirm</button>") && shows_text(&page),
        "{page}"
    );
    let pressed = send(&s.app, (&Method::POST, &path(pick)), &jar, &press("")).await;
    assert!(pressed.contains("\"confirmed\""), "{pressed}");
    assert_eq!(s.confirms(), 0);
    let one = vec![(version(&pool).await, AUTHORIZATION_TEXT.to_owned())];
    assert_eq!(rows(&pool, business).await, one);
}

/// FEE-007, D-3722: after a fee-mode switch the old pick's press ends as before, storing nothing;
/// a new pick's press stores one row at the new version.
#[sqlx::test(migrator = "MIGRATOR")]
async fn after_a_mode_switch_only_a_new_pick_records_the_new_version(pool: PgPool) {
    let (business, jar) = business(&pool, false).await;
    let old = pick_of(&pool, business).await;
    let s = served(&pool, a_year_ago(), false);
    let before = version(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    let switched = switch_fee_mode(&mut db, Uuid::new_v4(), FeeMode::Flat).await;
    switched.expect("switched");
    drop(db);
    send(&s.app, (&Method::GET, &path(old)), &jar, "").await;
    let ended = send(
        &s.app,
        (&Method::POST, &path(old)),
        &jar,
        &press("pm_card_visa"),
    )
    .await;
    assert!(ended.contains("fee terms changed"), "{ended}");
    assert_eq!((s.confirms(), rows(&pool, business).await.len()), (0, 0));
    let new = pick_of(&pool, business).await;
    send(&s.app, (&Method::GET, &path(new)), &jar, "").await;
    send(
        &s.app,
        (&Method::POST, &path(new)),
        &jar,
        &press("pm_card_visa"),
    )
    .await;
    let after = version(&pool).await;
    assert_ne!(after, before);
    assert_eq!(s.confirms(), 1);
    let one = vec![(after, AUTHORIZATION_TEXT.to_owned())];
    assert_eq!(rows(&pool, business).await, one);
}

/// FEE-015, D-6725: with no Stripe customer and Stripe down, the press answers "try later",
/// stores no authorization and charges nothing.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_stripe_customer_failure_records_and_charges_nothing(pool: PgPool) {
    let (business, jar) = business(&pool, false).await;
    let pick = pick_of(&pool, business).await;
    let s = served(&pool, a_year_ago(), true);
    let pressed = send(
        &s.app,
        (&Method::POST, &path(pick)),
        &jar,
        &press("pm_card_visa"),
    )
    .await;
    assert!(pressed.contains("\"try_later\""), "{pressed}");
    assert_eq!((s.confirms(), rows(&pool, business).await.len()), (0, 0));
    let free = send(&s.app, (&Method::POST, &path(pick)), &jar, &press("")).await;
    assert!(free.contains("\"try_later\""), "{free}");
    assert!(rows(&pool, business).await.is_empty());
}

#[path = "support/confirm_post.rs"]
mod confirm_post;
use confirm_post::with_terms;
