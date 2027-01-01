//! Resets a forgotten owner password from the server's command line.
//!
//! Only the `server reset-owner-password` command calls [`reset_owner_password`]; no route does.
//! Holding the migration role's database URL is the real guard. The second factor proves the owner
//! is there and prevents a mistake, so tries are not limited. A method that is still waiting proves
//! nothing.
//! Requirements: SEC-005, SEC-007, SEC-043, SEC-048.

use jiff::Timestamp;
use laftly_ops::api::{Actor, NewAlert, Severity, raise_alert};
use laftly_privacy::api::Vault;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models as m;
use crate::owner_auth::{
    MIN_OWNER_FACTORS, OwnerAuthError, db, hash_password, normal_code, owner_entry,
    password_problem, record, recovery_digest, refuse, sql,
};
use crate::owner_factors::lock_owner;
use crate::owner_recovery::method_waiting;
use crate::owner_totp::totp_ok;
use crate::security::SecurityEventKind;

/// The High alert of a reset password; its audit action has the same name.
pub const OWNER_PASSWORD_RESET: &str = laftly_ops::api::OWNER_RESET_ALERT;
/// The command as a security event's route.
const COMMAND: &str = "reset-owner-password";

/// The code that proves a reset, as typed but for case, dashes and spaces.
pub enum ResetCode {
    /// A 6-digit code of a registered authenticator app.
    Authenticator(String),
    /// A paper recovery code.
    Paper(String),
}

impl ResetCode {
    /// Reads `typed` by its shape; `None` for neither shape.
    #[must_use]
    pub fn read(typed: &str) -> Option<Self> {
        let code = normal_code(typed);
        if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
            Some(Self::Authenticator(code))
        } else if code.len() == 20 && code.bytes().all(|b| b.is_ascii_hexdigit()) {
            Some(Self::Paper(code))
        } else {
            None
        }
    }
}

/// Sets the owner password to `new` when `code` is good, and uses the code up, ends every owner
/// session and leaves an audit row and a High alert, all in one transaction. Sign-in methods and the
/// other paper codes stay. Returns whether a method added with recovery codes still waits.
///
/// # Errors
///
/// [`OwnerAuthError::WeakPassword`], [`OwnerAuthError::NotOwner`] with no owner yet,
/// [`OwnerAuthError::Vault`] for an authenticator code without the vault keys,
/// [`OwnerAuthError::TooFewMethods`] for a paper code while fewer than [`MIN_OWNER_FACTORS`] methods
/// work (SEC-007), [`OwnerAuthError::Refused`] for a wrong or used code (one `auth_failed` event), or
/// a hash or database failure: nothing is changed then. [`OwnerAuthError::Unsure`] when the commit
/// failed, so the password may be either one.
pub async fn reset_owner_password(
    conn: &mut PgConnection,
    (new, code): (&str, &ResetCode),
    vault: Option<&Vault>,
    now: Timestamp,
) -> Result<bool, OwnerAuthError> {
    if let Some(problem) = password_problem(new) {
        return Err(OwnerAuthError::WeakPassword(problem));
    }
    let hash = hash_password(new)?;
    let (owner, _) = db(m::owner_password(conn).await)?.ok_or(OwnerAuthError::NotOwner)?;
    let mut tx = sql(conn.begin().await)?;
    db(lock_owner(&mut tx, owner).await)?;
    if !code_ok(&mut tx, owner, (code, vault), now).await? {
        sql(tx.rollback().await)?;
        let why = (SecurityEventKind::AuthFailed, COMMAND, None);
        return Err(refuse(conn, why, OwnerAuthError::Refused, now).await?);
    }
    db(m::set_owner_password(&mut tx, owner, &hash).await)?;
    db(m::end_owner_sessions(&mut tx).await)?;
    let subject = ("portals.owner", owner);
    let mut entry = owner_entry(owner, OWNER_PASSWORD_RESET, subject);
    entry.actor = Actor::System;
    record(&mut tx, entry).await?;
    let alert = NewAlert {
        kind: OWNER_PASSWORD_RESET,
        severity: Severity::High,
        subject: Some(subject),
    };
    db(raise_alert(&mut tx, &alert).await)?;
    let waiting = method_waiting(&mut tx, now).await?;
    tx.commit().await.map_err(|_| OwnerAuthError::Unsure)?;
    Ok(waiting)
}

/// Whether `code` is good at `now`; a good one is used up in this transaction.
async fn code_ok(
    tx: &mut PgConnection,
    owner: Uuid,
    (code, vault): (&ResetCode, Option<&Vault>),
    now: Timestamp,
) -> Result<bool, OwnerAuthError> {
    match code {
        ResetCode::Authenticator(code) => totp_ok(tx, owner, (vault, code), now).await,
        ResetCode::Paper(code) => {
            if db(m::factor_count(tx, owner, now).await)? < MIN_OWNER_FACTORS {
                return Err(OwnerAuthError::TooFewMethods);
            }
            db(m::use_recovery_code(tx, owner, &recovery_digest(code), now).await)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ResetCode;

    /// The shape alone tells the two codes apart; case, dashes and spaces don't count.
    #[test]
    fn a_code_is_read_by_its_shape() {
        let authenticator = ResetCode::read(" 123 456\n");
        assert!(matches!(authenticator, Some(ResetCode::Authenticator(c)) if c == "123456"));
        let paper = ResetCode::read("ABCDE-01234-abcde-56789");
        assert!(matches!(paper, Some(ResetCode::Paper(c)) if c == "abcde01234abcde56789"));
        for neither in ["", "12345", "1234567", "12345a", "abcde01234abcde5678g"] {
            assert!(ResetCode::read(neither).is_none(), "{neither}");
        }
    }
}
