//! T746 — CARD-023, PICK-022; TD-CARD-16, TD-SEC-44; D-4748, D-6117, D-5979.
//! Assembled server router, real intake writer and card/pick APIs; fake data only.
//! No card contains the answer wording: only the job's own bank rows can supply it.
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterMode, MaskedPool, StripePayments, TwilioConfig};
use laftly_businesses::api::Roles;
use laftly_businesses::api::{AccountStatus, Acting, add_owner, create};
use laftly_catalog::api::load_embedded;
use laftly_core::api::{ClientIpPolicy, MIGRATOR, ManualClock, Settings, SystemClock};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{
    Answer, JobStart, Opened, Recorded, TextIn, begin_job, receive_text, record_answer,
};
use laftly_jobs::api::{JobStatus, job_number, move_to, record_job_facts};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use laftly_ops::api::Actor as AuditActor;
use laftly_payments::api::{StripeAccount, StripeWebhook};
use laftly_picks::api::{HoldAsk, PagePick, page_pick};
use laftly_portals::api::{
    ActionKind, ActionTarget, CookieJar, PortalsError, SIGNIN_LINK_ROUTE, SIGNIN_ROUTE, SignIn,
    SignInAddress, SignInMail, ensure_pre_session, mint_action_link, signin_post, signin_request,
};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use laftly_quotes::api::{
    CardBusiness, CardFacts, CardJob, CardParts, DEFAULT_MIN_WORDS, Format, KeptCard, OfferTown,
    Place, Price, QuoteForm, build_card, card_digest, keep_card, mark_card_sent, parse_quote,
    send_cards, submit_quote,
};
use laftly_server::release_sink::PickReleaser;
use laftly_server::{RouterParts, build_router};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use tower::ServiceExt;
const HOST: &str = "laftly.test";
const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-t746";
const HER: [&str; 7] = [
    "Zelda Fakename",
    "Zelda",
    "12 Test St",
    "9285550184",
    "928-555-0184",
    "(928) 555-0184",
    "zelda@example.invalid",
];

/// An answer: status, whether it is `no-store`, its body and its cookies.
struct Reply {
    status: u16,
    no_store: bool,
    text: String,
    cookies: Vec<String>,
}

/// A same-origin request as a browser sends it, with `body` as a form.
fn request(method: &Method, path: &str, jar: &CookieJar, body: String) -> Request<Body> {
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let mut request = Request::builder()
        .method(method.clone())
        .uri(path)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", "same-origin")
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request");
    let peer = SocketAddr::from(([203, 0, 113, 66], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// Collect the served response.
async fn answer(app: &Router, request: Request<Body>) -> Reply {
    let response = app.clone().oneshot(request).await.expect("answer");
    let (parts, body) = response.into_parts();
    let header_text = |name| {
        let value = parts.headers.get(name).and_then(|v| v.to_str().ok());
        value.map(str::to_owned)
    };
    let cookies = (parts.headers.get_all(header::SET_COOKIE).iter())
        .filter_map(|v| v.to_str().ok()?.split(';').next().map(str::to_owned))
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let bytes = to_bytes(body, 1 << 22).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        no_store: header_text(header::CACHE_CONTROL).is_some_and(|v| v.contains("no-store")),
        text: String::from_utf8_lossy(&bytes).into_owned(),
        cookies,
    }
}

/// The one sign-in address of one person; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    /// Return the fake sign-in mailbox.
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

    /// Capture the one-time sign-in token.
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

/// `to`'s person signed in through `portals`' emailed link, carrying `?job=<n>` when `next`
/// (PICK-024's notice sign-in): returns the authenticated jar.
async fn sign_in(pool: &PgPool, to: SignInAddress, next: Option<i64>) -> CookieJar {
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
    let csrf = laftly_portals::api::csrf_token(&jar).expect("csrf");
    let form = format!("csrf={csrf}&email=person%40example.invalid");
    answer(&app, request(&Method::POST, SIGNIN_ROUTE, &jar, form)).await;
    let token = mail
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let job = next.map(|n| format!("?job={n}")).unwrap_or_default();
    let path = format!("/b/sign-in/{}{job}", token.expect("a link emailed"));
    let pressed = answer(
        &app,
        request(&Method::POST, &path, &jar, format!("csrf={csrf}")),
    )
    .await;
    let mut headers = HeaderMap::new();
    let cookies = pressed.cookies.join("; ").parse().expect("cookies");
    headers.insert(header::COOKIE, cookies);
    CookieJar::from_headers(&headers)
}

/// A new active business and its owner, signed in.
async fn owner(pool: &PgPool) -> (Acting, CookieJar) {
    let (mut db, now) = (pool.acquire().await.expect("db"), Timestamp::now());
    let business = create(&mut db, false, now).await.expect("business");
    let mailbox = Uuid::new_v4();
    let member = add_owner(&mut db, business, mailbox, now)
        .await
        .expect("owner");
    drop(db);
    let jar = sign_in(pool, SignInAddress { business, mailbox }, None).await;
    (Acting { business, member }, jar)
}

/// Submit a quote in the real category's catalog format, never a fabricated fee basis.
async fn quote(db: &mut PgConnection, (job, business): (Uuid, Uuid)) {
    let rules = laftly_quotes::api::quote_rules(db, job, business, false)
        .await
        .expect("quote rules")
        .expect("carded business");
    let price = match rules.format {
        Format::DiagnosticVisit => Price::VisitFee(7_500),
        Format::Range => Price::Range {
            low: 32_500,
            high: 40_000,
            on_site: true,
        },
        _ => panic!("unexpected category format"),
    };
    let form = QuoteForm {
        price,
        notes: "Parts and labor included.".to_owned(),
        original: "Estimate for repair".to_owned(),
        ai_read: false,
        earliest_visit: None,
    };
    let quote = parse_quote(form, &rules).expect("quote");
    submit_quote(db, (job, business), &quote, now())
        .await
        .expect("quoted");
}

/// Current fixture time.
fn now() -> Timestamp {
    Timestamp::now()
}

/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x61), &key(0x62), &url).expect("vault")
}

/// Fake masked line pool.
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

/// Stripe hooks using the same stand-in pattern as confirm_route.rs.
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

/// A real intake conversation with sealed fake contact data.
async fn conversation(db: &mut PgConnection) -> Uuid {
    let secret = |s: &str| Some(SecretString::from(s.to_owned()));
    let new = NewContact {
        name: secret(HER[0]),
        phone: secret("+19285550184"),
        address: secret(HER[2]),
        email: secret(HER[6]),
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound: Inbound {
            words: "water is leaking under the sink and the roof is leaking in several rooms",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: now(),
    };
    receive_text(
        db,
        &SecretString::from(ID_SECRET),
        &text,
        IntakeSettings::default(),
    )
    .await
    .expect("intake")
    .conversation
    .expect("conversation")
}

/// Open a first or ALSO job through the writer used by both paths.
async fn job(db: &mut PgConnection, request: Uuid, category: &str) -> Uuid {
    let start = JobStart {
        conversation: request,
        words: "water is leaking under the sink and the roof is leaking in several rooms",
        emergency: false,
        trade: category,
        at: now(),
    };
    let Opened::Created(job) = begin_job(db, &start).await.expect("open job") else {
        panic!("new job expected")
    };
    let moved = move_to(
        db,
        job,
        (JobStatus::Intake, JobStatus::Open),
        now(),
        AuditActor::System,
    )
    .await
    .expect("open");
    assert!(moved.applied().is_some());
    record_job_facts(db, job, category, &["leak repair".to_owned()])
        .await
        .expect("facts");
    job
}

/// Record a bank answer as its option code (the same public writer as intake).
async fn choice(db: &mut PgConnection, request: Uuid, question: &str, code: &str) {
    let answer = Answer {
        conversation: request,
        question,
        options: Some(&[(code, "choice")]),
        words: "choice",
        reply: (Uuid::new_v4(), now()),
    };
    assert_eq!(
        record_answer(db, &answer).await.expect("answer"),
        Recorded::Stored(code.to_owned())
    );
}

/// Both categories are served by the business; no answer appears in the approved card itself.
async fn carded(
    db: &mut PgConnection,
    request: Uuid,
    job: Uuid,
    business: Uuid,
    category: &str,
    class: &str,
) {
    let to = CardBusiness {
        id: business,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([(category.to_owned(), "leak repair".to_owned())]),
        classes: vec![class.to_owned()],
        licenses: Holder::default(),
    };
    let candidate = CardJob {
        towns: vec![OfferTown {
            code: "lake_havasu_city".to_owned(),
            state: "AZ".to_owned(),
        }],
        candidates: vec![Job {
            category: category.to_owned(),
            job_type: "leak repair".to_owned(),
            license: LicenseKind::Roc,
            handyman_allowed: false,
            listed: true,
        }],
        text: String::new(),
    };
    let map = ClassMap::shipped().expect("map");
    assert_eq!(
        send_cards(db, map, job, &candidate, &[to], now())
            .await
            .expect("cards")
            .len(),
        1
    );
    keep_test_card(db, (request, job), category).await;
}

/// CARD-023: store an approved test card with no answers in its own body.
async fn keep_test_card(db: &mut PgConnection, (request, job): (Uuid, Uuid), category: &str) {
    let parts = CardParts {
        category: category.to_owned(),
        town: "Lake Havasu City".to_owned(),
        place: Place::House,
        description: "Water damage needs investigation and repair by a qualified professional."
            .to_owned(),
        answers: Vec::new(),
        timing: None,
        danger: None,
        photos: Vec::new(),
        concept: None,
    };
    let card = build_card(&parts, DEFAULT_MIN_WORDS);
    let digest = card_digest(card.text());
    let facts = CardFacts {
        category: category.to_owned(),
        candidates: vec!["leak repair".to_owned()],
        emergency: false,
    };
    assert_eq!(
        keep_card(db, (request, job), &digest, &card, &facts, now())
            .await
            .expect("keep"),
        KeptCard::Stored
    );
    assert!(mark_card_sent(db, job, &digest, now()).await.expect("sent"));
}

/// Two jobs in the same request with a shared bank ID and different wording, plus contact codes.
async fn seed(pool: &PgPool, business: Uuid) -> [Uuid; 2] {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let request = conversation(&mut db).await;
    let first = job(&mut db, request, "plumbing_repair").await;
    let also = job(&mut db, request, "roof_repair").await;
    choice(&mut db, request, "bank.leak_where", "1").await;
    choice(
        &mut db,
        request,
        &format!("bank.{}.leak_where", also.simple()),
        "2",
    )
    .await;
    choice(&mut db, request, "address_contact", "yes").await;
    choice(&mut db, request, "name_address_asked", "yes").await;
    carded(&mut db, request, first, business, "plumbing_repair", "R-37").await;
    carded(&mut db, request, also, business, "roof_repair", "R-42").await;
    [first, also]
}

/// Assembled router with the Confirm route enabled, using the existing card-off stand-in.
fn assembled(pool: &PgPool) -> Router {
    let stripe = StripePayments::new("http://127.0.0.1:1", SecretString::from("sk_test_fake746"))
        .expect("fake Stripe");
    let parts = RouterParts::from((None, None, None, Some(hooks(pool, stripe))));
    build_router(pool.clone(), Router::new(), parts)
}

/// Mint a real Quote link and open its initial form, before any quote is submitted.
async fn quote_link(pool: &PgPool, app: &Router, by: Acting, job: Uuid) -> Reply {
    let mut db = pool.acquire().await.expect("db");
    let target = ActionTarget {
        kind: ActionKind::Quote,
        object: job,
        member: by.member,
        business: by.business,
    };
    let hold = HoldAsk {
        by: Roles::BOTH,
        emergency: false,
        held: false,
        away_delayed: false,
    };
    let link = mint_action_link(
        &mut db,
        target,
        Some(hold),
        (now(), now() + SignedDuration::from_hours(2)),
    )
    .await
    .expect("link");
    let url = link.expose_secret();
    let path = &url[url.find("/b/a/").expect("path")..];
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    answer(app, request(&Method::GET, path, &jar, String::new())).await
}

/// Open the actual job page using the signed-in business's job number.
async fn job_page(pool: &PgPool, app: &Router, jar: &CookieJar, job: Uuid) -> Reply {
    let mut db = pool.acquire().await.expect("db");
    let n = job_number(&mut db, job).await.expect("number");
    drop(db);
    answer(
        app,
        request(&Method::GET, &format!("/b/jobs/{n}"), jar, String::new()),
    )
    .await
}

/// Quote and pick using the real writers, then open the Confirm page before payment.
async fn confirm_page(
    pool: &PgPool,
    app: &Router,
    by: Acting,
    jar: &CookieJar,
    job: Uuid,
) -> Reply {
    let mut db = pool.acquire().await.expect("db");
    quote(&mut db, (job, by.business)).await;
    drop(db);
    let mut tx = pool.begin().await.expect("pick tx");
    let PagePick::Picked(pick) = page_pick(&mut tx, (job, false), 1, AuditActor::System, now())
        .await
        .expect("pick")
    else {
        panic!("pick expected")
    };
    tx.commit().await.expect("pick committed");
    answer(
        app,
        request(
            &Method::GET,
            &format!("/b/picks/{pick}/confirm"),
            jar,
            String::new(),
        ),
    )
    .await
}

const WORDING: [(&str, &str); 2] = [
    ("Where is the water showing up?", "Under a sink"),
    ("Where does the leak show?", "Several rooms"),
];

/// Assert both the category's question/answer and the exclusion of the other category and contact.
fn own_answers(reply: &Reply, index: usize) {
    assert_eq!((reply.status, reply.no_store), (200, true));
    let (question, value) = WORDING[index];
    let (other_question, other_value) = WORDING[1 - index];
    assert!(
        reply.text.contains(question) && reply.text.contains(value),
        "own bank wording missing"
    );
    assert!(
        !reply.text.contains(other_question) && !reply.text.contains(other_value),
        "other job wording leaked"
    );
    for secret in HER {
        assert!(!reply.text.contains(secret), "contact detail leaked");
    }
    assert!(!reply.text.contains("name_address_asked") && !reply.text.contains("address_contact"));
}

/// CARD-023, D-6117 F1/F3: the first Quote GET is the form, and shows both jobs' own answers.
#[sqlx::test(migrator = "MIGRATOR")]
async fn quote_form_shows_own_category_answers_before_a_quote(pool: PgPool) {
    let (by, _) = owner(&pool).await;
    let jobs = seed(&pool, by.business).await;
    let app = assembled(&pool);
    for (i, job) in jobs.into_iter().enumerate() {
        let reply = quote_link(&pool, &app, by, job).await;
        let button = ["Send quote for job", "Review fee for job"][i];
        assert!(reply.text.contains(button) && reply.text.contains("name=\"csrf\""));
        own_answers(&reply, i);
    }
}

/// CARD-023, PICK-022: the signed-in job page shows the first and ALSO job's own wording only.
#[sqlx::test(migrator = "MIGRATOR")]
async fn job_page_shows_first_and_also_answers_without_contact(pool: PgPool) {
    let (by, jar) = owner(&pool).await;
    let jobs = seed(&pool, by.business).await;
    let app = assembled(&pool);
    for (i, job) in jobs.into_iter().enumerate() {
        let reply = job_page(&pool, &app, &jar, job).await;
        own_answers(&reply, i);
        assert!(
            reply.text.contains("Water damage needs investigation"),
            "approved card missing"
        );
    }
}

/// PICK-022, D-6117 F5: the Confirm review includes an accessible answer list before card controls.
#[sqlx::test(migrator = "MIGRATOR")]
async fn confirm_page_shows_own_answers_before_card_section(pool: PgPool) {
    let (by, jar) = owner(&pool).await;
    let jobs = seed(&pool, by.business).await;
    let app = assembled(&pool);
    for (i, job) in jobs.into_iter().enumerate() {
        let reply = confirm_page(&pool, &app, by, &jar, job).await;
        own_answers(&reply, i);
        let before = reply
            .text
            .find("Before you confirm")
            .expect("review heading");
        let q = reply.text.find(WORDING[i].0).expect("question");
        let v = reply.text.find(WORDING[i].1).expect("answer");
        let card = reply.text.find("id=\"card-off\"").expect("card section");
        assert!(before < q && q < v && v < card, "answer list placement");
        let section = &reply.text[before..card];
        assert!(section.contains("<dl") && section.contains("<dt") && section.contains("<dd"));
    }
}

/// TD-CARD-16: a business that received no card cannot read either job's answers.
#[sqlx::test(migrator = "MIGRATOR")]
async fn uncarded_business_cannot_read_answers(pool: PgPool) {
    let (by, _) = owner(&pool).await;
    let jobs = seed(&pool, by.business).await;
    let (_, other) = owner(&pool).await;
    let app = assembled(&pool);
    for job in jobs {
        let reply = job_page(&pool, &app, &other, job).await;
        assert_eq!(reply.status, 404);
        for (question, value) in WORDING {
            assert!(!reply.text.contains(question) && !reply.text.contains(value));
        }
        for secret in HER {
            assert!(!reply.text.contains(secret), "contact detail leaked");
        }
    }
}
