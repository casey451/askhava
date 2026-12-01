//! Her conversation address: the email she typed in her own text or web-chat conversation
//! (PICK-029, INT-012, TXT-034, PRIV-001, PRIV-002, PRIV-003, PRIV-007, SEC-046; T862, D-5848,
//! D-5972, D-5995, D-5996, D-5997, D-6091).
//!
//! No web-chat step asks her email, and `privacy.contact.email` holds only the address she shared
//! at the page pick, which never gets a code (D-050). So an address she types right after INT-012's
//! cue ("my email is ...", "mi correo es ...") is taken where her raw words are scrubbed with her
//! contact in hand (`read_inbound_for` calls [`capture`]); the scrubbed text is unchanged. Since
//! this address also gets her pick code (PICK-029, D-5995), nothing else is taken: no uncued
//! address, no cue inside quotation marks or on a `>` or `Fwd:` line, and no message naming a
//! second, different address. The bare address she types at the web chat's update choice (INT-050,
//! T878) comes in through [`keep_conversation_address`] (D-5997), with the same shape check, seal,
//! replace and audit. It lives in `privacy.conversation_email` (migration 0218), one row per
//! contact, sealed under `VAULT_KEY` with associated data naming the row ID (the `stated_name`
//! sealing, as `privacy.update_email`), so a ciphertext moved to another row fails to open.
//!
//! Two reads open it, each audited (the `email` field's name only, never the value), counted for
//! SEC-047 and committed before the plaintext leaves, on a bare connection (D-753):
//! [`read_conversation_for_pick_code`] for `picks`' pick code by email under the `(Picks,
//! PickCode)` grant, whose field list stays `[Phone]` so `privacy.contact.email` stays unreadable
//! under it; and [`read_own_conversation_email`] for her own record under `(PortalsHomeowner,
//! OwnRecord)`, which takes no contact ID but the proof's (SEC-046) and which T870 puts in her
//! download. The contact purge deletes the row ([`forget_conversation_email`]).

use askhava_ops::api::{Actor, AuditEntry, Change, audit};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection};

use crate::api::HomeownerSessionProof;
use crate::business_contacts::bare_address;
use crate::models::{Field, Purpose, Reader, VaultError, grant_for};
use crate::scrub::{at_keys, normalize, spells_email};
use crate::vault::{Vault, count_read, db_err, ensure_bare};

/// The audit action of a stored conversation address (PICK-029, INT-012).
pub const CONVERSATION_EMAIL_STORED: &str = "conversation_email_stored";
/// The audit subject kind of a conversation address row.
const SUBJECT: &str = "privacy.conversation_email";

/// INT-012's cues (D-5996), as folded words: an address is taken only as the next token after one.
const CUES: [&[&str]; 4] = [
    &["my", "email", "is"],
    &["my", "email", "address", "is"],
    &["mi", "correo", "es"],
    &["mi", "correo", "electronico", "es"],
];

/// The line breaks the scrubber splits on (`scrub::tokenize`), so a `>` or `Fwd:` line here is the
/// scrubber's line too.
const LINE_BREAKS: [char; 7] = [
    '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
];

/// The leads of a forwarded or replied line, lower-cased: English `Fwd:`, `FW:`, `Re:` and
/// Spanish `RV:` (reenviado), D-6091, D-5958.
const FORWARD_LEADS: [&str; 4] = ["fwd:", "fw:", "re:", "rv:"];

/// The quotation marks that put a cue inside a quote (D-6091); a `'` counts only at a word's
/// start or end ([`single_marks`]).
const QUOTES: [char; 6] = ['"', '\u{201C}', '\u{201D}', '\u{201E}', '\u{AB}', '\u{BB}'];

/// The speech verbs, folded, that make a later cue on their line reported speech ("Joe said my
/// email is ..."), which takes nothing (D-5960).
const SPEECH_VERBS: [&str; 18] = [
    "said",
    "says",
    "wrote",
    "writes",
    "texted",
    "texts",
    "told",
    "tells",
    "replied",
    "dijo",
    "dice",
    "escribio",
    "escribe",
    "mando",
    "manda",
    "respondio",
    "contesto",
    "texteo",
];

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

/// INT-012, PICK-029, D-5848, D-5996, D-6091, D-6240: her own address in `raw`, taken only when
/// one well-formed address is the next token after an INT-012 cue (English or Spanish, case- and
/// accent-insensitive, whole words, an optional `:`), the cue and address outside quotation marks
/// and not on a line starting with `>`, `Fwd:`, `FW:`, `Re:` or `RV:`. A double quote runs across
/// line breaks until it closes, or to the end of the message; a single quote counts only within
/// its line ([`words_of`]); a `"` after a digit is an inch mark, not a quote (D-5959). A cue after a
/// speech verb on its line ("Joe said my email is ...") is reported speech and takes nothing
/// (D-5960). `None` too when any of `raw`'s scrubber keys (`scrub::at_keys`) is not
/// that same address, well formed or not ("a@x.test, cc b@x.test,c@x.test", "Kid<kid@x.test>"),
/// or when the scrub finds a spelled-out address ("kid at gmail dot com",
/// `scrub::spells_email`), so a forwarded or third-party address never gets her pick code.
fn typed_address(raw: &str) -> Option<SecretString> {
    let text = normalize(raw);
    let mut double = false;
    let mut next = None;
    for line in text.split(LINE_BREAKS) {
        let words = words_of(line, &mut double);
        if next.is_none() && !forwarded(line) {
            next = cued_next(&words);
        }
    }
    let cued = shaped(next?.trim_end_matches(['.', ',', ';', '!', '?']))?;
    let alone = !spells_email(raw)
        && at_keys(raw).iter().all(|key| {
            shaped(key.expose_secret()).is_some_and(|k| k.expose_secret() == cued.expose_secret())
        });
    alone.then_some(cued)
}

/// Whether `line` is a quoted, forwarded or replied line (`>`, `Fwd:`, `FW:`, `Re:` or Spanish
/// `RV:` first, any case), whose cue is no cue (D-6091, D-5958).
fn forwarded(line: &str) -> bool {
    let start = line.trim_start().to_ascii_lowercase();
    start.starts_with('>') || FORWARD_LEADS.iter().any(|lead| start.starts_with(lead))
}

/// The folded words of `line`, each with whether it is inside or touches a quotation mark.
/// `double` carries an open double quote in from earlier lines and out to later ones (D-6240). A
/// `'` (curly single quotes are straight after `normalize`) opens a quote at a word's start and
/// closes it at its end, within this line only; one inside a word ("I'm") is an apostrophe, not a
/// quote (D-6091).
fn words_of(line: &str, double: &mut bool) -> Vec<(String, bool)> {
    let mut single = false;
    line.split_whitespace()
        .map(|token| {
            let marks = quote_marks(token);
            let (opens, closes) = single_marks(token);
            let quoted = *double || single || marks > 0 || opens || closes;
            *double ^= marks % 2 == 1;
            single = (single || opens) && !closes;
            (fold(token), quoted)
        })
        .collect()
}

/// How many quotation marks `token` holds; a `"` right after a digit is an inch mark (`36"`,
/// `3/4"`), not a quote (D-5959).
fn quote_marks(token: &str) -> usize {
    let mut after_digit = false;
    let mut marks = 0;
    for c in token.chars() {
        marks += usize::from(QUOTES.contains(&c) && !(c == '"' && after_digit));
        after_digit = c.is_ascii_digit();
    }
    marks
}

/// Whether `token` starts with a `'` (an opening single quote) and whether it ends with one before
/// any closing punctuation (a closing single quote), D-6091.
fn single_marks(token: &str) -> (bool, bool) {
    let opens = token.trim_start_matches(QUOTES).starts_with('\'');
    let tail = token.trim_end_matches(|c: char| QUOTES.contains(&c) || ".,;:!?)".contains(c));
    let closes = tail.len() > 1 && tail.ends_with('\'');
    (opens, closes)
}

/// The token right after the first whole-word, unquoted cue in a line's `words`, skipping a lone `:`; a
/// cue's last word may carry the `:` itself ("is:"). `None` when that token is quoted, or when a
/// speech verb comes earlier on the line (reported speech, D-5960).
fn cued_next(words: &[(String, bool)]) -> Option<String> {
    let (start, end) = (0..words.len()).find_map(|start| Some((start, cue_end(words, start)?)))?;
    if words[..start].iter().any(|(w, _)| reports(w)) {
        return None;
    }
    let mut rest = words[end..].iter().skip_while(|(w, q)| w == ":" && !q);
    let (next, quoted) = rest.next()?;
    (!quoted).then(|| next.clone())
}

/// Whether folded `word`, its punctuation trimmed ("said:", "dijo,"), is a speech verb (D-5960).
fn reports(word: &str) -> bool {
    SPEECH_VERBS.contains(&word.trim_matches(|c: char| !c.is_alphanumeric()))
}

/// Where the unquoted cue starting at word `start` ends, if one does; its last word may carry
/// the `:` ("is:").
fn cue_end(words: &[(String, bool)], start: usize) -> Option<usize> {
    CUES.iter().find_map(|cue| {
        let window = words.get(start..start + cue.len())?;
        let last = cue.len() - 1;
        let hit = window.iter().zip(*cue).enumerate().all(|(i, ((w, q), c))| {
            !q && (w == c || (i == last && w.strip_suffix(':') == Some(*c)))
        });
        hit.then_some(start + cue.len())
    })
}

/// `word` lower-cased with the Spanish accents folded (á é í ó ú ü to the plain vowel), so a cue
/// matches whatever her keyboard typed.
fn fold(word: &str) -> String {
    word.to_lowercase()
        .chars()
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
            .open_stated(h.id, &h.email)
            .is_ok_and(|old| old.expose_secret() == address.expose_secret())
    });
    if same {
        return Ok(());
    }
    let row = sqlx::query_scalar!(r#"SELECT gen_random_uuid() AS "id!""#)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
    let sealed = vault.seal_stated(row, address.expose_secret())?;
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

/// A read's reader, purpose and the contact fields its grant must hold.
type Gate<'a> = (Reader, Purpose, &'a [Field]);

/// The shared read: the grant (always registered: both pairs are in `GRANTS`), a bare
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
    let address = vault.open_stated(held.id, &held.email)?;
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

    /// INT-012, D-5996: a cued address is taken in English and Spanish, any case or accent, with
    /// or without a colon.
    #[test]
    fn a_cued_address_is_taken() {
        let pat = Some("pat@mail.test".to_owned());
        for raw in [
            "my email is Pat@Mail.Test.",
            "My Email Address Is: pat@mail.test",
            "Mi correo es: pat@mail.test",
            "MI CORREO ELECTRÓNICO ES pat@mail.test",
            "mi correo electronico es : pat@mail.test",
            "my email is: pat@mail.test, thanks",
            "hi\nmy email is pat@mail.test",
            "I'm Pat and my email is pat@mail.test",
            "I\u{2019}m Pat, my email is pat@mail.test, it\u{2019}s the kids' house",
            "my email is pat@mail.test and again Pat@mail.test.",
            "The shop said \"hello\"\nmy email is pat@mail.test",
            "El taller dijo \u{201C}hola,\ngracias\u{201D}\nmi correo es pat@mail.test",
            "The shop wrote 'hi,\nmy email is pat@mail.test",
            "We meet at 5.\nmy email is pat@mail.test",
            "Reach me here: my email is pat@mail.test",
            "We need a 36\" vanity.\nmy email is pat@mail.test",
            "a 3/4\" pipe, my email is pat@mail.test",
            "my email is pat@mail.test, the shop said hi",
            "mi correo es pat@mail.test, el taller dijo hola",
        ] {
            assert_eq!(one(raw), pat, "{raw}");
        }
    }

    /// INT-012, D-5996, D-6091: an uncued, third-party, quoted or forwarded address, a bad shape
    /// or two different ones are never taken.
    #[test]
    fn no_other_address_is_taken() {
        for raw in [
            "no email",
            "my email is",
            "my email is :",
            "my email is @pat",
            "my email is pat@mail",
            "pat@mail.test",
            "amy email is pat@mail.test",
            "send it to my son at x@example.com",
            "their email is shop@example.com",
            "my email is a@mail.test or b@mail.test",
            "my email is a@mail.test; the shop is shop@example.com",
            "the shop is shop@example.com and my email is a@mail.test",
            "The shop said: \"my email is shop@example.com\"",
            "El taller dijo: \"mi correo es taller@example.com\"",
            "El taller dijo: «mi correo es taller@example.com»",
            "my email is \"pat@mail.test\"",
            "> my email is shop@example.com",
            "  >mi correo es taller@example.com",
            "Fwd: my email is shop@example.com",
            "fwd: mi correo es taller@example.com",
            "The shop wrote \u{2018}hi, my email is shop@example.com and thanks\u{2019}",
            "The shop wrote 'hi, my email is shop@example.com and thanks'",
            "my email is 'pat@mail.test'",
            "my email is \u{2018}pat@mail.test\u{2019}.",
            "my email is pat@mail.test, cc kid@mail.test,kid2@mail.test",
            "my email is pat@mail.test, cc Kid<kid@mail.test>",
            "The shop wrote: \"Hello,\nmy email is shop@example.com\nThanks\"",
            "El taller escribió: \"Hola,\nmi correo es taller@example.com\nGracias\"",
            "The shop wrote: \u{201C}Hello,\nmy email is shop@example.com\u{201D}",
            "The shop wrote: \"Hello,\nmy email is shop@example.com",
            "my email is pat@mail.test, or kid at gmail.com",
            "my email is pat@mail.test, or kid at gmail dot com",
            "mi correo es pat@mail.test o hijo arroba gmail punto com",
            "FW: my email is shop@example.com",
            "Re: my email is shop@example.com",
            "RV: mi correo es taller@example.com",
            "rv: mi correo es taller@example.com",
            "We need a 36\" vanity. The shop wrote: \"Hello,\nmy email is shop@example.com\nThanks\"",
            "Un tocador de 36\" y el taller escribió: \"Hola,\nmi correo es taller@example.com\"",
            "Joe's Plumbing said my email is joe@example.com, are they ok?",
            "The shop wrote, my email is shop@example.com",
            "Plomería Joe dijo mi correo es joe@example.com, ¿está bien?",
            "El taller me escribió: mi correo es taller@example.com",
        ] {
            assert_eq!(one(raw), None, "{raw}");
        }
    }
}
