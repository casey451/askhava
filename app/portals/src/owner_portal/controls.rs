//! Applies owner controls for language, texting, calls and opt-outs.
//! Requirements: CALL-019, CALL-022, CON-035, OPS-028, PRIV-016, SEC-006, SEC-043, TERMS-014, TXT-035, TXT-039, TXT-043.

use super::*;

/// The "Spanish conversations" form's body: `on` or `off`, and for `on` the review's date
/// (`YYYY-MM-DD`), reviewer and versions (one `<template ID> <version>` per line), the campaign
/// note's date and reference, and the Spanish sample (TXT-039, TXT-043).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SpanishForm {
    /// `on` or `off`.
    pub to: String,
    /// The review's date.
    pub reviewed_on: String,
    /// The reviewer.
    pub reviewer: String,
    /// The reviewed versions, one `<template ID> <version>` per line; spaces inside a version
    /// (as the page groups it) are dropped.
    pub versions: String,
    /// The campaign note's date.
    pub note_on: String,
    /// The campaign note's reference.
    pub note_reference: String,
    /// The Spanish sample message.
    pub sample: String,
}

impl SpanishForm {
    /// The records the form gives; a date that does not parse is missing.
    pub(super) fn records(&self) -> SpanishRecords {
        let date = |d: &str| d.trim().parse::<jiff::civil::Date>().ok();
        let reviewed = self
            .versions
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let id = words.next()?;
                let version: String = words.collect();
                Some((id.to_owned(), version.to_ascii_lowercase()))
            })
            .collect();
        SpanishRecords {
            reviewed_on: date(&self.reviewed_on),
            reviewer: self.reviewer.clone(),
            reviewed,
            note_on: date(&self.note_on),
            note_reference: self.note_reference.clone(),
            sample: self.sample.clone(),
        }
    }
}

/// TXT-039, TXT-043, SEC-043: after the fresh factor, turns Spanish conversations on (only
/// with every record `messaging::api::turn_spanish_on` asks for) or off, which stores one row and
/// one audit row per change. A refusal is a notice naming each missing record and stores nothing.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] for a `to` other than `on`
/// or `off`, or [`OwnerToolError::Database`].
pub async fn owner_spanish(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    form: &SpanishForm,
    now: Timestamp,
) -> Result<SettingsNotice, OwnerToolError> {
    let route = (OwnerAction::Settings, OWNER_SPANISH_ROUTE);
    fresh_factor(conn, principal, route, now).await?;
    let owner = principal.owner();
    let changed = match form.to.as_str() {
        "off" => turn_spanish_off(conn, owner, now).await,
        "on" => turn_spanish_on(conn, owner, &form.records(), now).await,
        _ => return Err(OwnerToolError::Refused),
    };
    Ok(match changed.map_err(store)? {
        SpanishChange::Refused(gaps) => SettingsNotice::SpanishMissing(SpanishGaps::of(&gaps)),
        _ if form.to == "on" => SettingsNotice::SpanishOn,
        _ => SettingsNotice::SpanishOff,
    })
}

/// The business texting part of the settings page (TXT-035).
#[derive(Debug, Clone)]
pub(super) struct BusinessView {
    pub(super) route: &'static str,
    pub(super) on: bool,
    pub(super) permits: bool,
    pub(super) filed: Option<BusinessRow>,
}

/// The newest filed provider answer as shown.
#[derive(Debug, Clone)]
pub(super) struct BusinessRow {
    pub(super) answered_on: String,
    pub(super) reference: String,
    pub(super) answer: String,
    pub(super) allowed: bool,
    pub(super) campaign: String,
    pub(super) filed: String,
}

impl BusinessView {
    /// TXT-035: the stored business switch and the newest filed answer.
    pub(super) async fn read(conn: &mut PgConnection) -> Result<Self, OwnerToolError> {
        let lines = load_lines(conn, (None, None)).await.map_err(store)?;
        let filed = business_eligibility(conn).await.map_err(store)?;
        Ok(Self {
            route: OWNER_BUSINESS_TEXTING_ROUTE,
            on: lines.business.texting_on,
            permits: filed.as_ref().is_some_and(|(f, _)| f.permits()),
            filed: filed.map(|(f, at)| BusinessRow {
                answered_on: f.answered_on.strftime("%B %-d, %Y").to_string(),
                reference: f.reference,
                answer: f.answer,
                allowed: f.allowed,
                campaign: f.campaign_reference,
                filed: arizona(at),
            }),
        })
    }
}

/// The business texting form's body: `to` is `file` (with the answer's date `YYYY-MM-DD`,
/// reference, text, `allowed` `yes` or `no`, and the business campaign's reference, if any), `on`
/// or `off` (TXT-035).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BusinessTextingForm {
    /// `file`, `on` or `off`.
    pub to: String,
    /// The date of the provider's written answer.
    pub answered_on: String,
    /// The provider's reference.
    pub reference: String,
    /// The answer text as received.
    pub answer: String,
    /// `yes` or `no`.
    pub allowed: String,
    /// The business campaign's registration reference; empty while none.
    pub campaign_reference: String,
}

impl BusinessTextingForm {
    /// The filing the form gives; `None` for a bad date or `allowed`.
    pub(super) fn filing(&self) -> Option<BusinessEligibility> {
        let allowed = match self.allowed.as_str() {
            "yes" => true,
            "no" => false,
            _ => return None,
        };
        Some(BusinessEligibility {
            answered_on: self.answered_on.trim().parse().ok()?,
            reference: self.reference.clone(),
            answer: self.answer.clone(),
            allowed,
            campaign_reference: self.campaign_reference.clone(),
        })
    }
}

/// TXT-035, TERMS-014, SEC-043: after the fresh factor, files the provider's answer
/// on business texting or turns the business switch on (refused unless the newest answer says yes
/// and names a campaign) or off; the homeowner line is untouched.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] for an unknown `to` or an
/// incomplete filing, or [`OwnerToolError::Database`].
pub async fn owner_business_texting(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    form: &BusinessTextingForm,
    now: Timestamp,
) -> Result<SettingsNotice, OwnerToolError> {
    let route = (OwnerAction::Settings, OWNER_BUSINESS_TEXTING_ROUTE);
    fresh_factor(conn, principal, route, now).await?;
    let owner = principal.owner();
    let business = Audience::Business;
    match form.to.as_str() {
        "file" => {
            let filing = form.filing().ok_or(OwnerToolError::Refused)?;
            let filed = file_business_eligibility(conn, owner, &filing, now).await;
            texting(filed.map(|_| true))?;
            Ok(SettingsNotice::BusinessAnswerFiled)
        }
        "on" => match switch_on(conn, business, (owner, now)).await {
            Err(ModeStateError::NotEligible) => Ok(SettingsNotice::BusinessTextingRefused),
            other => texting(other).map(|_| SettingsNotice::BusinessTextingOn),
        },
        "off" => texting(switch_off(conn, business, (owner, now)).await)
            .map(|_| SettingsNotice::BusinessTextingOff),
        _ => Err(OwnerToolError::Refused),
    }
}

/// The safety voice call form's body: `on` or `off`, and for `on` the approval's date
/// (`YYYY-MM-DD`) and reference (CALL-019).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SafetyCallForm {
    /// `on` or `off`.
    pub to: String,
    /// The date of the attorney's written approval.
    pub approved_on: String,
    /// The approval's reference, 1 to 200 characters.
    pub reference: String,
}

/// CALL-019, CALL-022, SEC-043: after the fresh factor, turns the safety voice call
/// on (only with an approval date and reference and every item of `met`; production passes
/// `calls::api::SAFETY_CONDITIONS`) or off through `calls::api`, which stores one row and one
/// audit row per change. A refusal is a notice naming what is missing and stores nothing.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] for a `to` other than `on`
/// or `off`, or [`OwnerToolError::Database`].
pub async fn owner_safety_call(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (form, met): (&SafetyCallForm, &Conditions),
    now: Timestamp,
) -> Result<SettingsNotice, OwnerToolError> {
    let route = (OwnerAction::SafetyCallSwitch, OWNER_SAFETY_CALL_ROUTE);
    fresh_factor(conn, principal, route, now).await?;
    let owner = principal.owner();
    let changed = match form.to.as_str() {
        "off" => turn_safety_switch_off(conn, owner, now).await,
        "on" => {
            let Ok(date) = form.approved_on.trim().parse::<jiff::civil::Date>() else {
                return Ok(SettingsNotice::SafetyCallNoApproval);
            };
            let approval = laftly_calls::api::Approval {
                date,
                reference: form.reference.clone(),
            };
            turn_safety_switch_on(conn, owner, (&approval, met), now).await
        }
        _ => return Err(OwnerToolError::Refused),
    };
    Ok(match (changed.map_err(store)?, form.to.as_str()) {
        (SwitchChange::NoApproval, _) => SettingsNotice::SafetyCallNoApproval,
        (SwitchChange::Unmet, _) => SettingsNotice::SafetyCallUnmet(*met),
        (_, "on") => SettingsNotice::SafetyCallOn,
        _ => SettingsNotice::SafetyCallOff,
    })
}

// --- The owner's call and record forms ----------------------------------------------------------
// [`owner_bridge_press`] only queues a call; `server` places it. An opt-out asked for by any other
// route is recorded here and stops texts at once.

/// The body of the bridge press: the alert and this render's press ID. The CSRF field is read by
/// `server`'s `CsrfForm`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BridgeForm {
    /// The pushed critical alert's ID.
    pub alert: String,
    /// The press ID the page rendered into the form.
    pub press: String,
}

/// OPS-028, SEC-043: the bridge press after the fresh factor: one
/// [`OWNER_BRIDGE_KIND`] task holding the alert and press IDs only (deduplicated per press) and
/// one [`OWNER_BRIDGE_ACTION`] audit row, in one transaction; true when queued, false for a repeat
/// of the same press. Nothing is dialled here: `server`'s handler rings the owner.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] (a bad ID, or an alert that is
/// not critical about an inbound text) or [`OwnerToolError::Database`].
pub async fn owner_bridge_press(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    form: &BridgeForm,
    now: Timestamp,
) -> Result<bool, OwnerToolError> {
    fresh_factor(
        conn,
        principal,
        (OwnerAction::Settings, OWNER_BRIDGE_ROUTE),
        now,
    )
    .await?;
    let parse = |id: &str| Uuid::parse_str(id.trim()).map_err(|_| OwnerToolError::Refused);
    let (alert, press) = (parse(&form.alert)?, parse(&form.press)?);
    let subject = alert_subject(conn, alert).await.map_err(store)?;
    let subject = subject.ok_or(OwnerToolError::Refused)?;
    if !bridgeable(&subject.severity, subject.subject_kind.as_deref()) {
        return Err(OwnerToolError::Refused);
    }
    let payload = serde_json::json!({ "alert": alert, "press": press });
    let mut task = NewTask::new(OWNER_BRIDGE_KIND, payload, now);
    task.dedupe_key = Some(format!("{OWNER_BRIDGE_KIND}:{alert}:{press}"));
    let mut tx = conn.begin().await.map_err(store)?;
    if enqueue(&mut tx, &task).await.map_err(store)?.is_none() {
        return Ok(false);
    }
    let entry = AuditEntry {
        actor: Actor::Owner(principal.owner()),
        action: OWNER_BRIDGE_ACTION,
        subject_kind: "ops.alert",
        subject_id: alert,
        change: Change::Action,
    };
    audit(&mut tx, &entry).await.map_err(store)?;
    tx.commit().await.map_err(store)?;
    Ok(true)
}

/// The owner-recorded opt-out's body: the number the homeowner asked, by any other contact, to stop
/// texting. Its `Debug` never prints the number (PRIV-016).
#[derive(Clone, Default, Deserialize)]
pub struct OptOutForm {
    /// The phone number as typed.
    pub phone: String,
}

impl std::fmt::Debug for OptOutForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OptOutForm { phone: [redacted] }")
    }
}

/// CON-035, SEC-043, SEC-006: after the fresh factor, lists the number at once
/// through `messaging::api::suppress_logged` with [`RevokeChannel::Owner`] (logged with its channel
/// and time) and writes one [`OWNER_OPT_OUT_ACTION`] audit row naming the opt-out event's ID only
/// (a repeat for a listed number too), in one transaction; confirmed on screen by the returned
/// notice, never by text.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] for a number that is not a
/// phone number, or [`OwnerToolError::Database`].
pub async fn owner_record_opt_out(
    conn: &mut PgConnection,
    vault: &Vault,
    principal: &OwnerPrincipal,
    form: &OptOutForm,
    now: Timestamp,
) -> Result<SettingsNotice, OwnerToolError> {
    fresh_factor(
        conn,
        principal,
        (OwnerAction::Settings, OWNER_OPT_OUT_ROUTE),
        now,
    )
    .await?;
    let how = (RevokeChannel::Owner, "owner_recorded");
    let mut tx = conn.begin().await.map_err(store)?;
    let (event, added) = match suppress_logged(&mut tx, vault, form.phone.trim(), how, now).await {
        Ok(done) => done,
        Err(OutboxError::BadPhone) => return Err(OwnerToolError::Refused),
        Err(_) => return Err(OwnerToolError::Database),
    };
    let row = (OWNER_OPT_OUT_ACTION, "messaging.optout_event", event);
    owner_audit(&mut tx, principal, row).await?;
    tx.commit().await.map_err(store)?;
    Ok(if added {
        SettingsNotice::OptOutListed
    } else {
        SettingsNotice::OptOutAlready
    })
}
