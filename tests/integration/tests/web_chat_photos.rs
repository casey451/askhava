//! T859, T996; TD-INT-27, TD-INT-48, TD-INT-49, TD-SEC-72, TD-SEC-73, TD-CON-03;
//! INT-044, TXT-034, SEC-042, CON-021; D-5848, D-5989, D-5997, D-6036, D-6157.
//! Fake data only. The legacy router and carrier path are real; T996 adds the fixture-only
//! verified page-dispatch router (real route, real CSRF guard); T997 binds the remaining vectors.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_core::api::{Claimed, MIGRATOR};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    ChatError, ChatSettings, Checked, CodeStep, JobStart, Opened, PHOTO_ASK_TEMPLATE,
    PHOTO_REASK_TEMPLATE, PICTURE_TEXT_KIND, PhotoText, PictureKeys, PictureSource, TextIn,
    begin_job, check_code, may_text_request, note_picture_text, photo_text, picture_payload,
    receive_text, run_picture_text_at, send_code, start_chat,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::{MediaState, PhotoError, PhotoTaken, PictureText, Vault, job_photos};
use secrecy::SecretString;
use sqlx::{PgConnection, PgPool, types::Uuid};
use tower::ServiceExt;

/// The composition root, `app/server/src/lib.rs`, compiled into this test crate (D-6551, D-736).
#[path = r"../../../app/server/src/lib.rs"]
#[allow(
    dead_code,
    reason = "only the router, its parts and the chat code helpers are called here"
)]
mod server;
use server::*;

#[path = "support/site_warnings.rs"]
mod site_warnings;

/// The chat page's step-9 upload route (T996), mounted only by the fixture router before T801.
const UPLOAD: &str = laftly_site::api::REQUEST_PHOTOS;
const PRE: &str = "__Host-laftly-pre";
const WORDS: &str = "my kitchen sink leaks";

/// Fixed fake key.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-0859".to_owned())
}

/// Fake vault, same construction as web_chat_stops.rs.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x36), &key(0x63), &url).expect("vault")
}

/// Fake code verifier that never calls a vendor.
struct FakeCode;
impl CodeStep for FakeCode {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Accept a fake send.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Accept the known test code only.
    async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == "123456")
    }
}

/// Existing verified session path, not the missing prepared step-9 dispatcher.
async fn web(db: &mut PgConnection) -> (Uuid, Uuid) {
    let key = SecretString::from("0123456789abcdef0123456789abcdef".to_owned());
    let number = SecretString::from("+19285550159".to_owned());
    let vault = vault();
    let now = Timestamp::now();
    let session = start_chat(db, &key, None, now).await.expect("session");
    assert_eq!(
        send_code(db, (&vault, &FakeCode), &key, &number, now).await,
        Ok(true)
    );
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let checked = check_code(
        db,
        (&secret(), &vault, &FakeCode),
        &key,
        (&number, "123456"),
        (settings, now),
    )
    .await
    .expect("check");
    let Checked::Verified(request, _) = checked else {
        panic!("verified");
    };
    let contact: Uuid =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(db)
            .await
            .expect("contact");
    (request, contact)
}

/// One fake carrier-shaped input for the real photo reply API.
fn msg(contact: Uuid) -> TextIn<'static> {
    TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound: Inbound {
            words: WORDS,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: Timestamp::now(),
    }
}

/// Total rows, including unintended recipients.
async fn rows(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox")
        .fetch_one(db)
        .await
        .expect("rows")
}

/// Web photo replies never fall back to SMS, even during the legacy chat exemption.
#[sqlx::test(migrator = "MIGRATOR")]
async fn web_photo_text_queues_no_sms(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, contact) = web(&mut db).await;
    assert!(!may_text_request(&mut db, request).await.expect("consent"));
    let before = rows(&mut db).await;
    let result = photo_text(
        &mut db,
        &secret(),
        (&msg(contact), request),
        PhotoText::ReAsk,
        false,
    )
    .await
    .expect("reply");
    assert!(result.is_none());
    assert_eq!(rows(&mut db).await, before);
}

/// Positive control: a carrier request's photo reply still queues its original template.
#[sqlx::test(migrator = "MIGRATOR")]
async fn sms_photo_text_unchanged(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::new_v4();
    let request = receive_text(&mut db, &secret(), &msg(contact), Settings::default())
        .await
        .expect("open")
        .conversation
        .expect("request");
    assert!(may_text_request(&mut db, request).await.expect("consent"));
    let before = rows(&mut db).await;
    let queued = photo_text(
        &mut db,
        &secret(),
        (&msg(contact), request),
        PhotoText::ReAsk,
        false,
    )
    .await
    .expect("reply")
    .expect("text");
    let row: (String, Uuid) =
        sqlx::query_as("SELECT template_id, recipient_id FROM messaging.outbox WHERE id = $1")
            .bind(queued.outbox_id)
            .fetch_one(&mut *db)
            .await
            .expect("row");
    assert_eq!(row, (PHOTO_REASK_TEMPLATE.to_owned(), contact));
    assert_eq!(rows(&mut db).await, before + 1);
}

/// Existing assembled router, intentionally without an opt-in photo route.
fn router(pool: &PgPool) -> Router {
    build_router(
        pool.clone(),
        Router::new(),
        RouterParts::from((None, None, None, None)),
    )
}

/// HTTP against the assembled router, retaining its cross-site middleware.
async fn send(
    app: &Router,
    method: &str,
    path: &str,
    cookie: &str,
    site: &str,
    content_type: &str,
    body: Vec<u8>,
) -> axum::response::Response {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "laftly.test")
        .header(header::COOKIE, cookie)
        .header("sec-fetch-site", site)
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .expect("request");
    app.clone().oneshot(request).await.expect("response")
}

/// Browser's actual pre-session token and cookie from GET /request.
async fn browser(app: &Router) -> (String, String) {
    let page = send(
        app,
        "GET",
        "/request",
        "",
        "same-origin",
        "application/x-www-form-urlencoded",
        vec![],
    )
    .await;
    assert_eq!(page.status(), StatusCode::OK);
    let cookie = page
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok()?.split(';').next())
        .find(|s| s.starts_with(PRE))
        .expect("cookie")
        .to_owned();
    let body = to_bytes(page.into_body(), 1 << 20).await.expect("body");
    let body = String::from_utf8(body.to_vec()).expect("html");
    let token = body
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .expect("token");
    (cookie, token.to_owned())
}

/// The ordinary form cap is not expanded for multipart uploads.
#[sqlx::test(migrator = "MIGRATOR")]
async fn ordinary_request_keeps_64k_cap(pool: PgPool) {
    let app = router(&pool);
    let (cookie, token) = browser(&app).await;
    let body = format!("csrf={token}&words={}", "x".repeat(65_537));
    let mut db = pool.acquire().await.expect("db");
    let before = rows(&mut db).await;
    let answer = send(
        &app,
        "POST",
        "/request",
        &cookie,
        "same-origin",
        "application/x-www-form-urlencoded",
        body.into_bytes(),
    )
    .await;
    assert_eq!(answer.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(rows(&mut db).await, before);
}

/// The cross-site guard remains outside the body cap on the ordinary route.
#[sqlx::test(migrator = "MIGRATOR")]
async fn ordinary_cross_site_still_refused(pool: PgPool) {
    let app = router(&pool);
    let (cookie, token) = browser(&app).await;
    let body = format!("csrf={token}&words={}", "x".repeat(65_537));
    let mut db = pool.acquire().await.expect("db");
    let before = rows(&mut db).await;
    let answer = send(
        &app,
        "POST",
        "/request",
        &cookie,
        "cross-site",
        "application/x-www-form-urlencoded",
        body.into_bytes(),
    )
    .await;
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    assert_eq!(rows(&mut db).await, before);
}

/// D-6651: the assembled upload route is mounted behind the multipart and cross-site guards.
#[sqlx::test(migrator = "MIGRATOR")]
async fn default_router_mounts_upload_behind_its_guard(pool: PgPool) {
    let app = router(&pool);
    let (cookie, token) = browser(&app).await;
    let body = format!("csrf={token}");
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM privacy.photo")
        .fetch_one(&pool)
        .await
        .expect("photo count before");
    for (site, expected) in [
        ("same-origin", StatusCode::BAD_REQUEST),
        ("cross-site", StatusCode::FORBIDDEN),
    ] {
        let answer = send(
            &app,
            "POST",
            UPLOAD,
            &cookie,
            site,
            "application/x-www-form-urlencoded",
            body.clone().into_bytes(),
        )
        .await;
        assert_eq!(answer.status(), expected, "{site}");
        let after: i64 = sqlx::query_scalar("SELECT count(*) FROM privacy.photo")
            .fetch_one(&pool)
            .await
            .expect("photo count after");
        assert_eq!(after, before, "{site}");
    }
}

/// Count calls at the real carrier worker's existing PictureSource boundary.
#[derive(Default)]
struct Spy {
    takes: AtomicUsize,
}
impl PictureSource for Spy {
    /// Return an undecodable-media outcome without a vendor or object write.
    async fn take(
        &self,
        _: &mut PgConnection,
        _: Uuid,
        _: &str,
        _: (u32, Timestamp),
    ) -> Result<PictureText, PhotoError> {
        self.takes.fetch_add(1, Ordering::SeqCst);
        Ok(PictureText {
            taken: PhotoTaken::ReAsk,
            media: MediaState::Deleted,
        })
    }
    /// Pretend the fake provider removed the media.
    async fn discard(&self, _: &str) -> bool {
        true
    }
}

/// Open a job with the real intake job-opening API.
async fn job(db: &mut PgConnection, request: Uuid) -> Uuid {
    let start = JobStart {
        conversation: request,
        words: WORDS,
        emergency: false,
        trade: "plumbing",
        at: Timestamp::now(),
    };
    let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
        panic!("new job");
    };
    job
}

/// Mark and dispatch a real picture task on this request's exact inbox marker.
async fn picture(pool: &PgPool, db: &mut PgConnection, contact: Uuid) -> usize {
    let now = Timestamp::now();
    let inbox = Uuid::new_v4();
    assert!(
        note_picture_text(db, contact, inbox, now)
            .await
            .expect("marker")
    );
    let payload = picture_payload(
        inbox,
        "MM00000000000000000000000000000859",
        &["ME00000000000000000000000000000859"],
    );
    let task = Claimed {
        id: 859,
        kind: PICTURE_TEXT_KIND.to_owned(),
        payload,
        attempts: 1,
    };
    let keys = Arc::new(PictureKeys {
        source: Spy::default(),
        secret: secret(),
    });
    run_picture_text_at(pool.clone(), Arc::clone(&keys), task, now)
        .await
        .expect("worker");
    keys.source.takes.load(Ordering::SeqCst)
}

/// An earlier SMS record on the same contact must not admit a current web-only picture task.
#[sqlx::test(migrator = "MIGRATOR")]
async fn carrier_picture_never_borrows_sms(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, contact) = web(&mut db).await;
    let job = job(&mut db, request).await;
    // Historical fixture only: the old closed request and its distinct SMS record.
    let old: Uuid = sqlx::query_scalar("INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, consent_template, consent_sent_at, opened_at, closed_at) SELECT homeowner_id, 'en', $2, 'consent', now() - interval '1 day', now() - interval '1 day', now() - interval '1 day' FROM intake.conversation WHERE id = $1 RETURNING id")
        .bind(request).bind(Uuid::new_v4()).fetch_one(&mut *db).await.expect("old request");
    sqlx::query("INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, inbox_id, consent_version, consented_at) SELECT homeowner_id, id, 'sms', first_inbox_id, 'consent', opened_at FROM intake.conversation WHERE id = $1")
        .bind(old).execute(&mut *db).await.expect("old consent");
    assert!(may_text_request(&mut db, old).await.expect("old consent"));
    assert!(
        !may_text_request(&mut db, request)
            .await
            .expect("web consent")
    );
    let before = rows(&mut db).await;
    let photos = job_photos(&mut db, job).await.expect("photos before");
    assert_eq!(
        picture(&pool, &mut db, contact).await,
        0,
        "web-only request cannot reach media source"
    );
    assert_eq!(
        job_photos(&mut db, job).await.expect("photos after"),
        photos
    );
    assert_eq!(rows(&mut db).await, before);
}

/// Eligible carrier media must still reach the source exactly once.
#[sqlx::test(migrator = "MIGRATOR")]
async fn carrier_picture_own_sms_reaches_source(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::new_v4();
    let request = receive_text(&mut db, &secret(), &msg(contact), Settings::default())
        .await
        .expect("open")
        .conversation
        .expect("request");
    job(&mut db, request).await;
    assert!(may_text_request(&mut db, request).await.expect("consent"));
    assert_eq!(picture(&pool, &mut db, contact).await, 1);
}

// BLOCKED: T858/T875 prepared page dispatcher and T859 opt-in guarded upload route
// do not exist, and the draft gives no callable signatures or final field names.
// Do NOT substitute a dummy handler or silently exercise the homeowner portal.
// The following endpoint vectors must be bound to the real guarded fixture at claim:
// step9_happy: walk the golden order to step 9; valid image >64 KiB -> exact job
//   preview, photo row +1, no outbox row; confirm ID, next question in golden order.
// limit: valid image at limit, limit+1 image, and over-envelope -> latter two no writes.
// malformed_boundary, repeated_csrf, repeated_photo, repeated_job, missing_field,
//   unknown_field, mixed_file_action: refuse, zero attachment/answer/outbox delta.
// wrong_csrf, missing_csrf, cross_site_valid_csrf: HTTP 403, one csrf event, no writes.
// same_contact_other_session, wrong_request, wrong_job, unverified_key: refuse
//   before storage, no page data or rows from the other request.
// stale_preview_confirm, stale_preview_remove: upload A then B; post A's ID; B
//   unchanged; only exact live ID acts; repeated exact action does not duplicate.
// after_card, after_close, after_step10, after_sms_handoff: stale form no mutation.
// handoff_then_upload, upload_then_handoff: coordinate via observed homeowner lock
//   or barrier; no sleeps. Verify serial outcome and no carrier fallback.
// safe_hold_warning_first: page-warned hold, upload and actions refused, INT-004
//   first; after SAFE and a fresh current form valid upload works.
// malformed_image, heic, too_small, too_many_pixels: real cleaner, expected notices,
//   no attachment or raw stored object; replay same message no second photo.
// failed_commit: no success preview, retain existing orphan cleanup contract.
// BLOCKED: exact carrier processing revalidation race needs a landed lock seam;
//   the Spy above only establishes the early per-request gate, not attachment races.

// D-6526: exercise the real page-dispatch fixture and guarded multipart route.
use laftly_adapters::api::LocalStorage;
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_intake::api::rules::SAFETY_TEMPLATE;
use laftly_intake::api::{
    ChatIn, IntakeError, PagePhotoAction, PagePhotoPost, PageUpload, WebTurn, chat_message,
    check_code_replay, web_dispatch, web_dispatch_with_secret, web_photo_turn,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::{DEFAULT_MIN_SHORT_SIDE, MAX_PHOTO_BYTES, PhotoSeal, take_upload};
use std::path::PathBuf;

const KEY: &str = "0123456789abcdef0123456789abcdef";
const DESCRIPTION: &str = "my front door is sticking badly";

async fn fixture_business(db: &mut PgConnection, name: &str, now: Timestamp) {
    let b = create(db, false, now).await.expect("business");
    sqlx::query("INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) VALUES ($1, $2, now(), ARRAY['handyman'])")
        .bind(b).bind(Uuid::new_v4()).execute(&mut *db).await.expect("signup");
    add_owner(db, b, Uuid::new_v4(), now).await.expect("owner");
    apply(
        db,
        b,
        Event::Checked(Checks {
            code_done: true,
            match_passed: true,
            flagged: false,
        }),
        Actor::System,
        now,
    )
    .await
    .expect("active");
    request_welcome(db, b, now).await.expect("welcome");
    welcome_sent(db, b, now).await.expect("welcomed");
    save_business_name(db, b, (name, None), None)
        .await
        .expect("name");
    set_towns(db, b, &["lake_havasu_city"], Actor::Business(b))
        .await
        .expect("town");
    let choice = JobTypeChoice::new("handyman", "door repair");
    set_job_types(
        db,
        b,
        std::slice::from_ref(&choice),
        &std::iter::once(choice.clone()).collect(),
        Actor::Business(b),
    )
    .await
    .expect("trade");
}

async fn page_words(db: &mut PgConnection, words: &str) -> WebTurn {
    page_words_as(db, KEY, words).await
}

/// One page turn on the chat opened with `key`.
async fn page_words_as(db: &mut PgConnection, key: &str, words: &str) -> WebTurn {
    let input = ChatIn {
        message_id: Uuid::new_v4(),
        words,
        received_at: Timestamp::now(),
    };
    web_dispatch_with_secret(
        db,
        &secret(),
        &SecretString::from(key.to_owned()),
        &input,
        Settings::default(),
    )
    .await
    .expect("page turn")
}

/// The catalog, city license list and two active handyman businesses that cover the ZIP.
async fn coverage_fixtures(db: &mut PgConnection, now: Timestamp) {
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    laftly_licensing::api::import_city_list(db, jiff::civil::date(2026, 11, 1), "license_number,business_name,trade_name,owner_name,issued_on\nCL-7301,Sample Fixit One LLC,,,2019-03-04\nCL-7302,Sample Fixit Two LLC,,,2019-03-04\n").await.expect("city list");
    fixture_business(db, "Sample Fixit One LLC", now).await;
    fixture_business(db, "Sample Fixit Two LLC", now).await;
}

/// The page chat opened, described and verified, at the ZIP question: (session, request).
async fn verified_chat(db: &mut PgConnection) -> (Uuid, Uuid) {
    coverage_fixtures(db, Timestamp::now()).await;
    verified_as(db, KEY, "+19285550159").await
}

/// A page chat opened with `key`, described and verified with fake `phone`: (session, request).
async fn verified_as(db: &mut PgConnection, key: &str, phone: &str) -> (Uuid, Uuid) {
    use laftly_intake::api::ZIP_QUESTION_TEMPLATE;
    let now = Timestamp::now();
    let key = SecretString::from(key.to_owned());
    let number = SecretString::from(phone.to_owned());
    let session = start_chat(db, &key, None, now).await.expect("session");
    let first = ChatIn {
        message_id: Uuid::new_v4(),
        words: DESCRIPTION,
        received_at: now,
    };
    chat_message(db, &secret(), &key, &first, Settings::default())
        .await
        .expect("description");
    assert!(
        send_code(db, (&vault(), &FakeCode), &key, &number, now)
            .await
            .expect("code")
    );
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let (checked, replies) = check_code_replay(
        db,
        (&secret(), &vault(), &FakeCode),
        &key,
        (
            &number,
            "123456",
            Some(&SecretString::from(DESCRIPTION.to_owned())),
        ),
        (settings, now),
    )
    .await
    .expect("verified");
    let Checked::Verified(request, _) = checked else {
        panic!("verified")
    };
    assert_eq!(
        replies.iter().map(|r| r.template).collect::<Vec<_>>(),
        [ZIP_QUESTION_TEMPLATE]
    );
    (session, request)
}

/// The verified page chat walked through T858's order to step 9's photo ask.
async fn step_nine(db: &mut PgConnection) -> (Uuid, Uuid, Uuid) {
    let (session, request) = verified_chat(db).await;
    let job = to_photo_ask(db, KEY, request).await;
    (session, request, job)
}

/// Walks the verified page chat opened with `key` from the ZIP question to step 9: its job.
async fn to_photo_ask(db: &mut PgConnection, key: &str, request: Uuid) -> Uuid {
    use laftly_intake::api::{
        COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE, PHOTO_ASK_TEMPLATE, TRADE_QUESTION_TEMPLATE,
    };
    let coverage = page_words_as(db, key, "86403").await;
    assert_eq!(
        coverage
            .replies
            .iter()
            .map(|r| r.template)
            .collect::<Vec<_>>(),
        [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]
    );
    for words in ["2", "door repair", "1", "not sure"] {
        let page = page_words_as(db, key, words).await;
        assert_eq!(
            page.replies.iter().map(|r| r.template).collect::<Vec<_>>(),
            [TRADE_QUESTION_TEMPLATE]
        );
    }
    let page = page_words_as(db, key, "it sticks at the top").await;
    assert_eq!(
        page.replies.iter().map(|r| r.template).collect::<Vec<_>>(),
        [PHOTO_ASK_TEMPLATE]
    );
    let form = page.photo.expect("step nine form");
    assert!(form.photo_id.is_nil());
    assert_eq!(page.conversation, request);
    form.job
}

// Fake image, independent of a vendor or image encoder dependency.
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

/// T859 direct entry tests: the real cleaner and local storage behind an in-test [`PageUpload`].
struct TestUpload {
    seal: PhotoSeal,
    storage: LocalStorage,
    folder: PathBuf,
}
impl Drop for TestUpload {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl PageUpload for TestUpload {
    async fn take(
        &self,
        db: &mut PgConnection,
        job: Uuid,
        bytes: Vec<u8>,
        now: Timestamp,
    ) -> Result<PhotoTaken, IntakeError> {
        take_upload(
            db,
            (&self.seal, &self.storage, &secret()),
            (job, bytes),
            DEFAULT_MIN_SHORT_SIDE,
            now,
        )
        .await
        .map_err(|_| IntakeError::Database)
    }
}
fn test_upload() -> TestUpload {
    let folder = std::env::temp_dir().join(format!("t859-direct-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&folder).expect("folder");
    let storage = LocalStorage::new(&format!("file://{}", folder.display())).expect("store");
    let seal = PhotoSeal::new(&SecretString::from(format!(
        "1:{}",
        STANDARD.encode([0x36; 32])
    )))
    .expect("seal");
    TestUpload {
        seal,
        storage,
        folder,
    }
}
async fn turn(
    db: &mut PgConnection,
    key: &str,
    post: PagePhotoPost,
    action: PagePhotoAction,
    up: &TestUpload,
) -> Result<WebTurn, IntakeError> {
    web_photo_turn(
        db,
        &secret(),
        &SecretString::from(key.to_owned()),
        post,
        action,
        up,
        Settings::default(),
    )
    .await
}
/// (photo rows of `job`, `photo_shown` markers, photo links, outbox rows, all answers).
async fn tally(db: &mut PgConnection, job: Uuid) -> (i64, i64, i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM privacy.photo WHERE job_id = $1), (SELECT count(*) FROM intake.intake_answer WHERE question_id = 'photo_shown'), (SELECT count(*) FROM privacy.photo_link), (SELECT count(*) FROM messaging.outbox), (SELECT count(*) FROM intake.intake_answer)")
        .bind(job).fetch_one(db).await.expect("tally")
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn direct_upload_binds_session_request_and_job(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, request, job) = step_nine(&mut db).await;
    let up = test_upload();
    let before = tally(&mut db, job).await;
    let post = PagePhotoPost {
        request,
        job,
        message: Uuid::new_v4(),
        photo: Uuid::nil(),
    };
    let bad = [
        PagePhotoPost {
            job: Uuid::new_v4(),
            ..post
        },
        PagePhotoPost {
            request: Uuid::new_v4(),
            ..post
        },
        PagePhotoPost {
            message: Uuid::nil(),
            ..post
        },
    ];
    for wrong in bad {
        assert_eq!(
            turn(
                &mut db,
                KEY,
                wrong,
                PagePhotoAction::Upload(png(400, 320)),
                &up
            )
            .await
            .err(),
            Some(IntakeError::UnknownRequest)
        );
    }
    let other = "fedcba9876543210fedcba9876543210";
    assert!(
        turn(
            &mut db,
            other,
            post,
            PagePhotoAction::Upload(png(400, 320)),
            &up
        )
        .await
        .is_err()
    );
    assert_eq!(tally(&mut db, job).await, before);
    let page = turn(
        &mut db,
        KEY,
        post,
        PagePhotoAction::Upload(png(400, 320)),
        &up,
    )
    .await
    .expect("upload");
    let form = page.photo.expect("preview");
    assert_eq!((page.conversation, form.job), (request, job));
    assert!(!form.photo_id.is_nil() && !form.path.is_empty());
    let after = tally(&mut db, job).await;
    assert_eq!(
        (after.0, after.1, after.2, after.3),
        (before.0 + 1, before.1 + 1, before.2 + 1, before.3)
    );
    let again = turn(
        &mut db,
        KEY,
        post,
        PagePhotoAction::Upload(png(401, 320)),
        &up,
    )
    .await
    .expect("replay");
    assert_eq!(again.photo.expect("same preview").photo_id, form.photo_id);
    let replay = tally(&mut db, job).await;
    assert_eq!(
        (replay.0, replay.1, replay.2, replay.3),
        (after.0, after.1, after.2 + 1, after.3)
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn four_argument_entry_refuses_pending_preview_and_press_is_photo_bound(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (session, request, job) = step_nine(&mut db).await;
    let up = test_upload();
    let post = PagePhotoPost {
        request,
        job,
        message: Uuid::new_v4(),
        photo: Uuid::nil(),
    };
    let shown = turn(
        &mut db,
        KEY,
        post,
        PagePhotoAction::Upload(png(400, 320)),
        &up,
    )
    .await
    .expect("upload")
    .photo
    .expect("preview")
    .photo_id;
    let contact: Uuid =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(&mut *db)
            .await
            .expect("contact");
    let before = tally(&mut db, job).await;
    let legacy = web_dispatch(
        &mut db,
        (session, request),
        &msg(contact),
        Settings::default(),
    )
    .await;
    assert_eq!(legacy.err(), Some(IntakeError::UnknownRequest));
    for photo in [Uuid::nil(), Uuid::new_v4()] {
        let stale = PagePhotoPost {
            message: Uuid::new_v4(),
            photo,
            ..post
        };
        assert!(
            turn(&mut db, KEY, stale, PagePhotoAction::Confirm, &up)
                .await
                .is_err()
        );
        assert!(
            turn(&mut db, KEY, stale, PagePhotoAction::Remove, &up)
                .await
                .is_err()
        );
    }
    assert_eq!(tally(&mut db, job).await, before);
    let press = PagePhotoPost {
        message: Uuid::new_v4(),
        photo: shown,
        ..post
    };
    let page = turn(&mut db, KEY, press, PagePhotoAction::Confirm, &up)
        .await
        .expect("confirm");
    assert!(page.photo.is_none());
    let ok: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.intake_answer WHERE question_id = 'photo_answered' AND choice = $1").bind(shown.simple().to_string()).fetch_one(&mut *db).await.expect("answered");
    assert_eq!(ok, 1);
    assert_eq!(tally(&mut db, job).await.3, before.3);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn held_photo_turn_leads_with_warning_and_writes_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, request, job) = step_nine(&mut db).await;
    let up = test_upload();
    let hold = page_words(&mut db, "I smell gas").await;
    assert_eq!(hold.replies[0].template, SAFETY_TEMPLATE);
    let before = tally(&mut db, job).await;
    let post = PagePhotoPost {
        request,
        job,
        message: Uuid::new_v4(),
        photo: Uuid::nil(),
    };
    let page = turn(
        &mut db,
        KEY,
        post,
        PagePhotoAction::Upload(png(400, 320)),
        &up,
    )
    .await
    .expect("held turn");
    assert_eq!(
        page.replies.first().map(|r| r.template),
        Some(SAFETY_TEMPLATE)
    );
    assert!(page.photo.is_none());
    let after = tally(&mut db, job).await;
    assert_eq!(
        (after.0, after.1, after.2, after.3),
        (before.0, before.1, before.2, before.3)
    );
}

/// D-6545: after the one re-ask a refused upload re-shows the branded page photo ask, keyed
/// `photo_ask`, with no new words and no preview.
#[sqlx::test(migrator = "MIGRATOR")]
async fn left_off_upload_reshows_branded_page_ask(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, request, job) = step_nine(&mut db).await;
    let up = test_upload();
    let mut replies = Vec::new();
    for _ in 0..2 {
        let post = PagePhotoPost {
            request,
            job,
            message: Uuid::new_v4(),
            photo: Uuid::nil(),
        };
        let small = PagePhotoAction::Upload(png(100, 100));
        let page = turn(&mut db, KEY, post, small, &up).await.expect("turn");
        assert!(page.photo.expect("form").path.is_empty());
        replies.push(page.replies.last().expect("reply").clone());
    }
    let opening = format!("{}: ", laftly_core::api::brand().short_name());
    assert_eq!(replies[0].template, PHOTO_REASK_TEMPLATE);
    assert_eq!(replies[1].template, PHOTO_ASK_TEMPLATE);
    assert!(replies[1].body.starts_with(&opening), "{}", replies[1].body);
    assert!(replies[1].body.contains("No photo is fine too."));
    assert!(!replies[1].body.contains("couldn't"));
}

// T996 (D-6526, D-6532): the real page-dispatch fixture router and its guarded multipart route.
use laftly_adapters::api::StorageDelete;
use server::chat_codes::{photo_fixture_parts, photo_guard};

/// The fixture router over a verified chat at step 9, with its browser cookie and token.
struct PhotoKit {
    app: Router,
    storage: LocalStorage,
    folder: PathBuf,
    cookie: String,
    token: String,
    session: Uuid,
    request: Uuid,
    job: Uuid,
}
impl Drop for PhotoKit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
async fn photo_kit(pool: &PgPool) -> PhotoKit {
    let folder = std::env::temp_dir().join(format!("t859-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&folder).expect("folder");
    let storage = LocalStorage::new(&format!("file://{}", folder.display())).expect("store");
    let seal = PhotoSeal::new(&SecretString::from(format!(
        "1:{}",
        STANDARD.encode([0x36; 32])
    )))
    .expect("seal");
    let (page, upload) = photo_fixture_parts(
        pool.clone(),
        Settings::default(),
        vault(),
        secret(),
        (seal, storage.clone()),
    );
    // D-6575, D-6602: the only router for the upload before T801, inside the real photo guard.
    let chat = Router::new()
        .route(laftly_site::api::REQUEST_PATH, page)
        .route(UPLOAD, upload);
    let app = photo_guard(chat, pool.clone());
    let (cookie, token) = browser(&app).await;
    // D-6929: bind KEY to this browser through the kit's page route before step nine.
    let first = format!(
        "csrf={token}&chat={KEY}&message={}&step=message&words=my+sink+leaks",
        Uuid::new_v4()
    );
    let form = "application/x-www-form-urlencoded";
    let _bound = send(
        &app,
        "POST",
        "/request",
        &cookie,
        "same-origin",
        form,
        first.into(),
    )
    .await;
    let (session, request, job) = step_nine(&mut pool.acquire().await.expect("db")).await;
    PhotoKit {
        app,
        storage,
        folder,
        cookie,
        token,
        session,
        request,
        job,
    }
}

const BOUNDARY: &str = "t859-test-boundary";
type Fields = Vec<(&'static str, Vec<u8>)>;
fn fields(k: &PhotoKit, message: Uuid, photo: Uuid) -> Fields {
    [
        ("csrf", k.token.clone()),
        ("chat", KEY.to_owned()),
        ("request", k.request.to_string()),
        ("job", k.job.to_string()),
        ("message", message.to_string()),
        ("photo_id", photo.to_string()),
    ]
    .into_iter()
    .map(|(n, v)| (n, v.into_bytes()))
    .collect()
}
fn multipart(fields: &Fields) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, bytes) in fields {
        body.extend(
            format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"").as_bytes(),
        );
        if *name == "photo" {
            body.extend(b"; filename=\"fake.png\"\r\nContent-Type: image/png");
        }
        body.extend(b"\r\n\r\n");
        body.extend(bytes);
        body.extend(b"\r\n");
    }
    body.extend(format!("--{BOUNDARY}--\r\n").as_bytes());
    body
}
async fn post_photo(k: &PhotoKit, fields: &Fields, site: &str) -> axum::response::Response {
    send(
        &k.app,
        "POST",
        UPLOAD,
        &k.cookie,
        site,
        &format!("multipart/form-data; boundary={BOUNDARY}"),
        multipart(fields),
    )
    .await
}
fn upload_fields(k: &PhotoKit, photo: Uuid, bytes: Vec<u8>) -> Fields {
    let mut f = fields(k, Uuid::new_v4(), photo);
    f.push(("photo", bytes));
    f
}
fn press(k: &PhotoKit, photo: Uuid, answer: &str) -> Fields {
    let mut f = fields(k, Uuid::new_v4(), photo);
    f.push(("answer", answer.as_bytes().to_vec()));
    f
}
async fn html(response: axum::response::Response) -> String {
    assert_eq!(response.status(), StatusCode::OK);
    String::from_utf8(
        to_bytes(response.into_body(), 1 << 20)
            .await
            .expect("body")
            .to_vec(),
    )
    .expect("html")
}
fn field<'a>(html: &'a str, start: &str) -> &'a str {
    html.split(start)
        .nth(1)
        .and_then(|s| s.split('"').next())
        .expect("field")
}
fn preview_id(html: &str) -> Uuid {
    Uuid::parse_str(field(html, "name=\"photo_id\" value=\"")).expect("photo ID")
}
#[derive(Debug, PartialEq, Eq)]
struct Counts {
    photo: i64,
    link: i64,
    shown: i64,
    answers: i64,
    issued: i64,
    audit: i64,
    outbox: i64,
    objects: usize,
}
async fn counts(pool: &PgPool, k: &PhotoKit) -> Counts {
    let (photo, link, shown, answers, issued, audit, outbox) = sqlx::query_as("SELECT (SELECT count(*) FROM privacy.photo), (SELECT count(*) FROM privacy.photo_link), (SELECT count(*) FROM intake.intake_answer WHERE question_id='photo_shown'), (SELECT count(*) FROM intake.intake_answer), (SELECT count(*) FROM ops.audit_log WHERE action='privacy.photo_link_issued'), (SELECT count(*) FROM ops.audit_log), (SELECT count(*) FROM messaging.outbox)")
        .fetch_one(pool).await.expect("counts");
    let objects = k
        .storage
        .list_objects("photos/")
        .await
        .expect("objects")
        .len();
    Counts {
        photo,
        link,
        shown,
        answers,
        issued,
        audit,
        outbox,
        objects,
    }
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn step9_upload_and_replay_same_photo(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let image = png(400, 320);
    assert!(image.len() > 65_536);
    let f = upload_fields(&k, Uuid::nil(), image);
    let before = counts(&pool, &k).await;
    let first = html(post_photo(&k, &f, "same-origin").await).await;
    let id = preview_id(&first);
    assert!(!id.is_nil());
    let path = field(&first, "<img src=\"");
    assert!(path.starts_with("/photos/"));
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(job_photos(&mut db, k.job).await.expect("photos"), [id]);
    let bound: Uuid =
        sqlx::query_scalar("SELECT conversation_id FROM intake.web_chat_session WHERE id=$1")
            .bind(k.session)
            .fetch_one(&mut *db)
            .await
            .expect("bound");
    assert_eq!(bound, k.request);
    let mut after = counts(&pool, &k).await;
    assert_eq!(after.photo, before.photo + 1);
    assert_eq!(after.objects, before.objects + 1);
    assert_eq!(after.shown, before.shown + 1);
    assert_eq!(after.outbox, before.outbox);
    let second = html(post_photo(&k, &f, "same-origin").await).await;
    assert_eq!(preview_id(&second), id);
    assert!(path != field(&second, "<img src=\""));
    after.link += 1;
    after.issued += 1;
    after.audit += 1;
    assert_eq!(counts(&pool, &k).await, after);
    let next = html(post_photo(&k, &press(&k, id, "yes"), "same-origin").await).await;
    assert!(!next.contains("action=\"/request/photos\""));
    assert_eq!(
        laftly_intake::api::confirmed_photos(&mut db, k.job)
            .await
            .expect("confirmed"),
        [id]
    );
    assert_eq!(counts(&pool, &k).await.outbox, before.outbox);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn stale_preview_cannot_confirm_or_remove_new_photo(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let a = preview_id(
        &html(
            post_photo(
                &k,
                &upload_fields(&k, Uuid::nil(), png(400, 320)),
                "same-origin",
            )
            .await,
        )
        .await,
    );
    let b = preview_id(
        &html(post_photo(&k, &upload_fields(&k, a, png(401, 320)), "same-origin").await).await,
    );
    assert_ne!(a, b);
    let before = counts(&pool, &k).await;
    for answer in ["yes", "remove"] {
        assert_eq!(
            post_photo(&k, &press(&k, a, answer), "same-origin")
                .await
                .status(),
            StatusCode::CONFLICT
        );
        assert_eq!(counts(&pool, &k).await, before);
    }
    let _ = html(post_photo(&k, &press(&k, b, "remove"), "same-origin").await).await;
    let mut db = pool.acquire().await.expect("db");
    assert!(
        !job_photos(&mut db, k.job)
            .await
            .expect("photos")
            .contains(&b)
    );
    assert_eq!(counts(&pool, &k).await.outbox, before.outbox);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn multipart_guard_rejects_invalid_fields(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let before = counts(&pool, &k).await;
    for name in ["csrf", "photo", "job", "unknown", "answer"] {
        let mut f = upload_fields(&k, Uuid::nil(), png(400, 320));
        f.push((name, b"yes".to_vec()));
        assert_eq!(
            post_photo(&k, &f, "same-origin").await.status(),
            StatusCode::BAD_REQUEST
        );
    }
    for name in ["job", "request", "message", "photo_id", "chat"] {
        let mut f = upload_fields(&k, Uuid::nil(), png(400, 320));
        f.retain(|(n, _)| *n != name);
        assert_eq!(
            post_photo(&k, &f, "same-origin").await.status(),
            StatusCode::BAD_REQUEST
        );
    }
    let r = send(
        &k.app,
        "POST",
        UPLOAD,
        &k.cookie,
        "same-origin",
        "multipart/form-data",
        b"bad boundary".to_vec(),
    )
    .await;
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    assert_eq!(counts(&pool, &k).await, before);
}

/// SEC-010, D-6561: pins `photo_fields`' closed list where the later steps would not refuse: an
/// identical repeat of any text field, a `csrf` over 256 bytes and a non-UTF-8 `csrf` are 400 (a
/// looser parser would answer 200 or 403), with no writes.
#[sqlx::test(migrator = "MIGRATOR")]
async fn photo_fields_closed_list_refuses_before_csrf(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let before = counts(&pool, &k).await;
    let mut bodies: Vec<Fields> = Vec::new();
    for name in ["csrf", "chat", "request", "job", "message", "photo_id"] {
        let mut f = upload_fields(&k, Uuid::new_v4(), png(400, 320));
        let value = f.iter().find(|(n, _)| *n == name).expect("field").1.clone();
        f.push((name, value));
        bodies.push(f);
    }
    for csrf in [
        format!("{}{}", k.token, "x".repeat(257)).into_bytes(),
        vec![0xff, 0xfe],
    ] {
        let mut f = upload_fields(&k, Uuid::new_v4(), png(400, 320));
        f.retain(|(n, _)| *n != "csrf");
        f.push(("csrf", csrf));
        bodies.push(f);
    }
    for f in &bodies {
        assert_eq!(
            post_photo(&k, f, "same-origin").await.status(),
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(counts(&pool, &k).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn photo_csrf_and_cross_site_refused(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let before = counts(&pool, &k).await;
    for kind in ["wrong", "missing", "cross-site"] {
        let mut f = upload_fields(&k, Uuid::nil(), png(400, 320));
        if kind != "cross-site" {
            f.retain(|(n, _)| *n != "csrf");
        }
        if kind == "wrong" {
            f.push(("csrf", b"bad-token".to_vec()));
        }
        assert_eq!(
            post_photo(
                &k,
                &f,
                if kind == "cross-site" {
                    kind
                } else {
                    "same-origin"
                }
            )
            .await
            .status(),
            StatusCode::FORBIDDEN
        );
        let after = counts(&pool, &k).await;
        assert_eq!(
            (
                after.photo,
                after.link,
                after.shown,
                after.answers,
                after.outbox,
                after.objects
            ),
            (
                before.photo,
                before.link,
                before.shown,
                before.answers,
                before.outbox,
                before.objects
            )
        );
    }
}

/// A second homeowner's step-9 page chat, own key, session and contact: (request, job).
async fn other_step_nine(pool: &PgPool, k: &PhotoKit) -> (Uuid, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let key = Uuid::new_v4().simple().to_string();
    let (session, request) = verified_as(&mut db, &key, "+19285550172").await;
    let job = to_photo_ask(&mut db, &key, request).await;
    let contacts: Vec<Uuid> =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = ANY($1)")
            .bind([k.session, session])
            .fetch_all(&mut *db)
            .await
            .expect("contacts");
    assert_eq!(contacts.len(), 2);
    assert_ne!(contacts[0], contacts[1]);
    assert!(session != k.session && request != k.request && job != k.job);
    (request, job)
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn upload_binding_rejects_wrong_job_request_and_key(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let (other_request, other_job) = other_step_nine(&pool, &k).await;
    let before = counts(&pool, &k).await;
    let cases = [
        ("job", Uuid::new_v4().to_string()),
        ("request", Uuid::new_v4().to_string()),
        ("chat", Uuid::new_v4().simple().to_string()),
        ("job", other_job.to_string()),
        ("request", other_request.to_string()),
    ];
    for (name, wrong) in cases {
        let mut f = upload_fields(&k, Uuid::nil(), png(400, 320));
        f.iter_mut().find(|(n, _)| *n == name).expect("field").1 = wrong.into_bytes();
        assert_eq!(
            post_photo(&k, &f, "same-origin").await.status(),
            StatusCode::CONFLICT
        );
        assert_eq!(counts(&pool, &k).await, before);
    }
    let mut db = pool.acquire().await.expect("db");
    for job in [k.job, other_job] {
        assert!(job_photos(&mut db, job).await.expect("photos").is_empty());
    }
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn upload_after_step_nine_refused(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let f = upload_fields(&k, Uuid::nil(), png(400, 320));
    let _ = page_words(&mut pool.acquire().await.expect("db"), "no").await;
    let before = counts(&pool, &k).await;
    assert_eq!(
        post_photo(&k, &f, "same-origin").await.status(),
        StatusCode::CONFLICT
    );
    assert_eq!(counts(&pool, &k).await, before);
}

fn padded_png(size: usize) -> Vec<u8> {
    let mut image = png(400, 320);
    let end = image.split_off(image.len() - 12);
    let n = size - image.len() - end.len() - 12;
    image.extend(u32::try_from(n).expect("length").to_be_bytes());
    let from = image.len();
    image.extend(b"paDd");
    image.resize(image.len() + n, 0);
    image.extend(crc(&image[from..]).to_be_bytes());
    image.extend(end);
    assert_eq!(image.len(), size);
    image
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn exact_photo_limit_and_over_envelope(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let before = counts(&pool, &k).await;
    let _ = post_photo(
        &k,
        &upload_fields(&k, Uuid::nil(), padded_png(MAX_PHOTO_BYTES + 1)),
        "same-origin",
    )
    .await;
    let after = counts(&pool, &k).await;
    assert_eq!(
        (after.photo, after.objects, after.outbox),
        (before.photo, before.objects, before.outbox)
    );
    assert_eq!(
        post_photo(
            &k,
            &upload_fields(&k, Uuid::nil(), vec![0; MAX_PHOTO_BYTES + 65_537]),
            "same-origin"
        )
        .await
        .status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let page = html(
        post_photo(
            &k,
            &upload_fields(&k, Uuid::nil(), padded_png(MAX_PHOTO_BYTES)),
            "same-origin",
        )
        .await,
    )
    .await;
    assert!(!preview_id(&page).is_nil());
}

async fn fixture_contact(pool: &PgPool, k: &PhotoKit) -> Uuid {
    sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id=$1")
        .bind(k.session)
        .fetch_one(pool)
        .await
        .expect("contact")
}
#[sqlx::test(migrator = "MIGRATOR")]
async fn different_verified_session_same_contact_refused(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    let key_text = Uuid::new_v4().simple().to_string();
    let key = SecretString::from(key_text.clone());
    let now = Timestamp::now();
    let session = start_chat(&mut db, &key, None, now)
        .await
        .expect("second session");
    let number = SecretString::from("+19285550159".to_owned());
    assert!(
        send_code(&mut db, (&vault(), &FakeCode), &key, &number, now)
            .await
            .expect("send")
    );
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let checked = check_code(
        &mut db,
        (&secret(), &vault(), &FakeCode),
        &key,
        (&number, "123456"),
        (settings, now),
    )
    .await
    .expect("check");
    assert!(matches!(checked,Checked::Verified(id,_) if id==k.request));
    let other: Uuid =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id=$1")
            .bind(session)
            .fetch_one(&mut *db)
            .await
            .expect("other contact");
    assert_eq!(other, fixture_contact(&pool, &k).await);
    let before = counts(&pool, &k).await;
    let mut f = upload_fields(&k, Uuid::nil(), png(400, 320));
    f.iter_mut().find(|(n, _)| *n == "chat").expect("key").1 = key_text.into_bytes();
    assert_eq!(
        post_photo(&k, &f, "same-origin").await.status(),
        StatusCode::CONFLICT
    );
    assert_eq!(counts(&pool, &k).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn upload_after_close_refused(pool: PgPool) {
    let k = photo_kit(&pool).await;
    sqlx::query("UPDATE intake.conversation SET closed_at=now() WHERE id=$1")
        .bind(k.request)
        .execute(&pool)
        .await
        .expect("close fixture");
    let before = counts(&pool, &k).await;
    assert_eq!(
        post_photo(
            &k,
            &upload_fields(&k, Uuid::nil(), png(400, 320)),
            "same-origin"
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(counts(&pool, &k).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn real_cleaner_rejects_bad_images(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let before = counts(&pool, &k).await;
    for bytes in [
        b"not a photo".to_vec(),
        png(10, 10),
        b"\0\0\0\x10ftypheic\0\0\0\0".to_vec(),
        png(8001, 1),
    ] {
        let response =
            html(post_photo(&k, &upload_fields(&k, Uuid::nil(), bytes), "same-origin").await).await;
        assert!(preview_id(&response).is_nil());
        let after = counts(&pool, &k).await;
        assert_eq!(
            (
                after.photo,
                after.objects,
                after.shown,
                after.link,
                after.outbox
            ),
            (
                before.photo,
                before.objects,
                before.shown,
                before.link,
                before.outbox
            )
        );
    }
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn upload_after_sms_handoff_refused(pool: PgPool) {
    let k = photo_kit(&pool).await;
    let contact = fixture_contact(&pool, &k).await;
    let mut db = pool.acquire().await.expect("db");
    receive_text(&mut db, &secret(), &msg(contact), Settings::default())
        .await
        .expect("handoff");
    assert!(
        may_text_request(&mut db, k.request)
            .await
            .expect("SMS consent")
    );
    let before = counts(&pool, &k).await;
    assert_eq!(
        post_photo(
            &k,
            &upload_fields(&k, Uuid::nil(), png(400, 320)),
            "same-origin"
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(counts(&pool, &k).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn upload_after_card_refused(pool: PgPool) {
    let k = photo_kit(&pool).await;
    sqlx::query("INSERT INTO intake.intake_answer (conversation_id,question_id,choice,answered_at) VALUES ($1,$2,'yes',now())")
        .bind(k.request).bind(format!("card.{}",k.job.simple())).execute(&pool).await.expect("card marker");
    let before = counts(&pool, &k).await;
    assert_eq!(
        post_photo(
            &k,
            &upload_fields(&k, Uuid::nil(), png(400, 320)),
            "same-origin"
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(counts(&pool, &k).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn held_page_leads_with_warning_and_does_not_attach(pool: PgPool) {
    use laftly_intake::api::rules::SAFETY_TEMPLATE;
    let k = photo_kit(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    let a = preview_id(
        &html(
            post_photo(
                &k,
                &upload_fields(&k, Uuid::nil(), png(400, 320)),
                "same-origin",
            )
            .await,
        )
        .await,
    );
    let hold = page_words(&mut db, "I smell gas").await;
    assert_eq!(hold.replies[0].template, SAFETY_TEMPLATE);
    assert!(hold.photo.is_none());
    let before = counts(&pool, &k).await;
    let warning = &hold.replies[0].body;
    for f in [
        upload_fields(&k, a, png(400, 320)),
        press(&k, a, "yes"),
        press(&k, a, "remove"),
    ] {
        let page = html(post_photo(&k, &f, "same-origin").await).await;
        assert!(!page.contains("action=\"/request/photos\""));
        // The template's first sentence must appear in the first chat reply, before any next question.
        let first = page
            .split("class=\"said-ours\"")
            .nth(1)
            .expect("warning reply");
        let phrase = warning.split('.').next().expect("warning sentence");
        assert!(first.contains(phrase));
        assert_eq!(counts(&pool, &k).await, before);
    }
    let safe = page_words(&mut db, "SAFE").await;
    assert_eq!(safe.photo.expect("resumed form").photo_id, a);
    let b = preview_id(
        &html(post_photo(&k, &upload_fields(&k, a, png(401, 320)), "same-origin").await).await,
    );
    assert_ne!(a, b);
}

/// Starts one fresh-photo upload on its own task, so a test can watch it wait on a real lock.
fn spawn_upload(k: &Arc<PhotoKit>) -> tokio::task::JoinHandle<axum::response::Response> {
    let k = k.clone();
    tokio::spawn(async move {
        post_photo(
            &k,
            &upload_fields(&k, Uuid::nil(), png(400, 320)),
            "same-origin",
        )
        .await
    })
}

// Observe actual PostgreSQL waits, not a sleep or an assumed task scheduling order.
async fn blocked_by(pool: &PgPool, blocker: i32) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(15),async {
        loop {
            let pid: Option<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid)) LIMIT 1").bind(blocker).fetch_optional(pool).await.expect("lock observation");
            if let Some(pid)=pid { return pid; }
            tokio::task::yield_now().await;
        }
    }).await.expect("observed blocked transaction")
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn handoff_transaction_precedes_waiting_upload(pool: PgPool) {
    let k = Arc::new(photo_kit(&pool).await);
    let contact = fixture_contact(&pool, &k).await;
    let mut tx = pool.begin().await.expect("handoff tx");
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .expect("pid");
    receive_text(&mut tx, &secret(), &msg(contact), Settings::default())
        .await
        .expect("handoff");
    assert!(may_text_request(&mut tx, k.request).await.expect("consent"));
    let task = spawn_upload(&k);
    blocked_by(&pool, pid).await;
    tx.commit().await.expect("handoff commit");
    let after = counts(&pool, &k).await;
    assert_eq!(
        task.await.expect("upload task").status(),
        StatusCode::CONFLICT
    );
    assert_eq!(counts(&pool, &k).await, after);
    assert_eq!((after.photo, after.objects, after.shown), (0, 0, 0));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn upload_transaction_precedes_waiting_handoff(pool: PgPool) {
    let k = Arc::new(photo_kit(&pool).await);
    let contact = fixture_contact(&pool, &k).await;
    let before = counts(&pool, &k).await;
    let mut blocker = pool.begin().await.expect("storage row blocker");
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocker)
        .await
        .expect("pid");
    sqlx::query("LOCK TABLE privacy.photo IN SHARE MODE")
        .execute(&mut *blocker)
        .await
        .expect("lock");
    let upload = spawn_upload(&k);
    let upload_pid = blocked_by(&pool, pid).await;
    let handoff = {
        let pool = pool.clone();
        tokio::spawn(async move {
            let mut db = pool.acquire().await.expect("db");
            receive_text(&mut db, &secret(), &msg(contact), Settings::default())
                .await
                .expect("handoff")
        })
    };
    blocked_by(&pool, upload_pid).await;
    blocker.commit().await.expect("unblock upload");
    let response = html(upload.await.expect("upload")).await;
    let photo = preview_id(&response);
    handoff.await.expect("handoff task");
    let after = counts(&pool, &k).await;
    assert_eq!(
        (after.photo, after.objects, after.shown),
        (before.photo + 1, before.objects + 1, before.shown + 1)
    );
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(job_photos(&mut db, k.job).await.expect("photos"), [photo]);
    assert!(may_text_request(&mut db, k.request).await.expect("consent"));
    let queued:i64=sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE template_id IN ('photo_check','photo_reask','photo_ask')").fetch_one(&pool).await.expect("carrier photo fallback");
    assert_eq!(queued, 0);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn deferred_link_failure_never_returns_preview(pool: PgPool) {
    let k = photo_kit(&pool).await;
    sqlx::raw_sql("CREATE FUNCTION fail_photo_link() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture rejects commit'; END $$; CREATE CONSTRAINT TRIGGER fail_photo_link AFTER INSERT ON privacy.photo_link DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION fail_photo_link();").execute(&pool).await.expect("deferred failure fixture");
    let before = counts(&pool, &k).await;
    let response = post_photo(
        &k,
        &upload_fields(&k, Uuid::nil(), png(400, 320)),
        "same-origin",
    )
    .await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let after = counts(&pool, &k).await;
    assert_eq!(
        (
            after.photo,
            after.link,
            after.shown,
            after.answers,
            after.audit,
            after.outbox
        ),
        (
            before.photo,
            before.link,
            before.shown,
            before.answers,
            before.audit,
            before.outbox
        )
    );
    // Existing privacy orphan sweep owns any sealed object left by rollback.
    assert!(after.objects <= before.objects + 1);
}

/// L-3360, INT-044, PRIV-016: a photo the storage refuses is a 500 with one warning, which says the
/// photo could not be stored, not that the database failed.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_refused_photo_write_is_logged_once_as_a_photo_fault(pool: PgPool) {
    let k = photo_kit(&pool).await;
    // A file where the store's folder was: every write is refused, for root too.
    std::fs::remove_dir_all(&k.folder).expect("folder gone");
    std::fs::write(&k.folder, b"not a folder").expect("a file in its place");
    let (warnings, _guard) = site_warnings::capture();
    let upload = upload_fields(&k, Uuid::nil(), png(400, 320));
    let response = post_photo(&k, &upload, "same-origin").await;
    std::fs::remove_file(&k.folder).expect("clean up");
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let lines = warnings.take();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("could not store the photo"), "{lines:?}");
}
