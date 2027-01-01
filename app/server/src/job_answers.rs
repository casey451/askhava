//! Turns a job's stored intake answers into the question and answer lines on a business's page.
//!
//! `quotes` may not call `intake`, so the server reads them for the quote page and the job page. It
//! uses the same wording as the confirm page. The contact questions are never included, because a
//! business sees no contact details before it confirms.
//! Requirements: CARD-023, PICK-022, PRIV-001.

use laftly_portals::api::{PortalsError, bank_answer_pairs};
use sqlx::{PgConnection, types::Uuid};

/// `(question, answer)` pairs for `job`, in question-bank order, on the connection the caller
/// already holds; none for a job no request opened (CARD-023, PICK-022).
///
/// # Errors
/// [`PortalsError::Database`] when the job, the bank or the answers cannot be read.
pub async fn pairs(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Vec<(String, String)>, PortalsError> {
    bank_answer_pairs(db, job).await
}
