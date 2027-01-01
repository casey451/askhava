//! Finds and clears a sender's data when the under-18 stop needs it.
//!
//! Job links stay after a request closes, so every job of the sender is found. Under 13, the
//! content of all their requests goes. Consent, opt-out and IDs-only records stay.
//! Requirements: INT-038.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_privacy::api::{purge_contact, purge_photos};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, IntakeError};

/// INT-038: the stopped request's durable job IDs, including its first job.
pub(crate) async fn own_jobs(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT job_id AS "job!" FROM intake.request_job WHERE conversation_id = $1
           UNION SELECT job_id AS "job!" FROM intake.conversation WHERE id = $1 AND job_id IS NOT NULL"#,
        conversation,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// INT-038, PRIV-007, PRIV-008, PRIV-027: remove every request's content under the
/// homeowner lock. Any failure rolls back the caller's stop transaction.
pub(crate) async fn purge_sender(
    tx: &mut PgConnection,
    (homeowner, contact): (Uuid, Uuid),
    at: Timestamp,
) -> Result<(), IntakeError> {
    for job in crate::purge::jobs_of_contact(tx, contact).await? {
        purge_photos(tx, job)
            .await
            .map_err(|_| IntakeError::Vault)?;
        laftly_quotes::api::purge_job_text(tx, job)
            .await
            .map_err(|_| IntakeError::Quotes)?;
        laftly_privacy::api::delete_job_words(tx, job)
            .await
            .map_err(|_| IntakeError::Vault)?;
    }
    for request in crate::api::conversations_of_contact(tx, contact).await? {
        laftly_quotes::api::purge_job_text(tx, request)
            .await
            .map_err(|_| IntakeError::Quotes)?;
        laftly_privacy::api::delete_job_words(tx, request)
            .await
            .map_err(|_| IntakeError::Vault)?;
        models::purge_request(tx, request, homeowner).await?;
    }
    let helps = laftly_ops::api::help_requests_of_homeowner(tx, contact)
        .await
        .map_err(|_| IntakeError::Database)?;
    for help in helps {
        laftly_privacy::api::delete_job_words(tx, help)
            .await
            .map_err(|_| IntakeError::Vault)?;
    }
    laftly_messaging::api::queue_contact_body_deletes_now(tx, contact, at)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    // The web caller must detach its current marker before this sender-wide delete.
    sqlx::query!(
        "DELETE FROM intake.web_chat_session WHERE contact_id = $1",
        contact
    )
    .execute(&mut *tx)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    purge_contact(tx, contact)
        .await
        .map_err(|_| IntakeError::Vault)?;
    Ok(())
}
