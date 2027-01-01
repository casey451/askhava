//! Finds the homeowner behind a critical safety alert, by contact ID only.
//!
//! The alert names an inbound text, and `messaging.inbox_contact` records who sent it. Only
//! `server`'s two owner-call handlers may call [`alert_contact`], and they keep the ID to
//! themselves: no page, payload or log may hold it. It never returns a phone.
//! Requirements: OPS-028, OPS-035.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::OutboxError;

/// The vault contact ID that sent the inbound text `inbox`, or `None` when no
/// `messaging.inbox_contact` row records one, as for an alert that is not about a text (OPS-028,
/// OPS-035).
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn alert_contact(
    db: &mut PgConnection,
    inbox: Uuid,
) -> Result<Option<Uuid>, OutboxError> {
    sqlx::query_scalar!(
        "SELECT contact_id FROM messaging.inbox_contact WHERE inbox_id = $1",
        inbox
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}
