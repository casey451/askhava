//! T862 (PICK-029, INT-012, INT-050, PRIV-001, PRIV-002, PRIV-003, PRIV-007, SEC-046; D-5848,
//! D-5972, D-5995, D-5996, D-5997, D-6091): her conversation address on PostgreSQL, fake data only.
//!
//! An address she types after INT-012's cue goes through `privacy::api::read_inbound_for`. It is
//! stored once and sealed, a new one replaces it, and the scrubbed text keeps "[removed]"; an
//! uncued, third-party, quoted or forwarded address is never taken. The update-choice entry point
//! keeps a bare address. A quote-page or page-pick address is never returned by the new reads, and
//! `privacy.contact.email` stays unreadable under the pick-code grant. The purge removes it. With
//! rows for A and B, A's proof returns only A's address. The read takes no contact ID besides the
//! proof's (SEC-046). Each read is audited and counted without the value. The proof comes from the
//! composition root's `session_minter`, so `app/server/src/lib.rs` is compiled in place as
//! `problem_complaint.rs` does (D-2853's exception, logged for this file in D-5956). Every address
//! is under the reserved `.test` or `example.com` domains and every phone is a 555-01xx number.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_ops::api::export_audit;
use laftly_privacy::api::{
    CONVERSATION_EMAIL_STORED, Field, InboundWords, NewContact, Purpose, Reader, UpdateAddress,
    Vault, VaultError, grant_for, keep_conversation_address, purge_contact,
    read_conversation_for_pick_code, read_for_pick_code, read_inbound_for,
    read_own_conversation_email, read_update_address, store_contact, store_shared_email,
    store_update_address,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate
/// for its `session_minter` only.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the session minter is called here")]
mod server;
#[allow(
    unused_imports,
    reason = "the compiled server modules name each other from the crate root"
)]
use server::*;

const WORDS: InboundWords<'static> = InboundWords {
    emergency: &[],
    opt_out: &["stop"],
    help: &["help"],
    start: &["start"],
};
const OWN: &str = "vault_read.portals_homeowner.own_record";
const CODE: &str = "vault_read.picks.pick_code";

/// One audit row as `(subject, actor, field)`.
type Row = (Uuid, Option<Uuid>, Option<String>);

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x62), &key(0x86), &url).expect("vault")
}

/// A fake homeowner contact with only a phone.
async fn her(db: &mut PgConnection, phone: &str) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..NewContact::default()
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// Her message `raw` read as `inbound_text` and `chat_codes` read it; the scrubbed text.
async fn says(db: &mut PgConnection, contact: Uuid, raw: &str) -> String {
    let read = read_inbound_for(db, &vault(), contact, raw, &WORDS)
        .await
        .expect("read");
    read.text.as_str().to_owned()
}

async fn for_code(db: &mut PgConnection, contact: Uuid) -> Option<String> {
    let read = read_conversation_for_pick_code(db, &vault(), contact)
        .await
        .expect("code read");
    read.map(|a| a.into_secret().expose_secret().to_owned())
}

async fn own(db: &mut PgConnection, contact: Uuid) -> Option<String> {
    let proof = server::session_minter().homeowner(contact);
    // SEC-046: the call takes the connection, the vault and the proof, and no contact ID.
    let read = read_own_conversation_email(db, &vault(), &proof)
        .await
        .expect("own read");
    read.map(|a| a.into_secret().expose_secret().to_owned())
}

/// `(subject, actor, field)` of every `privacy.conversation_email` audit row with `action`.
async fn rows(db: &mut PgConnection, action: &str) -> Vec<Row> {
    let all = export_audit(db, 0, 1000).await.expect("export");
    all.into_iter()
        .filter(|r| r.action == action && r.subject_kind == "privacy.conversation_email")
        .map(|r| (r.subject_id, r.actor_id, r.field))
        .collect()
}

/// The whole audit log as text, to show no value is in it.
async fn audit_text(db: &mut PgConnection) -> String {
    sqlx::query_scalar(
        "SELECT coalesce(string_agg(row_to_json(a)::text, ' '), '') FROM ops.audit_log a",
    )
    .fetch_one(db)
    .await
    .expect("audit text")
}

async fn held(db: &mut PgConnection, contact: Uuid) -> Vec<(Uuid, Vec<u8>)> {
    sqlx::query_as("SELECT id, email FROM privacy.conversation_email WHERE contact_id = $1")
        .bind(contact)
        .fetch_all(db)
        .await
        .expect("rows")
}

async fn reads(db: &mut PgConnection, action: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT coalesce(sum(reads), 0)::bigint FROM privacy.read_count WHERE action = $1",
    )
    .bind(action)
    .fetch_one(db)
    .await
    .expect("count")
}

/// INT-012, PRIV-002, D-5848: a cued address is stored once and sealed, the scrub unchanged; a
/// new one replaces it; an unclear message keeps it; the pick-code read is audited and counted.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_typed_address_is_stored_once_and_sealed(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0141").await;
    for _ in 0..2 {
        let text = says(&mut db, a, "my email is Pat.Example@Mail.test thanks").await;
        assert_eq!(text, "my email is [removed] thanks");
    }
    let first = held(&mut db, a).await;
    assert_eq!(first.len(), 1);
    assert!(!first[0].1.windows(5).any(|w| w == b"@mail"), "sealed");
    let stored = (first[0].0, Some(a), Some("email".to_owned()));
    assert_eq!(rows(&mut db, CONVERSATION_EMAIL_STORED).await, [stored]);
    says(&mut db, a, "my email is a@mail.test or b@mail.test").await;
    assert_eq!(
        for_code(&mut db, a).await.as_deref(),
        Some("pat.example@mail.test")
    );
    says(&mut db, a, "hi, my email is: pat.other@mail.test").await;
    let second = held(&mut db, a).await;
    assert_ne!(second[0].0, first[0].0, "a new row ID");
    assert_eq!(
        for_code(&mut db, a).await.as_deref(),
        Some("pat.other@mail.test")
    );
    assert_eq!(rows(&mut db, CONVERSATION_EMAIL_STORED).await.len(), 2);
    let e = Some("email".to_owned());
    let code = [(first[0].0, None, e.clone()), (second[0].0, None, e)];
    assert_eq!(rows(&mut db, CODE).await, code);
    assert_eq!(reads(&mut db, CODE).await, 2);
    let log = audit_text(&mut db).await;
    assert!(
        !log.contains("pat.example") && !log.contains("pat.other"),
        "no value audited"
    );
}

/// INT-012, D-5996: a cued Spanish address is taken; with accents and a colon.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_cued_spanish_address_is_taken(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0148").await;
    says(
        &mut db,
        a,
        "Mi correo electrónico es: rosa@mail.test gracias",
    )
    .await;
    assert_eq!(
        for_code(&mut db, a).await.as_deref(),
        Some("rosa@mail.test")
    );
    // L-0816: use a different address so the first capture cannot mask a missed cue.
    says(
        &mut db,
        a,
        "Mi correo electro\u{301}nico es: rosa.other@mail.test gracias",
    )
    .await;
    assert_eq!(
        for_code(&mut db, a).await.as_deref(),
        Some("rosa.other@mail.test")
    );
}

/// D-5996, D-5997, D-6292: an uncued, third-party, quoted, reported or forwarded address, a
/// second address in any spelling, extra text or a hidden character is never taken: no row, no
/// capture audit, and the scrub still cuts each address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_uncued_quoted_or_forwarded_address_is_never_taken(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0149").await;
    for raw in [
        "pat@mail.test",
        "send it to my son at x@example.com",
        "The shop emailed me: my email is shop@example.com",
        "El taller me envió: mi correo es taller@example.com",
        "The plumber said\nmy email is shop@example.com",
        "Joe: my email is joe@example.com",
        "He sent this: my email is shop@example.com",
        "The shop's text: my email is shop@example.com",
        "My son asked me to add his: my email is kid@example.com",
        "The shop wrote: \"Hello,\nmy email is shop@example.com\nThanks\"",
        "El taller escribió: \"Hola,\nmi correo es taller@example.com\nGracias\"",
        "my email is pat@mail.test or kid at gmail dot com",
        "FW: my email is shop@example.com",
        "Re: my email is shop@example.com",
        "RV: mi correo es taller@example.com",
        "> my email is shop@example.com",
        "so my email is pat@mail.test",
        "my email is pat@mail.test ok",
        "my email is pat@mail.test pat@mail.test",
        "amy email is pat@mail.test",
        "my\u{200B} email is pat@mail.test",
    ] {
        let text = says(&mut db, a, raw).await;
        assert!(text.contains("[removed]") && !text.contains('@'), "{raw}");
    }
    assert!(held(&mut db, a).await.is_empty());
    assert!(rows(&mut db, CONVERSATION_EMAIL_STORED).await.is_empty());
}

/// INT-050, D-5997: the update-choice entry point keeps a bare address once, sealed, inside the
/// caller's transaction, replacing an earlier one; a malformed answer writes nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_update_choice_keeps_a_bare_address(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0150").await;
    says(&mut db, a, "my email is old@mail.test").await;
    let mut tx = sqlx::Acquire::begin(&mut *db).await.expect("tx");
    for _ in 0..2 {
        let kept = keep_conversation_address(&mut tx, &vault(), a, " New@Mail.test ").await;
        assert_eq!(kept, Ok(true));
    }
    let bad = keep_conversation_address(&mut tx, &vault(), a, "new@mail").await;
    assert_eq!(bad, Ok(false));
    tx.commit().await.expect("commit");
    let rows_now = held(&mut db, a).await;
    assert_eq!(rows_now.len(), 1);
    assert!(!rows_now[0].1.windows(5).any(|w| w == b"@mail"), "sealed");
    assert_eq!(for_code(&mut db, a).await.as_deref(), Some("new@mail.test"));
    assert_eq!(rows(&mut db, CONVERSATION_EMAIL_STORED).await.len(), 2);
}

/// PICK-029, D-050: a quote-page or page-pick address is never returned by either read, and the
/// pick-code grant still opens no contact email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_quote_page_or_page_pick_address_is_never_returned(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0142").await;
    let page = UpdateAddress::parse("sam@mail.test").expect("shape");
    let at = Timestamp::from_second(1_793_000_000).expect("t");
    store_update_address(&mut db, &vault(), a, &page, at)
        .await
        .expect("quote page");
    let pick = SecretString::from("lee@mail.test".to_owned());
    store_shared_email(&mut db, &vault(), a, &pick)
        .await
        .expect("page pick");
    assert_eq!(for_code(&mut db, a).await, None);
    assert_eq!(own(&mut db, a).await, None);
    assert!(grant_for(Reader::Picks, Purpose::PickCode, &[Field::Email]).is_none());
    let code = read_for_pick_code(&mut db, &vault(), a)
        .await
        .expect("phone read");
    assert!(code.email.is_none() && code.phone.is_some());
    assert!(rows(&mut db, CODE).await.is_empty() && rows(&mut db, OWN).await.is_empty());
}

/// PRIV-007: the contact purge removes her conversation address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_purge_removes_it(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0143").await;
    says(&mut db, a, "my email is pat@mail.test").await;
    assert_eq!(held(&mut db, a).await.len(), 1);
    assert!(purge_contact(&mut db, a).await.expect("purge"));
    assert!(held(&mut db, a).await.is_empty());
    assert_eq!(for_code(&mut db, a).await, None);
}

/// SEC-046, PRIV-021, D-5972: with rows for A and B, A's proof returns only A's address and B's
/// only B's; one with none gets nothing; each read is audited as its homeowner without the value.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_homeowner_proof_reads_only_her_own_address(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0144").await;
    let b = her(&mut db, "928-555-0145").await;
    let c = her(&mut db, "928-555-0146").await;
    says(&mut db, a, "my email is ada@mail.test").await;
    says(&mut db, b, "my email is bea@mail.test").await;
    assert_eq!(own(&mut db, a).await.as_deref(), Some("ada@mail.test"));
    assert_eq!(own(&mut db, b).await.as_deref(), Some("bea@mail.test"));
    assert_eq!(own(&mut db, c).await, None);
    let (ra, rb) = (held(&mut db, a).await[0].0, held(&mut db, b).await[0].0);
    let e = Some("email".to_owned());
    assert_eq!(
        rows(&mut db, OWN).await,
        [(ra, Some(a), e.clone()), (rb, Some(b), e)]
    );
    assert_eq!(reads(&mut db, OWN).await, 2);
    let log = audit_text(&mut db).await;
    assert!(
        !log.contains("ada@") && !log.contains("bea@"),
        "no value audited"
    );
}

/// PRIV-003, D-753: a read on a connection inside a transaction is refused and opens nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_read_inside_a_transaction_is_refused(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "928-555-0147").await;
    says(&mut db, a, "my email is pat@mail.test").await;
    let mut tx = sqlx::Acquire::begin(&mut *db).await.expect("tx");
    let read = read_conversation_for_pick_code(&mut tx, &vault(), a).await;
    assert_eq!(read.err(), Some(VaultError::InTransaction));
}

/// PRIV-002, L-1353, L-0821: an address row pointed at another contact, or copied into the other
/// address table, never opens; put back, it opens for its own contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_address_row_moved_to_another_contact_never_opens(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let a = her(&mut db, "+19285550161").await;
    let b = her(&mut db, "+19285550162").await;
    keep_conversation_address(&mut db, &vault(), a, "ana@example.com")
        .await
        .expect("kept");
    let update = UpdateAddress::parse("ana@example.com").expect("address");
    store_update_address(&mut db, &vault(), a, &update, Timestamp::now())
        .await
        .expect("stored");
    point_at(&mut db, (a, b)).await;
    let code = read_conversation_for_pick_code(&mut db, &vault(), b).await;
    assert_eq!(code.err(), Some(VaultError::Sealed), "conversation");
    let sent = read_update_address(&mut db, &vault(), b).await;
    assert_eq!(sent.err(), Some(VaultError::Sealed), "update");
    point_at(&mut db, (b, a)).await;
    assert_eq!(
        for_code(&mut db, a).await.as_deref(),
        Some("ana@example.com")
    );
    sqlx::query(
        "UPDATE privacy.conversation_email c SET id = u.id, email = u.email \
         FROM privacy.update_email u WHERE u.contact_id = c.contact_id",
    )
    .execute(&mut *db)
    .await
    .expect("copied");
    let copied = read_conversation_for_pick_code(&mut db, &vault(), a).await;
    assert_eq!(
        copied.err(),
        Some(VaultError::Sealed),
        "copied across tables"
    );
}

/// Points both address rows of contact `from` at contact `to`, as a stray write could.
async fn point_at(db: &mut PgConnection, (from, to): (Uuid, Uuid)) {
    for table in ["conversation_email", "update_email"] {
        let sql = format!("UPDATE privacy.{table} SET contact_id = $2 WHERE contact_id = $1");
        let moved = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(from)
            .bind(to)
            .execute(&mut *db)
            .await
            .expect("moved");
        assert_eq!(moved.rows_affected(), 1, "{table}");
    }
}
