//! The owner's authenticator (TOTP) secret, sealed for `portals` under `VAULT_KEY` (SEC-005,
//! PRIV-002, PRIV-024, D-7663; Hermes L-0393).
//!
//! `portals.owner_factor.totp_secret` holds what [`Vault::seal_owner_totp`] returns. The associated
//! data names that column, the owner and the factor row, so no contact field opens through these
//! two calls, and a sealed secret copied to another factor or owner opens nowhere. It is no
//! person's contact detail, so it is not a counted vault read (PRIV-003).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use secrecy::ExposeSecret;
use sqlx::types::Uuid;
use zeroize::Zeroizing;

use super::{Vault, VaultError};

const TABLE: &str = "portals.owner_factor";

/// The column of `owner`'s secret, as the associated data names it.
fn column(owner: Uuid) -> String {
    format!("totp_secret|{owner}")
}

impl Vault {
    /// Seals `secret` for factor row `factor` of `owner` under the active key.
    ///
    /// # Errors
    /// [`VaultError::Sealed`].
    pub fn seal_owner_totp(
        &self,
        (factor, owner): (Uuid, Uuid),
        secret: &[u8],
    ) -> Result<Vec<u8>, VaultError> {
        let text = Zeroizing::new(STANDARD.encode(secret));
        self.seal_at((TABLE, &column(owner)), factor, &text)
    }

    /// Opens a secret [`Vault::seal_owner_totp`] sealed for the same factor and owner.
    ///
    /// # Errors
    /// [`VaultError::Sealed`]: another row's, damaged, or under a key version this vault lacks.
    pub fn open_owner_totp(
        &self,
        (factor, owner): (Uuid, Uuid),
        sealed: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, VaultError> {
        let text = self.open_at((TABLE, &column(owner)), factor, sealed)?;
        STANDARD
            .decode(text.expose_secret())
            .map(Zeroizing::new)
            .map_err(|_| VaultError::Sealed)
    }
}
