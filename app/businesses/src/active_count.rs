//! Counts the active and waitlisted businesses in a trade.
//!
//! [`active_in_category`] counts active businesses that ticked any job type in the trade, whatever
//! towns they serve; `quotes` uses it to decide whether a trade may take requests.
//! [`waitlist_counts`] serves the public business page.
//! Requirements: INT-017, LIC-046, OPS-006, WEB-020.

use std::collections::BTreeMap;

use laftly_core::api::database_failure;
use sqlx::PgConnection;

use crate::models::BusinessesError;

/// LIC-046, OPS-006: the active businesses with a ticked job type in `category`, in any
/// town; paused and removed businesses are not counted.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn active_in_category(
    conn: &mut PgConnection,
    category: &str,
) -> Result<u32, BusinessesError> {
    let n = sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM businesses.business b WHERE b.status = 'active' \
         AND EXISTS (SELECT 1 FROM businesses.job_type_choice c \
                     WHERE c.business_id = b.id AND c.category = $1)",
        category
    )
    .fetch_one(conn)
    .await
    .map_err(database_failure(BusinessesError::Database))?;
    Ok(u32::try_from(n).unwrap_or(u32::MAX))
}

/// WEB-020: for each of `categories`, the waitlisted businesses that chose it at
/// sign-up, as `trade_count` counts one; a category nobody chose is left out. One statement however
/// many categories.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn waitlist_counts(
    conn: &mut PgConnection,
    categories: &[String],
) -> Result<BTreeMap<String, u32>, BusinessesError> {
    let rows = sqlx::query!(
        "SELECT t.code AS \"code!\", count(DISTINCT b.id) AS \"n!\" \
         FROM businesses.business b JOIN businesses.signup s ON s.business_id = b.id \
         CROSS JOIN LATERAL unnest(s.trades) AS t (code) \
         WHERE b.status = 'waitlist' AND t.code = ANY ($1) GROUP BY t.code",
        categories
    )
    .fetch_all(conn)
    .await
    .map_err(database_failure(BusinessesError::Database))?;
    let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
    Ok(rows.into_iter().map(|r| (r.code, count(r.n))).collect())
}
