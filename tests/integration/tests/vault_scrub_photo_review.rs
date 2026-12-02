//! T926; TD-AI-01, TD-AI-19, TD-PRIV-17; D-6194; fake data only.
//! Vault-aware scrub to the recorded AI transport and live photo route / purge.
//! AI-003, AI-004, PRIV-006: the AI request holds no vault name word but the INT-038 ones.
//! PRIV-023: a sealed photo opens only through a live link; `/photos/<token>` asks no sign-in
//! (SEC-004 covers business sign-in only; D-6222), and a purged or deleted photo's link opens nothing.
use askhava_adapters::api::LocalStorage;
use askhava_ai::api::{
    AiConfig, Endpoint, Fault, IntakeCall, OpenTrades, Origin, Reply, Transport, read_intake,
};
use askhava_core::api::{Environment, IdSecret, LinkToken};
use askhava_integration::set_app_role;
use askhava_privacy::api::{
    CleanPhoto, CommonWords, InboundWords, Known, LINK_TTL_SECS, NameMemory, NewContact,
    PhotoError, PhotoSeal, Vault, clean, delete_photo, find_by_phone, issue_link, open_link,
    photo_path, purge_photos_at, read_inbound_for, scrub, store_contact, store_photo,
};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};
use std::sync::Mutex;
use tower::ServiceExt;
/// The existing composition root, compiled in place as in problem_complaint.rs.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only selected composition entry points are used")]
mod server;
use server::*;

const WORDS: InboundWords<'static> = InboundWords {
    emergency: &[],
    opt_out: &["stop"],
    help: &["help"],
    start: &["start"],
};
/// Test fixture or assertion helper.
fn key(version: u8, byte: u8) -> String {
    format!("{version}:{}", STANDARD.encode([byte; 32]))
}

/// Test fixture or assertion helper.
fn vault(seal: &str, index: &str) -> Vault {
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&seal.to_owned().into(), &index.to_owned().into(), &url).expect("vault")
}

/// Test fixture or assertion helper.
fn v1() -> Vault {
    vault(&key(1, 0x5a), &key(1, 0x6a))
}

/// The stand-in AI's recording transport: every request body kept, a fixed valid reading back.
#[derive(Default)]
struct Recording(Mutex<Vec<String>>);

impl Transport for Recording {
    /// Records the complete request and returns a valid fake reading.
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, body: &Value) -> Result<Reply, Fault> {
        self.0.lock().expect("lock").push(body.to_string());
        let fields = json!({"trade": "plumbing_repair", "trade_confidence": 0.9,
            "job_type": "leak repair", "job_type_confidence": 0.8, "emergency": false,
            "urgent": false, "language": "en", "major": false, "missing_info": []});
        let body = json!({"id": "msg_fake19", "stop_reason": "end_turn",
            "content": [{"type": "text", "text": fields.to_string()}]});
        Ok(Reply {
            body,
            request_id: Some("req_fake19".to_owned()),
        })
    }
}

/// What the AI would be sent for `raw` from the homeowner of `phone`: her contact-aware read in a
/// rolled-back transaction, then one gated intake reading over `model` (Dev, so the AI may run).
async fn ai_sees(pool: &PgPool, vault: &Vault, model: &Recording, phone: &str, raw: &str) {
    let mut db = pool.acquire().await.expect("connection");
    let who = find_by_phone(&mut db, vault, phone)
        .await
        .expect("lookup")
        .expect("contact");
    let mut tx = db.begin().await.expect("tx");
    let read = read_inbound_for(&mut tx, vault, who, raw, &WORDS)
        .await
        .expect("read");
    tx.rollback().await.expect("rollback");
    let open = OpenTrades::new([("plumbing_repair".to_owned(), vec!["Leak repair".to_owned()])]);
    let call = IntakeCall {
        subject: Uuid::from_u128(19),
        origin: Origin::Text,
        text: &read.text,
        open: &open,
    };
    let config = AiConfig::from_pairs([]).expect("config");
    read_intake(&mut db, model, &config, Environment::Dev, &call)
        .await
        .expect("reading");
}

const JOB: Uuid = Uuid::from_u128(0x0000_7e57_0000_0000_0000_0000_0000_0273);
const PNG_HEX: &str = "89504e470d0a1a0a0000000d4948445200000002000000020802000000fdd49a730000001049\
                       444154789c6338a1a101440c100a00212e04611ee06dc20000000049454e44ae426082";

/// A fresh storage directory, removed when the test ends.
struct Dir(std::path::PathBuf);

impl Drop for Dir {
    /// Removes fake storage.
    fn drop(&mut self) {
        let _gone = std::fs::remove_dir_all(&self.0);
    }
}

struct Kit {
    dir: Dir,
    storage: LocalStorage,
    seal: PhotoSeal,
    secret: SecretString,
    ids: IdSecret,
}

/// Test fixture or assertion helper.
fn kit(test: &str) -> Kit {
    let root = std::env::temp_dir().join(format!("askhava-open-{test}-{}", std::process::id()));
    let _fresh = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("temporary directory");
    let storage = LocalStorage::new(&format!("file://{}", root.display())).expect("storage");
    let key = SecretString::from(format!("1:{}", STANDARD.encode([7u8; 32])));
    let secret = SecretString::from("fake-id-secret-for-photo-open-audit-0123");
    Kit {
        dir: Dir(root),
        storage,
        seal: PhotoSeal::new(&key).expect("seal"),
        ids: IdSecret::new(1, secret.clone()).expect("id secret"),
        secret,
    }
}

/// Test fixture or assertion helper.
fn fixture() -> Vec<u8> {
    let hex: String = PNG_HEX.split_whitespace().collect();
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

/// Test fixture or assertion helper.
fn at() -> Timestamp {
    Timestamp::now()
}

async fn app(pool: &PgPool) -> PgConnection {
    let mut conn = pool.acquire().await.expect("connection").detach();
    set_app_role(&mut conn).await.expect("SET ROLE askhava_app");
    conn
}

/// A stored photo, a live link to it and its cleaned bytes.
async fn linked(conn: &mut PgConnection, kit: &Kit) -> (Uuid, LinkToken, Vec<u8>) {
    let photo = clean(fixture()).await.expect("clean");
    let deps = (&kit.seal, &kit.storage, &kit.secret);
    let id = store_photo(conn, deps, JOB, &photo, at())
        .await
        .expect("store");
    let token = issue_link(conn, &kit.ids, id, at()).await.expect("link");
    (id, token, photo.as_bytes().to_vec())
}

/// The committed `privacy.photo_opened` rows of `photo`, read on a connection of its own.
async fn opened_rows(pool: &PgPool, photo: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE action = 'privacy.photo_opened' \
         AND subject_kind = 'privacy.photo' AND subject_id = $1",
    )
    .bind(photo)
    .fetch_one(pool)
    .await
    .expect("count")
}

/// Test fixture or assertion helper.
async fn open(
    conn: &mut PgConnection,
    kit: &Kit,
    token: &LinkToken,
) -> Result<CleanPhoto, PhotoError> {
    let soon = at() + SignedDuration::from_secs(LINK_TTL_SECS - 1);
    open_link(conn, (&kit.seal, &kit.storage), token, soon).await
}

/// Creates a fake vault name and records the actual gated AI intake request for that contact.
async fn recorded(pool: &PgPool, name: &str, raw: &str) -> String {
    let mut db = pool.acquire().await.expect("connection");
    store_contact(
        &mut db,
        &v1(),
        &NewContact {
            name: Some(name.to_owned().into()),
            phone: Some("+19285550177".into()),
            ..NewContact::default()
        },
    )
    .await
    .expect("contact");
    drop(db);
    let model = Recording::default();
    ai_sees(pool, &v1(), &model, "+19285550177", raw).await;
    let bodies = model.0.lock().expect("recording");
    assert_eq!(bodies.len(), 1, "AI was not called exactly once");
    bodies[0].to_lowercase()
}

/// V08: known one-letter vault name must not reach actual AI request; other words must survive.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn v08_single_letter_known_name(pool: PgPool) {
    let body = recorded(&pool, "Q", "The wall in Q's garage is cracked").await;
    assert!(
        body.contains("garage") && body.contains("cracked"),
        "job words lost"
    );
    assert!(
        !body.contains("q's") && !body.contains("q’s") && !body.contains("in q "),
        "known initial reached AI"
    );
}

/// V08: AI-003 explicitly keeps fixed age words; this is a spec pin, not a proposed defect.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn v08_age_word_spec_pin(pool: PgPool) {
    let body = recorded(&pool, "Seven", "The wall in Seven garage is cracked").await;
    assert!(
        body.contains("seven garage"),
        "AI-003 age-word exception changed"
    );
}

/// V08: the ordinary known-name removal still works and job words are not thrown away.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn v08_ordinary_name_control(pool: PgPool) {
    let body = recorded(&pool, "Zelda", "The wall in Zelda's garage is cracked").await;
    assert!(body.contains("garage") && body.contains("cracked"));
    assert!(!body.contains("zelda"), "known name reached AI");
}

/// V08: Debug must not reveal any processed user words, even if those words are safe for AI.
#[test]
fn v08_debug_redacts_processed_words() {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let words = scrub("garage wall cracked", &known, &mut NameMemory::default());
    assert!(words.as_str().contains("garage"));
    let debug = format!("{words:?}");
    for word in ["garage", "wall", "cracked"] {
        assert!(!debug.contains(word), "processed word reached Debug");
    }
}

/// D-6222, D-6311: a live anonymous bearer link serves exactly the cleaned photo.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn v09_signed_out_live_link(pool: PgPool) {
    let kit = kit("anonymous");
    let mut db = app(&pool).await;
    let (id, token, bytes) = linked(&mut db, &kit).await;
    let response = served(&pool, &kit, &token).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(is_image(&response));
    let body = axum::body::to_bytes(response.into_body(), bytes.len())
        .await
        .expect("body");
    assert_eq!(body.as_ref(), bytes.as_slice());
    assert_eq!(opened_rows(&pool, id).await, 1);
}

/// D-6311: exercise the actual anonymous photo route, not just the vault helper.
async fn served(pool: &PgPool, kit: &Kit, token: &LinkToken) -> axum::response::Response {
    let key = SecretString::from(format!("1:{}", STANDARD.encode([7u8; 32])));
    let storage = LocalStorage::new(&format!("file://{}", kit.dir.0.display())).expect("storage");
    let parts =
        homeowner_portal::PhotoParts::new(&key, storage, kit.secret.clone()).expect("parts");
    let router = homeowner_portal::routes(pool.clone(), None, (None, None), Some(parts));
    let request = Request::get(photo_path(token))
        .body(Body::empty())
        .expect("request");
    router.oneshot(request).await.expect("response")
}

/// Check the served image content type (D-6311).
fn is_image(response: &axum::response::Response) -> bool {
    response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("image/"))
}

/// D-6311: a removed photo returns no image and creates no successful open audit.
async fn served_refused(pool: &PgPool, kit: &Kit, token: &LinkToken, id: Uuid, bytes: &[u8]) {
    let before = opened_rows(pool, id).await;
    let response = served(pool, kit, token).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(!is_image(&response));
    let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("body");
    assert!(!body.windows(bytes.len()).any(|window| window == bytes));
    assert_eq!(opened_rows(pool, id).await, before);
}

/// V09: after purge, a previously live token cannot open and produces no new open audit.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn v09_purged_photo_link_refused(pool: PgPool) {
    let kit = kit("purge");
    let mut db = app(&pool).await;
    let (id, token, bytes) = linked(&mut db, &kit).await;
    let before = open(&mut db, &kit, &token).await.expect("live control");
    assert!(before.as_bytes() == bytes);
    assert_eq!(purge_photos_at(&mut db, JOB, at()).await.expect("purge"), 1);
    let got = open(&mut db, &kit, &token).await;
    assert!(matches!(got, Err(PhotoError::LinkDead)));
    assert_eq!(opened_rows(&pool, id).await, 1);
    served_refused(&pool, &kit, &token, id, &bytes).await;
}

/// V09: deletion revokes a live link; storage deletion need not have run yet.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn v09_deleted_photo_link_refused(pool: PgPool) {
    let kit = kit("delete");
    let mut db = app(&pool).await;
    let (id, token, bytes) = linked(&mut db, &kit).await;
    assert!(
        delete_photo(&mut db, (JOB, id), at())
            .await
            .expect("delete")
    );
    assert!(matches!(
        open(&mut db, &kit, &token).await,
        Err(PhotoError::LinkDead)
    ));
    assert_eq!(opened_rows(&pool, id).await, 0);
    served_refused(&pool, &kit, &token, id, &bytes).await;
}

/// V09, D-6392: an open racing an uncommitted delete waits on `lock_live_link`'s share lock and,
/// once the delete commits, is refused with no open audit.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn v09_open_racing_a_delete_is_refused(pool: PgPool) {
    let kit = kit("race");
    let mut db = app(&pool).await;
    let (id, token, _) = linked(&mut db, &kit).await;
    let mut other = app(&pool).await;
    let mut tx = other.begin().await.expect("begin");
    assert!(
        delete_photo(&mut tx, (JOB, id), at())
            .await
            .expect("delete")
    );
    let opening = open(&mut db, &kit, &token);
    tokio::pin!(opening);
    let early = tokio::time::timeout(std::time::Duration::from_millis(500), &mut opening).await;
    assert!(early.is_err(), "open finished before the delete committed");
    tx.commit().await.expect("commit");
    assert!(matches!(opening.await, Err(PhotoError::LinkDead)));
    assert_eq!(opened_rows(&pool, id).await, 0);
}

/// K01: protected age, school and English/Spanish consent words are not cut as known names.
#[test]
fn v08_protected_known_name_pins() {
    let common = CommonWords::default();
    for word in ["Seven", "School", "Stop", "Parar", "Help", "Ayuda", "Start"] {
        let name = SecretString::from(word.to_owned());
        let known = Known {
            common: &common,
            vault_name: Some(&name),
        };
        let words = scrub(
            &format!("{word} garage cracked"),
            &known,
            &mut NameMemory::default(),
        );
        assert!(words.as_str().to_lowercase().contains(&word.to_lowercase()));
    }
    assert!(!vault_scrub("Zelda", "Zelda garage cracked").contains("Zelda"));
}

/// The scrub of `raw` with the vault name `name` and the default common words.
fn vault_scrub(name: &str, raw: &str) -> String {
    let common = CommonWords::default();
    let name = SecretString::from(name.to_owned());
    let known = Known {
        common: &common,
        vault_name: Some(&name),
    };
    scrub(raw, &known, &mut NameMemory::default())
        .as_str()
        .to_owned()
}

/// K01, AI-003: the one-letter words the INT-038 stop reads stay as vault names; any other
/// one-letter vault name, possessive or not and in either case, is removed.
#[test]
fn v08_one_letter_vault_names() {
    for word in ["m", "o", "i", "a", "y"] {
        let got = vault_scrub(word, &format!("the sink {word} leaks"));
        assert!(
            got.split_whitespace().any(|t| t == word),
            "{word} cut: {got}"
        );
    }
    for (name, raw) in [
        ("Q", "the sink q leaks"),
        ("q", "Q's sink leaks"),
        ("Z", "the sink Z leaks"),
    ] {
        let got = vault_scrub(name, raw);
        assert!(
            got.contains("sink") && got.contains("leaks"),
            "job words lost: {got}"
        );
        assert!(
            !got.to_lowercase()
                .split_whitespace()
                .any(|t| t.starts_with(&name.to_lowercase())),
            "{name} kept: {got}"
        );
    }
}
