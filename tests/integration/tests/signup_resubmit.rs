//! L-3318, D-7581 (BIZ-001, BIZ-016, BIZ-021, CON-019, SEC-019): the sign-up form posted again by
//! the browser that made the sign-up. The composition root is compiled in place (D-736) with a
//! fake Stripe on 127.0.0.1 and `file://` license records. The same form keeps one business, one
//! sign-up row and one Stripe customer and shows the stored step; another name, license number,
//! trade or browser signs up again; a failed read stores nothing. All data is fake.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use askhava_catalog::api::load_embedded;
use askhava_licensing::api::{RECORD_HEADER, import_roc_list};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use axum::routing::post;
use jiff::civil::date;
use sqlx::PgPool;
use tower::ServiceExt;

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the sign-up routes are called here")]
mod server;
use server::*;

const SEAL: &str = "1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const INDEX: &str = "1:BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ=";
const RECORD: &str = "ROC100001,Example Plumbing Co,Sample Pipes,928-555-0142,mobile,office@example.test,100 Sample Way,Lake Havasu City,86403";
const ROC_LIST: &str = "license_number,class,status,issued_on\n\
ROC100001,R-37,Active,2015-06-01\nROC200001,R-37,Active,2016-01-02\n";

/// The assembled sign-up over `pool`, its license record file and its fake Stripe's calls.
struct World {
    app: Router,
    pool: PgPool,
    record: PathBuf,
    customers: Arc<AtomicUsize>,
}

impl Drop for World {
    fn drop(&mut self) {
        if let Some(dir) = self.record.ancestors().nth(3) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// A fake Stripe that answers and counts customer creates; its base URL.
async fn fake_stripe(calls: Arc<AtomicUsize>) -> String {
    let create = move || {
        let n = calls.fetch_add(1, Ordering::SeqCst);
        async move { format!("{{\"id\":\"cus_fake3318{n}\"}}") }
    };
    let app = Router::new().route("/v1/customers", post(create));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await;
    let listener = listener.expect("listener");
    let at = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{at}")
}

/// A new `file://` license directory and its one ROC record file (D-2954).
fn record_dir() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("askhava-again-{}", sqlx::types::Uuid::new_v4()));
    let list = base.join("record").join("roc");
    std::fs::create_dir_all(&list).expect("dir");
    let record = list.join("ROC100001");
    std::fs::write(&record, format!("{RECORD_HEADER}\n{RECORD}\n")).expect("record");
    (base, record)
}

async fn world(pool: PgPool) -> World {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let listed = import_roc_list(&mut db, date(2026, 11, 12), ROC_LIST).await;
    listed.expect("roc list");
    drop(db);
    let (base, record) = record_dir();
    let customers = Arc::new(AtomicUsize::new(0));
    let stripe = fake_stripe(Arc::clone(&customers)).await;
    let pairs = [
        ("ASKHAVA_APP_ENV", "dev"),
        ("ASKHAVA_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        (
            "ASKHAVA_ID_SECRET",
            "test-only-id-secret-not-a-real-key-3318",
        ),
        ("VAULT_KEY", SEAL),
        ("VAULT_INDEX_KEY", INDEX),
        (
            "ASKHAVA_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("ASKHAVA_MASKED_POOL_SIZE", "1"),
        ("ASKHAVA_MASKED_NUMBERS", "+15005550100"),
        ("ASKHAVA_STRIPE_WEBHOOK_SECRET", "whsec_fake_value_3318"),
        ("ASKHAVA_STRIPE_SECRET_KEY", "sk_test_fake_value_3318"),
        ("ASKHAVA_STRIPE_ACCOUNT_ID", "acct_testfake"),
        ("ASKHAVA_STRIPE_BASE_URL", stripe.as_str()),
        (
            "ASKHAVA_LICENSE_BASE_URL",
            &format!("file://{}", base.display()),
        ),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()));
    let signup = business_signup::ServedSignUp::from_settings(pool.clone(), pairs).expect("part");
    let parts = RouterParts::from((None, None, None, None)).with_sign_up(signup);
    let app = build_router(pool.clone(), Router::new(), parts);
    World {
        app,
        pool,
        record,
        customers,
    }
}

/// A browser: its `Cookie` header so far and the form's hidden fields.
struct Browser {
    cookies: String,
    fields: Vec<(String, String)>,
}

async fn answer(app: &Router, request: Request<Body>) -> (StatusCode, Vec<String>, String) {
    let response = app.clone().oneshot(request).await.expect("answer");
    let status = response.status();
    let cookies = response.headers().get_all(header::SET_COOKIE).iter();
    let cookies = cookies.filter_map(|v| v.to_str().ok()?.split(';').next().map(str::to_owned));
    let cookies = cookies.collect();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, cookies, String::from_utf8_lossy(&body).into_owned())
}

impl World {
    async fn browser(&self) -> Browser {
        let request = Request::get("/b/signup").header(header::HOST, "askhava.test");
        let request = request.body(Body::empty()).expect("request");
        let (_, cookies, html) = answer(&self.app, request).await;
        let hidden = |name: &str| {
            let at = format!("name=\"{name}\" value=\"");
            let rest = &html[html.find(&at).expect("field") + at.len()..];
            (
                name.to_owned(),
                rest[..rest.find('"').expect("end")].to_owned(),
            )
        };
        Browser {
            cookies: cookies.join("; "),
            fields: ["csrf", "consent_channels", "consent_seal"]
                .map(hidden)
                .to_vec(),
        }
    }

    /// Posts the plumber's form from `b`, each of `changed` in place of its typed field or added,
    /// and keeps the cookies set.
    async fn submit(&self, b: &mut Browser, changed: &[(&str, &str)]) -> (StatusCode, String) {
        let typed = [
            ("business_name", "Example Plumbing Co"),
            ("email", "owner@example.test"),
            ("category", "plumbing_repair"),
            ("roc_number", "ROC100001"),
            ("consent", "yes"),
        ];
        let kept = typed
            .iter()
            .filter(|(k, _)| changed.iter().all(|(c, _)| c != k));
        let typed: Vec<(String, String)> = kept
            .chain(changed)
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let enc = |s: &str| s.replace('@', "%40").replace(' ', "+").replace(',', "%2C");
        let fields = b.fields.iter().chain(&typed);
        let body: Vec<String> = fields.map(|(k, v)| format!("{k}={}", enc(v))).collect();
        let request = Request::post("/b/signup/start")
            .header(header::HOST, "askhava.test")
            .header("sec-fetch-site", "same-origin")
            .header(header::COOKIE, &b.cookies)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body.join("&")))
            .expect("request");
        let (status, cookies, html) = answer(&self.app, request).await;
        for cookie in cookies {
            b.cookies = format!("{}; {cookie}", b.cookies);
        }
        (status, html)
    }

    /// The businesses, sign-up rows and Stripe customers made.
    async fn made(&self) -> (i64, i64, usize) {
        let count = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql).fetch_one(&self.pool);
        (
            count("SELECT count(*) FROM businesses.business")
                .await
                .expect("businesses"),
            count("SELECT count(*) FROM businesses.signup")
                .await
                .expect("sign-ups"),
            self.customers.load(Ordering::SeqCst),
        )
    }

    async fn run(&self, sql: &'static str) {
        sqlx::query(sql).execute(&self.pool).await.expect("sql");
    }

    async fn match_passed(&self) -> bool {
        let sql = "SELECT match_passed FROM businesses.signup";
        let row = sqlx::query_scalar(sql).fetch_one(&self.pool);
        row.await.expect("match")
    }
}

/// The same form again, by letter case and spaces too, keeps the one sign-up and shows its step.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3318_the_same_form_again_keeps_one_sign_up(pool: PgPool) {
    let w = world(pool).await;
    let mut b = w.browser().await;
    let first = w.submit(&mut b, &[]).await;
    assert!(first.0 == StatusCode::OK && first.1.contains("-0142"));
    let again = [("business_name", " example PLUMBING co ")];
    let second = w.submit(&mut b, &again).await;
    assert!(second.0 == StatusCode::OK && second.1.contains("-0142"));
    assert!(second.1.contains("Send the code"));
    assert_eq!(w.made().await, (1, 1, 1));
    w.run("UPDATE businesses.signup SET identity_step = 'text'")
        .await;
    let sent = w.submit(&mut b, &[]).await;
    assert!(sent.0 == StatusCode::OK && sent.1.contains("name=\"code\""));
    assert_eq!(w.made().await, (1, 1, 1));
}

/// D-1725: one address may own several businesses; a corrected license number is not dropped.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3318_another_name_or_license_signs_up_again(pool: PgPool) {
    let w = world(pool).await;
    let mut b = w.browser().await;
    w.submit(&mut b, &[]).await;
    w.submit(&mut b, &[("business_name", "Sample Pipes")]).await;
    assert_eq!(w.made().await, (2, 2, 2));
    let mut b = w.browser().await;
    w.submit(&mut b, &[("roc_number", "ROC200001")]).await;
    w.submit(&mut b, &[]).await;
    assert_eq!(w.made().await, (4, 4, 4));
}

/// SEC-019: without the binding cookie nothing says this browser made the earlier sign-up.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3318_a_browser_with_no_binding_signs_up_again(pool: PgPool) {
    let w = world(pool).await;
    for made in [1, 2] {
        let mut b = w.browser().await;
        w.submit(&mut b, &[]).await;
        assert_eq!(
            w.made().await,
            (made, made, usize::try_from(made).expect("n"))
        );
    }
}

/// BIZ-016, LIC-008: a first post whose record could not be read recorded no match; the same form
/// again records it from the stored license check, a failed check staying failed.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3318_an_unread_record_is_matched_by_the_stored_check(pool: PgPool) {
    let w = world(pool).await;
    let good = std::fs::read(&w.record).expect("record");
    std::fs::write(&w.record, "license_number\n").expect("bad record");
    let mut b = w.browser().await;
    let first = w.submit(&mut b, &[]).await;
    assert_eq!(first.0, StatusCode::SERVICE_UNAVAILABLE);
    std::fs::write(&w.record, good).expect("good record");
    w.run("UPDATE licensing.license_check SET status = 'inactive'")
        .await;
    assert_eq!(w.submit(&mut b, &[]).await.0, StatusCode::OK);
    assert!(!w.match_passed().await, "a failed check never passes");
    w.run("UPDATE licensing.license_check SET status = 'active'")
        .await;
    assert_eq!(w.submit(&mut b, &[]).await.0, StatusCode::OK);
    assert!(w.match_passed().await);
    assert_eq!(w.made().await, (1, 1, 1));
}

/// D-7412: a failed read is an error, never "not the same", and stores nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3318_a_failed_read_stores_nothing(pool: PgPool) {
    let w = world(pool).await;
    let mut b = w.browser().await;
    w.submit(&mut b, &[]).await;
    w.run("ALTER TABLE businesses.business_name RENAME TO business_name_gone")
        .await;
    let again = w.submit(&mut b, &[]).await;
    assert_eq!(again.0, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(w.made().await, (1, 1, 1));
}

/// LIC-047, D-7581: the first post's pest attestation could not be stored; the identical retry
/// signs up again and stores the number. An agency number on the form signs up again too.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l3318_a_retry_stores_the_pest_number_the_first_post_lost(pool: PgPool) {
    let w = world(pool).await;
    let pest = [
        ("category", "pest_control"),
        ("roc_number", ""),
        ("pest_license", "yes"),
        ("pest_number", "PM-1234"),
    ];
    let mut b = w.browser().await;
    w.run("ALTER TABLE licensing.business_license RENAME TO business_license_gone")
        .await;
    let first = w.submit(&mut b, &pest).await;
    assert_eq!(first.0, StatusCode::INTERNAL_SERVER_ERROR);
    w.run("ALTER TABLE licensing.business_license_gone RENAME TO business_license")
        .await;
    assert_eq!(w.submit(&mut b, &pest).await.0, StatusCode::OK);
    let stored = "SELECT count(*) FROM licensing.business_license WHERE license_number = 'PM-1234'";
    let stored = sqlx::query_scalar::<_, i64>(stored).fetch_one(&w.pool);
    assert_eq!(stored.await.expect("license"), 1, "the retry's number");
    assert_eq!(w.made().await, (2, 2, 2));
    let mut b = w.browser().await;
    for _ in 0..2 {
        w.submit(&mut b, &[("btr_number", "BTR-1234")]).await;
    }
    assert_eq!(w.made().await, (4, 4, 4));
}
