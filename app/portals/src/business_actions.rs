//! The pages a business acts on: the email link pages, the job page and the quote form.
//!
//! They hold the checks and the words; `server` reads the data and serves the routes. The fee lines
//! come from `payments::api`, so this file never works out a fee.
//! Never break: each page works without JavaScript and says what its one button will do before it
//! is pressed, and a deadline is an end time, never a countdown.
//! The auto-confirm box is not connected yet (see `docs/status.md`).
//! Requirements: BIZ-010, BIZ-028, BIZ-032, BIZ-034, BIZ-038, BIZ-042, BIZ-049, BIZ-058, PICK-006,
//! PICK-039, PICK-040, PICK-047, PICK-048, PICK-050, PICK-051, PICK-052, PICK-053, PICK-056,
//! PICK-057, FEE-043, A11Y-023, A11Y-024, A11Y-030, SEC-026, SEC-034, SEC-038, OPS-036, OPS-037,
//! OPS-047, CARD-020, CARD-023, CARD-024, INT-044, INT-046, REC-010, WORD-002.

use askama::Template;
use jiff::Timestamp;
use jiff::civil::Date;
use laftly_businesses::api::{
    LargestJob, ServiceArea, ServiceAreaProblem, business_statement, offer_sample_pick,
    save_service_area,
};
use laftly_core::api::{Cents, NewTask, brand, dollars, enqueue};
use laftly_intake::api::paused_by_homeowner;
use laftly_messaging::api::{notice_log, record_first_open};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    BusinessId, Fee, FeeError, FeeQuote, JobFeeFacts, PeriodJob, Tier, fee_for, period_fee_for,
    saved_card_of,
};
use laftly_picks::api::{Backup, cant_take, cant_take_job};
use laftly_quotes::api::{
    AUTO_CONFIRM_VERSION, AutoConfirmError as QuotesAutoError, AutoConfirmTick, DayPart, Format,
    JobPage, NoteProblem, OTHER_SCHEDULE, Parts, Permit, Price, PriceFields, PriceProblem,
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
    scheduled_fee_lines(price, job, None)
}

/// PICK-039, REC-010. Preview with the same visit schedule the pick will use.
///
/// # Errors
/// [`FeeError`] for missing or unpriceable input.
pub fn scheduled_fee_lines(
    price: &Price,
    job: PeriodJob,
    schedule: Option<VisitSchedule>,
) -> Result<Vec<String>, FeeError> {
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
            let period =
                laftly_picks::api::fee_period(*period, schedule).ok_or(FeeError::NeedsPeriod)?;
            let fee = period_fee_for(quote, Some(period), job)?;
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

mod quotes;
pub use quotes::{
    FactProblem, LargestWarning, OTHER_SCHEDULE_LABEL, OwnQuote, PriceForm, QuoteControls,
    QuoteFormFacts, action_email_text, largest_job_warning, open_quote_form, parse_facts, prefill,
    quote_form_page, quote_form_page_full, quote_form_page_priced, quote_form_page_warned,
    quote_form_page_with_answers, quote_minutes, quote_top_cents,
};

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

/// Standalone version of the first offer. On a real job card the server uses the same claim
/// to show an inline link. This version gives the "Send a sample pick" page for
/// `app` and records the offer. The page is rendered first, so a failed render records nothing.
/// Every other time, `None` (BIZ-042, TD-BIZ-28).
/// # Errors
/// [`PortalsError::Database`] when the offer cannot be recorded or the page fails to render.
pub async fn sample_pick_on_open(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    app: MailApp,
    (csrf, now): (&str, Timestamp),
) -> Result<Option<String>, PortalsError> {
    let by = principal.acting();
    let page = sample_pick_page(app, false, csrf).map_err(|_| PortalsError::Database)?;
    let offered = offer_sample_pick(db, by, now)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(offered.then_some(page))
}

mod settings;
pub use settings::{
    AUTO_CONFIRM_ROUTE, AreaChangeError, AreaSettings, AutoConfirmBox, AutoConfirmBoxError,
    SERVICE_AREA_SETTINGS_ROUTE, auto_confirm_box, change_service_area, service_area_settings_page,
    set_auto_confirm,
};
