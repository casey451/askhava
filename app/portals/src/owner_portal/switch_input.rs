//! Keep a refused settings form on the response without saving its values.
//! Requirements: A11Y-030, CALL-019, TXT-039, BIZ-027.

use super::{
    BusinessTextingForm, Kept, OwnerToolError, PgConnection, SafetyCallForm, SettingsNotice,
    SpanishForm, settings_page,
};

/// Values from the single switch form that the owner just submitted.
pub enum SwitchInput {
    /// Safety call approval.
    Safety(SafetyCallForm),
    /// Spanish review record.
    Spanish(SpanishForm),
    /// Provider answer for business texting.
    Business(BusinessTextingForm),
}

/// Show the missing requirements and keep the owner's entries on this response only.
///
/// # Errors
///
/// Returns a database error if the settings cannot be loaded or rendered.
pub async fn owner_switch_refused(
    conn: &mut PgConnection,
    csrf: &str,
    done: Option<SettingsNotice>,
    input: SwitchInput,
) -> Result<String, OwnerToolError> {
    let mut kept = Kept::default();
    let mut error = done.and_then(SettingsNotice::control);
    match input {
        SwitchInput::Safety(form) => kept.safety = form,
        SwitchInput::Spanish(form) => {
            kept.reviewed = true;
            kept.spanish = form;
        }
        SwitchInput::Business(form) => {
            if done.is_none() && form.to == "file" {
                error = if form
                    .answered_on
                    .trim()
                    .parse::<jiff::civil::Date>()
                    .is_err()
                {
                    Some(("business-date", "Enter the date of the provider's answer."))
                } else {
                    Some(("business-yes", "Choose Yes or No for business texting."))
                };
            }
            kept.business = form;
        }
    }
    settings_page(conn, csrf, done, (error, kept)).await
}
