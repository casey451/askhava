//! `server rotate-keys` and `server retire-index-version` against a fresh database as the app
//! role (PRIV-024, D-4418, D-4748, D-5412, D-5420).
//!
//! Proves: contacts, a staff phone, a photo and opt-outs sealed and listed under v1 end, after
//! `rotate-keys` under `2:,1:` (both vault keys rotating), with every row under v2 and the v1
//! digests kept; `retire-index-version 1` removes the v1 opt-outs; with v1 dropped a second run
//! removes the stale v1 phone digests and `check_index_keys` passes; the active version, `abc`,
//! no vault keys and a v1 photo with no photo settings exit non-zero changing nothing; a batch that
//! never reaches 0 stops at its cap while the real batches at size 2 finish within theirs; no
//! output holds a planted value. Fake 555-01xx numbers, fake keys and a made-up 2 by 2 PNG.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_adapters::api::LocalStorage;
use laftly_core::api::Settings;
use laftly_messaging::api::{
    InboundText, Outcome, ProviderKeyword, Relation, RevokeChannel, check_suppression_versions,
    on_inbound_text, rekey_suppression_batch, sender_add, sender_remove, suppress,
    suppression_backlog,
};
use laftly_privacy::api::{
    NewContact, PhotoSeal, UpdateAddress, Vault, clean, keep_conversation_address, phone_digests,
    read_conversation_for_send, read_update_address, rotate_batch, rotate_business_batch,
    rotate_photos, rotation_backlog, store_contact, store_photo, store_staff_phone,
    store_update_address,
};
use laftly_server::rotate_keys::{BatchStop, run, run_batches};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const DB_URL: &str = "postgres://laftly_app@db.invalid:5432/laftly";
const PHONES: [&str; 5] = [
    "+19285550171",
    "+19285550172",
    "+19285550173",
    "+19285550174",
    "+19285550175",
];
const STAFF: &str = "+19285550179";
const ID_SECRET: &str = "fake-id-secret-for-rotate-keys-0123456789ab";
const PNG_HEX: &str = "89504e470d0a1a0a0000000d4948445200000002000000020802000000fdd49a730000001049444154\
                       789c6338a1a101440c100a00212e04611ee06dc20000000049454e44ae426082";

fn key(version: u16, byte: u8) -> String {
    format!("{version}:{}", STANDARD.encode([byte; 32]))
}

fn secret(s: &str) -> SecretString {
    SecretString::from(s.to_owned())
}

/// `(VAULT_KEY, VAULT_INDEX_KEY)` holding `versions`, newest first.
fn keys(versions: &[u16]) -> (String, String) {
    let list = |base: u8| {
        let entries: Vec<String> = versions
            .iter()
            .map(|v| key(*v, base + u8::try_from(*v).expect("version")))
            .collect();
        entries.join(",")
    };
    (list(0x10), list(0x20))
}

fn vault(versions: &[u16]) -> Vault {
    let (seal, index) = keys(versions);
    Vault::new(&secret(&seal), &secret(&index), &secret(DB_URL)).expect("keys")
}

/// The command's settings pairs: the vault keys for `versions` (none when empty) and, with
/// `storage`, the photo settings.
fn pairs(versions: &[u16], storage: Option<&str>) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    if !versions.is_empty() {
        let (seal, index) = keys(versions);
        pairs.push(("VAULT_KEY".to_owned(), seal));
        pairs.push(("VAULT_INDEX_KEY".to_owned(), index));
    }
    if let Some(base) = storage {
        pairs.push(("LAFTLY_STORAGE_BASE_URL".to_owned(), base.to_owned()));
        pairs.push(("LAFTLY_ID_SECRET".to_owned(), ID_SECRET.to_owned()));
    }
    pairs
}

fn settings() -> Settings {
    let pairs = [("LAFTLY_APP_ENV", "dev"), ("LAFTLY_DATABASE_URL", DB_URL)];
    Settings::from_pairs(pairs.map(|(k, v)| (k.to_owned(), v.to_owned()))).expect("settings")
}

async fn app(pool: &PgPool) -> PgConnection {
    let mut conn = pool.acquire().await.expect("connection").detach();
    sqlx::query!("SET ROLE laftly_app")
        .execute(&mut conn)
        .await
        .expect("SET ROLE laftly_app");
    conn
}

/// A fresh storage directory as a `file://` URL, removed when the test ends.
struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _gone = std::fs::remove_dir_all(&self.0);
    }
}

impl Dir {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("laftly-rk-{test}-{}", std::process::id()));
        let _fresh = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temporary directory");
        Self(root)
    }

    fn url(&self) -> String {
        format!("file://{}", self.0.display())
    }
}

/// Runs the command `args` with `pairs`; answers its result (the error's text) and its output.
async fn command(
    pool: &PgPool,
    pairs: Vec<(String, String)>,
    args: &[&str],
) -> (Result<(), String>, String) {
    command_with(pool, &settings(), pairs, args).await
}

/// As [`command`], with `settings` (the owner's step reads the migration role's URL from them).
async fn command_with(
    pool: &PgPool,
    settings: &Settings,
    pairs: Vec<(String, String)>,
    args: &[&str],
) -> (Result<(), String>, String) {
    let mut conn = app(pool).await;
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut out = Vec::new();
    let result = run(settings, pairs, &mut conn, &args, &mut out).await;
    (
        result.map_err(|e| e.to_string()),
        String::from_utf8(out).expect("utf-8"),
    )
}

/// Seeds `phones` as contacts each opted out, one staff phone and one photo, all under v1.
async fn seed(pool: &PgPool, storage: &str, phones: &[&str]) -> Vec<Uuid> {
    let mut conn = app(pool).await;
    let v1 = vault(&[1]);
    let mut ids = Vec::new();
    for phone in phones {
        let new = NewContact {
            phone: Some(secret(phone)),
            ..NewContact::default()
        };
        ids.push(store_contact(&mut conn, &v1, &new).await.expect("contact"));
        let at: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
        suppress(&mut conn, &v1, phone, (RevokeChannel::Portal, "portal"), at)
            .await
            .expect("opt-out");
    }
    store_staff_phone(&mut conn, &v1, Uuid::new_v4(), STAFF)
        .await
        .expect("staff phone");
    let hex: String = PNG_HEX.split_whitespace().collect();
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"));
    let photo = clean(bytes.collect()).await.expect("clean");
    let (seal, store) = (
        PhotoSeal::new(&secret(&keys(&[1]).0)).expect("seal"),
        LocalStorage::new(storage).expect("storage"),
    );
    let at = Timestamp::from_second(1_800_000_000).expect("time");
    store_photo(
        &mut conn,
        (&seal, &store, &secret(ID_SECRET)),
        Uuid::new_v4(),
        &photo,
        at,
    )
    .await
    .expect("photo");
    ids
}

/// What each batch still has to move under keys `2:,1:`: vault, business, photos, opt-outs.
async fn backlog(pool: &PgPool) -> (u64, u64, u64, u64) {
    let (mut conn, keys) = (app(pool).await, vault(&[2, 1]));
    let left = rotation_backlog(&mut conn, &keys).await.expect("backlog");
    let optouts = suppression_backlog(&mut conn, &keys)
        .await
        .expect("opt-out backlog");
    (left.vault, left.business, left.photos, optouts)
}

/// Each contact's homeowner-phone digest versions, newest first (no digest is kept).
async fn digest_versions(pool: &PgPool, contacts: &[Uuid]) -> Vec<Vec<u16>> {
    let mut conn = app(pool).await;
    let mut all = Vec::new();
    for contact in contacts {
        let digests = phone_digests(&mut conn, *contact).await.expect("digests");
        all.push(digests.into_iter().map(|(version, _)| version).collect());
    }
    all
}

/// Whether no opt-out is held under a version the key set `2:` lacks (the start check's half).
async fn only_v2_optouts(pool: &PgPool) -> bool {
    check_suppression_versions(&mut app(pool).await, &vault(&[2]))
        .await
        .is_ok()
}

/// No phone (with or without its country code), key, secret or contact ID in `text`.
fn assert_clean(text: &str, contacts: &[Uuid]) {
    let (seal, index) = keys(&[2, 1]);
    let mut planted: Vec<String> = PHONES
        .iter()
        .chain([&STAFF])
        .flat_map(|p| [p.to_string(), p[2..].to_owned(), p[5..].to_owned()])
        .collect();
    planted.extend(
        seal.split(',')
            .chain(index.split(','))
            .map(|k| k[2..].to_owned()),
    );
    planted.push(ID_SECRET.to_owned());
    planted.extend(contacts.iter().map(Uuid::to_string));
    for value in planted {
        assert!(
            !text.contains(&value),
            "output holds a planted value: {text}"
        );
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_two_version_rotation_runs_to_the_end_and_retires_v1(pool: PgPool) {
    let dir = Dir::new("full");
    let ids = seed(&pool, &dir.url(), &PHONES[..2]).await;
    let mut said = String::new();
    let (done, out) = command(&pool, pairs(&[2, 1], Some(&dir.url())), &["rotate-keys"]).await;
    assert_eq!(done, Ok(()), "{out}");
    assert_eq!(out.lines().count(), 6, "{out}");
    assert!(
        out.starts_with("opt-out events: 2 moved, 0 skipped\n"),
        "{out}"
    );
    assert!(out.lines().all(|l| l.ends_with(", 0 skipped")), "{out}");
    said.push_str(&out);
    assert_eq!(backlog(&pool).await, (0, 0, 0, 0), "every row under v2");
    assert_eq!(digest_versions(&pool, &ids).await, [[2, 1], [2, 1]]);
    assert!(
        !only_v2_optouts(&pool).await,
        "the v1 opt-outs are still held"
    );
    for refused in [
        ["retire-index-version", "2"],
        ["retire-index-version", "abc"],
        ["retire-index-version", "40000"],
    ] {
        let (done, out) = command(&pool, pairs(&[2, 1], None), &refused).await;
        said.push_str(&done.expect_err("refused"));
        assert!(out.is_empty());
        assert!(!only_v2_optouts(&pool).await, "nothing was retired");
    }
    let (done, out) = command(&pool, pairs(&[2, 1], None), &["retire-index-version", "1"]).await;
    assert_eq!(done, Ok(()));
    assert!(out.contains(": 2 opt-out rows removed"), "{out}");
    said.push_str(&out);
    assert!(only_v2_optouts(&pool).await, "v1 retired");
    assert_eq!(
        backlog(&pool).await.3,
        0,
        "every opt-out still listed under v2"
    );
    let (done, out) = command(&pool, pairs(&[2], Some(&dir.url())), &["rotate-keys"]).await;
    assert_eq!(done, Ok(()), "{out}");
    said.push_str(&out);
    assert_eq!(digest_versions(&pool, &ids).await, [[2], [2]]);
    // L-1558: with no photo settings and none to move, the photo batch has its count line too.
    let (done, out) = command(&pool, pairs(&[2], None), &["rotate-keys"]).await;
    assert_eq!(done, Ok(()), "{out}");
    assert!(
        out.lines().any(|l| l == "photos: 0 moved, 0 skipped"),
        "{out}"
    );
    said.push_str(&out);
    laftly_server::check_index_keys(&pool, Some(&vault(&[2])))
        .await
        .expect("start check");
    assert_clean(&said, &ids);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn no_vault_keys_and_a_stranded_photo_exit_non_zero_changing_nothing(pool: PgPool) {
    let dir = Dir::new("refused");
    let ids = seed(&pool, &dir.url(), &PHONES[..1]).await;
    let (done, out) = command(&pool, pairs(&[], Some(&dir.url())), &["rotate-keys"]).await;
    let mut said = done.expect_err("no vault");
    assert!(out.is_empty());
    let (done, out) = command(&pool, pairs(&[2, 1], None), &["rotate-keys"]).await;
    let stranded = done.expect_err("stranded photo");
    assert!(
        stranded.contains("1 photos") && stranded.contains("LAFTLY_STORAGE_BASE_URL"),
        "{stranded}"
    );
    assert!(out.is_empty());
    said.push_str(&stranded);
    assert_eq!(backlog(&pool).await, (1, 1, 1, 1), "nothing moved");
    assert_eq!(digest_versions(&pool, &ids).await, [[1]]);
    assert_clean(&said, &ids);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_batch_that_never_reaches_zero_stops_at_its_cap(pool: PgPool) {
    let mut conn = app(&pool).await;
    let mut calls = 0;
    let never = async |_: &mut PgConnection, _: i64| {
        calls += 1;
        Ok(1)
    };
    assert_eq!(
        run_batches(&mut conn, 2, 5, never).await,
        Err(BatchStop::Capped)
    );
    assert_eq!(calls, 4, "5 / 2 + 2 passes");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_real_batches_at_size_two_finish_within_their_caps(pool: PgPool) {
    let dir = Dir::new("cap");
    seed(&pool, &dir.url(), &PHONES).await;
    for line in 0..4 {
        store_staff_phone(
            &mut app(&pool).await,
            &vault(&[1]),
            Uuid::new_v4(),
            &format!("+1928555018{line}"),
        )
        .await
        .expect("staff");
    }
    let (v, mut conn) = (vault(&[2, 1]), app(&pool).await);
    let backlog = rotation_backlog(&mut conn, &v).await.expect("backlog");
    assert_eq!((backlog.vault, backlog.business, backlog.photos), (5, 5, 1));
    let moved = run_batches(
        &mut conn,
        2,
        backlog.vault,
        async |db: &mut PgConnection, n| rotate_batch(db, &v, n).await.map_err(|e| e.to_string()),
    )
    .await;
    assert_eq!(moved, Ok(5));
    let moved = run_batches(
        &mut conn,
        2,
        backlog.business,
        async |db: &mut PgConnection, n| {
            rotate_business_batch(db, &v, n)
                .await
                .map_err(|e| e.to_string())
        },
    )
    .await;
    assert_eq!(moved, Ok(5));
    let (seal, store) = (
        PhotoSeal::new(&secret(&keys(&[2, 1]).0)).expect("seal"),
        LocalStorage::new(&dir.url()).expect("storage"),
    );
    let id = secret(ID_SECRET);
    let moved = run_batches(
        &mut conn,
        2,
        backlog.photos,
        async |db: &mut PgConnection, n| {
            rotate_photos(db, (&seal, &store, &id), n)
                .await
                .map_err(|e| e.to_string())
        },
    )
    .await;
    assert_eq!(moved, Ok(1));
    let optouts = suppression_backlog(&mut conn, &v)
        .await
        .expect("opt-out backlog");
    assert_eq!(optouts, 5);
    let batch = async |db: &mut PgConnection, n: i64| {
        let moved = rekey_suppression_batch(db, &v, usize::try_from(n).expect("size"))
            .await
            .map_err(|e| e.to_string())?;
        Ok(u64::try_from(moved).expect("count"))
    };
    assert_eq!(run_batches(&mut conn, 2, optouts, batch).await, Ok(5));
    assert_eq!(self::backlog(&pool).await, (0, 0, 0, 0));
}

/// The values of the one column `v` that `sql` answers, in order, read through `query_to_xml` as
/// `business_signup_review_links.rs` counts: `server` names no other schema in a query macro
/// (SEC-029).
async fn column(pool: &PgPool, sql: &str) -> Vec<String> {
    sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/table/row/v/text()', query_to_xml($1::text, false, false, '')))::text[], '{}') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await
    .expect("column")
}

/// The `VAULT_KEY` version of every sealed address in `privacy.conversation_email` and
/// `privacy.update_email`, in that order.
async fn email_versions(pool: &PgPool) -> Vec<i32> {
    let sql = "SELECT privacy.sealed_version(email) AS v FROM privacy.conversation_email \
               UNION ALL SELECT privacy.sealed_version(email) AS v FROM privacy.update_email";
    let versions = column(pool, sql).await;
    versions
        .iter()
        .map(|v| v.parse().expect("version"))
        .collect()
}

/// PRIV-024 (L-1355): her conversation address and her update address, sealed under v1, are
/// re-sealed under v2 by `rotate-keys` and open with v2 alone, so retiring v1 loses neither.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_rotation_moves_her_typed_addresses_to_the_new_key(pool: PgPool) {
    let dir = Dir::new("emails");
    let contact = seed(&pool, &dir.url(), &PHONES[..1]).await[0];
    let (mut conn, v1) = (app(&pool).await, vault(&[1]));
    let kept = keep_conversation_address(&mut conn, &v1, contact, "pat@example.com").await;
    assert!(kept.expect("conversation address"));
    let typed = UpdateAddress::parse("pat.update@example.com").expect("address");
    let at: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    let stored = store_update_address(&mut conn, &v1, contact, &typed, at).await;
    stored.expect("update address");
    drop(conn);
    assert_eq!(email_versions(&pool).await, [1, 1]);
    let (done, out) = command(&pool, pairs(&[2, 1], Some(&dir.url())), &["rotate-keys"]).await;
    assert_eq!(done, Ok(()), "{out}");
    assert_eq!(email_versions(&pool).await, [2, 2], "both under v2");
    assert_eq!(backlog(&pool).await, (0, 0, 0, 0));
    let (mut conn, v2) = (app(&pool).await, vault(&[2]));
    let chat = read_conversation_for_send(&mut conn, &v2, contact).await;
    let chat = chat.expect("read").expect("held").into_secret();
    assert_eq!(chat.expose_secret(), "pat@example.com");
    let update = read_update_address(&mut conn, &v2, contact).await;
    let update = update.expect("read").expect("held").address;
    assert_eq!(update.expose_secret(), "pat.update@example.com");
}

/// Every `bytea` column of schema `privacy` sealed under `VAULT_KEY`, each moved by a rotation
/// batch (`rotate_batch`, `rotate_business_batch`) and counted by `rotation_backlog`.
const ROTATED: [&str; 10] = [
    "business_mailbox.address",
    "contact.address",
    "contact.email",
    "contact.name",
    "contact.onsite_contact",
    "contact.phone",
    "conversation_email.email",
    "staff_phone.number",
    "stated_name.name",
    "update_email.email",
];

/// The `bytea` columns of schema `privacy` that hold no `VAULT_KEY` seal: keyed digests (rebuilt
/// by the index rotation), a token hash and a salt.
const NOT_SEALED: [&str; 5] = [
    "business_mailbox_index.digest",
    "contact_index.digest",
    "photo_link.token_hash",
    "stated_name.digest",
    "update_email.confirm_salt",
];

/// PRIV-024 class guard (L-1355): every `bytea` column of schema `privacy` is either one the key
/// rotation moves or one named as holding no seal, and every rotated table has the key version
/// column the batches and `rotation_backlog` select by; a new sealed column fails here until a
/// rotation batch covers it and it joins [`ROTATED`].
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_sealed_privacy_column_is_rotated(pool: PgPool) {
    let sql = "SELECT table_name || '.' || column_name AS v FROM information_schema.columns \
               WHERE table_schema = 'privacy' AND data_type = 'bytea' ORDER BY 1";
    let columns = column(&pool, sql).await;
    let mut known: Vec<&str> = ROTATED.iter().chain(&NOT_SEALED).copied().collect();
    known.sort_unstable();
    assert_eq!(columns, known, "classify each sealed column and rotate it");
    let versioned = "SELECT table_name AS v FROM information_schema.columns \
                     WHERE table_schema = 'privacy' \
                     AND column_name IN ('key_version', 'oldest_key_version')";
    let versioned = column(&pool, versioned).await;
    for sealed in ROTATED {
        let table = sealed.split('.').next().expect("table");
        assert!(
            versioned.iter().any(|t| t == table),
            "{table} has no key version for the rotation to select by"
        );
    }
}

/// [`settings`] with this test database's own URL as the migration role's.
fn migrator_settings(pool: &PgPool) -> Settings {
    let options = pool.connect_options();
    let name = options.get_database().expect("a named database");
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let (server, _) = url.rsplit_once('/').expect("a database in the URL");
    let pairs = [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        ("LAFTLY_DATABASE_URL", DB_URL.to_owned()),
        ("LAFTLY_MIGRATION_DATABASE_URL", format!("{server}/{name}")),
    ];
    Settings::from_pairs(pairs.map(|(k, v)| (k.to_owned(), v))).expect("settings")
}

/// RFC 6238's 6-digit SHA-1 code for `secret` at `at` (30-second steps).
fn totp_code(secret: &[u8], at: Timestamp) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    let step = u64::try_from(at.as_second() / 30).expect("step");
    let mut mac = <Hmac<sha1::Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// L-0393, PRIV-024: the owner's authenticator secret moves to the new key over the migration
/// role's URL, and he then signs in with the old key gone; with no such URL the command fails, so
/// the old key is not dropped while the secret still needs it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_rotation_moves_the_owner_authenticator_secret(pool: PgPool) {
    use laftly_portals::api as portals;
    let mut db = pool.acquire().await.expect("db");
    let token = Some("fake-bootstrap-token-0123456789abcdef");
    let (pass, now) = ("fake owner pass phrase 2026", Timestamp::now());
    let made = portals::bootstrap_owner(&mut db, (token, &vault(&[1])), pass, now).await;
    let base32 = made.expect("bootstrap").totp_secret;
    let secret = totp_rs::Secret::try_from_base32(base32.expose_secret()).expect("base32");
    let left = async || {
        let mut conn = app(&pool).await;
        portals::owner_totp_backlog(&mut conn, &vault(&[2, 1])).await
    };
    let (failed, _) = command(&pool, pairs(&[2, 1], None), &["rotate-keys"]).await;
    assert!(failed.is_err(), "no migration role URL");
    assert_eq!(left().await, Ok(1), "nothing moved");
    let settings = migrator_settings(&pool);
    let args = ["rotate-keys"];
    let (done, out) = command_with(&pool, &settings, pairs(&[2, 1], None), &args).await;
    assert_eq!(done, Ok(()), "{out}");
    let line = "owner authenticator secrets: 1 moved, 0 skipped";
    assert!(out.contains(line), "{out}");
    assert_eq!(left().await, Ok(0));
    let party = portals::OwnerAuth::new("laftly.test", "https://laftly.test").expect("party");
    let party = party.with_vault(Some(std::sync::Arc::new(vault(&[2]))));
    let code = totp_code(secret.as_bytes(), now);
    let factor = (pass, portals::SecondFactor::Totp(&code));
    let jar = portals::owner_sign_in(&mut db, portals::CookieJar::new(), factor, &party, now).await;
    assert!(jar.is_ok(), "signed in with v2 alone");
}

/// How many index key versions the audit log says were retired.
async fn retired(pool: &PgPool) -> usize {
    let sql = "SELECT id AS v FROM ops.audit_log WHERE action = 'messaging.index_version_retired'";
    column(pool, sql).await.len()
}

/// PRIV-024, CON-035 (L-1560): a number that is no older version the vault knows is refused with
/// nothing removed or audited and no word of dropping a key: a mistyped one, 0, one already dropped,
/// and one newer than the active key even while opt-outs are held under it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1560_an_unknown_or_newer_version_is_never_retired(pool: PgPool) {
    let dir = Dir::new("unknown");
    seed(&pool, &dir.url(), &PHONES[..1]).await;
    let both = || pairs(&[2, 1], Some(&dir.url()));
    let (done, out) = command(&pool, both(), &["rotate-keys"]).await;
    assert_eq!(done, Ok(()), "{out}");
    for (held, version) in [(&[2, 1][..], "9"), (&[2, 1], "0"), (&[1], "2")] {
        let settings = pairs(held, Some(&dir.url()));
        let (done, out) = command(&pool, settings, &["retire-index-version", version]).await;
        let refused = done.expect_err(version);
        assert!(out.is_empty() && !refused.contains("drop"), "{refused}");
        assert_eq!(retired(&pool).await, 0, "version {version}");
    }
    let listed = "SELECT index_version AS v FROM messaging.suppression ORDER BY 1";
    assert_eq!(column(&pool, listed).await, ["1", "2"], "nothing removed");
    let (done, _) = command(&pool, both(), &["retire-index-version", "1"]).await;
    assert_eq!(done, Ok(()));
    let (done, _) = command(&pool, pairs(&[2], None), &["rotate-keys"]).await;
    assert_eq!(done, Ok(()), "v1 is off the list now");
    let (done, _) = command(&pool, pairs(&[2], None), &["retire-index-version", "1"]).await;
    assert!(done.is_err(), "already dropped");
    assert_eq!(retired(&pool).await, 1);
}

/// PRIV-024 (L-1560): a version some row still needs is never called droppable: a contact with no
/// opt-out, found only by its v1 digest, holds v1 until `rotate-keys` has moved it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1560_a_version_a_contact_still_needs_is_not_retired(pool: PgPool) {
    let new = NewContact {
        phone: Some(secret(PHONES[0])),
        ..NewContact::default()
    };
    let stored = store_contact(&mut app(&pool).await, &vault(&[1]), &new).await;
    stored.expect("contact");
    let retire = ["retire-index-version", "1"];
    let (done, out) = command(&pool, pairs(&[2, 1], None), &retire).await;
    let refused = done.expect_err("still needed");
    assert!(
        out.is_empty() && refused.contains("rotate-keys"),
        "{refused}"
    );
    assert_eq!(retired(&pool).await, 0);
    let (done, _) = command(&pool, pairs(&[2, 1], None), &["rotate-keys"]).await;
    assert_eq!(done, Ok(()));
    let (done, _) = command(&pool, pairs(&[2, 1], None), &retire).await;
    assert_eq!(done, Ok(()));
    assert_eq!(retired(&pool).await, 1);
}

/// PRIV-024, D-4418 (L-1560): opt-outs left under a version already off the list, which stop the
/// server from starting, can still be cleared once each is listed under the active version.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1560_a_held_version_off_the_list_can_still_be_cleared(pool: PgPool) {
    let dir = Dir::new("held");
    seed(&pool, &dir.url(), &PHONES[..1]).await;
    for held in [&[2, 1][..], &[2]] {
        let settings = pairs(held, Some(&dir.url()));
        let (done, out) = command(&pool, settings, &["rotate-keys"]).await;
        assert_eq!(done, Ok(()), "{out}");
    }
    assert!(!only_v2_optouts(&pool).await, "v1 rows are held");
    let (done, _) = command(&pool, pairs(&[2], None), &["retire-index-version", "1"]).await;
    assert_eq!(done, Ok(()));
    assert!(only_v2_optouts(&pool).await);
}

/// PRIV-024 (L-1560): a version is kept while a linked text line is known only by its digest; no
/// batch moves those, so dropping the key would lose the sender. The counts behind it, a held line's
/// and a pending `LINK`'s too, are proven in `tests/integration/tests/key_retirement_counts.rs`.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1560_a_version_a_text_line_still_needs_is_not_retired(pool: PgPool) {
    let (mut db, line) = (app(&pool).await, Uuid::new_v4());
    let ids = (Uuid::new_v4(), line);
    let added = sender_add(&mut db, &vault(&[1]), ids, STAFF).await;
    assert_eq!(added, Ok(()));
    let retire = ["retire-index-version", "1"];
    let (done, out) = command(&pool, pairs(&[2, 1], None), &retire).await;
    let refused = done.expect_err("still needed");
    assert!(
        out.is_empty() && refused.contains("keep every version"),
        "{refused}"
    );
    assert_eq!(retired(&pool).await, 0);
    assert_eq!(sender_remove(&mut db, line).await, Ok(()));
    let added = sender_add(&mut db, &vault(&[2, 1]), ids, STAFF).await;
    assert_eq!(added, Ok(()), "listed under v2 as well");
    let (done, _) = command(&pool, pairs(&[2, 1], None), &retire).await;
    assert_eq!(done, Ok(()));
    assert_eq!(retired(&pool).await, 1);
}

/// The index key version each opt-out event is filed under beside its own, in order.
async fn filed(pool: &PgPool) -> Vec<String> {
    let sql = "SELECT index_version AS v FROM messaging.optout_event_digest ORDER BY 1";
    column(pool, sql).await
}

/// A texted START from `phone`, listed under v1: its `start` event is logged and the listing goes.
async fn start(pool: &PgPool, contact: Uuid, phone: &str) {
    let msg = InboundText {
        inbox_id: Uuid::new_v4(),
        contact,
        relation: Relation::OpenRequest,
        phone,
        text: "START",
        provider: ProviderKeyword::Start,
        emergency: false,
    };
    let (secret, at) = (secret(ID_SECRET), Timestamp::now());
    let keys = (&secret, &vault(&[1]));
    let done = on_inbound_text(&mut app(pool).await, keys, &msg, at).await;
    assert_eq!(done, Ok(Outcome::Resubscribed));
}

/// CON-022, PRIV-024 (L-1289, D-7672): an opt-out in the portal and a later START, whose listing is
/// gone, keep v1 from being retired until `rotate-keys` has filed both under v2, once; the same two
/// events of a phone no contact holds need nothing and hold nothing back.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1289_opt_out_events_are_filed_once_and_hold_their_version_until_then(pool: PgPool) {
    let dir = Dir::new("events");
    let her = seed(&pool, &dir.url(), &PHONES[..1]).await[0];
    let (v1, v2) = (vault(&[1]), vault(&[2, 1]));
    let portal = (RevokeChannel::Portal, "portal");
    let at: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    let listed = suppress(&mut app(&pool).await, &v1, PHONES[1], portal, at).await;
    assert_eq!(listed, Ok(true));
    start(&pool, her, PHONES[0]).await;
    start(&pool, Uuid::new_v4(), PHONES[1]).await;
    let mut conn = app(&pool).await;
    while rotate_batch(&mut conn, &v2, 10).await.expect("contacts") > 0 {}
    while rotate_business_batch(&mut conn, &v2, 10)
        .await
        .expect("staff")
        > 0
    {}
    let both = || pairs(&[2, 1], Some(&dir.url()));
    let retire = ["retire-index-version", "1"];
    let (done, out) = command(&pool, both(), &retire).await;
    let refused = done.expect_err("still needed");
    assert!(
        out.is_empty() && refused.starts_with("2 rows") && refused.contains("rotate-keys"),
        "{refused}"
    );
    assert_eq!(retired(&pool).await, 0);
    for moved in [2, 0] {
        let (done, out) = command(&pool, both(), &["rotate-keys"]).await;
        assert_eq!(done, Ok(()), "{out}");
        let line = format!("opt-out events: {moved} moved, 0 skipped");
        assert!(out.lines().any(|l| l == line), "{out}");
        assert_eq!(filed(&pool).await, ["2", "2"]);
    }
    let (done, _) = command(&pool, both(), &retire).await;
    assert_eq!(done, Ok(()));
}

/// CON-022, PRIV-024 (L-1289, D-7672): the events are filed before the contact batch, which removes
/// the digests of a version off the list, so even a run after v1 was dropped too early loses none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1289_events_are_filed_before_the_old_digests_go(pool: PgPool) {
    let dir = Dir::new("early");
    let ids = seed(&pool, &dir.url(), &PHONES[..1]).await;
    start(&pool, ids[0], PHONES[0]).await;
    let mut early = pairs(&[2, 1], Some(&dir.url()));
    early[1].1 = keys(&[2]).1;
    let (done, out) = command(&pool, early, &["rotate-keys"]).await;
    assert_eq!(done, Ok(()), "{out}");
    assert!(
        out.starts_with("opt-out events: 2 moved, 0 skipped\n"),
        "{out}"
    );
    assert_eq!(digest_versions(&pool, &ids).await, [[2]]);
    assert_eq!(filed(&pool).await, ["2", "2"]);
}
