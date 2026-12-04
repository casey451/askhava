//! CR-PORTALS P01 (T935, D-6246; TD-INT-48: INT-044, CARD-013, D-5082, D-5084) through the
//! assembled router: her "Send this photo" or "Take it off" acts only on the photo her preview
//! showed (the form's `photo_id`), so a stale or repeated press from an older preview never
//! confirms or removes a later photo she has not seen, and a press without the field is refused.
//! The controls: the current preview, another homeowner's request and a card already shown.
//! ChatGPT's TESTS-PORTALS draft, copied and checked against the goal; fake data only.

use askhava_adapters::api::LocalStorage;
use askhava_core::api::{Settings, TestControl};
use askhava_intake::api::rules::{Inbound, Settings as IntakeSettings};
use askhava_intake::api::{Answer, TextIn, confirmed_photos, receive_text, record_answer};
use askhava_jobs::api::{create, job_number};
use askhava_ops::api::Actor;
use askhava_portals::api::{CookieJar, Realm, csrf_token, start_session};
use askhava_privacy::api::{NewContact, Vault, job_photos, store_contact};
use askhava_server::homeowner_portal::PhotoParts;
use askhava_server::{RouterParts, build_router, webhooks};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

const ID_SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const BOUNDARY: &str = "fakeboundary674";

/// Test harness helper.
fn vault_key(byte: u8) -> SecretString {
    SecretString::from(format!("1:{}", STANDARD.encode([byte; 32])))
}

/// The assembled router with the webhooks and the photo parts over a fresh scratch folder.
fn app(pool: &PgPool) -> Router {
    let mut pairs: Vec<(String, String)> = [
        ("ASKHAVA_APP_ENV", "dev"),
        ("ASKHAVA_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("ASKHAVA_PUBLIC_BASE_URL", "https://askhava.example"),
        ("ASKHAVA_ID_SECRET", ID_SECRET),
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
        ("ASKHAVA_TWILIO_VERIFY_BASE_URL", "http://127.0.0.1:1"),
        ("ASKHAVA_TWILIO_BASE_URL", "http://127.0.0.1:1"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    let key = |b: u8| format!("1:{}", STANDARD.encode([b; 32]));
    pairs.push(("VAULT_KEY".to_owned(), key(0x51)));
    pairs.push(("VAULT_INDEX_KEY".to_owned(), key(0x52)));
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let control = TestControl::from_settings(&settings, pairs.clone()).expect("test control");
    let hooks = webhooks(&settings, pool.clone(), pairs).expect("hooks");
    let folder = std::env::temp_dir().join(format!("t674-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&folder).expect("scratch folder");
    let storage = LocalStorage::new(&format!("file://{}", folder.display())).expect("storage");
    let secret = SecretString::from(ID_SECRET.to_owned());
    let photos = PhotoParts::new(&vault_key(0x51), storage, secret).expect("photo parts");
    let parts = RouterParts::from((hooks, None, None, None)).with_photos(Some(photos));
    build_router(pool.clone(), control.router(), parts)
}

/// A fake homeowner on `phone` with a session, her request and its job: (jar, job, number,
/// request).
async fn homeowner(pool: &PgPool, phone: &str) -> (CookieJar, Uuid, i64, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    let vault = Vault::new(&vault_key(0x51), &vault_key(0x52), &url).expect("vault");
    let new = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..NewContact::default()
    };
    let contact = store_contact(&mut db, &vault, &new).await.expect("contact");
    let now = Timestamp::now() - SignedDuration::from_hours(1);
    let inbound = Inbound {
        words: "my sink leaks",
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound,
        received_at: now,
    };
    let secret = SecretString::from(ID_SECRET.to_owned());
    let handled = receive_text(&mut db, &secret, &text, IntakeSettings::default()).await;
    let conversation = handled.expect("request").conversation.expect("open");
    let job = create(&mut db, now, false, Actor::System)
        .await
        .expect("job");
    let code = job.simple().to_string();
    let named = Answer {
        conversation,
        question: "job.plumbing.p0",
        options: Some(&[(code.as_str(), "fakejob")]),
        words: "fakejob",
        reply: (Uuid::new_v4(), now),
    };
    record_answer(&mut db, &named).await.expect("her job");
    let number = job_number(&mut db, job).await.expect("number");
    let life = SignedDuration::from_hours(24);
    let who = (Realm::Homeowner, contact);
    let jar = start_session(&mut db, CookieJar::new(), who, life, now).await;
    (jar.expect("session"), job, number, conversation)
}

/// Test harness helper.
fn crc(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// A fake photo: a black 8-bit grayscale PNG of `width` by `height`, stored without compression.
fn png(width: usize, height: usize) -> Vec<u8> {
    let be = |n: usize| u32::try_from(n).expect("fits").to_be_bytes();
    let raw = vec![0_u8; (width + 1) * height];
    let mut data = vec![0x78, 0x01];
    let blocks = raw.chunks(65_535).count();
    for (i, block) in raw.chunks(65_535).enumerate() {
        let len = u16::try_from(block.len()).expect("block");
        data.push(u8::from(i + 1 == blocks));
        data.extend(len.to_le_bytes());
        data.extend((!len).to_le_bytes());
        data.extend(block);
    }
    data.extend(be(((raw.len() % 65_521) << 16) | 1));
    let header = [&be(width)[..], &be(height)[..], &[8, 0, 0, 0, 0]].concat();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, body) in [(b"IHDR", header), (b"IDAT", data), (b"IEND", Vec::new())] {
        let named = [&kind[..], &body[..]].concat();
        out.extend(be(body.len()));
        out.extend(&named);
        out.extend(crc(&named).to_be_bytes());
    }
    out
}

/// What a post carries: an upload or a form-encoded answer.
enum Post {
    File(Vec<u8>),
    Form(String),
}

/// `GET path`, or `POST path` with `post` and the jar's CSRF token in place of `{csrf}`.
fn request(path: &str, jar: &CookieJar, post: Option<Post>) -> Request<Body> {
    let cookie: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let builder = Request::builder()
        .uri(path)
        .header(header::HOST, "askhava.example")
        .header(header::COOKIE, cookie.join("; "))
        .header("sec-fetch-site", "same-origin");
    let token = csrf_token(jar).unwrap_or_default();
    let request = match post {
        None => builder.method("GET").body(Body::empty()),
        Some(Post::Form(form)) => builder
            .method("POST")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(form.replace("{csrf}", &token))),
        Some(Post::File(file)) => {
            let part = |name: &str| {
                format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"")
            };
            let mut body = format!(
                "{}\r\n\r\n{token}\r\n{}; filename=\"fake.png\"\r\n\r\n",
                part("csrf"),
                part("photo")
            )
            .into_bytes();
            body.extend(file);
            body.extend(format!("\r\n--{BOUNDARY}--\r\n").into_bytes());
            builder
                .method("POST")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={BOUNDARY}"),
                )
                .body(Body::from(body))
        }
    };
    request.expect("request")
}

/// One answer: status, content type and body. Every answer must be `no-store` (SEC-034).
async fn call(
    app: &Router,
    path: &str,
    jar: &CookieJar,
    post: Option<Post>,
) -> (u16, String, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(request(path, jar, post))
        .await
        .expect("answer");
    let (parts, body) = response.into_parts();
    let text = |name| {
        parts
            .headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    };
    assert_eq!(
        text(header::CACHE_CONTROL),
        "no-store",
        "{path} is no-store (SEC-034)"
    );
    let bytes = to_bytes(body, 1 << 22).await.expect("body");
    (
        parts.status.as_u16(),
        text(header::CONTENT_TYPE),
        bytes.to_vec(),
    )
}

/// `job`'s stored photos, newest first, and how many of them she confirmed.
async fn photos(pool: &PgPool, job: Uuid) -> (Vec<Uuid>, usize) {
    let mut db = pool.acquire().await.expect("db");
    let stored = job_photos(&mut db, job).await.expect("photos");
    let confirmed = confirmed_photos(&mut db, job).await.expect("confirmed");
    (stored, confirmed.len())
}

/// Capture the submitted fields from the actual preview, not a fabricated future photo ID.
async fn preview(app: &Router, jar: &CookieJar, number: i64, width: usize) -> String {
    let path = format!("/h/requests/{number}/photos");
    let (status, _, body) = call(app, &path, jar, Some(Post::File(png(width, 320)))).await;
    assert_eq!(status, 200);
    let html = String::from_utf8(body).expect("HTML");
    let form = html.split_once("<form ").expect("preview form").1;
    let form = form.split_once("</form>").expect("form end").0;
    let mut fields = Vec::new();
    for input in form.split("<input ").skip(1) {
        let tag = input.split('>').next().expect("input");
        if !tag.contains("type=\"hidden\"") {
            continue;
        }
        let attr = |name: &str| -> String {
            let needle = format!("{name}=\"");
            tag.split_once(&needle)
                .expect("attribute")
                .1
                .split('"')
                .next()
                .expect("value")
                .to_owned()
        };
        let escape = |s: String| s.bytes().map(|x| format!("%{x:02X}")).collect::<String>();
        fields.push(format!(
            "{}={}",
            escape(attr("name")),
            escape(attr("value"))
        ));
    }
    assert!(!fields.is_empty());
    fields.join("&")
}

/// The single number `sql` reads, through `query_to_xml` as `step_up_duplicate_fields.rs`'s
/// `count` reads (the same compiled query, so no new `.sqlx/` entry).
async fn count(pool: &PgPool, sql: &str) -> i64 {
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await;
    v.expect("value").parse().expect("number")
}

/// Preview B after A, a pause apart, and prove A's stored row is strictly older than B's.
async fn preview_b_after(app: &Router, pool: &PgPool, jar: &CookieJar, number: i64, a: Uuid) {
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    preview(app, jar, number, 401).await;
    let older = format!(
        "SELECT count(*) AS v FROM privacy.photo a JOIN privacy.photo b ON a.job_id = b.job_id \
         WHERE a.id = '{a}' AND b.id <> a.id AND a.stored_at < b.stored_at"
    );
    assert_eq!(
        count(pool, &older).await,
        1,
        "A must be strictly older than B"
    );
}

/// Read the actual card photo list and the number of positive answer rows for one photo.
async fn approval(pool: &PgPool, job: Uuid, conversation: Uuid, photo: Uuid) -> (bool, i64) {
    let mut db = pool.acquire().await.expect("db");
    let card = confirmed_photos(&mut db, job).await.expect("card photos");
    let sql = format!(
        "SELECT count(*) AS v FROM intake.intake_answer WHERE conversation_id = '{conversation}' \
         AND question_id = 'photo_ok' AND choice = '{}'",
        photo.simple()
    );
    (card.contains(&photo), count(pool, &sql).await)
}

/// INT-044/CARD-013: a retained preview can only answer A, never B.
async fn stale(pool: PgPool, answer: &str, presses: usize) {
    let app = app(&pool);
    let (jar, job, number, conversation) = homeowner(&pool, "+19285550141").await;
    let path = format!("/h/requests/{number}/photos");
    let a_form = preview(&app, &jar, number, 400).await;
    let a = photos(&pool, job).await.0[0];
    preview_b_after(&app, &pool, &jar, number, a).await;
    let b = photos(&pool, job)
        .await
        .0
        .into_iter()
        .find(|id| *id != a)
        .expect("B");
    for _ in 0..presses {
        let post = Post::Form(format!("{a_form}&answer={answer}"));
        let status = call(&app, &path, &jar, Some(post)).await.0;
        assert!(status < 500, "answer must not error");
    }
    let stored = photos(&pool, job).await.0;
    assert!(stored.contains(&b), "unviewed B must not be removed");
    assert_eq!(approval(&pool, job, conversation, b).await, (false, 0));
    let (shown, rows) = approval(&pool, job, conversation, a).await;
    assert!(rows <= 1 && shown == (rows == 1));
    if answer == "remove" {
        assert_eq!(rows, 0);
        let audit =
            "SELECT count(*) AS v FROM ops.audit_log WHERE action = 'privacy.photo_removed'";
        let removed = count(&pool, audit).await;
        assert_eq!(removed, if stored.contains(&a) { 0 } else { 1 });
    }
}

/// INT-044: wrong preview cannot approve B.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_stale_yes(pool: PgPool) {
    stale(pool, "yes", 1).await;
}
/// INT-044: wrong preview cannot remove B.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_stale_remove(pool: PgPool) {
    stale(pool, "remove", 1).await;
}
/// CARD-013: double press cannot approve the other image.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_double_yes(pool: PgPool) {
    stale(pool, "yes", 2).await;
}
/// INT-044: double remove cannot remove the other image.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_double_remove(pool: PgPool) {
    stale(pool, "remove", 2).await;
}
/// CARD-013: current preview and repeated confirmation are a positive pin.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_current_preview(pool: PgPool) {
    let app = app(&pool);
    let (jar, job, number, conversation) = homeowner(&pool, "+19285550142").await;
    let form = preview(&app, &jar, number, 400).await;
    let photo = photos(&pool, job).await.0[0];
    let path = format!("/h/requests/{number}/photos");
    for _ in 0..2 {
        call(
            &app,
            &path,
            &jar,
            Some(Post::Form(format!("{form}&answer=yes"))),
        )
        .await;
    }
    assert_eq!(approval(&pool, job, conversation, photo).await, (true, 1));
}
/// D-5084: a different homeowner's job cannot be answered.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_wrong_job(pool: PgPool) {
    let app = app(&pool);
    let (jar, _, number, _) = homeowner(&pool, "+19285550143").await;
    let (other, job, n, conversation) = homeowner(&pool, "+19285550144").await;
    let form = preview(&app, &jar, number, 400).await;
    preview(&app, &other, n, 401).await;
    let photo = photos(&pool, job).await.0[0];
    let path = format!("/h/requests/{n}/photos");
    call(
        &app,
        &path,
        &jar,
        Some(Post::Form(format!("{form}&answer=yes"))),
    )
    .await;
    assert_eq!(approval(&pool, job, conversation, photo).await, (false, 0));
    let own = format!("/h/requests/{number}/photos");
    let csrf = form.split('&').next().expect("csrf field");
    for answer in ["yes", "remove"] {
        let named = format!("{csrf}&photo_id={photo}&answer={answer}");
        let status = call(&app, &own, &jar, Some(Post::Form(named))).await.0;
        assert_eq!(
            status, 200,
            "her own request, another job's photo: nothing changes"
        );
    }
    assert!(
        photos(&pool, job).await.0.contains(&photo),
        "the other job's photo stays"
    );
    assert_eq!(approval(&pool, job, conversation, photo).await, (false, 0));
}
/// D-5082: no answer after the card is shown.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_card_already_shown(pool: PgPool) {
    let app = app(&pool);
    let (jar, job, number, conversation) = homeowner(&pool, "+19285550145").await;
    let form = preview(&app, &jar, number, 400).await;
    let photo = photos(&pool, job).await.0[0];
    let card = format!("card.{}", job.simple());
    let shown = Answer {
        conversation,
        question: &card,
        options: Some(&[("shown.fake.1", "shown")]),
        words: "shown",
        reply: (Uuid::new_v4(), Timestamp::now()),
    };
    let mut db = pool.acquire().await.expect("db");
    record_answer(&mut db, &shown).await.expect("shown");
    drop(db);
    let path = format!("/h/requests/{number}/photos");
    for answer in ["yes", "remove"] {
        let status = call(
            &app,
            &path,
            &jar,
            Some(Post::Form(format!("{form}&answer={answer}"))),
        )
        .await
        .0;
        assert_eq!(status, 409);
    }
    assert_eq!(approval(&pool, job, conversation, photo).await, (false, 0));
    assert!(photos(&pool, job).await.0.contains(&photo));
}

/// D-6246: a press that names no photo, or a malformed one, is refused as a 400 and touches no
/// photo, even with one waiting; the same press naming the previewed photo then confirms it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn p01_press_without_the_photo_field_is_refused(pool: PgPool) {
    let app = app(&pool);
    let (jar, job, number, conversation) = homeowner(&pool, "+19285550146").await;
    let form = preview(&app, &jar, number, 400).await;
    let photo = photos(&pool, job).await.0[0];
    let path = format!("/h/requests/{number}/photos");
    for post in [
        "csrf={csrf}&answer=yes",
        "csrf={csrf}&answer=remove",
        "csrf={csrf}&answer=yes&photo_id=fake",
        "csrf={csrf}&answer=remove&photo_id=",
    ] {
        let status = call(&app, &path, &jar, Some(Post::Form(post.to_owned())))
            .await
            .0;
        assert_eq!(status, 400, "{post}");
    }
    assert!(photos(&pool, job).await.0.contains(&photo));
    assert_eq!(approval(&pool, job, conversation, photo).await, (false, 0));
    let yes = Some(Post::Form(format!("{form}&answer=yes")));
    assert_eq!(call(&app, &path, &jar, yes).await.0, 200);
    assert_eq!(approval(&pool, job, conversation, photo).await, (true, 1));
}
