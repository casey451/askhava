//! CARD-023, PICK-022: the job's own intake answers as `quotes::api::PageParts.answers` pairs for
//! the Quote link's page (`action_links`) and the card's job page (`job_page_route`), T746.
//!
//! `quotes` may not call `intake` (`kit/layers.json`), so the composition root reads them here,
//! through the same mapper the Confirm page uses (`portals::api::bank_answer_pairs`): T745's
//! `intake::api::job_answers` codes, worded from the job's own category set in the question bank
//! (`catalog::api`, D-6117 F3). The contact questions are never included (PRIV-001).

use askhava_portals::api::{PortalsError, bank_answer_pairs};
use sqlx::{PgConnection, types::Uuid};

/// CARD-023, PICK-022: `(question, answer)` pairs for `job`, in question-bank order, on the
/// connection the caller already holds; none for a job no request opened.
///
/// # Errors
/// [`PortalsError::Database`] when the job, the bank or the answers cannot be read.
pub async fn pairs(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Vec<(String, String)>, PortalsError> {
    bank_answer_pairs(db, job).await
}
