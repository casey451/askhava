//! Her conversation address: the email she typed in her own text or web-chat conversation
//! (PICK-029, INT-012, TXT-034, PRIV-001, PRIV-002, PRIV-003, PRIV-007, SEC-046; T862, D-5848,
//! D-5972, D-5995, D-5996, D-5997, D-6292).
//!
//! No web-chat step asks her email, and `privacy.contact.email` holds only the address she shared
//! at the page pick, which never gets a code (D-050). So an address she types right after INT-012's
//! cue ("my email is ...", "mi correo es ...") is taken where her raw words are scrubbed with her
//! contact in hand (`read_inbound_for` calls [`capture`]); the scrubbed text is unchanged. Since
//! this address also gets her pick code (PICK-029, D-5995), it is taken only when her whole
//! message is a closed allowlist: an optional greeting, the cue, the address and an optional
//! thanks (D-6292, [`typed_address`]); any other message takes nothing. The bare address she types at the web chat's update choice (INT-050,
//! T878) comes in through [`keep_conversation_address`] (D-5997), with the same shape check, seal,
//! replace and audit. It lives in `privacy.conversation_email` (migration 0218), one row per
//! contact, sealed under `VAULT_KEY` with associated data naming the table, her contact and the row
//! (`Vault::seal_address`, D-7662), so a ciphertext moved to another row or table, or a row pointed
//! at another contact, fails to open.
//!
//! Three reads open it, each audited (the `email` field's name only, never the value), counted for
//! SEC-047 and committed before the plaintext leaves, on a bare connection (D-753):
//! [`read_conversation_for_pick_code`] for `picks`' pick code by email under the `(Picks,
//! PickCode)` grant, whose field list stays `[Phone]` so `privacy.contact.email` stays unreadable
//! under it; and [`read_own_conversation_email`] for her own record under `(PortalsHomeowner,
//! OwnRecord)`, which takes no contact ID but the proof's (SEC-046) and which T870 puts in her
//! download; and [`read_conversation_for_send`] for `messaging`'s opted-out pick emails under
//! `(Messaging, ConversationSend)` (PICK-030, D-6778), which audits a miss by contact ID only.
//! The contact purge deletes the row ([`forget_conversation_email`]).

use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection};
use unicode_normalization::UnicodeNormalization;

use crate::api::HomeownerSessionProof;
use crate::business_contacts::bare_address;
use crate::models::{Field, Purpose, Reader, VaultError, grant_for};
use crate::vault::{AddressTable, Vault, count_read, db_err, ensure_bare};

/// The audit action of a stored conversation address (PICK-029, INT-012).
pub const CONVERSATION_EMAIL_STORED: &str = "conversation_email_stored";
/// The audit subject kind of a conversation address row.
const SUBJECT: &str = "privacy.conversation_email";
/// The audit subject kind of a contact, for a send that found no conversation address (D-7277).
const CONTACT_SUBJECT: &str = "privacy.contact";

/// The greetings that may open her message, folded, longest first (D-6292).
const GREETINGS: [&[&str]; 8] = [
    &["buenos", "dias"],
    &["buenas", "tardes"],
    &["buenas", "noches"],
    &["hi"],
    &["hello"],
    &["hey"],
    &["hola"],
    &["buenas"],
];

/// INT-012's cues (D-5996), as folded words.
const CUES: [&[&str]; 4] = [
    &["my", "email", "is"],
    &["my", "email", "address", "is"],
    &["mi", "correo", "es"],
    &["mi", "correo", "electronico", "es"],
];

/// The thanks that may close her message, folded (D-6292).
const THANKS: [&[&str]; 3] = [&["thank", "you"], &["thanks"], &["gracias"]];

/// The only separators between her message's tokens (D-6292); any other character is a token's.
const SEPARATORS: [char; 3] = [' ', '\t', '\n'];

/// The punctuation the grammar allows, which may stand alone or end the token before it.
const MARKS: [char; 4] = [',', '.', '!', ':'];

/// Her conversation address, opened. No `Debug`, `Display` or `Clone`: it is a contact value
/// and is never logged (PRIV-016).
pub struct ConversationAddress(SecretString);

impl ConversationAddress {
    /// The address, for `picks`' pick code by email (PICK-029) or her own download (T870).
    #[must_use]
    pub fn into_secret(self) -> SecretString {
        self.0
    }
}

/// INT-012, PICK-029, D-5848, D-5996, D-6292: her own address in `raw`, taken only when the
/// whole message, trimmed of spaces, tabs and line feeds, is `[greeting][,.!]? cue [:]? address
/// [.!]? [thanks[.!]?]`, tokens separated only by those three characters, with exactly one `@`.
/// Greeting, cue and thanks words match lower-cased and accent-folded ([`fold`]); the address is
/// her own token, only ASCII letters, digits and `._%+-@`, lower-cased, without one final `.` or
/// `!`, and of `UpdateAddress::parse`'s shape ([`shaped`]). Anything else, a zero-width or control
/// character included, refuses: since this address gets her pick code (PICK-029), a forwarded, quoted,
/// reported or third-party address must never become it.
fn typed_address(raw: &str) -> Option<SecretString> {
    if raw.matches('@').count() != 1 {
        return None;
    }
    let pieces = pieces(raw);
    let mut at = words(&pieces, 0, &GREETINGS).map_or(0, |end| mark(&pieces, end, ",.!"));
    at = mark(&pieces, words(&pieces, at, &CUES)?, ":");
    let address = pieces.get(at)?;
    at = mark(&pieces, at + 1, ".!");
    if let Some(end) = words(&pieces, at, &THANKS) {
        at = mark(&pieces, end, ".!");
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "._%+-@".contains(c);
    let whole = at == pieces.len() && address.chars().all(plain);
    let taken = shaped(address).filter(|a| *a.expose_secret() == address.to_ascii_lowercase());
    taken.filter(|_| whole)
}

/// `raw`'s tokens split only on [`SEPARATORS`], each token's one final [`MARKS`] character split
/// off as a token of its own (`"is:"` is `"is"`, `":"`), D-6292.
fn pieces(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for token in raw.split(SEPARATORS).filter(|t| !t.is_empty()) {
        match token.char_indices().last() {
            Some((i, c)) if i > 0 && MARKS.contains(&c) => out.extend([&token[..i], &token[i..]]),
            _ => out.push(token),
        }
    }
    out
}

/// Where the first of `phrases` matching `pieces` from `at` (folded, whole tokens) ends.
fn words(pieces: &[&str], at: usize, phrases: &[&[&str]]) -> Option<usize> {
    phrases.iter().find_map(|phrase| {
        let window = pieces.get(at..at + phrase.len())?;
        let hit = window.iter().zip(*phrase).all(|(w, p)| fold(w) == *p);
        hit.then_some(at + phrase.len())
    })
}

/// `at`, past one optional piece that is a single character of `allowed`.
fn mark(pieces: &[&str], at: usize, allowed: &str) -> usize {
    let single = |p: &&str| p.len() == 1 && allowed.contains(*p);
    at + usize::from(pieces.get(at).is_some_and(single))
}

/// Compose and fold Spanish vowels only for matching greetings, cues and thanks (L-0816).
fn fold(word: &str) -> String {
    word.nfc()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

/// `key` as an address when it has `UpdateAddress::parse`'s shape (TXT-018, D-4727); a copy, since
/// `UpdateAddress`'s field is private to `update_email.rs`, so keep the two in step.
fn shaped(key: &str) -> Option<SecretString> {
    let bare = bare_address(key).ok()?;
    let (name, domain) = bare.split_once('@')?;
    let ok = !name.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && domain.split('.').all(|part| !part.is_empty());
    ok.then(|| SecretString::from(bare))
}

/// INT-012, PICK-029, PRIV-001, PRIV-002, D-5848, D-5996: keeps the cued address in her message
/// `raw` as contact `contact`'s conversation address ([`typed_address`]); no clear cued address
/// changes nothing. Runs as a savepoint inside `read_inbound_for`'s connection.
///
/// # Errors
/// [`VaultError::Sealed`], [`VaultError::Audit`], [`VaultError::Database`].
pub(crate) async fn capture(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    raw: &str,
) -> Result<(), VaultError> {
    match typed_address(raw) {
        Some(address) => keep(db, vault, contact, &address).await,
        None => Ok(()),
    }
}

/// INT-050, PICK-029, PRIV-001, PRIV-002, D-5995, D-5997: keeps the bare address `typed` she
/// answered at the web chat's update choice as contact `contact`'s conversation address, inside
/// the caller's transaction (T892's store, in T878's), with the same shape check, seal, replace and
/// audit as the cued capture. `false`, with nothing written, when `typed` is not one well-formed
/// address; `true` when it is now her conversation address.
///
/// # Errors
/// [`VaultError::Sealed`], [`VaultError::Audit`], [`VaultError::Database`].
pub async fn keep_conversation_address(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    typed: &str,
) -> Result<bool, VaultError> {
    let Some(address) = shaped(typed) else {
        return Ok(false);
    };
    keep(db, vault, contact, &address).await?;
    Ok(true)
}

/// Stores `address` for `contact`, replacing an earlier, different one with a new row ID and one
/// audit row naming her and the `email` field, never the value; the same address again changes
/// nothing. A savepoint, so it commits or rolls back with the caller (PRIV-002, PRIV-003).
async fn keep(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    address: &SecretString,
) -> Result<(), VaultError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let held = sqlx::query!(
        "SELECT id, email FROM privacy.conversation_email WHERE contact_id = $1",
        contact
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    let same = held.is_some_and(|h| {
        vault
            .open_address(AddressTable::Conversation, (h.id, contact), &h.email)
            .is_ok_and(|old| old.expose_secret() == address.expose_secret())
    });
    if same {
        return Ok(());
    }
    let row = sqlx::query_scalar!(r#"SELECT gen_random_uuid() AS "id!""#)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
    let sealed = vault.seal_address(
        AddressTable::Conversation,
        (row, contact),
        address.expose_secret(),
    )?;
    sqlx::query!(
        "INSERT INTO privacy.conversation_email (id, contact_id, email, stored_at) \
         VALUES ($1, $2, $3, now()) ON CONFLICT (contact_id) DO UPDATE SET id = EXCLUDED.id, \
         email = EXCLUDED.email, stored_at = EXCLUDED.stored_at",
        row,
        contact,
        sealed,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    let stored = (Actor::Homeowner(contact), CONVERSATION_EMAIL_STORED);
    record(&mut tx, stored, row).await?;
    tx.commit().await.map_err(db_err)
}

/// PICK-029, PRIV-003, PRIV-004, D-5848: opens contact `contact`'s conversation address for
/// `picks`' pick code by email under the `(Picks, PickCode)` grant. It writes one audit row
/// (`vault_read.picks.pick_code`, the `email` field) and counts the read, both committed before
/// the plaintext leaves, and it refuses a connection inside a transaction. `None` when she
/// typed none. Only `picks` may call it.
///
/// # Errors
/// [`VaultError::InTransaction`], [`VaultError::Sealed`], [`VaultError::Audit`],
/// [`VaultError::Database`].
pub async fn read_conversation_for_pick_code(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<Option<ConversationAddress>, VaultError> {
    let gate = (Reader::Picks, Purpose::PickCode, &[][..]);
    open(db, vault, (gate, Actor::System), contact).await
}

/// PRIV-021, SEC-046, PRIV-003, D-5972: opens the signed-in homeowner's own conversation
/// address, for the contact the proof names and no other, under `(PortalsHomeowner,
/// OwnRecord)`'s `Email` field. It writes one audit row naming her as the actor (the field's name
/// only) and counts the read. `None` when she typed none. T870 puts it in her download.
///
/// # Errors
/// As [`read_conversation_for_pick_code`].
pub async fn read_own_conversation_email(
    db: &mut PgConnection,
    vault: &Vault,
    proof: &HomeownerSessionProof,
) -> Result<Option<ConversationAddress>, VaultError> {
    let own = proof.contact();
    let gate = (
        Reader::PortalsHomeowner,
        Purpose::OwnRecord,
        &[Field::Email][..],
    );
    open(db, vault, (gate, Actor::Homeowner(own)), own).await
}

/// PICK-030, D-050, PRIV-003, PRIV-004, D-6778, D-7277: opens contact `contact`'s conversation
/// address for `messaging`'s send of an opted-out pick email under `(Messaging,
/// ConversationSend)`'s `Email` field, at send time on a bare connection, audited and counted like
/// [`read_conversation_for_pick_code`]. With no row it writes one IDs-only audit row (the contact
/// ID under `privacy.contact`, the grant's action, not counted) and returns `None`, so the email is
/// dropped; it never falls back to `privacy.contact.email`. Only `messaging` may call it.
///
/// # Errors
/// As [`read_conversation_for_pick_code`].
pub async fn read_conversation_for_send(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<Option<ConversationAddress>, VaultError> {
    let gate = (
        Reader::Messaging,
        Purpose::ConversationSend,
        &[Field::Email][..],
    );
    let found = open(db, vault, (gate, Actor::System), contact).await?;
    if found.is_none() {
        let grant = grant_for(gate.0, gate.1, gate.2).unwrap_or_else(|| unreachable!());
        let entry = AuditEntry {
            actor: Actor::System,
            action: grant.action,
            subject_kind: CONTACT_SUBJECT,
            subject_id: contact,
            change: Change::Action,
        };
        audit(db, &entry).await.map_err(|_| VaultError::Audit)?;
    }
    Ok(found)
}

/// A read's reader, purpose and the contact fields its grant must hold.
type Gate<'a> = (Reader, Purpose, &'a [Field]);

/// The shared read: the grant (always registered: every pair is in `GRANTS`), a bare
/// connection, then open, audit, count and commit before the address leaves (PRIV-003, D-753).
async fn open(
    db: &mut PgConnection,
    vault: &Vault,
    ((reader, purpose, fields), actor): (Gate<'_>, Actor),
    contact: Uuid,
) -> Result<Option<ConversationAddress>, VaultError> {
    let grant = grant_for(reader, purpose, fields).unwrap_or_else(|| unreachable!());
    ensure_bare(db).await?;
    let mut tx = db.begin().await.map_err(db_err)?;
    let Some(held) = sqlx::query!(
        "SELECT id, email FROM privacy.conversation_email WHERE contact_id = $1",
        contact
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    else {
        return Ok(None);
    };
    let address =
        vault.open_address(AddressTable::Conversation, (held.id, contact), &held.email)?;
    record(&mut tx, (actor, grant.action), held.id).await?;
    count_read(&mut tx, grant.action).await?;
    tx.commit().await.map_err(db_err)?;
    Ok(Some(ConversationAddress(address)))
}

/// PRIV-007, D-5848: deletes contact `contact`'s conversation address, in the caller's
/// transaction (the contact purge's); how many rows went.
///
/// # Errors
/// [`VaultError::Database`].
pub(crate) async fn forget_conversation_email(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<u64, VaultError> {
    sqlx::query!(
        "DELETE FROM privacy.conversation_email WHERE contact_id = $1",
        contact
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected())
    .map_err(db_err)
}

/// One audit row by `actor` for `action` on row `row`'s `email` field (PRIV-003, PRIV-028: the
/// field's name only).
async fn record(
    db: &mut PgConnection,
    (actor, action): (Actor, &'static str),
    row: Uuid,
) -> Result<(), VaultError> {
    let entry = AuditEntry {
        actor,
        action,
        subject_kind: SUBJECT,
        subject_id: row,
        change: Change::Field("email"),
    };
    audit(db, &entry)
        .await
        .map(drop)
        .map_err(|_| VaultError::Audit)
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::typed_address;

    fn one(raw: &str) -> Option<String> {
        typed_address(raw).map(|a| a.expose_secret().to_owned())
    }

    /// D-6292's taken table: greeting, colon, case, accents, final period and thanks, English and
    /// Spanish.
    const TAKEN: [&str; 15] = [
        "my email is pat@mail.test",
        "  My Email Is Pat@Mail.Test.\n",
        "hi, my email is: pat@mail.test",
        "Hello! my email address is pat@mail.test thanks",
        "hey my email is pat@mail.test. Thank you!",
        "hi , my email is : pat@mail.test !",
        "hello\nmy email is\tpat@mail.test\nthanks.",
        "Mi correo es: pat@mail.test",
        "MI CORREO ELECTRÓNICO ES pat@mail.test",
        "Hola, mi correo electronico es pat@mail.test gracias",
        "Buenos días, mi correo es pat@mail.test.",
        "Buenos di\u{301}as, MI CORREO ELECTRO\u{301}NICO ES pat@mail.test gra\u{301}cias!",
        "buenas tardes! mi correo es pat@mail.test gracias!",
        "Buenas noches. mi correo es PAT@mail.test Gracias!",
        "buenas, mi correo es pat@mail.test",
    ];

    /// INT-012, D-5996, D-6292: each message of the taken table gives her address.
    #[test]
    fn a_cued_address_is_taken() {
        for raw in TAKEN {
            assert_eq!(one(raw).as_deref(), Some("pat@mail.test"), "{raw}");
        }
    }

    /// D-6292: one non-grammar word before or after a taken message refuses it.
    #[test]
    fn one_more_word_refuses() {
        for raw in TAKEN {
            for edged in [
                format!("so {raw}"),
                format!("{raw} ok"),
                format!("{raw}, ok"),
            ] {
                assert_eq!(one(&edged), None, "{edged}");
            }
        }
    }

    /// INT-012, D-5996, D-6292: an uncued, third-party, quoted, forwarded or reported address, a
    /// bad shape, a second address in any spelling or any other character is never taken.
    #[test]
    fn no_other_address_is_taken() {
        for raw in [
            "",
            "my email is",
            "my email is :",
            "my email is @pat",
            "my email is pat@mail",
            "pat@mail.test",
            "amy email is pat@mail.test",
            "my\u{200B} email is pat@mail.test",
            "my email\u{200B} is pat@mail.test",
            "my email is pat@mail.test\u{200B}",
            "\u{200B}my email is pat@mail.test",
            "my email is pat@mail.test\r\n",
            "my email is pat@máil.test",
            "mi correo electro\u{301}nico es pat@ma\u{301}il.test",
            "mi correo electro\u{301}\u{301}nico es pat@mail.test",
            "mi correo electro\u{200b}\u{301}nico es pat@mail.test",
            "my email is Kid<pat@mail.test>",
            "my email is \"pat@mail.test\"",
            "my email is 'pat@mail.test'",
            "my email is pat@mail.test?",
            "my email is pat@mail.test pat@mail.test",
            "my email is pat@mail.test, thanks",
            "my email is pat@mail.test..",
            "hi, hi, my email is pat@mail.test",
            "sorry, my email is: pat@mail.test",
            "send it to my son at x@example.com",
            "my email is pat@mail.test or kid at gmail.com",
            "my email is pat@mail.test or kid at gmail dot com",
            "The shop emailed me: my email is shop@example.com",
            "El taller me envió: mi correo es taller@example.com",
            "The plumber said\nmy email is shop@example.com",
            "Joe: my email is joe@example.com",
            "He sent this: my email is shop@example.com",
            "The shop's text: my email is shop@example.com",
            "My son asked me to add his: my email is kid@example.com",
            "The shop wrote: \"Hello,\nmy email is shop@example.com\nThanks\"",
            "El taller escribió: \"Hola,\nmi correo es taller@example.com\nGracias\"",
            "\"my email is shop@example.com\"",
            "> my email is shop@example.com",
            "Fwd: my email is shop@example.com",
            "FW: my email is shop@example.com",
            "Re: my email is shop@example.com",
            "RV: mi correo es taller@example.com",
        ] {
            assert_eq!(one(raw), None, "{raw}");
        }
    }
}
