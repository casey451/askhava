//! The contact vault: sealing, the blind index, audited reads, key rotation and the read-rate alarm (PRIV-001 to PRIV-004, PRIV-024, SEC-047).
//!
//! Each contact field is sealed on its own with AES-GCM (256-bit key) under the active `VAULT_KEY`, a
//! fresh random 96-bit nonce from the OS source and associated data naming the table, column, row
//! and key version, so a sealed value moved to another row or column never opens (PRIV-002,
//! PRIV-024). The phone is found by an HMAC-SHA256 digest under a key derived per purpose from
//! `VAULT_INDEX_KEY` (`homeowner-phone|v1`), never by its plaintext (postgres brain P12). Every key
//! version stays readable, so rows sealed under v1 open while v2 is active and [`rotate_batch`]
//! moves them over (PRIV-024). Every plaintext read handed to a reader writes one `ops.audit_log`
//! row per field in its own transaction and counts toward the SEC-047 check, [`check_read_rates`].
//! A homeowner's stated names (`privacy.stated_name`, D-1752) are sealed the same way, their
//! associated data naming that table and the contact, found by a `stated-name|vN` digest, and
//! moved to the active versions by [`rotate_batch`] too.

use std::collections::BTreeMap;

use aes_gcm::aead::{Aead, Generate, Nonce, Payload};
use aes_gcm::{Aes256Gcm, Key};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use secrecy::{ExposeSecret, SecretString};
use sha2::Sha256;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};
use zeroize::Zeroizing;

use crate::models::{Field, IndexPurpose, NewContact, VaultError, normalize_phone};

mod index;
mod owner_totp;
mod reads;
mod rotation;

use index::index_phone;
pub use index::{IndexVersionsError, find_by_phone, phone_digests, settle_index_versions};
pub use reads::{BASELINE_FLOOR, BASELINE_HOURS, RATE_MULTIPLE, check_read_rates};
pub(crate) use reads::{
    UNREGISTERED_ALERT, count_read, ensure_bare, in_transaction, own_grant, read, read_audited,
    refuse,
};
pub use rotation::rotate_batch;

const NONCE_LEN: usize = 12;
const VERSION_LEN: usize = 2;
/// The table a contact field is sealed for, named in its associated data (PRIV-002).
const CONTACT_TABLE: &str = "privacy.contact";
/// The table a stated name is sealed for, keyed by the contact (AI-020, D-1752).
const STATED_TABLE: &str = "privacy.stated_name";
/// The blind-index label of a stated name, apart from the contact purposes (PRIV-024, D-1752).
const STATED_LABEL: &str = "stated-name";

type KeyBytes = Zeroizing<[u8; 32]>;

/// The vault's keys: every version of `VAULT_KEY` and `VAULT_INDEX_KEY`, the highest active
/// (PRIV-002, PRIV-024). Built once at start-up from the host's variables; it has no `Debug`, so
/// no key can reach a log (PRIV-016).
pub struct Vault {
    seal_keys: BTreeMap<u16, Aes256Gcm>,
    index_keys: BTreeMap<u16, KeyBytes>,
}

impl Vault {
    /// Builds the vault from `VAULT_KEY` and `VAULT_INDEX_KEY`, each a comma-separated list of
    /// `<version>:<base64 of 32 bytes>` (for example `2:…,1:…` during a rotation). Both must be
    /// set, distinct, and absent from the database credential `database_url`, so a leaked
    /// credential or dump never opens the vault (PRIV-002, PRIV-024).
    ///
    /// # Errors
    ///
    /// [`VaultError::Keys`] naming what is wrong, never the value.
    pub fn new(
        vault_key: &SecretString,
        index_key: &SecretString,
        database_url: &SecretString,
    ) -> Result<Self, VaultError> {
        let seal = parse_keys(vault_key.expose_secret())?;
        let index = parse_keys(index_key.expose_secret())?;
        let url = database_url.expose_secret();
        let parts = vault_key.expose_secret().split(',');
        if parts
            .chain(index_key.expose_secret().split(','))
            .filter_map(|entry| entry.split_once(':'))
            .any(|(_, b64)| in_credential(url, b64))
        {
            return Err(VaultError::Keys("a key is inside the database credential"));
        }
        if seal.values().any(|k| index.values().any(|i| **i == **k)) {
            return Err(VaultError::Keys(
                "VAULT_KEY and VAULT_INDEX_KEY share a key",
            ));
        }
        let seal_keys = seal
            .iter()
            .map(|(v, k)| (*v, Aes256Gcm::new(&Key::<Aes256Gcm>::from(**k))))
            .collect();
        Ok(Self {
            seal_keys,
            index_keys: index,
        })
    }

    /// The active `VAULT_KEY` version, the one new values are sealed under.
    #[must_use]
    pub fn seal_version(&self) -> u16 {
        self.seal_keys
            .keys()
            .next_back()
            .copied()
            .unwrap_or_default()
    }

    /// The active `VAULT_INDEX_KEY` version.
    #[must_use]
    pub fn index_version(&self) -> u16 {
        self.index_keys
            .keys()
            .next_back()
            .copied()
            .unwrap_or_default()
    }

    /// Seals `plain` for `column` of contact `id` under the active key with a random nonce from the
    /// OS source; the result is the key version, the nonce and the ciphertext (PRIV-002, PRIV-024).
    ///
    /// # Panics
    ///
    /// When the operating system's random source fails, as no value may be sealed without it.
    pub(crate) fn seal(&self, column: &str, id: Uuid, plain: &str) -> Result<Vec<u8>, VaultError> {
        self.seal_at((CONTACT_TABLE, column), id, plain)
    }

    /// As [`Vault::seal`] for `column` of row `id` of `table` (`privacy.contact`, or
    /// `privacy.stated_name` keyed by the contact, D-1752).
    fn seal_at(
        &self,
        (table, column): (&str, &str),
        id: Uuid,
        plain: &str,
    ) -> Result<Vec<u8>, VaultError> {
        let version = self.seal_version();
        let cipher = self.seal_keys.get(&version).ok_or(VaultError::Sealed)?;
        let nonce = Nonce::<Aes256Gcm>::generate();
        let aad = associated_data((table, column), id, version);
        let payload = Payload {
            msg: plain.as_bytes(),
            aad: aad.as_bytes(),
        };
        let sealed = cipher
            .encrypt(&nonce, payload)
            .map_err(|_| VaultError::Sealed)?;
        Ok([&version.to_be_bytes()[..], &nonce[..], &sealed].concat())
    }

    /// Opens a value sealed for `column` of contact `id` under whichever key version it names.
    fn open(&self, column: &str, id: Uuid, sealed: &[u8]) -> Result<SecretString, VaultError> {
        self.open_at((CONTACT_TABLE, column), id, sealed)
    }

    /// As [`Vault::open`] for a value sealed by [`Vault::seal_at`] for the same place.
    fn open_at(
        &self,
        (table, column): (&str, &str),
        id: Uuid,
        sealed: &[u8],
    ) -> Result<SecretString, VaultError> {
        let (head, body) = sealed
            .split_at_checked(VERSION_LEN + NONCE_LEN)
            .ok_or(VaultError::Sealed)?;
        let version = u16::from_be_bytes([head[0], head[1]]);
        let cipher = self.seal_keys.get(&version).ok_or(VaultError::Sealed)?;
        let nonce =
            Nonce::<Aes256Gcm>::try_from(&head[VERSION_LEN..]).map_err(|_| VaultError::Sealed)?;
        let aad = associated_data((table, column), id, version);
        let plain = cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: body,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| VaultError::Sealed)?;
        String::from_utf8(plain)
            .map(SecretString::from)
            .map_err(|_| VaultError::Sealed)
    }

    /// Seals `plain` for row `id` of the business-contact place `table` under the active key, its
    /// associated data naming that table, column, row and version (PRIV-002, PRIV-024, D-3262).
    /// The closed [`BusinessTable`] keeps it from sealing a homeowner contact or stated name.
    pub(crate) fn seal_business(
        &self,
        table: BusinessTable,
        id: Uuid,
        plain: &str,
    ) -> Result<Vec<u8>, VaultError> {
        self.seal_at(table.place(), id, plain)
    }

    /// Opens a value [`Vault::seal_business`] sealed for row `id` of `table` (PRIV-002, D-3262).
    pub(crate) fn open_business(
        &self,
        table: BusinessTable,
        id: Uuid,
        sealed: &[u8],
    ) -> Result<SecretString, VaultError> {
        self.open_at(table.place(), id, sealed)
    }

    /// The blind-index digests of `value` for `purpose` under every index key version, the active
    /// first: HMAC-SHA256 under the key derived as HMAC(`VAULT_INDEX_KEY` vN, `<purpose>|vN`)
    /// (PRIV-024). Equality-only; it leaks which rows share a value (postgres brain P12).
    #[must_use]
    pub fn blind_index(&self, purpose: IndexPurpose, value: &str) -> Vec<(u16, [u8; 32])> {
        self.index_for(purpose.label(), value)
    }

    /// Seals the stated name `word` of `contact` under the active key, its associated data naming
    /// `privacy.stated_name`, the contact and the version (AI-020, PRIV-002, D-1752).
    pub(crate) fn seal_stated(&self, contact: Uuid, word: &str) -> Result<Vec<u8>, VaultError> {
        self.seal_at((STATED_TABLE, "name"), contact, word)
    }

    /// Opens a stated name [`Vault::seal_stated`] sealed for `contact`.
    pub(crate) fn open_stated(
        &self,
        contact: Uuid,
        sealed: &[u8],
    ) -> Result<SecretString, VaultError> {
        self.open_at((STATED_TABLE, "name"), contact, sealed)
    }

    /// Seals the typed address `plain` for row `row` of `contact` in `table` under the active key.
    /// The associated data names the table, the contact and the row, so a row pointed at another
    /// contact, or copied between the address tables, never opens (PRIV-002, D-7662).
    pub(crate) fn seal_address(
        &self,
        table: AddressTable,
        (row, contact): (Uuid, Uuid),
        plain: &str,
    ) -> Result<Vec<u8>, VaultError> {
        self.seal_at((table.name(), &address_column(contact)), row, plain)
    }

    /// Opens an address [`Vault::seal_address`] sealed for the same table, row and contact.
    pub(crate) fn open_address(
        &self,
        table: AddressTable,
        (row, contact): (Uuid, Uuid),
        sealed: &[u8],
    ) -> Result<SecretString, VaultError> {
        self.open_at((table.name(), &address_column(contact)), row, sealed)
    }

    /// The active `stated-name|vN` digest of `word` and its index key version (PRIV-024, D-1752).
    ///
    /// # Errors
    ///
    /// [`VaultError::Sealed`] if the vault holds no index key, so no digest of version 0 is ever
    /// stored (D-2090).
    pub(crate) fn stated_digest(&self, word: &str) -> Result<(u16, [u8; 32]), VaultError> {
        self.index_for(STATED_LABEL, word)
            .into_iter()
            .next()
            .ok_or(VaultError::Sealed)
    }

    /// The digests of `value` under the key derived for `label` at every index key version, the
    /// active first (PRIV-024).
    fn index_for(&self, label: &str, value: &str) -> Vec<(u16, [u8; 32])> {
        self.index_keys
            .iter()
            .rev()
            .map(|(version, master)| {
                let label = format!("{label}|v{version}");
                let derived = hmac(&master[..], label.as_bytes());
                (*version, hmac(&derived, value.as_bytes()))
            })
            .collect()
    }
}

/// The tables holding one address a homeowner typed, sealed by [`Vault::seal_address`] (PRIV-002,
/// D-5340, D-5972, D-7662).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AddressTable {
    /// `privacy.conversation_email`: typed in her own conversation.
    Conversation,
    /// `privacy.update_email`: typed for update emails.
    Update,
}

impl AddressTable {
    /// Both, in the order the key rotation takes them.
    pub(crate) const ALL: [Self; 2] = [Self::Conversation, Self::Update];

    /// The table named in the associated data and the audit row.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Conversation => "privacy.conversation_email",
            Self::Update => "privacy.update_email",
        }
    }
}

/// The `email` column of `contact`'s address, as the associated data names it.
fn address_column(contact: Uuid) -> String {
    format!("email|{contact}")
}

/// The business-contact places the vault seals, apart from the homeowner contact (D-3262): the
/// only tables [`Vault::seal_business`] and [`Vault::open_business`] reach (PRIV-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BusinessTable {
    /// `privacy.business_mailbox.address`, keyed by the mailbox ID.
    MailboxAddress,
    /// `privacy.staff_phone.number`, keyed by the line ID.
    StaffPhoneNumber,
}

impl BusinessTable {
    /// The table and column named in the associated data.
    pub(crate) const fn place(self) -> (&'static str, &'static str) {
        match self {
            Self::MailboxAddress => ("privacy.business_mailbox", "address"),
            Self::StaffPhoneNumber => ("privacy.staff_phone", "number"),
        }
    }
}

/// Whether the base64 key `b64` sits in the credential `url` as written or percent-encoded (`%2B`,
/// `%2F`, `%3D`, either case), with or without its `=` padding, in the standard or URL-safe
/// alphabet (PRIV-002, D-752).
fn in_credential(url: &str, b64: &str) -> bool {
    let decoded = percent_decode(url);
    let bare = b64.trim().trim_end_matches('=');
    let url_safe = bare.replace('+', "-").replace('/', "_");
    [url, decoded.as_str()]
        .iter()
        .any(|u| u.contains(bare) || u.contains(url_safe.as_str()))
}

/// `s` with every `%` and two hex digits replaced by the byte they name; kept zeroized, as it may
/// hold the database password.
fn percent_decode(s: &str) -> Zeroizing<String> {
    let bytes = s.as_bytes();
    let mut out = Zeroizing::new(Vec::with_capacity(bytes.len()));
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .filter(|h| h.iter().all(u8::is_ascii_hexdigit))
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    Zeroizing::new(String::from_utf8_lossy(&out).into_owned())
}

/// HMAC-SHA256 of `msg` under `key`.
fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).unwrap_or_else(|_| unreachable!());
    mac.update(msg);
    mac.finalize().into_bytes().into()
}

/// The associated data binding a sealed value to its place and key version (PRIV-002, PRIV-024).
fn associated_data((table, column): (&str, &str), id: Uuid, version: u16) -> String {
    format!("{table}|{column}|{id}|v{version}")
}

/// The highest key version: the tables keep versions as `smallint`, so a higher one would seal
/// values and then fail at every write (PRIV-024, Hermes L-2321).
const KEY_VERSION_MAX: u16 = i16::MAX.unsigned_abs();

/// Parses `<version>:<base64>` entries, each a distinct version from 1 to [`KEY_VERSION_MAX`] and a
/// 32-byte key.
fn parse_keys(value: &str) -> Result<BTreeMap<u16, KeyBytes>, VaultError> {
    let mut keys = BTreeMap::new();
    for entry in value.split(',').map(str::trim) {
        let (version, b64) = entry
            .split_once(':')
            .ok_or(VaultError::Keys("not <version>:<base64>"))?;
        let version: u16 = version
            .parse()
            .map_err(|_| VaultError::Keys("bad version"))?;
        let bytes = Zeroizing::new(
            STANDARD
                .decode(b64)
                .map_err(|_| VaultError::Keys("bad base64"))?,
        );
        let key: [u8; 32] = bytes[..]
            .try_into()
            .map_err(|_| VaultError::Keys("not 32 bytes"))?;
        if version == 0
            || version > KEY_VERSION_MAX
            || keys.insert(version, Zeroizing::new(key)).is_some()
        {
            return Err(VaultError::Keys("bad or repeated version"));
        }
    }
    Ok(keys)
}

/// Any database failure, its message dropped (PRIV-016).
pub(crate) fn db_err(_: sqlx::Error) -> VaultError {
    VaultError::Database
}

/// Stores a new contact, every field sealed and the phone blind-indexed, and audits the creation;
/// returns its ID (PRIV-001, PRIV-002).
///
/// # Errors
///
/// [`VaultError::BadPhone`], [`VaultError::PhoneTaken`], [`VaultError::Audit`] or
/// [`VaultError::Database`]; nothing is stored then.
pub async fn store_contact(
    db: &mut PgConnection,
    vault: &Vault,
    new: &NewContact,
) -> Result<Uuid, VaultError> {
    let phone = new
        .phone
        .as_ref()
        .map(|p| normalize_phone(p.expose_secret()))
        .transpose()?;
    if let Some(phone) = &phone
        && find_by_phone(db, vault, phone).await?.is_some()
    {
        return Err(VaultError::PhoneTaken);
    }
    let mut tx = db.begin().await.map_err(db_err)?;
    let id = sqlx::query_scalar!(r#"SELECT gen_random_uuid() AS "id!""#)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
    let seal = |f: Field, v: Option<&str>| v.map(|v| vault.seal(f.column(), id, v)).transpose();
    let get = |s: &Option<SecretString>| s.as_ref().map(|s| s.expose_secret().to_owned());
    let name = seal(Field::Name, get(&new.name).as_deref())?;
    let phone_sealed = seal(Field::Phone, phone.as_deref())?;
    let email = seal(Field::Email, get(&new.email).as_deref())?;
    let address = seal(Field::Address, get(&new.address).as_deref())?;
    let onsite = seal(Field::OnsiteContact, get(&new.onsite_contact).as_deref())?;
    sqlx::query!(
        "INSERT INTO privacy.contact (id, name, phone, email, address, onsite_contact) VALUES ($1, $2, $3, $4, $5, $6)",
        id, name, phone_sealed, email, address, onsite,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if let Some(phone) = &phone {
        index_phone(&mut tx, vault, id, phone).await?;
    }
    let entry = AuditEntry {
        actor: Actor::System,
        action: "contact_created",
        subject_kind: "privacy.contact",
        subject_id: id,
        change: Change::Action,
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| VaultError::Audit)?;
    tx.commit().await.map_err(db_err)?;
    Ok(id)
}

/// The audit action of [`store_shared_email`]: the email was shared at the pick (PICK-018).
pub const SHARED_AT_PICK: &str = "shared_at_pick";

/// Seals `email`, the address the homeowner chose to share at the page pick, into contact
/// `contact`'s vault `email` field under the active key version, bound to that contact and column,
/// replacing any earlier one for every job of that contact (D-3459), with one [`SHARED_AT_PICK`]
/// audit row naming her as the actor and the `email` field (PICK-018, PICK-042, PRIV-001 to
/// PRIV-003; T266, D-1761). One transaction (a
/// savepoint inside the caller's, so the page pick's rollback takes it too); nothing is read,
/// returned, indexed or logged.
///
/// # Errors
/// [`VaultError::NotFound`] for an unknown contact (nothing changed, no audit row);
/// [`VaultError::Sealed`]; [`VaultError::Audit`] when the audit row cannot be written (the update
/// is rolled back); [`VaultError::Database`].
pub async fn store_shared_email(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    email: &SecretString,
) -> Result<(), VaultError> {
    let sealed = vault.seal(Field::Email.column(), contact, email.expose_secret())?;
    let mut tx = db.begin().await.map_err(db_err)?;
    let updated = sqlx::query!(
        "UPDATE privacy.contact SET email = $2 WHERE id = $1",
        contact,
        sealed
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?
    .rows_affected();
    if updated == 0 {
        return Err(VaultError::NotFound);
    }
    let entry = AuditEntry {
        actor: Actor::Homeowner(contact),
        action: SHARED_AT_PICK,
        subject_kind: "privacy.contact",
        subject_id: contact,
        change: Change::Field("email"),
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| VaultError::Audit)?;
    tx.commit().await.map_err(db_err)
}

/// The configured index key versions (PRIV-024, D-4418).
impl Vault {
    /// Every configured `VAULT_INDEX_KEY` version, ascending, read from the vault's own key map:
    /// the versions a homeowner-phone digest is kept under and the ones a held
    /// `messaging.suppression` row must be under for the process to start (PRIV-024, D-4418).
    #[must_use]
    pub fn index_versions(&self) -> Vec<u16> {
        self.index_keys.keys().copied().collect()
    }

    /// [`Vault::index_versions`] as the `int4` array a query binds.
    fn index_versions_sql(&self) -> Vec<i32> {
        self.index_keys.keys().map(|v| i32::from(*v)).collect()
    }
}

/// TD-PICK-52 vault cases (T266, D-1761): fake data only.
impl Vault {
    /// Opens contact `contact`'s sealed `email` field, for `replaces_shared_email`'s comparison
    /// only (D-7605): the caller keeps the address inside `privacy`.
    pub(crate) fn open_email(
        &self,
        contact: Uuid,
        sealed: &[u8],
    ) -> Result<SecretString, VaultError> {
        self.open(Field::Email.column(), contact, sealed)
    }
}

#[cfg(test)]
mod shared_email_tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use laftly_ops::api::export_audit;
    use secrecy::{ExposeSecret, SecretString};
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::{SHARED_AT_PICK, Vault, store_contact, store_shared_email};
    use crate::api::{Field, NewContact, Purpose, Reader, read_contact};
    use crate::models::VaultError;

    fn vault() -> Vault {
        let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
        let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
        Vault::new(&key(0x52), &key(0x62), &url).expect("keys")
    }

    fn s(v: &str) -> SecretString {
        SecretString::from(v.to_owned())
    }

    async fn contact(db: &mut PgConnection, vault: &Vault, phone: &str) -> Uuid {
        let new = NewContact {
            phone: Some(s(phone)),
            ..NewContact::default()
        };
        store_contact(db, vault, &new).await.expect("store")
    }

    async fn shared(db: &mut PgConnection) -> Vec<(String, Uuid, Option<String>)> {
        let rows = export_audit(db, 0, 1000).await.expect("export");
        rows.into_iter()
            .filter(|r| r.action == SHARED_AT_PICK)
            .map(|r| (r.actor_kind, r.subject_id, r.field))
            .collect()
    }

    async fn email(db: &mut PgConnection, vault: &Vault, id: Uuid) -> Option<String> {
        let gate = (Reader::Messaging, Purpose::Send);
        let read = read_contact(db, vault, gate, id, &[Field::Email]).await;
        read.expect("read")
            .email
            .map(|e| e.expose_secret().to_owned())
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_pick_52_the_email_is_sealed_in_her_contact_with_one_row(pool: PgPool) {
        let (vault, mut db) = (vault(), pool.acquire().await.expect("connection"));
        let id = contact(&mut db, &vault, "928-555-0191").await;
        let mail = s("testa.shared@example.com");
        store_shared_email(&mut db, &vault, id, &mail)
            .await
            .expect("store");
        let raw = sqlx::query_scalar!("SELECT email FROM privacy.contact WHERE id = $1", id)
            .fetch_one(&mut *db)
            .await
            .expect("raw")
            .expect("sealed");
        assert!(!String::from_utf8_lossy(&raw).contains("testa.shared"));
        let want = ("homeowner".to_owned(), id, Some("email".to_owned()));
        assert_eq!(shared(&mut db).await, [want]);
        let got = email(&mut db, &vault, id).await;
        assert_eq!(got.as_deref(), Some("testa.shared@example.com"));
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_pick_52_an_unknown_contact_or_a_failed_audit_stores_nothing(pool: PgPool) {
        let (vault, mut db) = (vault(), pool.acquire().await.expect("connection"));
        let mail = s("testa.shared@example.com");
        let unknown = store_shared_email(&mut db, &vault, Uuid::from_u128(0x52), &mail).await;
        assert!(matches!(unknown, Err(VaultError::NotFound)));
        let id = contact(&mut db, &vault, "928-555-0192").await;
        // The migrator role may update the contact but write no audit row (D-3352).
        sqlx::query!("GRANT USAGE ON SCHEMA privacy TO laftly_migrator")
            .execute(&mut *db)
            .await
            .expect("usage");
        sqlx::query!("GRANT SELECT, UPDATE ON privacy.contact TO laftly_migrator")
            .execute(&mut *db)
            .await
            .expect("grant");
        sqlx::query!("SET ROLE laftly_migrator")
            .execute(&mut *db)
            .await
            .expect("role");
        let failed = store_shared_email(&mut db, &vault, id, &mail).await;
        assert!(matches!(failed, Err(VaultError::Audit)));
        sqlx::query!("RESET ROLE")
            .execute(&mut *db)
            .await
            .expect("reset");
        assert!(shared(&mut db).await.is_empty());
        assert_eq!(email(&mut db, &vault, id).await, None);
        sqlx::query!("SET default_transaction_read_only = on")
            .execute(&mut *db)
            .await
            .expect("read only");
        let broken = store_shared_email(&mut db, &vault, id, &mail).await;
        assert!(matches!(broken, Err(VaultError::Database)));
    }
}

/// [`Vault::index_versions`] reads the configured index key versions, ascending (PRIV-024,
/// D-4418): fake keys only.
#[cfg(test)]
mod index_versions_tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use secrecy::SecretString;

    use super::Vault;

    fn keys(entries: &[(u16, u8)]) -> SecretString {
        let list: Vec<String> = entries
            .iter()
            .map(|(v, b)| format!("{v}:{}", STANDARD.encode([*b; 32])))
            .collect();
        SecretString::from(list.join(","))
    }

    #[test]
    fn the_configured_index_versions_come_ascending() {
        let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
        let vault = Vault::new(&keys(&[(1, 0x71)]), &keys(&[(3, 0x83), (1, 0x81)]), &url);
        let vault = vault.expect("keys");
        assert_eq!(vault.index_versions(), [1, 3]);
        assert_eq!(vault.index_version(), 3);
    }
}
