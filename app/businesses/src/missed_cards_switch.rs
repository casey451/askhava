//! Holds the owner's switch for the monthly missed-cards email.
//!
//! It is on by default, and [`missed_cards_email_on`] reads it before each send; a business that
//! left always reads off.
//! Not connected yet: no page calls [`set_missed_cards_email`], so an owner can't turn it off (see
//! `docs/status.md`).
//! Requirements: BIZ-044, BIZ-051.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::BusinessesError;
use crate::team::Acting;

/// BIZ-044, BIZ-051: whether `business` gets the monthly missed-cards email (the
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
        r#"SELECT missed_cards_on AND status <> 'removed' AS "on!"
             FROM businesses.business WHERE id = $1"#,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(BusinessesError::Database))?;
    on.ok_or(BusinessesError::UnknownBusiness)
}

/// Not connected yet: no page has the switch (see `docs/status.md`). The owner turns the monthly
/// missed-cards email on or off for their business while it has not left (BIZ-044, BIZ-051).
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
        "UPDATE businesses.business b SET missed_cards_on = $3 \
         WHERE b.id = $2 AND b.status <> 'removed' AND EXISTS (SELECT 1 FROM businesses.team_member m \
           WHERE m.id = $1 AND m.business_id = b.id AND m.is_owner AND m.removed_at IS NULL)",
        by.member,
        by.business,
        on
    )
    .execute(db)
    .await
    .map_err(database_failure(BusinessesError::Database))?;
    match done.rows_affected() {
        1 => Ok(()),
        _ => Err(BusinessesError::Refused),
    }
}
