//! Whether a homeowner we can no longer text has an urgent job.
//!
//! `messaging` asks when it gives up on a text and there is no email on file, so the owner's
//! call-back alert can say how soon. The server passes this in, because `messaging` never reads
//! this crate. A read error stays an error: urgency is never guessed.
//! Requirements: INT-023, TXT-015.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::handlers::{CALL_BACK_DAYS, request_urgent};
use crate::models::IntakeError;

/// INT-023, TXT-015: true when the homeowner with vault contact `contact` has, at `now`, an
/// open request, or else a latest one closed within [`CALL_BACK_DAYS`] days, that counts as urgent
/// ([`counts_urgent`](crate::handlers::counts_urgent): emergency, "Today, it's urgent", or a
/// 911-list keyword before "How soon?").
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn contact_urgent(
    db: &mut PgConnection,
    contact: Uuid,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    let since = now - SignedDuration::from_hours(24 * CALL_BACK_DAYS);
    let request = sqlx::query_scalar!(
        "SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE h.contact_id = $1 AND (c.closed_at IS NULL OR c.closed_at >= $2) \
         ORDER BY c.closed_at IS NULL DESC, c.opened_at DESC, c.id LIMIT 1",
        contact,
        since.to_sqlx() as _
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    match request {
        Some(conversation) => request_urgent(db, conversation).await,
        None => Ok(false),
    }
}
