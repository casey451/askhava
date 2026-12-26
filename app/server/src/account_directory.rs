//! Opens a business sign-in address from the vault for the account emails.
//!
//! The welcome, phone-stopped and account-event emails store only a mailbox ID, so the address is
//! read when the email is about to go. Each read is audited and refused inside a transaction, so it
//! can't be rolled back out of the log. A business phone's last four digits are never given
//! (`last4` answers `None`). Never store or log an address here.
//! Requirements: BIZ-017, BIZ-040, CON-020, PRIV-003, PRIV-004, SEC-025.

use std::sync::Arc;

use laftly_businesses::api::AccountDirectory;
use laftly_core::api::HandlerError;
use laftly_privacy::api::{BusinessContactError, BusinessPurpose, Vault, read_business_mailbox};
use secrecy::{ExposeSecret, SecretString};
use sqlx::PgConnection;
use sqlx::types::Uuid;

/// The account emails' address reads over the one vault (SEC-025). No `Debug`.
pub struct VaultAccountDirectory {
    vault: Arc<Vault>,
}

impl VaultAccountDirectory {
    /// The directory reading addresses in `vault`.
    #[must_use]
    pub fn new(vault: Arc<Vault>) -> Self {
        Self { vault }
    }

    /// BIZ-033: the sign-in address the owner knows the team member with `mailbox`
    /// by, read under `PhoneApproval` for the phone-linked email as for the owner's phones page;
    /// `None` with no such mailbox.
    ///
    /// # Errors
    /// A fixed sentence for any other failed read.
    pub async fn member_address(
        &self,
        db: &mut PgConnection,
        mailbox: Uuid,
    ) -> Result<Option<String>, HandlerError> {
        let purpose = BusinessPurpose::PhoneApproval;
        match read_business_mailbox(db, &self.vault, purpose, mailbox).await {
            Ok(address) => Ok(Some(address.expose_secret().to_owned())),
            Err(BusinessContactError::NotFound) => Ok(None),
            Err(_) => Err(HandlerError("the team member's address could not be read")),
        }
    }
}

impl AccountDirectory for VaultAccountDirectory {
    /// The address of `mailbox` under `AccountEmail`, `None` with no such mailbox; any other
    /// failure (a transaction, a seal, the audit row) is a fixed sentence (PRIV-003, PRIV-004).
    async fn address(
        &self,
        db: &mut PgConnection,
        mailbox: Uuid,
    ) -> Result<Option<SecretString>, HandlerError> {
        let purpose = BusinessPurpose::AccountEmail;
        match read_business_mailbox(db, &self.vault, purpose, mailbox).await {
            Ok(address) => Ok(Some(address)),
            Err(BusinessContactError::NotFound) => Ok(None),
            Err(_) => Err(HandlerError("the account email address could not be read")),
        }
    }

    /// No business phone digits are readable, so always `None`.
    async fn last4(
        &self,
        _: &mut PgConnection,
        _: (Uuid, Uuid),
    ) -> Result<Option<String>, HandlerError> {
        Ok(None)
    }
}
