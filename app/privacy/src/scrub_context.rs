//! Scrubs a homeowner's text using the names already known for them.
//!
//! [`read_inbound_for`] opens the name in the vault and the names they stated before, scrubs with
//! both, and seals any new name for next time. It hands on only the findings and the scrubbed text.
//! No plaintext leaves, so unlike other reads it may run inside the caller's transaction. A new
//! name is found by asking the scrubber, word by word, whether only this text made it cut the word.
//!
//! Requirements: AI-003, AI-020, PRIV-001, PRIV-002, PRIV-003, SEC-047.

use std::collections::{BTreeSet, HashSet};

use crate::conversation_email::{generation, still_current};
use laftly_ops::api::Actor;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection};

use crate::models::{Field, Purpose, Reader, VaultError, grant_for};
use crate::reader::{Inbound, InboundWords, read_inbound};
use crate::scrub::{CommonWords, Known, NameMemory, REMOVED, name_parts, normalize, scrub};
use crate::vault::{self, Vault};

fn db_err(error: sqlx::Error) -> VaultError {
    laftly_core::api::database_failure(VaultError::Database)(error)
}

/// Reads one incoming text from the homeowner `contact` and scrubs it.
///
/// The findings (an emergency word, STOP, HELP) come from the raw text. The scrub also uses the
/// name in the vault and the names stated in earlier texts, and a name this text states for the
/// first time is sealed into `privacy.stated_name`. The vault read is audited as
/// `vault_read.messaging.inbound` and counted once for the hourly check. On a connection inside a
/// transaction, all of that and an email address the person gave commit or roll back together, so
/// a message that has to be handled again leaves nothing half done
/// (AI-003, AI-020, PICK-029, PRIV-003, PRIV-026, SEC-047).
///
/// # Errors
///
/// [`VaultError::NotFound`], [`VaultError::Sealed`], [`VaultError::Audit`] or
/// [`VaultError::Database`].
pub async fn read_inbound_for(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    raw: &str,
    words: &InboundWords<'_>,
) -> Result<Inbound, VaultError> {
    let admitted = generation(db, contact).await?;
    let grant = grant_for(Reader::Messaging, Purpose::Inbound, &[Field::Name])
        .unwrap_or_else(|| unreachable!());
    let gate = (grant, Actor::System, None);
    let details = vault::read_audited(db, vault, gate, contact, &[Field::Name]).await?;
    let stored = stated_names(db, vault, contact).await?;
    let mut all: Vec<&str> = details.name.iter().map(|n| n.expose_secret()).collect();
    all.extend(stored.iter().map(|n| n.expose_secret()));
    let name = (!all.is_empty()).then(|| SecretString::from(all.join(" ")));
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: name.as_ref(),
    };
    let mut memory = NameMemory::default();
    let read = read_inbound(raw, words, &known, &mut memory);
    let names = newly_stated(raw, &common, &mut memory);
    if names.is_empty() && !raw.contains('@') {
        return Ok(read);
    }
    let mut tx = db.begin().await.map_err(db_err)?;
    if !still_current(&mut tx, contact, admitted).await? {
        return Ok(read);
    }
    let db = &mut *tx;
    // One name is one row, however its accents are typed, in earlier texts and in this one.
    let mut held: HashSet<Vec<String>> = stored
        .iter()
        .map(|n| name_parts(n.expose_secret()))
        .collect();
    for word in names {
        if held.insert(name_parts(&word)) {
            store(db, vault, contact, &word).await?;
        }
    }
    crate::conversation_email::capture(db, vault, contact, raw).await?;
    tx.commit().await.map_err(db_err)?;
    Ok(read)
}

/// Every stated name of `contact`, opened (AI-020).
async fn stated_names(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<Vec<SecretString>, VaultError> {
    let sealed = sqlx::query_scalar!(
        "SELECT name FROM privacy.stated_name WHERE contact_id = $1 ORDER BY created_at, id",
        contact,
    )
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    sealed
        .iter()
        .map(|s| vault.open_stated(contact, s))
        .collect()
}

/// The words of `raw`, in the scrubber's lower-cased key form without a possessive `'s`, that `memory` (this text's stated
/// names) removes when alone and an empty memory does not: the names `raw` states (AI-020).
fn newly_stated(raw: &str, common: &CommonWords, memory: &mut NameMemory) -> BTreeSet<String> {
    let known = Known {
        common,
        vault_name: None,
    };
    let keys: BTreeSet<String> = normalize(raw)
        .split_whitespace()
        .map(|t| {
            t.to_lowercase()
                .trim_matches(|c: char| !(c.is_alphanumeric() || c == '@'))
                .trim_end_matches("'s")
                .to_owned()
        })
        .filter(|k| !k.is_empty())
        .collect();
    keys.into_iter()
        .filter(|k| {
            scrub(k, &known, memory).as_str() == REMOVED
                && scrub(k, &known, &mut NameMemory::default()).as_str() != REMOVED
        })
        .collect()
}

/// Seals stated name `word` of `contact` once: a repeat of its digest adds nothing.
async fn store(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    word: &str,
) -> Result<(), VaultError> {
    let sealed = vault.seal_stated(contact, word)?;
    let (index_version, digest) = vault.stated_digest(word)?;
    sqlx::query!(
        "INSERT INTO privacy.stated_name (contact_id, name, key_version, digest, index_version) \
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (contact_id, digest) DO NOTHING",
        contact,
        sealed,
        i32::from(vault.seal_version()),
        &digest[..],
        i32::from(index_version),
    )
    .execute(&mut *db)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// TD-CON-32: a stated-name row sealed before the never-a-name rule that holds an
/// opt-out word is ignored, so her later opt-out keeps its words. Here, not under `tests/`, because
/// only this module may seal a stated name. Every name and phone is fictional.
#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use secrecy::SecretString;
    use sqlx::PgPool;

    use super::{Vault, read_inbound_for, store};
    use crate::api::{InboundWords, NewContact, store_contact};

    const WORDS: InboundWords<'static> = InboundWords {
        emergency: &[],
        opt_out: &["stop"],
        help: &["help"],
        start: &["start"],
    };

    fn vault() -> Vault {
        let key = |byte: u8| format!("1:{}", STANDARD.encode([byte; 32])).into();
        let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
        Vault::new(&key(0x3c), &key(0x4d), &url).expect("vault")
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_con_32_a_stored_stated_name_that_is_an_opt_out_word_is_ignored(pool: PgPool) {
        let vault = vault();
        let mut db = pool.acquire().await.expect("connection");
        sqlx::query!("SET ROLE laftly_app")
            .execute(&mut *db)
            .await
            .expect("app role");
        let new = NewContact {
            phone: Some(SecretString::from("+19285550193".to_owned())),
            ..NewContact::default()
        };
        let her = store_contact(&mut db, &vault, &new).await.expect("contact");
        for word in ["stop", "zorba"] {
            store(&mut db, &vault, her, word).await.expect("seal");
        }
        let raw = "Zorba says stop texting me";
        let read = read_inbound_for(&mut db, &vault, her, raw, &WORDS)
            .await
            .expect("read");
        assert_eq!(read.text.as_str(), "[removed] says stop texting me");
    }
}
