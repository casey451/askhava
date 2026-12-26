//! Opens a business phone's number for a text that is about to be sent.
//!
//! `messaging` may not read the vault's business records, so the server hands it this reader. Each
//! number is opened only for the row being sent, and each read is audited. This is the only place
//! that opens a business phone in order to text it. Never log or keep the number.
//! Requirements: BIZ-037, PRIV-003, PRIV-016, SEC-047, TXT-035.

use laftly_messaging::api::{LinePhones, PhoneUnread};
use laftly_privacy::api::{BusinessContactError, BusinessPurpose, Vault, read_staff_phone};
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

/// The production business phone reader over the app's vault.
pub struct BusinessTextPhone {
    vault: Vault,
}

impl BusinessTextPhone {
    /// The reader over the app's vault.
    #[must_use]
    pub const fn new(vault: Vault) -> Self {
        Self { vault }
    }
}

impl LinePhones for BusinessTextPhone {
    /// The number of `line`. One with no number, or one that will not open, can never be texted, so
    /// its row expires (`Never`), as a homeowner's does. Any other failed read may pass later, so
    /// the row is held (`Later`) (BIZ-037).
    async fn phone(
        &self,
        conn: &mut PgConnection,
        line: Uuid,
    ) -> Result<SecretString, PhoneUnread> {
        read_staff_phone(conn, &self.vault, BusinessPurpose::BusinessText, line)
            .await
            .map_err(|error| match error {
                BusinessContactError::NotFound | BusinessContactError::Sealed => PhoneUnread::Never,
                _ => PhoneUnread::Later,
            })
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use laftly_messaging::api::{LinePhones, PhoneUnread};
    use laftly_privacy::api::{Vault, store_staff_phone};
    use secrecy::{ExposeSecret, SecretString};
    use sqlx::PgPool;
    use sqlx::types::Uuid;

    use super::BusinessTextPhone;

    fn vault() -> Vault {
        let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
        let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
        Vault::new(&key(0x53), &key(0x63), &url).expect("vault")
    }

    /// BIZ-037: a stored line's fake number opens, a line with none can never be read,
    /// and a read refused inside a transaction may pass later. The audit row of each read is
    /// counted in `tests/integration/tests/outbox_business_rows.rs` (SEC-047).
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn a_line_opens_under_business_text_and_a_missing_one_never(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let (line, reader) = (Uuid::from_u128(0x573), BusinessTextPhone::new(vault()));
        let missing = reader.phone(&mut db, line).await;
        assert_eq!(missing.err(), Some(PhoneUnread::Never));
        let stored = store_staff_phone(&mut db, &vault(), line, "+19285550142").await;
        stored.expect("stored");
        let phone = reader.phone(&mut db, line).await.expect("phone");
        assert_eq!(phone.expose_secret(), "+19285550142");
        let mut tx = sqlx::Connection::begin(&mut *db).await.expect("begin");
        let inside = reader.phone(&mut tx, line).await;
        assert_eq!(inside.err(), Some(PhoneUnread::Later));
        drop(tx);
    }
}
