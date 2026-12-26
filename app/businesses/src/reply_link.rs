//! Links a staff phone from a "LINK <PIN>" text or from the link in an email.
//!
//! [`link_by_reply`] handles the text. It must come from the main phone ([`is_main_phone`]), which
//! only the owner links, so the new phone works at once. [`link_pending_phone`] handles the email
//! link for the signed-in member: the owner's works at once, and a "Confirm and billing" member's
//! waits for the owner's approval.
//! Everyone else is refused. The number is never here, only the phone's ID.
//! Requirements: BIZ-033, CALL-011, CALL-012, PRIV-002.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::complaints::{ComplaintError, phone_link_notice};
use crate::models::{BusinessesError, db};
use crate::team::Acting;

/// Whether phone `line` is the main phone of `business` (CALL-012); a line of another business
/// is not.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn is_main_phone(
    conn: &mut PgConnection,
    business: Uuid,
    line: Uuid,
) -> Result<bool, BusinessesError> {
    let main = db(sqlx::query_scalar!(
        "SELECT is_main FROM businesses.staff_phone WHERE id = $1 AND business_id = $2",
        line,
        business
    )
    .fetch_optional(conn)
    .await)?;
    Ok(main == Some(true))
}

/// Adds one staff phone (not the main one) to `business`, linked and approved by its owner at
/// `now` (its number set then by the owner; no `number_end`, since the number is never here), and
/// its `businesses.phone_linked` audit row, on the caller's transaction (CALL-011, CALL-012,
/// BIZ-033). Returns the new line ID for the sender directory.
///
/// # Errors
///
/// [`BusinessesError::UnknownBusiness`] when the business has no owner, `Database` or `Audit`.
pub async fn link_by_reply(
    conn: &mut PgConnection,
    business: Uuid,
    now: Timestamp,
) -> Result<Uuid, BusinessesError> {
    let line = db(sqlx::query_scalar!(
        "INSERT INTO businesses.staff_phone (business_id, linked_by, is_main, linked_at, \
         approved_at, number_set_at, number_set_by) \
         SELECT business_id, id, false, $2, $2, $2, id FROM businesses.team_member \
         WHERE business_id = $1 AND is_owner RETURNING id",
        business,
        now.to_sqlx() as _
    )
    .fetch_optional(&mut *conn)
    .await)?
    .ok_or(BusinessesError::UnknownBusiness)?;
    linked_audit(conn, business, line).await?;
    Ok(line)
}

/// The `businesses.phone_linked` audit row of phone `line`: the business and the line ID only.
async fn linked_audit(
    conn: &mut PgConnection,
    business: Uuid,
    line: Uuid,
) -> Result<(), BusinessesError> {
    let entry = AuditEntry {
        actor: Actor::Business(business),
        action: "businesses.phone_linked",
        subject_kind: "businesses.staff_phone",
        subject_id: line,
        change: Change::Action,
    };
    audit(conn, &entry)
        .await
        .map_err(|_| BusinessesError::Audit)?;
    Ok(())
}

/// The staff phone [`link_pending_phone`] added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingPhone {
    /// The new line ID, for the sender directory.
    pub line: Uuid,
    /// True for the owner's link, which works at once; false for a member's, which waits for
    /// the owner's approval (BIZ-033).
    pub approved: bool,
}

/// CALL-011, CALL-012, BIZ-033: adds one staff phone (not the main one) to
/// `by.business` for a signed-in person's "Link this phone" action, on the caller's transaction.
/// The owner's is linked and approved at `now`, as [`link_by_reply`]'s; a current "Confirm and
/// billing" member's is linked and its number set by that member, not approved, and the owner's
/// `businesses.phone_linked` email is queued in the same transaction. Each writes the
/// `businesses.phone_linked` audit row. Anyone else (another business's or a removed member, a
/// member without the role) is `None` and nothing changes. No number is ever here.
///
/// # Errors
///
/// [`BusinessesError::Database`] or `Audit`.
pub async fn link_pending_phone(
    conn: &mut PgConnection,
    by: Acting,
    now: Timestamp,
) -> Result<Option<PendingPhone>, BusinessesError> {
    let row = db(sqlx::query!(
        "INSERT INTO businesses.staff_phone (business_id, linked_by, is_main, linked_at, \
         approved_at, number_set_at, number_set_by) \
         SELECT business_id, id, false, $3, CASE WHEN is_owner THEN $3::timestamptz END, $3, id \
         FROM businesses.team_member WHERE id = $1 AND business_id = $2 \
         AND removed_at IS NULL AND (is_owner OR confirm_and_billing) \
         RETURNING id, approved_at IS NOT NULL AS \"approved!\"",
        by.member,
        by.business,
        now.to_sqlx() as _
    )
    .fetch_optional(&mut *conn)
    .await)?;
    let Some(row) = row else {
        return Ok(None);
    };
    linked_audit(conn, by.business, row.id).await?;
    phone_link_notice(conn, by, row.id, now)
        .await
        .map_err(|e| match e {
            ComplaintError::Audit => BusinessesError::Audit,
            _ => BusinessesError::Database,
        })?;
    Ok(Some(PendingPhone {
        line: row.id,
        approved: row.approved,
    }))
}
