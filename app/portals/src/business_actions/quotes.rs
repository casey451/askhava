//! Validates quote terms and prepares the quote form.
//! Requirements: BIZ-038, BIZ-042, BIZ-049, CARD-019, CARD-023, LIC-025, OPS-037, OPS-047, PICK-006, PICK-022, PICK-039, PICK-040, PICK-048, PICK-051, PICK-052, PICK-053, REC-010, SEC-025, SEC-026.

use super::*;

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

pub(super) fn trip_fee(code: &str) -> Option<TripFee> {
    match code {
        "counts" => Some(TripFee::Counts),
        "does_not_count" => Some(TripFee::DoesNotCount),
        "none" => Some(TripFee::None),
        _ => None,
    }
}

pub(super) fn parts(code: &str) -> Option<Parts> {
    match code {
        "included" => Some(Parts::Included),
        "extra" => Some(Parts::Extra),
        "on_site" => Some(Parts::OnSite),
        _ => None,
    }
}

pub(super) fn permit(code: &str) -> Option<Permit> {
    match code {
        "included" => Some(Permit::Included),
        "not_included" => Some(Permit::NotIncluded),
        "not_needed" => Some(Permit::NotNeeded),
        _ => None,
    }
}

pub(super) fn spanish(code: &str) -> Option<Spanish> {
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
impl ActionsView<'_> {
    pub(super) fn needs_price(&self) -> bool {
        self.fee_rule.is_some_and(|rule| rule != FEE_FREE_LINE)
            && self
                .price
                .is_some_and(|p| p.format != Format::DiagnosticVisit)
    }
}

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
    /// LIC-025: absent for regular cards, otherwise the business's own checkbox value.
    pub certification: Option<bool>,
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
    /// The Confirm path while this person may confirm a waiting pick (BIZ-038).
    pub confirm: Option<&'a str>,
    /// Offer a sample pick on the first real card (BIZ-042).
    pub sample: bool,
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
