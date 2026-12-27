//! Reads the business name that homeowners see, for many businesses at once.
//!
//! [`public_names`] gives the trade name when there is one, else the business name. The name is
//! screened again with [`screen_public_name`], because a row may be older than today's rules. A
//! name that fails, or is missing, is left out and raises one [`PUBLIC_NAME_ALERT`] with the
//! business ID only; the caller shows its own fallback. An unknown ID is left out with no
//! alert.
//!
//! The reply to LIST and the "who's calling" text both use it. Read-only.
//!
//! Requirements: BIZ-022, PICK-041, TXT-027, TXT-031.

use laftly_core::api::database_failure;
use laftly_ops::api::{Severity, raise_alert_once};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::about_us::screen_public_name;
use crate::models::BusinessesError;

/// The alert kind raised for a business whose public name is missing or fails the screen.
pub const PUBLIC_NAME_ALERT: &str = "businesses.public_name_unusable";

/// The alert's subject kind; its ID is the business ID.
const SUBJECT: &str = "businesses.business";

/// PICK-041, BIZ-022: the name to show from a stored row, the trade name when
/// given, else the business name, or none when that name fails the phone, link and channel screen.
fn shown<'a>(business_name: &'a str, trade_name: Option<&'a str>) -> Option<&'a str> {
    let name = trade_name.unwrap_or(business_name);
    screen_public_name(name).ok().map(|()| name)
}

/// PICK-041, BIZ-022, TXT-031, TXT-027: each known business in `ids` with
/// its public name ([`shown`] of its stored names), in the order of `ids` (a repeated ID once). A
/// known business with no stored name, or whose name fails the screen, is left out and raises one
/// open [`PUBLIC_NAME_ALERT`] with its ID only (`raise_alert_once`, so repeated reads add none);
/// an unknown ID is left out silently.
///
/// # Errors
/// [`BusinessesError::Database`] when the read or an alert fails.
pub async fn public_names(
    conn: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, BusinessesError> {
    // Keep first occurrence order for LIST. Repeated businesses need only
    // one join, screen and possible alert even across many jobs.
    let mut seen = std::collections::HashSet::new();
    let unique: Vec<_> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
    let rows = sqlx::query!(
        r#"SELECT b.id AS "id!", n.business_name AS "business_name?", n.trade_name
           FROM unnest($1::uuid[]) WITH ORDINALITY AS wanted (id, at)
           JOIN businesses.business b ON b.id = wanted.id
           LEFT JOIN businesses.business_name n ON n.business_id = b.id
           ORDER BY wanted.at"#,
        &unique[..],
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database_failure(BusinessesError::Database))?;
    let mut names: Vec<(Uuid, String)> = Vec::with_capacity(rows.len());
    for row in rows {
        let name = row
            .business_name
            .as_deref()
            .and_then(|b| shown(b, row.trade_name.as_deref()));
        match name {
            Some(n) => names.push((row.id, n.to_owned())),
            None => {
                raise_alert_once(conn, PUBLIC_NAME_ALERT, Severity::Normal, (SUBJECT, row.id))
                    .await
                    .map_err(|_| BusinessesError::Database)?;
            }
        }
    }
    Ok(names)
}
