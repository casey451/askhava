//! The public face of `laftly-quotes`: everything other crates may call (D-481).
//!
//! Matching (T044): [`send_cards`] chooses every business that receives a job's card and records
//! one `quotes.job_card` row each, with no cap (CARD-001 to CARD-003); [`card_holders`] reads them
//! back; [`rules::card_for`] and [`rules::recipients`] are the pure decision (LIC-035, LIC-043).
//! T184: [`send_job_cards`] (owner pauses and "jobs nobody else covers", CARD-004, CARD-016),
//! [`send_late_cards`] (CARD-018) and [`coverage`] (INT-017, INT-032).
//! T249: their `_in_reach` twins take a [`Reach`] (radius matching, CARD-024, D-1519).
//! T045: [`build_card`] makes the anonymous [`JobCard`] (CARD-005 to CARD-009, PRIV-006) and
//! [`final_gate`] is the CARD-008 gate it runs last.
//! T185: the gate also removes `catalog`'s carrier-restricted phrases (CARD-010), and
//! [`JobCard::text_for`] adds the Spanish, fee-free and "Sent to <N> businesses." lines from
//! [`CardLines`] (CARD-012, CARD-019, FEE-045).
//! T150: [`queue_emergency_card`] sends the EMERGENCY card by email, at night at once only to
//! people with "Emergency emails at any hour" on, the rest at 8 a.m. ([`split`], CARD-021).
//! T046: [`parse_quote`] checks a [`QuoteForm`] into a [`Quote`] or a [`Bounce`] (PICK-002,
//! PICK-007, FEE-043, FEE-044); [`submit_quote`] stores it inside the business's own 24 hours
//! ([`window_open`], PICK-001); [`confirm_quote`] is the read-back's confirm (PICK-006);
//! T247: a quote confirmed at once by [`submit_quote`], or by [`confirm_quote`] or
//! [`confirm_quote_at`], moves an Open or No quotes yet job to Quotes ready (JOB-009, D-1517);
//! [`shown_quotes`] lists the confirmed ones the homeowner's page may show; [`run_windows_end`]
//! is the [`WINDOWS_KIND`] handler that calls `jobs::api::all_windows_ended` (TXT-042, JOB-025);
//! [`mark_unavailable`] is `picks`' mark on a failed pick's quote (JOB-025, PICK-051).
//! T186: [`quote_card`] reads a shown quote's [`QuoteCard`], whose [`QuoteCard::lines`] are the
//! same for homeowner and business (PICK-005, PICK-040, PICK-041, PICK-044); [`check_summary`]
//! and [`switch_on`] keep AI summaries off unless allowed and claim-free (PICK-003, PICK-004).
//! T047: [`first_quote_text`], [`notice`] (the 3-hour gap), [`list_texts`], [`cards_out_text`] and
//! [`arizona_time`] build the homeowner's quote texts; `intake` sends them (TXT-016, TXT-017,
//! TXT-031 to TXT-033, WORD-011).
//! T052: [`page_quotes`] lists a job's shown quotes in arrival order, unavailable ones included,
//! for the homeowner's quote page (PICK-008, D-1233).
//! T070: [`quoted_prices`] reads each quote's price for `picks`' PICK-026 loss text (PICK-038).
//! T213: [`job_page`] reads a job's business [`JobPage`] from [`PageParts`] (CARD-019, CARD-023,
//! D-434); [`check`] and [`scan`] hold the homeowner update texts in [`UPDATE_TEXTS`] to TXT-040's
//! [`SHORT`] and [`LIMIT`] words a sentence, her page link and no quote details.
//! T091: [`card_photo`] makes a [`CardPhoto`] from a cleaned photo only after the homeowner's
//! [`HomeownerAnswer::Confirmed`] and, when [`PhotoAiGate`] allows AI after zero retention, both
//! [`ScreenCheck`]s through a [`PhotoScreener`] (AI-016, CARD-013, CARD-014).
//! T193: [`open_card_jobs`] lists a business's carded jobs still waiting for quotes (BIZ-031).
//! T148: [`record_quote_minutes`] stores the optional "minutes this quote took" (PICK-040, OPS-047).
//! T209: [`tick_auto_confirm`], [`untick_auto_confirm`] and [`auto_confirm_of`] store and read the
//! quote's "Auto-confirm and pay if picked" tick, worded by [`auto_confirm_authorization`];
//! [`stripe_answer_filed`] reads the owner's filed Stripe answer (PICK-048, PICK-056, D-401).
//! T164: [`format_for`] names a job type's quote format and [`parse_price`] reads the form's
//! [`PriceFields`] for it, a per-visit price with its [`VisitSchedule`] (PICK-053, REC-010);
//! [`check_note`] and [`screen_note`] send a note back with its reason (PICK-052);
//! [`save_quote`] and [`withdraw_quote`] store a quote, an edit or a withdrawal under the job's
//! row lock, never after a pick (PICK-051, D-2912); [`format_definition`] is the plain definition.
//! T384: [`page_quotes`] keeps a withdrawn quote in its place, never pickable and without its
//! words, with each edit's time; [`list_texts`] numbers its lines by quote-page number with a
//! withdrawn line in place; [`shown_card`] adds "Updated <time>" ([`updated_line`]) (PICK-051).
//! T228: [`withdraw_for_leaving`] withdraws a leaving business's open quotes (BIZ-051, PICK-051).
//! T388: [`accepted_quote`] reads the quote a homeowner accepted as an [`AcceptedQuote`] (its page
//! number, type, amount, earliest visit and the business's own words) for her accepted-quote email
//! and quote page (PICK-042, D-3075).
//! T411: [`keep_description`] and [`description`] store and read a job's scrubbed words;
//! [`keep_card`], [`stored_card`], [`unsent_cards`], [`mark_card_sent`] and [`sent_card`] the card
//! shown, approved and sent under its [`card_digest`] (CARD-007, CARD-023, INT-041);
//! [`run_text_purge`] (the PRIV-008 text stage) and [`forget_requests`] ("Delete my data",
//! PRIV-011) delete them (D-3189).
//! T406: [`submit_quote_with_facts`] stores a quote and its PICK-040 facts in one transaction;
//! [`stored_facts`] reads them back with the earliest visit for the card and [`last_facts`] gives
//! the business's last answers on a job type for the form's pre-fill (PICK-040, PICK-051).
//! T251: [`card_pool`] builds a job's [`CardPool`] (its `CardJob`, the businesses that may get the
//! card now after the capability skips, the owner pauses) for `intake`'s card sender (CARD-001).

use sqlx::types::Uuid;

pub use crate::auto_confirm_box::{
    AUTO_CONFIRM_VERSION, AutoConfirmError, AutoConfirmTick, StripeAnswer, Untick,
    auto_confirm_authorization, auto_confirm_of, file_stripe_answer, latest_stripe_answer,
    stripe_answer_filed, tick_auto_confirm, untick_auto_confirm,
};
pub use crate::business_left::{LeavingQuotes, withdraw_for_leaving};
pub use crate::business_numbers::{QuoteNumbers, median_tenths, quote_numbers};
pub use crate::capability_match::{
    CapabilitySkip, JobFit, band_floor_cents, capability_skip, capable_pool,
};
pub use crate::card_notices::{
    CardNotice, QUOTE_HOURS, card_payload, job_page_prefix, queue_card_notice, sent_count,
};
pub use crate::card_pool::{CardPool, card_pool, card_pool_at, pair_coverage, pair_pool_at};
pub use crate::carded_job::{QuoteStanding, carded_job, carded_job_id, quote_standing};
pub use crate::cards::{CardParts, DEFAULT_MIN_WORDS, Danger, JobCard, Place, Timing, build_card};
pub use crate::count_update::COUNT_UPDATE_KIND;
pub use crate::edit_withdraw::{Saved, Withdrawal, save_quote, withdraw_quote};
pub use crate::emergency_card_notice::{
    CardTiming, EMERGENCY_FIRST_LINE, emergency_card_subject, queue_emergency_card, split,
};
pub use crate::flag_inputs::{MonthQuotes, month_quotes};
pub use crate::formats::{
    OTHER_SCHEDULE, PACKAGE_NAME_LIMIT, PackagePart, PriceFields, PriceProblem, RangeEnd,
    VisitSchedule, format_for, parse_price, visit_schedule_of,
};
pub use crate::gate::final_gate;
pub use crate::handlers::{WINDOWS_KIND, WindowsCheck, run_windows_end, windows_ended};
pub use crate::health_figures::{CardFigures, SpotCard, card_figures, spot_check_cards};
pub use crate::home_numbers::{HomeNumbers, home_numbers, median_wait};
pub use crate::intake::{
    Bounce, DayPart, Format, Period, Price, QUOTE_WINDOW, Quote, QuoteForm, QuoteRules, Submitted,
    confirm_quote, confirm_quote_at, mark_unavailable, parse_quote, shown_quotes, submit_quote,
    window_open,
};
pub use crate::intake_report::{IntakeReportIds, MoreInfoQuote, intake_report_ids};
pub use crate::job_page::{JobPage, PageParts, job_page, job_trade};
pub use crate::job_text::{
    CardFacts, JobDescription, KeptCard, MAX_DESCRIPTION_TEXTS, StoredCard, card_digest,
    description, forget_requests, keep_card, keep_description, mark_card_sent, purge_job_text,
    run_text_purge, sent_card, stored_card, unsent_cards, whole_descriptions,
};
pub use crate::late_cards::{late_cards, run_became_eligible};
pub use crate::models::shown_numbers;
pub use crate::models::{
    BusinessReach, CardBusiness, CardDecision, CardJob, CardLines, Coverage, OfferTown,
    OwnerPauses, Pool, Pooled, QuotesError, Reach, Recipient, Skip, within_radius,
};
pub use crate::month_cards::{last_month, last_month_cards};
pub use crate::notes::{
    NOTE_LIMIT, NoteFlag, NoteProblem, NoteScreener, OFF_PLATFORM, check_note, screen_note,
};
pub use crate::notify::{
    CardsOut, Counts, LIST_PAGE, Listed, Notice, QuotesIn, Reader, SLOW_AT_MOST, Sent, UPDATE_GAP,
    arizona_time, cards_out_text, first_quote_text, list_texts, list_texts_from, notice,
    notice_for, update_text, updated_line, which_job_text,
};
pub use crate::notify::{help_quote_summary, list_lines};
pub use crate::open_cards::{OpenCardFacts, card_businesses, open_cards};
pub use crate::photos::{
    CardPhoto, CardPhotoOutcome, HomeownerAnswer, LeftOff, PhotoAiGate, PhotoScreener, ScreenCheck,
    ScreenFailed, ScreenVerdict, card_photo,
};
pub use crate::quote_card::{
    CardSource, POLICY_SUMMARY_SENTENCE, Parts, Permit, QuoteCard, QuoteFacts, ShownCard, Spanish,
    Summary, SummarySetting, SwitchRefused, TripFee, check_summary, format_definition, quote_card,
    review_lines, shown_card, shown_cards, switch_on,
};
pub use crate::quote_facts::{
    last_facts, stored_facts, stored_facts_of, submit_quote_with_facts, trip_code,
};
pub use crate::quote_rules::quote_rules;
pub use crate::scorecard_inputs::{
    NOTE_RETURNED_ACTION, RequestQuotes, TradeJobs, active_businesses, diagnostic_quotes,
    jobs_by_trade, jobs_carded_in, median_quote_minutes, notes_returned, quotes_per_business,
    record_note_returned, request_quotes, requests_with_quotes,
};
pub use crate::service::{
    MIN_ACTIVE_BUSINESSES, card_holders, coverage, coverage_in_reach, request_coverage, send_cards,
    send_job_cards, send_job_cards_in_reach, send_late_cards, send_late_cards_in_reach,
};
pub use crate::update_texts::{
    LIMIT, NOT_UPDATE_TEXTS, Problem, SHORT, Shape, UPDATE_TEXTS, check, scan,
};
pub use crate::withdrawn_quotes::{HeldQuote, WithdrawnQuote, held_quotes, withdrawn_quotes};

/// One shown quote as the homeowner's quote page lists it (PICK-008, D-1233). No homeowner or
/// business contact detail: the wording passed the PICK-007 bounce before it was stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageQuote {
    /// The business that quoted.
    pub business: Uuid,
    /// When the quote first arrived; an edit keeps it, so its place never moves (PICK-051).
    pub received_at: jiff::Timestamp,
    /// It can't be picked: `picks` marked it after a failed pick (JOB-025, D-084), or the business
    /// withdrew it (PICK-051); either way it keeps its place and number.
    pub unavailable: bool,
    /// The business's own words (PICK-003); empty for a withdrawn quote, whose words are never read.
    pub original: String,
    /// The business withdrew it: "Withdrawn by the business" in its place (PICK-051).
    pub withdrawn: bool,
    /// When the business last edited it ("Updated <time>"); none if never edited or withdrawn
    /// (PICK-051).
    pub updated_at: Option<jiff::Timestamp>,
}

impl PageQuote {
    /// PICK-051: "Updated Nov 3, 9:15 a.m. Arizona time" for an edited quote, else none.
    #[must_use]
    pub fn updated_line(&self) -> Option<String> {
        self.updated_at
            .map(|at| crate::notify::updated_line(at, false))
    }

    /// The edit time for the page's `data-updated` attribute, empty when never edited, so the live
    /// page swaps a card whose quote was edited (PICK-051).
    #[must_use]
    pub fn updated_stamp(&self) -> String {
        self.updated_at.map(|at| at.to_string()).unwrap_or_default()
    }
}

/// PICK-008, PICK-051, D-084: `job`'s confirmed quotes in arrival order (time received, then
/// business ID). Unavailable and withdrawn ones keep their place, so no number moves; a withdrawn
/// one is always `unavailable`, and its wording is never selected (`original` is empty).
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn page_quotes(
    db: &mut sqlx::PgConnection,
    job: Uuid,
) -> Result<Vec<PageQuote>, QuotesError> {
    let rows = sqlx::query!(
        "SELECT business_id, received_at, withdrawn_at IS NOT NULL AS \"withdrawn!\", \
         (unavailable_at IS NOT NULL OR withdrawn_at IS NOT NULL) AS \"unavailable!\", \
         CASE WHEN withdrawn_at IS NULL THEN original ELSE '' END AS \"original!\", \
         CASE WHEN withdrawn_at IS NULL THEN edited_at END AS edited \
         FROM quotes.quote WHERE job_id = $1 AND confirmed ORDER BY received_at, business_id",
        job
    )
    .fetch_all(db)
    .await
    .map_err(|_| QuotesError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| PageQuote {
            business: r.business_id,
            received_at: r.received_at.to_jiff(),
            unavailable: r.unavailable,
            original: r.original,
            withdrawn: r.withdrawn,
            updated_at: r.edited.map(jiff_sqlx::Timestamp::to_jiff),
        })
        .collect())
}

/// One stored quote's price columns, as [`quoted_prices`] reads them.
struct StoredPrice {
    business_id: Uuid,
    format: String,
    amount_cents: Option<i64>,
    low_cents: Option<i64>,
    high_cents: Option<i64>,
    tier_names: Option<Vec<String>>,
    tier_cents: Option<Vec<i64>>,
    period: Option<String>,
    setup_cents: Option<i64>,
    hourly_rate_cents: Option<i64>,
    hours_low: Option<i32>,
    hours_high: Option<i32>,
    confirm_on_site: bool,
    withdrawn: bool,
}

/// One business's confirmed quote on a job, as [`quoted_prices`] returns it (T070, D-1572, D-1576).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotedPrice {
    /// The business that quoted.
    pub business: Uuid,
    /// Its price as entered; none for a row whose stored price does not read back.
    pub price: Option<Price>,
    /// Whether the business withdrew the quote (PICK-051).
    pub withdrawn: bool,
}

fn cents(v: Option<i64>) -> Option<u64> {
    v.and_then(|v| u64::try_from(v).ok())
}

impl StoredPrice {
    /// The price as the business entered it (PICK-002), or none for a row that does not read back.
    fn price(self) -> Option<Price> {
        let hours = |v: Option<i32>| v.and_then(|v| u32::try_from(v).ok());
        if let Some(rate) = cents(self.hourly_rate_cents) {
            let hours = hours(self.hours_low).zip(hours(self.hours_high));
            return Some(Price::Hourly { rate, hours });
        }
        let periods = [
            Period::Visit,
            Period::Week,
            Period::Month,
            Period::Quarter,
            Period::Year,
        ];
        Some(match Format::from_code(&self.format)? {
            Format::Firm => Price::Firm(cents(self.amount_cents)?),
            Format::DiagnosticVisit => Price::VisitFee(cents(self.amount_cents)?),
            Format::Range => Price::Range {
                low: cents(self.low_cents)?,
                high: cents(self.high_cents)?,
                on_site: self.confirm_on_site,
            },
            Format::Monthly => Price::Monthly {
                cents: cents(self.amount_cents)?,
                period: periods
                    .into_iter()
                    .find(|p| Some(p.code()) == self.period.as_deref())?,
                setup: cents(self.setup_cents),
            },
            Format::Tiers => {
                let prices = self.tier_cents?.into_iter().map(|v| cents(Some(v)));
                let tiers = self.tier_names?.into_iter().zip(prices);
                Price::Tiers(tiers.map(|(n, v)| Some((n, v?))).collect::<Option<_>>()?)
            }
        })
    }
}

/// PICK-026, PICK-038 (T070, D-1572, D-1576): every business with a confirmed quote on `job`,
/// withdrawn and unavailable ones included, with its price as entered (none when the stored price
/// does not read back) and whether it was withdrawn, in arrival order; no amount ever reaches
/// `picks`' loss text.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn quoted_prices(
    db: &mut sqlx::PgConnection,
    job: Uuid,
) -> Result<Vec<QuotedPrice>, QuotesError> {
    let rows = sqlx::query_as!(
        StoredPrice,
        r#"SELECT business_id, format, amount_cents, low_cents, high_cents, tier_names, tier_cents,
         period, setup_cents, hourly_rate_cents, hours_low, hours_high, confirm_on_site,
         withdrawn_at IS NOT NULL AS "withdrawn!"
         FROM quotes.quote WHERE job_id = $1 AND confirmed
         ORDER BY received_at, business_id"#,
        job
    )
    .fetch_all(db)
    .await
    .map_err(|_| QuotesError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| QuotedPrice {
            business: r.business_id,
            withdrawn: r.withdrawn,
            price: r.price(),
        })
        .collect())
}

/// PICK-040, OPS-047, D-492 (T148): stores the optional "minutes this quote took" on `business`'s
/// quote for `job`, for the pilot scorecard only (never on a quote card); `false` when there is
/// no such quote. Call it in the submitting transaction.
///
/// # Errors
///
/// [`QuotesError::Database`], also for minutes outside 1 to 600 (the column's check).
pub async fn record_quote_minutes(
    db: &mut sqlx::PgConnection,
    (job, business): (Uuid, Uuid),
    minutes: i32,
) -> Result<bool, QuotesError> {
    let done = sqlx::query!(
        "UPDATE quotes.quote SET quote_minutes = $3 WHERE job_id = $1 AND business_id = $2",
        job,
        business,
        minutes
    )
    .execute(db)
    .await
    .map_err(|_| QuotesError::Database)?;
    Ok(done.rows_affected() == 1)
}

/// BIZ-031, CARD-018, D-462 (T193): jobs whose cards `business` can still quote
/// (Open or No quotes yet), oldest card first, for the sign-up done screen.
///
/// Read card IDs once in a stable order, breaking ties by job ID.
/// Fetch each batch of statuses on the same connection. This bounds the
/// additional memory and avoids rescanning card history for every page.
/// Compact eligible jobs in place and release unused capacity.
///
/// # Errors
///
/// [`QuotesError::Database`], or [`QuotesError::Job`] when a job cannot be read.
pub async fn open_card_jobs(
    db: &mut sqlx::PgConnection,
    business: Uuid,
) -> Result<Vec<Uuid>, QuotesError> {
    let mut jobs = sqlx::query_scalar!(
        "SELECT job_id FROM quotes.job_card WHERE business_id = $1 ORDER BY sent_at, job_id",
        business
    )
    .fetch_all(&mut *db)
    .await
    .map_err(|_| QuotesError::Database)?;
    let kept = retain_quotable(db, &mut jobs).await?;
    jobs.truncate(kept);
    jobs.shrink_to_fit();
    Ok(jobs)
}

/// JOB-015 (T278, D-1842): the start of `business`'s quote's earliest visit date on `job`, in
/// Arizona time, for the day-3 check-in, which counts from the later of the release and this
/// date; `None` when the quote gave no date or there is no such quote.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn earliest_visit(
    db: &mut sqlx::PgConnection,
    (job, business): (Uuid, Uuid),
) -> Result<Option<jiff::Timestamp>, QuotesError> {
    let visit = sqlx::query_scalar!(
        "SELECT earliest_visit::text FROM quotes.quote WHERE job_id = $1 AND business_id = $2",
        job,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(|_| QuotesError::Database)?
    .flatten();
    let day = visit.and_then(|d| d.parse::<jiff::civil::Date>().ok());
    Ok(day.and_then(|d| d.in_tz("America/Phoenix").ok().map(|z| z.timestamp())))
}

/// PICK-042, D-3075: the quote a homeowner accepted, as her email and quote page show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedQuote {
    /// Its stable page number, assigned on first confirmation (PICK-008).
    pub number: usize,
    /// The price exactly as the business stored it (PICK-002, WORD-011).
    pub price: Price,
    /// The earliest visit day the business gave, if any.
    pub earliest_visit: Option<jiff::civil::Date>,
    /// The business's own words (PICK-003).
    pub original: String,
}

/// "$40", "$1,250", "$40.50": the stored cents, nothing rounded (WORD-011).
fn dollars(cents: u64) -> String {
    let digits = (cents / 100).to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    match cents % 100 {
        0 => format!("${out}"),
        rest => format!("${out}.{rest:02}"),
    }
}

/// An hourly rate with the hours the business estimated, if any, as `notify` writes it (FEE-043).
fn hourly(rate: u64, hours: Option<(u32, u32)>, es: bool) -> String {
    let pick = |en: &'static str, sp: &'static str| if es { sp } else { en };
    let base = format!("{} {}", dollars(rate), pick("per hour", "por hora"));
    let (about, to, unit) = (
        pick("about", "unas"),
        pick("to", "a"),
        pick("hours", "horas"),
    );
    match hours {
        None => base,
        Some((lo, hi)) if lo == hi => format!("{base}, {about} {lo} {unit}"),
        Some((lo, hi)) => format!("{base}, {about} {lo} {to} {hi} {unit}"),
    }
}

impl AcceptedQuote {
    /// PICK-042, PICK-053: the quote's type in English or Spanish (`es`), the card definitions'
    /// names.
    #[must_use]
    pub fn kind(&self, es: bool) -> &'static str {
        let (en, sp) = match self.price {
            Price::Firm(_) => ("Firm price", "Precio fijo"),
            Price::Range { .. } => ("Price range", "Rango de precio"),
            Price::Monthly { .. } => ("Recurring price", "Servicio regular"),
            Price::Tiers(_) => ("Packages", "Paquetes"),
            Price::VisitFee(_) => ("Visit fee", "Cargo por revisión"),
            Price::Hourly { .. } => ("Hourly rate", "Tarifa por hora"),
        };
        if es { sp } else { en }
    }

    /// PICK-042, WORD-011, D-358: the amount as stored, the LIST text's words (`notify::amount`;
    /// change both together), nothing converted, rounded or added.
    #[must_use]
    pub fn amount(&self, es: bool) -> String {
        let pick = |en: &'static str, sp: &'static str| if es { sp } else { en };
        match &self.price {
            Price::Firm(c) => dollars(*c),
            Price::Range { low, high, on_site } => {
                let base = format!("{}{}{}", dollars(*low), pick(" to ", " a "), dollars(*high));
                let site = pick(
                    "Range to be confirmed on site",
                    "rango por confirmar en el sitio",
                );
                if *on_site {
                    format!("{base}, {site}")
                } else {
                    base
                }
            }
            Price::Monthly {
                cents,
                period,
                setup,
            } => {
                let per = [
                    ("per visit", "por visita"),
                    ("per week", "por semana"),
                    ("per month", "por mes"),
                    ("per quarter", "por trimestre"),
                    ("per year", "por año"),
                ][*period as usize];
                let base = format!("{} {}", dollars(*cents), pick(per.0, per.1));
                let once = pick("plus {} one-time setup", "más {} de instalación única");
                setup.map_or(base.clone(), |s| {
                    format!("{base}, {}", once.replace("{}", &dollars(s)))
                })
            }
            Price::Tiers(t) => {
                let tiers: Vec<String> = t
                    .iter()
                    .map(|(n, c)| format!("{n} {}", dollars(*c)))
                    .collect();
                tiers.join("; ")
            }
            Price::VisitFee(c) => format!("{} {}", dollars(*c), pick("visit fee", "por la visita")),
            Price::Hourly { rate, hours } => hourly(*rate, *hours, es),
        }
    }

    /// PICK-040: the earliest visit day, "Nov 9" ("9 nov" in Spanish), if the business gave one.
    #[must_use]
    pub fn visit(&self, es: bool) -> Option<String> {
        const EN: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const ES: [&str; 12] = [
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
        ];
        let date = self.earliest_visit?;
        let i = usize::try_from(date.month() - 1)
            .unwrap_or_default()
            .min(11);
        Some(if es {
            format!("{} {}", date.day(), ES[i])
        } else {
            format!("{} {}", EN[i], date.day())
        })
    }
}

/// PICK-042, PICK-008, D-3075, D-2632: the confirmed, unwithdrawn quote
/// for this job and business. Read the number, price and words together so
/// a later confirmation or edit cannot change the meaning of the selection.
/// Return none if the quote, its shown number or a readable price is missing.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn accepted_quote(
    db: &mut sqlx::PgConnection,
    (job, business): (Uuid, Uuid),
) -> Result<Option<AcceptedQuote>, QuotesError> {
    let row = sqlx::query!(
        r#"SELECT shown_number AS "number!", original, earliest_visit::text AS "visit?",
                  format, amount_cents, low_cents, high_cents, tier_names, tier_cents,
                  period, setup_cents, hourly_rate_cents, hours_low, hours_high, confirm_on_site
           FROM quotes.quote
           WHERE job_id = $1 AND business_id = $2 AND confirmed
             AND withdrawn_at IS NULL AND shown_number IS NOT NULL"#,
        job,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(|_| QuotesError::Database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let stored = StoredPrice {
        business_id: business,
        format: row.format,
        amount_cents: row.amount_cents,
        low_cents: row.low_cents,
        high_cents: row.high_cents,
        tier_names: row.tier_names,
        tier_cents: row.tier_cents,
        period: row.period,
        setup_cents: row.setup_cents,
        hourly_rate_cents: row.hourly_rate_cents,
        hours_low: row.hours_low,
        hours_high: row.hours_high,
        confirm_on_site: row.confirm_on_site,
        withdrawn: false,
    };
    let number = usize::try_from(row.number).map_err(|_| QuotesError::Database)?;
    Ok(stored.price().map(|price| AcceptedQuote {
        number,
        price,
        earliest_visit: row.visit.and_then(|day| day.parse().ok()),
        original: row.original,
    }))
}

/// The pure matching rules, for the rules bridge and other crates' property tests.
pub mod rules {
    pub use crate::rules::{
        card_for, card_for_in_reach, card_under, coverage, coverage_in_reach, match_job,
        match_job_held, match_job_held_in_reach, recipients,
    };
}

/// BIZ-031, L-2909: keep the eligible prefix in card order. Each write is at
/// or before its source, so unexamined jobs remain untouched.
async fn retain_quotable(
    db: &mut sqlx::PgConnection,
    jobs: &mut [Uuid],
) -> Result<usize, QuotesError> {
    const BATCH: usize = 256;
    let mut kept = 0;
    for start in (0..jobs.len()).step_by(BATCH) {
        let end = (start + BATCH).min(jobs.len());
        let statuses = laftly_jobs::api::current_statuses(db, &jobs[start..end])
            .await
            .map_err(|_| QuotesError::Job)?;
        for (offset, status) in statuses.into_iter().enumerate() {
            if status.takes_late_cards() {
                jobs[kept] = jobs[start + offset];
                kept += 1;
            }
        }
    }
    Ok(kept)
}
