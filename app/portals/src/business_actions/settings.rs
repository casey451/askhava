//! Handles auto-confirm and service-area settings.
//! Requirements: BIZ-010, BIZ-058, CARD-024, FEE-014, PICK-048, PICK-056, PRIV-028, SEC-038, SEC-048.

use super::*;

/// Not connected yet: no route serves it (see `docs/status.md`). Where the auto-confirm tick posts.
pub const AUTO_CONFIRM_ROUTE: &str = "/b/quote/{job}/auto-confirm";

/// The quote form's "Auto-confirm and pay if picked" box (PICK-048).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoConfirmBox {
    /// The box's own authorization with the fee shown (`quotes::api::auto_confirm_authorization`).
    pub authorization: String,
    /// The quote's box is ticked now.
    pub ticked: bool,
}

/// Not connected yet: nothing calls this, so the quote form never shows the box (see
/// `docs/status.md`). The box for `principal`'s quote, or `None` when it is not on offer: it needs
/// Stripe's written answer on file, a saved card, a fee above $0, and the owner or a "Confirm and
/// billing" member (PICK-048, FEE-014).
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn auto_confirm_box(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    (job, fee_cents): (Uuid, Option<u64>),
) -> Result<Option<AutoConfirmBox>, PortalsError> {
    let Some(fee) = fee_cents.filter(|c| *c > 0) else {
        return Ok(None);
    };
    if box_card(db, principal).await?.is_none() {
        return Ok(None);
    }
    let ticked = auto_confirm_of(db, (job, principal.business), None)
        .await
        .map_err(|_| PortalsError::Database)?
        .is_some_and(|t| t.fee_cents == fee);
    Ok(Some(AutoConfirmBox {
        authorization: auto_confirm_authorization(fee),
        ticked,
    }))
}

/// The saved card the box would be ticked with, when the box may show for `principal`.
async fn box_card(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
) -> Result<Option<String>, PortalsError> {
    if !principal.may(principal.business, Need::ConfirmAndBilling) {
        return Ok(None);
    }
    let filed = stripe_answer_filed(db)
        .await
        .map_err(|_| PortalsError::Database)?;
    if !filed {
        return Ok(None);
    }
    saved_card_of(db, BusinessId(principal.business))
        .await
        .map_err(|_| PortalsError::Database)
}

/// Why a tick or untick was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AutoConfirmBoxError {
    /// Not the owner or a "Confirm and billing" member, no filed answer, no saved card, a $0 fee
    /// or no live quote: the box is not offered.
    #[error("the auto-confirm box is not offered")]
    NotOffered,
    /// No Verify code in the last 5 minutes (SEC-038); the refusal is logged.
    #[error("ticking the box needs a fresh code")]
    NeedsCode,
    /// A statement failed.
    #[error("the auto-confirm change could not be stored")]
    Database,
}

/// Not connected yet: no route calls this, so no quote can be auto-confirmed (see
/// `docs/status.md`). Ticks or unticks the box on `principal`'s quote for `job`, with the fee
/// shown, `fee_cents`. A tick needs the box to be on offer and a code from the last 5 minutes. It
/// stores the member, the fee, the authorization's version and the saved card. An untick needs only
/// the role (PICK-048, PICK-056, SEC-038, SEC-048).
///
/// # Errors
/// [`AutoConfirmBoxError`].
pub async fn set_auto_confirm(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    (job, fee_cents, tick): (Uuid, u64, bool),
    now: Timestamp,
) -> Result<(), AutoConfirmBoxError> {
    if !principal.may(principal.business, Need::ConfirmAndBilling) {
        return Err(AutoConfirmBoxError::NotOffered);
    }
    let quote = (job, principal.business);
    if !tick {
        return untick_auto_confirm(db, quote, Untick::Business, now)
            .await
            .map(|_| ())
            .map_err(|_| AutoConfirmBoxError::Database);
    }
    let card = box_card(db, principal)
        .await
        .map_err(|_| AutoConfirmBoxError::Database)?
        .filter(|_| fee_cents > 0)
        .ok_or(AutoConfirmBoxError::NotOffered)?;
    let change = (SensitiveChange::AutoConfirm, AUTO_CONFIRM_ROUTE);
    require_step_up(db, principal, change, now)
        .await
        .map_err(|e| match e {
            StepUpError::NeedsCode => AutoConfirmBoxError::NeedsCode,
            StepUpError::Database => AutoConfirmBoxError::Database,
        })?;
    let stored = AutoConfirmTick {
        member: principal.member,
        fee_cents,
        authorization_version: AUTO_CONFIRM_VERSION,
        payment_method: card,
    };
    tick_auto_confirm(db, quote, &stored, now)
        .await
        .map_err(|e| match e {
            QuotesAutoError::NoQuote | QuotesAutoError::BadField => AutoConfirmBoxError::NotOffered,
            QuotesAutoError::Database => AutoConfirmBoxError::Database,
        })
}

/// Where the service-area settings form posts (BIZ-010, BIZ-058).
pub const SERVICE_AREA_SETTINGS_ROUTE: &str = "/b/settings/service-area";

/// What the service-area settings form shows (BIZ-010, BIZ-058, A11Y-030): the stored or typed
/// base ZIP and radius, kept after a refusal, the problems from `ServiceArea::parse` and whether a
/// save just went through.
#[derive(Debug, Clone, Copy, Default)]
pub struct AreaSettings<'a> {
    /// The base ZIP shown in the field.
    pub base_zip: &'a str,
    /// The radius shown in the field.
    pub radius: &'a str,
    /// The refused fields, in page order; empty when nothing was refused.
    pub problems: &'a [ServiceAreaProblem],
    /// The change was just saved.
    pub saved: bool,
}

impl AreaSettings<'_> {
    /// The message by `field`, if it was refused (A11Y-030); the same words as sign-up.
    pub(super) fn error_for(&self, field: &str) -> Option<&'static str> {
        let found = self.problems.iter().find(|p| area_field(**p) == field);
        found.map(|p| area_message(*p))
    }
}

/// BIZ-010, BIZ-058, A11Y-010 to A11Y-013, A11Y-030: the settings page that changes the base ZIP
/// and radius: labels and hints before the inputs; after a refusal an "Error: " title, a focused
/// summary linking each field and the same message by it, values kept; a status line after a save.
///
/// # Errors
/// The template's render error.
pub fn service_area_settings_page(
    area: &AreaSettings<'_>,
    csrf: &str,
) -> Result<String, askama::Error> {
    ActionsView {
        action: None,
        form: None,
        form_answers: &[],
        fee_rule: None,
        warning: None,
        auto_box: None,
        page: None,
        price: None,
        price_error: false,
        area: Some(area),
        csrf,
    }
    .render()
}

/// Why a service-area change was not saved (BIZ-010, BIZ-058). No variant carries a typed value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AreaChangeError {
    /// Not the owner or a "Confirm and billing" member of the business.
    #[error("only the owner or a Confirm and billing member changes the service area")]
    NotAllowed,
    /// A field failed sign-up's checks; nothing was stored.
    #[error("the service area was refused")]
    Refused(Vec<ServiceAreaProblem>),
    /// The save failed.
    #[error("the service area could not be stored")]
    Database,
}

/// BIZ-010, BIZ-058, PRIV-028, CARD-024: stores `principal`'s business's new base ZIP and
/// radius after sign-up's checks (`ServiceArea::parse`), for the owner or a "Confirm and billing"
/// member only; `businesses::api::save_service_area` writes one audit row per field naming the
/// field only, never the value, and touches no other business. New cards match by it at once.
///
/// # Errors
/// [`AreaChangeError`]; nothing is stored on any error.
pub async fn change_service_area(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    (base_zip, radius): (&str, &str),
    now: Timestamp,
) -> Result<ServiceArea, AreaChangeError> {
    if !principal.may(principal.business, Need::ConfirmAndBilling) {
        return Err(AreaChangeError::NotAllowed);
    }
    let area = ServiceArea::parse(base_zip, radius).map_err(AreaChangeError::Refused)?;
    let by = (Actor::Business(principal.business), now);
    save_service_area(db, principal.business, &area, by)
        .await
        .map_err(|_| AreaChangeError::Database)?;
    Ok(area)
}
