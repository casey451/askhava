//! Adding a sign-in method after a recovery-code sign-in (SEC-005, SEC-006, SEC-007, SEC-043,
//! D-7680), for an owner who lost every method.
//!
//! Such a session's factor stays stale, so every `OwnerAction` stays refused (D-1917). It may do
//! one thing: within [`RECOVERY_WINDOW`] of the sign-in, register one new method by also spending
//! a second paper code. That method starts to work only after [`RECOVERY_ADD_WAIT`], and until then
//! it counts for nothing, so whoever holds the password and two stolen codes still waits a day
//! while the owner's page, home and a High alert show it, and any session with a fresh factor can
//! remove it. A second try replaces the waiting method and spends more codes.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models as m;
use crate::owner_auth::{
    MIN_OWNER_FACTORS, OwnerAction, OwnerAuth, OwnerAuthError, OwnerPrincipal, db, passkey_made,
    recovery_digest, refuse, require_owner_step_up,
};
use crate::owner_factors::{FactorChange, FactorNote, factor_changed, lock_owner, made_totp};
use crate::owner_totp::register_totp;
use crate::security::SecurityEventKind;

/// How long after a recovery-code sign-in that session may add a method.
pub const RECOVERY_WINDOW: SignedDuration = SignedDuration::from_mins(30);
/// How long a method added that way waits before it works.
pub const RECOVERY_ADD_WAIT: SignedDuration = SignedDuration::from_hours(24);

/// The new device's proof: a passkey's registration answer, or the authenticator's first code.
#[derive(Debug, Clone, Copy)]
pub enum NewMethod<'a> {
    /// The browser's registration answer, as JSON.
    Passkey(&'a str),
    /// The 6-digit code.
    Authenticator(&'a str),
}

/// Passes for a fresh factor, or for a recovery session still in its window: starting to add a
/// method stores nothing that works.
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`] or [`OwnerAuthError::Database`].
pub(crate) async fn may_start_adding(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    route: &str,
    now: Timestamp,
) -> Result<(), OwnerAuthError> {
    if principal.recovery_open(now) {
        return Ok(());
    }
    require_owner_step_up(conn, principal, (OwnerAction::Settings, route), now).await
}

/// Registers the method challenge `challenge` started, for a recovery session, when `code` is an
/// unused paper code and `method` proves the device. The code, the method and the removal of any
/// method still waiting are one transaction; nothing is stored or spent but the challenge unless
/// all of it holds.
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`] outside a recovery session's window,
/// [`OwnerAuthError::Vault`] or a database failure. The [`FactorNote`] says what happened:
/// `Waiting`, `WrongRecoveryCode` (one `auth_failed` event), or the refusal of the device's proof.
pub async fn recover_with_method(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (auth, challenge, method, code, route): (&OwnerAuth, Uuid, NewMethod<'_>, &str, &str),
    now: Timestamp,
) -> Result<FactorNote, OwnerAuthError> {
    if !principal.recovery_open(now) {
        let why = (
            SecurityEventKind::AuthzDenied,
            route,
            Some(principal.session()),
        );
        return Err(refuse(conn, why, OwnerAuthError::NeedsFreshFactor, now).await?);
    }
    let state = db(m::take_challenge(conn, challenge, "register", now).await)?;
    let owner = principal.owner();
    let mut tx = db(conn.begin().await)?;
    db(lock_owner(&mut tx, owner).await)?;
    let enough = db(m::factor_count(&mut tx, owner, now).await)? >= MIN_OWNER_FACTORS;
    let digest = recovery_digest(code);
    if !enough || !db(m::use_recovery_code(&mut tx, owner, &digest, now).await)? {
        db(tx.rollback().await)?;
        let why = (
            SecurityEventKind::AuthFailed,
            route,
            Some(principal.session()),
        );
        refuse(conn, why, OwnerAuthError::Refused, now).await?;
        return Ok(FactorNote::WrongRecoveryCode);
    }
    db(drop_waiting(&mut tx, owner, now).await)?;
    let from = Some(now + RECOVERY_ADD_WAIT);
    let factor = match method {
        NewMethod::Passkey(answer) => match passkey_made(auth, state, answer) {
            Ok(json) => db(m::insert_passkey(&mut tx, owner, json, (now, from)).await)?,
            Err(OwnerAuthError::Refused | OwnerAuthError::Passkey) => {
                return Ok(FactorNote::PasskeyFailed);
            }
            Err(error) => return Err(error),
        },
        NewMethod::Authenticator(first) => {
            let vault = auth.vault().ok_or(OwnerAuthError::Vault)?;
            let Some(made) = made_totp(state) else {
                return Ok(FactorNote::WrongCode);
            };
            if !register_totp(&mut tx, owner, (vault, &made, first), (now, from)).await? {
                return Ok(FactorNote::WrongCode);
            }
            made.factor
        }
    };
    factor_changed(&mut tx, principal, (FactorChange::Recovered, factor)).await?;
    db(tx.commit().await)?;
    Ok(FactorNote::Waiting)
}

/// Removes the owner's methods that do not work yet, so at most one waits.
async fn drop_waiting(
    tx: &mut PgConnection,
    owner: Uuid,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM portals.owner_factor WHERE owner_id = $1 AND usable_from > $2",
        owner,
        now.to_sqlx()
    )
    .execute(tx)
    .await
    .map(|_| ())
}

/// Whether a method is waiting to work, so the owner home shows it (SEC-007).
pub(crate) async fn method_waiting(
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<bool, OwnerAuthError> {
    let waiting = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM portals.owner_factor WHERE usable_from > $1) AS \"w!\"",
        now.to_sqlx()
    )
    .fetch_one(conn)
    .await;
    db(waiting)
}
