//! The owner portal: home, settings, refunds, disputes, the audit log and the switches.
//!
//! Never break: every settings change, refund and evidence record needs a second factor from the
//! last 5 minutes, and each is audited with the owner as the actor. A refund goes once per press.
//! No page or error holds a contact detail.
//! `server::owner_portal` serves the pages behind the owner's session. Fixed paths carry no record
//! ID, except a refund's pick.
//! Requirements: FEE-007, FEE-026, FEE-050, LIC-002, OPS-003, OPS-028, OPS-029, OPS-035, SEC-006,
//! SEC-043, CON-024, CON-035, BIZ-027, PICK-048, CALL-019, CALL-022, TXT-035, TXT-039, TXT-043,
//! TERMS-014.

use askama::Template;
use jiff::{Timestamp, tz};
use laftly_businesses::api::{needs_review_signups, review_target_line};
use laftly_calls::api::{
    Conditions, OWNER_BRIDGE_KIND, SwitchChange, safety_approval, turn_safety_switch_off,
    turn_safety_switch_on, unmet_conditions,
};
use laftly_catalog::api::{CatalogError, category, category_list, set_category_enabled};
use laftly_core::api::{NewTask, brand, enqueue};
use laftly_messaging::api::{
    Audience, CONSENT_KEEP_YEARS, LaunchChannel, ModeStateError, NumberState, OutboxError,
    RevokeChannel, Week, WeekRate, alert_percent, launch_channel, load_lines, record_restore,
    record_suspension, set_launch_channel, suppress_logged, switch_off, switch_on,
    weekly_optout_rates,
};
use laftly_messaging::api::{BusinessEligibility, business_eligibility, file_business_eligibility};
use laftly_messaging::api::{
    Missing, SpanishChange, SpanishInForce, SpanishRecords, spanish_switch,
    spanish_template_versions, turn_spanish_off, turn_spanish_on,
};
use laftly_ops::api::{
    Actor, AuditEntry, AuditRow, COVERAGE_ALERT, Change, DELIVERY_ALERT, Severity, Switch,
    VOLUME_HIGH_ALERT, VOLUME_LOW_ALERT, acknowledge_pushed_alert, alert_subject, audit,
    audit_once, banner_shown, clear_banner, export_audit, is_paused, paused_trades, pushed_alerts,
    raise_alert_once, set_switch, waiting_alerts,
};
use laftly_payments::api::{
    DisputeView, FeeMode, MoneyEventError, OwnerSubmission, PickRefundState, RefundOutcome,
    RefundStripe, RefundTrigger, disputes_of, fee_terms_in_force, record_pick_owner_submission,
    refund_state, request_refund, switch_fee_mode,
};
use laftly_privacy::api::Vault;
use laftly_quotes::api::{AutoConfirmError, file_stripe_answer, latest_stripe_answer};
use secrecy::SecretString;
use serde::Deserialize;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::confirm_pay::money;
use crate::owner_auth::{OwnerAction, OwnerAuthError, OwnerPrincipal, require_owner_step_up};
use crate::owner_factors::{
    OWNER_FACTOR_ADDED, OWNER_FACTOR_RECOVERED, OWNER_FACTOR_REMOVED, only_one_factor,
};
use crate::owner_password::OWNER_PASSWORD_CHANGED;
use crate::owner_recovery::{OWNER_CODES_REPLACED, method_waiting};
use crate::owner_reset::OWNER_PASSWORD_RESET;
use crate::owner_step_up_page::OWNER_STEP_UP_ROUTE;

/// The owner home page (`GET`).
pub const OWNER_HOME_ROUTE: &str = "/owner/home";
/// The owner settings page (`GET`): the category switches.
pub const OWNER_SETTINGS_ROUTE: &str = "/owner/settings";
/// A pause switch's `POST` (OPS-003).
pub const OWNER_PAUSE_ROUTE: &str = "/owner/pause";
/// The fee-mode switch's `POST` (FEE-007).
pub const OWNER_FEE_MODE_ROUTE: &str = "/owner/fee-mode";
/// A category switch's `POST` (LIC-002).
pub const OWNER_CATEGORY_ROUTE: &str = "/owner/category";
/// The homeowner line's `POST`: texting, launch channel, suspension and restore.
pub const OWNER_TEXTING_ROUTE: &str = "/owner/texting";
/// The status banner's off switch `POST`.
pub const OWNER_BANNER_ROUTE: &str = "/owner/banner";
/// The safe-mode acknowledgement of a pushed alert `POST` (OPS-001).
pub const OWNER_ALERT_ACK_ROUTE: &str = "/owner/alert-ack";
/// Pick `{pick}`'s refund review step (`GET`; FEE-026, FEE-050, SEC-006).
pub const OWNER_REFUND_ROUTE: &str = "/owner/refunds/{pick}";
/// The review step's refund press (`POST`, no body but the CSRF field; FEE-026, SEC-043).
pub const OWNER_REFUND_PRESS_ROUTE: &str = "/owner/refunds/{pick}/refund";
/// The review step's "I submitted this dispute's evidence in Stripe myself" press (`POST`, an
/// [`EvidenceForm`]; FEE-050).
pub const OWNER_EVIDENCE_ROUTE: &str = "/owner/refunds/{pick}/evidence";
/// The audit log viewer (`GET`, `?after=<row ID>`; SEC-006, OPS-010).
pub const OWNER_AUDIT_LOG_ROUTE: &str = "/owner/audit-log";
/// OPS-028: the bridge press for one pushed critical alert (alert and press IDs in the body).
pub const OWNER_BRIDGE_ROUTE: &str = "/owner/call-homeowner";
/// CON-035: the owner-recorded opt-out (the number in the body).
pub const OWNER_OPT_OUT_ROUTE: &str = "/owner/opt-out";
/// PICK-048: the Stripe written answer filing.
pub const OWNER_STRIPE_ANSWER_ROUTE: &str = "/owner/stripe-answer";
/// CALL-019, CALL-022, SEC-043: the safety voice call switch (`to` and the approval in the body).
pub const OWNER_SAFETY_CALL_ROUTE: &str = "/owner/safety-call";
/// The "Spanish conversations" switch `POST` (TXT-039).
pub const OWNER_SPANISH_ROUTE: &str = "/owner/spanish-conversations";
/// The business texting `POST`: file the provider's answer or flip the switch (TXT-035).
pub const OWNER_BUSINESS_TEXTING_ROUTE: &str = "/owner/business-texting";
/// OPS-028: the audit action of one queued bridge press, subject the alert.
pub const OWNER_BRIDGE_ACTION: &str = "portals.owner_bridge_press";
/// The audit action of the owner's refund press, about the pick (SEC-006).
pub const OWNER_REFUND_ACTION: &str = "portals.owner_refund";
/// SEC-006, FEE-026: the High alert kind raised, about the pick, when an owner refund
/// went through but its [`OWNER_REFUND_ACTION`] audit row could not be written.
pub const OWNER_REFUND_AUDIT_ALERT: &str = "portals.owner_refund_audit_missing";
/// The audit action of the owner's own evidence submission, about the pick (SEC-006).
pub const OWNER_EVIDENCE_ACTION: &str = "portals.owner_dispute_evidence";
/// How many audit rows one page of the viewer lists.
pub const AUDIT_PAGE_ROWS: i64 = 100;
/// The audit action of an owner-recorded opt-out; its row names the opt-out event (SEC-006).
pub const OWNER_OPT_OUT_ACTION: &str = "portals.owner_opt_out_recorded";
/// The audit action of a filed Stripe written answer; its row names the filing (SEC-006).
pub const OWNER_STRIPE_ANSWER_ACTION: &str = "portals.owner_stripe_answer_filed";
/// How many finished Arizona weeks of opt-out rates the home page lists (CON-024).
pub const OPT_OUT_WEEKS: usize = 4;

// --- Changing a switch --------------------------------------------------------------------------
// Every form posts to a fixed address with a [`ChangeForm`]. [`parse_change`] reads it once and
// [`apply_owner_change`] makes the change through the crate that owns the setting, which logs it.

/// A pause switch the owner turns on or off (OPS-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseSwitch {
    /// Everything.
    All,
    /// Charging.
    Charging,
    /// Texting.
    Texting,
    /// One trade, by its category code.
    Trade(String),
}

/// One owner change, parsed from its form (OPS-003, FEE-007, LIC-002, OPS-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnerChange {
    /// Turns a pause switch on (`true`) or off.
    Pause(PauseSwitch, bool),
    /// Switches the fee mode.
    FeeMode(FeeMode),
    /// Switches the category with this code on or off.
    Category(String, bool),
    /// Switches homeowner texting on or off.
    HomeownerTexting(bool),
    /// Sets the homeowner launch channel.
    LaunchChannel(LaunchChannel),
    /// Records the provider's suspension of the homeowner number, from now.
    NumberSuspended,
    /// Records the provider's restore of the homeowner number.
    NumberRestored,
    /// Hides the status banner.
    BannerOff,
    /// Acknowledges the pushed alert with this ID.
    AcknowledgeAlert(Uuid),
}

impl OwnerChange {
    /// The `POST` route the change's form posts to.
    #[must_use]
    pub fn posts_to(&self) -> &'static str {
        match self {
            Self::Pause(..) => OWNER_PAUSE_ROUTE,
            Self::FeeMode(_) => OWNER_FEE_MODE_ROUTE,
            Self::Category(..) => OWNER_CATEGORY_ROUTE,
            Self::BannerOff => OWNER_BANNER_ROUTE,
            Self::AcknowledgeAlert(_) => OWNER_ALERT_ACK_ROUTE,
            _ => OWNER_TEXTING_ROUTE,
        }
    }

    /// SEC-043: the fee mode and every settings change need a fresh factor; a pause or an
    /// acknowledgement does not, so the owner can stop things at once (SEC-006).
    #[must_use]
    pub fn needs_fresh_factor(&self) -> Option<OwnerAction> {
        match self {
            Self::Pause(..) | Self::AcknowledgeAlert(_) => None,
            Self::FeeMode(_) => Some(OwnerAction::FeeMode),
            _ => Some(OwnerAction::Settings),
        }
    }
}

/// The body of every owner change form: what to change, the record or choice it names and, for a
/// switch, `on` or `off`. The CSRF field is read by `server`'s `CsrfForm`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ChangeForm {
    /// The change's name, such as `pause_trade`.
    pub change: String,
    /// The category code, alert ID or choice the change names, if any.
    #[serde(default)]
    pub target: String,
    /// `on` or `off` for a switch.
    #[serde(default)]
    pub to: String,
}

/// Why an owner change was not made. Carries no value (PRIV-016).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum OwnerToolError {
    /// SEC-043: no passkey or TOTP in the last 5 minutes; nothing changed.
    #[error("a fresh second factor is needed")]
    NeedsFreshFactor,
    /// The record named is unknown, or the change is refused by its rules.
    #[error("the change is refused")]
    Refused,
    /// A database call failed.
    #[error("the owner portal database call failed")]
    Database,
}

fn store<E>(_: E) -> OwnerToolError {
    OwnerToolError::Database
}

/// The change `form` names, or `None` when it is unknown or does not belong to `route`.
#[must_use]
pub fn parse_change(route: &str, form: &ChangeForm) -> Option<OwnerChange> {
    let on = match form.to.as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    };
    let target = form.target.trim();
    let change = match form.change.as_str() {
        "pause_all" => OwnerChange::Pause(PauseSwitch::All, on?),
        "pause_charging" => OwnerChange::Pause(PauseSwitch::Charging, on?),
        "pause_texting" => OwnerChange::Pause(PauseSwitch::Texting, on?),
        "pause_trade" if !target.is_empty() => {
            OwnerChange::Pause(PauseSwitch::Trade(target.to_owned()), on?)
        }
        "fee_mode" => OwnerChange::FeeMode(match target {
            "tiers" => FeeMode::Tiers,
            "flat" => FeeMode::Flat,
            _ => return None,
        }),
        "category" if !target.is_empty() => OwnerChange::Category(target.to_owned(), on?),
        "homeowner_texting" => OwnerChange::HomeownerTexting(on?),
        "launch_channel" => OwnerChange::LaunchChannel(match target {
            "sms" => LaunchChannel::Sms,
            "web_and_email" => LaunchChannel::WebAndEmail,
            _ => return None,
        }),
        "number_suspended" => OwnerChange::NumberSuspended,
        "number_restored" => OwnerChange::NumberRestored,
        "banner_off" => OwnerChange::BannerOff,
        "acknowledge" => OwnerChange::AcknowledgeAlert(Uuid::parse_str(target).ok()?),
        _ => return None,
    };
    (change.posts_to() == route).then_some(change)
}

/// OPS-003, FEE-007, LIC-002, OPS-001, SEC-043: makes `change` for the signed-in
/// owner at `now` through the crate that owns it, which logs it with the owner as actor; true
/// when something changed, false for a repeat. The fee mode and each settings change first need a
/// fresh factor (a refusal is a security event and changes nothing).
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] or
/// [`OwnerToolError::Database`].
pub async fn apply_owner_change(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    change: OwnerChange,
    now: Timestamp,
) -> Result<bool, OwnerToolError> {
    if let Some(action) = change.needs_fresh_factor() {
        fresh_factor(conn, principal, (action, change.posts_to()), now).await?;
    }
    let owner = principal.owner();
    let by = (owner, now);
    let home = Audience::Homeowner;
    match change {
        OwnerChange::Pause(switch, on) => pause(conn, switch, on, owner).await,
        OwnerChange::FeeMode(to) => Ok(switch_fee_mode(conn, owner, to)
            .await
            .map_err(store)?
            .is_some()),
        OwnerChange::Category(code, on) => {
            set_category_enabled(conn, &code, on, Actor::Owner(owner))
                .await
                .map_err(|e| refused_or_store(e == CatalogError::Database))
        }
        OwnerChange::HomeownerTexting(true) => texting(switch_on(conn, home, by).await),
        OwnerChange::HomeownerTexting(false) => texting(switch_off(conn, home, by).await),
        OwnerChange::LaunchChannel(to) => texting(set_launch_channel(conn, home, to, by).await),
        OwnerChange::NumberSuspended => texting(record_suspension(conn, home, now, by).await),
        OwnerChange::NumberRestored => texting(record_restore(conn, home, by).await),
        OwnerChange::BannerOff => clear_banner(conn, owner, now).await.map_err(store),
        OwnerChange::AcknowledgeAlert(alert) => acknowledge_pushed_alert(conn, alert, owner, now)
            .await
            .map_err(store),
    }
}

/// SEC-043: the owner's fresh second factor for `action` on `route`; a refusal is a security event
/// and changes nothing.
async fn fresh_factor(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (action, route): (OwnerAction, &str),
    now: Timestamp,
) -> Result<(), OwnerToolError> {
    match require_owner_step_up(conn, principal, (action, route), now).await {
        Err(OwnerAuthError::NeedsFreshFactor) => Err(OwnerToolError::NeedsFreshFactor),
        other => other.map_err(store),
    }
}

fn refused_or_store(database: bool) -> OwnerToolError {
    if database {
        OwnerToolError::Database
    } else {
        OwnerToolError::Refused
    }
}

fn texting(r: Result<bool, ModeStateError>) -> Result<bool, OwnerToolError> {
    r.map_err(|e| refused_or_store(e == ModeStateError::Database))
}

/// OPS-003: flips one pause switch, a trade's scoped by its stored category's record ID.
async fn pause(
    conn: &mut PgConnection,
    switch: PauseSwitch,
    on: bool,
    owner: Uuid,
) -> Result<bool, OwnerToolError> {
    let switch = match switch {
        PauseSwitch::All => Switch::All,
        PauseSwitch::Charging => Switch::Charging,
        PauseSwitch::Texting => Switch::Texting,
        PauseSwitch::Trade(code) => {
            let stored = category(conn, &code).await.map_err(store)?;
            Switch::Trade(stored.ok_or(OwnerToolError::Refused)?.id)
        }
    };
    set_switch(conn, switch, on, Actor::Owner(owner))
        .await
        .map_err(store)
}

// --- The home and settings pages ----------------------------------------------------------------
// Read-only views built from other crates' readers. The settings page also shows why a switch can't
// be turned on yet.

mod settings;
use settings::settings_page;
use settings::{Kept, arizona};
pub use settings::{
    owner_home_page, owner_settings_page, owner_settings_page_refused, owner_settings_page_with,
};
mod away;
pub use away::{OWNER_AWAY_ROUTE, owner_away};
mod switch_input;
pub use switch_input::{SwitchInput, owner_switch_refused};

mod reports;
pub use reports::{
    EvidenceForm, ReviewNotice, SettingsNotice, SpanishGaps, owner_audit_log_page,
    owner_dispute_evidence, owner_refund, owner_refund_page,
};
use reports::{SpanishRow, StripeRow, bridgeable, grouped};

mod controls;
use controls::BusinessView;
pub use controls::{
    BridgeForm, BusinessTextingForm, OptOutForm, SafetyCallForm, SpanishForm, owner_bridge_press,
    owner_business_texting, owner_record_opt_out, owner_safety_call, owner_spanish,
};

/// SEC-006: one [`Actor::Owner`] audit row naming record `id` of `kind` only, in `tx`.
async fn owner_audit(
    tx: &mut PgConnection,
    principal: &OwnerPrincipal,
    (action, kind, id): (&'static str, &'static str, Uuid),
) -> Result<(), OwnerToolError> {
    let entry = AuditEntry {
        actor: Actor::Owner(principal.owner()),
        action,
        subject_kind: kind,
        subject_id: id,
        change: Change::Action,
    };
    audit(tx, &entry).await.map(|_| ()).map_err(store)
}

/// The Stripe-answer filing's body: the answer's date (`YYYY-MM-DD`), the reference and `yes` or
/// `no` for whether it allows charges without the business present.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StripeAnswerForm {
    /// The date of Stripe's written answer.
    pub answered_on: String,
    /// The reference, 1 to 200 characters.
    pub reference: String,
    /// `yes` or `no`.
    pub allows: String,
}

impl StripeAnswerForm {
    /// PICK-048: the filing stores YYYY-MM-DD as a PostgreSQL date. Jiff also
    /// accepts astronomical years at or below zero, which need a different representation.
    fn answer_date(&self) -> Option<jiff::civil::Date> {
        self.answered_on
            .trim()
            .parse::<jiff::civil::Date>()
            .ok()
            .filter(|day| day.year() > 0)
    }
}

/// PICK-048, SEC-043, SEC-006: after the fresh factor, files Stripe's
/// written answer once through `quotes::api::file_stripe_answer` at `now` and writes one
/// [`OWNER_STRIPE_ANSWER_ACTION`] audit row naming the new row's ID only, in one transaction; the
/// newest filing is the one in force.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] for a bad date, reference or
/// choice, or [`OwnerToolError::Database`].
pub async fn owner_file_stripe_answer(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    form: &StripeAnswerForm,
    now: Timestamp,
) -> Result<SettingsNotice, OwnerToolError> {
    let route = (OwnerAction::StripeAnswer, OWNER_STRIPE_ANSWER_ROUTE);
    fresh_factor(conn, principal, route, now).await?;
    let day = form.answer_date().ok_or(OwnerToolError::Refused)?;
    let allows = match form.allows.as_str() {
        "yes" => true,
        "no" => false,
        _ => return Err(OwnerToolError::Refused),
    };
    let mut tx = conn.begin().await.map_err(store)?;
    let filed = match file_stripe_answer(&mut tx, (day, &form.reference, allows), now).await {
        Ok(id) => id,
        Err(AutoConfirmError::BadField) => return Err(OwnerToolError::Refused),
        Err(_) => return Err(OwnerToolError::Database),
    };
    let row = (
        OWNER_STRIPE_ANSWER_ACTION,
        "quotes.stripe_written_answer",
        filed,
    );
    owner_audit(&mut tx, principal, row).await?;
    tx.commit().await.map_err(store)?;
    Ok(SettingsNotice::StripeAnswerFiled)
}

/// The field of a refused settings form (A11Y-030, CON-035, PICK-048).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsField {
    /// The opt-out form's phone number.
    OptOutPhone,
    /// The Stripe answer's date.
    StripeDate,
    /// The Stripe answer's case or ticket number.
    StripeReference,
    /// The Stripe answer's yes or no.
    StripeChoice,
}

impl SettingsField {
    /// The HTML ID of the field's control on the settings page.
    fn id(self) -> &'static str {
        match self {
            Self::OptOutPhone => "opt-out-phone",
            Self::StripeDate => "stripe-date",
            Self::StripeReference => "stripe-reference",
            Self::StripeChoice => "stripe-yes",
        }
    }

    /// The message shown in the summary and by the field: what to do.
    fn line(self) -> &'static str {
        match self {
            Self::OptOutPhone => "Enter a US phone number with its area code, like 928 555 0123.",
            Self::StripeDate => "Enter the date Stripe replied, like 2026-11-20.",
            Self::StripeReference => "Enter Stripe's case or ticket number, up to 200 characters.",
            Self::StripeChoice => {
                "Choose yes or no: does Stripe allow charging a saved card when the business is not there?"
            }
        }
    }
}

/// The typed values of a refused form, kept for the page again.
#[derive(Clone)]
enum Typed {
    Phone(String),
    Stripe(StripeAnswerForm),
}

/// A refused opt-out or Stripe-answer filing, for the settings page again (A11Y-030, CON-035,
/// PICK-048): the form's field at fault and every value typed. Its `Debug` prints the
/// field only, never a typed value (PRIV-016); nothing here is logged.
#[derive(Clone)]
pub struct SettingsError {
    field: SettingsField,
    typed: Typed,
}

impl std::fmt::Debug for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsError")
            .field("field", &self.field)
            .finish_non_exhaustive()
    }
}

impl SettingsError {
    /// CON-035: the refused opt-out `form`: its phone number, kept as typed.
    #[must_use]
    pub fn opt_out(form: &OptOutForm) -> Self {
        Self {
            field: SettingsField::OptOutPhone,
            typed: Typed::Phone(form.phone.clone()),
        }
    }

    /// PICK-048: the refused Stripe-answer `form`, naming its first bad field in the order
    /// [`owner_file_stripe_answer`] checks them: the date, the choice, then the reference.
    #[must_use]
    pub fn stripe(form: &StripeAnswerForm) -> Self {
        let field = if form.answer_date().is_none() {
            SettingsField::StripeDate
        } else if !matches!(form.allows.as_str(), "yes" | "no") {
            SettingsField::StripeChoice
        } else {
            SettingsField::StripeReference
        };
        Self {
            field,
            typed: Typed::Stripe(form.clone()),
        }
    }

    /// The field at fault.
    #[must_use]
    pub fn field(&self) -> SettingsField {
        self.field
    }

    fn kept(&self) -> Kept {
        match &self.typed {
            Typed::Phone(phone) => Kept {
                phone: phone.clone(),
                ..Kept::default()
            },
            Typed::Stripe(form) => Kept {
                answered_on: form.answered_on.clone(),
                reference: form.reference.clone(),
                allows: form.allows.clone(),
                ..Kept::default()
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/owner_portal_pause.rs"]
mod tests;
