//! T891, D-6034, D-6039, D-6305, D-5836 (FEE-030, SEC-035): after a 100-day advance of the
//! application clock, the business portal's statement CSV stays on the real Arizona month.
//!
//! The composed router (`build_router_with_clock`) is given a local dual clock whose `now()` is
//! 100 days ahead and whose `real_now()` is system time, as the test-control offset clock is
//! (SEC-035 keeps that clock out of the release build; the portal reads the system clock under
//! D-5955's dual clock). A $25 charge lands through `confirm_and_pay` at the advanced instant:
//! its `charge_evidence.charged_at` is advanced, its ledger row keeps the database's real
//! `recorded_at` (D-6305). A separate synthetic future-dated ledger row, for the same business
//! with its own job and charge identity, sits in the advanced month: it must be absent from the
//! served CSV, so the CSV fails if the portal reads the statement month at the advanced clock.
//! The same file checks the accepted-quote task's `run_at` at the release instant and that the
//! registered session sweep and rate-limit prune cut off at `real_now()`. Fake data only.
//!
//! The layer table lets a test crate depend on modules but not on `laftly-server` (D-736), so
//! the composition root is compiled in place, as `session_sweep.rs` and `purge_sweeps.rs` do
//! (D-2853's exception, logged for this file in D-6357 and D-6350). Function-form `sqlx::query`
//! is used only for the two fixture INSERTs (`portals.business_session` and the synthetic
//! `payments.ledger_entry` row with its explicit `recorded_at`); every read is a query macro.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, AdapterMode, Charge, IdempotencyKey, IntentMetadata, LocalStorage, MaskedPool,
    PaymentIntent, PaymentsAdapter, TwilioConfig,
};
use laftly_businesses::api::{AccountStatus, add_owner};
use laftly_core::api::{
    ClientIpPolicy, Clock, Lease, MIGRATOR, NewTask, Outcome, RATE_LIMIT_PRUNE_KIND, Settings,
    WorkerId, arizona_time, claim, enqueue, rate_limit_hit,
};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{Answer, TextIn, receive_text, record_answer};
use laftly_jobs::api::{JobStatus, create, move_to, record_job_facts};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    BusinessId, ChargeOutcome, IntentStripe, PickNow, Press, STRIPE_WEBHOOK_PATH, Statement,
    StripeAccount, StripeWebhook, business_statement, confirm_and_pay, ensure_customer,
    stripe_webhook_routes,
};
use laftly_picks::api::{ACCEPTED_QUOTE_KIND, ConfirmSettings, PagePick, page_pick};
use laftly_portals::api::{CookieJar, Realm, SESSION_SWEEP_KIND, start_session, statement_csv};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use laftly_quotes::api::{
    CardBusiness, CardJob, Format, OfferTown, Price, Quote, QuoteForm, QuoteRules, Submitted,
    parse_quote, send_cards, submit_quote,
};
use secrecy::SecretString;
use sha2::Sha256;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the composed router and worker registry are called here"
)]
mod server;
use server::offdb_stream::OffDbStream;
use server::release_sink::PickReleaser;
use server::*;
use server::{Hooks as RouterHooks, RouterParts, build_router_with_clock, register_handlers};

const SECRET: &str = "whsec_fake_t891_signing_secret";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key";
const INTENT: &str = "pi_fake891paid";
#[path = "../../../app/server/tests/support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

const ADVANCE: SignedDuration = SignedDuration::from_hours(2400);

/// `now()` fixed at an advanced instant; `real_now()` the system time (D-5836).
struct Advanced(Timestamp);

impl Clock for Advanced {
    fn now(&self) -> Timestamp {
        self.0
    }

    fn real_now(&self) -> Timestamp {
        Timestamp::now()
    }
}

/// The system time in whole seconds, as the database keeps it.
fn real() -> Timestamp {
    Timestamp::from_second(Timestamp::now().as_second()).expect("whole second")
}

/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x59), &key(0x69), &url).expect("vault")
}

/// A masked pool of one fake number.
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

/// The homeowner's fake vault contact and her request naming `job`, at real time.
async fn her_request(pool: &PgPool, job: Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let new = NewContact {
        name: Some(SecretString::from("Dana Testperson")),
        phone: Some(SecretString::from("+19285550190")),
        email: None,
        address: Some(SecretString::from("12 Test St, Lake Havasu City")),
        onsite_contact: None,
    };
    let contact = store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact");
    let inbound = Inbound {
        words: "my sink leaks",
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let text = TextIn {
        inbox_id: Uuid::from_u128(0x891e01),
        contact,
        inbound,
        received_at: real(),
    };
    let secret = SecretString::from(ID_SECRET);
    let handled = receive_text(&mut db, &secret, &text, IntakeSettings::default()).await;
    let conversation = handled
        .expect("request")
        .conversation
        .expect("open request");
    let code = job.simple().to_string();
    let answer = Answer {
        conversation,
        question: "job.plumbing.p0",
        options: Some(&[(code.as_str(), "fakejob")]),
        words: "fakejob",
        reply: (Uuid::from_u128(0x891e10), real()),
    };
    record_answer(&mut db, &answer).await.expect("job named");
}

/// An AC repair job in Lake Havasu City, as matching reads it.
fn card_job() -> CardJob {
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
    CardJob {
        towns: vec![town],
        candidates: vec![job],
        text: String::new(),
    }
}

/// An active, verified R-39 business serving Lake Havasu City that ticked the job type.
fn card_business(id: Uuid) -> CardBusiness {
    CardBusiness {
        id,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    }
}

/// A fake $325 firm quote.
fn quote() -> Quote {
    let form = QuoteForm {
        price: Price::Firm(32_500),
        notes: "Parts and labor included.".to_owned(),
        original: "325 parts and labor included".to_owned(),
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
    parse_quote(form, &rules).expect("quote")
}

/// A job opened, carded to `business` and quoted by it at real time, so it is in Quotes ready.
async fn quoted_job(pool: &PgPool, business: Uuid) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, real(), false, Actor::System)
        .await
        .expect("job");
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let types = ["AC not cooling".to_owned()];
    record_job_facts(&mut db, job, "hvac_repair", &types)
        .await
        .expect("job facts");
    let moved = move_to(
        &mut db,
        job,
        (JobStatus::Intake, JobStatus::Open),
        real(),
        Actor::System,
    );
    assert!(moved.await.is_ok(), "open");
    let map = ClassMap::shipped().expect("the shipped license map");
    let shops = [card_business(business)];
    let sent = send_cards(&mut db, map, job, &card_job(), &shops, real()).await;
    assert_eq!(sent.expect("cards").len(), 1);
    let saved = submit_quote(&mut db, (job, business), &quote(), real()).await;
    assert_eq!(saved.expect("quote"), Submitted::Saved);
    job
}

/// A business, its owner, a quoted job, her request and her page pick, all at real time:
/// `(business, owner, job, pick)`.
async fn picked(pool: &PgPool) -> (Uuid, Uuid, Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let business = laftly_businesses::api::create(&mut db, false, real())
        .await
        .expect("business");
    let person = add_owner(&mut db, business, Uuid::new_v4(), real())
        .await
        .expect("owner");
    drop(db);
    let job = quoted_job(pool, business).await;
    her_request(pool, job).await;
    let mut tx = pool.begin().await.expect("tx");
    let picked = page_pick(&mut tx, (job, false), 1, Actor::System, real()).await;
    tx.commit().await.expect("commit");
    let PagePick::Picked(pick) = picked.expect("pick") else {
        panic!("no new pick")
    };
    (business, person, job, pick)
}

/// A Stripe fake whose intents all succeed for `pick` at $25.
struct FakeStripe {
    pick: Uuid,
}

impl FakeStripe {
    fn succeeded(&self, id: &str) -> PaymentIntent {
        PaymentIntent {
            id: id.to_owned(),
            status: "succeeded".to_owned(),
            amount: 2500,
            currency: "usd".to_owned(),
            customer: "cus_fake891".to_owned(),
            metadata: IntentMetadata {
                pick_id: self.pick.to_string(),
            },
            livemode: Some(false),
            latest_charge: Some(id.replacen("pi_", "ch_", 1)),
        }
    }
}

impl PaymentsAdapter for FakeStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok("cus_fake891".to_owned())
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        Ok(self.succeeded(id))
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
        _: &str,
    ) -> Result<String, AdapterError> {
        Ok(INTENT.to_owned())
    }

    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        intent: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        Ok(self.succeeded(intent))
    }
}

/// FEE-016: the $25 Confirm-and-pay press at `advanced` with the fake Stripe, as T849 lands it.
async fn paid(pool: &PgPool, (business, job, pick): (Uuid, Uuid, Uuid), advanced: Timestamp) {
    let stripe = FakeStripe { pick };
    let secret = SecretString::from(ID_SECRET);
    ensure_customer(pool, &stripe, &secret, BusinessId(business))
        .await
        .expect("customer");
    let press = Press {
        pick,
        business: BusinessId(business),
        job,
        amount_cents: 2500,
        payment_method: "pm_fake891",
        press: Uuid::new_v4(),
        emergency: false,
        now: PickNow::Payable,
    };
    let charged = confirm_and_pay(pool, &stripe, &secret, &press, advanced).await;
    assert!(matches!(
        charged.expect("charge"),
        ChargeOutcome::Succeeded(_)
    ));
}

/// The portal's `this_month` window: Arizona midnight on the first of `at`'s month to `at`.
fn month(at: Timestamp) -> (Timestamp, Timestamp) {
    let local = arizona_time(at);
    let first = local
        .date()
        .first_of_month()
        .to_zoned(local.time_zone().clone());
    (first.expect("month").timestamp(), at)
}

/// A business session for `person` issued at `at`; its cookie jar and session ID.
async fn session(pool: &PgPool, person: Uuid, at: Timestamp) -> (CookieJar, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let login = (Realm::Business, person);
    let life = SignedDuration::from_hours(1);
    let jar = start_session(&mut db, CookieJar::new(), login, life, at)
        .await
        .expect("session");
    let id = sqlx::query_scalar!(
        "SELECT id FROM portals.session WHERE actor_id = $1 AND realm = 'business'",
        person
    )
    .fetch_one(&mut *db)
    .await
    .expect("id");
    (jar, id)
}

/// [`session`] for owner `person` of `business`, bound to the business as sign-in binds it.
async fn signed_in(pool: &PgPool, person: Uuid, business: Uuid) -> (CookieJar, Uuid) {
    let (jar, id) = session(pool, person, real()).await;
    let sql = "INSERT INTO portals.business_session (session_id, business_id) VALUES ($1, $2)";
    let bound = sqlx::query(sql).bind(id).bind(business).execute(pool).await;
    assert_eq!(bound.expect("bound").rows_affected(), 1);
    (jar, id)
}

/// `GET /b/billing/statement.csv` signed in with `jar`, through the composed router on `clock`.
async fn served_csv(pool: &PgPool, jar: &CookieJar, clock: Arc<dyn Clock>) -> String {
    let hooks: RouterHooks = (None, None, None, None);
    let parts = RouterParts::from(hooks).with_vault(Some(vault()));
    let app = build_router_with_clock(pool.clone(), Router::new(), parts, clock);
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let mut req = Request::get("/b/billing/statement.csv")
        .header(header::HOST, "laftly.test")
        .header(header::COOKIE, cookies.join("; "))
        .header("sec-fetch-site", "same-origin")
        .body(Body::empty())
        .expect("request");
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([203, 0, 113, 7], 40000))));
    let response = app.oneshot(req).await.expect("CSV");
    assert_eq!(response.status(), StatusCode::OK);
    let head = |name| {
        response.headers()[name]
            .to_str()
            .expect("header")
            .to_owned()
    };
    assert!(head(header::CACHE_CONTROL).contains("no-store"));
    assert!(head(header::CONTENT_TYPE).starts_with("text/csv"));
    assert!(head(header::CONTENT_DISPOSITION).starts_with("attachment"));
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    String::from_utf8(body.to_vec()).expect("UTF-8")
}

/// D-6305: the charge's evidence is at `advanced`, its ledger row at real database time; returns
/// that row's `recorded_at` in whole seconds.
async fn charge_rows(pool: &PgPool, pick: Uuid, advanced: Timestamp) -> i64 {
    let evidence = sqlx::query_scalar!(
        r#"SELECT floor(extract(epoch FROM charged_at))::bigint AS "s!"
        FROM payments.charge_evidence WHERE pick_id = $1"#,
        pick
    )
    .fetch_one(pool)
    .await
    .expect("charge evidence");
    assert_eq!(evidence, advanced.as_second());
    sqlx::query_scalar!(
        r#"SELECT floor(extract(epoch FROM recorded_at))::bigint AS "s!"
        FROM payments.ledger_entry
        WHERE idempotency_key = $1 AND kind = 'charge' AND amount_cents = 2500"#,
        format!("charge.{pick}")
    )
    .fetch_one(pool)
    .await
    .expect("real-dated ledger row")
}

/// A synthetic $25 charge for `business` on a fresh fake job, recorded at `at` by a direct test
/// INSERT (no ledger, default or database-time change, D-6305); returns its job.
async fn future_charge(pool: &PgPool, business: Uuid, at: Timestamp) -> Uuid {
    let job = Uuid::new_v4();
    let sql = "INSERT INTO payments.ledger_entry (recorded_at, kind, business_id, job_id, \
               amount_cents, stripe_id, idempotency_key) VALUES (to_timestamp($1::float8), \
               'charge', $2, $3, 2500, 'ch_fake891future', $4)";
    let query = sqlx::query(sql)
        .bind(at.as_second() as f64)
        .bind(business)
        .bind(job);
    query
        .bind(format!("t891.future.{job}"))
        .execute(pool)
        .await
        .expect("future row");
    job
}

/// Whether `statement` holds a $25 line on `job`.
fn holds(statement: &Statement, job: Uuid) -> bool {
    statement
        .lines
        .iter()
        .any(|l| l.job == Some(job) && l.amount_cents == 2500)
}

/// FEE-030, BIZ-015, D-6039, D-6305: a session issued at real time, then a 100-day advance and
/// a Confirm at the advanced instant; the served CSV is the ledger's real Arizona month, holding
/// the real-dated charge and not the synthetic row in the advanced month.
#[sqlx::test(migrator = "MIGRATOR")]
async fn statement_csv_stays_on_real_arizona_month_after_100_days(pool: PgPool) {
    clear_of_the_hour().await;
    let (business, person, job, pick) = picked(&pool).await;
    let (jar, id) = signed_in(&pool, person, business).await;
    let advanced = real() + ADVANCE;
    paid(&pool, (business, job, pick), advanced).await;
    let recorded = charge_rows(&pool, pick, advanced).await;
    let future_job = future_charge(&pool, business, month(advanced).0).await;
    let before = Timestamp::now();
    assert_ne!(month(before).0, month(advanced).0);
    assert!(recorded >= month(before).0.as_second() && recorded <= before.as_second());
    let expected = business_statement(&pool, business, month(before))
        .await
        .expect("real");
    assert!(holds(&expected, job) && !holds(&expected, future_job));
    let ahead = month(advanced + SignedDuration::from_secs(1));
    let future = business_statement(&pool, business, ahead)
        .await
        .expect("advanced");
    assert!(holds(&future, future_job) && !holds(&future, job));
    let clock: Arc<dyn Clock> = Arc::new(Advanced(advanced));
    let served = served_csv(&pool, &jar, clock).await;
    assert_eq!(
        month(Timestamp::now()).0,
        month(before).0,
        "month rolled during test; rerun"
    );
    assert_eq!(served, statement_csv(&expected));
    assert_ne!(served, statement_csv(&future));
    let kept = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM portals.session WHERE id = $1"#,
        id
    )
    .fetch_one(&pool)
    .await
    .expect("session");
    assert_eq!(kept, 1);
}

/// One signed fake `payment_intent.succeeded` for `pick`, signed at system time, delivered to
/// Stripe hooks whose `PickReleaser` runs on a clock at `release_at`.
async fn deliver(pool: &PgPool, pick: Uuid, release_at: Timestamp) -> StatusCode {
    let none: [(String, String); 0] = [];
    let clock: Arc<dyn Clock> = Arc::new(Advanced(release_at));
    let sink = PickReleaser::new(pool.clone(), vault(), masked(), Arc::clone(&clock));
    let hooks = Arc::new(StripeWebhook {
        pool: pool.clone(),
        stripe: FakeStripe { pick },
        secret: SecretString::from(SECRET),
        account: StripeAccount {
            live: false,
            account: "acct_fake891".to_owned(),
        },
        mode: AdapterMode::StandIn,
        stand_in_host: IpAddr::V4(Ipv4Addr::LOCALHOST),
        client_ip: ClientIpPolicy::from_pairs(none).expect("policy"),
        clock,
        sink,
    });
    let body = format!(
        r#"{{"id":"evt_fake891","type":"payment_intent.succeeded","livemode":false,"data":{{"object":{{"id":"{INTENT}","metadata":{{"pick_id":"{pick}"}}}}}}}}"#
    );
    let stamp = Timestamp::now().as_second();
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(SECRET.as_bytes()).expect("key");
    mac.update(format!("{stamp}.{body}").as_bytes());
    let sig: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut req = Request::post(STRIPE_WEBHOOK_PATH)
        .header("stripe-signature", format!("t={stamp},v1={sig}"))
        .body(Body::from(body))
        .expect("request");
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 443))));
    stripe_webhook_routes(hooks)
        .oneshot(req)
        .await
        .expect("reply")
        .status()
}

/// PICK-022, D-5836: the pick charged at the advanced instant, released a minute later on the
/// advanced clock, is Connected and its accepted-quote task is due at the release instant.
#[sqlx::test(migrator = "MIGRATOR")]
async fn accepted_quote_task_runs_at_release_instant_after_advance(pool: PgPool) {
    let (business, _, job, pick) = picked(&pool).await;
    let advanced = real() + ADVANCE;
    paid(&pool, (business, job, pick), advanced).await;
    let release_at = advanced + SignedDuration::from_secs(60);
    assert_eq!(deliver(&pool, pick, release_at).await, StatusCode::OK);
    let status = sqlx::query_scalar!(
        r#"SELECT status::text AS "s!" FROM jobs.job WHERE id = $1"#,
        job
    )
    .fetch_one(&pool)
    .await
    .expect("job");
    assert_eq!(status, "connected");
    let rows = sqlx::query_scalar!(
        r#"SELECT floor(extract(epoch FROM run_at))::bigint AS "s!" FROM core.task
        WHERE kind = $1 AND dedupe_key = $2"#,
        ACCEPTED_QUOTE_KIND,
        format!("{ACCEPTED_QUOTE_KIND}.{pick}")
    )
    .fetch_all(&pool)
    .await
    .expect("accepted task");
    assert_eq!(rows, [release_at.as_second()]);
}

/// The registered session sweep and rate-limit prune, queued and claimed at `advanced` and run
/// on the advanced dual clock; each is Done.
async fn sweep(pool: &PgPool, advanced: Timestamp) {
    let clock: Arc<dyn Clock> = Arc::new(Advanced(advanced));
    let stream = Arc::new(OffDbStream {
        storage: LocalStorage::new("file:///tmp/t891-fake-only").expect("storage"),
        id_secret: SecretString::from("fake-t891-secret"),
        clock: Arc::clone(&clock),
        purge_root: None,
    });
    let registry = register_handlers(stream, None, ConfirmSettings::default());
    let mut db = pool.acquire().await.expect("db");
    for kind in [SESSION_SWEEP_KIND, RATE_LIMIT_PRUNE_KIND] {
        let task = NewTask::new(kind, serde_json::json!({}), advanced);
        enqueue(&mut db, &task).await.expect("enqueue");
    }
    drop(db);
    let owner = WorkerId::new(pool).await.expect("worker");
    let tasks = claim(pool, owner, advanced, Lease::WORKER.length, 100)
        .await
        .expect("claim");
    for kind in [SESSION_SWEEP_KIND, RATE_LIMIT_PRUNE_KIND] {
        let task = tasks
            .iter()
            .find(|t| t.kind == kind)
            .expect("claimed")
            .clone();
        let ran = registry
            .run(pool, clock.as_ref(), owner, task, Lease::WORKER)
            .await;
        assert_eq!(ran.expect("run"), Outcome::Done);
    }
}

/// SEC-004, D-5836: after a 100-day advance the registered sweep and prune keep a session and a
/// rate-limit window issued at real time (cutoff `real_now()`) and drop 40-day-old controls.
#[sqlx::test(migrator = "MIGRATOR")]
async fn registered_sweep_and_prune_keep_real_rows_after_advance(pool: PgPool) {
    let now = real();
    let old = now - SignedDuration::from_hours(24 * 40);
    let (_, live_id) = session(&pool, Uuid::new_v4(), now).await;
    let (_, old_id) = session(&pool, Uuid::new_v4(), old).await;
    let window = SignedDuration::from_hours(1);
    rate_limit_hit(&pool, "t891-fresh", now, window, 5)
        .await
        .expect("fresh window");
    rate_limit_hit(&pool, "t891-old", old, window, 5)
        .await
        .expect("old window");
    assert_eq!(kept(&pool, live_id, old_id).await.len(), 2);
    assert_eq!(windows(&pool).await, ["t891-fresh", "t891-old"]);
    sweep(&pool, now + ADVANCE).await;
    assert_eq!(kept(&pool, live_id, old_id).await, [live_id]);
    assert_eq!(windows(&pool).await, ["t891-fresh"]);
}

/// Which of sessions `a` and `b` are still stored.
async fn kept(pool: &PgPool, a: Uuid, b: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar!(
        "SELECT id FROM portals.session WHERE id = $1 OR id = $2",
        a,
        b
    )
    .fetch_all(pool)
    .await
    .expect("sessions")
}

/// This file's stored rate-limit buckets, in order.
async fn windows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar!(
        "SELECT bucket FROM core.rate_limit WHERE bucket LIKE 't891-%' ORDER BY bucket"
    )
    .fetch_all(pool)
    .await
    .expect("windows")
}
