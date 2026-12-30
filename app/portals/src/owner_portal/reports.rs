//! Renders ledger, dispute and audit views for the owner.
//! Requirements: CALL-019, CALL-022, CON-035, FEE-026, FEE-050, OPS-010, OPS-028, PICK-048, SEC-006, SEC-043, TXT-035, TXT-039, TXT-043.

use super::*;

/// The body of the evidence press: the `dp_` ID of the dispute it names. The pick comes from the
/// route's `{pick}`; the CSRF field is read by `server`'s `CsrfForm`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct EvidenceForm {
    /// The dispute's Stripe ID.
    #[serde(default)]
    pub dispute: String,
}

/// What the review step says above its lists after a press (FEE-026, FEE-050, SEC-043).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewNotice {
    /// A refund press came to this.
    Refund(RefundOutcome),
    /// An evidence press came to this.
    Evidence(OwnerSubmission),
    /// A press without a code from the last 5 minutes: nothing changed.
    NeedsFreshFactor,
}

fn route_of(route: &str, pick: Uuid) -> String {
    route.replace("{pick}", &pick.to_string())
}

fn money_error(e: MoneyEventError) -> OwnerToolError {
    refused_or_store(e != MoneyEventError::NothingCharged)
}

/// SEC-043: the fresh-factor gate of a refund-step press on `route`.
async fn refund_gate(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    route: &str,
    now: Timestamp,
) -> Result<(), OwnerToolError> {
    match require_owner_step_up(conn, principal, (OwnerAction::Refund, route), now).await {
        Err(OwnerAuthError::NeedsFreshFactor) => Err(OwnerToolError::NeedsFreshFactor),
        other => other.map_err(store),
    }
}

/// FEE-026, SEC-006, SEC-043: after a fresh factor, refunds `pick`'s charge in full once
/// through `payments::api::request_refund` with [`RefundTrigger::Owner`]; a replayed press sends
/// nothing and books no second ledger row, and a disputed charge is `Blocked` there. One owner
/// audit row about the pick, written once however often it is pressed; a failed audit write after
/// the refund never hides it: the outcome is answered and the owner alerted.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`], [`OwnerToolError::Refused`] when nothing was charged,
/// or [`OwnerToolError::Database`] when the refund step itself failed.
pub async fn owner_refund(
    pool: &PgPool,
    (stripe, secret): (&impl RefundStripe, &SecretString),
    principal: &OwnerPrincipal,
    pick: Uuid,
    now: Timestamp,
) -> Result<RefundOutcome, OwnerToolError> {
    let mut conn = pool.acquire().await.map_err(store)?;
    let route = route_of(OWNER_REFUND_PRESS_ROUTE, pick);
    refund_gate(&mut conn, principal, &route, now).await?;
    // Payments borrows this pool for its own transactions around Stripe.
    drop(conn);
    let outcome = request_refund(pool, stripe, secret, (pick, RefundTrigger::Owner), now)
        .await
        .map_err(money_error)?;
    let entry = owner_entry(principal, OWNER_REFUND_ACTION, pick, Change::Action);
    let audited = match pool.acquire().await {
        Ok(mut conn) => audit_once(&mut conn, &entry).await.is_ok(),
        Err(_) => false,
    };
    if !audited {
        refund_audit_lost(pool, pick).await;
    }
    Ok(outcome)
}

/// SEC-006, FEE-026: the refund press was answered (refunded, blocked, failed or nothing
/// left to refund) but its owner audit row was not written. What `payments` recorded
/// stands, so the press still answers its outcome; one High [`OWNER_REFUND_AUDIT_ALERT`] about the pick, in its own write, tells the
/// owner the row is missing (a later press writes it, `audit_once`). A failed alert is logged.
async fn refund_audit_lost(pool: &PgPool, pick: Uuid) {
    tracing::warn!("owner refund press answered; its audit row was not written");
    let raised = async {
        let mut conn = pool.acquire().await.ok()?;
        let subject = ("picks.pick", pick);
        raise_alert_once(&mut conn, OWNER_REFUND_AUDIT_ALERT, Severity::High, subject)
            .await
            .ok()
    };
    if raised.await.is_none() {
        tracing::warn!("owner refund audit-missing alert was not written");
    }
}

fn owner_entry(
    principal: &OwnerPrincipal,
    action: &'static str,
    pick: Uuid,
    change: Change,
) -> AuditEntry {
    AuditEntry {
        actor: Actor::Owner(principal.owner()),
        action,
        subject_kind: "picks.pick",
        subject_id: pick,
        change,
    }
}

/// After a fresh factor, records that the owner sent the evidence of `pick`'s own dispute
/// `form.dispute` in Stripe by hand (FEE-050, SEC-006), through
/// `payments::api::record_pick_owner_submission`. `Recorded` writes one owner audit row about the
/// pick in the same transaction; `AlreadyIn` writes nothing more; `NotThisPick` (another pick's
/// dispute, or none) writes nothing at all and the page shows a plain error.
///
/// # Errors
///
/// [`OwnerToolError::NeedsFreshFactor`] or [`OwnerToolError::Database`].
pub async fn owner_dispute_evidence(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (pick, form): (Uuid, &EvidenceForm),
    now: Timestamp,
) -> Result<OwnerSubmission, OwnerToolError> {
    let route = route_of(OWNER_EVIDENCE_ROUTE, pick);
    refund_gate(conn, principal, &route, now).await?;
    let mut tx = conn.begin().await.map_err(store)?;
    let answer = record_pick_owner_submission(&mut tx, pick, form.dispute.trim(), now)
        .await
        .map_err(money_error)?;
    if answer == OwnerSubmission::Recorded {
        let change = Change::Field("submitted_at");
        let entry = owner_entry(principal, OWNER_EVIDENCE_ACTION, pick, change);
        audit(&mut tx, &entry).await.map_err(store)?;
    }
    tx.commit().await.map_err(store)?;
    Ok(answer)
}

/// One of the pick's disputes as the review step lists it (FEE-050).
#[derive(Debug, Clone)]
struct DisputeRow {
    pub(super) id: String,
    pub(super) amount: String,
    pub(super) due: String,
    pub(super) fee: String,
    pub(super) standing: &'static str,
    pub(super) open: bool,
}

fn dispute_row(d: DisputeView) -> DisputeRow {
    let standing = match (d.submitted_at, d.auto_submit && d.due_at.is_some()) {
        (Some(_), _) => "The evidence is in.",
        (None, true) => "We send the evidence 2 days before the due date.",
        (None, false) => "You need to counter or accept this one in Stripe.",
    };
    DisputeRow {
        open: d.submitted_at.is_none(),
        amount: money(d.amount_cents.unsigned_abs()),
        due: d
            .due_at
            .map_or_else(|| "date not given by Stripe".to_owned(), arizona),
        fee: money(d.fee_at_stake_cents.unsigned_abs()),
        standing,
        id: d.dispute,
    }
}

#[derive(Template)]
#[template(path = "owner_refund.html")]
struct RefundView<'a> {
    pub(super) csrf: &'a str,
    pub(super) pick: String,
    pub(super) refund_route: String,
    pub(super) evidence_route: String,
    pub(super) step_up_route: &'static str,
    pub(super) state: &'static str,
    pub(super) may_refund: bool,
    pub(super) notice: Option<(&'static str, bool)>,
    pub(super) step_up: bool,
    pub(super) disputes: Vec<DisputeRow>,
}

/// The notice line and whether it is an error.
fn notice_line(notice: ReviewNotice) -> (&'static str, bool) {
    match notice {
        ReviewNotice::Refund(RefundOutcome::Refunded(_)) => ("Refunded in full.", false),
        ReviewNotice::Refund(RefundOutcome::Unchanged) => (
            "Nothing new was sent. A refund was already done or is on its way.",
            false,
        ),
        ReviewNotice::Refund(RefundOutcome::Blocked) => (
            "Error: This charge is disputed, so it can't be refunded. Nothing was sent.",
            true,
        ),
        ReviewNotice::Refund(RefundOutcome::Failed) => (
            "Not refunded yet. We'll try again every hour and let you know.",
            false,
        ),
        ReviewNotice::Evidence(OwnerSubmission::Recorded) => ("Marked as sent by you.", false),
        ReviewNotice::Evidence(OwnerSubmission::InProgress) => (
            "An automatic submission is in progress. Check Stripe and try again in a minute.",
            false,
        ),
        ReviewNotice::Evidence(OwnerSubmission::AlreadyIn) => {
            ("That evidence is already in.", false)
        }
        ReviewNotice::Evidence(OwnerSubmission::NotThisPick) => (
            "Error: That dispute is not on this charge. Nothing was changed.",
            true,
        ),
        ReviewNotice::NeedsFreshFactor => (
            "Error: You need a code from the last 5 minutes. Nothing was changed.",
            true,
        ),
    }
}

/// FEE-026: where the refund stands, and whether the refund press is offered.
fn state_line(state: PickRefundState) -> (&'static str, bool) {
    match state {
        PickRefundState::NoRefund => ("No refund yet.", true),
        PickRefundState::InFlight => (
            "A refund is on its way. Stripe has not said it went through.",
            false,
        ),
        PickRefundState::Succeeded => ("Refunded in full.", false),
        PickRefundState::Failed => (
            "The last refund didn't go through. We'll try again every hour.",
            true,
        ),
        PickRefundState::Blocked => ("This charge is disputed, so it can't be refunded.", false),
    }
}

/// FEE-026, FEE-050, SEC-006: pick `pick`'s refund review step, its forms carrying `csrf`:
/// where its refund stands, the refund press unless the charge is disputed or refunded or a try is
/// on its way, and only this pick's own disputes with the fee at stake, each not yet in offering
/// "I submitted this dispute's evidence in Stripe myself". Reads only.
///
/// # Errors
/// [`OwnerToolError::Database`] for a failed read or render.
pub async fn owner_refund_page(
    conn: &mut PgConnection,
    csrf: &str,
    pick: Uuid,
    notice: Option<ReviewNotice>,
) -> Result<String, OwnerToolError> {
    let state = refund_state(conn, pick).await.map_err(store)?;
    let disputes = disputes_of(conn, pick).await.map_err(store)?;
    let (state, may_refund) = state_line(state);
    RefundView {
        csrf,
        pick: pick.to_string(),
        refund_route: route_of(OWNER_REFUND_PRESS_ROUTE, pick),
        evidence_route: route_of(OWNER_EVIDENCE_ROUTE, pick),
        step_up_route: OWNER_STEP_UP_ROUTE,
        may_refund,
        state,
        step_up: notice == Some(ReviewNotice::NeedsFreshFactor),
        notice: notice.map(notice_line),
        disputes: disputes.into_iter().map(dispute_row).collect(),
    }
    .render()
    .map_err(store)
}

/// One audit row as the viewer lists it: IDs, code names and an Arizona time only (SEC-006).
#[derive(Debug, Clone)]
struct LogRow {
    pub(super) at: String,
    pub(super) actor: String,
    pub(super) action: String,
    pub(super) subject: String,
    pub(super) change: String,
}

fn log_row(r: AuditRow) -> LogRow {
    let actor = match (r.actor_kind.as_str(), r.actor_id) {
        ("system", _) => "System".to_owned(),
        ("owner", _) => "Owner".to_owned(),
        (kind, Some(id)) => format!("{kind} {id}"),
        (kind, None) => kind.to_owned(),
    };
    let change = match (r.from_status, r.to_status, r.field) {
        (Some(from), Some(to), _) => format!("{from} to {to}"),
        (_, _, Some(field)) => field,
        _ => String::new(),
    };
    LogRow {
        at: arizona(r.at),
        actor,
        action: r.action,
        subject: format!("{} {}", r.subject_kind, r.subject_id),
        change,
    }
}

#[derive(Template)]
#[template(path = "owner_audit_log.html")]
struct AuditLogView {
    pub(super) rows: Vec<LogRow>,
    pub(super) next: Option<String>,
}

/// SEC-006, OPS-010: the audit log viewer, up to [`AUDIT_PAGE_ROWS`] rows after row `after`,
/// oldest first, each with its actor; a full page links to the next. Reads only.
///
/// # Errors
/// [`OwnerToolError::Database`] for a failed read or render.
pub async fn owner_audit_log_page(
    conn: &mut PgConnection,
    after: i64,
) -> Result<String, OwnerToolError> {
    let rows = export_audit(conn, after, AUDIT_PAGE_ROWS)
        .await
        .map_err(store)?;
    let full = i64::try_from(rows.len()).is_ok_and(|n| n == AUDIT_PAGE_ROWS);
    let next = rows
        .last()
        .filter(|_| full)
        .map(|r| format!("{OWNER_AUDIT_LOG_ROUTE}?after={}", r.id));
    AuditLogView {
        rows: rows.into_iter().map(log_row).collect(),
        next,
    }
    .render()
    .map_err(store)
}

/// OPS-028: whether an alert of `severity` about a `subject_kind` record offers the bridge press:
/// a critical alert about an inbound text, whose sender the bridge can dial.
pub(super) fn bridgeable(severity: &str, subject_kind: Option<&str>) -> bool {
    severity == "critical" && subject_kind == Some("messaging.inbox")
}

/// The newest filed Stripe written answer as shown (PICK-048).
#[derive(Debug, Clone)]
pub(super) struct StripeRow {
    pub(super) answered_on: String,
    pub(super) reference: String,
    pub(super) allows: bool,
    pub(super) filed: String,
}

// Spanish, business texting and safety calls require written approval and a fresh factor.

/// The settings page's on-screen confirmation of the change just made (CON-035, PICK-048).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsNotice {
    /// The owner set or cleared the return date.
    AwaySaved,
    /// The date was malformed or already past in Arizona.
    AwayInvalid,
    /// The number is now on the suppression list.
    OptOutListed,
    /// The number was already on the list; nothing changed.
    OptOutAlready,
    /// Stripe's written answer was filed.
    StripeAnswerFiled,
    /// The safety voice call is now on (or already was).
    SafetyCallOn,
    /// The safety voice call is now off (or already was).
    SafetyCallOff,
    /// Not turned on: no approval date and reference (CALL-019).
    SafetyCallNoApproval,
    /// Not turned on: these CALL-022 items are not met.
    SafetyCallUnmet(Conditions),
    /// Spanish conversations are now on, with the records given.
    SpanishOn,
    /// Spanish conversations are now off (or already were).
    SpanishOff,
    /// Spanish conversations not turned on: these records are missing (TXT-039, TXT-043).
    SpanishMissing(SpanishGaps),
    /// The provider's answer on business texting is filed (TXT-035).
    BusinessAnswerFiled,
    /// Business texting is now on.
    BusinessTextingOn,
    /// Business texting is now off (or already was).
    BusinessTextingOff,
    /// Business texting not turned on: no filed answer says yes with a campaign (TXT-035).
    BusinessTextingRefused,
}

impl SettingsNotice {
    /// The confirmation line.
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::AwaySaved => "Saved your away setting.",
            Self::AwayInvalid => "Choose today or a later date, or clear the date if you’re back.",
            Self::OptOutListed => "Done. We won't text or auto-call that number again.",
            Self::OptOutAlready => "That number was already off our texts. Nothing changed.",
            Self::StripeAnswerFiled => "Saved. Stripe's answer is below.",
            Self::SafetyCallOn => "Saved. The safety voice call is on.",
            Self::SafetyCallOff => "Saved. The safety voice call is off.",
            Self::SafetyCallNoApproval => {
                "Not turned on. Enter the date and reference of your attorney's written approval."
            }
            Self::SafetyCallUnmet(_) => {
                "Not turned on. These parts of the safety call aren't built and tested yet:"
            }
            Self::SpanishOn => "Saved. Spanish conversations are on.",
            Self::SpanishOff => "Saved. Spanish conversations are off.",
            Self::SpanishMissing(_) => {
                "Spanish conversations are still off. Here's what's missing:"
            }
            Self::BusinessAnswerFiled => "Saved. The texting provider's answer is below.",
            Self::BusinessTextingOn => "Done. Business texting is on.",
            Self::BusinessTextingOff => "Done. Business texting is off.",
            Self::BusinessTextingRefused => {
                "Business texting is still off. You need the provider's yes and the campaign reference first."
            }
        }
    }

    /// Whether the change was refused, so `server` answers 400 (CALL-019, CALL-022).
    #[must_use]
    pub fn refused(self) -> bool {
        matches!(
            self,
            Self::AwayInvalid
                | Self::SafetyCallNoApproval
                | Self::SafetyCallUnmet(_)
                | Self::SpanishMissing(_)
                | Self::BusinessTextingRefused
        )
    }

    /// A11Y-030: for a refusal, the HTML ID of the control its message sits by and the
    /// message; `None` for a change made.
    pub(super) fn control(self) -> Option<(&'static str, &'static str)> {
        let id = match self {
            Self::AwayInvalid => "away-until",
            Self::SafetyCallNoApproval => "safety-date",
            Self::SafetyCallUnmet(_) => "safety-on",
            Self::SpanishMissing(_) => "spanish-reviewed-on",
            Self::BusinessTextingRefused => "business-on",
            _ => return None,
        };
        Some((id, self.line()))
    }

    /// TXT-039, TXT-043: the missing records a Spanish refusal names, in words; empty otherwise.
    pub(super) fn spanish_missing(self) -> Vec<&'static str> {
        let Self::SpanishMissing(gaps) = self else {
            return Vec::new();
        };
        gaps.items().into_iter().map(missing_words).collect()
    }

    /// CALL-022: the unmet items a refusal names, in words; empty for any other notice.
    pub(super) fn unmet(self) -> Vec<&'static str> {
        let Self::SafetyCallUnmet(met) = self else {
            return Vec::new();
        };
        unmet_conditions(&met)
            .into_iter()
            .map(condition_words)
            .collect()
    }
}

/// CALL-022: one condition's code name in words for the settings page.
fn condition_words(code: &'static str) -> &'static str {
    match code {
        "narrowed_trigger" => {
            "Only gas, carbon monoxide, smoke, fire, burning, spark and shock words start a call."
        }
        "recent_only" => {
            "A call goes only to the number that texted, within 30 minutes of the text."
        }
        "script" => {
            "The recorded message runs under 30 seconds. It says to press 9 to stop our calls."
        }
        "other_number" => "The call comes from a number other than our main number.",
        "list_checked" => "Before every call, we check the person hasn't asked us to stop.",
        "consent_text" => "From the first day the call is on, the welcome text mentions it.",
        "logged" => {
            "Each call is logged: the text that started it, the message version, the time, the result and any key pressed."
        }
        other => other,
    }
}

/// The records a Spanish turn-on lacked, as a set that is `Copy` (TXT-039, TXT-043).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanishGaps(u8);

/// Every [`Missing`] item in the order the page names them.
const MISSING_ORDER: [Missing; 6] = [
    Missing::ReviewDate,
    Missing::Reviewer,
    Missing::ReviewedTemplates,
    Missing::NoteDate,
    Missing::NoteReference,
    Missing::Sample,
];

impl SpanishGaps {
    /// The set holding `items`.
    #[must_use]
    pub fn of(items: &[Missing]) -> Self {
        let bits = MISSING_ORDER
            .iter()
            .enumerate()
            .filter(|(_, m)| items.contains(m))
            .fold(0u8, |acc, (i, _)| acc | (1 << i));
        Self(bits)
    }

    /// The items in the set, in the page's order.
    #[must_use]
    pub fn items(self) -> Vec<Missing> {
        MISSING_ORDER
            .iter()
            .enumerate()
            .filter(|(i, _)| self.0 & (1 << i) != 0)
            .map(|(_, m)| *m)
            .collect()
    }
}

/// `version` in groups of 8 characters, so the page wraps it at any width (A11Y-008);
/// the form joins the groups again. A template ID is shown split at each `_`, where the page
/// offers a line break.
pub(super) fn grouped(version: &str) -> String {
    version
        .as_bytes()
        .chunks(8)
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join(" ")
}

/// TXT-039, TXT-043: one missing record in words for the settings page.
fn missing_words(item: Missing) -> &'static str {
    match item {
        Missing::ReviewDate => "The date of the professional translation review.",
        Missing::Reviewer => "The reviewer's name (200 characters at most).",
        Missing::ReviewedTemplates => {
            "A review that lists every Spanish text below at the version shown. A text added or changed since the review needs a new one."
        }
        Missing::NoteDate => {
            "The date you updated the campaign description to say texts are in English or Spanish."
        }
        Missing::NoteReference => {
            "The reference for that campaign update (200 characters at most)."
        }
        Missing::Sample => "A Spanish sample message (1,600 characters at most).",
    }
}

/// The Spanish records in force as shown.
#[derive(Debug, Clone)]
pub(super) struct SpanishRow {
    pub(super) reviewed_on: String,
    pub(super) reviewer: String,
    pub(super) note_on: String,
    pub(super) note_reference: String,
}

impl SpanishRow {
    /// The records in force, their dates in words.
    pub(super) fn of(f: &SpanishInForce) -> Self {
        Self {
            reviewed_on: f.reviewed_on.strftime("%B %-d, %Y").to_string(),
            reviewer: f.reviewer.clone(),
            note_on: f.note_on.strftime("%B %-d, %Y").to_string(),
            note_reference: f.note_reference.clone(),
        }
    }
}
