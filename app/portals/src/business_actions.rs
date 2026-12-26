//! The pages a business acts on: the email link pages, the job page and the quote form.
//!
//! They hold the checks and the words; `server` reads the data and serves the routes. The fee lines
//! come from `payments::api`, so this file never works out a fee.
//! Never break: each page works without JavaScript and says what its one button will do before it
//! is pressed, and a deadline is an end time, never a countdown.
//! The auto-confirm box and the sample pick are not connected yet (see `docs/status.md`).
//! Requirements: BIZ-010, BIZ-028, BIZ-032, BIZ-034, BIZ-038, BIZ-042, BIZ-049, BIZ-058, PICK-006,
//! PICK-039, PICK-040, PICK-047, PICK-048, PICK-050, PICK-051, PICK-052, PICK-053, PICK-056,
//! PICK-057, FEE-043, A11Y-023, A11Y-024, A11Y-030, SEC-026, SEC-034, SEC-038, OPS-036, OPS-037,
//! OPS-047, CARD-020, CARD-023, CARD-024, INT-044, INT-046, REC-010, WORD-002.

use askama::Template;
use jiff::Timestamp;
use jiff::civil::Date;
use laftly_businesses::api::{
    Acting, LargestJob, ServiceArea, ServiceAreaProblem, business_statement, offer_sample_pick,
    save_service_area,
};
use laftly_core::api::{Cents, NewTask, brand, dollars, enqueue};
use laftly_intake::api::paused_by_homeowner;
use laftly_messaging::api::{notice_log, record_first_open};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    BusinessId, Fee, FeeError, FeeQuote, JobFeeFacts, Period as FeePeriod, PeriodJob, Tier,
    fee_for, period_fee_for, saved_card_of,
};
use laftly_picks::api::{Backup, cant_take, cant_take_job};
use laftly_quotes::api::{
    AUTO_CONFIRM_VERSION, AutoConfirmError as QuotesAutoError, AutoConfirmTick, DayPart, Format,
    JobPage, NoteProblem, OTHER_SCHEDULE, Parts, Period, Permit, Price, PriceFields, PriceProblem,
    QuoteFacts, Spanish, TripFee, Untick, VisitSchedule, auto_confirm_authorization,
    auto_confirm_of, format_definition, stripe_answer_filed, tick_auto_confirm, trip_code,
    untick_auto_confirm,
};
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::action_links::{
    ActionKind, ActionLinkError, OPEN_IN_BROWSER_LINE, action_link_business,
};
use crate::business_auth::{BusinessPrincipal, Need};
use crate::business_portal::{SensitiveChange, StepUpError, require_step_up};
use crate::business_signup::{area_field, area_message};
use crate::confirm_pay::FEE_FREE_LINE;
use crate::email_check::{MailApp, sample_pick_page};
use crate::not_a_fit::NotAFitChoice;
use crate::session::PortalsError;

/// The `core.task` kind "Ask about a charge" raises; the handler opens the help request.
pub const HELP_REQUEST_KIND: &str = "help_request_opened";

/// BIZ-032: the reply line every charge question gets, with the brand's display name.
#[must_use]
pub fn charge_reply_line() -> String {
    let name = brand().display_name();
    format!("The {name} owner gets charge questions right away and usually replies within 2 days.")
}

/// BIZ-028: the longest "Busy for <n> days" setting.
pub const BUSY_DAYS_MAX: u32 = 60;

/// The most minutes the optional "minutes this quote took" field takes (OPS-047).
pub const QUOTE_MINUTES_MAX: i32 = 600;

fn whole(cents: u64) -> String {
    dollars(cents, Cents::IfAny)
}

/// BIZ-028: the days of a "Busy for <n> days" form, 1 to 60; anything else is `None`.
#[must_use]
pub fn busy_days(raw: &str) -> Option<u32> {
    raw.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=BUSY_DAYS_MAX).contains(n))
}

/// BIZ-028: the portal line "Busy until <date>" for `days` busy days from `today` (Arizona).
#[must_use]
pub fn busy_until_line(today: Date, days: u32) -> String {
    let until = today.saturating_add(jiff::Span::new().days(i64::from(days)));
    format!("Busy until {}.", until.strftime("%A, %B %-d"))
}

/// BIZ-028: what to do when the "Busy for <n> days" value is not a whole number from 1 to 60.
pub const BUSY_DAYS_ERROR: &str = "Enter a number of days from 1 to 60.";

/// SEC-026, A11Y-023: what the page for `kind` says it will do, before its button. SEC-004: a
/// Confirm link opened with no live session asks for a Verify code; a `signed_in` person goes
/// straight to the review step, so their page promises no code.
#[must_use]
pub const fn does_line(kind: ActionKind, signed_in: bool) -> &'static str {
    match kind {
        ActionKind::Quote => "Send your quote for this job. The homeowner sees it after you send.",
        ActionKind::Confirm if signed_in => "You'll see the job and the fee before you confirm.",
        ActionKind::Confirm => {
            "We'll send you a code. Then you'll see the job and the fee before you confirm."
        }
        ActionKind::Hold => {
            "You get 2 more business hours to confirm this job. You can do this once per job."
        }
        ActionKind::Away => {
            "While you're away, the time to confirm a new pick starts when you're back."
        }
        ActionKind::Pause => "We'll stop sending new job cards until you tap Resume.",
        ActionKind::Resume => "We'll start sending you new job cards again.",
        ActionKind::Busy => "We won't send new job cards for the number of days you choose.",
        ActionKind::LinkPhone => {
            "Add this phone to your business so you can call homeowners from it."
        }
        ActionKind::Approve => "Let this phone call homeowners for your business.",
        ActionKind::AskCharge => {
            "Send us your question about this charge. You'll get the charge details right away."
        }
    }
}

// --- The page an email link opens ---------------------------------------------------------------
// Says what the action does, for which job, and has one button that does it. Opening it
// changes nothing, because mail scanners open every link in an email. [`action_page`]
// is the common page; [`away_page`] adds one field, the hours the business will be
// away.

/// The facts an action page shows (A11Y-023): the job, the Confirm window's end time, whether
/// the person is signed in, a refused Busy value and the form's CSRF token.
#[derive(Debug, Clone, Copy)]
pub struct ActionFacts<'a> {
    /// The action.
    pub kind: ActionKind,
    /// The job number, when the action is about one job.
    pub job_number: &'a str,
    /// The end time (Arizona), never a countdown, when a window applies.
    pub ends_at: Option<&'a str>,
    /// Whether the person has a live business session (SEC-004: no code step then).
    pub signed_in: bool,
    /// The "days" value of a refused Busy submit, kept and shown with its error (A11Y-030);
    /// `None` at first render.
    pub days: Option<&'a str>,
    /// The form's CSRF token.
    pub csrf: &'a str,
}

#[derive(Template)]
#[template(path = "business_actions.html")]
struct ActionsView<'a> {
    action: Option<ActionView<'a>>,
    form: Option<&'a QuoteFormFacts>,
    form_answers: &'a [(String, String)],
    fee_rule: Option<&'a str>,
    warning: Option<&'a LargestWarning>,
    auto_box: Option<&'a AutoConfirmBox>,
    page: Option<JobView<'a>>,
    price: Option<&'a PriceForm<'a>>,
    price_error: bool,
    area: Option<&'a AreaSettings<'a>>,
    csrf: &'a str,
}

/// What the business job page shows of one job (CARD-023), already gated by `quotes`.
struct JobView<'a> {
    job_number: &'a str,
    card_lines: Vec<&'a str>,
    answers: &'a [(String, String)],
    later: &'a [String],
    photos: &'a [String],
    project_file: Option<&'a str>,
    concept: Option<(&'a str, &'static str)>,
    sent: u32,
    quoted: u32,
    controls: Option<QuoteControls<'a>>,
    statement: String,
    not_a_fit: Option<NotAFitChoice<'a>>,
}

// --- The job page -------------------------------------------------------------------------------
// The approved job card, every answer, the photos through short-lived links, the project
// file, and any concept image with its "AI-generated" label on it and beside it. The
// server uses [`job_details_page_choice`], which adds the business's own quote controls
// and "Not a fit for us" with its four one-tap reasons. Nothing here can show the
// homeowner's name, phone or address: the page data has none.

/// The links a job page needs beside its data: each photo's `/photos/<token>` path, in
/// [`JobPage::photos`] order, and the concept image's, each from `privacy::api::issue_link`
/// (PRIV-014, PRIV-028).
#[derive(Debug, Clone, Copy)]
pub struct JobPageLinks<'a> {
    /// The job number shown in the heading.
    pub job_number: &'a str,
    /// One link per photo, in the page's photo order.
    pub photos: &'a [String],
    /// The concept image's link, when the page has one.
    pub concept: Option<&'a str>,
}

/// The job page without quote controls or "Not a fit". Only tests call this; the server uses
/// [`job_details_page_choice`]. A concept image is shown only when the page names one, and photos
/// only when their links match [`JobPage::photos`] one for one, so no unchecked image is ever shown
/// (CARD-023, INT-044 to INT-046, A11Y-027).
///
/// # Errors
/// The template's render error.
pub fn job_details_page(page: &JobPage, links: &JobPageLinks<'_>) -> Result<String, askama::Error> {
    render_job(page, links, None, None)
}

/// [`job_details_page`] with the business's own quote controls: change or withdraw before any pick,
/// send again after a withdrawal, and a closed line once the job has had a pick. Only tests call
/// this (PICK-051).
///
/// # Errors
/// The template's render error.
pub fn job_details_page_with_quote(
    page: &JobPage,
    links: &JobPageLinks<'_>,
    controls: QuoteControls<'_>,
) -> Result<String, askama::Error> {
    render_job(page, links, Some(controls), None)
}

/// PICK-057, CARD-020: the job page with "Not a fit for us" and its four
/// one-tap reasons ([`NotAFitChoice`], posting to `NOT_A_FIT_ROUTE`), and the quote controls when
/// given. Every job page shows the WORD-002 business statement under the job card.
///
/// # Errors
/// The template's render error.
pub fn job_details_page_choice(
    page: &JobPage,
    links: &JobPageLinks<'_>,
    controls: Option<QuoteControls<'_>>,
    choice: NotAFitChoice<'_>,
) -> Result<String, askama::Error> {
    render_job(page, links, controls, Some(choice))
}

/// Renders the job page with or without the quote controls and the not-a-fit choice.
fn render_job(
    page: &JobPage,
    links: &JobPageLinks<'_>,
    controls: Option<QuoteControls<'_>>,
    not_a_fit: Option<NotAFitChoice<'_>>,
) -> Result<String, askama::Error> {
    let concept = page
        .concept()
        .and_then(|(_, label)| links.concept.map(|link| (link, label)));
    let view = JobView {
        job_number: links.job_number,
        card_lines: page.card().text().lines().collect(),
        answers: page.answers(),
        later: page.later(),
        photos: if links.photos.len() == page.photos().len() {
            links.photos
        } else {
            &[]
        },
        project_file: page.project_file(),
        concept,
        sent: page.sent(),
        quoted: page.quoted(),
        controls,
        statement: business_statement(),
        not_a_fit,
    };
    ActionsView {
        action: None,
        form: None,
        form_answers: &[],
        fee_rule: None,
        warning: None,
        auto_box: None,
        page: Some(view),
        price: None,
        price_error: false,
        area: None,
        csrf: "",
    }
    .render()
}

struct ActionView<'a> {
    title: String,
    does: &'static str,
    ends_at: Option<&'a str>,
    field: Option<NumberField<'a>>,
}

impl ActionView<'_> {
    /// The page's one field's error, when it has one (A11Y-030: the "Error: " title).
    fn field_error(&self) -> Option<&str> {
        self.field.as_ref().and_then(|f| f.error.as_deref())
    }
}

/// An action page's one labelled whole-number field (Busy's days, Away's hours) with its kept
/// value and its A11Y-030 error.
struct NumberField<'a> {
    name: &'static str,
    label: String,
    value: &'a str,
    error: Option<String>,
}

/// What the Away page shows beside its [`ActionFacts`] (BIZ-034): the most hours ahead
/// the setting allows, a refused submit's kept hours value and the refusal's reason, if any.
#[derive(Debug, Clone, Copy)]
pub struct AwayForm<'a> {
    /// The most whole hours "Away until" may be set ahead (the setting's limit; 4 by default).
    pub max_hours: u32,
    /// The "hours" value of a refused submit, kept and shown with its error; `None` at first.
    pub hours: Option<&'a str>,
    /// Why a submit with valid hours was refused (shown as the field's error), if it was.
    pub refused: Option<&'a str>,
}

/// BIZ-034: the hours of an Away form, 1 to `max_hours`; anything else is `None`.
#[must_use]
pub fn away_hours(raw: &str, max_hours: u32) -> Option<u32> {
    raw.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=max_hours).contains(n))
}

/// BIZ-034, A11Y-030: what to do when the Away hours are not a whole number from 1 to `max_hours`.
#[must_use]
pub fn away_hours_error(max_hours: u32) -> String {
    format!("Enter a number of hours from 1 to {max_hours}.")
}

/// BIZ-038, SEC-026, A11Y-023: the page an action link opens, with one button that acts.
///
/// # Errors
/// The template's render error.
pub fn action_page(facts: &ActionFacts<'_>) -> Result<String, askama::Error> {
    let days = facts.days.unwrap_or_default();
    let field = (facts.kind == ActionKind::Busy).then(|| NumberField {
        name: "days",
        label: format!("Number of days (1 to {BUSY_DAYS_MAX})"),
        value: days,
        error: facts
            .days
            .filter(|d| busy_days(d).is_none())
            .map(|_| BUSY_DAYS_ERROR.to_owned()),
    });
    render_action(facts, field)
}

/// BIZ-034, BIZ-038, SEC-026, A11Y-023, A11Y-030: the Away link's page: what it does,
/// one labelled field for the hours back (1 to `form.max_hours`) and one button; a refused
/// submit shows it again with the kept value, the reason by the field and in a focused summary.
///
/// # Errors
/// The template's render error.
pub fn away_page(facts: &ActionFacts<'_>, form: AwayForm<'_>) -> Result<String, askama::Error> {
    let hours = form.hours.unwrap_or_default();
    let bad = form
        .hours
        .filter(|h| away_hours(h, form.max_hours).is_none())
        .map(|_| away_hours_error(form.max_hours));
    let field = NumberField {
        name: "hours",
        label: format!("Hours until you're back (1 to {})", form.max_hours),
        value: hours,
        error: bad.or_else(|| form.refused.map(str::to_owned)),
    };
    render_action(facts, Some(field))
}

/// An action page for `facts` with its one field, if any.
fn render_action(
    facts: &ActionFacts<'_>,
    field: Option<NumberField<'_>>,
) -> Result<String, askama::Error> {
    let action = ActionView {
        title: facts.kind.link_text(facts.job_number),
        does: does_line(facts.kind, facts.signed_in),
        ends_at: facts.ends_at,
        field,
    };
    ActionsView {
        action: Some(action),
        form: None,
        form_answers: &[],
        fee_rule: None,
        warning: None,
        auto_box: None,
        page: None,
        price: None,
        price_error: false,
        area: None,
        csrf: facts.csrf,
    }
    .render()
}

// --- Can't take it ------------------------------------------------------------------------------
// A business that was picked but can't do the job says so here. [`cant_take_pick`] ends
// the pick at once with no fee, and the job passes to the homeowner's backup, or back to
// the quotes when there is none.

/// PICK-050: what the "Can't take it" page says before its one button.
pub const CANT_TAKE_LINE: &str = "This ends the homeowner's pick of your quote right away. There's no introduction fee, and it doesn't count against your business.";

/// PICK-050, SEC-026, A11Y-023: the "Can't take it" page of the pick on job `job_number`: what it
/// does, then one CSRF button; a GET of it changes nothing.
///
/// # Errors
/// The template's render error.
pub fn cant_take_page(job_number: &str, csrf: &str) -> Result<String, askama::Error> {
    let action = ActionView {
        title: format!("Can't take it: job {job_number}"),
        does: CANT_TAKE_LINE,
        ends_at: None,
        field: None,
    };
    ActionsView {
        action: Some(action),
        form: None,
        form_answers: &[],
        fee_rule: None,
        warning: None,
        auto_box: None,
        page: None,
        price: None,
        price_error: false,
        area: None,
        csrf,
    }
    .render()
}

/// PICK-050, PICK-047, SEC-019: the "Can't take it" button for pick `pick`, in the
/// caller's transaction: only the owner or a "Confirm and billing" member of the picked business,
/// and only while the pick waits for its Confirm (else `None`, nothing changed). The pick ends at
/// once with no fee and moves to her backup; the answer says whether it moved
/// ([`Backup::Moved`]) or PICK-046's text is due ([`Backup::NoBackup`]).
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn cant_take_pick(
    tx: &mut PgConnection,
    principal: &BusinessPrincipal,
    pick: Uuid,
    now: Timestamp,
) -> Result<Option<Backup>, PortalsError> {
    let business = principal.business;
    if !principal.may(business, Need::ConfirmAndBilling) {
        return Ok(None);
    }
    let job = cant_take_job(tx, pick, business).await;
    let Some(job) = job.map_err(|_| PortalsError::Database)? else {
        return Ok(None);
    };
    let paused = paused_by_homeowner(tx, job)
        .await
        .map_err(|_| PortalsError::Database)?;
    let by = (Actor::Business(business), now);
    cant_take(tx, (pick, job), paused, by)
        .await
        .map(Some)
        .map_err(|_| PortalsError::Database)
}

// --- What a quote would cost the business -------------------------------------------------------
// [`fee_lines`] shows the introduction fee, and what it is based on, before the business
// sends a quote. The amounts come from `payments::api`; this file only puts them into
// words.

/// REC-004, REC-010: a per-visit price has no visit schedule on the form, and
/// `payments` takes a per-visit price only as `Weekly` with weekly visits or converted to a
/// monthly amount by the caller, so it gets no fee line (`NeedsPeriod`) rather than a guessed
/// weekly one.
const fn fee_period(period: Period) -> Result<FeePeriod, FeeError> {
    match period {
        Period::Visit => Err(FeeError::NeedsPeriod),
        Period::Week => Ok(FeePeriod::Weekly),
        Period::Month => Ok(FeePeriod::Monthly),
        Period::Quarter => Ok(FeePeriod::Quarterly),
        Period::Year => Ok(FeePeriod::Yearly),
    }
}

fn fee_line(fee: Fee, how: &str) -> String {
    match fee {
        Fee::FeeFree { .. } => FEE_FREE_LINE.to_owned(),
        Fee::Charged { basis: None, tier } => format!(
            "If picked, this quote's fee is {} (the set fee for a diagnostic visit in this category).",
            whole(tier.cents())
        ),
        Fee::Charged {
            basis: Some(b),
            tier,
        } => {
            let capped = Tier::for_basis(b) != tier;
            let cap = if capped {
                format!(", capped at {}", whole(tier.cents()))
            } else {
                String::new()
            };
            format!(
                "If picked, this quote's fee is {} ({how} {}{cap}).",
                whole(tier.cents()),
                whole(b)
            )
        }
    }
}

/// PICK-039, FEE-043: the introduction fee by job size each part of `price`
/// would carry if picked, with its basis, computed by `payments::api` for `job`.
///
/// # Errors
/// [`FeeError`] when the quote can't carry a fee yet (an hourly quote with no hours outside a
/// diagnostic-visit category, a missing period, a per-visit price); the form shows the field's
/// error instead.
pub fn fee_lines(price: &Price, job: PeriodJob) -> Result<Vec<String>, FeeError> {
    let one = |quote, how: &str| fee_for(quote, job.job).map(|f| vec![fee_line(f, how)]);
    match price {
        Price::Firm(c) => one(FeeQuote::Fixed(*c), "price"),
        Price::Range { low, high, .. } => one(
            FeeQuote::Range {
                low: *low,
                high: *high,
            },
            "range midpoint",
        ),
        Price::Hourly { rate, hours } => one(
            FeeQuote::Hourly {
                rate: *rate,
                hours: *hours,
            },
            "your rate times the hours, midpoint",
        ),
        Price::VisitFee(v) => one(FeeQuote::DiagnosticVisit { visit_fee: *v }, "price"),
        Price::Monthly { cents, period, .. } => {
            let quote = FeeQuote::Fixed(*cents);
            let fee = period_fee_for(quote, Some(fee_period(*period)?), job)?;
            Ok(vec![fee_line(fee, "4 months of the price")])
        }
        Price::Tiers(tiers) => tiers
            .iter()
            .map(|(name, c)| {
                let fee = fee_for(FeeQuote::Fixed(*c), job.job)?;
                Ok(fee_line(fee, "price").replacen(
                    "If picked,",
                    &format!("If the homeowner picks {name},"),
                    1,
                ))
            })
            .collect(),
    }
}

/// PICK-039: how the fee of a quote of `format` on this job will be set, for a form that has no
/// price yet: the job type's "no fee" line, the set fee for a diagnostic visit, or the fee table.
/// None for a job whose `fees` are not settled.
#[must_use]
pub fn fee_rule(format: Format, fees: Option<JobFeeFacts>) -> Option<String> {
    let fees = fees?;
    if fees.fee_free {
        return Some(FEE_FREE_LINE.to_owned());
    }
    let [small, medium, large] = Tier::ALL.map(|tier| whole(tier.cents()));
    match format {
        Format::DiagnosticVisit => fee_lines(&Price::VisitFee(0), fees.period_job(true, false))
            .ok()?
            .pop(),
        Format::Monthly => Some(format!(
            "We count four months of the monthly price. The fee never goes over {medium}."
        )),
        Format::Firm | Format::Range | Format::Tiers => Some(format!(
            "You pay one fixed fee when you confirm a pick: {small}, {medium} or {large} by job \
             size. It's not a share of the job."
        )),
    }
}

// --- The facts every quote must state -----------------------------------------------------------
// The form posts text and codes. [`parse_facts`] turns them into `QuoteFacts` once,
// here, and names each field that is missing or wrong. [`prefill`] starts the next form
// from the business's last quote of that kind, leaving out the earliest visit, which is
// never the same twice.

/// The quote fact fields as the form posts them (PICK-040); empty when not chosen.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct FactsForm {
    /// `counts`, `does_not_count` or `none`.
    #[serde(default)]
    pub trip_fee: String,
    /// `included`, `extra` or `on_site`.
    #[serde(default)]
    pub parts: String,
    /// `included`, `not_included` or `not_needed`.
    #[serde(default)]
    pub permit: String,
    /// `yes` or `no`.
    #[serde(default)]
    pub may_change: String,
    /// `YYYY-MM-DD`.
    #[serde(default)]
    pub visit_date: String,
    /// `morning`, `afternoon`, `evening` or `tonight`.
    #[serde(default)]
    pub visit_part: String,
    /// `phone`, `on_site`, `both` or `no`.
    #[serde(default)]
    pub spanish: String,
    /// The optional "minutes this quote took".
    #[serde(default)]
    pub minutes: String,
}

/// A quote fact field left empty or out of range; the form names it (A11Y-030).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactProblem {
    /// Trip fee counts toward the repair.
    TripFee,
    /// Parts and materials.
    Parts,
    /// Permit.
    Permit,
    /// Price may change.
    MayChange,
    /// The earliest visit's date.
    VisitDate,
    /// The earliest visit's part of the day.
    VisitPart,
    /// Speaks Spanish.
    Spanish,
    /// Minutes not a whole number from 1 to [`QUOTE_MINUTES_MAX`].
    Minutes,
}

impl FactProblem {
    /// The form element the error summary links to.
    #[must_use]
    pub const fn field(self) -> &'static str {
        match self {
            Self::TripFee => "trip_fee",
            Self::Parts => "parts",
            Self::Permit => "permit",
            Self::MayChange => "may_change",
            Self::VisitDate => "visit_date",
            Self::VisitPart => "visit_part",
            Self::Spanish => "spanish",
            Self::Minutes => "minutes",
        }
    }

    /// A11Y-030: what to do, as the summary and the field say it.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::TripFee => "Choose whether the trip fee counts toward the repair.",
            Self::Parts => "Choose how parts and materials are charged.",
            Self::Permit => "Choose whether a permit is included, not included or not needed.",
            Self::MayChange => "Choose whether the price may change after you see the job.",
            Self::VisitDate => "Enter the date of your earliest visit, like 2026-11-12.",
            Self::VisitPart => "Choose the part of the day for your earliest visit.",
            Self::Spanish => "Choose whether you speak Spanish with homeowners.",
            Self::Minutes => "Enter the minutes as a number from 1 to 600, or leave it blank.",
        }
    }
}

fn trip_fee(code: &str) -> Option<TripFee> {
    match code {
        "counts" => Some(TripFee::Counts),
        "does_not_count" => Some(TripFee::DoesNotCount),
        "none" => Some(TripFee::None),
        _ => None,
    }
}

fn parts(code: &str) -> Option<Parts> {
    match code {
        "included" => Some(Parts::Included),
        "extra" => Some(Parts::Extra),
        "on_site" => Some(Parts::OnSite),
        _ => None,
    }
}

fn permit(code: &str) -> Option<Permit> {
    match code {
        "included" => Some(Permit::Included),
        "not_included" => Some(Permit::NotIncluded),
        "not_needed" => Some(Permit::NotNeeded),
        _ => None,
    }
}

fn spanish(code: &str) -> Option<Spanish> {
    match code {
        "phone" => Some(Spanish::Phone),
        "on_site" => Some(Spanish::OnSite),
        "both" => Some(Spanish::Both),
        "no" => Some(Spanish::No),
        _ => None,
    }
}

fn yes_no(code: &str) -> Option<bool> {
    match code {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// OPS-047, PICK-040: the optional "minutes this quote took": `None` when left empty.
///
/// # Errors
/// [`FactProblem::Minutes`] for anything but a whole number from 1 to [`QUOTE_MINUTES_MAX`].
pub fn quote_minutes(raw: &str) -> Result<Option<i32>, FactProblem> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    raw.parse::<i32>()
        .ok()
        .filter(|m| (1..=QUOTE_MINUTES_MAX).contains(m))
        .map(Some)
        .ok_or(FactProblem::Minutes)
}

/// PICK-040: the quote facts and minutes from `form`; every fact is required and the earliest
/// visit needs a date and a part of the day.
///
/// # Errors
/// Every [`FactProblem`] found, in the form's order; the form keeps every value (A11Y-030).
pub fn parse_facts(form: &FactsForm) -> Result<(QuoteFacts, Option<i32>), Vec<FactProblem>> {
    let date = form.visit_date.trim().parse::<Date>().ok();
    let found = (
        trip_fee(&form.trip_fee),
        parts(&form.parts),
        permit(&form.permit),
        yes_no(&form.may_change),
        date,
        DayPart::from_code(&form.visit_part),
        spanish(&form.spanish),
        quote_minutes(&form.minutes),
    );
    match found {
        (Some(t), Some(p), Some(m), Some(c), Some(d), Some(v), Some(s), Ok(min)) => Ok((
            QuoteFacts {
                trip_fee: t,
                parts: p,
                permit: m,
                may_change: c,
                earliest_visit: (d, v),
                spanish: s,
            },
            min,
        )),
        (t, p, m, c, d, v, s, min) => {
            let missing = [
                (t.is_none(), FactProblem::TripFee),
                (p.is_none(), FactProblem::Parts),
                (m.is_none(), FactProblem::Permit),
                (c.is_none(), FactProblem::MayChange),
                (d.is_none(), FactProblem::VisitDate),
                (v.is_none(), FactProblem::VisitPart),
                (s.is_none(), FactProblem::Spanish),
                (min.is_err(), FactProblem::Minutes),
            ];
            Err(missing
                .into_iter()
                .filter(|(x, _)| *x)
                .map(|(_, p)| p)
                .collect())
        }
    }
}

/// PICK-040, A11Y-012 (WCAG 3.3.7): the form's starting values from the business's `last` facts
/// for the same job type, every fact but the earliest visit; empty for a first quote of a job
/// type (`None`). "Same as last time" posts these values as they stand.
#[must_use]
pub fn prefill(last: Option<&QuoteFacts>) -> FactsForm {
    let Some(f) = last else {
        return FactsForm::default();
    };
    let pick = |v: &str| v.to_owned();
    FactsForm {
        trip_fee: pick(trip_code(f.trip_fee)),
        parts: pick(match f.parts {
            Parts::Included => "included",
            Parts::Extra => "extra",
            Parts::OnSite => "on_site",
        }),
        permit: pick(match f.permit {
            Permit::Included => "included",
            Permit::NotIncluded => "not_included",
            Permit::NotNeeded => "not_needed",
        }),
        may_change: pick(if f.may_change { "yes" } else { "no" }),
        spanish: pick(match f.spanish {
            Spanish::Phone => "phone",
            Spanish::OnSite => "on_site",
            Spanish::Both => "both",
            Spanish::No => "no",
        }),
        ..FactsForm::default()
    }
}

// --- The quote form -----------------------------------------------------------------------------
// The server uses [`quote_form_page_with_answers`]. The shorter-named versions show the
// same form with fewer parts and are kept for tests. A price above the largest job the
// business said it takes is warned about first ([`largest_job_warning`]), and the send
// goes through only when the same amount is confirmed, so a raised price is warned about
// again.

/// What the quote form shows (PICK-006, PICK-039, PICK-040, CARD-019).
#[derive(Debug, Clone)]
pub struct QuoteFormFacts {
    /// The job number.
    pub job_number: String,
    /// How many businesses the card went to (CARD-019).
    pub sent: u32,
    /// How many quotes the job has now.
    pub quoted: u32,
    /// The fee lines from [`fee_lines`], shown before submit (PICK-039).
    pub fee_lines: Vec<String>,
    /// The fact values: [`prefill`] at first, the posted values after an error.
    pub values: FactsForm,
    /// Whether the values came from the last quote, so "Same as last time" is offered.
    pub same_as_last: bool,
    /// PICK-006: the price the AI read from a text quote, shown back to confirm.
    pub read_back: Option<String>,
    /// The fields with a problem after a failed submit.
    pub problems: Vec<FactProblem>,
}

impl QuoteFormFacts {
    /// Whether the failed submit found `problem`.
    #[must_use]
    pub fn has(&self, problem: &FactProblem) -> bool {
        self.problems.contains(problem)
    }

    /// A11Y-030: the summary's message for the form element `field`, shown by that field too.
    #[must_use]
    pub fn error_for(&self, field: &str) -> Option<&'static str> {
        self.problems
            .iter()
            .find(|p| p.field() == field)
            .map(|p| p.message())
    }

    /// The "Sent to <n> businesses. <q> quotes so far." line (CARD-019).
    #[must_use]
    pub fn status_line(&self) -> String {
        let plural = |n: u32, one: &str, many: &str| {
            if n == 1 {
                format!("{n} {one}")
            } else {
                format!("{n} {many}")
            }
        };
        format!(
            "Sent to {}. {} so far.",
            plural(self.sent, "business", "businesses"),
            plural(self.quoted, "quote", "quotes")
        )
    }
}

/// The quote form with nothing but its facts. Only tests call this and the three forms below; the
/// server uses [`quote_form_page_with_answers`] (PICK-006, PICK-039, PICK-040, BIZ-038).
///
/// # Errors
/// The template's render error.
pub fn quote_form_page(facts: &QuoteFormFacts, csrf: &str) -> Result<String, askama::Error> {
    quote_form_page_warned(facts, csrf, None)
}

/// BIZ-049: [`quote_form_page`] with the largest-job `warning` from
/// [`largest_job_warning`] above the button, focused, and the `over_largest` field holding the
/// warned amount in cents, so the next send of that same amount goes through.
///
/// # Errors
/// The template's render error.
pub fn quote_form_page_warned(
    facts: &QuoteFormFacts,
    csrf: &str,
    warning: Option<&LargestWarning>,
) -> Result<String, askama::Error> {
    quote_form_page_full(facts, csrf, warning, None)
}

/// PICK-048, BIZ-049: [`quote_form_page_warned`] with the auto-confirm box from
/// [`auto_confirm_box`] after the fee lines, when it is shown: unticked unless the quote's box is
/// ticked now, with its own authorization and the line saying a tick asks for a new code.
///
/// # Errors
/// The template's render error.
pub fn quote_form_page_full(
    facts: &QuoteFormFacts,
    csrf: &str,
    warning: Option<&LargestWarning>,
    auto_box: Option<&AutoConfirmBox>,
) -> Result<String, askama::Error> {
    render_form(facts, csrf, (warning, auto_box), None, (&[], None))
}

/// PICK-052, PICK-053, REC-010: [`quote_form_page_full`] with the price fields of the
/// job's one format beside its plain definition (no visit-fee field on a range job), a per-visit
/// price's required visit schedule with "Other: enter the monthly amount", and the notes box with
/// any reason it came back.
///
/// # Errors
/// The template's render error.
pub fn quote_form_page_priced(
    facts: &QuoteFormFacts,
    csrf: &str,
    (warning, auto_box): (Option<&LargestWarning>, Option<&AutoConfirmBox>),
    price: &PriceForm<'_>,
) -> Result<String, askama::Error> {
    render_form(facts, csrf, (warning, auto_box), Some(price), (&[], None))
}

/// CARD-023, PICK-022, PICK-039: render the priced quote form with contact-free bank answers and,
/// while no price gives a fee line, the [`fee_rule`].
///
/// # Errors
/// The template's render error.
pub fn quote_form_page_with_answers(
    facts: &QuoteFormFacts,
    csrf: &str,
    controls: (Option<&LargestWarning>, Option<&AutoConfirmBox>),
    price: &PriceForm<'_>,
    shown: (&[(String, String)], Option<&str>),
) -> Result<String, askama::Error> {
    render_form(facts, csrf, controls, Some(price), shown)
}

/// Renders the quote form, with the price fields when given.
fn render_form(
    facts: &QuoteFormFacts,
    csrf: &str,
    (warning, auto_box): (Option<&LargestWarning>, Option<&AutoConfirmBox>),
    price: Option<&PriceForm<'_>>,
    (form_answers, fee_rule): (&[(String, String)], Option<&str>),
) -> Result<String, askama::Error> {
    ActionsView {
        action: None,
        form: Some(facts),
        form_answers,
        fee_rule: fee_rule.filter(|_| facts.fee_lines.is_empty()),
        warning,
        auto_box,
        page: None,
        price,
        price_error: price.is_some_and(PriceForm::has_error),
        area: None,
        csrf,
    }
    .render()
}

/// PICK-053, PICK-052: what the quote form's price part shows: the job's format, the
/// posted price fields and notes, and any problem with them.
#[derive(Debug, Clone)]
pub struct PriceForm<'a> {
    /// The job type's format (`quotes::api::format_for`).
    pub format: Format,
    /// The posted price fields; empty at first render.
    pub fields: &'a PriceFields,
    /// The posted note, kept after a failed send.
    pub note: &'a str,
    /// The price field the last send found missing or unreadable.
    pub problem: Option<PriceProblem>,
    /// Why the note came back (`quotes::api::screen_note`).
    pub note_problem: Option<NoteProblem>,
}

impl PriceForm<'_> {
    /// The format's plain definition, as the quote card shows it.
    #[must_use]
    pub fn definition(&self) -> &'static str {
        format_definition(self.format)
    }

    /// The format's code, which picks the fields shown.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.format.code()
    }

    /// A11Y-030: the price message for the form element `field`.
    #[must_use]
    pub fn error_for(&self, field: &str) -> Option<&'static str> {
        self.problem
            .filter(|p| p.field() == field)
            .map(PriceProblem::message)
    }

    /// The reason the note came back, shown by the notes box and in the summary.
    #[must_use]
    pub fn note_error(&self) -> Option<String> {
        self.note_problem.map(NoteProblem::message)
    }

    /// Whether anything in the price part needs fixing.
    #[must_use]
    pub const fn has_error(&self) -> bool {
        self.problem.is_some() || self.note_problem.is_some()
    }

    /// The visit schedules offered for a per-visit price: code and label.
    #[must_use]
    pub fn schedules(&self) -> Vec<(&'static str, &'static str)> {
        VisitSchedule::ALL
            .into_iter()
            .map(|s| (s.code(), s.label()))
            .chain([(OTHER_SCHEDULE, OTHER_SCHEDULE_LABEL)])
            .collect()
    }
}

/// The label of the schedule choice that makes the price monthly.
pub const OTHER_SCHEDULE_LABEL: &str = "Other: enter the monthly amount";

/// PICK-051: where the business's own quote on the job stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnQuote {
    /// No quote yet.
    NotSent,
    /// Sent and still on the homeowner's page; it can be edited or withdrawn.
    Standing,
    /// Withdrawn; a new send is an edit that brings it back.
    Withdrawn,
    /// The job has had a pick, so it can't change.
    Closed,
}

/// The job page's quote controls, before and after the business has quoted (PICK-051).
#[derive(Debug, Clone, Copy)]
pub struct QuoteControls<'a> {
    /// Where the business's quote stands.
    pub state: OwnQuote,
    /// The path that opens the quote form (a new quote or an edit), by `POST`.
    pub edit_action: &'a str,
    /// The withdraw POST's path.
    pub withdraw_action: &'a str,
    /// Both forms' CSRF token.
    pub csrf: &'a str,
    /// The Confirm page's path while the business's own pick waits and this person may confirm it
    /// (BIZ-038).
    pub confirm: Option<&'a str>,
}

impl QuoteControls<'_> {
    /// True while the quote can be edited or withdrawn.
    #[must_use]
    pub fn standing(&self) -> bool {
        self.state == OwnQuote::Standing
    }

    /// True after the business withdrew it.
    #[must_use]
    pub fn withdrawn(&self) -> bool {
        self.state == OwnQuote::Withdrawn
    }

    /// True before any quote.
    #[must_use]
    pub fn not_sent(&self) -> bool {
        self.state == OwnQuote::NotSent
    }
}

/// BIZ-049: the most a quote asks, in cents, for the largest-job check: the firm price, the top of
/// a range, the highest tier, the visit fee, or the hourly rate times the most hours. A monthly
/// price and an hourly rate with no hours have no job size, so `None`.
#[must_use]
pub fn quote_top_cents(price: &Price) -> Option<u64> {
    match price {
        Price::Firm(c) | Price::VisitFee(c) => Some(*c),
        Price::Range { high, .. } => Some(*high),
        Price::Tiers(tiers) => tiers.iter().map(|(_, c)| *c).max(),
        Price::Hourly { rate, hours } => hours.map(|(_, most)| rate * u64::from(most)),
        Price::Monthly { .. } => None,
    }
}

/// BIZ-049: the largest-job warning: its words and the quote amount it warned about, in
/// cents, which the form posts back as `over_largest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LargestWarning {
    /// The warning line shown above the send button.
    pub text: String,
    /// The quote's top amount ([`quote_top_cents`]) the warning was shown for.
    pub cents: u64,
}

/// BIZ-049: the warning shown before a quote above the business's `largest` job is
/// sent; none for no limit, at or under it, or once the business confirmed this same amount
/// (`confirmed`, the posted `over_largest` cents). A confirmation of another amount (the price
/// changed after the warning) warns again.
#[must_use]
pub fn largest_job_warning(
    price: &Price,
    largest: LargestJob,
    confirmed: Option<u64>,
) -> Option<LargestWarning> {
    let top = quote_top_cents(price)?;
    (confirmed != Some(top) && largest.below(top)).then(|| LargestWarning {
        text: format!(
            "This quote is over {}, which you told us is the largest job you'd quote. You can send \
it anyway or change the price.",
            largest.line()
        ),
        cents: top,
    })
}

/// SEC-026, OPS-037, BIZ-038: the quote form's `GET`. It only reads the Quote link
/// `token` for `job` (opening never acts or uses it up, so a mail scanner's fetch changes no
/// quote and no expiry), then stamps the first opening of the notice `notice` the link came in
/// through `messaging::api::record_first_open` (once; a later opening changes nothing, and the
/// notice log calls it "may be a mail scanner"). No pixel or redirect is involved: this is the
/// app's own page request. A `notice` that is not the link's business's notice for `job` is
/// left unstamped, so a link can never mark another business's or another job's notice opened.
/// The caller renders [`quote_form_page`] on `Ok`.
///
/// # Errors
/// [`ActionLinkError::Ended`] for a link that would not work (nothing is stamped), or
/// [`ActionLinkError::Store`] when a read or the stamp fails.
pub async fn open_quote_form(
    db: &mut PgConnection,
    (job, token): (Uuid, &str),
    notice: Option<Uuid>,
    now: Timestamp,
) -> Result<(), ActionLinkError> {
    let business = action_link_business(db, (ActionKind::Quote, job), token, now).await?;
    let Some(id) = notice else {
        return Ok(());
    };
    let log = notice_log(db, business, job)
        .await
        .map_err(|_| PortalsError::Database)?;
    if log.iter().any(|entry| entry.id == id) {
        record_first_open(db, id, now)
            .await
            .map_err(|_| PortalsError::Database)?;
    }
    Ok(())
}

/// The plain-text part of an email with one action link: what it does and for which job, the full
/// link, then the "Open in browser" line. Only tests call this (A11Y-023, A11Y-024, BIZ-038,
/// SEC-025).
#[must_use]
pub fn action_email_text(kind: ActionKind, job_number: &str, link: &str) -> String {
    format!(
        "{}: {link}\n\n{OPEN_IN_BROWSER_LINE}\n",
        kind.link_text(job_number)
    )
}

/// The charge a question is about (BIZ-032, FEE-031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChargeAsked {
    /// The business asking.
    pub business: Uuid,
    /// The charge.
    pub charge: Uuid,
    /// The charge's job.
    pub job: Uuid,
}

/// Queues a help request about a charge, with the business, charge and job IDs only, in the
/// caller's transaction. The business's own words are not stored anywhere, so the owner sees which
/// charge it is about but not the question (BIZ-032, OPS-036).
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn ask_about_charge(
    db: &mut PgConnection,
    asked: ChargeAsked,
    now: Timestamp,
) -> Result<(), PortalsError> {
    let payload = json!({
        "business": asked.business,
        "charge": asked.charge,
        "job": asked.job,
    });
    enqueue(db, &NewTask::new(HELP_REQUEST_KIND, payload, now))
        .await
        .map(|_| ())
        .map_err(|_| PortalsError::Database)
}

/// BIZ-032, FEE-031: the answer a charge question gets at once: the job number, amount,
/// tier, the "Why was I charged?" link and [`charge_reply_line`].
#[must_use]
pub fn charge_answer(job_number: &str, tier: Tier, why_link: &str) -> String {
    let size = match tier {
        Tier::Small => "small job",
        Tier::Medium => "medium job",
        Tier::Large => "large job",
    };
    format!(
        "Your latest charge: {} for job {job_number}, the introduction fee for a {size}. Why was I charged? {why_link} {}",
        whole(tier.cents()),
        charge_reply_line()
    )
}

/// Not connected yet: the job page never calls this (see `docs/status.md`). The first time an owner
/// or "Confirm and billing" person opens a real job card, gives the "Send a sample pick" page for
/// `app` and records the offer. The page is rendered first, so a failed render records nothing.
/// Every other time, `None` (BIZ-042, TD-BIZ-28).
///
/// # Errors
/// [`PortalsError::Database`] when the offer cannot be recorded or the page fails to render.
pub async fn sample_pick_on_open(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    app: MailApp,
    (csrf, now): (&str, Timestamp),
) -> Result<Option<String>, PortalsError> {
    let by = Acting {
        business: principal.business,
        member: principal.member,
    };
    let page = sample_pick_page(app, false, csrf).map_err(|_| PortalsError::Database)?;
    let offered = offer_sample_pick(db, by, now)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(offered.then_some(page))
}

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
    fn error_for(&self, field: &str) -> Option<&'static str> {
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
