//! T892 / INT-050, TXT-018, TXT-034, INT-038; D-5995, D-5997, D-6037, D-6039.
//! No assigned TD row. PostgreSQL, real verified web session; fake data only.
//! T892 public state/store API; outbox assertions use the fixture baseline (D-6311).
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::rules::{AgeStop, Inbound, Settings};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, TextIn, WebUpdateMark as Mark,
    chat_message, check_code, has_web_update_mark, mark_web_update, send_code, start_chat,
    stop_if_under_18_for_page, store_web_update_address,
};
use laftly_integration::set_app_role;
use laftly_messaging::api::{Language, UpdateChannel, update_channel};
use laftly_privacy::api::{Vault, read_conversation_for_pick_code, read_update_address};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};
type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
const RIGHT: &str = "246810";
const ADDRESS: &str = "zelda@example.com";
const REPLACEMENT: &str = "zelda.other@example.com";
/// The fake code step: [`RIGHT`] is the right code; nothing leaves the test.
struct FakeVerify;
impl CodeStep for FakeVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Fake send; no provider.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Match only the fixture code.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}
/// Fake idempotency secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}
/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}
/// Fixture clock.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}
/// Fake browser session key.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}
/// Session `k`'s fake number, 928 555 01xx.
fn phone(k: u8) -> String {
    format!("928-555-01{k:02}")
}
/// A verified web-chat request on fake number `phone(k)`: (request, session, contact).
async fn web(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    let session = start_chat(db, &key(k), None, at(0)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x8570_0000 + u128::from(k)),
        words: "my sink leaks",
        received_at: at(1),
    };
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    chat_message(db, &secret, &key(k), &first, s.settings)
        .await
        .expect("message");
    let number = SecretString::from(phone(k));
    send_code(db, (&vault, &FakeVerify), &key(k), &number, at(2))
        .await
        .expect("send");
    let checked = check_code(
        db,
        (&secret, &vault, &FakeVerify),
        &key(k),
        (&number, RIGHT),
        (s, at(3)),
    )
    .await
    .expect("check");
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    let contact: Uuid =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(&mut *db)
            .await
            .expect("contact");
    (request, session, contact)
}
/// Apply a state transition via the real writer. POST IDs are not stored as marker words.
async fn mark(db: &mut PgConnection, request: Uuid, _message: Uuid, mark: Mark) {
    let _ = mark_web_update(db, request, mark, at(4))
        .await
        .expect("mark");
}
/// Read one marker via the real reader.
async fn has_mark(db: &mut PgConnection, request: Uuid, mark: Mark) -> bool {
    has_web_update_mark(db, request, mark)
        .await
        .expect("marker")
}
/// Drive the real combined store.
async fn store(
    db: &mut PgConnection,
    contact: Uuid,
    typed: &str,
    channel: UpdateChannel,
    minute: i64,
) -> bool {
    store_web_update_address(db, &vault(), contact, typed, channel, at(minute))
        .await
        .expect("combined store")
}
/// Verified web-chat request, session and contact, running under the application role.
async fn fixture(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid, i64) {
    set_app_role(db).await.expect("app role");
    let ids = web(db, k).await;
    let baseline = outbox(db, ids.2).await;
    (ids.0, ids.1, ids.2, baseline)
}
/// Count rows for a request; marker codes are deliberately not guessed.
async fn markers(db: &mut PgConnection, request: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1")
        .bind(request)
        .fetch_one(db)
        .await
        .expect("marker count")
}
/// A transition writes one row; the same POST ID and a second distinct POST write no more.
async fn once(db: &mut PgConnection, request: Uuid, marker: Mark, n: u128) {
    let before = markers(db, request).await;
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(!has_mark(&mut tx, request, marker).await, "not yet stored");
    mark(&mut tx, request, Uuid::from_u128(n), marker).await;
    assert!(has_mark(&mut tx, request, marker).await, "read back marker");
    assert_eq!(markers(&mut tx, request).await, before + 1);
    mark(&mut tx, request, Uuid::from_u128(n), marker).await;
    assert_eq!(
        markers(&mut tx, request).await,
        before + 1,
        "same POST no duplicate"
    );
    mark(&mut tx, request, Uuid::from_u128(n + 100), marker).await;
    assert_eq!(
        markers(&mut tx, request).await,
        before + 1,
        "once per request"
    );
    tx.commit().await.expect("caller commit");
    assert!(has_mark(db, request, marker).await, "durable marker");
    assert_eq!(markers(db, request).await, before + 1);
}
/// Count actual homeowner outbox writes, regardless of template or delivery state.
async fn outbox(db: &mut PgConnection, contact: Uuid) -> i64 {
    count(db, "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND recipient_kind = 'homeowner'", contact).await
}
/// SQLx 0.9 requires static SQL; every query is a fixed literal.
async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}
/// Counts of the two address tables and explicit channel row, not default-channel fallbacks.
async fn rows(db: &mut PgConnection, contact: Uuid) -> (i64, i64, i64) {
    let updates = count(
        db,
        "SELECT count(*) FROM privacy.update_email WHERE contact_id = $1",
        contact,
    )
    .await;
    let conversation = count(
        db,
        "SELECT count(*) FROM privacy.conversation_email WHERE contact_id = $1",
        contact,
    )
    .await;
    let channel = count(
        db,
        "SELECT count(*) FROM messaging.update_channel WHERE recipient_id = $1",
        contact,
    )
    .await;
    (updates, conversation, channel)
}
/// Verify sealed rows, the exact source, and the explicit channel in the current transaction.
async fn stored(
    db: &mut PgConnection,
    contact: Uuid,
    typed: &str,
    channel: UpdateChannel,
    baseline: i64,
) {
    assert_eq!(rows(db, contact).await, (1, 1, 1));
    let (source, email): (String, Vec<u8>) =
        sqlx::query_as("SELECT source, email FROM privacy.update_email WHERE contact_id = $1")
            .bind(contact)
            .fetch_one(&mut *db)
            .await
            .expect("update row");
    let conversation: Vec<u8> =
        sqlx::query_scalar("SELECT email FROM privacy.conversation_email WHERE contact_id = $1")
            .bind(contact)
            .fetch_one(&mut *db)
            .await
            .expect("conversation row");
    assert_eq!(source, "web_chat");
    for sealed in [&email, &conversation] {
        assert!(sealed.len() > typed.len());
        assert!(
            !sealed
                .windows(typed.len())
                .any(|part| part == typed.as_bytes()),
            "not plaintext"
        );
    }
    assert_ne!(email, conversation, "distinct vault ciphertexts");
    assert_eq!(update_channel(db, contact).await.expect("channel"), channel);
    assert_eq!(outbox(db, contact).await, baseline);
}
/// Real authorized readers verify both seals open to the intended value after commit.
async fn opened(db: &mut PgConnection, contact: Uuid, typed: &str) {
    let update = read_update_address(db, &vault(), contact)
        .await
        .expect("update read")
        .expect("address");
    let conversation = read_conversation_for_pick_code(db, &vault(), contact)
        .await
        .expect("conversation read")
        .expect("address")
        .into_secret();
    assert!(
        update.address.expose_secret() == typed,
        "correct update address"
    );
    assert!(
        conversation.expose_secret() == typed,
        "correct conversation address"
    );
}
/// Asked and closed are durable, once-only; a later ask cannot reopen 11a.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn asked_and_closed_once_per_request(mut db: Db) {
    let (id, _, contact, baseline) = fixture(&mut db, 81).await;
    once(&mut db, id, Mark::Asked, 1).await;
    once(&mut db, id, Mark::Closed, 2).await;
    let before = markers(&mut db, id).await;
    let mut tx = db.begin().await.expect("caller transaction");
    mark(&mut tx, id, Uuid::from_u128(999), Mark::Asked).await;
    mark(&mut tx, id, Uuid::from_u128(1000), Mark::ForEmail).await;
    assert!(!has_mark(&mut tx, id, Mark::ForEmail).await);
    tx.commit().await.expect("caller commit");
    assert_eq!(markers(&mut db, id).await, before);
    assert!(has_mark(&mut db, id, Mark::Closed).await);
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
/// The Email prompt is distinguished from the Both prompt, and a retry is a no-op.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn email_prompt_for_email_once(mut db: Db) {
    let (id, _, contact, baseline) = fixture(&mut db, 82).await;
    once(&mut db, id, Mark::Asked, 1).await;
    once(&mut db, id, Mark::ForEmail, 2).await;
    assert!(!has_mark(&mut db, id, Mark::ForBoth).await);
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
/// D-6039: the Both prompt is independently persisted and read back.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn email_prompt_for_both_once(mut db: Db) {
    let (id, _, contact, baseline) = fixture(&mut db, 83).await;
    once(&mut db, id, Mark::Asked, 1).await;
    once(&mut db, id, Mark::ForBoth, 2).await;
    assert!(!has_mark(&mut db, id, Mark::ForEmail).await);
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
/// The first bad email is remembered once; it is distinct from the closed state.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn bad_address_marker_once(mut db: Db) {
    let (id, _, contact, baseline) = fixture(&mut db, 84).await;
    once(&mut db, id, Mark::Asked, 1).await;
    once(&mut db, id, Mark::ForEmail, 2).await;
    once(&mut db, id, Mark::BadAddress, 3).await;
    assert!(!has_mark(&mut db, id, Mark::Closed).await);
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
/// One extra Text-unavailable reply is recorded, not a second reminder or an outbox row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_unavailable_marker_once(mut db: Db) {
    let (id, _, contact, baseline) = fixture(&mut db, 85).await;
    once(&mut db, id, Mark::Asked, 1).await;
    once(&mut db, id, Mark::TextUnavailable, 2).await;
    assert!(!has_mark(&mut db, id, Mark::Closed).await);
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
/// A store commits exactly the three required writes; both seals decrypt to the typed address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn email_store_commits_three_writes(mut db: Db) {
    let (_, _, contact, baseline) = fixture(&mut db, 86).await;
    assert_eq!(rows(&mut db, contact).await, (0, 0, 0));
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(store(&mut tx, contact, ADDRESS, UpdateChannel::Email, 4).await);
    stored(&mut tx, contact, ADDRESS, UpdateChannel::Email, baseline).await;
    tx.commit().await.expect("caller commit");
    stored(&mut db, contact, ADDRESS, UpdateChannel::Email, baseline).await;
    opened(&mut db, contact, ADDRESS).await;
}
/// Rolling the caller's transaction back removes all three writes, not merely the addresses.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn caller_rollback_removes_all_three_writes(mut db: Db) {
    let (_, _, contact, baseline) = fixture(&mut db, 87).await;
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(store(&mut tx, contact, ADDRESS, UpdateChannel::Both, 4).await);
    stored(&mut tx, contact, ADDRESS, UpdateChannel::Both, baseline).await;
    tx.rollback().await.expect("caller rollback");
    assert_eq!(rows(&mut db, contact).await, (0, 0, 0));
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
/// Invalid shapes must not write even a channel row, before or after caller commit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn malformed_addresses_store_nothing(mut db: Db) {
    let (_, _, contact, baseline) = fixture(&mut db, 88).await;
    let mut tx = db.begin().await.expect("caller transaction");
    for bad in [
        "zelda@",
        "@example.com",
        "zelda@@example.com",
        "zelda@example..com",
        "two words@example.com",
        "Zelda <zelda@example.com>",
        "<zelda@example.com>",
        "zelda@example.com extra",
        "zelda@example.com\u{2003}extra",
        "no-at-sign",
    ] {
        assert!(
            !store(&mut tx, contact, bad, UpdateChannel::Email, 4).await,
            "invalid shape"
        );
        assert_eq!(rows(&mut tx, contact).await, (0, 0, 0));
    }
    tx.commit().await.expect("caller commit");
    assert_eq!(rows(&mut db, contact).await, (0, 0, 0));
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
/// Email then Both replaces the address in both tables, with one latest channel per contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn latest_explicit_channel_and_address_win(mut db: Db) {
    let (_, _, contact, baseline) = fixture(&mut db, 89).await;
    for (typed, channel, minute) in [
        (ADDRESS, UpdateChannel::Email, 4),
        (REPLACEMENT, UpdateChannel::Both, 5),
    ] {
        let mut tx = db.begin().await.expect("caller transaction");
        assert!(store(&mut tx, contact, typed, channel, minute).await);
        tx.commit().await.expect("caller commit");
        stored(&mut db, contact, typed, channel, baseline).await;
        opened(&mut db, contact, typed).await;
    }
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(!store(&mut tx, contact, "zelda@", UpdateChannel::Email, 6).await);
    tx.commit().await.expect("caller commit");
    stored(&mut db, contact, REPLACEMENT, UpdateChannel::Both, baseline).await;
    opened(&mut db, contact, REPLACEMENT).await;
}
/// Under-13 page age stop deletes both stored addresses without queuing a homeowner text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn under_13_page_stop_purges_both_addresses(mut db: Db) {
    let (request, session, contact, baseline) = fixture(&mut db, 90).await;
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(store(&mut tx, contact, ADDRESS, UpdateChannel::Both, 4).await);
    tx.commit().await.expect("caller commit");
    stored(&mut db, contact, ADDRESS, UpdateChannel::Both, baseline).await;
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x8920_0001),
        contact,
        inbound: Inbound {
            words: "I'm 12",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(5),
    };
    let result = stop_if_under_18_for_page(&mut db, session, &msg, request, false)
        .await
        .expect("page age stop");
    assert!(matches!(result, Some((AgeStop::Under13, _))));
    let after = rows(&mut db, contact).await;
    assert_eq!((after.0, after.1), (0, 0), "both addresses purged");
    assert_eq!(outbox(&mut db, contact).await, baseline);
}

/// Count address-store audits only, not the audited authorized reads.
async fn store_audits(db: &mut PgConnection, contact: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM ops.audit_log WHERE actor_id = $1 AND action IN \
         ('update_email_stored', 'conversation_email_stored')",
        contact,
    )
    .await
}

/// D-6322: reject nonliteral inputs without audit; trim and lowercase a valid literal.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn literal_address_and_text_only(mut db: Db) {
    let (_, _, contact, baseline) = fixture(&mut db, 91).await;
    let before = store_audits(&mut db, contact).await;
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(
        !store(
            &mut tx,
            contact,
            "Zelda <zelda@example.com>",
            UpdateChannel::Email,
            4
        )
        .await
    );
    assert!(!store(&mut tx, contact, ADDRESS, UpdateChannel::Text, 4).await);
    assert_eq!(rows(&mut tx, contact).await, (0, 0, 0));
    assert_eq!(store_audits(&mut tx, contact).await, before);
    assert!(
        store(
            &mut tx,
            contact,
            "  Zelda@Example.COM  ",
            UpdateChannel::Email,
            5
        )
        .await
    );
    tx.commit().await.expect("caller commit");
    stored(&mut db, contact, ADDRESS, UpdateChannel::Email, baseline).await;
    opened(&mut db, contact, ADDRESS).await;
    assert_eq!(store_audits(&mut db, contact).await, before + 2);
}

/// Install a fault on the final write, in this test's isolated database only.
async fn install_fault(db: &mut PgConnection) {
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("reset role");
    sqlx::query(
        "CREATE FUNCTION privacy.t892_fail_last_write() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN \
         IF NOT EXISTS (SELECT 1 FROM privacy.update_email WHERE contact_id = NEW.contact_id \
                        AND source = 'web_chat') THEN \
           RAISE EXCEPTION 'missing preceding update address'; \
         END IF; \
         RAISE EXCEPTION 'T892 injected final write failure'; \
         END; $$",
    )
    .execute(&mut *db)
    .await
    .expect("create fault function");
    sqlx::query(
        "CREATE TRIGGER t892_fail_last_write BEFORE INSERT OR UPDATE ON privacy.conversation_email \
         FOR EACH ROW EXECUTE FUNCTION privacy.t892_fail_last_write()",
    )
    .execute(&mut *db)
    .await
    .expect("create fault trigger");
    set_app_role(db).await.expect("app role");
}

/// Remove only the test-created fault before retrying.
async fn remove_fault(db: &mut PgConnection) {
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("reset role");
    sqlx::query("DROP TRIGGER t892_fail_last_write ON privacy.conversation_email")
        .execute(&mut *db)
        .await
        .expect("drop fault trigger");
    sqlx::query("DROP FUNCTION privacy.t892_fail_last_write()")
        .execute(&mut *db)
        .await
        .expect("drop fault function");
    set_app_role(db).await.expect("app role");
}

/// Snapshot the exact encrypted rows and explicit channel for the rollback control.
async fn snapshot(
    db: &mut PgConnection,
    contact: Uuid,
) -> (Uuid, Vec<u8>, Uuid, Vec<u8>, UpdateChannel) {
    let update: (Uuid, Vec<u8>) =
        sqlx::query_as("SELECT id, email FROM privacy.update_email WHERE contact_id = $1")
            .bind(contact)
            .fetch_one(&mut *db)
            .await
            .expect("update row");
    let conversation: (Uuid, Vec<u8>) =
        sqlx::query_as("SELECT id, email FROM privacy.conversation_email WHERE contact_id = $1")
            .bind(contact)
            .fetch_one(&mut *db)
            .await
            .expect("conversation row");
    (
        update.0,
        update.1,
        conversation.0,
        conversation.1,
        update_channel(db, contact).await.expect("channel"),
    )
}

/// K08: an error on the last write must not commit the earlier writes or their audits.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn late_failure_rolls_back_and_retry_succeeds(mut db: Db) {
    let (_, _, contact, baseline) = fixture(&mut db, 92).await;
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(store(&mut tx, contact, ADDRESS, UpdateChannel::Email, 4).await);
    tx.commit().await.expect("control commit");
    let before = snapshot(&mut db, contact).await;
    let audits = store_audits(&mut db, contact).await;
    install_fault(&mut db).await;
    let mut tx = db.begin().await.expect("caller transaction");
    let result = store_web_update_address(
        &mut tx,
        &vault(),
        contact,
        REPLACEMENT,
        UpdateChannel::Both,
        at(5),
    )
    .await;
    assert!(matches!(
        result,
        Err(laftly_intake::api::IntakeError::Vault)
    ));
    let landed: Uuid =
        sqlx::query_scalar("SELECT id FROM privacy.update_email WHERE contact_id = $1")
            .bind(contact)
            .fetch_one(&mut *tx)
            .await
            .expect("earlier write landed");
    assert_ne!(landed, before.0);
    assert_eq!(
        update_channel(&mut tx, contact)
            .await
            .expect("earlier channel"),
        UpdateChannel::Both
    );
    tx.rollback().await.expect("caller rollback");
    assert_eq!(snapshot(&mut db, contact).await, before);
    assert_eq!(store_audits(&mut db, contact).await, audits);
    stored(&mut db, contact, ADDRESS, UpdateChannel::Email, baseline).await;
    remove_fault(&mut db).await;
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(store(&mut tx, contact, REPLACEMENT, UpdateChannel::Both, 5).await);
    tx.commit().await.expect("retry commit");
    stored(&mut db, contact, REPLACEMENT, UpdateChannel::Both, baseline).await;
    opened(&mut db, contact, REPLACEMENT).await;
    assert_eq!(store_audits(&mut db, contact).await, audits + 2);
}

/// A missing request cannot acquire a marker or create a row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn missing_request_does_not_mark(mut db: Db) {
    let (_, _, contact, baseline) = fixture(&mut db, 93).await;
    let missing = Uuid::from_u128(0x892f_ffff);
    let mut tx = db.begin().await.expect("caller transaction");
    assert!(
        !mark_web_update(&mut tx, missing, Mark::Asked, at(4))
            .await
            .expect("no request")
    );
    assert!(!has_mark(&mut tx, missing, Mark::Asked).await);
    tx.commit().await.expect("caller commit");
    assert_eq!(markers(&mut db, missing).await, 0);
    assert_eq!(outbox(&mut db, contact).await, baseline);
}
