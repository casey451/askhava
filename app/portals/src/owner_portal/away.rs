//! The owner's return date for HELP and the business portal. No deadlines move.
//! Requirements: OPS-026, SEC-043, SEC-006.

use super::{
    OwnerAction, OwnerPrincipal, OwnerToolError, PgConnection, SettingsNotice, Timestamp,
    fresh_factor, store,
};
use jiff::civil::Date;
use laftly_core::api::arizona_time;

/// The owner settings page posts the date here.
pub const OWNER_AWAY_ROUTE: &str = "/owner/away";

/// OPS-026: display the last saved date, including a past date that no longer affects messages.
pub(super) async fn saved_date(db: &mut PgConnection) -> Result<String, OwnerToolError> {
    let stored = laftly_ops::api::away_until(db).await.map_err(store)?;
    Ok(stored.map(|date| date.to_string()).unwrap_or_default())
}

/// OPS-026, SEC-043: set the return date or clear it with an explicitly blank field.
/// An invalid date keeps the old setting. A successful change and its audit row commit together.
///
/// # Errors
/// A stale factor or a database failure prevents the change.
pub async fn owner_away(
    db: &mut PgConnection,
    principal: &OwnerPrincipal,
    value: &str,
    now: Timestamp,
) -> Result<SettingsNotice, OwnerToolError> {
    fresh_factor(
        db,
        principal,
        (OwnerAction::Settings, OWNER_AWAY_ROUTE),
        now,
    )
    .await?;
    let until = if value.is_empty() {
        None
    } else {
        let Ok(date) = value.parse::<Date>() else {
            return Ok(SettingsNotice::AwayInvalid);
        };
        if date.to_string() != value || date < arizona_time(now).date() {
            return Ok(SettingsNotice::AwayInvalid);
        }
        Some(date)
    };
    laftly_ops::api::set_away_until(db, until, principal.owner(), now)
        .await
        .map_err(store)?;
    Ok(SettingsNotice::AwaySaved)
}
