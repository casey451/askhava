//! L-3318, D-7581 (BIZ-001, BIZ-016, BIZ-021, CON-019, SEC-019): the sign-up form posted again by
//! the browser that made the sign-up. The composition root is compiled in place (D-736) with a
//! fake Stripe on 127.0.0.1 and `file://` license records. The same form keeps one business, one
//! sign-up row and one Stripe customer and shows the stored step; another name, license number,
//! trade or browser signs up again; a failed read stores nothing. A failed write of the names or
//! licenses stores nothing either, and the same browser finishes a sign-up whose record could not
//! be read (L-3451, D-7642) or whose ROC number came before any list (L-3452, D-7682). All data is
//! fake.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use axum::routing::post;
use jiff::civil::date;
use laftly_catalog::api::load_embedded;
use laftly_licensing::api::{RECORD_HEADER, import_roc_list};
use laftly_messaging::api::{Audience, BusinessEligibility, file_business_eligibility, switch_on};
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

/// What a pest business types in place of the plumber's fields (LIC-047).
const PEST: [(&str, &str); 4] = [
    ("category", "pest_control"),
    ("roc_number", "ROC100001"),
    ("pest_license", "yes"),
    ("pest_number", "PM-1234"),
];

/// Job requests by email and text, to a fake phone (CON-019).
const TEXTS: [(&str, &str); 2] = [("notice_channel", "both"), ("text_phone", "928-555-0177")];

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
    let base = std::env::temp_dir().join(format!("laftly-again-{}", sqlx::types::Uuid::new_v4()));
    let list = base.join("record").join("roc");
    std::fs::create_dir_all(&list).expect("dir");
    let record = list.join("ROC100001");
    std::fs::write(&record, format!("{RECORD_HEADER}\n{RECORD}\n")).expect("record");
    (base, record)
}

async fn world(pool: PgPool) -> World {
    let w = listless_world(pool).await;
    w.list_imported().await;
    w
}

/// [`world`] before any ROC list has been imported (L-3452).
async fn listless_world(pool: PgPool) -> World {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    drop(db);
    let (base, record) = record_dir();
    let customers = Arc::new(AtomicUsize::new(0));
    let stripe = fake_stripe(Arc::clone(&customers)).await;
    let pairs = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-not-a-real-key-3318",
        ),
        ("VAULT_KEY", SEAL),
        ("VAULT_INDEX_KEY", INDEX),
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
        ("LAFTLY_BUSINESS_NUMBER", "+19285550126"),
        ("LAFTLY_STRIPE_WEBHOOK_SECRET", "whsec_fake_value_3318"),
        ("LAFTLY_STRIPE_SECRET_KEY", "sk_test_fake_value_3318"),
        ("LAFTLY_STRIPE_ACCOUNT_ID", "acct_testfake"),
        ("LAFTLY_STRIPE_BASE_URL", stripe.as_str()),
        (
            "LAFTLY_LICENSE_BASE_URL",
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

/// The form's hidden fields on `html`.
fn hidden(html: &str) -> Vec<(String, String)> {
    let field = |name: &str| {
        let at = format!("name=\"{name}\" value=\"");
        let rest = &html[html.find(&at).expect("field") + at.len()..];
        let value = &rest[..rest.find('"').expect("end")];
        (name.to_owned(), value.to_owned())
    };
    ["csrf", "consent_channels", "consent_seal"]
        .map(field)
        .to_vec()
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
        let request = Request::get("/b/signup").header(header::HOST, "laftly.test");
        let request = request.body(Body::empty()).expect("request");
        let (_, cookies, html) = answer(&self.app, request).await;
        Browser {
            cookies: cookies.join("; "),
            fields: hidden(&html),
        }
    }

    /// A browser that chose texts: the form comes back once with the wording that covers them.
    async fn texts_browser(&self) -> Browser {
        let mut b = self.browser().await;
        let (status, html) = self.submit(&mut b, &TEXTS).await;
        assert_eq!(status, StatusCode::OK);
        b.fields = hidden(&html);
        b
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
            .header(header::HOST, "laftly.test")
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

    /// The first ROC list is imported.
    async fn list_imported(&self) {
        let mut db = self.pool.acquire().await.expect("db");
        let listed = import_roc_list(&mut db, date(2026, 11, 12), ROC_LIST).await;
        listed.expect("roc list");
    }

    /// Presses a step's button from `b` that sends nothing: "Mail the letter" while the record has
    /// a phone shows the contact screen again.
    async fn press(&self, b: &Browser) -> (StatusCode, String) {
        let request = Request::post("/b/signup/letter")
            .header(header::HOST, "laftly.test")
            .header("sec-fetch-site", "same-origin")
            .header(header::COOKIE, &b.cookies)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("csrf={}", b.fields[0].1)))
            .expect("request");
        let (status, _, html) = answer(&self.app, request).await;
        (status, html)
    }

    /// Every license check as "number status", and every number still kept unbound.
    async fn numbers(&self) -> (Vec<String>, Vec<String>) {
        let all = |sql: &'static str| sqlx::query_scalar::<_, String>(sql).fetch_all(&self.pool);
        let checks = "SELECT license_number || ' ' || status FROM licensing.license_check \
                      ORDER BY checked_at";
        let kept = "SELECT typed_roc_number FROM businesses.signup \
                    WHERE typed_roc_number IS NOT NULL ORDER BY submitted_at";
        (
            all(checks).await.expect("checks"),
            all(kept).await.expect("kept"),
        )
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

    /// Everything stored of the one sign-up, its status and how many audit rows there are.
    async fn stored(&self) -> String {
        let sql = "SELECT concat(b.status, ' ', to_jsonb(b), to_jsonb(s), (SELECT count(*) \
                   FROM ops.audit_log)) FROM businesses.business b \
                   JOIN businesses.signup s ON s.business_id = b.id";
        let row = sqlx::query_scalar(sql).fetch_one(&self.pool);
        row.await.expect("one sign-up")
    }

    /// The stored agency licenses with `number`.
    async fn licenses(&self, number: &str) -> i64 {
        let sql = "SELECT count(*) FROM licensing.business_license WHERE license_number = $1";
        let stored = sqlx::query_scalar(sql).bind(number).fetch_one(&self.pool);
        stored.await.expect("licenses")
    }

    /// TXT-035: business texting switched on, so the form takes a text phone.
    async fn texting_on(&self) {
        let mut db = self.pool.acquire().await.expect("db");
        let owner = sqlx::types::Uuid::from_u128(0x3451);
        let now = "2026-11-10T19:00:00Z".parse().expect("time");
        let allowed = BusinessEligibility {
            answered_on: date(2026, 11, 4),
            reference: "FAKE-L3451-CASE".to_owned(),
            answer: "FAKE-L3451 answer text as received.".to_owned(),
            allowed: true,
            campaign_reference: "FAKE-L3451-CAMPAIGN".to_owned(),
        };
        let filed = file_business_eligibility(&mut db, owner, &allowed, now).await;
        filed.expect("filed");
        let on = switch_on(&mut db, Audience::Business, (owner, now)).await;
        assert!(on.expect("switched"));
    }

    async fn match_passed(&self) -> bool {
        let sql = "SELECT match_passed FROM businesses.signup";
        let row = sqlx::query_scalar(sql).fetch_one(&self.pool);
        row.await.expect("match")
    }
}

/// The same form again, by letter case and spaces too, keeps the one sign-up and shows its step.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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

/// L-3451, D-7642 (BIZ-001, BIZ-016, LIC-047): the names, pest attestation and license check are
/// stored with the sign-up or not at all: a write that fails stores nothing and binds nothing, and
/// the same form again is one whole sign-up.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3451_a_failed_name_or_license_write_stores_nothing(pool: PgPool) {
    let w = world(pool).await;
    let mut b = w.browser().await;
    let fails = [
        (
            "ALTER TABLE businesses.business_name RENAME TO gone",
            "ALTER TABLE businesses.gone RENAME TO business_name",
        ),
        (
            "ALTER TABLE licensing.business_license RENAME TO gone",
            "ALTER TABLE licensing.gone RENAME TO business_license",
        ),
        (
            "ALTER TABLE licensing.license_check RENAME TO gone",
            "ALTER TABLE licensing.gone RENAME TO license_check",
        ),
    ];
    for (breaks, mends) in fails {
        w.run(breaks).await;
        let failed = w.submit(&mut b, &PEST).await;
        w.run(mends).await;
        assert_eq!(failed.0, StatusCode::INTERNAL_SERVER_ERROR, "{breaks}");
        assert_eq!(w.made().await, (0, 0, 0), "{breaks}");
        assert!(!b.cookies.contains("laftly-signup"), "{breaks}");
    }
    let agency = [("category", "home_inspection"), ("btr_number", "HI-1234")];
    w.run(fails[1].0).await;
    let failed = w.submit(&mut b, &agency).await;
    w.run(fails[1].1).await;
    assert_eq!(failed.0, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(w.made().await, (0, 0, 0), "agency number");
    assert!(!b.cookies.contains("laftly-signup"), "agency number");
    assert_eq!(w.submit(&mut b, &PEST).await.0, StatusCode::OK);
    assert_eq!(w.made().await, (1, 1, 1));
    assert_eq!(w.licenses("PM-1234").await, 1);
}

/// L-3451, D-7642 (LIC-047, D-4310): the same pest or agency number again is the same sign-up;
/// another number is another one, so no typed change is dropped.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3451_the_same_license_numbers_again_keep_one_sign_up(pool: PgPool) {
    let w = world(pool).await;
    let mut b = w.browser().await;
    for _ in 0..2 {
        assert_eq!(w.submit(&mut b, &PEST).await.0, StatusCode::OK);
    }
    assert_eq!(
        (w.made().await, w.licenses("PM-1234").await),
        ((1, 1, 1), 1)
    );
    let mut other = PEST;
    other[3].1 = "PM-9876";
    assert_eq!(w.submit(&mut b, &other).await.0, StatusCode::OK);
    assert_eq!(w.made().await, (2, 2, 2));
    let mut b = w.browser().await;
    let typed = |n| [("category", "home_inspection"), ("btr_number", n)];
    for (number, made) in [("HI-1234", 3), ("HI-1234", 3)] {
        w.submit(&mut b, &typed(number)).await;
        assert_eq!(w.made().await.0, made, "{number}");
    }
}

/// L-3451, D-7642 (CON-019, CALL-012): a sign-up with texts whose record could not be read is
/// finished by its own browser, its phone its own; the form without texts, or with another phone,
/// is another sign-up.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3451_a_sign_up_with_texts_is_finished_by_its_own_browser(pool: PgPool) {
    let w = world(pool).await;
    w.texting_on().await;
    let mut b = w.texts_browser().await;
    let good = std::fs::read(&w.record).expect("record");
    std::fs::write(&w.record, "license_number\n").expect("bad record");
    let first = w.submit(&mut b, &TEXTS).await;
    assert_eq!(first.0, StatusCode::SERVICE_UNAVAILABLE);
    std::fs::write(&w.record, good).expect("good record");
    let again = w.submit(&mut b, &TEXTS).await;
    assert_eq!(again.0, StatusCode::OK);
    assert!(again.1.contains("-0142") && w.match_passed().await);
    assert_eq!(w.made().await, (1, 1, 1));
    let bound = b.cookies.clone();
    w.submit(&mut b, &[]).await;
    assert_eq!(w.made().await, (2, 2, 2), "texts dropped");
    b.cookies = bound;
    let other = [TEXTS[0], ("text_phone", "928-555-0178")];
    w.submit(&mut b, &other).await;
    assert_eq!(w.made().await, (3, 3, 3), "another phone");
}

/// L-3451, SEC-019: nobody else finishes it: another browser that types the same form, phone
/// included, has no binding cookie, so it is refused and nothing is stored or matched.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3451_another_browser_never_finishes_a_sign_up(pool: PgPool) {
    let w = world(pool).await;
    w.texting_on().await;
    let good = std::fs::read(&w.record).expect("record");
    let mut b = w.texts_browser().await;
    std::fs::write(&w.record, "license_number\n").expect("bad record");
    let first = w.submit(&mut b, &TEXTS).await;
    assert_eq!(first.0, StatusCode::SERVICE_UNAVAILABLE);
    std::fs::write(&w.record, good).expect("good record");
    let mut other = w.texts_browser().await;
    let taken = w.submit(&mut other, &TEXTS).await;
    assert_eq!(taken.0, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(w.made().await, (1, 1, 1));
    let sql = "SELECT NOT match_passed FROM businesses.signup";
    let unmatched = sqlx::query_scalar::<_, bool>(sql).fetch_one(&w.pool);
    assert!(unmatched.await.expect("match"));
}

/// D-7642 (BIZ-016, BIZ-020, SEC-019): a sign-up in review for its name, posted again by its own
/// browser, is the same business, still in review with nothing about it changed. It keeps its
/// identity step, which the owner's approval needs, and shows the review screen once all is done.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3451_a_flagged_sign_up_posted_again_stays_in_review(pool: PgPool) {
    let w = world(pool).await;
    let named = [("business_name", "Fake Fixers")];
    let mut b = w.browser().await;
    assert_eq!(w.submit(&mut b, &named).await.0, StatusCode::OK);
    let before = w.stored().await;
    assert!(before.starts_with("needs_review "));
    let again = w.submit(&mut b, &named).await;
    assert!(again.0 == StatusCode::OK && again.1.contains("Send the code"));
    assert_eq!(w.made().await, (1, 1, 1));
    assert_eq!(w.stored().await, before);
    w.run("UPDATE businesses.signup SET identity_step = 'text', code_done = true")
        .await;
    w.run("UPDATE businesses.mailbox_check SET open = false, verified_at = now()")
        .await;
    let before = w.stored().await;
    let done = w.submit(&mut b, &named).await;
    assert!(done.0 == StatusCode::OK && done.1.contains("wait for a review by hand"));
    assert_eq!(w.stored().await, before);
}

/// D-7642 (BIZ-016, CON-019, CALL-012): with no record contact and a text phone, the form again is
/// not refused over its own phone: the same business, unchanged, and the review screen.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3451_no_contact_with_texts_posted_again_shows_the_review_screen(pool: PgPool) {
    let w = world(pool).await;
    w.texting_on().await;
    std::fs::remove_file(&w.record).expect("no record");
    let mut b = w.texts_browser().await;
    assert_eq!(w.submit(&mut b, &TEXTS).await.0, StatusCode::OK);
    let before = w.stored().await;
    assert!(before.starts_with("needs_review "));
    let again = w.submit(&mut b, &TEXTS).await;
    assert_eq!(again.0, StatusCode::OK);
    assert!(again.1.contains("wait for a review by hand"));
    assert_eq!((w.made().await, w.stored().await), ((1, 1, 1), before));
}

/// D-7629, D-7642 (BIZ-001, BIZ-016, BIZ-021): a garage door business (R-60) signs up with no
/// waitlist and passes its match, and its form posted again is the same sign-up; with another
/// trade it is another one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3451_a_garage_door_business_signs_up_and_again_like_any_trade(pool: PgPool) {
    let w = world(pool).await;
    let list = "license_number,class,status,issued_on\nROC100001,R-60,Active,2015-06-01\n";
    let mut db = w.pool.acquire().await.expect("db");
    let listed = import_roc_list(&mut db, date(2026, 11, 13), list).await;
    listed.expect("roc list");
    drop(db);
    let garage = [("category", "garage_doors")];
    let mut b = w.browser().await;
    for _ in 0..2 {
        let (status, html) = w.submit(&mut b, &garage).await;
        assert!(status == StatusCode::OK && html.contains("Send the code"));
        assert!(html.contains("-0142") && w.match_passed().await);
        assert_eq!(w.made().await, (1, 1, 1));
    }
    let sql = "SELECT trades FROM businesses.signup";
    let trades = sqlx::query_scalar::<_, Vec<String>>(sql).fetch_one(&w.pool);
    assert_eq!(trades.await.expect("trades"), ["garage_doors"]);
    let both = [
        ("category", "garage_doors"),
        ("category", "plumbing_repair"),
    ];
    assert_eq!(w.submit(&mut b, &both).await.0, StatusCode::OK);
    assert_eq!(w.made().await, (2, 2, 2), "another trade");
}

/// Nothing checked and `kept` still unbound, or the reverse.
fn numbers(checks: &[&str], kept: &[&str]) -> (Vec<String>, Vec<String>) {
    let owned = |all: &[&str]| all.iter().map(|s| (*s).to_owned()).collect();
    (owned(checks), owned(kept))
}

/// L-3452, D-7682 (LIC-006, A11Y-030, WEB-019): a trade that needs an ROC license is refused with
/// a blank number, in the page's language, and stores nothing; a trade that needs none is not.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3452_a_blank_roc_number_is_refused_on_the_form(pool: PgPool) {
    let w = world(pool).await;
    let mut b = w.browser().await;
    let cases = [
        ("", "en", "Enter your ROC license number."),
        ("   ", "es", "Escriba su número de licencia del ROC."),
    ];
    for (number, lang, words) in cases {
        for trade in ["plumbing_repair", "alarm_systems"] {
            let typed = [("roc_number", number), ("lang", lang), ("category", trade)];
            let (status, html) = w.submit(&mut b, &typed).await;
            assert_eq!(status, StatusCode::OK);
            let beside = format!("<span id=\"roc-number-error\" class=\"error\">{words}</span>");
            assert!(html.contains(&beside), "{trade} {lang}");
            assert!(html.contains(&format!("<a href=\"#roc-number\">{words}</a>")));
            assert!(html.contains("value=\"Example Plumbing Co\""), "kept");
            assert_eq!(w.made().await, (0, 0, 0));
        }
    }
    assert!(!b.cookies.contains("laftly-signup"));
    let none = [("roc_number", ""), ("category", "house_cleaning")];
    assert_eq!(w.submit(&mut b, &none).await.0, StatusCode::OK);
    assert_eq!(w.made().await, (1, 1, 1));
}

/// L-3452, D-7682 (LIC-007, BIZ-016, SEC-019): a number typed before any ROC list is kept with the
/// sign-up, which answers 503; once a list exists the same browser's next step binds it, once, and
/// goes on. The same form again meanwhile is the same sign-up.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3452_a_number_typed_before_any_list_is_bound_at_the_next_step(pool: PgPool) {
    let w = listless_world(pool).await;
    let mut b = w.browser().await;
    let typed = [("roc_number", "roc 100001")];
    for _ in 0..2 {
        let (status, _) = w.submit(&mut b, &typed).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(w.press(&b).await.0, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(w.made().await, (1, 1, 1));
        assert_eq!(w.numbers().await, numbers(&[], &["ROC100001"]));
    }
    w.list_imported().await;
    for _ in 0..2 {
        let (status, html) = w.press(&b).await;
        assert!(status == StatusCode::OK && html.contains("-0142"));
        assert!(html.contains("Send the code") && w.match_passed().await);
        assert_eq!(w.numbers().await, numbers(&["ROC100001 active"], &[]));
    }
    let (status, html) = w.submit(&mut b, &typed).await;
    assert!(status == StatusCode::OK && html.contains("Send the code"));
    assert_eq!(w.made().await, (1, 1, 1));
}

/// L-3452, D-7682: the same form posted again is a next step too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3452_the_same_form_again_binds_the_kept_number(pool: PgPool) {
    let w = listless_world(pool).await;
    let mut b = w.browser().await;
    w.submit(&mut b, &[]).await;
    w.list_imported().await;
    let (status, html) = w.submit(&mut b, &[]).await;
    assert!(status == StatusCode::OK && html.contains("Send the code"));
    assert!(w.match_passed().await);
    assert_eq!(w.made().await, (1, 1, 1));
    assert_eq!(w.numbers().await, numbers(&["ROC100001 active"], &[]));
}

/// L-3452, D-7682, SEC-019: only the sign-up's own browser binds its number. Without the binding
/// cookie a step is refused, and the same form from another browser is that browser's own sign-up.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3452_another_browser_cannot_bind_a_kept_number(pool: PgPool) {
    let w = listless_world(pool).await;
    let mut b = w.browser().await;
    w.submit(&mut b, &[]).await;
    w.list_imported().await;
    let mut other = w.browser().await;
    assert_eq!(w.press(&other).await.0, StatusCode::FORBIDDEN);
    assert_eq!(w.numbers().await, numbers(&[], &["ROC100001"]));
    assert_eq!(w.submit(&mut other, &[]).await.0, StatusCode::OK);
    assert_eq!(w.press(&other).await.0, StatusCode::OK);
    assert_eq!(w.made().await, (2, 2, 2));
    let (checks, kept) = w.numbers().await;
    assert_eq!(
        (checks.len(), kept.len()),
        (1, 1),
        "the first stays unbound"
    );
    assert_eq!(w.press(&b).await.0, StatusCode::OK);
    assert_eq!(w.numbers().await.1.len(), 0);
}

/// L-3452, D-7682 (LIC-007, BIZ-016): a kept number the first list does not show is bound as not
/// listed, passes no match and, with no record, waits for the owner, as it would with a list.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3452_a_kept_number_not_on_the_list_never_passes(pool: PgPool) {
    let w = listless_world(pool).await;
    let mut b = w.browser().await;
    let typed = [("roc_number", "ROC999999")];
    let (status, _) = w.submit(&mut b, &typed).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    w.list_imported().await;
    let (status, html) = w.press(&b).await;
    assert!(status == StatusCode::OK && html.contains("Your sign-up is saved"));
    assert!(w.stored().await.starts_with("needs_review "));
    assert!(!w.match_passed().await);
    assert_eq!(w.numbers().await, numbers(&["ROC999999 not_listed"], &[]));
}

/// L-3452, D-7682 (CALL-012, A11Y-030, WEB-019): a changed ROC number with the text phone this
/// browser's own sign-up holds is no server error: the form comes back saying so and nothing new
/// is stored. A failed read of the phone is the bare failure (D-7412).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3452_a_changed_number_with_the_same_text_phone_is_told_so(pool: PgPool) {
    let w = world(pool).await;
    w.texting_on().await;
    let mut b = w.texts_browser().await;
    assert_eq!(w.submit(&mut b, &TEXTS).await.0, StatusCode::OK);
    let words = [
        ("en", "That phone is on the sign-up you already started."),
        (
            "es",
            "Ese teléfono ya está en el registro que usted empezó.",
        ),
    ];
    for (lang, words) in words {
        let changed = [TEXTS[0], TEXTS[1], ("roc_number", "ROC200001")];
        let typed: Vec<_> = changed.into_iter().chain([("lang", lang)]).collect();
        let (status, html) = w.submit(&mut b, &typed).await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains(&format!("class=\"error\">Error: {words}")));
        assert!(html.contains("<a href=\"#text-phone\">"));
        assert_eq!(w.made().await, (1, 1, 1));
    }
    w.run("ALTER TABLE messaging.sender_directory RENAME TO gone")
        .await;
    let changed = [TEXTS[0], TEXTS[1], ("roc_number", "ROC200001")];
    let failed = w.submit(&mut b, &changed).await;
    w.run("ALTER TABLE messaging.gone RENAME TO sender_directory")
        .await;
    assert_eq!(failed.0, StatusCode::INTERNAL_SERVER_ERROR, "D-7412");
    assert_eq!(w.made().await, (1, 1, 1));
}
