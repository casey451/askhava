//! The owner's authenticator (TOTP) factors: made, checked and re-sealed (SEC-005, SEC-007, D-098,
//! PRIV-024, D-7663; Hermes L-0393).
//!
//! A secret is stored only as `privacy`'s [`Vault::seal_owner_totp`] seals it, under `VAULT_KEY`, so
//! a copy of the database gives no codes. One that does not open counts as no factor and is logged
//! by its row ID. The app role still cannot change a stored secret, so [`reseal_owner_totp`], the
//! key rotation's step, runs as the migration role.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use laftly_privacy::api::Vault;
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::owner_auth::{OwnerAuthError, db, random};

/// Makes and stores a new sealed authenticator secret for `owner`; its row ID and the secret.
pub(crate) async fn new_totp(
    conn: &mut PgConnection,
    vault: &Vault,
    owner: Uuid,
    now: Timestamp,
) -> Result<(Uuid, [u8; 20]), OwnerAuthError> {
    let (made, secret) = make_totp(conn, vault, owner).await?;
    db(insert_totp(conn, (made.factor, owner), &made.sealed, (now, None)).await)?;
    Ok((made.factor, secret))
}

/// An authenticator secret made but not yet registered: the row ID it will have, which its seal
/// names, and the sealed secret (L-0437).
#[derive(Serialize, Deserialize)]
pub(crate) struct MadeTotp {
    pub(crate) factor: Uuid,
    pub(crate) sealed: Vec<u8>,
}

/// Makes a sealed authenticator secret for `owner` and stores nothing.
pub(crate) async fn make_totp(
    conn: &mut PgConnection,
    vault: &Vault,
    owner: Uuid,
) -> Result<(MadeTotp, [u8; 20]), OwnerAuthError> {
    let secret = random::<20>()?;
    let factor = db(new_factor_id(conn).await)?;
    let sealed = vault
        .seal_owner_totp((factor, owner), &secret)
        .map_err(|_| OwnerAuthError::Vault)?;
    Ok((MadeTotp { factor, sealed }, secret))
}

/// Registers `made` for `owner` when `code` is its code at `now`, that code used up; `false`,
/// with nothing registered, for any other code (L-0437). It works from `usable_from`, or at once
/// for `None` (D-7680).
pub(crate) async fn register_totp(
    conn: &mut PgConnection,
    owner: Uuid,
    (vault, made, code): (&Vault, &MadeTotp, &str),
    (now, usable_from): (Timestamp, Option<Timestamp>),
) -> Result<bool, OwnerAuthError> {
    let secret = vault
        .open_owner_totp((made.factor, owner), &made.sealed)
        .map_err(|_| OwnerAuthError::Vault)?;
    let secs = u64::try_from(now.as_second()).unwrap_or(0);
    let step = totp(secret.to_vec()).and_then(|t| t.check(code.trim(), secs));
    let Some(step) = step.and_then(|s| i64::try_from(s).ok()) else {
        return Ok(false);
    };
    db(insert_totp(conn, (made.factor, owner), &made.sealed, (now, usable_from)).await)?;
    db(use_totp_step(conn, made.factor, step).await)
}

/// Whether `code` is a good, unused code of one of `owner`'s authenticators at `now`; the step it
/// names is used up (RFC 6238 section 5.2). With no vault it fails, so no code is ever checked
/// against a secret that was not sealed.
pub(crate) async fn totp_ok(
    conn: &mut PgConnection,
    owner: Uuid,
    (vault, code): (Option<&Vault>, &str),
    now: Timestamp,
) -> Result<bool, OwnerAuthError> {
    let vault = vault.ok_or(OwnerAuthError::Vault)?;
    let secs = u64::try_from(now.as_second()).unwrap_or(0);
    for (factor, sealed) in db(totp_factors(conn, owner, now).await)? {
        let Ok(secret) = vault.open_owner_totp((factor, owner), &sealed) else {
            tracing::warn!(%factor, "a stored owner authenticator secret can't be opened");
            continue;
        };
        let step = totp(secret.to_vec()).and_then(|t| t.check(code.trim(), secs));
        if let Some(step) = step.and_then(|s| i64::try_from(s).ok()) {
            return db(use_totp_step(conn, factor, step).await);
        }
    }
    Ok(false)
}

fn totp(secret: Vec<u8>) -> Option<totp_rs::Totp> {
    totp_rs::Builder::new().with_secret(secret).build().ok()
}

/// How many authenticator secrets are sealed under a `VAULT_KEY` version below the active one
/// (PRIV-024).
///
/// # Errors
/// [`OwnerAuthError::Database`].
pub async fn owner_totp_backlog(
    conn: &mut PgConnection,
    vault: &Vault,
) -> Result<u64, OwnerAuthError> {
    let old = db(totp_under_older_key(conn, i32::from(vault.seal_version())).await)?;
    Ok(old.len() as u64)
}

/// Re-seals every authenticator secret under an older `VAULT_KEY` version with the active one, in
/// place and in one transaction, with one audit row each; returns how many moved (PRIV-024). `conn`
/// is the migration role's: the app role cannot change a stored secret.
///
/// # Errors
/// [`OwnerAuthError::Vault`] when one does not open, or [`OwnerAuthError::Database`]; nothing
/// moves then.
pub async fn reseal_owner_totp(
    conn: &mut PgConnection,
    vault: &Vault,
) -> Result<u64, OwnerAuthError> {
    let mut tx = db(conn.begin().await)?;
    let old = db(totp_under_older_key(&mut tx, i32::from(vault.seal_version())).await)?;
    for (factor, owner, sealed) in &old {
        let row = (*factor, *owner);
        let again = vault
            .open_owner_totp(row, sealed)
            .and_then(|secret| vault.seal_owner_totp(row, &secret))
            .map_err(|_| OwnerAuthError::Vault)?;
        db(reseal_totp(&mut tx, *factor, &again).await)?;
        let entry = AuditEntry {
            actor: Actor::System,
            action: "portals.owner_factor_resealed",
            subject_kind: "portals.owner_factor",
            subject_id: *factor,
            change: Change::Action,
        };
        db(audit(&mut tx, &entry).await)?;
    }
    db(tx.commit().await)?;
    Ok(old.len() as u64)
}

/// A new factor's ID, made first because the seal of its secret names it (L-0393).
async fn new_factor_id(conn: &mut PgConnection) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT gen_random_uuid() AS "id!""#)
        .fetch_one(conn)
        .await
}

/// Registers TOTP authenticator `factor` of `owner` with its `sealed` secret (L-0393).
async fn insert_totp(
    conn: &mut PgConnection,
    (factor, owner): (Uuid, Uuid),
    sealed: &[u8],
    (now, usable_from): (Timestamp, Option<Timestamp>),
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO portals.owner_factor \
         (id, owner_id, kind, totp_secret, created_at, usable_from) \
         VALUES ($1, $2, 'totp', $3, $4, $5)",
        factor,
        owner,
        sealed,
        now.to_sqlx(),
        usable_from.map(|t| t.to_sqlx()) as _,
    )
    .execute(conn)
    .await
    .map(|_| ())
}

/// The authenticators whose secret is sealed under a key version below `seal`: row ID, owner
/// and sealed secret (PRIV-024, L-0393).
async fn totp_under_older_key(
    conn: &mut PgConnection,
    seal: i32,
) -> Result<Vec<(Uuid, Uuid, Vec<u8>)>, sqlx::Error> {
    let rows = sqlx::query!(
        "SELECT id, owner_id, totp_secret AS \"sealed!\" FROM portals.owner_factor \
         WHERE kind = 'totp' \
         AND get_byte(totp_secret, 0) * 256 + get_byte(totp_secret, 1) < $1 ORDER BY id",
        seal
    )
    .fetch_all(conn)
    .await?;
    let row = rows.into_iter().map(|r| (r.id, r.owner_id, r.sealed));
    Ok(row.collect())
}

/// Replaces factor `factor`'s sealed secret; only the migration role may (PRIV-024, L-0393).
async fn reseal_totp(
    conn: &mut PgConnection,
    factor: Uuid,
    sealed: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE portals.owner_factor SET totp_secret = $2 WHERE id = $1",
        factor,
        sealed
    )
    .execute(conn)
    .await
    .map(|_| ())
}

/// The owner's TOTP factors and their sealed secrets.
async fn totp_factors(
    conn: &mut PgConnection,
    owner: Uuid,
    now: Timestamp,
) -> Result<Vec<(Uuid, Vec<u8>)>, sqlx::Error> {
    let rows = sqlx::query!(
        "SELECT id, totp_secret AS \"secret!\" FROM portals.owner_factor \
         WHERE owner_id = $1 AND kind = 'totp' AND (usable_from IS NULL OR usable_from <= $2) \
         ORDER BY created_at, id",
        owner,
        now.to_sqlx()
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.secret)).collect())
}

/// Accepts TOTP step `step` for `factor` only if it is later than the last one accepted, so a
/// code is never accepted twice (RFC 6238 section 5.2).
async fn use_totp_step(
    conn: &mut PgConnection,
    factor: Uuid,
    step: i64,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        "UPDATE portals.owner_factor SET totp_last_step = $2 \
         WHERE id = $1 AND (totp_last_step IS NULL OR totp_last_step < $2)",
        factor,
        step
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}
