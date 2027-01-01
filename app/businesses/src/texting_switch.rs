//! Tells other crates whether texting is really on, for businesses and for homeowners.
//!
//! `site` can't call `messaging`, so its pages ask here. Business texting is on only
//! when the stored switch is on and a number is set. [`homeowner_texting_number`] also
//! needs the launch date to have come, and the homeowner line to be neither off nor
//! paused.
//!
//! A missing number, a missing date or a failed read counts as off, so a page never
//! offers a channel that can't send.
//!
//! Requirements: BIZ-036, CON-005, TXT-035, WEB-017, WEB-024.

use jiff::Timestamp;
use laftly_messaging::api::{ModeStateError, SendingNumber, load_lines};
use sqlx::PgConnection;

/// TXT-035, BIZ-036, WEB-024: whether business texting is on: the stored switch is on
/// and `business_number` is configured. The switch off, no number or a failed read is `false`.
pub async fn business_texting_on(
    db: &mut PgConnection,
    business_number: Option<SendingNumber>,
) -> bool {
    if business_number.is_none() {
        return false;
    }
    load_lines(db, (None, business_number))
        .await
        .is_ok_and(|lines| lines.business.texting_on && lines.business.number.is_some())
}

/// WEB-017, CON-005: the homeowner texting number the home page shows, as
/// configured (`+1` and ten digits): `Some` only when `launch` (the Gate C instant) is set and not
/// after `now`, and the homeowner line's `sender()` is open (switch on, `number` configured, not
/// paused). No date, a later date, no number, the switch off or a paused number is `None`; no
/// database read is made without a reached date and a number.
///
/// # Errors
///
/// `messaging`'s read error; the caller shows no number and logs one warning without values.
pub async fn homeowner_texting_number(
    db: &mut PgConnection,
    (number, launch): (Option<SendingNumber>, Option<Timestamp>),
    now: Timestamp,
) -> Result<Option<String>, ModeStateError> {
    if !launch.is_some_and(|launch| launch <= now) || number.is_none() {
        return Ok(None);
    }
    let lines = load_lines(db, (number, None)).await?;
    Ok(lines.homeowner.sender().map(|n| n.as_str().to_owned()))
}
