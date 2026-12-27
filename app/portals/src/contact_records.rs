//! What `portals` still holds for a homeowner's contact, asked before that contact is deleted.
//!
//! A number that was only typed is deleted after a while. A sign-in with a right code ends that at
//! once ([`crate::homeowner_portal::finish_sign_in`]), because the rows read here are themselves
//! deleted in time.
//! Requirements: PRIV-032, SEC-008, SEC-055.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::session::PortalsError;

/// How long after its send an unused code counts as pending; a code works for 10 minutes.
const PENDING_CODE: SignedDuration = SignedDuration::from_hours(24);

/// PRIV-032: whether `contact` signed in to the homeowner portal or used any texted code there.
///
/// # Errors
///
/// [`PortalsError::Database`].
pub async fn contact_used_a_code(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<bool, PortalsError> {
    sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM portals.session s WHERE s.actor_id = $1)
             OR EXISTS (SELECT 1 FROM portals.code_challenge c WHERE c.used_at IS NOT NULL
               AND (c.subject_id = $1 OR c.actor_id = $1))) AS "kept!""#,
        contact
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(PortalsError::Database))
}

/// PRIV-032: whether a texted code for `contact` was sent in the 24 hours before `now`.
///
/// # Errors
///
/// [`PortalsError::Database`].
pub async fn contact_code_pending(
    db: &mut PgConnection,
    contact: Uuid,
    now: Timestamp,
) -> Result<bool, PortalsError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM portals.code_challenge c
             WHERE (c.subject_id = $1 OR c.actor_id = $1) AND c.sent_at > $2) AS "pending!""#,
        contact,
        (now - PENDING_CODE).to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(PortalsError::Database))
}
