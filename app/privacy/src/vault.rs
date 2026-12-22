//! The contact vault: sealing, the blind index, audited reads, key rotation and the read-rate alarm (PRIV-001 to PRIV-004, PRIV-024, SEC-047).
//!
//! Each contact field is sealed on its own with AES-GCM (256-bit key) under the active `VAULT_KEY`, a
//! fresh random 96-bit nonce from the OS source and associated data naming the table, column, row
//! and key version, so a sealed value moved to another row or column never opens (PRIV-002,
//! PRIV-024). The phone is found by an HMAC-SHA256 digest under a key derived per purpose from
//! `VAULT_INDEX_KEY` (`homeowner-phone|v1`), never by its plaintext (postgres brain P12). Every key
//! version stays readable, so rows sealed under v1 open while v2 is active and [`rotate_batch`]
//! moves them over (PRIV-024). Every plaintext read writes one `ops.audit_log` row per field in
//! the read's own transaction and counts toward the hourly SEC-047 check, [`check_read_rates`].
//! A homeowner's stated names (`privacy.stated_name`, D-1752) are sealed the same way, their
//! associated data naming that table and the contact, found by a `stated-name|vN` digest, and
//! moved to the active versions by [`rotate_batch`] too.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use aes_gcm::aead::{Aead, Generate, Nonce, Payload};
use aes_gcm::{Aes256Gcm, Key};
use askhava_ops::api::{Actor, AuditEntry, Change, NewAlert, Severity, audit, raise_alert};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use secrecy::{ExposeSecret, SecretString};
use sha2::Sha256;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};
use zeroize::Zeroizing;

use crate::models::{
    ContactDetails, Field, GRANTS, Grant, IndexPurpose, NewContact, Purpose, Reader, VaultError,
    normalize_phone,
};

/// A read count above this multiple of its 14-day hourly baseline raises a High alert (SEC-047).
pub const RATE_MULTIPLE: f64 = 3.0;
/// The baseline window in hours: 14 days (SEC-047).
pub const BASELINE_HOURS: f64 = 336.0;
/// The least baseline used, in reads per hour, so a reader's first few reads in a quiet fortnight
/// are not a spike; a burst above three reads in one hour still alerts (SEC-047, D-750).
pub const BASELINE_FLOOR: f64 = 1.0;

const NONCE_LEN: usize = 12;
const VERSION_LEN: usize = 2;
/// The alert raised for a read whose reader, purpose or field is not a grant (SEC-047).
pub(crate) const UNREGISTERED_ALERT: &str = "privacy.vault_read_unregistered";
/// The alert raised for an hour's reads above three times their baseline (SEC-047).
const SPIKE_ALERT: &str = "privacy.vault_read_spike";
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

/// Parses `<version>:<base64>` entries, each a distinct version from 1 and a 32-byte key.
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
        if version == 0 || keys.insert(version, Zeroizing::new(key)).is_some() {
            return Err(VaultError::Keys("bad or repeated version"));
        }
    }
    Ok(keys)
}

/// Any database failure, its message dropped (PRIV-016).
pub(crate) fn db_err(_: sqlx::Error) -> VaultError {
    VaultError::Database
}

/// A unique violation on the blind index is another contact taking the same phone in a race with
/// this one; anything else is a database failure (PRIV-002, D-752).
fn index_err(error: sqlx::Error) -> VaultError {
    match error {
        sqlx::Error::Database(e) if e.is_unique_violation() => VaultError::PhoneTaken,
        _ => VaultError::Database,
    }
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

/// Locks `contact`'s row until the caller's transaction ends, so two replacements of her address
/// take turns (D-7605).
pub(crate) async fn lock_contact(db: &mut PgConnection, contact: Uuid) -> Result<(), VaultError> {
    sqlx::query_scalar!(
        "SELECT id FROM privacy.contact WHERE id = $1 FOR NO KEY UPDATE",
        contact
    )
    .fetch_optional(db)
    .await
    .map(drop)
    .map_err(db_err)
}

/// PICK-018, SEC-037, D-7605: whether [`store_shared_email`] of `email` would replace a different
/// address in `contact`'s vault `email` field; `false` when it is empty or the same in any letter
/// case. Her contact row stays locked until the caller's transaction ends. The old address is
/// compared here and never leaves; one this vault can't open counts as different.
///
/// # Errors
/// [`VaultError::Database`].
pub async fn replaces_shared_email(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    email: &SecretString,
) -> Result<bool, VaultError> {
    lock_contact(db, contact).await?;
    let held = sqlx::query_scalar!("SELECT email FROM privacy.contact WHERE id = $1", contact)
        .fetch_optional(db)
        .await
        .map_err(db_err)?
        .flatten();
    let same = |old: SecretString| {
        let new = email.expose_secret();
        old.expose_secret().eq_ignore_ascii_case(new)
    };
    let column = Field::Email.column();
    Ok(held.is_some_and(|old| !vault.open(column, contact, &old).is_ok_and(same)))
}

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

/// Replaces contact `id`'s phone digests with one per configured index key version (D-4418).
async fn index_phone(
    db: &mut PgConnection,
    vault: &Vault,
    id: Uuid,
    phone: &str,
) -> Result<(), VaultError> {
    let purpose = IndexPurpose::HomeownerPhone;
    let (versions, digests) = digest_rows(vault.blind_index(purpose, phone));
    sqlx::query!(
        "DELETE FROM privacy.contact_index WHERE contact_id = $1 AND purpose = $2",
        id,
        purpose.label()
    )
    .execute(&mut *db)
    .await
    .map_err(db_err)?;
    sqlx::query!(
        "INSERT INTO privacy.contact_index (purpose, key_version, digest, contact_id) SELECT $1, k.v, k.d, $4 FROM unnest($2::int4[], $3::bytea[]) AS k(v, d)",
        purpose.label(), &versions, &digests, id,
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(index_err)
}

/// The contact whose phone is `phone`, looked up by its digest under every index key version, so
/// a number indexed under v1 is still found while v2 is active (PRIV-024). Reads no plaintext.
///
/// # Errors
///
/// [`VaultError::BadPhone`] or [`VaultError::Database`].
pub async fn find_by_phone(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
) -> Result<Option<Uuid>, VaultError> {
    let phone = normalize_phone(phone)?;
    let (versions, digests) = digest_rows(vault.blind_index(IndexPurpose::HomeownerPhone, &phone));
    sqlx::query_scalar!(
        "SELECT i.contact_id FROM privacy.contact_index i \
         JOIN unnest($2::int4[], $3::bytea[]) AS k(v, d) ON i.key_version = k.v AND i.digest = k.d \
         WHERE i.purpose = $1 LIMIT 1",
        IndexPurpose::HomeownerPhone.label(),
        &versions,
        &digests,
    )
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

/// Every reader and purpose's `vault_read.<reader>.<purpose>` code name, built once, so a refusal's
/// alert can name both in its `'static` subject kind (SEC-047, D-752).
static READ_NAMES: LazyLock<Vec<(Reader, Purpose, String)>> = LazyLock::new(|| {
    Reader::ALL
        .into_iter()
        .flat_map(|r| {
            Purpose::ALL
                .into_iter()
                .map(move |p| (r, p, format!("vault_read.{}.{}", r.label(), p.label())))
        })
        .collect()
});

/// The `vault_read.<reader>.<purpose>` code name of `reader` and `purpose` (SEC-047).
fn read_name(reader: Reader, purpose: Purpose) -> &'static str {
    READ_NAMES
        .iter()
        .find(|(r, p, _)| *r == reader && *p == purpose)
        .map_or(UNREGISTERED_ALERT, |(.., name)| name.as_str())
}

/// Whether `db` is inside a transaction, whether sqlx opened it or a raw `BEGIN` did: sqlx's own
/// depth counter is checked first, then the server's state. A transaction-local setting made by
/// one statement outlives it only inside a transaction block; outside one, each statement is its
/// own transaction and the setting is gone by the next. No error is raised, so the probe adds
/// nothing to the server log. The one probe for the vault reads and `photos::open_link`, whose
/// audit a caller's later rollback could otherwise undo (PRIV-003, SEC-047, D-753, D-1838).
///
/// # Errors
///
/// The database error of either probe statement.
pub(crate) async fn in_transaction(db: &mut PgConnection) -> Result<bool, sqlx::Error> {
    if db.is_in_transaction() {
        return Ok(true);
    }
    sqlx::query_scalar!("SELECT set_config('askhava.vault_probe', 'open', true)")
        .fetch_one(&mut *db)
        .await?;
    sqlx::query_scalar!(
        r#"SELECT coalesce(current_setting('askhava.vault_probe', true), '') = 'open' AS "open!""#
    )
    .fetch_one(&mut *db)
    .await
}

/// Fails with [`VaultError::InTransaction`] when `db` is inside a transaction ([`in_transaction`]),
/// so a caller's later rollback cannot undo a read's audit rows or a refusal's alert (PRIV-003,
/// SEC-047, D-753).
pub(crate) async fn ensure_bare(db: &mut PgConnection) -> Result<(), VaultError> {
    if in_transaction(db).await.map_err(db_err)? {
        return Err(VaultError::InTransaction);
    }
    Ok(())
}

/// Refuses a read of contact `id` that matches no grant and raises a High alert at once, its
/// subject kind `vault_read.<reader>.<purpose>` and its subject the contact (SEC-047, D-752). The
/// alert commits on its own: a connection inside a transaction, whose rollback could undo it, is
/// refused first (D-753).
///
/// # Errors
///
/// [`VaultError::UnregisteredPurpose`], or [`VaultError::InTransaction`], or
/// [`VaultError::Audit`] if the alert failed.
pub(crate) async fn refuse(
    db: &mut PgConnection,
    (reader, purpose): (Reader, Purpose),
    id: Uuid,
) -> Result<ContactDetails, VaultError> {
    ensure_bare(db).await?;
    let alert = NewAlert {
        kind: UNREGISTERED_ALERT,
        severity: Severity::High,
        subject: Some((read_name(reader, purpose), id)),
    };
    raise_alert(db, &alert)
        .await
        .map_err(|_| VaultError::Audit)?;
    Err(VaultError::UnregisteredPurpose)
}

/// Reads `fields` of contact `id` under `grant`: one audit row per field naming the reader and
/// purpose (the grant's action), one more naming the pick when `pick` is a release's, and the read
/// counted for SEC-047, all in one transaction that commits before any plaintext is returned
/// (PRIV-003, PRIV-004, SEC-030). Refused on a connection already in a transaction, whose later
/// rollback would undo the audit rows after the plaintext left (D-752, D-753).
///
/// # Errors
///
/// [`VaultError::InTransaction`], [`VaultError::NotFound`], [`VaultError::Sealed`],
/// [`VaultError::Audit`] or [`VaultError::Database`].
pub(crate) async fn read(
    db: &mut PgConnection,
    vault: &Vault,
    (grant, actor, pick): (&Grant, Actor, Option<Uuid>),
    id: Uuid,
    fields: &[Field],
) -> Result<ContactDetails, VaultError> {
    ensure_bare(db).await?;
    read_audited(db, vault, (grant, actor, pick), id, fields).await
}

/// [`read`] without the bare-connection check, for a read whose plaintext never leaves `privacy`
/// (`read_inbound_for`, D-1752): on a connection inside a transaction its audit rows and count go
/// in a savepoint, so they commit or roll back with the caller's transaction (PRIV-003, SEC-047).
///
/// # Errors
///
/// As [`read`], without [`VaultError::InTransaction`].
pub(crate) async fn read_audited(
    db: &mut PgConnection,
    vault: &Vault,
    (grant, actor, pick): (&Grant, Actor, Option<Uuid>),
    id: Uuid,
    fields: &[Field],
) -> Result<ContactDetails, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let details = open_row(&mut tx, vault, id, fields, false).await?;
    audit_read(&mut tx, (grant, actor), id, fields).await?;
    if let Some(pick) = pick {
        let entry = AuditEntry {
            actor,
            action: grant.action,
            subject_kind: "picks.pick",
            subject_id: pick,
            change: Change::Action,
        };
        audit(&mut tx, &entry)
            .await
            .map_err(|_| VaultError::Audit)?;
    }
    tx.commit().await.map_err(db_err)?;
    Ok(details)
}

/// Opens `fields` of contact `id`; with `lock`, the row is locked for the transaction, which only
/// [`rotate_batch`]'s re-seal needs.
async fn open_row(
    db: &mut PgConnection,
    vault: &Vault,
    id: Uuid,
    fields: &[Field],
    lock: bool,
) -> Result<ContactDetails, VaultError> {
    let sealed = if lock {
        sqlx::query!(
            "SELECT name, phone, email, address, onsite_contact FROM privacy.contact WHERE id = $1 FOR UPDATE",
            id,
        )
        .fetch_optional(db)
        .await
        .map(|r| r.map(|r| [r.name, r.phone, r.email, r.address, r.onsite_contact]))
    } else {
        sqlx::query!(
            "SELECT name, phone, email, address, onsite_contact FROM privacy.contact WHERE id = $1",
            id,
        )
        .fetch_optional(db)
        .await
        .map(|r| r.map(|r| [r.name, r.phone, r.email, r.address, r.onsite_contact]))
    }
    .map_err(db_err)?
    .ok_or(VaultError::NotFound)?;
    let mut details = ContactDetails {
        id,
        ..ContactDetails::default()
    };
    for (field, value) in Field::ALL.into_iter().zip(sealed) {
        if let (true, Some(value)) = (fields.contains(&field), value) {
            *details.slot(field) = Some(vault.open(field.column(), id, &value)?);
        }
    }
    Ok(details)
}

/// Writes one audit row per field read and adds the read to this hour's count (PRIV-003, SEC-047).
async fn audit_read(
    db: &mut PgConnection,
    (grant, actor): (&Grant, Actor),
    id: Uuid,
    fields: &[Field],
) -> Result<(), VaultError> {
    for field in fields {
        let entry = AuditEntry {
            actor,
            action: grant.action,
            subject_kind: "privacy.contact",
            subject_id: id,
            change: Change::Field(field.column()),
        };
        audit(db, &entry).await.map_err(|_| VaultError::Audit)?;
    }
    count_read(db, grant.action).await
}

/// Adds one read to `action`'s count for this UTC hour (SEC-047, D-750).
pub(crate) async fn count_read(db: &mut PgConnection, action: &str) -> Result<(), VaultError> {
    sqlx::query!(
        "INSERT INTO privacy.read_count (hour, action, reads) VALUES (date_trunc('hour', now(), 'UTC'), $1, 1) \
         ON CONFLICT (action, hour) DO UPDATE SET reads = privacy.read_count.reads + 1",
        action,
    )
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// The grant `privacy` reads under for `purpose`.
pub(crate) fn own_grant(purpose: Purpose) -> &'static Grant {
    GRANTS
        .iter()
        .find(|g| g.reader == Reader::Privacy && g.purpose == purpose)
        .unwrap_or_else(|| unreachable!())
}

/// Re-seals up to `limit` contacts still under an older `VAULT_KEY` version, or with a phone whose
/// `homeowner-phone` digests miss a configured `VAULT_INDEX_KEY` version or include a dropped one,
/// rebuilding each phone digest under every configured version (D-4418); returns how many it moved.
/// Only the phone digest is selected, as it is the only one [`reseal`] rebuilds, so a stale digest
/// of another purpose never makes a batch that never ends (D-753). Run it until it returns 0: both
/// versions stay readable throughout (PRIV-024). Each move is its own transaction and audits its
/// plaintext read as `privacy`'s rotation (PRIV-003). Stated names (D-1752), then her conversation
/// and update addresses (L-1355, D-7422), under an older version follow, up to `limit` more each.
///
/// PRIV-024's order for an index key: add the new version, run this until 0 (every phone contact
/// then holds one digest per configured version), and only then drop the old one, which a later
/// run removes; a phone-less contact is never selected for a stale digest (nothing rebuilds it).
///
/// # Errors
///
/// [`VaultError::Sealed`], [`VaultError::Audit`] or [`VaultError::Database`].
pub async fn rotate_batch(
    db: &mut PgConnection,
    vault: &Vault,
    limit: i64,
) -> Result<u64, VaultError> {
    let ids = sqlx::query_scalar!(
        "SELECT c.id FROM privacy.contact c WHERE c.oldest_key_version < $1 \
         OR (c.phone IS NOT NULL AND ( \
           EXISTS (SELECT 1 FROM privacy.contact_index i WHERE i.contact_id = c.id \
             AND i.purpose = $4 AND i.key_version <> ALL($2::int4[])) \
           OR EXISTS (SELECT 1 FROM unnest($2::int4[]) AS k(v) WHERE NOT EXISTS ( \
             SELECT 1 FROM privacy.contact_index i WHERE i.contact_id = c.id \
             AND i.purpose = $4 AND i.key_version = k.v)))) \
         ORDER BY c.id LIMIT $3",
        i32::from(vault.seal_version()),
        &vault.index_versions_sql(),
        limit,
        IndexPurpose::HomeownerPhone.label(),
    )
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    for id in &ids {
        let mut tx = db.begin().await.map_err(db_err)?;
        let details = open_row(&mut tx, vault, *id, &Field::ALL, true).await?;
        audit_read(
            &mut tx,
            (own_grant(Purpose::Rotation), Actor::System),
            *id,
            &Field::ALL,
        )
        .await?;
        reseal(&mut tx, vault, details).await?;
        tx.commit().await.map_err(db_err)?;
    }
    let stated = rotate_stated(db, vault, limit).await?;
    let emails = rotate_emails(db, vault, limit).await?;
    Ok(ids.len() as u64 + stated + emails)
}

/// Re-seals up to `limit` stated names still under an older `VAULT_KEY` or `VAULT_INDEX_KEY`
/// version, each in its own transaction: the row is deleted and written again under the active
/// versions with its ID and time (the app role has no UPDATE on it), and the read is audited and
/// counted as `privacy`'s rotation (AI-020, PRIV-003, PRIV-024, D-1752). If the contact already
/// holds the same name under the active digest (stated again after the key change), the old row
/// is still deleted and the re-insert adds nothing (D-2089).
async fn rotate_stated(
    db: &mut PgConnection,
    vault: &Vault,
    limit: i64,
) -> Result<u64, VaultError> {
    let mut moved = 0;
    loop {
        let remaining = limit - moved;
        let ids = sqlx::query_scalar!(
            "SELECT id FROM privacy.stated_name WHERE key_version < $1 OR index_version < $2 \
             ORDER BY id LIMIT $3",
            i32::from(vault.seal_version()),
            i32::from(vault.index_version()),
            remaining,
        )
        .fetch_all(&mut *db)
        .await
        .map_err(db_err)?;
        let full = i64::try_from(ids.len()) == Ok(remaining);
        for id in ids {
            if rotate_one_stated(db, vault, id).await? {
                moved += 1;
            }
        }
        // A full selection may hide more work if erasure won a race (L-0923).
        if !full || moved == limit {
            return u64::try_from(moved).map_err(|_| VaultError::Database);
        }
    }
}

/// A name erased after selection needs neither a move nor a read audit.
async fn rotate_one_stated(
    db: &mut PgConnection,
    vault: &Vault,
    id: Uuid,
) -> Result<bool, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let Some(row) = sqlx::query!(
        "DELETE FROM privacy.stated_name WHERE id = $1 RETURNING contact_id, name, created_at",
        id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    else {
        tx.rollback().await.map_err(db_err)?;
        return Ok(false);
    };
    let word = vault.open_stated(row.contact_id, &row.name)?;
    audit_rotation(&mut tx, id).await?;
    let sealed = vault.seal_stated(row.contact_id, word.expose_secret())?;
    let (index_version, digest) = vault.stated_digest(word.expose_secret())?;
    sqlx::query!(
        "INSERT INTO privacy.stated_name (id, contact_id, name, key_version, digest, index_version, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (contact_id, digest) DO NOTHING",
        id, row.contact_id, sealed, i32::from(vault.seal_version()), &digest[..],
        i32::from(index_version), row.created_at,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(true)
}

/// Audits and counts the rotation's read of stated name `id` (PRIV-003, SEC-047, D-1752).
async fn audit_rotation(db: &mut PgConnection, id: Uuid) -> Result<(), VaultError> {
    audit_rotation_of(db, (STATED_TABLE, "name"), id).await
}

/// Audits and counts the rotation's read of field `field` of row `id` of `table` (PRIV-003,
/// SEC-047): the field's name only, never the value.
async fn audit_rotation_of(
    db: &mut PgConnection,
    (table, field): (&'static str, &'static str),
    id: Uuid,
) -> Result<(), VaultError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action: own_grant(Purpose::Rotation).action,
        subject_kind: table,
        subject_id: id,
        change: Change::Field(field),
    };
    audit(db, &entry).await.map_err(|_| VaultError::Audit)?;
    count_read(db, entry.action).await
}

/// A typed-address table whose `email` is sealed like a stated name, keyed by its own row ID
/// (`privacy.conversation_email`, `privacy.update_email`; D-5972, D-5340).
#[derive(Debug, Clone, Copy)]
enum EmailTable {
    Conversation,
    Update,
}

impl EmailTable {
    const ALL: [Self; 2] = [Self::Conversation, Self::Update];

    const fn name(self) -> &'static str {
        match self {
            Self::Conversation => "privacy.conversation_email",
            Self::Update => "privacy.update_email",
        }
    }
}

/// PRIV-024 (L-1355, D-7422): re-seals up to `limit` rows of each typed-address table still under
/// an older `VAULT_KEY` version, each in its own transaction, in place: the row keeps its ID (the
/// seal's associated data) and every other column, and the read is audited and counted as
/// `privacy`'s rotation (PRIV-003). Returns how many it moved.
async fn rotate_emails(
    db: &mut PgConnection,
    vault: &Vault,
    limit: i64,
) -> Result<u64, VaultError> {
    let seal = i32::from(vault.seal_version());
    let mut moved = 0;
    for table in EmailTable::ALL {
        let ids = match table {
            EmailTable::Conversation => {
                sqlx::query_scalar!(
                    "SELECT id FROM privacy.conversation_email WHERE key_version < $1 \
                 ORDER BY id LIMIT $2",
                    seal,
                    limit,
                )
                .fetch_all(&mut *db)
                .await
            }
            EmailTable::Update => sqlx::query_scalar!(
                "SELECT id FROM privacy.update_email WHERE key_version < $1 ORDER BY id LIMIT $2",
                seal,
                limit,
            )
            .fetch_all(&mut *db)
            .await,
        }
        .map_err(db_err)?;
        for id in ids {
            moved += u64::from(reseal_email(db, vault, table, id).await?);
        }
    }
    Ok(moved)
}

/// Re-seals the `email` of row `id` of `table` under the active key, locked and re-checked in
/// one transaction; `false` when the row is gone or already moved (replaced or rotated meanwhile).
async fn reseal_email(
    db: &mut PgConnection,
    vault: &Vault,
    table: EmailTable,
    id: Uuid,
) -> Result<bool, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let seal = i32::from(vault.seal_version());
    let Some(sealed) = locked_email(&mut tx, table, id, seal).await? else {
        return Ok(false);
    };
    let address = vault.open_stated(id, &sealed)?;
    audit_rotation_of(&mut tx, (table.name(), "email"), id).await?;
    let again = vault.seal_stated(id, address.expose_secret())?;
    match table {
        EmailTable::Conversation => {
            sqlx::query!(
                "UPDATE privacy.conversation_email SET email = $2 WHERE id = $1",
                id,
                again,
            )
            .execute(&mut *tx)
            .await
        }
        EmailTable::Update => {
            sqlx::query!(
                "UPDATE privacy.update_email SET email = $2 WHERE id = $1",
                id,
                again,
            )
            .execute(&mut *tx)
            .await
        }
    }
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(true)
}

/// The sealed `email` of row `id` of `table`, locked `FOR UPDATE`, while it is under a version
/// below `seal`; `None` otherwise.
async fn locked_email(
    tx: &mut PgConnection,
    table: EmailTable,
    id: Uuid,
    seal: i32,
) -> Result<Option<Vec<u8>>, VaultError> {
    match table {
        EmailTable::Conversation => {
            sqlx::query_scalar!(
                "SELECT email FROM privacy.conversation_email WHERE id = $1 AND key_version < $2 \
             FOR UPDATE",
                id,
                seal,
            )
            .fetch_optional(tx)
            .await
        }
        EmailTable::Update => sqlx::query_scalar!(
            "SELECT email FROM privacy.update_email WHERE id = $1 AND key_version < $2 FOR UPDATE",
            id,
            seal,
        )
        .fetch_optional(tx)
        .await,
    }
    .map_err(db_err)
}

/// Writes `details` back sealed under the active key and re-indexes its phone.
async fn reseal(
    db: &mut PgConnection,
    vault: &Vault,
    mut details: ContactDetails,
) -> Result<(), VaultError> {
    let id = details.id;
    let mut sealed = Vec::with_capacity(Field::ALL.len());
    for field in Field::ALL {
        let value = details
            .slot(field)
            .as_ref()
            .map(|v| vault.seal(field.column(), id, v.expose_secret()));
        sealed.push(value.transpose()?);
    }
    let [name, phone, email, address, onsite] =
        <[Option<Vec<u8>>; 5]>::try_from(sealed).unwrap_or_else(|_| unreachable!());
    sqlx::query!(
        "UPDATE privacy.contact SET name = $2, phone = $3, email = $4, address = $5, onsite_contact = $6 WHERE id = $1",
        id, name, phone, email, address, onsite,
    )
    .execute(&mut *db)
    .await
    .map_err(db_err)?;
    if let Some(phone) = &details.phone {
        index_phone(db, vault, id, phone.expose_secret()).await?;
    }
    Ok(())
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

/// `digests` as the parallel version and digest arrays an `unnest` query binds (PRIV-024).
fn digest_rows(digests: Vec<(u16, [u8; 32])>) -> (Vec<i32>, Vec<Vec<u8>>) {
    digests
        .into_iter()
        .map(|(v, d)| (i32::from(v), d.to_vec()))
        .unzip()
}

/// Contact `contact`'s homeowner-phone digests as `privacy.contact_index` holds them, one per index
/// key version, highest version first (the active one once rotated, as [`Vault::blind_index`]
/// orders them); empty for a contact with no phone. Static SQL, no plaintext read, no audit row,
/// no row lock, and it may run inside the caller's transaction: these are HMAC blind indexes, not
/// contact values, so no vault-read grant applies, as for [`find_by_phone`] (PRIV-002, PRIV-024,
/// CON-035, D-4473).
///
/// # Errors
///
/// [`VaultError::Database`], also for a stored row that is not a version and a 32-byte digest.
pub async fn phone_digests(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<(u16, [u8; 32])>, VaultError> {
    let rows = sqlx::query!(
        "SELECT key_version, digest FROM privacy.contact_index \
         WHERE contact_id = $1 AND purpose = $2 ORDER BY key_version DESC",
        contact,
        IndexPurpose::HomeownerPhone.label(),
    )
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    rows.into_iter()
        .map(|r| {
            let version = u16::try_from(r.key_version).map_err(|_| VaultError::Database)?;
            let digest = <[u8; 32]>::try_from(r.digest).map_err(|_| VaultError::Database)?;
            Ok((version, digest))
        })
        .collect()
}

/// Why [`settle_index_versions`] refused the start; it names versions and a count only, never a
/// contact ID or a digest (PRIV-016, PRIV-024, D-4473).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IndexVersionsError {
    /// Contacts hold homeowner-phone digests, none under a configured `VAULT_INDEX_KEY` version: a
    /// version was dropped before [`rotate_batch`] finished under both (PRIV-024's order is add the
    /// new version, rotate until 0, then drop the old).
    #[error(
        "{count} contacts hold no homeowner-phone digest under a configured VAULT_INDEX_KEY version \
         (configured: {configured:?}); configure the dropped version again and rotate until 0 (D-4473)"
    )]
    Unindexed {
        /// The configured index key versions, ascending.
        configured: Vec<u16>,
        /// How many contacts hold homeowner-phone rows under dropped versions only.
        count: i64,
    },
    /// The index could not be read or pruned.
    #[error("the blind index could not be settled")]
    Database,
}

/// The start step run by the server and the worker after building their `Vault` (PRIV-024,
/// D-4473): refuses, deleting nothing, when any contact holds homeowner-phone digests and none
/// under a configured index key version; otherwise deletes, in one static statement and with no
/// plaintext read, the homeowner-phone rows under a version no longer configured of the contacts
/// that hold one under a configured version (a row an old process wrote during a rolling deploy).
/// `sender-dir` and `email` rows are never touched. Fails closed: a refused start texts nothing.
///
/// # Errors
///
/// [`IndexVersionsError::Unindexed`] or [`IndexVersionsError::Database`].
pub async fn settle_index_versions(
    db: &mut PgConnection,
    vault: &Vault,
) -> Result<(), IndexVersionsError> {
    let versions = vault.index_versions_sql();
    let purpose = IndexPurpose::HomeownerPhone.label();
    let mut tx = db.begin().await.map_err(|_| IndexVersionsError::Database)?;
    let count = sqlx::query_scalar!(
        r#"SELECT count(DISTINCT i.contact_id) AS "count!" FROM privacy.contact_index i
           WHERE i.purpose = $1 AND NOT EXISTS (SELECT 1 FROM privacy.contact_index j
             WHERE j.contact_id = i.contact_id AND j.purpose = $1 AND j.key_version = ANY($2::int4[]))"#,
        purpose,
        &versions,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IndexVersionsError::Database)?;
    if count > 0 {
        let configured = vault.index_versions();
        return Err(IndexVersionsError::Unindexed { configured, count });
    }
    sqlx::query!(
        "DELETE FROM privacy.contact_index i WHERE i.purpose = $1 AND i.key_version <> ALL($2::int4[]) \
         AND EXISTS (SELECT 1 FROM privacy.contact_index j WHERE j.contact_id = i.contact_id \
         AND j.purpose = $1 AND j.key_version = ANY($2::int4[]))",
        purpose,
        &versions,
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| IndexVersionsError::Database)?;
    tx.commit().await.map_err(|_| IndexVersionsError::Database)
}

/// Compares each reader-purpose count of the hour holding `hour` (rounded down to the UTC hour,
/// D-753) with its 14-day hourly baseline
/// and raises one High alert for each count above three times it (floored at
/// [`BASELINE_FLOOR`]); returns how many it raised. Safe to run twice: an hour alerts once (SEC-047).
///
/// # Errors
///
/// [`VaultError::Audit`] or [`VaultError::Database`].
pub async fn check_read_rates(db: &mut PgConnection, hour: Timestamp) -> Result<usize, VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let spikes = sqlx::query_scalar!(
        "WITH h AS (SELECT date_trunc('hour', $1::timestamptz, 'UTC') AS start) \
         UPDATE privacy.read_count c SET alerted = true FROM h WHERE c.hour = h.start AND NOT c.alerted \
         AND c.reads > $2::float8 * greatest($3::float8, (SELECT coalesce(sum(p.reads), 0) FROM privacy.read_count p \
           WHERE p.action = c.action AND p.hour >= h.start - interval '14 days' AND p.hour < h.start) / $4::float8) \
         RETURNING c.id",
        hour.to_sqlx() as _, RATE_MULTIPLE, BASELINE_FLOOR, BASELINE_HOURS,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?;
    for id in &spikes {
        let alert = NewAlert {
            kind: SPIKE_ALERT,
            severity: Severity::High,
            subject: Some(("privacy.read_count", *id)),
        };
        raise_alert(&mut tx, &alert)
            .await
            .map_err(|_| VaultError::Audit)?;
    }
    tx.commit().await.map_err(db_err)?;
    Ok(spikes.len())
}

/// TD-PICK-52 vault cases (T266, D-1761): fake data only.
#[cfg(test)]
mod shared_email_tests {
    use askhava_ops::api::export_audit;
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use secrecy::{ExposeSecret, SecretString};
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::{SHARED_AT_PICK, Vault, store_contact, store_shared_email};
    use crate::api::{Field, NewContact, Purpose, Reader, read_contact};
    use crate::models::VaultError;

    fn vault() -> Vault {
        let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
        let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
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

    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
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

    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn td_pick_52_an_unknown_contact_or_a_failed_audit_stores_nothing(pool: PgPool) {
        let (vault, mut db) = (vault(), pool.acquire().await.expect("connection"));
        let mail = s("testa.shared@example.com");
        let unknown = store_shared_email(&mut db, &vault, Uuid::from_u128(0x52), &mail).await;
        assert!(matches!(unknown, Err(VaultError::NotFound)));
        let id = contact(&mut db, &vault, "928-555-0192").await;
        // The migrator role may update the contact but write no audit row (D-3352).
        sqlx::query!("GRANT USAGE ON SCHEMA privacy TO askhava_migrator")
            .execute(&mut *db)
            .await
            .expect("usage");
        sqlx::query!("GRANT SELECT, UPDATE ON privacy.contact TO askhava_migrator")
            .execute(&mut *db)
            .await
            .expect("grant");
        sqlx::query!("SET ROLE askhava_migrator")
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
        let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
        let vault = Vault::new(&keys(&[(1, 0x71)]), &keys(&[(3, 0x83), (1, 0x81)]), &url);
        let vault = vault.expect("keys");
        assert_eq!(vault.index_versions(), [1, 3]);
        assert_eq!(vault.index_version(), 3);
    }
}
