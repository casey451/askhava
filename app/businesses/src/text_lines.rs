//! Lists the phones a member linked, for the page where they agree to texts.
//!
//! [`member_text_lines`] gives each phone's ID, last 4 digits, number version and whether it may be
//! texted now. The page saves consent only for a phone on this list, so nobody can agree for
//! someone else's phone.
//! Requirements: BIZ-036, CON-019, PRIV-002.

use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::consent::ConsentError;

/// One phone a member linked, with its consent state for the number it has now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberTextLine {
    /// The `businesses.staff_phone` ID.
    pub line: Uuid,
    /// The number's last 4 digits, if `businesses` saw the number.
    pub number_end: Option<String>,
    /// The phone's current number version; a text box is recorded for this version only.
    pub number_version: i32,
    /// Whether a current member ticked the text box for this number version (`may_text`).
    pub may_text: bool,
}

/// CON-019, BIZ-036: the phones `member` of `business` linked, oldest link first, each
/// with its current number version and whether it may get texts now.
///
/// # Errors
/// [`ConsentError::Database`].
pub async fn member_text_lines(
    db: &mut PgConnection,
    business: Uuid,
    member: Uuid,
) -> Result<Vec<MemberTextLine>, ConsentError> {
    // Read the number version and its permission in one snapshot. Keep the
    // consent conditions in sync with consent::may_text (BIZ-051).
    sqlx::query_as!(
        MemberTextLine,
        r#"SELECT p.id AS line, p.number_end, p.number_version,
                  EXISTS (SELECT 1 FROM businesses.esign_consent c
                          JOIN businesses.business b ON b.id = c.business_id
                          JOIN businesses.team_member m
                            ON m.id = c.member_id AND m.business_id = c.business_id
                          WHERE c.business_id = p.business_id AND c.line_id = p.id
                            AND c.number_version = p.number_version AND c.channel = 'text'
                            AND b.status <> 'removed' AND m.removed_at IS NULL) AS "may_text!"
           FROM businesses.staff_phone p
           WHERE p.business_id = $1 AND p.linked_by = $2
           ORDER BY p.linked_at, p.id"#,
        business,
        member
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(ConsentError::Database))
}
