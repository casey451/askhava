//! CR-OWNER O02, T988, L-0674. TD-SEC-48, TD-OPS-15, SEC-006, FEE-046, FEE-028; D-4728. Fake data only.

use laftly_portals::api::{
    CookieJar, OwnerAuth, SecondFactor, bootstrap_owner, csrf_token, owner_sign_in,
};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router builder and router parts are called here"
)]
mod server;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, HeaderValue, Request, header};
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use secrecy::ExposeSecret;
use server::*;
use sha1::Sha1;
use sqlx::PgPool;
use totp_rs::Secret;
use tower::ServiceExt;

#[path = "../../../app/server/tests/support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

const HOST: &str = "laftly.test";
const TOKEN: &str = "fake-owner-regression-token-0123456789";
const PASSWORD: &str = "fake owner regression pass phrase";
const VENDOR: &str = "Zelda Test Supplies";
type Jar = BTreeMap<String, String>;
struct World {
    app: Router,
    pool: PgPool,
    jar: Jar,
}
struct Reply {
    status: u16,
    text: String,
}

/// Sign in using the real owner bootstrap and TOTP path.
async fn world(pool: &PgPool) -> World {
    clear_of_the_hour().await;
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let enrollment = bootstrap_owner(&mut db, (Some(TOKEN), &vault()), PASSWORD, now)
        .await
        .expect("bootstrap");
    let secret = Secret::try_from_base32(enrollment.totp_secret.expose_secret()).expect("secret");
    let code = totp_code(secret.as_bytes(), now);
    let auth = OwnerAuth::new(HOST, "https://laftly.test")
        .expect("auth")
        .with_vault(Some(std::sync::Arc::new(vault())));
    let jar = owner_sign_in(
        &mut db,
        CookieJar::new(),
        (PASSWORD, SecondFactor::Totp(&code)),
        &auth,
        now,
    )
    .await
    .expect("sign in");
    drop(db);
    World {
        app: build_router(
            pool.clone(),
            Router::new(),
            RouterParts::from((None, None, None, None)).with_vault(Some(vault())),
        ),
        pool: pool.clone(),
        jar: own_jar(&jar),
    }
}

/// Test fixture or observation.
fn totp_code(secret: &[u8], at: Timestamp) -> String {
    let step = u64::try_from(at.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// Test fixture or observation.
fn own_jar(jar: &CookieJar) -> Jar {
    jar.iter()
        .map(|c| (c.name().to_owned(), c.value().to_owned()))
        .collect()
}

/// Test fixture or observation.
fn csrf(jar: &Jar) -> String {
    let mut headers = HeaderMap::new();
    let cookies: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let value = HeaderValue::from_str(&cookies.join("; ")).expect("cookie");
    headers.insert(header::COOKIE, value);
    csrf_token(&CookieJar::from_headers(&headers)).unwrap_or_default()
}

/// Test fixture or observation.
fn request(method: &str, path: &str, jar: &Jar, body: String) -> Request<Body> {
    let cookies: Vec<String> = jar.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request");
    let peer = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 48)), 40_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

/// Test fixture or observation.
fn expense_fields() -> String {
    let today = jiff::Zoned::now()
        .with_time_zone(laftly_core::api::arizona())
        .date();
    format!(
        "spent_on={today}&vendor={}&amount=12.50&category=Software&note=",
        VENDOR.replace(' ', "+")
    )
}

/// Dispatch a real HTTP request through the test router.
async fn answer(w: &World, req: Request<Body>) -> Reply {
    let response = w.app.clone().oneshot(req).await.expect("response");
    let (parts, body) = response.into_parts();
    assert!(
        parts
            .headers
            .get(header::CACHE_CONTROL)
            .is_some_and(|v| v.to_str().is_ok_and(|s| s.contains("no-store")))
    );
    let bytes = to_bytes(body, 1 << 20).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// Same-origin request with the owner's CSRF token.
async fn post(w: &World, path: &str, fields: &str) -> Reply {
    answer(
        w,
        request(
            "POST",
            path,
            &w.jar,
            format!("csrf={}&{fields}", csrf(&w.jar)),
        ),
    )
    .await
}

/// Read the owner's report without a body.
async fn get(w: &World, path: &str, jar: &Jar) -> Reply {
    answer(w, request("GET", path, jar, String::new())).await
}

const EXPENSE: &str = "/owner/money/expense";

/// Read the real accounting view and independent ledger and owner-audit counts.
async fn totals(w: &World) -> (usize, i64, i64, i64) {
    let view = laftly_payments::api::owner_money_view(
        &w.pool,
        laftly_payments::api::Month::of(Timestamp::now()),
        0,
    )
    .await
    .expect("money");
    let ledger = sqlx::query_scalar("SELECT count(*) FROM payments.ledger_entry")
        .fetch_one(&w.pool)
        .await
        .expect("ledger");
    let audit = sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE actor_kind = 'owner' AND subject_kind = 'payments.expense' AND actor_id IN (SELECT id FROM portals.owner)").fetch_one(&w.pool).await.expect("expense audit");
    (view.expenses.len(), view.left, ledger, audit)
}

/// A single real form post changes only the expense view.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_single_expense_changes_left_not_ledger(pool: PgPool) {
    let w = world(&pool).await;
    let before = totals(&w).await;
    assert_eq!(post(&w, EXPENSE, &fields(&w).await).await.status, 303);
    let after = totals(&w).await;
    assert_eq!(
        (after.0, after.1, after.2),
        (before.0 + 1, before.1 - 1250, before.2)
    );
}

/// Use the submission ID issued by the rendered form (D-6390).
async fn fields(w: &World) -> String {
    let page = get(w, "/owner/money", &w.jar).await;
    assert_eq!(page.status, 200);
    let id = page
        .text
        .split_once(r#"name="submission_id" value=""#)
        .and_then(|(_, tail)| tail.split_once('"'))
        .map(|(value, _)| value);
    match id {
        Some(id) => format!("{}&submission_id={id}", expense_fields()),
        None => expense_fields(),
    }
}

/// Dropping the first 303 and retrying the exact body must store one expense.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_lost_response_replay_is_idempotent(pool: PgPool) {
    let w = world(&pool).await;
    let form = fields(&w).await;
    let before = totals(&w).await;
    let _lost = post(&w, EXPENSE, &form).await;
    assert_eq!(post(&w, EXPENSE, &form).await.status, 303);
    let after = totals(&w).await;
    assert_eq!(
        (after.0, after.1, after.2),
        (before.0 + 1, before.1 - 1250, before.2)
    );
    assert_eq!(after.3, before.3 + 1);
}

/// Two requests from the same rendered form begin together, without sleeps.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_concurrent_double_submit_is_idempotent(pool: PgPool) {
    let w = world(&pool).await;
    let form = fields(&w).await;
    let before = totals(&w).await;
    let barrier = tokio::sync::Barrier::new(2);
    let first = async {
        barrier.wait().await;
        post(&w, EXPENSE, &form).await
    };
    let second = async {
        barrier.wait().await;
        post(&w, EXPENSE, &form).await
    };
    let (a, b) = tokio::join!(first, second);
    assert_eq!((a.status, b.status), (303, 303));
    let after = totals(&w).await;
    assert_eq!(
        (after.0, after.1, after.2),
        (before.0 + 1, before.1 - 1250, before.2)
    );
    assert_eq!(after.3, before.3 + 1);
}

/// A completed expense needs one authenticated actor record, independent of dedupe.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_single_expense_has_owner_audit(pool: PgPool) {
    let w = world(&pool).await;
    let before = totals(&w).await;
    assert_eq!(post(&w, EXPENSE, &fields(&w).await).await.status, 303);
    assert_eq!(totals(&w).await.3, before.3 + 1);
}

/// Two intentionally distinct forms may record identical purchases.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_distinct_forms_allow_identical_purchases(pool: PgPool) {
    let w = world(&pool).await;
    let before = totals(&w).await;
    for _ in 0..2 {
        let form = fields(&w).await;
        assert_eq!(post(&w, EXPENSE, &form).await.status, 303);
    }
    let after = totals(&w).await;
    assert_eq!(
        (after.0, after.1, after.2),
        (before.0 + 2, before.1 - 2500, before.2)
    );
}

/// A11Y-031, FEE-046: no key means no write. Correcting ordinary validation
/// errors preserves the press, and changed fields cannot spend that press again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_validation_preserves_the_key_and_rejects_changes(pool: PgPool) {
    let w = world(&pool).await;
    let before = totals(&w).await;
    for tail in ["", "&submission_id=broken"] {
        let fields = format!("{}{tail}", expense_fields());
        assert_eq!(post(&w, EXPENSE, &fields).await.status, 400);
    }
    let form = fields(&w).await;
    let (_, key) = form.split_once("&submission_id=").expect("submission");
    let wrong = post(&w, EXPENSE, &form.replace("12.50", "abc")).await;
    assert_eq!(wrong.status, 400);
    assert!(
        wrong
            .text
            .contains(&format!(r#"name="submission_id" value="{key}""#))
    );
    assert_eq!(totals(&w).await, before);
    assert_eq!(post(&w, EXPENSE, &form).await.status, 303);
    let same = form.replace("12.50", "12.5");
    assert_eq!(post(&w, EXPENSE, &same).await.status, 303);
    for changed in [
        form.replace("12.50", "12.51"),
        form.replace("Software", "Hardware"),
        form.replace("Zelda", "Another"),
        form.replace("note=", "note=changed"),
    ] {
        assert_eq!(post(&w, EXPENSE, &changed).await.status, 400);
    }
    let month = laftly_payments::api::Month::of(Timestamp::now());
    let csv = laftly_payments::api::money_view_csv(&pool, month, 0)
        .await
        .expect("csv");
    assert_eq!(csv.matches(VENDOR).count(), 1);
    assert_eq!(
        totals(&w).await,
        (before.0 + 1, before.1 - 1250, before.2, before.3 + 1)
    );
}

/// SEC-006: a failed audit leaves no expense or submission marker. The same
/// form can succeed after recovery, still without an update grant.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_audit_failure_rolls_back_the_expense(pool: PgPool) {
    let w = world(&pool).await;
    let form = fields(&w).await;
    let before = totals(&w).await;
    sqlx::query(
        "ALTER TABLE ops.audit_log ADD CONSTRAINT reject_expense
                 CHECK (subject_kind <> 'payments.expense')",
    )
    .execute(&pool)
    .await
    .expect("audit fault");
    assert_eq!(post(&w, EXPENSE, &form).await.status, 500);
    assert_eq!(totals(&w).await, before);
    sqlx::query("ALTER TABLE ops.audit_log DROP CONSTRAINT reject_expense")
        .execute(&pool)
        .await
        .expect("audit recovered");
    assert_eq!(post(&w, EXPENSE, &form).await.status, 303);
    assert_eq!(
        totals(&w).await,
        (before.0 + 1, before.1 - 1250, before.2, before.3 + 1)
    );
}

/// SEC-006, FEE-028: scope dedupe to the authenticated owner. Exercise both
/// insert and replay under the actual app grants.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn o02_owner_scope_and_app_grants(pool: PgPool) {
    use laftly_payments::api::{NewExpense, add_owner_expense};
    use sqlx::types::Uuid;
    let app = sqlx::postgres::PgPoolOptions::new()
        .after_connect(|conn, _| Box::pin(laftly_integration::set_app_role(conn)))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app pool");
    let today = Timestamp::now();
    let spent = today.to_zoned(laftly_core::api::arizona()).date();
    let expense = NewExpense::new(spent, VENDOR, 1250, "Software", "").expect("expense");
    let key = Uuid::new_v4();
    let mut ids = Vec::new();
    for owner in [Uuid::new_v4(), Uuid::new_v4()] {
        let pair = (owner, key);
        let id = add_owner_expense(&app, pair, &expense, today)
            .await
            .expect("insert")
            .expect("id");
        for retry in [today, today - jiff::SignedDuration::from_hours(24)] {
            assert_eq!(
                add_owner_expense(&app, pair, &expense, retry).await,
                Ok(Some(id))
            );
        }
        let subject = Uuid::from_u64_pair(0, id.unsigned_abs());
        let audited: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ops.audit_log
            WHERE actor_kind = 'owner' AND actor_id = $1 AND subject_kind = 'payments.expense'
              AND subject_id = $2 AND field IS NULL",
        )
        .bind(owner)
        .bind(subject)
        .fetch_one(&pool)
        .await
        .expect("audit");
        assert_eq!(audited, 1);
        ids.push(id);
    }
    assert_ne!(ids[0], ids[1]);
    let mutable: bool = sqlx::query_scalar(
        "SELECT has_table_privilege('payments.expense', 'UPDATE, DELETE, TRUNCATE')",
    )
    .fetch_one(&app)
    .await
    .expect("immutable grants");
    assert!(!mutable);
}

/// Fake vault keys; they seal the owner's authenticator secret (L-0393).
fn vault() -> laftly_privacy::api::Vault {
    use base64::Engine as _;
    let key = |b: u8| {
        let text = base64::engine::general_purpose::STANDARD.encode([b; 32]);
        secrecy::SecretString::from(format!("1:{text}"))
    };
    let url = secrecy::SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    laftly_privacy::api::Vault::new(&key(0x39), &key(0x93), &url).expect("vault")
}
