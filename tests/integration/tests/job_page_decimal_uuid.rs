//! A decimal compact job UUID redirects on the business job page.
//! Requirements: CARD-023, SEC-019. Decisions: D-5526.
//!
//! `Asked::parse` reads a 32-digit compact UUID, including one made only of decimal digits, as a
//! job ID (L-1445). Proving the served redirect rewrites `jobs` and `quotes` rows, which TD-SEC-10
//! forbids under `app/`, so the case lives here. The layer table keeps `laftly-server` out of
//! test crates (D-736), so the composition root is compiled in place. Fake IDs only.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, header};
use axum::routing::post;
use jiff::Timestamp;
use laftly_businesses::api::{AccountStatus, add_owner, create as create_business};
use laftly_core::api::SystemClock;
use laftly_jobs::api::{JobStatus, create as create_job, job_number, move_to};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use laftly_ops::api::Actor;
use laftly_portals::api::{
    CookieJar, PortalsError, SIGNIN_LINK_ROUTE, SIGNIN_ROUTE, SignIn, SignInAddress, SignInMail,
    ensure_pre_session, signin_post, signin_request,
};
use laftly_quotes::api::{CardBusiness, CardJob, OfferTown, send_cards};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

/// The composition root, compiled in for the served job page.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router builder and router parts are called here"
)]
mod server;
#[allow(
    clippy::wildcard_imports,
    reason = "the included files name their siblings as `crate::`"
)]
use server::*;

const HOST: &str = "laftly.test";
/// The fake homeowner details a not-found page must not show (PRIV-006).
const HER: [&str; 3] = ["Dana Fakename", "9285550142", "41 Example Drive"];

/// An answer: status, `Location`, body and the cookies it sets.
struct Reply {
    status: u16,
    location: Option<String>,
    text: String,
    cookies: Vec<String>,
}

/// A same-origin request as a browser sends it.
fn request(path: &str, jar: &CookieJar) -> Request<Body> {
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let mut request = Request::builder()
        .method(Method::GET)
        .uri(path)
        .header(header::HOST, HOST)
        .header("sec-fetch-site", "same-origin")
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header(header::COOKIE, cookies.join("; "))
        .body(Body::empty())
        .expect("request");
    let peer = SocketAddr::from(([203, 0, 113, 66], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// The status, `Location`, body and cookies of `app`'s answer to `request`.
async fn answer(app: &Router, request: Request<Body>) -> Reply {
    let response = app.clone().oneshot(request).await.expect("answer");
    let (parts, body) = response.into_parts();
    let location = parts
        .headers
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let cookies = parts
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok()?.split(';').next().map(str::to_owned))
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let bytes = to_bytes(body, 1 << 22).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        location,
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

/// `to`'s person signed in through `portals`' emailed link: the jar.
async fn sign_in(pool: &PgPool, to: SignInAddress) -> CookieJar {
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
    let form = format!("csrf={csrf}&email=person%40x.example");
    let asked = sign_request(&Method::POST, SIGNIN_ROUTE, &jar, form);
    answer(&app, asked).await;
    let token = mail
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = format!("/b/sign-in/{}", token.expect("a link emailed"));
    let pressed = sign_request(&Method::POST, &path, &jar, format!("csrf={csrf}"));
    let finished = answer(&app, pressed).await;
    let mut headers = HeaderMap::new();
    let cookies = finished.cookies.join("; ").parse().expect("cookies");
    headers.insert(header::COOKIE, cookies);
    CookieJar::from_headers(&headers)
}

/// A sign-in POST with the jar's cookies.
fn sign_request(method: &Method, path: &str, jar: &CookieJar, body: String) -> Request<Body> {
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

/// A new active business and its owner, signed in: the business and the jar.
async fn owner(pool: &PgPool) -> (Uuid, CookieJar) {
    let (mut db, now) = (pool.acquire().await.expect("db"), Timestamp::now());
    let business = create_business(&mut db, false, now)
        .await
        .expect("business");
    let mailbox = Uuid::new_v4();
    add_owner(&mut db, business, mailbox, now)
        .await
        .expect("owner");
    drop(db);
    let jar = sign_in(pool, SignInAddress { business, mailbox }).await;
    (business, jar)
}

/// `business` able to take an AC repair job in Lake Havasu City.
fn able(business: Uuid) -> CardBusiness {
    CardBusiness {
        id: business,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    }
}

/// The AC repair job as matching reads it.
fn matched() -> CardJob {
    let candidate = Job {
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
        candidates: vec![candidate],
        text: String::new(),
    }
}

/// An open job carded to `business`: (job, number).
async fn carded(pool: &PgPool, business: Uuid) -> (Uuid, i64) {
    let (mut db, now) = (pool.acquire().await.expect("db"), Timestamp::now());
    let job = create_job(&mut db, now, false, Actor::System)
        .await
        .expect("job");
    let open = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(&mut db, job, open, now, Actor::System).await;
    assert!(moved.expect("open").applied().is_some(), "opened");
    let map = ClassMap::shipped().expect("the shipped license map");
    send_cards(&mut db, map, job, &matched(), &[able(business)], now)
        .await
        .expect("cards");
    let number = job_number(&mut db, job).await.expect("number");
    (job, number)
}

/// The assembled router with the job page mounted.
fn job_router(pool: &PgPool) -> Router {
    let parts = RouterParts::from((None, None, None, None));
    build_router(pool.clone(), Router::new(), parts)
}

/// `GET /b/jobs/<j>` by `jar`'s person.
async fn open_page(app: &Router, j: &str, jar: &CookieJar) -> Reply {
    answer(app, request(&format!("/b/jobs/{j}"), jar)).await
}

/// The page shows no homeowner name, phone or street (PRIV-006).
fn shows_none_of_her(text: &str) {
    for her in HER
        .iter()
        .chain(&["928-555-0142", "(928) 555-0142", "Example Drive"])
    {
        assert!(!text.contains(her), "the page shows {her:?}");
    }
}

/// Rewrites `old` to `new` on the job row, its number and its cards, with FK checks paused.
async fn rekey_job(pool: &PgPool, old: Uuid, new: Uuid) {
    let mut db = pool.acquire().await.expect("db");
    sqlx::query("SET session_replication_role = replica")
        .execute(&mut *db)
        .await
        .expect("replica");
    sqlx::query("UPDATE jobs.job SET id = $1 WHERE id = $2")
        .bind(new)
        .bind(old)
        .execute(&mut *db)
        .await
        .expect("job id");
    sqlx::query("UPDATE jobs.job_number SET job_id = $1 WHERE job_id = $2")
        .bind(new)
        .bind(old)
        .execute(&mut *db)
        .await
        .expect("job number");
    sqlx::query("UPDATE quotes.job_card SET job_id = $1 WHERE job_id = $2")
        .bind(new)
        .bind(old)
        .execute(&mut *db)
        .await
        .expect("job card");
    sqlx::query("SET session_replication_role = DEFAULT")
        .execute(&mut *db)
        .await
        .expect("origin");
}

/// `j` 303s to `to`.
async fn redirects(app: &Router, jar: &CookieJar, j: &str, to: &str) {
    let moved = open_page(app, j, jar).await;
    assert_eq!(
        (moved.status, moved.location.as_deref()),
        (303, Some(to)),
        "{j}"
    );
}

/// TD-CARD-16 (D-5526, L-1445): a carded job whose UUID is 32 decimal digits, including a form
/// with leading zeros, 303s from the compact and hyphenated paths to `/b/jobs/<number>`; an
/// overflowing decimal string that is not 32 digits stays the one not-found answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_card_16_a_decimal_compact_uuid_redirects(pool: PgPool) {
    let (business, jar) = owner(&pool).await;
    let (job, number) = carded(&pool, business).await;
    let decimal = Uuid::try_parse("12345678-1234-1234-1234-123456789012").expect("decimal uuid");
    rekey_job(&pool, job, decimal).await;
    let app = job_router(&pool);
    let to = format!("/b/jobs/{number}");
    for j in [
        "12345678123412341234123456789012",
        "12345678-1234-1234-1234-123456789012",
    ] {
        redirects(&app, &jar, j, &to).await;
    }
    let leading = Uuid::try_parse("00000000-0000-4000-8000-000000000001").expect("leading");
    rekey_job(&pool, decimal, leading).await;
    for j in [
        "00000000000040008000000000000001",
        "00000000-0000-4000-8000-000000000001",
    ] {
        redirects(&app, &jar, j, &to).await;
    }
    let unknown = open_page(&app, "9999999", &jar).await;
    let overflow = open_page(&app, "9223372036854775808", &jar).await;
    assert_eq!(
        (overflow.status, &overflow.text),
        (404, &unknown.text),
        "overflow"
    );
    shows_none_of_her(&overflow.text);
}

#[path = "job_page_decimal_uuid/sample_pick.rs"]
mod sample_pick;
