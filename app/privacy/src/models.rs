//! The vault's vocabulary: contact fields, readers, purposes and the read grants (PRIV-001, PRIV-004, SEC-047).
//!
//! A plaintext read names its reader and purpose; the pair must be one of [`GRANTS`], the readers
//! of `docs/architecture.md` section 8 (D-093), and every field it asks for must be one that grant
//! allows. Anything else is an unregistered purpose: the read is refused and a High alert raised at
//! once (SEC-047). Each grant's `action` is the code name its audit rows and read counts carry, so
//! the reader and purpose of every read can be found in `ops.audit_log` (PRIV-003, PRIV-028).

use secrecy::SecretString;
use sqlx::types::Uuid;
use thiserror::Error;

/// Why a vault call failed. No variant carries a value, a key or the database's message (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum VaultError {
    /// `VAULT_KEY` or `VAULT_INDEX_KEY` is missing, malformed, not 32 bytes, repeats a version,
    /// is shared between the two, or appears in the database credential (PRIV-002, PRIV-024).
    #[error("the vault keys are not set as required ({0})")]
    Keys(&'static str),
    /// The reader and purpose (or a field asked for) are not a registered grant; refused and
    /// alerted (SEC-047).
    #[error("unregistered vault read purpose")]
    UnregisteredPurpose,
    /// The phone number is not a 10-digit US number.
    #[error("not a US phone number")]
    BadPhone,
    /// Another contact already holds this phone number.
    #[error("the phone number belongs to another contact")]
    PhoneTaken,
    /// No contact has this ID.
    #[error("no such contact")]
    NotFound,
    /// A sealed value did not open: wrong row, column or key, or tampered (PRIV-002).
    #[error("a vault value failed to open")]
    Sealed,
    /// The `ops` audit or alert write failed, so nothing was read.
    #[error("the vault read could not be audited")]
    Audit,
    /// The caller's connection is already inside a transaction, whose rollback could undo the
    /// read's audit rows after the plaintext left; a plaintext read runs on a bare connection
    /// (PRIV-003, D-752).
    #[error("a vault read must not run inside the caller's transaction")]
    InTransaction,
    /// The database refused or dropped the statement.
    #[error("the vault database statement failed")]
    Database,
}

/// One homeowner contact field, each its own sealed column of `privacy.contact` (PRIV-001, PRIV-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    /// The homeowner's name.
    Name,
    /// The phone number, normalized to `+1` and ten digits.
    Phone,
    /// The email address.
    Email,
    /// The street address.
    Address,
    /// The on-site contact.
    OnsiteContact,
}

impl Field {
    /// Every field, in column order.
    pub const ALL: [Self; 5] = [
        Self::Name,
        Self::Phone,
        Self::Email,
        Self::Address,
        Self::OnsiteContact,
    ];

    /// The column name, also the audit row's `field` (PRIV-028).
    #[must_use]
    pub fn column(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Phone => "phone",
            Self::Email => "email",
            Self::Address => "address",
            Self::OnsiteContact => "onsite_contact",
        }
    }
}

/// A module that reads vault plaintext (PRIV-004, D-093).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// `messaging`: sending, and handing an inbound message to the inbound reader.
    Messaging,
    /// `picks`: the paid or fee-free release, through a `ReleaseProof` only (SEC-030).
    Picks,
    /// `calls`: bridging a masked call, and the CALL-005 read-back.
    Calls,
    /// `portals`, homeowner realm, through a `HomeownerSessionProof` only (SEC-046).
    PortalsHomeowner,
    /// `portals`, owner realm, through an `OwnerSessionProof` only (SEC-046).
    PortalsOwner,
    /// `privacy` itself (key rotation now; scrubbing and purges in later tasks).
    Privacy,
}

impl Reader {
    /// Every reader.
    pub const ALL: [Self; 6] = [
        Self::Messaging,
        Self::Picks,
        Self::Calls,
        Self::PortalsHomeowner,
        Self::PortalsOwner,
        Self::Privacy,
    ];

    /// The reader's code name, as in its grants' actions.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Messaging => "messaging",
            Self::Picks => "picks",
            Self::Calls => "calls",
            Self::PortalsHomeowner => "portals_homeowner",
            Self::PortalsOwner => "portals_owner",
            Self::Privacy => "privacy",
        }
    }
}

/// Why a reader reads (PRIV-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Send a text, email or letter.
    Send,
    /// Hand a raw inbound homeowner message to the inbound reader.
    Inbound,
    /// Dial the homeowner on a masked call (CALL-002).
    BridgeCall,
    /// Read first name and street back on CALL-005.
    CallReadback,
    /// Release details on a confirmed, paid or fee-free pick (PRIV-005).
    Release,
    /// A signed-in homeowner's own record (PRIV-021).
    OwnRecord,
    /// The contact on a call-back alert Casey opens (INT-023).
    CallbackAlert,
    /// A help request's contact on its page (OPS-036).
    HelpRequest,
    /// Re-seal under a new key version (PRIV-024).
    Rotation,
    /// Send and check the page pick's Verify code to the job's homeowner (PICK-013, D-1516).
    PickCode,
    /// Show a released pick's details again to its signed-in business (PICK-024, D-1739).
    ReleasedView,
}

impl Purpose {
    /// Every purpose.
    pub const ALL: [Self; 11] = [
        Self::Send,
        Self::Inbound,
        Self::BridgeCall,
        Self::CallReadback,
        Self::Release,
        Self::OwnRecord,
        Self::CallbackAlert,
        Self::HelpRequest,
        Self::Rotation,
        Self::PickCode,
        Self::ReleasedView,
    ];

    /// The purpose's code name, as in its grants' actions.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Inbound => "inbound",
            Self::BridgeCall => "bridge_call",
            Self::CallReadback => "call_readback",
            Self::Release => "release",
            Self::OwnRecord => "own_record",
            Self::CallbackAlert => "callback_alert",
            Self::HelpRequest => "help_request",
            Self::Rotation => "rotation",
            Self::PickCode => "pick_code",
            Self::ReleasedView => "released_view",
        }
    }
}

/// Why the owner realm reads; the purpose an `OwnerSessionProof` read carries (SEC-046).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerPurpose {
    /// The contact on a call-back alert.
    CallbackAlert,
    /// A help request's contact on its page.
    HelpRequest,
}

impl From<OwnerPurpose> for Purpose {
    fn from(purpose: OwnerPurpose) -> Self {
        match purpose {
            OwnerPurpose::CallbackAlert => Self::CallbackAlert,
            OwnerPurpose::HelpRequest => Self::HelpRequest,
        }
    }
}

/// One registered reader and purpose, the fields it may read and its audit action (PRIV-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    /// Who reads.
    pub reader: Reader,
    /// Why.
    pub purpose: Purpose,
    /// The only fields this grant opens.
    pub fields: &'static [Field],
    /// The audit row's and read count's action code name.
    pub action: &'static str,
}

/// Every allowed plaintext read (`docs/architecture.md` section 8, D-093, D-491): the phone is
/// never released (PICK-023), the call read-back is first name and street only (CALL-005), and
/// `quotes` reads no contact field at all (PRIV-004); the page pick's code reads only the phone,
/// for `picks` alone (PICK-013, D-1516); the business portal's released view, through `picks`, opens
/// name, address and email, never the phone (PICK-023, PICK-024, D-1739).
pub const GRANTS: [Grant; 11] = {
    use Field::{Address, Email, Name, OnsiteContact, Phone};
    const ALL: &[Field] = &[Name, Phone, Email, Address, OnsiteContact];
    const CONTACT: &[Field] = &[Name, Phone, Email];
    [
        grant(
            Reader::Messaging,
            Purpose::Send,
            ALL,
            "vault_read.messaging.send",
        ),
        grant(
            Reader::Messaging,
            Purpose::Inbound,
            &[Name, Phone],
            "vault_read.messaging.inbound",
        ),
        grant(
            Reader::Calls,
            Purpose::BridgeCall,
            &[Phone],
            "vault_read.calls.bridge_call",
        ),
        grant(
            Reader::Calls,
            Purpose::CallReadback,
            &[Name, Address],
            "vault_read.calls.call_readback",
        ),
        grant(
            Reader::Picks,
            Purpose::Release,
            &[Name, Email, Address],
            "vault_read.picks.release",
        ),
        grant(
            Reader::Picks,
            Purpose::PickCode,
            &[Phone],
            "vault_read.picks.pick_code",
        ),
        grant(
            Reader::Picks,
            Purpose::ReleasedView,
            &[Name, Address, Email],
            "vault_read.picks.released_view",
        ),
        grant(
            Reader::PortalsHomeowner,
            Purpose::OwnRecord,
            ALL,
            "vault_read.portals_homeowner.own_record",
        ),
        grant(
            Reader::PortalsOwner,
            Purpose::CallbackAlert,
            CONTACT,
            "vault_read.portals_owner.callback_alert",
        ),
        grant(
            Reader::PortalsOwner,
            Purpose::HelpRequest,
            CONTACT,
            "vault_read.portals_owner.help_request",
        ),
        grant(
            Reader::Privacy,
            Purpose::Rotation,
            ALL,
            "vault_read.privacy.rotation",
        ),
    ]
};

const fn grant(
    reader: Reader,
    purpose: Purpose,
    fields: &'static [Field],
    action: &'static str,
) -> Grant {
    Grant {
        reader,
        purpose,
        fields,
        action,
    }
}

/// The grant for `reader` and `purpose` if it covers every field in `fields` (PRIV-004, SEC-047).
#[must_use]
pub fn grant_for(reader: Reader, purpose: Purpose, fields: &[Field]) -> Option<&'static Grant> {
    GRANTS
        .iter()
        .find(|g| g.reader == reader && g.purpose == purpose)
        .filter(|g| fields.iter().all(|f| g.fields.contains(f)))
}

/// A new contact's fields, plaintext only on the way in; none of them is ever logged (PRIV-016).
#[derive(Debug, Default)]
pub struct NewContact {
    /// The name.
    pub name: Option<SecretString>,
    /// The phone number in any common US spelling; stored normalized.
    pub phone: Option<SecretString>,
    /// The email address.
    pub email: Option<SecretString>,
    /// The street address.
    pub address: Option<SecretString>,
    /// The on-site contact.
    pub onsite_contact: Option<SecretString>,
}

/// The fields a read opened, each `SecretString` so `Debug` prints none (PRIV-016); a field the read
/// did not ask for, or the contact does not have, is `None`.
#[derive(Debug, Default)]
pub struct ContactDetails {
    /// The contact's ID.
    pub id: Uuid,
    /// The name.
    pub name: Option<SecretString>,
    /// The phone number, as `+1` and ten digits.
    pub phone: Option<SecretString>,
    /// The email address.
    pub email: Option<SecretString>,
    /// The street address.
    pub address: Option<SecretString>,
    /// The on-site contact.
    pub onsite_contact: Option<SecretString>,
}

impl ContactDetails {
    /// The slot for `field`.
    pub(crate) fn slot(&mut self, field: Field) -> &mut Option<SecretString> {
        match field {
            Field::Name => &mut self.name,
            Field::Phone => &mut self.phone,
            Field::Email => &mut self.email,
            Field::Address => &mut self.address,
            Field::OnsiteContact => &mut self.onsite_contact,
        }
    }
}

/// What a blind-index digest is for; each purpose has its own derived key (PRIV-024).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexPurpose {
    /// A homeowner's phone in the contact vault.
    HomeownerPhone,
    /// A business or staff phone in `messaging`'s sender directory.
    SenderDir,
    /// An email sender (PRIV-026).
    Email,
}

impl IndexPurpose {
    /// The stored purpose and the label its key is derived from (`homeowner-phone|v1`).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::HomeownerPhone => "homeowner-phone",
            Self::SenderDir => "sender-dir",
            Self::Email => "email",
        }
    }
}

/// Whether `text` holds a phone-shaped run (PRIV-020, PICK-023, CALL-005, INT-027, D-6194 V03,
/// D-6385): in a run of digits joined only by spaces, dashes, dots, brackets or `+`
/// (letters and commas end a run), a 3-digit group joined to a 4-digit group by a dash or dot
/// anywhere (`ddd-dddd`), or one chunk holding 10 or more digits or exactly 3 then 4 digits. A
/// chunk ends at a space after a group that is not 3 digits and a 5-digit group (a ZIP) starts a
/// new one, so a house number, a ZIP, a ZIP+4 or `Unit 12` never adds up to a phone.
#[must_use]
pub fn phone_shaped(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_digit() && !" \t-.()+".contains(c))
        .any(|run| {
            let groups = digit_groups(run);
            let dashed_seven = groups
                .windows(2)
                .any(|pair| pair[0].0 == 3 && pair[1].0 == 4 && matches!(pair[0].1, "-" | "."));
            dashed_seven
                || digit_chunks(&groups)
                    .iter()
                    .any(|chunk| chunk.iter().sum::<usize>() >= 10 || chunk == &[3, 4])
        })
}

/// Each digit group of `run` as its length and the joiner text that follows it (D-6385).
fn digit_groups(run: &str) -> Vec<(usize, &str)> {
    let mut groups = Vec::new();
    let mut rest = run.trim_start_matches(|c: char| !c.is_ascii_digit());
    while !rest.is_empty() {
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let after = &rest[digits..];
        let joiner = after
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(after.len());
        groups.push((digits, &after[..joiner]));
        rest = &after[joiner..];
    }
    groups
}

/// Splits digit groups into chunks a phone number could span (PRIV-020): a 5-digit group
/// (a ZIP) starts a new chunk, and a space after a group that is not 3 digits ends one.
fn digit_chunks(groups: &[(usize, &str)]) -> Vec<Vec<usize>> {
    let mut chunks: Vec<Vec<usize>> = vec![Vec::new()];
    for &(len, joiner) in groups {
        if len == 5 {
            chunks.push(Vec::new());
        }
        if let Some(chunk) = chunks.last_mut() {
            chunk.push(len);
        }
        if len != 3 && joiner.contains(char::is_whitespace) {
            chunks.push(Vec::new());
        }
    }
    chunks
}

/// Normalizes a US phone number to `+1` and ten digits, the only form the blind index hashes.
///
/// # Errors
///
/// [`VaultError::BadPhone`] when it is not ten digits, or eleven starting with 1.
pub fn normalize_phone(raw: &str) -> Result<String, VaultError> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    let ten = match digits.len() {
        10 => digits.as_str(),
        11 if digits.starts_with('1') => &digits[1..],
        _ => return Err(VaultError::BadPhone),
    };
    let bad_char = raw
        .chars()
        .any(|c| !(c.is_ascii_digit() || " +-.()".contains(c)));
    if bad_char || ten.starts_with(['0', '1']) {
        return Err(VaultError::BadPhone);
    }
    Ok(format!("+1{ten}"))
}

/// Why a photo step failed. No variant carries photo bytes, a key, a token or the database's
/// message (PRIV-016). The caller answers [`PhotoError::Heic`] with the PRIV-025 reply asking for
/// a JPEG or PNG (T212's template, D-1792) and a dead link with 404 (PRIV-013, PRIV-025).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PhotoError {
    /// The bytes are no JPEG, PNG or WebP, whatever the file's name says (PRIV-013).
    #[error("the upload is not a JPEG, PNG or WebP photo")]
    NotAPhoto,
    /// The upload is over the size limit (PRIV-013).
    #[error("the upload is over the photo size limit")]
    TooLarge,
    /// A HEIC upload, refused without decoding (PRIV-025).
    #[error("HEIC photos are not decoded")]
    Heic,
    /// Wider or taller than 8,000 px, over 40 megapixels or over the decode memory limit, found
    /// from the header before the pixels were allocated (PRIV-025).
    #[error("the photo is over the decode limits")]
    TooManyPixels,
    /// The photo did not decode or re-encode.
    #[error("the photo could not be decoded")]
    Undecodable,
    /// The decode did not finish in time (PRIV-025).
    #[error("the photo decode ran out of time")]
    Busy,
    /// `VAULT_KEY` is missing or malformed (PRIV-023).
    #[error("the photo key is not set as required")]
    Keys,
    /// A sealed photo did not open (wrong job, photo or key, or tampered), or no random source.
    #[error("a sealed photo failed to seal or open")]
    Sealed,
    /// The storage adapter refused or failed the write or read.
    #[error("the photo storage call failed")]
    Storage,
    /// No photo has this ID.
    #[error("no such photo")]
    NotFound,
    /// The link token is unknown or expired (PRIV-014).
    #[error("the photo link is not live")]
    LinkDead,
    /// `open_link` was called on a connection inside a transaction, whose rollback could undo the
    /// open's audit row after the bytes left; refused before anything is read (PRIV-003, D-1838).
    #[error("a photo is never opened inside a transaction")]
    InTransaction,
    /// The database refused the statement or the audit row.
    #[error("the photo database statement failed")]
    Database,
}

/// What keeps a closed job's contact details past 180 days: an open bank dispute (`payments`,
/// T066) or an open complaint (`businesses`, T083) (PRIV-007, D-491).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldSource {
    /// A `payments.dispute` row with no outcome yet.
    Dispute,
    /// A `businesses.complaint` whose reply box has not closed.
    Complaint,
}

impl HoldSource {
    /// The `privacy.retention_hold.source` code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Dispute => "dispute",
            Self::Complaint => "complaint",
        }
    }
}

/// One step of a closed job's retention, each a `core.task` due at its own age (PRIV-007 to
/// PRIV-009, D-013): photos at 30 days, contact details at 180, the scrubbed job text at 3 years.
/// Ledger, audit and terms records have no step: nothing here deletes them (PRIV-010).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurgeStage {
    /// 30 days after close: the job's photos (PRIV-009).
    Photos,
    /// 180 days after close: name, email, address and on-site contact; the phone stays (PRIV-007).
    Contact,
    /// 3 years after close: the scrubbed job text (PRIV-008).
    Text,
}

impl PurgeStage {
    /// Every stage, in the order they come due.
    pub const ALL: [Self; 3] = [Self::Photos, Self::Contact, Self::Text];

    /// The stage's payload code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Photos => "photos",
            Self::Contact => "contact",
            Self::Text => "text",
        }
    }

    /// The stage named by `code`, if any.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|stage| stage.code() == code)
    }

    /// Days after close the stage comes due: 30, 180 and 1,096 (three years, never short by a leap
    /// day; PRIV-007 to PRIV-009).
    #[must_use]
    pub fn days(self) -> i64 {
        match self {
            Self::Photos => 30,
            Self::Contact => 180,
            Self::Text => 3 * 365 + 1,
        }
    }
}
