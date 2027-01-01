//! Refuses to start the app if an opt-out is held only under a missing index key.
//!
//! Without that key the number would look as if it never opted out, and would be texted
//! again. [`check_suppression_versions`] runs once when the server or worker starts, and
//! names the missing key versions, never a digest. `suppression_rekey` moves opt-outs to a
//! new key first.
//!
//! A process with no vault skips the check.
//!
//! Requirements: CON-013, CON-035, PRIV-024.

use laftly_core::api::database_failure;
use laftly_privacy::api::Vault;
use sqlx::PgConnection;
use thiserror::Error;

/// Why [`check_suppression_versions`] refused the start; it names version numbers only, never a
/// digest or a number (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SuppressionVersionsError {
    /// Opt-outs are held under these index key versions, ascending, and `VAULT_INDEX_KEY` lacks
    /// them.
    #[error(
        "opt-outs are held under VAULT_INDEX_KEY versions {0:?} that are not configured; \
         configure them again"
    )]
    Missing(Vec<u16>),
    /// The suppression list could not be read (the database unreachable): the start is refused too.
    #[error("the suppression list's key versions could not be read")]
    Database,
}

/// Fails with every index key version a `messaging.suppression` row is held under that `vault`
/// does not configure; passes on an empty list with any key set (PRIV-024, CON-013, CON-035).
/// Static SQL over `messaging`'s own table; reads no digest out.
///
/// # Errors
///
/// [`SuppressionVersionsError::Missing`] or [`SuppressionVersionsError::Database`].
pub async fn check_suppression_versions(
    conn: &mut PgConnection,
    vault: &Vault,
) -> Result<(), SuppressionVersionsError> {
    let held = sqlx::query_scalar!(
        "SELECT index_version AS \"index_version!\" FROM messaging.suppression \
         UNION SELECT index_version FROM messaging.suppression_recovery ORDER BY 1"
    )
    .fetch_all(conn)
    .await
    .map_err(database_failure(SuppressionVersionsError::Database))?;
    let configured = vault.index_versions();
    let missing: Vec<u16> = held
        .into_iter()
        .filter_map(|v| u16::try_from(v).ok())
        .filter(|v| !configured.contains(v))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(SuppressionVersionsError::Missing(missing))
    }
}
