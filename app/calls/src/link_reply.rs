//! The business's "LINK <PIN>" reply that links a blocked phone (CALL-011, CALL-003, CALL-012,
//! CALL-025; D-311, D-1696, D-1755, D-2247, D-3079, T391).
//!
//! T390's `link_after_dial` stores one pending link per line after a blocked call connected it
//! (`calls.link_request`, the caller's keyed `sender-dir` digests only). [`link_reply`] is called
//! by the inbound text route, in the delivery's transaction, for a text from a linked business
//! phone that [`link_pin`] reads as `LINK` and 4 digits. It links only when, in order: the
//! replying phone has fewer than 3 refused LINK replies this Arizona day (counted by its keyed
//! digest in `calls.link_reply_refusal`, never its number; past 3 the PIN is never compared, so
//! the reply is no PIN oracle), it is the business's main phone (CALL-012), and a live pending link
//! (`now < expires_at`, never used) on an open line of that same business has a stored PIN equal
//! to the digits, and no other live pending link of it does (D-3567). Then, in a savepoint:
//! `businesses::api::link_by_reply` adds a staff phone linked as by the owner (BIZ-033) with its
//! audit row, `messaging::api::sender_put_pending` files the pending digests under it (a digest
//! another phone holds refuses), the pending link is marked used and its digests deleted. A
//! transaction lock on the replying phone's digest serialises its LINK replies (D-3567).
//! Anything else is [`LinkReply::Refused`] with no change but one more refusal counted. Pending
//! links no longer live and used ones of the business are deleted when met. Nothing here logs or stores a number or a PIN (PRIV-002, PRIV-016).
//!
//! [`link_by_action`] (T458, D-3675) links the same pending link for the signed-in person who
//! pressed the email's "Link this phone" link, with no PIN: a live, unused pending link of the
//! person's own business is locked, then, in a savepoint, `businesses::api::link_pending_phone`
//! adds the phone (the owner's approved; a "Confirm and billing" member's waiting for the
//! owner, CALL-012, BIZ-033), the digests are filed, a member's line is held out of the sender
//! directory (`messaging::api::sender_hold`) until the owner's `approve_phone` releases it, and
//! the pending link is marked used with its digests deleted. Anything else is
//! [`LinkAction::Refused`] with no change at all (no refusal is counted: the session, not a PIN,
//! proves the person).

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::{
    Acting, BusinessesError, is_main_phone, link_by_reply, link_pending_phone,
};
use laftly_messaging::api::{OutboxError, sender_hold, sender_line, sender_put_pending};
use laftly_privacy::api::{IndexPurpose, Vault, normalize_phone};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::CallsError;
use crate::pins::arizona_day;
use crate::routing::JobPin;

/// Refused LINK replies a phone may send per Arizona day before every LINK from it is refused
/// unread (CALL-025's per-call PIN count, D-3079).
pub const LINK_REFUSALS_PER_DAY: i16 = 3;

/// How a LINK reply ended; both answer the sender the same way: nothing (D-3079).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkReply {
    /// The blocked phone is now a staff phone of the replying business.
    Linked,
    /// Nothing changed but the phone's refusal count.
    Refused,
}

/// The 4 PIN digits of a text that is exactly `LINK` and 4 digits, any case, any spaces around
/// or between (CALL-011, D-3079); any other text is `None` and keeps its usual path.
#[must_use]
pub fn link_pin(text: &str) -> Option<&str> {
    let mut words = text.split_whitespace();
    let (word, pin) = (words.next()?, words.next()?);
    let pin_shaped = pin.len() == 4 && pin.bytes().all(|b| b.is_ascii_digit());
    (words.next().is_none() && word.eq_ignore_ascii_case("link") && pin_shaped).then_some(pin)
}

/// Handles business `business`'s LINK reply from linked phone `from` with `pin` at `now`, on the
/// caller's transaction (CALL-011, CALL-003, CALL-012, CALL-025, D-3079): links the pending
/// blocked phone as a staff phone, or refuses with no change but the daily refusal count.
///
/// # Errors
///
/// [`CallsError::Database`], `Ops` (an audit row) or `Messaging`.
pub async fn link_reply(
    conn: &mut PgConnection,
    vault: &Vault,
    (business, from): (Uuid, &SecretString),
    pin: &str,
    now: Timestamp,
) -> Result<LinkReply, CallsError> {
    let Ok(phone) = normalize_phone(from.expose_secret()) else {
        return Ok(LinkReply::Refused);
    };
    let keys = vault.blind_index(IndexPurpose::SenderDir, &phone);
    lock_phone(conn, &keys).await?;
    if refusals_today(conn, &keys, now).await? >= LINK_REFUSALS_PER_DAY {
        return Ok(LinkReply::Refused);
    }
    forget_spent(conn, business, now).await?;
    let linked = match matching_request(conn, vault, (business, from), pin, now).await? {
        Some(request) => link_request(conn, business, request, now).await?,
        None => false,
    };
    if linked {
        return Ok(LinkReply::Linked);
    }
    count_refusal(conn, &keys, now).await?;
    Ok(LinkReply::Refused)
}

/// Holds the phone's transaction locks, one per index-key version of its digest, until the
/// caller's transaction ends, so parallel LINK replies from one phone read and count refusals one
/// at a time and never compare more than 3 PINs a day (CALL-025, D-3567). While a key rotation
/// rolls out, an instance that knows only the old key and one that knows both share the old
/// digest's lock (L-2373, D-7653). Each lock is its own statement, in ascending digest order, so
/// two replies never wait for each other in a circle (as `messaging`'s opt-out, D-4418).
async fn lock_phone(conn: &mut PgConnection, keys: &[(u16, [u8; 32])]) -> Result<(), CallsError> {
    let mut digests: Vec<&[u8; 32]> = keys.iter().map(|(_, digest)| digest).collect();
    digests.sort_unstable();
    for digest in digests {
        sqlx::query_scalar!(
            r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(
             hashtextextended(encode($1::bytea, 'hex'), 391))) AS lock"#,
            digest.as_slice()
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| CallsError::Database)?;
    }
    Ok(())
}

/// The most refusals any of the phone's key versions holds today (CALL-025).
async fn refusals_today(
    conn: &mut PgConnection,
    keys: &[(u16, [u8; 32])],
    now: Timestamp,
) -> Result<i16, CallsError> {
    let (versions, digests) = split(keys);
    let refused = sqlx::query_scalar!(
        "SELECT max(r.refused) FROM calls.link_reply_refusal r \
         JOIN unnest($1::int4[], $2::bytea[]) AS k(v, d) ON r.key_version = k.v AND r.digest = k.d \
         WHERE r.az_day = $3",
        &versions,
        &digests,
        arizona_day(now).to_sqlx() as _
    )
    .fetch_one(conn)
    .await
    .map_err(|_| CallsError::Database)?;
    Ok(refused.unwrap_or(0))
}

/// Counts one more refused LINK today under each of the phone's key versions, at most 3.
async fn count_refusal(
    conn: &mut PgConnection,
    keys: &[(u16, [u8; 32])],
    now: Timestamp,
) -> Result<(), CallsError> {
    let (versions, digests) = split(keys);
    sqlx::query!(
        "INSERT INTO calls.link_reply_refusal (key_version, digest, az_day, refused) \
         SELECT v::smallint, d, $3, 1 FROM unnest($1::int4[], $2::bytea[]) AS k(v, d) \
         ON CONFLICT (key_version, digest, az_day) \
         DO UPDATE SET refused = LEAST(calls.link_reply_refusal.refused + 1, 3)",
        &versions,
        &digests,
        arizona_day(now).to_sqlx() as _
    )
    .execute(conn)
    .await
    .map_err(|_| CallsError::Database)?;
    Ok(())
}

/// Deletes `business`'s pending links no longer live or already used, with their digests.
async fn forget_spent(
    conn: &mut PgConnection,
    business: Uuid,
    now: Timestamp,
) -> Result<(), CallsError> {
    sqlx::query!(
        "DELETE FROM calls.link_request WHERE business_id = $1 \
         AND (expires_at <= $2 OR used_at IS NOT NULL)",
        business,
        now.to_sqlx() as _
    )
    .execute(conn)
    .await
    .map_err(|_| CallsError::Database)?;
    Ok(())
}

/// The one live, unused pending link on an open line of `business` whose stored PIN is `pin`, when
/// `from` is the business's main phone (CALL-012); locked for the link. PINs are unique per pool
/// number only, so two lines of one business can share one: then nothing matches, the reply fails
/// closed (D-3567).
async fn matching_request(
    conn: &mut PgConnection,
    vault: &Vault,
    (business, from): (Uuid, &SecretString),
    pin: &str,
    now: Timestamp,
) -> Result<Option<Uuid>, CallsError> {
    let main = match sender_line(conn, vault, from.expose_secret()).await {
        Ok(Some((owner, line))) if owner == business => is_main_phone(conn, business, line)
            .await
            .map_err(|_| CallsError::Database)?,
        Ok(_) | Err(OutboxError::BadPhone) => false,
        Err(_) => return Err(CallsError::Messaging),
    };
    if !main {
        return Ok(None);
    }
    let live = sqlx::query!(
        "SELECT r.id, p.pin FROM calls.link_request r \
         JOIN calls.number_pool p ON p.id = r.line_id \
         WHERE r.business_id = $1 AND p.business_id = $1 AND p.closed_at IS NULL \
         AND r.used_at IS NULL AND r.expires_at > $2 ORDER BY r.requested_at FOR UPDATE OF r",
        business,
        now.to_sqlx() as _
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| CallsError::Database)?;
    let mut matched = Vec::new();
    for row in live {
        let stored = row.pin.as_deref().and_then(JobPin::parse);
        if stored.is_some_and(|p| p.digits() == pin) {
            matched.push(row.id);
        }
    }
    Ok(match matched[..] {
        [one] => Some(one),
        _ => None,
    })
}

/// In a savepoint: the staff phone, its sender-directory digests, the pending link marked used
/// and its digests deleted (CALL-011, BIZ-033). A digest another phone holds rolls it all back
/// and answers false.
async fn link_request(
    conn: &mut PgConnection,
    business: Uuid,
    request: Uuid,
    now: Timestamp,
) -> Result<bool, CallsError> {
    let mut tx = conn.begin().await.map_err(|_| CallsError::Database)?;
    let line = link_by_reply(&mut tx, business, now)
        .await
        .map_err(businesses_error)?;
    if !file_and_use(&mut tx, (business, line), (request, false), now).await? {
        return Ok(false);
    }
    tx.commit().await.map_err(|_| CallsError::Database)?;
    Ok(true)
}

/// A `businesses` failure as this crate's: its audit row is `Ops`, anything else `Database`.
fn businesses_error(error: BusinessesError) -> CallsError {
    match error {
        BusinessesError::Audit => CallsError::Ops,
        _ => CallsError::Database,
    }
}

/// On the caller's savepoint: files pending link `request`'s digests as phone `line` of
/// `business` (deleting them from the pending link), holds the line out of the sender directory
/// when `hold` (a member's link, BIZ-033), and marks the pending link used (CALL-011). False,
/// for the caller to roll back, when another phone holds a digest.
async fn file_and_use(
    tx: &mut PgConnection,
    (business, line): (Uuid, Uuid),
    (request, hold): (Uuid, bool),
    now: Timestamp,
) -> Result<bool, CallsError> {
    let rows = sqlx::query!(
        "DELETE FROM calls.link_request_digest WHERE request_id = $1 \
         RETURNING index_version, digest",
        request
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| CallsError::Database)?;
    let digests: Vec<(u16, [u8; 32])> = rows
        .into_iter()
        .filter_map(|r| {
            Some((
                u16::try_from(r.index_version).ok()?,
                r.digest.try_into().ok()?,
            ))
        })
        .collect();
    let mut filed = sender_put_pending(&mut *tx, (business, line), &digests).await;
    if hold && filed.is_ok() {
        filed = sender_hold(&mut *tx, line).await;
    }
    match filed {
        Ok(()) => {}
        Err(OutboxError::SenderTaken) => return Ok(false),
        Err(_) => return Err(CallsError::Messaging),
    }
    sqlx::query!(
        "UPDATE calls.link_request SET used_at = $2 WHERE id = $1",
        request,
        now.to_sqlx() as _
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| CallsError::Database)?;
    Ok(true)
}

/// CALL-011, BIZ-038, D-3675: the ID of line `line`'s pending link while it is live at `now`
/// (never used, `now` before its `expires_at`): the object an email's "Link this phone" link
/// names. `None` when the line has none.
///
/// # Errors
///
/// [`CallsError::Database`].
pub async fn pending_link(
    conn: &mut PgConnection,
    line: Uuid,
    now: Timestamp,
) -> Result<Option<Uuid>, CallsError> {
    sqlx::query_scalar!(
        "SELECT id FROM calls.link_request \
         WHERE line_id = $1 AND used_at IS NULL AND expires_at > $2",
        line,
        now.to_sqlx() as _
    )
    .fetch_optional(conn)
    .await
    .map_err(|_| CallsError::Database)
}

/// How a "Link this phone" action ended (CALL-011, CALL-012, D-3675).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkAction {
    /// The owner linked the blocked phone: it works at once.
    Linked,
    /// A "Confirm and billing" member linked it: it works only after the owner approves it
    /// (BIZ-033).
    Waiting,
    /// Nothing changed: the pending link is expired, used, unknown or another business's, the
    /// person may not link a phone, or another phone already holds the number's digest.
    Refused,
}

/// CALL-011, CALL-012, BIZ-033, D-3675: links pending link `request`'s blocked phone for the
/// signed-in person `by`, on the caller's transaction. Only a live pending link (`now` before
/// its `expires_at`, never used) of `by.business` links, in a savepoint: the staff phone
/// (`businesses::api::link_pending_phone`), its digests in the sender directory, held out of it
/// for a member's link until the owner approves, the pending link marked used and its digests
/// deleted. Every refusal changes nothing. No number or PIN is read, stored or logged
/// (PRIV-002, PRIV-016).
///
/// # Errors
///
/// [`CallsError::Database`], `Ops` (an audit row) or `Messaging`.
pub async fn link_by_action(
    conn: &mut PgConnection,
    by: Acting,
    request: Uuid,
    now: Timestamp,
) -> Result<LinkAction, CallsError> {
    let mut tx = conn.begin().await.map_err(|_| CallsError::Database)?;
    let live = sqlx::query_scalar!(
        "SELECT id FROM calls.link_request WHERE id = $1 AND business_id = $2 \
         AND used_at IS NULL AND expires_at > $3 FOR UPDATE",
        request,
        by.business,
        now.to_sqlx() as _
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| CallsError::Database)?;
    if live.is_none() {
        return Ok(LinkAction::Refused);
    }
    let phone = link_pending_phone(&mut tx, by, now).await;
    let Some(phone) = phone.map_err(businesses_error)? else {
        return Ok(LinkAction::Refused);
    };
    let target = (by.business, phone.line);
    if !file_and_use(&mut tx, target, (request, !phone.approved), now).await? {
        return Ok(LinkAction::Refused);
    }
    tx.commit().await.map_err(|_| CallsError::Database)?;
    Ok(if phone.approved {
        LinkAction::Linked
    } else {
        LinkAction::Waiting
    })
}

/// The keys as the two arrays the queries unnest.
fn split(keys: &[(u16, [u8; 32])]) -> (Vec<i32>, Vec<Vec<u8>>) {
    keys.iter()
        .map(|(v, d)| (i32::from(*v), d.to_vec()))
        .unzip()
}
