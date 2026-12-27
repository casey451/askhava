//! Reads one current member of a business by ID, without the rest of the team.
//!
//! Requirements: BIZ-023, SEC-004, SEC-025.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::team::{Roles, TeamError, TeamMember};

/// BIZ-023, SEC-025: the `member` of `business`, as [`members`](crate::team::members) lists them;
/// `None` for a removed member, another business's or an unknown ID.
///
/// # Errors
///
/// [`TeamError::Database`].
pub async fn current_member(
    conn: &mut PgConnection,
    business: Uuid,
    member: Uuid,
) -> Result<Option<TeamMember>, TeamError> {
    let row = sqlx::query!(
        "SELECT mailbox_id, is_owner, cards_and_quotes, confirm_and_billing \
         FROM businesses.team_member \
         WHERE id = $1 AND business_id = $2 AND removed_at IS NULL",
        member,
        business
    )
    .fetch_optional(conn)
    .await
    .map_err(database_failure(TeamError::Database))?;
    let Some(r) = row else { return Ok(None) };
    let roles = Roles::new(r.cards_and_quotes, r.confirm_and_billing).ok_or(TeamError::Database)?;
    Ok(Some(TeamMember {
        id: member,
        business,
        mailbox: r.mailbox_id,
        owner: r.is_owner,
        roles,
    }))
}
