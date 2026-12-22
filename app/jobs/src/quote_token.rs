//! Quote-page link tokens: reuse, issue, re-issue, revoke and resolve (SEC-037, PICK-028, D-491).
//!
//! The token is `core`'s [`link_token`] of kind `QuotePage` over the job ID and a fresh 128-bit
//! salt; `jobs.quote_token` keeps the salt, the secret's version and the token's SHA256, never
//! the token. An ordinary message calls [`live_or_issue`], which gives back the job's live token,
//! so the links already sent and the page she has open keep working (D-7605). [`issue`] is the
//! deliberate replacement: it revokes the live token in the same transaction, so the old one
//! resolves to nothing (the caller answers 404), as does a revoked one; neither ever comes back,
//! because a new token always has a new salt. [`replace_for`] is [`issue`] for a job whose link went
//! to an address she has since replaced; it notes the browser she did it in, and [`moved_to`] sends
//! that browser alone on from the dead link to the live one. Each issue and revoke writes an audit row in its transaction (JOB-005). The salt
//! with the job ID and the secret reproduces the token on replay; its copy to the off-database
//! stream waits for an `ops` stream event that can carry it (D-817).
//!
//! Lock order (D-7605), for every transaction that touches a link: her `intake.homeowner` row, her
//! request, the waiting pick, the job (several jobs in ID order), the job's token row, which
//! nothing locks before the job, then her stored address. Every function here that writes takes the job
//! row itself: [`issue`], [`live_or_issue`] and [`locked_live`] share it (`FOR KEY SHARE`, what a
//! new token's foreign key needs), [`revoke`] and [`replace_for`] take it alone (`FOR UPDATE`), so
//! a shut-off waits for every message in flight and then sees the token it made.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::{IdSecret, LinkKind, LinkSalt, LinkToken, link_token};
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};
use thiserror::Error;

/// Why a quote-token call failed. No variant carries a token, salt or the database's message.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TokenError {
    /// The OS random source failed, so no salt and no token were made.
    #[error("no random salt could be made")]
    NoRandom,
    /// Another issue for the same job committed its live token first (the one-live-token index),
    /// so nothing was written; the caller may issue again, which revokes that token.
    #[error("another quote-token issue for this job won the race")]
    Busy,
    /// The database refused the statement, or the audit row could not be written.
    #[error("the quote-token database statement failed")]
    Database,
}

/// Issues a new quote-page token for `job` at `at`, revoking any live one first, and returns it
/// for the link (SEC-037). Never log the result.
///
/// # Errors
///
/// [`TokenError::NoRandom`] with nothing kept, [`TokenError::Busy`] when a concurrent
/// issue for `job` committed first, or [`TokenError::Database`].
pub async fn issue(
    db: &mut PgConnection,
    secret: &IdSecret,
    job: Uuid,
    at: Timestamp,
) -> Result<LinkToken, TokenError> {
    let mut tx = db.begin().await.map_err(|_| TokenError::Database)?;
    share_job(&mut tx, job).await?;
    revoke_live(&mut tx, job, at).await?;
    let token = insert(&mut tx, secret, job, at).await?;
    tx.commit().await.map_err(|_| TokenError::Database)?;
    Ok(token)
}

/// The SHA256 of a page's CSRF token: which browser a replacement was made for (SEC-042).
pub type Browser = [u8; 32];

/// Replaces `job`'s live token with [`issue`] and notes `browser`, so [`moved_to`] can send that
/// browser on (SEC-037, TXT-018, D-7605). Returns false, writing nothing, when the job has no live
/// token. Call it in the transaction that stores what made the old link unsafe.
///
/// # Errors
///
/// As [`issue`].
pub async fn replace_for(
    db: &mut PgConnection,
    secret: &IdSecret,
    (job, browser): (Uuid, &Browser),
    at: Timestamp,
) -> Result<bool, TokenError> {
    take_job(db, job).await?;
    if matches!(standing(db, secret, job).await?, Standing::Missing) {
        return Ok(false);
    }
    let hash = issue(db, secret, job, at).await?.hash();
    sqlx::query!(
        "UPDATE jobs.quote_token SET issued_to = $2 WHERE token_hash = $1",
        hash.as_slice(),
        browser.as_slice(),
    )
    .execute(db)
    .await
    .map_err(|_| TokenError::Database)?;
    Ok(true)
}

/// The live token of the job that dead link `old` opened, only when it was made for `browser` by
/// [`replace_for`] (SEC-037, D-7605); `None` for anyone else, and after a later issue or revoke.
/// Never log the result.
///
/// # Errors
///
/// [`TokenError::Database`].
pub async fn moved_to(
    db: &mut PgConnection,
    secret: &IdSecret,
    old: &LinkToken,
    browser: &Browser,
) -> Result<Option<LinkToken>, TokenError> {
    let hash = old.hash();
    let row = sqlx::query!(
        "SELECT n.job_id, n.salt, n.key_version, n.token_hash FROM jobs.quote_token o \
         JOIN jobs.quote_token n ON n.job_id = o.job_id AND n.revoked_at IS NULL \
         WHERE o.token_hash = $1 AND o.revoked_at IS NOT NULL AND n.issued_to = $2",
        hash.as_slice(),
        browser.as_slice(),
    )
    .fetch_optional(db)
    .await
    .map_err(|_| TokenError::Database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let stored = (row.key_version, &row.token_hash[..]);
    reproduce(secret, row.job_id, &row.salt, stored)
}

/// How often [`live_or_issue`] looks again after losing a race before it answers `Busy`.
const TRIES: usize = 3;

/// The quote-page token an ordinary message to the homeowner carries (SEC-037, PICK-010,
/// PICK-028, D-7605): `job`'s live token, reproduced from its salt, or a new one issued at `at`
/// when there is none or `secret` can't reproduce it (`ID_SECRET` changed; that row is revoked).
/// It never revokes a token it could have returned, so messages sent at the same time share one
/// link: the loser of a first-issue race returns the winner's. The row stays locked until the
/// caller's transaction ends. Never log the result.
///
/// # Errors
///
/// [`TokenError::NoRandom`], [`TokenError::Busy`] when other issues for `job` keep winning, or
/// [`TokenError::Database`].
pub async fn live_or_issue(
    db: &mut PgConnection,
    secret: &IdSecret,
    job: Uuid,
    at: Timestamp,
) -> Result<LinkToken, TokenError> {
    share_job(db, job).await?;
    for _ in 0..TRIES {
        let stale = match standing(db, secret, job).await? {
            Standing::Live(token) => return Ok(token),
            Standing::Stale(row) => Some(row),
            Standing::Missing => None,
        };
        match issue_after(db, secret, (job, stale), at).await {
            Err(TokenError::Busy) => {}
            done => return done,
        }
    }
    Err(TokenError::Busy)
}

/// Issues a token for `job` after revoking only the `stale` row, never whatever is live: another
/// sender's token committed since the look must make this one `Busy`, not be revoked.
async fn issue_after(
    db: &mut PgConnection,
    secret: &IdSecret,
    (job, stale): (Uuid, Option<Uuid>),
    at: Timestamp,
) -> Result<LinkToken, TokenError> {
    let mut tx = db.begin().await.map_err(|_| TokenError::Database)?;
    if let Some(row) = stale {
        sqlx::query!(
            "UPDATE jobs.quote_token SET revoked_at = GREATEST($2, issued_at) \
             WHERE id = $1 AND revoked_at IS NULL",
            row,
            at.to_sqlx() as _,
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| TokenError::Database)?;
    }
    let token = insert(&mut tx, secret, job, at).await?;
    tx.commit().await.map_err(|_| TokenError::Database)?;
    Ok(token)
}

/// Stores a new token for `job` with a fresh salt, audited; [`TokenError::Busy`] when the job
/// already has a live one.
async fn insert(
    tx: &mut PgConnection,
    secret: &IdSecret,
    job: Uuid,
    at: Timestamp,
) -> Result<LinkToken, TokenError> {
    let salt = LinkSalt::generate().map_err(|_| TokenError::NoRandom)?;
    let token = link_token(secret, LinkKind::QuotePage, job, &salt);
    let hash = token.hash();
    sqlx::query!(
        "INSERT INTO jobs.quote_token (job_id, salt, key_version, token_hash, issued_at) \
         VALUES ($1, $2, $3, $4, $5)",
        job,
        salt.as_bytes().as_slice(),
        i32::from(secret.version()),
        hash.as_slice(),
        at.to_sqlx() as _,
    )
    .execute(&mut *tx)
    .await
    .map_err(insert_error)?;
    record(tx, job, "quote_token_issued").await?;
    Ok(token)
}

/// [`TokenError::Busy`] for a clash on the one-live-token index (a concurrent issue for the job
/// committed first); [`TokenError::Database`] for anything else. Carries no database message.
fn insert_error(err: sqlx::Error) -> TokenError {
    let live_clash = err
        .as_database_error()
        .is_some_and(|db| db.is_unique_violation() && db.constraint() == Some("quote_token_live"));
    if live_clash {
        TokenError::Busy
    } else {
        TokenError::Database
    }
}

/// Revokes `job`'s live quote-page token at `at`, audited (SEC-037). Returns false, writing
/// nothing, when it had none.
///
/// # Errors
///
/// [`TokenError::Database`].
pub async fn revoke(db: &mut PgConnection, job: Uuid, at: Timestamp) -> Result<bool, TokenError> {
    let mut tx = db.begin().await.map_err(|_| TokenError::Database)?;
    take_job(&mut tx, job).await?;
    if !revoke_live(&mut tx, job, at).await? {
        // Now, not when the connection is next used: the job's lock must not outlive this call.
        tx.rollback().await.map_err(|_| TokenError::Database)?;
        return Ok(false);
    }
    record(&mut tx, job, "quote_token_revoked").await?;
    tx.commit().await.map_err(|_| TokenError::Database)?;
    Ok(true)
}

/// The job a presented token opens, if it is live; `None` for an unknown, replaced or revoked
/// token, which the page answers with 404 (SEC-037). Looks up by hash only.
///
/// # Errors
///
/// [`TokenError::Database`].
pub async fn resolve(db: &mut PgConnection, token: &LinkToken) -> Result<Option<Uuid>, TokenError> {
    let hash = token.hash();
    sqlx::query_scalar!(
        "SELECT job_id FROM jobs.quote_token WHERE token_hash = $1 AND revoked_at IS NULL",
        hash.as_slice(),
    )
    .fetch_optional(db)
    .await
    .map_err(|_| TokenError::Database)
}

/// Marks `job`'s live token revoked at `at`, or at its `issued_at` if `at` is earlier (clock skew
/// between app instances), so the `revoked_at >= issued_at` check never blocks revoking a leaked
/// link; true if there was one.
async fn revoke_live(db: &mut PgConnection, job: Uuid, at: Timestamp) -> Result<bool, TokenError> {
    let done = sqlx::query!(
        "UPDATE jobs.quote_token SET revoked_at = GREATEST($2, issued_at) \
         WHERE job_id = $1 AND revoked_at IS NULL",
        job,
        at.to_sqlx() as _,
    )
    .execute(db)
    .await
    .map_err(|_| TokenError::Database)?;
    Ok(done.rows_affected() > 0)
}

/// Shares `job`'s row with other senders and keeps a shut-off out until the transaction ends (the
/// lock order above). A job that isn't there has no token and takes none.
async fn share_job(db: &mut PgConnection, job: Uuid) -> Result<(), TokenError> {
    sqlx::query_scalar!("SELECT id FROM jobs.job WHERE id = $1 FOR KEY SHARE", job)
        .fetch_optional(db)
        .await
        .map(drop)
        .map_err(|_| TokenError::Database)
}

/// Takes `job`'s row alone, waiting for every sender that shares it, until the transaction ends.
async fn take_job(db: &mut PgConnection, job: Uuid) -> Result<(), TokenError> {
    sqlx::query_scalar!("SELECT id FROM jobs.job WHERE id = $1 FOR UPDATE", job)
        .fetch_optional(db)
        .await
        .map(drop)
        .map_err(|_| TokenError::Database)
}

/// The audit row for an issue or revoke on `job`, by the system (JOB-005, PRIV-028).
async fn record(db: &mut PgConnection, job: Uuid, action: &'static str) -> Result<(), TokenError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action,
        subject_kind: "jobs.job",
        subject_id: job,
        change: Change::Action,
    };
    audit(db, &entry)
        .await
        .map(|_| ())
        .map_err(|_| TokenError::Database)
}

/// SEC-037, PICK-046: reproduce the job's live link for another pending
/// lapse notice. Keep its row locked until the caller commits the notice.
/// Missing, revoked or mismatched tokens are never returned. Never log the result.
///
/// # Errors
///
/// [`TokenError::Database`] if the token row cannot be read.
pub async fn locked_live(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    secret: &IdSecret,
    job: Uuid,
) -> Result<Option<LinkToken>, TokenError> {
    share_job(tx, job).await?;
    match standing(tx, secret, job).await? {
        Standing::Live(token) => Ok(Some(token)),
        Standing::Stale(_) | Standing::Missing => Ok(None),
    }
}

/// What a job's unrevoked token row is to the holder of the current secret.
enum Standing {
    /// The secret reproduces it.
    Live(LinkToken),
    /// Row ID of one made under another secret or version, which can't be reproduced.
    Stale(Uuid),
    /// The job has none.
    Missing,
}

/// Reads and locks `job`'s unrevoked token row; it is [`Standing::Live`] only when the key
/// version matches and the reproduced token's hash is the stored one (SEC-037).
async fn standing(
    db: &mut PgConnection,
    secret: &IdSecret,
    job: Uuid,
) -> Result<Standing, TokenError> {
    let row = sqlx::query!(
        "SELECT id, salt, key_version, token_hash FROM jobs.quote_token \
         WHERE job_id = $1 AND revoked_at IS NULL FOR UPDATE",
        job,
    )
    .fetch_optional(db)
    .await
    .map_err(|_| TokenError::Database)?;
    let Some(row) = row else {
        return Ok(Standing::Missing);
    };
    let stored = (row.key_version, &row.token_hash[..]);
    Ok(reproduce(secret, job, &row.salt, stored)?.map_or(Standing::Stale(row.id), Standing::Live))
}

/// The token `secret` makes for `job` and `salt`, only when it is the stored one: same key
/// `version`, same `hash` (SEC-037).
fn reproduce(
    secret: &IdSecret,
    job: Uuid,
    salt: &[u8],
    (version, hash): (i32, &[u8]),
) -> Result<Option<LinkToken>, TokenError> {
    let salt = LinkSalt::from_bytes(salt).map_err(|_| TokenError::Database)?;
    let token = link_token(secret, LinkKind::QuotePage, job, &salt);
    let same = version == i32::from(secret.version()) && token.hash().as_slice() == hash;
    Ok(same.then_some(token))
}
