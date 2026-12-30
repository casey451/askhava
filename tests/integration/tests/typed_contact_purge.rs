//! Unused typed contacts expire 48 hours after creation or the latest web verification.
//! Requirements: PRIV-032, PRIV-001, PRIV-010, CON-035, SEC-055. Decisions: D-7676.
//!
//! Hermes L-1932: a number typed in the web chat was stored for good before its code proved it. The
//! purge runs here through the worker's own registry or `purge_typed_contacts`, on a pool whose
//! every connection is the app role, so the migrations' grants are what lets it delete. Each record
//! that keeps a contact is tried alone; the races stop one side on a row lock and let the other run.
//! The composition root is compiled in place, as in `short_lived_purge.rs` (D-736). Fake data only.

use std::path::Path;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::{Lease, ManualClock, Settings, WorkerId, claim};
use laftly_intake::api::rules::Settings as ChatRules;
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, admit_new_request, chat_message,
    check_code, check_code_replay, send_code, start_chat,
};
use laftly_integration::{set_app_role, wait_for_lock_waiters};
use laftly_messaging::api::{Language, NewText, Relation, RevokeChannel, enqueue, suppress_logged};
use laftly_picks::api::ConfirmSettings;
use laftly_privacy::api::{
    NewContact, TYPED_CONTACT_DELETED, UsPhone, Vault, VaultError, claim_typed_contact,
    find_by_phone, phone_digests, rotate_batch, store_contact, store_typed_contact,
    typed_contacts_due, verify_web_contact,
};
use secrecy::SecretString;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the worker's purges are called here")]
mod server;
use server::short_lived_purge::schedule;
use server::typed_contact_purge::purge_typed_contacts;
use server::*;

const HOUR: SignedDuration = SignedDuration::from_hours(1);
const MINUTE: SignedDuration = SignedDuration::from_mins(1);
const RIGHT: &str = "246810";

/// A vault with fake keys, `versions` index keys of them.
fn vault_with(versions: u8) -> Vault {
    let key = |v: u8, b: u8| format!("{v}:{}", STANDARD.encode([b; 32]));
    let index: Vec<String> = (1..=versions).map(|v| key(v, 0x40 + v)).collect();
    Vault::new(
        &SecretString::from(key(1, 0x31)),
        &SecretString::from(index.join(",")),
        &SecretString::from("postgres://laftly_app@db.invalid/laftly"),
    )
    .expect("vault")
}

fn vault() -> Vault {
    vault_with(1)
}

/// Fake number `n` of the 555-0100 block.
fn phone(n: u8) -> UsPhone {
    UsPhone::parse(&format!("928-555-01{n:02}")).expect("fake US number")
}

fn sql_time(at: Timestamp) -> jiff_sqlx::Timestamp {
    jiff_sqlx::Timestamp::from(at)
}

/// A pool whose every connection runs as the app role.
async fn app_pool(pool: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .after_connect(|conn, _| Box::pin(async move { set_app_role(conn).await }))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app-role pool")
}

/// Makes contact `id`, and its mark if it has one, as old as if both were made at `at`.
async fn age(pool: &PgPool, id: Uuid, at: Timestamp) {
    for sql in [
        "UPDATE privacy.contact SET created_at = $2 WHERE id = $1",
        "UPDATE privacy.typed_contact SET last_found_at = $2 WHERE contact_id = $1",
    ] {
        sqlx::query(sql)
            .bind(id)
            .bind(sql_time(at))
            .execute(pool)
            .await
            .expect("age");
    }
}

/// The contact of typed number `n`, made at `at`, as the web chat stores it.
async fn typed(pool: &PgPool, n: u8, at: Timestamp) -> Uuid {
    let app = app_pool(pool).await;
    let mut db = app.acquire().await.expect("conn");
    let id = store_typed_contact(&mut db, &vault(), &phone(n))
        .await
        .expect("typed contact");
    age(pool, id, at).await;
    id
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

/// How many rows the vault holds of contact `id`: itself, its digests and its mark.
async fn rows(pool: &PgPool, id: Uuid) -> [i64; 3] {
    let mut held = [0; 3];
    for (slot, sql) in held.iter_mut().zip([
        "SELECT count(*) FROM privacy.contact WHERE id = $1",
        "SELECT count(*) FROM privacy.contact_index WHERE contact_id = $1",
        "SELECT count(*) FROM privacy.typed_contact WHERE contact_id = $1",
    ]) {
        *slot = sqlx::query_scalar(sql)
            .bind(id)
            .fetch_one(pool)
            .await
            .expect("rows");
    }
    held
}

/// Runs the daily purge due at `at` through the registry the `worker` binary runs, on `app`.
async fn worker_day(app: &PgPool, at: Timestamp, name: &str) {
    let clock = Arc::new(ManualClock::new(at));
    let mut conn = app.acquire().await.expect("conn");
    sqlx::query("DELETE FROM core.task")
        .execute(&mut *conn)
        .await
        .expect("only this run's task");
    schedule(&mut conn, at - HOUR * 24).await.expect("seed");
    drop(conn);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("d7676-{name}"));
    std::fs::create_dir_all(&dir).expect("storage dir");
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        (
            "LAFTLY_DATABASE_URL",
            "postgres://fake@localhost/fake".into(),
        ),
        (
            "LAFTLY_STORAGE_BASE_URL",
            format!("file://{}", dir.display()),
        ),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-for-d7676-not-a-real-key".into(),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let stream = offdb_stream::OffDbStream::from_settings(&settings, pairs.clone(), clock.clone())
        .expect("stream");
    let registry = worker_registry(&settings, stream, (None, ConfirmSettings::default()), pairs)
        .expect("registry");
    let owner = WorkerId::new(app).await.expect("worker");
    let tasks = claim(app, owner, at, SignedDuration::from_secs(60), 50)
        .await
        .expect("claim");
    assert_eq!(tasks.len(), 1, "one purge a day");
    for task in tasks {
        registry
            .run(app, &*clock, owner, task, Lease::WORKER)
            .await
            .expect("run");
    }
}

/// L-1932 (PRIV-032, PRIV-001): the worker's daily run deletes a typed number's contact at 48
/// hours, its digests and mark with it, and keeps one a minute younger. One audit row says so and
/// names the ID only. A second run deletes nothing, and the younger one goes the next day.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_typed_number_goes_48_hours_after_it_was_made(pool: PgPool) {
    let at = Timestamp::now() + HOUR * 72;
    let old = typed(&pool, 1, at - HOUR * 48).await;
    let young = typed(&pool, 2, at - HOUR * 48 + MINUTE).await;
    assert_eq!(rows(&pool, old).await, [1, 1, 1]);
    let app = app_pool(&pool).await;
    for run in ["first", "second"] {
        worker_day(&app, at, run).await;
        assert_eq!(rows(&pool, old).await, [0, 0, 0], "{run}");
        assert_eq!(rows(&pool, young).await, [1, 1, 1], "{run}");
        let audited: Vec<String> = sqlx::query_scalar(
            "SELECT concat_ws(' ', actor_kind, actor_id, subject_kind, subject_id, from_status, \
             to_status, field) FROM ops.audit_log WHERE action = $1",
        )
        .bind(TYPED_CONTACT_DELETED)
        .fetch_all(&pool)
        .await
        .expect("audit");
        let row = format!("system privacy.contact {old}");
        assert_eq!(audited, [row], "{run}: one row, an ID and no detail");
    }
    assert_eq!(purge_typed_contacts(&app, at + HOUR * 24, 50).await, Ok(1));
    assert_eq!(rows(&pool, young).await, [0, 0, 0]);
}

/// A row that names contact `$1` or its digest `$2`, made at `$3` (long ago), and nothing else.
struct Record {
    /// `schema.table.column` it names the contact by.
    column: &'static str,
    sql: &'static str,
}

const fn record(column: &'static str, sql: &'static str) -> Record {
    Record { column, sql }
}

/// Every record that keeps a contact for good: the mark goes and the contact stays.
#[rustfmt::skip]
const RECORDS: [Record; 28] = [
    // A verified code.
    record("intake.web_chat_session.contact_id", "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at, contact_id, code_sent_at, verified_at) VALUES (sha256($2), 'web', $3, $1, $3, $3)"),
    record("intake.web_chat_session.contact_id", "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at, contact_id, code_sent_at, code_used_at) VALUES (sha256($2), 'web', $3, $1, $3, $3)"),
    record("portals.session.actor_id", "INSERT INTO portals.session (token_sha256, realm, actor_id, created_at, expires_at) VALUES (sha256($2), 'homeowner', $1, $3, $3::timestamptz + interval '1 hour')"),
    record("portals.code_challenge.subject_id", "INSERT INTO portals.code_challenge (purpose, subject_id, sent_at, used_at) SELECT 'homeowner_signin', $1, $3, $3 WHERE $2::bytea IS NOT NULL"),
    record("portals.code_challenge.actor_id", "INSERT INTO portals.code_challenge (purpose, subject_id, actor_id, sent_at, used_at) SELECT 'confirm_press', gen_random_uuid(), $1, $3, $3 WHERE $2::bytea IS NOT NULL"),
    // A request, its homeowner, property and consent record.
    record("intake.homeowner.contact_id", "INSERT INTO intake.homeowner (contact_id, created_at) SELECT $1, $3 WHERE $2::bytea IS NOT NULL"),
    record("intake.homeowner.contact_id", "WITH h AS (INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, $3) RETURNING id), c AS (INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, consent_template, consent_sent_at, opened_at) SELECT h.id, 'en', gen_random_uuid(), 'consent_web', $3, $3 FROM h WHERE $2::bytea IS NOT NULL RETURNING id, homeowner_id) INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, web_chat_session, consent_version, consented_at) SELECT c.homeowner_id, c.id, 'web_chat', gen_random_uuid(), 'con_031.v1', $3 FROM c"),
    record("intake.property.contact_id", "WITH h AS (INSERT INTO intake.homeowner (contact_id, created_at) VALUES (gen_random_uuid(), $3) RETURNING id) INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) SELECT h.id, $1, 'lake_havasu_city', $3 FROM h WHERE $2::bytea IS NOT NULL"),
    record("intake.consent_phone_wait.contact_id", "INSERT INTO intake.consent_phone_wait (contact_id, since) SELECT $1, $3 WHERE $2::bytea IS NOT NULL"),
    // A job: its line, its pick code, its release.
    record("calls.number_pool.homeowner_id", "INSERT INTO calls.number_pool (job_id, homeowner_id, business_id, pool_number, shared, assigned_at, closed_at) SELECT gen_random_uuid(), $1, gen_random_uuid(), '+19285550190', false, $3, $3 WHERE $2::bytea IS NOT NULL"),
    record("picks.code_attempt.contact_id", "INSERT INTO picks.code_attempt (job_id, contact_id, channel, sent_at) SELECT gen_random_uuid(), $1, 'sms', $3 WHERE $2::bytea IS NOT NULL"),
    record("picks.release.contact_id", "INSERT INTO picks.release (pick_id, job_id, business_id, basis, released_at, contact_id, mail_chosen) SELECT gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), 'paid', $3, $1, false WHERE $2::bytea IS NOT NULL"),
    // An opt-out: a STOP, a START, the list itself, one still to replay after a restore.
    record("messaging.optout_event.digest", "INSERT INTO messaging.optout_event (action, channel, detected, index_version, digest, effective_at) SELECT 'opt_out', 'text', 'word:stop', 1, $2, $3 WHERE $1::uuid IS NOT NULL"),
    record("messaging.optout_event.digest", "INSERT INTO messaging.optout_event (action, channel, detected, index_version, digest, effective_at) SELECT 'start', 'text', 'word:start', 1, $2, $3 WHERE $1::uuid IS NOT NULL"),
    record("messaging.suppression.digest", "INSERT INTO messaging.suppression (index_version, digest, event_id, since) SELECT 1, $2, gen_random_uuid(), $3 WHERE $1::uuid IS NOT NULL"),
    record("messaging.suppression_recovery.digest", "INSERT INTO messaging.suppression_recovery (request_id, ordinal, index_version, digest, channel, detected, since, lifted) SELECT gen_random_uuid(), 1, 1, $2, 'help_form', 'word:stop', $3, false WHERE $1::uuid IS NOT NULL"),
    // A message in either direction, or how she wants them.
    record("messaging.inbox_contact.contact_id", "INSERT INTO messaging.inbox_contact (inbox_id, contact_id, received_at) SELECT gen_random_uuid(), $1, $3 WHERE $2::bytea IS NOT NULL"),
    record("messaging.outbox.recipient_id", "INSERT INTO messaging.outbox (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, body, created_at) VALUES (encode(sha256($2), 'hex'), 'fake', $1, 'homeowner', '{}', 'fake', $3)"),
    record("messaging.outbox.subject_ids", "INSERT INTO messaging.outbox (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, body, created_at) VALUES (encode(sha256($2), 'hex'), 'fake', gen_random_uuid(), 'business', ARRAY[$1], 'fake', $3)"),
    record("messaging.portal_notice.recipient_id", "INSERT INTO messaging.portal_notice (outbox_id, recipient_id, template_id, subject_ids, created_at) SELECT gen_random_uuid(), $1, 'fake', '{}', $3 WHERE $2::bytea IS NOT NULL"),
    record("messaging.portal_notice.subject_ids", "INSERT INTO messaging.portal_notice (outbox_id, recipient_id, template_id, subject_ids, created_at) SELECT gen_random_uuid(), gen_random_uuid(), 'fake', ARRAY[$1], $3 WHERE $2::bytea IS NOT NULL"),
    record("messaging.email_outbox.recipient_id", "INSERT INTO messaging.email_outbox (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, class, subject, html, plain, not_before, queued_at) VALUES (encode(sha256($2), 'hex'), 'fake', $1, 'homeowner', '{}', 'notice', 's', 'h', 'p', $3, $3)"),
    record("messaging.email_outbox.subject_ids", "INSERT INTO messaging.email_outbox (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, class, subject, html, plain, not_before, queued_at) VALUES (encode(sha256($2), 'hex'), 'fake', gen_random_uuid(), 'business', ARRAY[$1], 'notice', 's', 'h', 'p', $3, $3)"),
    record("messaging.update_channel.recipient_id", "INSERT INTO messaging.update_channel (recipient_id, channel, updated_at) SELECT $1, 'email', $3 WHERE $2::bytea IS NOT NULL"),
    // A HELP, a help request, an alert or a list item about it.
    record("ops.help_keyword.contact_id", "INSERT INTO ops.help_keyword (contact_id, at) SELECT $1, $3 WHERE $2::bytea IS NOT NULL"),
    record("ops.help_request.asker_id", "INSERT INTO ops.help_request (asker, asker_id, opened_at, due_at, closed_at) SELECT 'homeowner', $1, $3, $3::timestamptz + interval '1 hour', $3 WHERE $2::bytea IS NOT NULL"),
    record("ops.alert.subject_id", "INSERT INTO ops.alert (raised_at, kind, severity, subject_kind, subject_id, resolved_at) SELECT $3, 'fake', 'high', 'privacy.contact', $1, $3 WHERE $2::bytea IS NOT NULL"),
    record("ops.push_item.subject_id", "INSERT INTO ops.push_item (kind, subject_kind, subject_id, show_from, done_at) SELECT 'fake', 'privacy.contact', $1, $3, $3 WHERE $2::bytea IS NOT NULL"),
];

/// What the vault itself keeps a contact for: a stated name, any other field, an address of hers.
#[rustfmt::skip]
const VAULT_RECORDS: [Record; 7] = [
    record("privacy.stated_name.contact_id", "INSERT INTO privacy.stated_name (contact_id, name, key_version, digest, index_version, created_at) VALUES ($1, 'x', 1, $2, 1, $3)"),
    record("privacy.update_email.contact_id", "INSERT INTO privacy.update_email (id, contact_id, email, source, confirm_salt, stored_at) SELECT gen_random_uuid(), $1, 'x', 'web_chat', decode(repeat('00', 16), 'hex'), $3 WHERE $2::bytea IS NOT NULL"),
    record("privacy.conversation_email.contact_id", "INSERT INTO privacy.conversation_email (id, contact_id, email, stored_at) SELECT gen_random_uuid(), $1, 'x', $3 WHERE $2::bytea IS NOT NULL"),
    record("privacy.contact.name", "UPDATE privacy.contact SET name = decode(repeat('01', 40), 'hex') WHERE id = $1 AND $2::bytea IS NOT NULL AND $3::timestamptz IS NOT NULL"),
    record("privacy.contact.email", "UPDATE privacy.contact SET email = decode(repeat('01', 40), 'hex') WHERE id = $1 AND $2::bytea IS NOT NULL AND $3::timestamptz IS NOT NULL"),
    record("privacy.contact.address", "UPDATE privacy.contact SET address = decode(repeat('01', 40), 'hex') WHERE id = $1 AND $2::bytea IS NOT NULL AND $3::timestamptz IS NOT NULL"),
    record("privacy.contact.onsite_contact", "UPDATE privacy.contact SET onsite_contact = decode(repeat('01', 40), 'hex') WHERE id = $1 AND $2::bytea IS NOT NULL AND $3::timestamptz IS NOT NULL"),
];

/// Stores `kept`'s row for contact `id`, dated `at`, past the foreign keys of rows it needs none of.
async fn store(pool: &PgPool, kept: &Record, (id, at): (Uuid, Timestamp)) {
    let mut tx = pool.begin().await.expect("begin");
    let digest = phone_digests(&mut tx, id).await.expect("digests")[0].1;
    sqlx::query("SET LOCAL session_replication_role = replica")
        .execute(&mut *tx)
        .await
        .expect("no foreign keys");
    let done = sqlx::query(kept.sql)
        .bind(id)
        .bind(&digest[..])
        .bind(sql_time(at))
        .execute(&mut *tx)
        .await
        .unwrap_or_else(|e| panic!("{}: {e}", kept.column));
    assert_eq!(done.rows_affected(), 1, "{}", kept.column);
    tx.commit().await.expect("commit");
}

/// L-1932 (PRIV-032, CON-035): each record alone keeps a contact far past 48 hours, though the
/// record is itself 90 days old, and ends its mark, so it is never asked about again; the typed
/// number beside them that has none goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn each_record_alone_keeps_it(pool: PgPool) {
    records_keep_contact(pool, false).await;
}

/// PRIV-032: all the same record protections apply after the web code succeeds.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn each_record_keeps_a_verified_contact(pool: PgPool) {
    records_keep_contact(pool, true).await;
}

/// Exercise every linked-record case with either kind of temporary contact.
async fn records_keep_contact(pool: PgPool, verified: bool) {
    let at = Timestamp::now() + HOUR * 72;
    let made = at - HOUR * 24 * 90;
    let mut kept = Vec::new();
    for (n, one) in (1..).zip(RECORDS.iter().chain(&VAULT_RECORDS)) {
        let id = typed(&pool, n, made).await;
        if verified {
            let mut db = pool.acquire().await.expect("db");
            verify_web_contact(&mut db, id, made + HOUR)
                .await
                .expect("verify");
        }
        store(&pool, one, (id, made)).await;
        kept.push((one, id));
    }
    let none = typed(&pool, 0, made).await;
    let app = app_pool(&pool).await;
    for (run, deleted) in [("first", 1), ("second", 0)] {
        let gone = purge_typed_contacts(&app, at, 7).await;
        for (one, id) in &kept {
            assert_eq!(rows(&pool, *id).await, [1, 1, 0], "{run}: {}", one.column);
        }
        assert_eq!(gone, Ok(deleted), "{run}");
    }
    assert_eq!(rows(&pool, none).await, [0, 0, 0]);
}

/// What says someone may be using a contact now: `$1` the contact, `$2` a moment before the purge.
#[rustfmt::skip]
const IN_USE: [(&str, &str); 6] = [
    ("a chat that just started", "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at, contact_id) VALUES (sha256('a'), 'web', $2, $1)"),
    ("a code sent minutes ago", "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at, contact_id, code_sent_at) VALUES (sha256('b'), 'web', $2::timestamptz - interval '3 days', $1, $2)"),
    ("a code that still works", "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at, contact_id, code_expires_at) VALUES (sha256('c'), 'web', $2::timestamptz - interval '3 days', $1, $2::timestamptz + interval '10 minutes')"),
    ("a sign-in code sent minutes ago", "INSERT INTO portals.code_challenge (purpose, subject_id, sent_at) VALUES ('homeowner_signin', $1, $2)"),
    ("work still queued about it", "INSERT INTO core.task (kind, payload, run_at) VALUES ('fake', jsonb_build_object('contact', $1::uuid), $2)"),
    ("a look-up of the number", "UPDATE privacy.typed_contact SET last_found_at = $2 WHERE contact_id = $1"),
];

/// PRIV-032, SEC-055: a contact someone is using now stays, for each sign of it alone, and keeps
/// its mark. A day after the last sign (once the queued work is done) it goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_contact_in_use_stays_until_a_day_later(pool: PgPool) {
    in_use_stays(pool, false).await;
}

/// PRIV-032: the 48-hour verification deadline never overrides active use.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_verified_contact_stays_while_in_use(pool: PgPool) {
    in_use_stays(pool, true).await;
}

/// The same recent activity defers both types of cleanup to the next eligible run.
async fn in_use_stays(pool: PgPool, verified: bool) {
    let at = Timestamp::now() + HOUR * 72;
    let mut used = Vec::new();
    for (n, (sign, sql)) in (1..).zip(IN_USE) {
        let id = typed(&pool, n, at - HOUR * 90).await;
        if verified {
            let mut db = pool.acquire().await.expect("db");
            verify_web_contact(&mut db, id, at - HOUR * 48)
                .await
                .expect("verify");
        }
        sqlx::query(sql)
            .bind(id)
            .bind(sql_time(at - MINUTE * 5))
            .execute(&pool)
            .await
            .expect(sign);
        used.push((sign, id));
    }
    let app = app_pool(&pool).await;
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    for (sign, id) in &used {
        assert_eq!(rows(&pool, *id).await, [1, 1, 1], "{sign}");
    }
    let next = at + HOUR * 25;
    assert_eq!(
        purge_typed_contacts(&app, next, 50).await,
        Ok(5),
        "but the queued"
    );
    sqlx::query("UPDATE core.task SET done_at = now()")
        .execute(&pool)
        .await
        .expect("done");
    assert_eq!(purge_typed_contacts(&app, next, 50).await, Ok(1));
}

/// PRIV-032: a look-up of the number by anyone counts as use, on the database's clock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_look_up_moves_the_mark(pool: PgPool) {
    let now = Timestamp::now();
    let id = typed(&pool, 1, now - HOUR * 90).await;
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("conn");
    let found = find_by_phone(&mut db, &vault(), phone(1).e164()).await;
    assert_eq!(found, Ok(Some(id)));
    assert_eq!(purge_typed_contacts(&app, now + HOUR * 23, 50).await, Ok(0));
    assert_eq!(purge_typed_contacts(&app, now + HOUR * 25, 50).await, Ok(1));
}

/// L-1932 (PRIV-032): no other contact is ever deleted, however old and with no record at all: one
/// from a text or call (stored by number), an imported one with no number, one made before the
/// marks existed, and a business's staff phone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn other_contacts_are_never_touched(pool: PgPool) {
    let at = Timestamp::now();
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("conn");
    let text = |s: &str| Some(SecretString::from(s.to_owned()));
    let contacts = [
        NewContact {
            phone: text("928-555-0151"),
            ..NewContact::default()
        },
        NewContact {
            name: text("Fake Person"),
            ..NewContact::default()
        },
        NewContact {
            phone: text("928-555-0152"),
            email: text("fake@example.com"),
            address: text("1 Test Way"),
            ..NewContact::default()
        },
    ];
    let mut others = Vec::new();
    for new in &contacts {
        let id = store_contact(&mut db, &vault(), new).await.expect("other");
        age(&pool, id, at - HOUR * 24 * 3650).await;
        others.push((id, rows(&pool, id).await));
    }
    sqlx::query(
        "INSERT INTO privacy.staff_phone (line_id, number, set_at) \
         VALUES (gen_random_uuid(), decode(repeat('01', 40), 'hex'), now() - interval '9 years')",
    )
    .execute(&pool)
    .await
    .expect("staff phone");
    worker_day(&app, at, "others").await;
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    for (id, before) in others {
        assert_eq!(before[2], 0, "never marked");
        assert_eq!(rows(&pool, id).await, before);
    }
    let staff = "SELECT count(*) FROM privacy.staff_phone";
    assert_eq!(count(&pool, staff).await, 1);
}

/// Every `.rs` file under `dir`, its text by its path.
fn sources(dir: &Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("source");
            found.push((path.display().to_string(), text));
        }
    }
}

/// PRIV-032: only the web chat's typed number is stored with a mark, so a text, a call or an import
/// can never make a contact this purge may delete; and nothing else writes a mark.
#[test]
fn only_the_web_chat_marks_a_contact() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let mut files = Vec::new();
    sources(&app, &mut files);
    let with = |words: &str| -> Vec<&str> {
        let made = files.iter().filter(|(_, text)| {
            let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
            shipped.contains(words)
        });
        made.filter_map(|(path, _)| path.split("/app/").last())
            .collect()
    };
    assert_eq!(
        with("store_typed_contact(db, vault"),
        ["intake/src/web_chat/verification.rs"]
    );
    assert_eq!(
        with("INTO privacy.typed_contact"),
        ["privacy/src/typed_contact.rs"]
    );
    let mut named = with("store_typed_contact");
    named.sort_unstable();
    assert_eq!(
        named,
        [
            "intake/src/web_chat/verification.rs",
            "privacy/src/api.rs",
            "privacy/src/typed_contact.rs"
        ]
    );
}

/// A Verify stand-in whose check first runs the purge, as if the worker's run fell between the
/// page's look-up of the number and the open of the request. No network.
struct PurgingVerify<'a> {
    app: &'a PgPool,
    at: Timestamp,
}

impl CodeStep for PurgingVerify<'_> {
    async fn admit_send(
        &self,
        _: &mut PgConnection,
        _: Option<Uuid>,
        _: Timestamp,
    ) -> Result<bool, ChatError> {
        Ok(true)
    }
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        let gone = purge_typed_contacts(self.app, self.at, 50).await;
        assert_eq!(gone, Ok(0), "a purge while the code is sent");
        Ok(())
    }
    async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {
        let gone = purge_typed_contacts(self.app, self.at, 50).await;
        assert_eq!(gone, Ok(0), "a purge while the code is checked");
        Ok(code == RIGHT)
    }
}

/// A chat with page key `key` that says its job and has no number yet.
async fn chat(db: &mut PgConnection, key: &SecretString, at: Timestamp) {
    start_chat(db, key, None, at).await.expect("start");
    let msg = ChatIn {
        message_id: Uuid::new_v4(),
        words: "my sink leaks",
        received_at: at,
    };
    let secret = SecretString::from("test-only-id-secret-not-a-real-key");
    chat_message(db, &secret, key, &msg, ChatRules::default())
        .await
        .expect("message");
}

/// Makes every sign of use in the tables look three days old, all but the look-up's own mark.
async fn hide_the_chat(pool: &PgPool) {
    sqlx::query(
        "UPDATE intake.web_chat_session SET started_at = started_at - interval '3 days', \
         code_sent_at = code_sent_at - interval '3 days'",
    )
    .execute(pool)
    .await
    .expect("old chat");
}

/// L-1932 (PRIV-032, SEC-055): a purge that falls while the web chat sends the code, and again
/// while Verify checks it, leaves the contact alone though it was made 90 hours ago; the right code
/// opens the request on that same contact, and no later purge deletes it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_chat_that_verifies_at_the_same_moment_keeps_it(pool: PgPool) {
    let at = Timestamp::now();
    let id = typed(&pool, 1, at - HOUR * 90).await;
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("conn");
    let (key, secret) = (
        SecretString::from("fake-page-key"),
        SecretString::from("test-only-id-secret-not-a-real-key"),
    );
    chat(&mut db, &key, at).await;
    let verify = PurgingVerify { app: &app, at };
    let number = SecretString::from("928-555-0101");
    let sent = send_code(&mut db, (&vault(), &verify), &key, &number, at).await;
    assert!(matches!(sent, Ok(true)));
    hide_the_chat(&pool).await;
    age(&pool, id, at - HOUR * 90).await;
    let settings = ChatSettings {
        language: Language::En,
        settings: ChatRules::default(),
        ip: None,
    };
    let done = check_code(
        &mut db,
        (&secret, &vault(), &verify),
        &key,
        (&number, RIGHT),
        (settings, at),
    )
    .await
    .expect("check");
    assert!(matches!(done, Checked::Verified(..)));
    let hers =
        "SELECT count(*) FROM intake.homeowner h JOIN privacy.contact c ON c.id = h.contact_id";
    assert_eq!(count(&pool, hers).await, 1);
    let much_later = at + HOUR * 24 * 365;
    assert_eq!(purge_typed_contacts(&app, much_later, 50).await, Ok(0));
    assert_eq!(rows(&pool, id).await, [1, 1, 0]);
}

/// How a chat's code step ends without a request, though Verify answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// The new-request limit of the number is full (SEC-014).
    LimitFull,
    /// The words typed before the code state an age (INT-038).
    Age(&'static str),
    /// The code was wrong.
    WrongCode,
}

/// Types number `n` in a chat of its own at `at`, then a code, so that it comes to `ending`; returns
/// its contact.
async fn ends(pool: &PgPool, n: u8, ending: Ending, at: Timestamp) -> Uuid {
    let app = app_pool(pool).await;
    let mut db = app.acquire().await.expect("conn");
    let key = SecretString::from(format!("fake-page-key-{n}"));
    let secret = SecretString::from("test-only-id-secret-not-a-real-key");
    let number = SecretString::from(phone(n).e164().to_owned());
    let verify = PurgingVerify { app: &app, at };
    chat(&mut db, &key, at).await;
    let sent = send_code(&mut db, (&vault(), &verify), &key, &number, at).await;
    assert!(matches!(sent, Ok(true)));
    let found = find_by_phone(&mut db, &vault(), phone(n).e164()).await;
    let id = found.expect("look-up").expect("stored before its code");
    assert_eq!(rows(pool, id).await, [1, 1, 1], "only typed so far");
    let (code, said) = match ending {
        Ending::LimitFull => (RIGHT, "my sink leaks"),
        Ending::Age(words) => (RIGHT, words),
        Ending::WrongCode => ("135791", "my sink leaks"),
    };
    if ending == Ending::LimitFull {
        for _ in 0..5 {
            let hit = admit_new_request(&mut *db, (id, None), at).await;
            hit.expect("count");
        }
    }
    let settings = ChatSettings {
        language: Language::En,
        settings: ChatRules::default(),
        ip: None,
    };
    let parts = (&secret, &vault(), &verify);
    let typed = (&number, code, Some(&SecretString::from(said)));
    let done = check_code_replay(&mut db, parts, &key, typed, (settings, at)).await;
    let (done, _) = done.expect("check");
    assert!(
        match ending {
            Ending::LimitFull => done == Checked::Refused,
            Ending::Age(_) => matches!(done, Checked::Stopped(..)),
            Ending::WrongCode => done == Checked::Wrong,
        },
        "{ending:?}: {done:?}"
    );
    id
}

/// PRIV-032, SEC-014, INT-038: after a successful code, a full request limit or an age stop
/// leaves only the temporary contact. Its 48 hours restart even if the session is detached.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn unused_contact_expires_48_hours_after_verification(pool: PgPool) {
    // Set the check in the future so its synthetic clock is later than the real provider return.
    let at = Timestamp::now() + HOUR;
    let mut proven = Vec::new();
    for (n, ending) in (1..).zip([
        Ending::LimitFull,
        Ending::Age("I'm 15 and my sink leaks"),
        Ending::Age("I'm 11 and my sink leaks"),
    ]) {
        let id = ends(&pool, n, ending, at).await;
        age(&pool, id, at - HOUR * 90).await;
        proven.push((ending, id));
    }
    let wrong = ends(&pool, 9, Ending::WrongCode, at).await;
    age(&pool, wrong, at - HOUR * 90).await;
    let recorded = "SELECT (SELECT count(*) FROM intake.homeowner) \
         + (SELECT count(*) FROM intake.conversation) + (SELECT count(*) \
           FROM intake.web_chat_session WHERE verified_at IS NOT NULL OR code_used_at IS NOT NULL)";
    assert_eq!(
        count(&pool, recorded).await,
        0,
        "no request or linked proof"
    );
    let app = app_pool(&pool).await;
    let due = at + HOUR * 48;
    assert_eq!(purge_typed_contacts(&app, due - MINUTE, 1).await, Ok(1));
    assert_eq!(
        rows(&pool, wrong).await,
        [0, 0, 0],
        "wrong code did not restart the clock"
    );
    for (ending, id) in &proven {
        assert_eq!(rows(&pool, *id).await, [1, 1, 1], "{ending:?}");
    }
    assert_eq!(purge_typed_contacts(&app, due, 1).await, Ok(3));
    assert_eq!(purge_typed_contacts(&app, due, 1).await, Ok(0));
    for (ending, id) in proven {
        assert_eq!(rows(&pool, id).await, [0, 0, 0], "{ending:?}");
    }
}

/// PRIV-032: the supplied time precedes the remote check. A delayed response must receive
/// its own full 48 hours from success, even if the challenge started earlier.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn time_spent_checking_the_code_does_not_shorten_the_48_hours(pool: PgPool) {
    let before = Timestamp::now();
    let started = before - MINUTE;
    let id = ends(&pool, 4, Ending::LimitFull, started).await;
    let after = Timestamp::now();
    age(&pool, id, started - HOUR * 80).await;
    let app = app_pool(&pool).await;
    assert_eq!(
        purge_typed_contacts(&app, started + HOUR * 48, 1).await,
        Ok(0)
    );
    assert_eq!(
        purge_typed_contacts(&app, after + HOUR * 48, 1).await,
        Ok(1)
    );
}

/// PRIV-032: a second verification after listing restarts the clock. A late completion
/// for an older verification cannot move the clock back.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn latest_successful_check_is_rechecked_when_claiming(pool: PgPool) {
    let now = Timestamp::now();
    let app = app_pool(&pool).await;
    let mut db = app.acquire().await.expect("conn");
    let id = typed(&pool, 3, now - HOUR * 91).await;
    let first = now - HOUR * 48;
    verify_web_contact(&mut db, id, first).await.expect("first");
    let listed = typed_contacts_due(&mut db, (Uuid::nil(), now), 1)
        .await
        .expect("list");
    assert_eq!(listed, [id]);
    for verified in [now, first] {
        verify_web_contact(&mut db, id, verified)
            .await
            .expect("recheck");
    }
    let mut tx = app.begin().await.expect("transaction");
    assert!(
        claim_typed_contact(&mut tx, id, now)
            .await
            .expect("claim")
            .is_none()
    );
    tx.rollback().await.expect("rollback");
    let due = now + HOUR * 48;
    assert_eq!(purge_typed_contacts(&app, due - MINUTE, 1).await, Ok(0));
    assert_eq!(purge_typed_contacts(&app, due, 1).await, Ok(1));
    verify_web_contact(&mut db, id, due)
        .await
        .expect("late success");
    assert_eq!(rows(&pool, id).await, [0, 0, 0]);
}

/// PRIV-032: a number looked up after the purge listed its contact, and before the purge came to it,
/// is in use: the claim reads the time again. The purge is stopped in the delete of the contact
/// before it, both already listed.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_look_up_after_the_listing_keeps_it(pool: PgPool) {
    let at = Timestamp::now();
    let mut listed = Vec::new();
    for n in [1, 2] {
        listed.push((typed(&pool, n, at - HOUR * 90).await, phone(n)));
    }
    listed.sort_unstable_by_key(|(id, _)| *id);
    let [(first, _), (second, number)] = &listed[..] else {
        panic!("two contacts")
    };
    let app = app_pool(&pool).await;
    let mut held = pool.begin().await.expect("begin");
    sqlx::query("SELECT 1 FROM privacy.contact_index WHERE contact_id = $1 FOR UPDATE")
        .bind(first)
        .execute(&mut *held)
        .await
        .expect("hold the first delete");
    let purge = tokio::spawn({
        let app = app.clone();
        async move { purge_typed_contacts(&app, at, 50).await }
    });
    assert!(wait_for_lock_waiters(&pool, 1).await, "the delete waits");
    let mut db = app.acquire().await.expect("conn");
    let found = find_by_phone(&mut db, &vault(), number.e164()).await;
    assert_eq!(found, Ok(Some(*second)));
    held.commit().await.expect("release");
    assert_eq!(purge.await.expect("purge"), Ok(1));
    assert_eq!(rows(&pool, *first).await, [0, 0, 0]);
    assert_eq!(rows(&pool, *second).await, [1, 1, 1], "in use");
}

/// PRIV-032, CON-022: a message being queued for the contact, by someone who already had its ID and
/// so holds no mark, holds the message log: the purge leaves the contact, and the stored message then
/// keeps it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_message_being_queued_keeps_it(pool: PgPool) {
    let at = Timestamp::now() + HOUR * 72;
    let id = typed(&pool, 1, at - HOUR * 90).await;
    let app = app_pool(&pool).await;
    let mut tx = app.begin().await.expect("begin");
    let secret = SecretString::from("test-only-id-secret-not-a-real-key");
    let text = NewText {
        template_id: "first_quote",
        subject: &[Uuid::new_v4()],
        recipient: id,
        relation: Relation::OpenRequest,
        body: "A test quote",
    };
    let queued = enqueue(&mut tx, &secret, &text).await.expect("queued");
    assert!(queued.1);
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    assert_eq!(rows(&pool, id).await, [1, 1, 1], "asked again next time");
    tx.commit().await.expect("commit");
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    assert_eq!(rows(&pool, id).await, [1, 1, 0]);
}

/// PRIV-024, PRIV-003, PRIV-032: a contact deleted after a key rotation listed it is passed over, not
/// a failure: the next one still moves in the same batch and only that one's read is audited. A
/// contact that is there and does not open still stops the rotation.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_key_rotation_passes_over_a_deleted_contact(pool: PgPool) {
    let at = Timestamp::now();
    let mut ids = [typed(&pool, 1, at).await, typed(&pool, 2, at).await];
    ids.sort_unstable();
    let app = app_pool(&pool).await;
    let mut gone = pool.begin().await.expect("begin");
    sqlx::query("DELETE FROM privacy.contact WHERE id = $1")
        .bind(ids[0])
        .execute(&mut *gone)
        .await
        .expect("delete");
    let rotation = tokio::spawn({
        let app = app.clone();
        async move {
            let mut db = app.acquire().await.expect("conn");
            rotate_batch(&mut db, &vault_with(2), 1).await
        }
    });
    assert!(wait_for_lock_waiters(&pool, 1).await, "the rotation waits");
    gone.commit().await.expect("commit");
    assert_eq!(rotation.await.expect("rotation"), Ok(1));
    assert_eq!(rows(&pool, ids[1]).await, [1, 2, 1], "under both keys");
    let read: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT subject_id FROM ops.audit_log \
         WHERE action = 'vault_read.privacy.rotation'",
    )
    .fetch_all(&pool)
    .await
    .expect("audit");
    assert_eq!(read, [ids[1]]);
    sqlx::query("UPDATE privacy.contact SET phone = set_byte(phone, 30, get_byte(phone, 30) # 1)")
        .execute(&pool)
        .await
        .expect("tamper");
    let mut db = app.acquire().await.expect("conn");
    let broken = rotate_batch(&mut db, &vault_with(3), 1).await;
    assert_eq!(broken, Err(VaultError::Sealed));
}

/// PRIV-032: a transaction that has found the number but not yet stored what it found it for (a
/// text coming in) holds the mark, so a purge passes by; its record then keeps the contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_text_being_stored_keeps_it(pool: PgPool) {
    let at = Timestamp::now() + HOUR * 72;
    let id = typed(&pool, 1, at - HOUR * 90).await;
    let app = app_pool(&pool).await;
    let mut tx = app.begin().await.expect("begin");
    let found = find_by_phone(&mut tx, &vault(), phone(1).e164()).await;
    assert_eq!(found, Ok(Some(id)));
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    sqlx::query(
        "INSERT INTO messaging.inbox_contact (inbox_id, contact_id, received_at) \
         VALUES (gen_random_uuid(), $1, now())",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .expect("text");
    tx.commit().await.expect("commit");
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    assert_eq!(rows(&pool, id).await, [1, 1, 0]);
}

/// PRIV-032: a look-up that meets a delete already under way waits for it and then finds nothing,
/// never the ID of a contact that is gone; typed again, the number gets a contact of its own.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_look_up_during_the_delete_never_gets_the_deleted_contact(pool: PgPool) {
    let at = Timestamp::now() + HOUR * 72;
    let id = typed(&pool, 1, at - HOUR * 90).await;
    let app = app_pool(&pool).await;
    let mut held = pool.begin().await.expect("begin");
    sqlx::query("SELECT 1 FROM privacy.contact_index WHERE contact_id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *held)
        .await
        .expect("hold the digest row the delete takes last");
    let purge = tokio::spawn({
        let app = app.clone();
        async move { purge_typed_contacts(&app, at, 50).await }
    });
    assert!(wait_for_lock_waiters(&pool, 1).await, "the delete waits");
    let look = tokio::spawn({
        let app = app.clone();
        async move {
            let mut db = app.acquire().await.expect("conn");
            find_by_phone(&mut db, &vault(), phone(1).e164()).await
        }
    });
    assert!(wait_for_lock_waiters(&pool, 2).await, "the look-up waits");
    held.commit().await.expect("release");
    assert_eq!(purge.await.expect("purge"), Ok(1));
    assert_eq!(look.await.expect("look"), Ok(None));
    assert_eq!(rows(&pool, id).await, [0, 0, 0]);
    let again = typed(&pool, 1, at).await;
    assert_ne!(again, id);
}

/// Lists number `n` as opted out in `tx`, as Casey's page or a STOP text does.
async fn stop(tx: &mut PgConnection, vault: &Vault, n: u8) {
    let how = (RevokeChannel::Text, "word:stop");
    let (_, added) = suppress_logged(tx, vault, phone(n).e164(), how, Timestamp::now())
        .await
        .expect("stop");
    assert!(added);
}

/// CON-035, PRIV-024, PRIV-032: a STOP being written when the purge comes is neither missed nor
/// waited for: the contact stays, and stays once the STOP is stored. The number's listing under an
/// index key its contact has no digest of yet keeps it too, by the version they share.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_stop_being_written_keeps_it(pool: PgPool) {
    let at = Timestamp::now() + HOUR * 72;
    let id = typed(&pool, 1, at - HOUR * 90).await;
    let app = app_pool(&pool).await;
    let mut tx = app.begin().await.expect("begin");
    stop(&mut tx, &vault_with(2), 1).await;
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    assert_eq!(rows(&pool, id).await, [1, 1, 1], "asked again next time");
    tx.commit().await.expect("commit");
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(0));
    assert_eq!(rows(&pool, id).await, [1, 1, 0]);
    let listed = "SELECT count(*) FROM messaging.suppression";
    assert_eq!(count(&pool, listed).await, 2);
}

/// CON-013, CON-035, PRIV-032: a STOP after the delete still holds: the number typed again gets a
/// new contact, no code, and that contact is then kept by the opt-out.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_stop_after_the_delete_still_holds(pool: PgPool) {
    let at = Timestamp::now();
    typed(&pool, 1, at - HOUR * 90).await;
    let app = app_pool(&pool).await;
    assert_eq!(purge_typed_contacts(&app, at, 50).await, Ok(1));
    let mut db = app.acquire().await.expect("conn");
    let mut tx = app.begin().await.expect("begin");
    stop(&mut tx, &vault(), 1).await;
    tx.commit().await.expect("commit");
    let key = SecretString::from("fake-page-key");
    chat(&mut db, &key, at).await;
    let verify = PurgingVerify { app: &app, at };
    let number = SecretString::from(phone(1).e164().to_owned());
    let refused = send_code(&mut db, (&vault(), &verify), &key, &number, at).await;
    assert!(matches!(refused, Err(ChatError::OptedOut)));
    let later = at + HOUR * 24 * 30;
    assert_eq!(purge_typed_contacts(&app, later, 50).await, Ok(0));
    assert_eq!(
        count(&pool, "SELECT count(*) FROM privacy.contact").await,
        1
    );
}

/// PRIV-032: a batch of one reaches every contact, past ones that stay; one whose delete fails is
/// reported and kept, whole, and does not stop the others.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn one_that_fails_does_not_stop_the_others(pool: PgPool) {
    let at = Timestamp::now() + HOUR * 72;
    let mut ids = Vec::new();
    for n in 1..=5 {
        ids.push(typed(&pool, n, at - HOUR * 90).await);
    }
    ids.sort_unstable();
    for sql in [
        "CREATE FUNCTION public.refuse() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'fake fault'; END $$"
            .to_owned(),
        format!(
            "CREATE TRIGGER refuse BEFORE DELETE ON privacy.contact FOR EACH ROW \
             WHEN (OLD.id = '{}') EXECUTE FUNCTION public.refuse()",
            ids[1]
        ),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&pool)
            .await
            .expect("fault");
    }
    let app = app_pool(&pool).await;
    assert!(purge_typed_contacts(&app, at, 1).await.is_err());
    for (n, id) in ids.iter().enumerate() {
        let left = if n == 1 { [1, 1, 1] } else { [0, 0, 0] };
        assert_eq!(rows(&pool, *id).await, left, "{n}");
    }
}

/// Names of ID columns that hold other records' IDs in every table that has one today. Only the
/// name is matched, in any table: `id` is also `privacy.contact`'s own, and a new column that holds a
/// contact under one of these names is not noticed. Name such a column for what it holds.
#[rustfmt::skip]
const OTHER_IDS: [&str; 46] = [
    "id", "alert_id", "authorization_id", "body_ref", "business_id", "category_id", "cause_id",
    "change_for", "changed_by", "conversation_id", "entered_by", "event_id", "filed_by",
    "first_inbox_id", "first_message_id", "import_id", "inbox_id", "job", "job_id", "last_turn_id",
    "lease_owner", "ledger_entry_id", "line_id", "link_id", "linked_by", "mailbox_id", "member_id",
    "message_id", "new_pick_id", "number_set_by", "outbox_id", "owner_id", "person_id", "photo_id",
    "photo_ids", "pick_id", "press_id", "quote_id", "readback_line", "replaces", "replay_run_id",
    "request_id", "requested_by", "run_id", "session_id", "source_id",
];

/// ID columns whose name could mean a contact but that never keep one, and why.
#[rustfmt::skip]
const NOT_A_KEEPER: [(&str, &str); 22] = [
    ("ai.call_stat.subject_id", "a message or job"),
    ("ai.provider_terms.submission_id", "one provider terms form submission"),
    ("ai.provider_terms.submitted_by", "the owner who reviewed the provider terms"),
    ("ai.reading.subject_id", "a message"),
    ("businesses.team_member.step_up_session", "a business session"),
    ("intake.consent_record.homeowner_id", "a homeowner row, itself asked for"),
    ("intake.consent_record.web_chat_session", "a chat, itself asked for"),
    ("intake.conversation.homeowner_id", "a homeowner row, itself asked for"),
    ("intake.property.homeowner_id", "a homeowner row, itself asked for"),
    ("intake.terms_acceptance.homeowner_id", "a homeowner row, itself asked for"),
    ("messaging.mode_state.actor_id", "the owner"),
    ("ops.audit_log.actor_id", "the log keeps IDs only, and every contact has a row"),
    ("ops.audit_log.subject_id", "the log keeps IDs only, and every contact has a row"),
    ("ops.pause_switch.scope_id", "a business"),
    ("ops.status_banner.actor_id", "the owner"),
    ("ops.switch_history.actor_id", "the owner"),
    ("ops.switch_history.scope_id", "a business"),
    ("payments.expense.submission_id", "a form"),
    ("payments.reconcile_progress.step", "a run"),
    ("portals.security_event.actor_ref", "a refused sign-in proves nothing"),
    ("privacy.contact_index.contact_id", "the contact's own digests"),
    ("privacy.typed_contact.contact_id", "the mark itself"),
];

/// PRIV-032: every `uuid` column of the migrated database is asked for (it has a row in the tables
/// above), is named as one that never keeps a contact, or has a name in [`OTHER_IDS`]. A new column
/// of any other name fails until it is one of these.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_column_that_can_name_a_contact_is_asked(pool: PgPool) {
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT table_schema || '.' || table_name, column_name::text \
         FROM information_schema.columns JOIN information_schema.tables USING (table_schema, table_name) \
         WHERE table_type = 'BASE TABLE' AND udt_name IN ('uuid', '_uuid') \
         AND table_schema NOT IN ('pg_catalog', 'information_schema') ORDER BY 1, 2",
    )
    .fetch_all(&pool)
    .await
    .expect("columns");
    assert!(columns.len() > 200, "the whole database is read");
    let open: Vec<String> = columns
        .iter()
        .filter(|(_, column)| !OTHER_IDS.contains(&column.as_str()))
        .map(|(table, column)| format!("{table}.{column}"))
        .filter(|name| !NOT_A_KEEPER.iter().any(|(other, _)| other == name))
        .filter(|name| {
            let mut asked = RECORDS.iter().chain(&VAULT_RECORDS);
            !asked.any(|r| r.column == name)
        })
        .collect();
    assert_eq!(open, Vec::<String>::new(), "ask for each, or say why not");
}
