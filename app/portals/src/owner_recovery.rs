//! Adding a sign-in method after a recovery-code sign-in (SEC-005, SEC-006, SEC-007, SEC-043,
//! D-7680), for an owner who lost every method.
//!
//! Such a session's factor stays stale, so every `OwnerAction` stays refused (D-1917). It may do
//! one thing: within [`RECOVERY_WINDOW`] of the sign-in, register one new method by also spending
//! a second paper code. That method starts to work only after [`RECOVERY_ADD_WAIT`], and until then
//! it counts for nothing, so whoever holds the password and two stolen codes still waits a day
//! while the owner's page, home and a High alert show it, and any session with a fresh factor can
//! remove it. A second try replaces the waiting method and spends more codes.
//!
//! New paper codes come only from the `server new-recovery-codes` command ([`owner_by_password`],
//! [`replace_recovery_codes`], D-7686), never from a route.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_ops::api::{Actor, NewAlert, Severity, raise_alert};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models as m;
use crate::owner_auth::{
    MIN_OWNER_FACTORS, OwnerAction, OwnerAuth, OwnerAuthError, OwnerPrincipal, db, owner_entry,
    passkey_made, password_matches, record, recovery_digest, refuse, require_owner_step_up,
    store_recovery_codes,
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

/// The High alert of new paper codes; its audit action has the same name (D-7686).
pub const OWNER_CODES_REPLACED: &str = "portals.owner_recovery_codes_replaced";
/// The command as a security event's route, which holds no space.
const COMMAND: &str = "new-recovery-codes";

/// Ten new paper codes, shown once, and what their owner should hear with them.
#[derive(Debug)]
pub struct NewRecoveryCodes {
    /// The codes, each good once.
    pub codes: Vec<SecretString>,
    /// Whether fewer than [`MIN_OWNER_FACTORS`] methods work, so no code does yet (SEC-007).
    pub too_few_methods: bool,
    /// Whether a method added with recovery codes still waits ([`RECOVERY_ADD_WAIT`]).
    pub method_waiting: bool,
}

/// The owner whose password `password` is, for the `new-recovery-codes` command.
///
/// # Errors
///
/// [`OwnerAuthError::NotOwner`] with no owner yet, [`OwnerAuthError::Refused`] for a wrong password
/// (one `auth_failed` event), or a database failure.
pub async fn owner_by_password(
    conn: &mut PgConnection,
    password: &str,
    now: Timestamp,
) -> Result<Uuid, OwnerAuthError> {
    let (owner, hash) = db(m::owner_password(conn).await)?.ok_or(OwnerAuthError::NotOwner)?;
    if password_matches(password, &hash) {
        return Ok(owner);
    }
    let why = (SecurityEventKind::AuthFailed, COMMAND, None);
    Err(refuse(conn, why, OwnerAuthError::Refused, now).await?)
}

/// Replaces every paper code of `owner`, used or not, with new ones, ends every owner session and
/// leaves an audit row and a High alert, all in the caller's transaction, which it commits only once
/// the codes were shown (SEC-007, L-1493). Runs as the migration role: the app role can insert no
/// code (D-1917).
///
/// # Errors
///
/// A random or database failure.
pub async fn replace_recovery_codes(
    tx: &mut PgConnection,
    owner: Uuid,
    now: Timestamp,
) -> Result<NewRecoveryCodes, OwnerAuthError> {
    db(lock_owner(tx, owner).await)?;
    let old = sqlx::query!(
        "DELETE FROM portals.owner_recovery_code WHERE owner_id = $1",
        owner
    );
    db(old.execute(&mut *tx).await)?;
    let codes = store_recovery_codes(tx, owner).await?;
    db(m::end_owner_sessions(tx).await)?;
    let subject = ("portals.owner", owner);
    let mut entry = owner_entry(owner, OWNER_CODES_REPLACED, subject);
    entry.actor = Actor::System;
    record(tx, entry).await?;
    let alert = NewAlert {
        kind: OWNER_CODES_REPLACED,
        severity: Severity::High,
        subject: Some(subject),
    };
    db(raise_alert(tx, &alert).await)?;
    Ok(NewRecoveryCodes {
        codes,
        too_few_methods: db(m::factor_count(tx, owner, now).await)? < MIN_OWNER_FACTORS,
        method_waiting: method_waiting(tx, now).await?,
    })
}
