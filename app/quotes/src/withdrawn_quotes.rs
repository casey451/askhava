//! The withdrawn quotes still held on a homeowner's jobs, for her "Download my data" file (T820,
//! D-5399, D-5526, D-5709; PRIV-031).
//!
//! A withdrawal only sets `withdrawn_at` (`edit_withdraw`), so the business's words stay stored
//! while `page_quotes` blanks them on her page. [`withdrawn_quotes`] reads those words back for the
//! jobs the caller names (her own, from `intake::api::jobs_of_contact`); `page_quotes` and her page
//! are unchanged.

use jiff::Timestamp;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::QuotesError;

/// One confirmed quote that its business withdrew, with the words it still holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawnQuote {
    /// The job it was given on.
    pub job: Uuid,
    /// The business that gave and withdrew it.
    pub business: Uuid,
    /// When it was received.
    pub received_at: Timestamp,
    /// The business's own wording.
    pub original: String,
}

/// PRIV-031, D-5526: every confirmed, withdrawn quote on `jobs`, in arrival order (time received,
/// then business ID); only those jobs' rows are read.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn withdrawn_quotes(
    db: &mut PgConnection,
    jobs: &[Uuid],
) -> Result<Vec<WithdrawnQuote>, QuotesError> {
    let rows = sqlx::query!(
        "SELECT job_id, business_id, received_at, original FROM quotes.quote \
         WHERE job_id = ANY($1) AND confirmed AND withdrawn_at IS NOT NULL \
         ORDER BY received_at, business_id",
        jobs
    )
    .fetch_all(db)
    .await
    .map_err(|_| QuotesError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| WithdrawnQuote {
            job: r.job_id,
            business: r.business_id,
            received_at: r.received_at.to_jiff(),
            original: r.original,
        })
        .collect())
}

/// PRIV-031: a confirmed quote still held for the download. The original words
/// are free text and must still pass through the portal's contact mask.
pub struct HeldQuote {
    /// Business that quoted.
    pub business: Uuid,
    /// Arrival time, unchanged on edit.
    pub received_at: Timestamp,
    /// The business's own wording.
    pub original: String,
    /// Whether to mark the quote as withdrawn.
    pub withdrawn: bool,
    /// A range entered as such, in cents, never inferred from the wording.
    pub range: Option<(u64, u64)>,
}

/// PRIV-031, D-5526: all confirmed quotes on the caller's own jobs for
/// download only. Keep shown quotes in job order, then withdrawn quotes in
/// arrival order. Read prices and words together so edits cannot mix versions.
///
/// # Errors
/// [`QuotesError::Database`] if the read fails.
pub async fn held_quotes(
    db: &mut PgConnection,
    jobs: &[Uuid],
) -> Result<Vec<HeldQuote>, QuotesError> {
    let rows = sqlx::query!(
        r#"SELECT business_id, received_at, original, withdrawn_at IS NOT NULL AS "withdrawn!",
                  CASE WHEN format = 'range' AND hourly_rate_cents IS NULL THEN low_cents END AS low,
                  CASE WHEN format = 'range' AND hourly_rate_cents IS NULL THEN high_cents END AS high
           FROM quotes.quote WHERE job_id = ANY($1) AND confirmed
           ORDER BY withdrawn_at IS NOT NULL,
                    CASE WHEN withdrawn_at IS NULL THEN array_position($1, job_id) END,
                    received_at, business_id"#,
        jobs
    )
    .fetch_all(db)
    .await
    .map_err(|_| QuotesError::Database)?;
    let cents = |value: Option<i64>| value.and_then(|v| u64::try_from(v).ok());
    Ok(rows
        .into_iter()
        .map(|r| HeldQuote {
            business: r.business_id,
            received_at: r.received_at.to_jiff(),
            original: r.original,
            withdrawn: r.withdrawn,
            range: cents(r.low).zip(cents(r.high)),
        })
        .collect())
}
