//! Seals the secret behind the owner's authenticator app, for `portals`.
//!
//! It is sealed for one owner and one sign-in factor, so a copy moved to another row opens nowhere.
//! It is nobody's contact detail, so it is not counted as a vault read.
//! Requirements: PRIV-002, PRIV-003, PRIV-024, SEC-005.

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
