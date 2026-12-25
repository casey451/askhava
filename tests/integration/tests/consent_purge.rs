//! TD-CON-30 (CON-022, CON-036; D-079, D-2208, D-3155, D-3753, D-3967, D-4387, D-4418): the
//! five-year clock, the opt-out events' purge and the message-log deletes (T321), and the `intake`
//! purge, the daily sweep and its vault phone clear (T563), on fresh databases.
//!
//! Proves that `messaging.purge_expired_optout_events`, on the database clock with strict
//! comparisons, keeps a row and a last message seeded 1,826 days ago and removes a row whose last
//! message and own time are 1,827 days and one minute ago; that it leaves an opt-out event a
//! suppression row references and the number's newest one; that a temporary `suppression` or
//! `outbox` table in the session changes nothing; that the app role cannot call
//! `messaging.last_message_at` nor change or delete an opt-out event itself; that a message in
//! between restarts the clock, inbound through its `messaging.inbox_contact` row (written once by
//! `on_inbound_text`) and outbound through its outbox row; and that the message-log deletes
//! remove only that number's rows. Rows are seeded in the past, since the functions read the
//! database clock.
//!
//! T563's cases: `intake.purge_expired_consent` keeps 1,826 days, removes 1,827 days and a minute
//! and keeps a 6-year-old record of a number texted yesterday; through the sweep a number at 1,826
//! days keeps everything and one at 1,827 days not on suppression loses its rows and its vault
//! phone, with audit rows of IDs only; an opted-out number keeps its suppression row, the event it
//! points to and its phone, and is refused a text after the purge and after `rotate_batch`; a
//! message in between restarts the sweep's clock; the append-only tables refuse the app role's
//! UPDATE and DELETE; and D-4418's five cases (an opt-out before the step, the sweep across a
//! rotation, a v1-only contact kept then cleared, a held contact row, an opt-out after a clear).
//! Every ID, digest, SID and phone is fake.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_intake::api::{SweepStep, due_number, sweep_consent, sweep_number};
use laftly_integration::{is_permission_denied, set_app_role};
use laftly_messaging::api::{
    self as listing, InboundText, ProviderKeyword, Relation, RevokeChannel, SendWindow,
    delete_message_log, due_numbers, link_optout_events_batch, listing_key, on_inbound_text,
    optout_event_backlog, purge_optout_events, rekey_suppression_batch, retire_index_version,
    send_window, still_unlisted,
};
use laftly_privacy::api::{
    IndexPurpose, NewContact, PhoneClear, Vault, VaultError, clear_consent_phone, phone_digests,
    rotate_batch, settle_index_versions, store_contact,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection as _, PgConnection, PgPool};

/// 1,827 days and one minute: past the boundary, kept off it by the minute.
const PAST: &str = "1827 days 1 minute";
/// 1,826 days: inside the five years.
const INSIDE: &str = "1826 days";

fn digest(byte: u8) -> (u16, [u8; 32]) {
    (1, [byte; 32])
}

/// One outbox row to `contact`, sent `ago` before the database clock, with a delivery event and a
/// retry row tied to it; returns its ID.
async fn outbound(db: &mut PgConnection, contact: Uuid, ago: &str) -> Uuid {
    let sid = format!("SM{}", Uuid::new_v4().simple());
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO messaging.outbox (idempotency_key, template_id, recipient_id, recipient_kind, \
         subject_ids, status, provider_sid, created_at, sent_at) \
         VALUES (encode(sha256(gen_random_uuid()::text::bytea), 'hex'), 'fake.kind', $1, \
         'homeowner', '{}', 'sent', $2, now() - $3::interval, now() - $3::interval) RETURNING id",
    )
    .bind(contact)
    .bind(&sid)
    .bind(ago)
    .fetch_one(&mut *db)
    .await
    .expect("outbox row");
    sqlx::query(
        "INSERT INTO messaging.delivery_event (provider_sid, status, received_at) \
         VALUES ($1, 'delivered', now() - $2::interval)",
    )
    .bind(&sid)
    .bind(ago)
    .execute(&mut *db)
    .await
    .expect("delivery event");
    sqlx::query(
        "INSERT INTO messaging.text_retry (outbox_id, failures, first_failed_at) \
         VALUES ($1, 1, now() - $2::interval)",
    )
    .bind(id)
    .bind(ago)
    .execute(&mut *db)
    .await
    .expect("retry row");
    id
}

/// One inbound text from `contact`, received `ago`: its inbox row and its `inbox_contact` row.
async fn inbound(db: &mut PgConnection, contact: Uuid, ago: &str) -> Uuid {
    let sid = format!("SM{}", Uuid::new_v4().simple());
    sqlx::query_scalar(
        "WITH i AS (INSERT INTO messaging.inbox (message_sid, received_at) \
           VALUES ($1, now() - $3::interval) RETURNING id, received_at) \
         INSERT INTO messaging.inbox_contact (inbox_id, contact_id, received_at) \
         SELECT i.id, $2, i.received_at FROM i RETURNING inbox_id",
    )
    .bind(&sid)
    .bind(contact)
    .bind(ago)
    .fetch_one(db)
    .await
    .expect("inbound text")
}

/// One opt-out event under `digest`, effective `ago`.
async fn event(db: &mut PgConnection, (version, digest): (u16, [u8; 32]), ago: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO messaging.optout_event (action, channel, detected, index_version, digest, \
         effective_at) VALUES ('opt_out', 'text', 'word:stop', $1, $2, now() - $3::interval) \
         RETURNING id",
    )
    .bind(i16::try_from(version).expect("version"))
    .bind(digest.to_vec())
    .bind(ago)
    .fetch_one(db)
    .await
    .expect("opt-out event")
}

async fn suppress(db: &mut PgConnection, (version, digest): (u16, [u8; 32]), event: Uuid) {
    sqlx::query(
        "INSERT INTO messaging.suppression (index_version, digest, event_id, since) \
         VALUES ($1, $2, $3, now())",
    )
    .bind(i16::try_from(version).expect("version"))
    .bind(digest.to_vec())
    .bind(event)
    .execute(db)
    .await
    .expect("suppression row");
}

async fn events(db: &mut PgConnection) -> Vec<Uuid> {
    sqlx::query_scalar("SELECT id FROM messaging.optout_event ORDER BY id")
        .fetch_all(db)
        .await
        .expect("events")
}

async fn count(db: &mut PgConnection, sql: &'static str, contact: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(contact)
        .fetch_one(db)
        .await
        .expect("count")
}

fn sorted(mut ids: Vec<Uuid>) -> Vec<Uuid> {
    ids.sort();
    ids
}

/// TD-CON-30 (D-3753): a row and a last message 1,826 days old stay; a row whose last message and
/// own time are 1,827 days and one minute old goes, and only its ID comes back.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_the_purge_keeps_1826_days_and_removes_1827_days_and_a_minute(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (kept_number, gone_number) = (Uuid::new_v4(), Uuid::new_v4());
    outbound(&mut db, kept_number, INSIDE).await;
    let inside_old = event(&mut db, digest(0x11), PAST).await;
    let inside_newest = event(&mut db, digest(0x11), INSIDE).await;
    outbound(&mut db, gone_number, PAST).await;
    let gone = event(&mut db, digest(0x22), PAST).await;
    let young = event(&mut db, digest(0x22), INSIDE).await;
    let newest = event(&mut db, digest(0x22), "1 day").await;
    set_app_role(&mut db).await.expect("app role");
    let kept = purge_optout_events(&mut db, kept_number, &[digest(0x11)]).await;
    assert_eq!(
        kept,
        Ok(Vec::new()),
        "a number messaged 1,826 days ago keeps its events"
    );
    let purged = purge_optout_events(&mut db, gone_number, &[digest(0x22)]).await;
    assert_eq!(
        purged,
        Ok(vec![gone]),
        "only the event past 1,827 days goes"
    );
    let left = events(&mut db).await;
    assert_eq!(left, sorted(vec![inside_old, inside_newest, young, newest]));
    let edge = event_at_edge(&mut db).await;
    assert!(
        edge.is_empty(),
        "the row-age floor holds at 1,827 days and a minute: {edge:?}"
    );
}

/// A number whose last message and newest event are 1,827 days and one minute old: its one event
/// is its newest, so it stays; the row-age and newest-event floors together.
async fn event_at_edge(db: &mut PgConnection) -> Vec<Uuid> {
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("reset");
    let number = Uuid::new_v4();
    outbound(db, number, PAST).await;
    event(db, digest(0x33), PAST).await;
    set_app_role(db).await.expect("app role");
    purge_optout_events(db, number, &[digest(0x33)])
        .await
        .expect("purge")
}

/// TD-CON-30: the event a suppression row references and the number's newest one (under another
/// index version) stay; the app role may not delete or change an opt-out event itself.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_a_referenced_and_the_newest_event_stay(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let number = Uuid::new_v4();
    let (v1, v2) = (digest(0x44), (2, [0x45; 32]));
    outbound(&mut db, number, "2000 days").await;
    let referenced = event(&mut db, v1, "2003 days").await;
    suppress(&mut db, v1, referenced).await;
    let plain = event(&mut db, v1, "2002 days").await;
    let newest = event(&mut db, v2, "2001 days").await;
    set_app_role(&mut db).await.expect("app role");
    let purged = purge_optout_events(&mut db, number, &[v1, v2]).await;
    assert_eq!(purged, Ok(vec![plain]));
    assert_eq!(events(&mut db).await, sorted(vec![referenced, newest]));
    let delete = sqlx::query("DELETE FROM messaging.optout_event WHERE id = $1")
        .bind(referenced)
        .execute(&mut *db)
        .await;
    assert!(
        is_permission_denied(&delete),
        "the app role never deletes an event"
    );
    let update = sqlx::query("UPDATE messaging.optout_event SET detected = 'owner' WHERE id = $1")
        .bind(newest)
        .execute(&mut *db)
        .await;
    assert!(
        is_permission_denied(&update),
        "the app role never changes an event"
    );
}

/// TD-CON-30 (D-3753): temporary `suppression` and `outbox` tables in the session change nothing,
/// and the app role cannot call `messaging.last_message_at`.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_a_temporary_table_changes_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let number = Uuid::new_v4();
    outbound(&mut db, number, "2000 days").await;
    let referenced = event(&mut db, digest(0x55), "2004 days").await;
    suppress(&mut db, digest(0x55), referenced).await;
    let shadowed = event(&mut db, digest(0x55), "2003 days").await;
    let newest = event(&mut db, digest(0x55), "2002 days").await;
    set_app_role(&mut db).await.expect("app role");
    for sql in [
        "CREATE TEMP TABLE suppression (index_version smallint, digest bytea, event_id uuid, since timestamptz)",
        "CREATE TEMP TABLE outbox (recipient_id uuid, created_at timestamptz, sent_at timestamptz)",
    ] {
        sqlx::query(sql)
            .execute(&mut *db)
            .await
            .expect("temp table");
    }
    sqlx::query("INSERT INTO pg_temp.suppression (event_id) VALUES ($1)")
        .bind(shadowed)
        .execute(&mut *db)
        .await
        .expect("temp suppression");
    sqlx::query("INSERT INTO pg_temp.outbox VALUES ($1, now(), now())")
        .bind(number)
        .execute(&mut *db)
        .await
        .expect("temp outbox");
    let purged = purge_optout_events(&mut db, number, &[digest(0x55)]).await;
    assert_eq!(purged, Ok(vec![shadowed]), "the real tables decide");
    assert_eq!(events(&mut db).await, sorted(vec![referenced, newest]));
    let clock =
        sqlx::query_scalar::<_, Option<String>>("SELECT messaging.last_message_at($1)::text")
            .bind(number)
            .fetch_one(&mut *db)
            .await;
    assert!(
        is_permission_denied(&clock),
        "only the definer functions read the clock"
    );
}

/// TD-CON-30 (D-3155): a message in between restarts the clock, an inbound one through its
/// `inbox_contact` row and an outbound one through its outbox row; nothing of either number goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_a_message_in_between_restarts_the_clock(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (texted_us, texted_her) = (Uuid::new_v4(), Uuid::new_v4());
    outbound(&mut db, texted_us, "2000 days").await;
    inbound(&mut db, texted_us, "10 days").await;
    inbound(&mut db, texted_her, "2000 days").await;
    outbound(&mut db, texted_her, "10 days").await;
    event(&mut db, digest(0x66), "2002 days").await;
    event(&mut db, digest(0x66), "2001 days").await;
    event(&mut db, digest(0x67), "2002 days").await;
    event(&mut db, digest(0x67), "2001 days").await;
    set_app_role(&mut db).await.expect("app role");
    assert_eq!(due_numbers(&mut db, 100).await, Ok(Vec::new()));
    for (number, byte) in [(texted_us, 0x66), (texted_her, 0x67)] {
        let purged = purge_optout_events(&mut db, number, &[digest(byte)]).await;
        assert_eq!(purged, Ok(Vec::new()));
        let log = delete_message_log(&mut db, number)
            .await
            .expect("log delete");
        assert!(log.outbox.is_empty() && log.inbox.is_empty(), "{log:?}");
    }
    assert_eq!(events(&mut db).await.len(), 4);
}

/// TD-CON-30 (CON-022): the due numbers are those past 1,827 days, and the message-log deletes
/// remove only that number's outbox, retry, delivery, inbox and `inbox_contact` rows.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_the_message_log_deletes_remove_only_that_numbers_rows(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (gone, other, inside) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let sent = outbound(&mut db, gone, PAST).await;
    let received = inbound(&mut db, gone, "1900 days").await;
    outbound(&mut db, other, "2000 days").await;
    inbound(&mut db, other, "2000 days").await;
    outbound(&mut db, inside, INSIDE).await;
    set_app_role(&mut db).await.expect("app role");
    let due = sorted(vec![gone, other]);
    assert_eq!(due_numbers(&mut db, 100).await, Ok(due));
    let log = delete_message_log(&mut db, gone).await.expect("log delete");
    assert_eq!((log.outbox, log.inbox), (vec![sent], vec![received]));
    let not_due = delete_message_log(&mut db, inside).await.expect("not due");
    assert!(not_due.outbox.is_empty() && not_due.inbox.is_empty());
    for (number, rows) in [(gone, 0), (other, 1), (inside, 1)] {
        let outbox = "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1";
        assert_eq!(count(&mut db, outbox, number).await, rows);
        let delivery = "SELECT count(*) FROM messaging.delivery_event e JOIN messaging.outbox o \
                        ON o.provider_sid = e.provider_sid WHERE o.recipient_id = $1";
        assert_eq!(count(&mut db, delivery, number).await, rows);
    }
    let left = "SELECT (SELECT count(*) FROM messaging.inbox_contact WHERE contact_id = $1) \
                + (SELECT count(*) FROM messaging.inbox) + (SELECT count(*) FROM messaging.text_retry) \
                + (SELECT count(*) FROM messaging.delivery_event)";
    assert_eq!(
        count(&mut db, left, other).await,
        1 + 1 + 2 + 2,
        "the other numbers' rows stay"
    );
    assert_eq!(due_numbers(&mut db, 100).await, Ok(vec![other]));
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x32), &key(0x21), &url).expect("vault")
}

/// TD-CON-30 (D-3155): `on_inbound_text` records the sender's contact for each inbound text once,
/// so a resent delivery adds nothing, and that row is the clock's inbound half.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_an_inbound_text_records_its_contact_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let her = Uuid::new_v4();
    let inbox_id = Uuid::new_v4();
    let at: Timestamp = "2026-03-02T17:00:00Z".parse().expect("time");
    let msg = InboundText {
        inbox_id,
        contact: her,
        relation: Relation::OpenRequest,
        phone: "+19285550132",
        text: "thanks, see you then",
        provider: ProviderKeyword::None,
        emergency: false,
    };
    let secret = SecretString::from("fake-id-secret-for-tests".to_owned());
    for _ in 0..2 {
        on_inbound_text(&mut db, (&secret, &vault()), &msg, at)
            .await
            .expect("inbound");
    }
    let rows: Vec<(Uuid, Uuid, bool)> = sqlx::query_as(
        "SELECT inbox_id, contact_id, received_at = $1::timestamptz FROM messaging.inbox_contact",
    )
    .bind(at.to_string())
    .fetch_all(&mut *db)
    .await
    .expect("rows");
    assert_eq!(rows, vec![(inbox_id, her, true)]);
}

/// A `<version>:<base64>` key entry of 32 copies of `byte`: `tests/integration/tests/vault.rs`'s
/// `key(version, byte)` helper (TD-PRIV-09; each test file is its own crate).
fn key(version: u16, byte: u8) -> String {
    format!("{version}:{}", STANDARD.encode([byte; 32]))
}

fn vault_of(seal: &str, index: &str) -> Vault {
    let secret = |s: &str| SecretString::from(s.to_owned());
    let url = "postgres://laftly_app@db.invalid:5432/laftly";
    Vault::new(&secret(seal), &secret(index), &secret(url)).expect("vault keys")
}

/// Seal and index keys at v1 only.
fn v1() -> Vault {
    vault_of(&key(1, 0x11), &key(1, 0x21))
}

/// Seal v2 active beside v1, index keys v1 and v2 (`the_rotation_drill_moves_every_row_to_v2`).
fn both() -> Vault {
    vault_of(
        &format!("{},{}", key(2, 0x12), key(1, 0x11)),
        &format!("{},{}", key(1, 0x21), key(2, 0x22)),
    )
}

fn now() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("instant")
}

/// A vault contact with fake phone `phone`, indexed under `vault`'s versions.
async fn person(db: &mut PgConnection, vault: &Vault, phone: &str) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..NewContact::default()
    };
    store_contact(db, vault, &new).await.expect("store")
}

/// A homeowner for `contact` with one SMS consent record given `ago`; returns the record's ID.
async fn consent(db: &mut PgConnection, contact: Uuid, ago: &str) -> Uuid {
    sqlx::query_scalar(
        "WITH h AS (INSERT INTO intake.homeowner (contact_id, created_at) \
           VALUES ($1, now() - $2::interval) RETURNING id), \
         c AS (INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
           consent_template, consent_sent_at, opened_at) SELECT h.id, 'en', gen_random_uuid(), \
           'consent_en', now() - $2::interval, now() - $2::interval FROM h RETURNING id, homeowner_id) \
         INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, inbox_id, \
           consent_version, consented_at) SELECT c.homeowner_id, c.id, 'sms', gen_random_uuid(), \
           'con_031.v1', now() - $2::interval FROM c RETURNING id",
    )
    .bind(contact)
    .bind(ago)
    .fetch_one(db)
    .await
    .expect("consent record")
}

/// `contact`'s CON-022 rows: consent records, outbox rows and inbound contact rows.
async fn rows_of(db: &mut PgConnection, contact: Uuid) -> i64 {
    count(
        db,
        "SELECT (SELECT count(*) FROM intake.consent_record r JOIN intake.homeowner h \
           ON h.id = r.homeowner_id WHERE h.contact_id = $1) \
         + (SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1) \
         + (SELECT count(*) FROM messaging.inbox_contact WHERE contact_id = $1)",
        contact,
    )
    .await
}

/// A consent record, an outbound and an inbound text for `contact`, all `ago`; returns their IDs.
async fn seed(db: &mut PgConnection, contact: Uuid, ago: &str) -> [Uuid; 3] {
    let record = consent(db, contact, ago).await;
    [
        record,
        outbound(db, contact, ago).await,
        inbound(db, contact, ago).await,
    ]
}

async fn has_phone(db: &mut PgConnection, contact: Uuid) -> bool {
    count(
        db,
        "SELECT count(*) FROM privacy.contact WHERE id = $1 AND phone IS NOT NULL",
        contact,
    )
    .await
        == 1
}

/// The sweep's step for `contact` with its key built under `vault` now.
async fn step(db: &mut PgConnection, vault: &Vault, contact: Uuid) -> SweepStep {
    let due = due_number(db, Some(vault), contact).await.expect("due");
    sweep_number(db, &due).await.expect("step")
}

async fn list(db: &mut PgConnection, vault: &Vault, phone: &str) -> bool {
    listing::suppress(db, vault, phone, (RevokeChannel::Portal, "portal"), now())
        .await
        .expect("suppress")
}

/// Whether a text to `contact` is refused because her number is listed.
async fn refused(db: &mut PgConnection, vault: &Vault, contact: Uuid) -> bool {
    send_window(db, vault, contact, now()).await == Ok(SendWindow::OptedOut)
}

/// The suppression rows held under `phone`'s digests.
async fn listed(db: &mut PgConnection, vault: &Vault, phone: &str) -> i64 {
    let digests: Vec<Vec<u8>> = vault
        .blind_index(IndexPurpose::HomeownerPhone, phone)
        .into_iter()
        .map(|(_, d)| d.to_vec())
        .collect();
    sqlx::query_scalar("SELECT count(*) FROM messaging.suppression WHERE digest = ANY ($1)")
        .bind(digests)
        .fetch_one(db)
        .await
        .expect("listed")
}

/// TD-CON-30 (T563, D-3753): `intake.purge_expired_consent` with the database clock keeps a record
/// and a last message 1,826 days old, removes one whose last message and own time are 1,827 days and
/// a minute old, and keeps a 6-year-old record of a number last messaged yesterday.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_the_intake_purge_reads_the_last_message(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let [inside, past, recent] = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    consent(&mut db, inside, INSIDE).await;
    outbound(&mut db, inside, INSIDE).await;
    let gone = consent(&mut db, past, PAST).await;
    outbound(&mut db, past, PAST).await;
    consent(&mut db, recent, "2191 days").await;
    inbound(&mut db, recent, "1 day").await;
    set_app_role(&mut db).await.expect("app role");
    for (contact, want) in [(inside, vec![]), (past, vec![gone]), (recent, vec![])] {
        let ids: Vec<Uuid> = sqlx::query_scalar("SELECT intake.purge_expired_consent($1)")
            .bind(contact)
            .fetch_all(&mut *db)
            .await
            .expect("purge");
        assert_eq!(ids, want);
    }
    assert_eq!(
        rows_of(&mut db, inside).await + rows_of(&mut db, recent).await,
        2 + 2
    );
}

/// TD-CON-30 (T563): through the sweep, a number last messaged 1,826 days ago keeps everything;
/// at 1,827 days a number not on suppression loses its CON-022 rows and its vault phone, with audit
/// rows of IDs only.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_the_sweep_keeps_1826_days_and_clears_1827(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let kept = person(&mut db, &vault, "+19285550141").await;
    let due = person(&mut db, &vault, "+19285550142").await;
    let kept_event = event(
        &mut db,
        vault.blind_index(IndexPurpose::HomeownerPhone, "+19285550141")[0],
        INSIDE,
    )
    .await;
    seed(&mut db, kept, INSIDE).await;
    let gone = seed(&mut db, due, PAST).await;
    set_app_role(&mut db).await.expect("app role");
    assert_eq!(step(&mut db, &vault, kept).await, SweepStep::Kept);
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(1));
    assert_eq!(
        (rows_of(&mut db, kept).await, has_phone(&mut db, kept).await),
        (3, true)
    );
    assert_eq!(events(&mut db).await, vec![kept_event]);
    assert_eq!(
        (rows_of(&mut db, due).await, has_phone(&mut db, due).await),
        (0, false)
    );
    let audit: Vec<(String, String, Uuid, Option<String>)> = sqlx::query_as(
        "SELECT action, subject_kind, subject_id, field FROM ops.audit_log \
         WHERE action IN ('consent_purged', 'consent_phone_cleared') ORDER BY id",
    )
    .fetch_all(&mut *db)
    .await
    .expect("audit");
    let purged = |kind: &str, id: Uuid| ("consent_purged".into(), kind.into(), id, None);
    assert_eq!(
        audit,
        vec![
            purged("intake.consent_record", gone[0]),
            purged("messaging.outbox", gone[1]),
            purged("messaging.inbox", gone[2]),
            (
                "consent_phone_cleared".into(),
                "privacy.contact".into(),
                due,
                Some("phone".into())
            ),
        ]
    );
}

/// TD-CON-30 (T563, D-079): an opted-out number keeps its suppression row, the opt-out event it
/// points to and its locked phone, loses its other rows, and is still refused a text after the
/// purge and after an index-key rotation; a message in between restarts the sweep's clock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_an_opted_out_number_keeps_its_phone_through_rotation(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let old = v1();
    let her = person(&mut db, &old, "+19285550143").await;
    let late = person(&mut db, &old, "+19285550144").await;
    seed(&mut db, her, PAST).await;
    seed(&mut db, late, PAST).await;
    outbound(&mut db, late, "10 days").await;
    set_app_role(&mut db).await.expect("app role");
    let long_ago = Timestamp::now() - SignedDuration::from_hours(24 * 1828);
    let portal = (RevokeChannel::Portal, "portal");
    let opted_out = listing::suppress(&mut db, &old, "+19285550143", portal, long_ago).await;
    assert_eq!(opted_out, Ok(true));
    let pointed: Uuid = sqlx::query_scalar("SELECT event_id FROM messaging.suppression")
        .fetch_one(&mut *db)
        .await
        .expect("listing");
    assert_eq!(step(&mut db, &old, her).await, SweepStep::Kept);
    assert_eq!(step(&mut db, &old, late).await, SweepStep::Kept);
    assert_eq!(
        (rows_of(&mut db, her).await, has_phone(&mut db, her).await),
        (0, true)
    );
    assert_eq!(
        (rows_of(&mut db, late).await, has_phone(&mut db, late).await),
        (4, true)
    );
    assert_eq!(events(&mut db).await, vec![pointed]);
    assert!(refused(&mut db, &old, her).await, "refused after the purge");
    let new = both();
    while rotate_batch(&mut db, &new, 10).await.expect("rotate") > 0 {}
    assert!(
        refused(&mut db, &new, her).await,
        "refused after the rotation"
    );
    assert_eq!(step(&mut db, &new, her).await, SweepStep::Kept);
    assert!(has_phone(&mut db, her).await);
}

/// TD-CON-30 (T563, D-3753): the app role still cannot UPDATE or DELETE a consent record or an
/// opt-out event, a referenced one included.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_the_append_only_tables_stay_append_only(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let her = Uuid::new_v4();
    consent(&mut db, her, PAST).await;
    let id = event(&mut db, digest(0x51), PAST).await;
    suppress(&mut db, digest(0x51), id).await;
    set_app_role(&mut db).await.expect("app role");
    for sql in [
        "UPDATE intake.consent_record SET consented_at = now()",
        "DELETE FROM intake.consent_record",
        "UPDATE messaging.optout_event SET effective_at = now()",
        "DELETE FROM messaging.optout_event",
    ] {
        let outcome = sqlx::query(sql).execute(&mut *db).await;
        assert!(is_permission_denied(&outcome), "{sql} refused");
    }
}

/// TD-CON-30 (T563, D-4418): with the listing key built, a `suppress` committed before the
/// number's transaction keeps its phone and suppression row; a `suppress` after the sweep cleared
/// a phone lists the number, which is then refused a text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_an_opt_out_before_the_step_keeps_the_phone(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let her = person(&mut db, &vault, "+19285550145").await;
    let cleared = person(&mut db, &vault, "+19285550146").await;
    seed(&mut db, her, PAST).await;
    seed(&mut db, cleared, PAST).await;
    set_app_role(&mut db).await.expect("app role");
    let due = due_number(&mut db, Some(&vault), her).await.expect("due");
    assert!(list(&mut db, &vault, "+19285550145").await);
    assert_eq!(sweep_number(&mut db, &due).await, Ok(SweepStep::Kept));
    assert!(has_phone(&mut db, her).await);
    assert_eq!(listed(&mut db, &vault, "+19285550145").await, 1);
    assert_eq!(step(&mut db, &vault, cleared).await, SweepStep::Cleared);
    assert!(list(&mut db, &vault, "+19285550146").await, "newly listed");
    assert_eq!(listed(&mut db, &vault, "+19285550146").await, 1);
    let key = listing_key(
        &vault,
        &vault.blind_index(IndexPurpose::HomeownerPhone, "+19285550146"),
    )
    .expect("key");
    let mut tx = db.begin().await.expect("begin");
    assert_eq!(
        still_unlisted(&mut tx, &key).await,
        Ok(false),
        "refused a text"
    );
    tx.rollback().await.expect("rollback");
    assert!(
        send_window(&mut db, &vault, cleared, now()).await.is_err(),
        "no phone to text"
    );
}

/// TD-CON-30 (T563, D-4418): with v1 and v2 configured after `rotate_batch`, a due number not on
/// suppression loses its phone and rows and one listed while only v1 existed keeps its phone; a
/// contact holding only its v1 digest keeps its phone that run and loses it once rotated.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_the_sweep_across_an_index_key_rotation(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (old, new) = (v1(), both());
    let free = person(&mut db, &old, "+19285550147").await;
    let listed_v1 = person(&mut db, &old, "+19285550148").await;
    let waiting = person(&mut db, &old, "+19285550149").await;
    for contact in [free, listed_v1, waiting] {
        seed(&mut db, contact, PAST).await;
    }
    set_app_role(&mut db).await.expect("app role");
    assert!(list(&mut db, &old, "+19285550148").await);
    assert_eq!(step(&mut db, &new, waiting).await, SweepStep::Kept);
    assert_eq!(
        (
            rows_of(&mut db, waiting).await,
            has_phone(&mut db, waiting).await
        ),
        (0, true)
    );
    while rotate_batch(&mut db, &new, 10).await.expect("rotate") > 0 {}
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(2));
    assert!(!has_phone(&mut db, free).await && !has_phone(&mut db, waiting).await);
    assert_eq!(
        (
            rows_of(&mut db, free).await,
            has_phone(&mut db, listed_v1).await
        ),
        (0, true)
    );
    assert!(refused(&mut db, &new, listed_v1).await);
}

/// TD-CON-30 (T563, D-4387): a rotation that commits between `due_number` and the step changes
/// the contact's digests, so the step keeps its phone and deletes its rows; the contact waits in
/// `intake.consent_phone_wait` and the next run clears the phone (D-079, CON-022).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_digests_changed_under_the_step_wait_for_the_next_run(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (old, new) = (v1(), both());
    let her = person(&mut db, &old, "+19285550151").await;
    seed(&mut db, her, PAST).await;
    set_app_role(&mut db).await.expect("app role");
    let due = due_number(&mut db, Some(&old), her).await.expect("due");
    while rotate_batch(&mut db, &new, 10).await.expect("rotate") > 0 {}
    assert_eq!(sweep_number(&mut db, &due).await, Ok(SweepStep::Kept));
    assert_eq!(
        (rows_of(&mut db, her).await, has_phone(&mut db, her).await),
        (0, true)
    );
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(1));
    assert!(!has_phone(&mut db, her).await);
}

/// TD-CON-30 (T563, D-4418): while another transaction holds the number's `privacy.contact` row,
/// its sweep step returns without waiting and clears and deletes nothing; a later run clears it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_a_held_contact_row_is_left_for_the_next_run(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let her = person(&mut db, &vault, "+19285550150").await;
    seed(&mut db, her, PAST).await;
    set_app_role(&mut db).await.expect("app role");
    let mut holder = pool.acquire().await.expect("holder");
    let mut held = holder.begin().await.expect("begin");
    sqlx::query("SELECT 1 FROM privacy.contact WHERE id = $1 FOR UPDATE")
        .bind(her)
        .execute(&mut *held)
        .await
        .expect("hold the row");
    let waited = tokio::time::timeout(Duration::from_secs(10), step(&mut db, &vault, her)).await;
    assert_eq!(waited.expect("returned without waiting"), SweepStep::Busy);
    assert_eq!(
        (rows_of(&mut db, her).await, has_phone(&mut db, her).await),
        (3, true)
    );
    held.commit().await.expect("release");
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(1));
    assert_eq!(
        (rows_of(&mut db, her).await, has_phone(&mut db, her).await),
        (0, false)
    );
}

/// TD-CON-30 (T563, D-4418): `clear_consent_phone` keeps the phone of an unknown contact, of a
/// check against no digests and of a contact whose phone is already gone, clears once, and answers
/// `VaultError::Database` for a failure other than a held row (an aborted transaction).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_con_30_the_phone_clear_keeps_what_it_cannot_prove(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let her = person(&mut db, &vault, "+19285550152").await;
    let checked = vault.blind_index(IndexPurpose::HomeownerPhone, "+19285550152");
    set_app_role(&mut db).await.expect("app role");
    let mut tx = db.begin().await.expect("begin");
    let unknown = Uuid::from_u128(0x5563);
    assert_eq!(
        clear_consent_phone(&mut tx, unknown, &checked).await,
        Ok(PhoneClear::Kept)
    );
    assert_eq!(
        clear_consent_phone(&mut tx, her, &[]).await,
        Ok(PhoneClear::Kept)
    );
    assert_eq!(
        clear_consent_phone(&mut tx, her, &checked).await,
        Ok(PhoneClear::Cleared)
    );
    assert_eq!(
        clear_consent_phone(&mut tx, her, &checked).await,
        Ok(PhoneClear::Kept)
    );
    assert!(sqlx::query("SELECT 1 / 0").execute(&mut *tx).await.is_err());
    assert_eq!(
        clear_consent_phone(&mut tx, her, &checked).await,
        Err(VaultError::Database)
    );
    tx.rollback().await.expect("rollback");
    assert!(has_phone(&mut db, her).await);
}

/// L-0942: exercise the actual writers, not fixture inserts which omit the writer lock.
async fn new_activity(db: &mut PgConnection, contact: Uuid, incoming: bool) {
    let secret = SecretString::from("fake-id-secret-for-tests".to_owned());
    if incoming {
        let msg = InboundText {
            inbox_id: Uuid::new_v4(),
            contact,
            relation: Relation::OpenRequest,
            phone: "+19285550132",
            text: "thanks, see you then",
            provider: ProviderKeyword::None,
            emergency: false,
        };
        on_inbound_text(db, (&secret, &vault()), &msg, Timestamp::now())
            .await
            .expect("incoming");
    } else {
        let text = listing::NewText {
            template_id: "first_quote",
            subject: &[Uuid::new_v4()],
            recipient: contact,
            relation: Relation::OpenRequest,
            body: "A test quote",
        };
        assert!(
            listing::enqueue(db, &secret, &text)
                .await
                .expect("queued")
                .1
        );
    }
}

/// CON-022: no listing key is available. A concurrent writer protects all older
/// history, both while its insert is uncommitted and after the latest time advances.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn activity_first_keeps_the_whole_log(pool: PgPool) {
    let mut db = pool.acquire().await.expect("sweep");
    for incoming in [true, false] {
        let contact = Uuid::new_v4();
        seed(&mut db, contact, PAST).await;
        let due = due_number(&mut db, None, contact).await.expect("due");
        let mut writer = pool.begin().await.expect("writer");
        new_activity(&mut writer, contact, incoming).await;
        assert_eq!(sweep_number(&mut db, &due).await, Ok(SweepStep::Busy));
        let log = delete_message_log(&mut db, contact).await.expect("busy");
        assert!(log.outbox.is_empty() && log.inbox.is_empty());
        writer.commit().await.expect("commit");
        assert_eq!(sweep_number(&mut db, &due).await, Ok(SweepStep::Kept));
        assert_eq!(rows_of(&mut db, contact).await, 4);
    }
    let audits: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE action='consent_purged'")
            .fetch_one(&mut *db)
            .await
            .expect("audit");
    assert_eq!(audits, 0);
}

/// Wait for the actual lock conflict, then release the sweep's outer transaction.
async fn release_after_writer_waits(mut sweep: sqlx::Transaction<'_, sqlx::Postgres>, writer: i32) {
    for _ in 0..200 {
        let waits: bool = sqlx::query_scalar("SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))")
            .bind(writer)
            .fetch_one(&mut *sweep)
            .await
            .expect("blockers");
        if waits {
            sweep.commit().await.expect("sweep commit");
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("message writer did not wait for purge");
}

/// CON-022: if the sweep wins, both writers wait through its commit and only
/// the rows removed by that sweep appear in the audit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn purge_first_audits_only_old_history(pool: PgPool) {
    let mut db = pool.acquire().await.expect("writer");
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *db)
        .await
        .expect("pid");
    let mut gone = Vec::new();
    for incoming in [true, false] {
        let contact = Uuid::new_v4();
        gone.extend(seed(&mut db, contact, PAST).await);
        let due = due_number(&mut db, None, contact).await.expect("due");
        let mut sweep = pool.begin().await.expect("sweep");
        assert_eq!(sweep_number(&mut sweep, &due).await, Ok(SweepStep::Kept));
        tokio::join!(
            new_activity(&mut db, contact, incoming),
            release_after_writer_waits(sweep, pid)
        );
        assert_eq!(rows_of(&mut db, contact).await, 1);
    }
    let ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT subject_id FROM ops.audit_log WHERE action='consent_purged'")
            .fetch_all(&mut *db)
            .await
            .expect("audit");
    assert_eq!(sorted(ids), sorted(gone));
}

/// An existing outbox row can advance the retention clock without a new insert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pending_sent_time_change_defers_the_whole_purge(pool: PgPool) {
    let mut db = pool.acquire().await.expect("sweep");
    let contact = Uuid::new_v4();
    let [_, outbox, _] = seed(&mut db, contact, PAST).await;
    let due = due_number(&mut db, None, contact).await.expect("due");
    let mut writer = pool.begin().await.expect("writer");
    sqlx::query("UPDATE messaging.outbox SET sent_at = now() WHERE id = $1")
        .bind(outbox)
        .execute(&mut *writer)
        .await
        .expect("sent time");
    assert_eq!(sweep_number(&mut db, &due).await, Ok(SweepStep::Busy));
    writer.commit().await.expect("commit");
    assert_eq!(sweep_number(&mut db, &due).await, Ok(SweepStep::Kept));
    assert_eq!(rows_of(&mut db, contact).await, 3);
}

/// L-0794: the first contact's final log audit fails after its deletes. The second has only an
/// outgoing text and can complete. The worker can retry repeatedly, then recover the first.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_number_rolls_back_without_blocking_the_next(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let a = person(&mut db, &vault, "+19285550141").await;
    let b = person(&mut db, &vault, "+19285550142").await;
    let (first, next) = (a.min(b), a.max(b));
    let [record, _, _] = seed(&mut db, first, PAST).await;
    let sent = outbound(&mut db, next, PAST).await;
    sqlx::query(
        "ALTER TABLE ops.audit_log ADD CONSTRAINT refuse_inbox_audit
         CHECK (action <> 'consent_purged' OR subject_kind <> 'messaging.inbox') NOT VALID",
    )
    .execute(&mut *db)
    .await
    .expect("fail inbox audit");
    set_app_role(&mut db).await.expect("app role");
    let audits =
        "SELECT count(*) FROM ops.audit_log WHERE action = 'consent_purged' AND subject_id = $1";
    for _ in 0..2 {
        assert_eq!(
            sweep_consent(&mut db, Some(&vault)).await,
            Err(laftly_intake::api::IntakeError::Audit)
        );
        assert_eq!(rows_of(&mut db, first).await, 3);
        assert!(has_phone(&mut db, first).await);
        assert_eq!(count(&mut db, audits, record).await, 0);
        assert_eq!(rows_of(&mut db, next).await, 0);
        assert!(!has_phone(&mut db, next).await);
        assert_eq!(count(&mut db, audits, sent).await, 1);
    }
    sqlx::query("ALTER TABLE ops.audit_log DROP CONSTRAINT refuse_inbox_audit")
        .execute(&pool)
        .await
        .expect("restore audit writes");
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(1));
    assert_eq!(rows_of(&mut db, first).await, 0);
    assert!(!has_phone(&mut db, first).await);
    assert_eq!(count(&mut db, audits, record).await, 1);
    assert_eq!(count(&mut db, audits, sent).await, 1);
}

/// L-2214, CON-022: a late first contact link does not extend the five-year
/// clock. A retry after the underlying receipt is purged cannot rebuild it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn delayed_contact_expires_from_receipt_and_stays_purged(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let contact = Uuid::new_v4();
    let old = consent(&mut db, contact, PAST).await;
    let inbox_id = sqlx::query_scalar(
        "INSERT INTO messaging.inbox (message_sid, received_at)
         VALUES ($1, now() - $2::interval) RETURNING id",
    )
    .bind(format!("SM{}", Uuid::new_v4().simple()))
    .bind(PAST)
    .fetch_one(&mut *db)
    .await
    .expect("original receipt");
    let msg = InboundText {
        inbox_id,
        contact,
        relation: Relation::OpenRequest,
        phone: "+19285550132",
        text: "thanks",
        provider: ProviderKeyword::None,
        emergency: false,
    };
    let secret = SecretString::from("fake-id-secret-for-tests");
    let vault = vault();
    let keys = (&secret, &vault);
    set_app_role(&mut db).await.expect("app role");
    listing::on_received_text(&mut db, keys, &msg, Timestamp::now())
        .await
        .expect("delayed receipt");
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT intake.purge_expired_consent($1)")
        .bind(contact)
        .fetch_all(&mut *db)
        .await
        .expect("expired consent");
    assert_eq!(ids, [old]);
    let removed = delete_message_log(&mut db, contact).await.expect("log");
    assert_eq!(removed.inbox, [inbox_id]);
    listing::on_received_text(&mut db, keys, &msg, Timestamp::now())
        .await
        .expect("stale retry");
    assert_eq!(rows_of(&mut db, contact).await, 0);
}

/// `contact`'s homeowner-phone digest under v1 for fake phone `phone`.
fn phone_digest(vault: &Vault, phone: &str) -> (u16, [u8; 32]) {
    vault.blind_index(IndexPurpose::HomeownerPhone, phone)[0]
}

/// One more consent record for `contact`'s homeowner, on her one conversation, `ago`.
async fn consent_again(db: &mut PgConnection, contact: Uuid, ago: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, inbox_id, \
         consent_version, consented_at) SELECT c.homeowner_id, c.id, 'sms', gen_random_uuid(), \
         'con_031.v1', now() - $2::interval FROM intake.conversation c \
         JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1 RETURNING id",
    )
    .bind(contact)
    .bind(ago)
    .fetch_one(db)
    .await
    .expect("another consent record")
}

/// L-1289 (CON-022, CON-036, D-7672): with no message, a number's opt-out events count from the
/// newest one. At 1,826 days all stay with the phone; past 1,827 days the older one goes, the newest
/// stays as CON-036's evidence, and an unlisted number's phone is cleared. The next run changes
/// nothing. All of it as the app role, through the sweep.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_an_opt_out_only_number_counts_from_its_newest_event(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let under = person(&mut db, &vault, "+19285550161").await;
    let over = person(&mut db, &vault, "+19285550162").await;
    let (young, old) = (
        phone_digest(&vault, "+19285550161"),
        phone_digest(&vault, "+19285550162"),
    );
    let kept = [
        event(&mut db, young, "2500 days").await,
        event(&mut db, young, INSIDE).await,
    ];
    let gone = event(&mut db, old, "2500 days").await;
    let newest = event(&mut db, old, PAST).await;
    set_app_role(&mut db).await.expect("app role");
    let left = sorted(vec![kept[0], kept[1], newest]);
    for cleared in [1, 0] {
        assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(cleared));
        assert_eq!(events(&mut db).await, left);
        assert!(has_phone(&mut db, under).await && !has_phone(&mut db, over).await);
    }
    let audited: Vec<Uuid> =
        sqlx::query_scalar("SELECT subject_id FROM ops.audit_log WHERE action = 'consent_purged'")
            .fetch_all(&mut *db)
            .await
            .expect("audit");
    assert_eq!(audited, [gone]);
}

/// L-1289 (CON-022, D-7672): the newest of both kinds decides. A consent record 1,826 days old keeps
/// a number's older opt-out events, and an opt-out event 1,826 days old keeps its older consent
/// record; a new event resets a number that was due; with both past 1,827 days both go.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_a_later_consent_or_opt_out_event_resets_the_clock(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let phones = ["+19285550163", "+19285550164", "+19285550165"];
    let mut people = Vec::new();
    for phone in phones {
        let contact = person(&mut db, &vault, phone).await;
        let digest = phone_digest(&vault, phone);
        event(&mut db, digest, "2600 days").await;
        event(&mut db, digest, "2500 days").await;
        consent(&mut db, contact, "2400 days").await;
        people.push((contact, digest));
    }
    consent_again(&mut db, people[0].0, INSIDE).await;
    event(&mut db, people[1].1, INSIDE).await;
    set_app_role(&mut db).await.expect("app role");
    let due = due_number(&mut db, Some(&vault), people[2].0)
        .await
        .expect("due");
    let reset = consent_again(&mut db, people[2].0, "0 days").await;
    assert_eq!(sweep_number(&mut db, &due).await, Ok(SweepStep::Kept));
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(0));
    assert_eq!(events(&mut db).await.len(), 7);
    for ((contact, _), records) in people.iter().zip([2, 1, 2]) {
        assert_eq!(rows_of(&mut db, *contact).await, records);
        assert!(has_phone(&mut db, *contact).await);
    }
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("reset");
    sqlx::query("DELETE FROM intake.consent_record WHERE id = $1")
        .bind(reset)
        .execute(&mut *db)
        .await
        .expect("take the new consent back");
    set_app_role(&mut db).await.expect("app role");
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(1));
    assert_eq!(events(&mut db).await.len(), 6);
    assert_eq!(rows_of(&mut db, people[2].0).await, 0);
    assert!(!has_phone(&mut db, people[2].0).await);
}

/// L-1289 (CON-022, D-7672): a number with consent records only, and no message, loses them past
/// 1,827 days and not at 1,826; one messaged yesterday keeps records and events of any age, since a
/// message still decides where there is one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_consent_only_numbers_age_and_a_message_still_decides(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let under = person(&mut db, &vault, "+19285550166").await;
    let over = person(&mut db, &vault, "+19285550167").await;
    let texted = person(&mut db, &vault, "+19285550168").await;
    consent(&mut db, under, INSIDE).await;
    consent(&mut db, over, PAST).await;
    consent(&mut db, texted, "2500 days").await;
    let texted_digest = phone_digest(&vault, "+19285550168");
    event(&mut db, texted_digest, "2500 days").await;
    event(&mut db, texted_digest, "2400 days").await;
    outbound(&mut db, texted, "1 day").await;
    set_app_role(&mut db).await.expect("app role");
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(1));
    assert_eq!(rows_of(&mut db, under).await, 1);
    assert_eq!(rows_of(&mut db, over).await, 0);
    assert_eq!(step(&mut db, &vault, texted).await, SweepStep::Kept);
    assert_eq!(rows_of(&mut db, texted).await, 2);
    assert_eq!(events(&mut db).await.len(), 2);
    assert!(has_phone(&mut db, under).await && has_phone(&mut db, texted).await);
}

/// L-1289 (CON-035, CON-036, D-079): a listed number with no message, however old its opt-out, keeps
/// the listing, the event the listing points to and its phone, loses its older events, and is still
/// refused a text. An opt-out event a listing points to counts whatever digest it was logged under.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_a_listed_number_with_no_message_stays_listed(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let her = person(&mut db, &vault, "+19285550169").await;
    let digest = phone_digest(&vault, "+19285550169");
    event(&mut db, digest, "2600 days").await;
    let pointed = event(&mut db, digest, "2500 days").await;
    suppress(&mut db, digest, pointed).await;
    let recent = person(&mut db, &vault, "+19285550185").await;
    consent(&mut db, recent, "2400 days").await;
    let elsewhere = event(&mut db, (3, [0x77; 32]), INSIDE).await;
    suppress(&mut db, phone_digest(&vault, "+19285550185"), elsewhere).await;
    set_app_role(&mut db).await.expect("app role");
    for _ in 0..2 {
        assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(0));
        assert_eq!(events(&mut db).await, sorted(vec![pointed, elsewhere]));
        assert_eq!(rows_of(&mut db, recent).await, 1);
        assert!(has_phone(&mut db, her).await);
        assert_eq!(listed(&mut db, &vault, "+19285550169").await, 1);
        assert!(refused(&mut db, &vault, her).await);
    }
    let clock = sqlx::query_scalar::<_, Option<String>>(
        "SELECT messaging.last_optout_event_at(ARRAY[$1::bytea])::text",
    )
    .bind(digest.1.to_vec())
    .fetch_one(&mut *db)
    .await;
    assert!(
        is_permission_denied(&clock),
        "only the definer functions read the clock"
    );
}

/// L-1289 (D-4387, D-7672): a number whose log went while its phone waited for an index key keeps
/// that phone when a consent record came since; without one the next run clears it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_a_new_consent_keeps_a_waiting_phone(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (old, new) = (v1(), both());
    let back = person(&mut db, &old, "+19285550170").await;
    let away = person(&mut db, &old, "+19285550171").await;
    for contact in [back, away] {
        seed(&mut db, contact, PAST).await;
    }
    set_app_role(&mut db).await.expect("app role");
    for contact in [back, away] {
        assert_eq!(step(&mut db, &new, contact).await, SweepStep::Kept);
        assert_eq!(rows_of(&mut db, contact).await, 0);
    }
    consent_again(&mut db, back, "0 days").await;
    while rotate_batch(&mut db, &new, 10).await.expect("rotate") > 0 {}
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(1));
    assert!(has_phone(&mut db, back).await && !has_phone(&mut db, away).await);
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(0));
    assert!(has_phone(&mut db, back).await);
    assert_eq!(rows_of(&mut db, back).await, 1);
}

/// Runs `sql`, bound to `contact`, as the test's own role, then goes back to the app role.
async fn as_owner(db: &mut PgConnection, sql: &'static str, contact: Uuid) {
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("reset");
    let done = sqlx::query(sql).bind(contact).execute(&mut *db).await;
    assert_eq!(done.expect(sql).rows_affected(), 1, "{sql}");
    set_app_role(db).await.expect("app role");
}

/// The `(event, index version)` rows that file an event under a newer key version.
async fn filed(db: &mut PgConnection) -> Vec<(Uuid, i16)> {
    sqlx::query_as(
        "SELECT event_id, index_version FROM messaging.optout_event_digest ORDER BY 2, 1",
    )
    .fetch_all(db)
    .await
    .expect("filed events")
}

/// Moves every number, event and listing to the newest index key of `between`, the older version
/// `old` still on the list, then retires `old` and settles under `new`, in PRIV-024's order.
async fn rotate_and_retire(db: &mut PgConnection, (between, new): (&Vault, &Vault), old: u16) {
    while link_optout_events_batch(db, between, 1)
        .await
        .expect("file")
        > 0
    {}
    while rotate_batch(db, between, 10).await.expect("rotate") > 0 {}
    while rekey_suppression_batch(db, between, 10)
        .await
        .expect("rekey")
        > 0
    {}
    assert_eq!(optout_event_backlog(db, between).await, Ok(0));
    retire_index_version(db, between, old)
        .await
        .expect("retire");
    settle_index_versions(db, new).await.expect("settle");
}

/// Seal v2 with index key v2 alone, v3 active beside it, and v3 alone.
fn later_keys() -> [Vault; 3] {
    let (seal, two, three) = (key(2, 0x12), key(2, 0x22), key(3, 0x23));
    [two.clone(), format!("{two},{three}"), three].map(|index| vault_of(&seal, &index))
}

/// `phone` opts out in the portal `ago` and texts START a minute later: both events, no listing left
/// and, as after the message log has gone, no message.
async fn opted_out_and_back(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
    ago: i64,
) -> [Uuid; 2] {
    let at = Timestamp::now() - SignedDuration::from_mins(ago);
    let portal = (RevokeChannel::Portal, "portal");
    assert_eq!(
        listing::suppress(db, vault, phone, portal, at).await,
        Ok(true)
    );
    let digest = phone_digest(vault, phone).1.to_vec();
    let out = sqlx::query_scalar(
        "DELETE FROM messaging.suppression WHERE digest = $1 RETURNING event_id",
    )
    .bind(&digest)
    .fetch_one(&mut *db)
    .await
    .expect("lifted");
    let back = sqlx::query_scalar(
        "INSERT INTO messaging.optout_event (action, channel, detected, index_version, digest, \
         effective_at) SELECT 'start', 'text', 'start', index_version, digest, \
         effective_at + interval '1 minute' FROM messaging.optout_event WHERE id = $1 RETURNING id",
    )
    .bind(out)
    .fetch_one(db)
    .await
    .expect("start event");
    [out, back]
}

/// L-1289 (CON-022, CON-036, PRIV-024, D-4473, D-7672): an opt-out and a later START logged under an
/// index key version since dropped still count for their own number, through the row that files them
/// under the new version, and so does a listed number's opt-out. They hold back no other number, and
/// neither does an event of a phone no contact holds. Past 1,827 days the number's older event goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_an_opt_out_under_a_retired_key_version_still_counts(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let old = v1();
    let [listed_one, free, lifted] = [
        person(&mut db, &old, "+19285550172").await,
        person(&mut db, &old, "+19285550173").await,
        person(&mut db, &old, "+19285550174").await,
    ];
    for contact in [listed_one, free] {
        consent(&mut db, contact, "2400 days").await;
    }
    let hers = event(&mut db, phone_digest(&old, "+19285550172"), INSIDE).await;
    suppress(&mut db, phone_digest(&old, "+19285550172"), hers).await;
    let [out, back] = opted_out_and_back(&mut db, &old, "+19285550174", 1826 * 24 * 60).await;
    let stranger = event(&mut db, phone_digest(&old, "+19285550176"), INSIDE).await;
    set_app_role(&mut db).await.expect("app role");
    assert_eq!(optout_event_backlog(&mut db, &both()).await, Ok(3));
    let [new, ..] = later_keys();
    rotate_and_retire(&mut db, (&both(), &new), 1).await;
    let mut links = vec![(hers, 2), (out, 2), (back, 2)];
    links.sort();
    assert_eq!(filed(&mut db).await, links);
    assert_eq!(link_optout_events_batch(&mut db, &new, 10).await, Ok(0));
    assert_eq!(filed(&mut db).await, links, "each event is filed once");
    let left = phone_digests(&mut db, lifted).await.expect("digests");
    assert_eq!(left, [phone_digest(&new, "+19285550174")], "v1 is gone");
    assert_eq!(step(&mut db, &new, lifted).await, SweepStep::Kept);
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(1), "free");
    assert_eq!(rows_of(&mut db, listed_one).await, 1);
    assert!(has_phone(&mut db, listed_one).await && has_phone(&mut db, lifted).await);
    assert_eq!(rows_of(&mut db, free).await, 0);
    assert!(!has_phone(&mut db, free).await);
    let ages = "UPDATE messaging.optout_event SET effective_at = effective_at - interval '2 days' \
                WHERE id = $1";
    for event in [out, back] {
        as_owner(&mut db, ages, event).await;
    }
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(1), "lifted");
    assert!(!has_phone(&mut db, lifted).await);
    // Whether her START itself goes with it is T821's to decide (D-5399).
    let mut left = events(&mut db).await;
    left.retain(|event| *event != back);
    assert_eq!(
        left,
        sorted(vec![hers, stranger]),
        "her old opt-out is gone"
    );
    assert_eq!(rows_of(&mut db, listed_one).await, 1);
}

/// L-1289 (PRIV-024, D-7672): keys rotate every year, so an event filed under v2 is found by that
/// digest and filed under v3 in the next rotation, and still counts once v1 and v2 are both gone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_a_filed_event_moves_on_in_the_next_rotation(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let her = person(&mut db, &v1(), "+19285550182").await;
    let [out, back] = opted_out_and_back(&mut db, &v1(), "+19285550182", 1826 * 24 * 60).await;
    set_app_role(&mut db).await.expect("app role");
    let [two, between, three] = later_keys();
    rotate_and_retire(&mut db, (&both(), &two), 1).await;
    assert_eq!(optout_event_backlog(&mut db, &between).await, Ok(2));
    rotate_and_retire(&mut db, (&between, &three), 2).await;
    let mut all = vec![(out, 2), (back, 2), (out, 3), (back, 3)];
    all.sort_by_key(|(id, version)| (*version, *id));
    assert_eq!(filed(&mut db).await, all);
    assert_eq!(step(&mut db, &three, her).await, SweepStep::Kept);
    assert!(has_phone(&mut db, her).await);
    let ages = "UPDATE messaging.optout_event SET effective_at = effective_at - interval '2 days' \
                WHERE id = $1";
    for event in [out, back] {
        as_owner(&mut db, ages, event).await;
    }
    assert_eq!(sweep_consent(&mut db, Some(&three)).await, Ok(1));
    // Whether her START itself goes with it is T821's to decide (D-5399).
    assert!(!events(&mut db).await.contains(&out), "the old opt-out");
    assert!(filed(&mut db).await.iter().all(|(event, _)| *event != out));
}

/// An unverified web chat holding `contact`'s number, started `ago`.
async fn web_chat(db: &mut PgConnection, contact: Uuid, ago: &str) {
    sqlx::query(
        "INSERT INTO intake.web_chat_session (key_digest, request_source, contact_id, started_at) \
         VALUES (sha256($1::text::bytea), 'web', $1, now() - $2::interval)",
    )
    .bind(contact)
    .bind(ago)
    .execute(db)
    .await
    .expect("web chat");
}

/// A job on `contact`'s one conversation, opened `ago` and Done since.
async fn done_job(db: &mut PgConnection, contact: Uuid, ago: &str) {
    sqlx::query(
        "WITH j AS (INSERT INTO jobs.job (status, created_at, status_at, timer_from) \
           SELECT 'done', t, t, t FROM (SELECT now() - $2::interval AS t) AS at RETURNING id, created_at) \
         INSERT INTO intake.request_job (conversation_id, job_id, opened_at) \
         SELECT c.id, j.id, j.created_at FROM j, intake.conversation c \
         JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1",
    )
    .bind(contact)
    .bind(ago)
    .execute(db)
    .await
    .expect("a done job");
}

/// L-1289 (CON-022, D-7672): nothing closes a conversation when its job is Done, so a conversation
/// still open is no reason to keep anything: only the date its newest job was opened counts. With all
/// of it past 1,827 days the records and the phone go; with a job opened 1,826 days ago all stay.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_a_done_job_with_a_conversation_never_closed_is_purged(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let over = person(&mut db, &vault, "+19285550183").await;
    let under = person(&mut db, &vault, "+19285550184").await;
    for (contact, job) in [(over, PAST), (under, INSIDE)] {
        seed(&mut db, contact, PAST).await;
        done_job(&mut db, contact, job).await;
    }
    let open = "SELECT count(*) FROM intake.conversation c JOIN intake.homeowner h \
                ON h.id = c.homeowner_id WHERE h.contact_id = $1 AND c.closed_at IS NULL";
    assert_eq!(count(&mut db, open, over).await, 1);
    set_app_role(&mut db).await.expect("app role");
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(1));
    assert_eq!(rows_of(&mut db, over).await, 0);
    assert!(!has_phone(&mut db, over).await);
    assert_eq!(rows_of(&mut db, under).await, 3);
    assert!(has_phone(&mut db, under).await);
}

/// L-1289 (CON-022, D-7672): a last message past 1,827 days does not decide alone. A newer consent
/// record, opt-out event, request or web chat keeps the number's records, log and phone, also before
/// the first text of that request. A web chat counts only while its row is kept (D-7658).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_a_new_event_or_a_new_request_keeps_an_old_number(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let vault = v1();
    let mut people = Vec::new();
    for phone in [
        "+19285550177",
        "+19285550178",
        "+19285550179",
        "+19285550180",
    ] {
        let contact = person(&mut db, &vault, phone).await;
        seed(&mut db, contact, PAST).await;
        people.push(contact);
    }
    let [consented, opted_out, asking, chatting] = people[..] else {
        panic!("four people");
    };
    consent_again(&mut db, consented, "0 days").await;
    event(&mut db, phone_digest(&vault, "+19285550178"), INSIDE).await;
    let close = "UPDATE intake.conversation c SET closed_at = opened_at FROM intake.homeowner h \
                 WHERE h.id = c.homeowner_id AND h.contact_id = $1";
    as_owner(&mut db, close, asking).await;
    let ask = "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
               consent_template, consent_sent_at, opened_at) SELECT id, 'en', gen_random_uuid(), \
               'consent_en', now(), now() FROM intake.homeowner WHERE contact_id = $1";
    as_owner(&mut db, ask, asking).await;
    web_chat(&mut db, chatting, "30 minutes").await;
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(0));
    for (contact, rows) in people.iter().zip([4, 3, 3, 3]) {
        assert_eq!(
            step(&mut db, &vault, *contact).await,
            SweepStep::Kept,
            "the step decides so by itself, not only the list"
        );
        assert_eq!(rows_of(&mut db, *contact).await, rows);
        assert!(has_phone(&mut db, *contact).await);
        let direct: Vec<Uuid> = sqlx::query_scalar("SELECT intake.purge_expired_consent($1)")
            .bind(contact)
            .fetch_all(&mut *db)
            .await
            .expect("purge");
        let seen = if *contact == opted_out { 1 } else { 0 };
        assert_eq!(direct.len(), seen, "it cannot see opt-out events");
    }
    let gone = "DELETE FROM intake.web_chat_session WHERE contact_id = $1";
    as_owner(&mut db, gone, chatting).await;
    assert_eq!(sweep_consent(&mut db, Some(&vault)).await, Ok(1));
    assert_eq!(rows_of(&mut db, chatting).await, 0);
    assert!(!has_phone(&mut db, chatting).await);
    for contact in [consented, opted_out, asking] {
        assert!(has_phone(&mut db, contact).await);
    }
}

/// L-1289 (D-4387, D-7672): a phone waiting for an index key whose number starts a web chat stays
/// while the chat's row is kept, and is cleared by a later run when nothing came of it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_1289_a_chat_that_came_to_nothing_leaves_the_phone_waiting(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (old, new) = (v1(), both());
    let her = person(&mut db, &old, "+19285550181").await;
    seed(&mut db, her, PAST).await;
    set_app_role(&mut db).await.expect("app role");
    assert_eq!(step(&mut db, &new, her).await, SweepStep::Kept);
    assert_eq!(rows_of(&mut db, her).await, 0);
    web_chat(&mut db, her, "30 minutes").await;
    while rotate_batch(&mut db, &new, 10).await.expect("rotate") > 0 {}
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(0));
    assert!(has_phone(&mut db, her).await);
    let gone = "DELETE FROM intake.web_chat_session WHERE contact_id = $1";
    as_owner(&mut db, gone, her).await;
    assert_eq!(sweep_consent(&mut db, Some(&new)).await, Ok(1));
    assert!(!has_phone(&mut db, her).await);
}
