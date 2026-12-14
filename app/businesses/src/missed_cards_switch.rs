//! The owner's switch for the monthly missed-cards account email (BIZ-044; T685, D-331, D-1994,
//! D-7247).
//!
//! The switch is `businesses.business.missed_cards_email` (migration 0230), on by default.
//! [`missed_cards_email_on`] is what the `picks.missed_cards_email` run reads before it sends: it
//! answers `false` for a business that left (`removed`), since leaving stops all notices (BIZ-051).
//! [`set_missed_cards_email`] is the owner's write: only the current, not-removed owner of a
//! business that has not left can change it, so a team member's attempt changes nothing. No portal page calls the write yet
//! (D-7247, logged in `docs/for-casey-review.md`). IDs and a flag only; no contact value.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::BusinessesError;
use crate::team::Acting;

/// BIZ-044, BIZ-051, D-1994, D-7263: whether `business` gets the monthly missed-cards email (the
/// owner left the switch on and the business has not left, `removed`).
///
/// # Errors
///
/// [`BusinessesError::UnknownBusiness`] when no business has the ID;
/// [`BusinessesError::Database`].
pub async fn missed_cards_email_on(
    db: &mut PgConnection,
    business: Uuid,
) -> Result<bool, BusinessesError> {
    let on = sqlx::query_scalar!(
        r#"SELECT missed_cards_email AND status <> 'removed' AS "on!"
             FROM businesses.business WHERE id = $1"#,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(|_| BusinessesError::Database)?;
    on.ok_or(BusinessesError::UnknownBusiness)
}

/// BIZ-044, BIZ-051, D-7247, D-7263: the owner turns the monthly missed-cards email on or off for
/// their business while it has not left.
///
/// # Errors
///
/// [`BusinessesError::Refused`] when `by` is not the business's current owner or the business
/// left (nothing changes);
/// [`BusinessesError::Database`].
pub async fn set_missed_cards_email(
    db: &mut PgConnection,
    by: Acting,
    on: bool,
) -> Result<(), BusinessesError> {
    let done = sqlx::query!(
        "UPDATE businesses.business b SET missed_cards_email = $3 \
         WHERE b.id = $2 AND b.status <> 'removed' AND EXISTS (SELECT 1 FROM businesses.team_member m \
           WHERE m.id = $1 AND m.business_id = b.id AND m.is_owner AND m.removed_at IS NULL)",
        by.member,
        by.business,
        on
    )
    .execute(db)
    .await
    .map_err(|_| BusinessesError::Database)?;
    match done.rows_affected() {
        1 => Ok(()),
        _ => Err(BusinessesError::Refused),
    }
}
