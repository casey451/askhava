//! The public face of `laftly-quotes`: everything other crates may call.
//!
//! It chooses who gets a job's card, builds the card, takes in quotes and gives the pages and texts
//! their data. The exports are grouped by file; each file's own header explains it. Nothing here
//! sends a message, computes a fee or gives out a homeowner's contact.
//! Requirements: AI-016, BIZ-031, BIZ-051, CARD-001, CARD-002, CARD-003, CARD-004, CARD-005,
//! CARD-006, CARD-007, CARD-008, CARD-009, CARD-010, CARD-012, CARD-013, CARD-014, CARD-016,
//! CARD-018, CARD-019, CARD-021, CARD-023, CARD-024, FEE-043, FEE-044, FEE-045, INT-017, INT-032,
//! INT-041, JOB-009, JOB-025, LIC-035, LIC-043, OPS-047, PICK-001, PICK-002, PICK-003, PICK-004,
//! PICK-005, PICK-006, PICK-007, PICK-008, PICK-026, PICK-038, PICK-040, PICK-041, PICK-042,
//! PICK-044, PICK-048, PICK-051, PICK-052, PICK-053, PICK-056, PRIV-006, PRIV-008, PRIV-011,
//! REC-010, TXT-016, TXT-017, TXT-031, TXT-032, TXT-033, TXT-040, TXT-042, WORD-011.

use laftly_core::api::database_failure;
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
pub use crate::handlers::{
    WINDOWS_KIND, WindowsCheck, close_after_failed_pick, run_windows_end, windows_ended,
};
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
    description, forget_requests, keep_card, keep_description, later_description, mark_card_sent,
    purge_job_text, run_text_purge, sent_card, stored_card, unsent_cards, whole_descriptions,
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
    last_facts, stored_facts, stored_facts_of, submit_quote_with_facts,
    submit_scheduled_quote_with_facts, trip_code,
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
pub use crate::stored_prices::{
    AcceptedQuote, QuotedPrice, ReviewPrice, accepted_quote, quoted_prices, recent_prices,
};
pub use crate::update_texts::{
    LIMIT, NOT_UPDATE_TEXTS, Problem, SHORT, Shape, UPDATE_TEXTS, check, scan,
};
pub use crate::withdrawn_quotes::{HeldQuote, WithdrawnQuote, held_quotes, withdrawn_quotes};

/// One shown quote as the homeowner's quote page lists it (PICK-008). No homeowner or
/// business contact detail: the wording passed the PICK-007 bounce before it was stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageQuote {
    /// The business that quoted.
    pub business: Uuid,
    /// When the quote first arrived; an edit keeps it, so its place never moves (PICK-051).
    pub received_at: jiff::Timestamp,
    /// It can't be picked: `picks` marked it after a failed pick (JOB-025), or the business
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

/// PICK-008, PICK-051: `job`'s confirmed quotes in arrival order (time received, then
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
    .map_err(database_failure(QuotesError::Database))?;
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

/// Stores the optional "minutes this quote took" on `business`'s quote for `job`, for the pilot
/// scorecard only, never on a quote card. `false` when there is no such quote. Call it in the
/// submitting transaction (PICK-040, OPS-047).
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
    .map_err(database_failure(QuotesError::Database))?;
    Ok(done.rows_affected() == 1)
}

/// BIZ-031, CARD-018: jobs whose cards `business` can still quote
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
    .map_err(database_failure(QuotesError::Database))?;
    let kept = retain_quotable(db, &mut jobs).await?;
    jobs.truncate(kept);
    jobs.shrink_to_fit();
    Ok(jobs)
}

/// JOB-015: the start of `business`'s quote's earliest visit date on `job`, in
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
        r#"SELECT earliest_visit AS "visit?: jiff_sqlx::Date"
           FROM quotes.quote WHERE job_id = $1 AND business_id = $2"#,
        job,
        business
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(QuotesError::Database))?
    .flatten();
    // Only a missing visit falls back to the release date (JOB-015).
    visit
        .map(|d| {
            d.to_jiff()
                .in_tz("America/Phoenix")
                .map(|z| z.timestamp())
                .map_err(|_| QuotesError::Database)
        })
        .transpose()
}

/// The pure matching rules, for the rules bridge and other crates' property tests.
pub mod rules {
    pub use crate::rules::{
        card_for, card_for_in_reach, card_under, coverage, coverage_in_reach, match_job,
        match_job_held, match_job_held_in_reach, recipients,
    };
}

/// BIZ-031: keep the eligible prefix in card order. Each write is at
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

/// The sorted, distinct business IDs from confirmed quotes on these jobs.
/// LIST needs names for the same set as [`quoted_prices`], including
/// withdrawals. The reply builder still decides which quotes to display.
///
/// # Errors
///
/// [`QuotesError::Database`] when the read fails.
pub async fn confirmed_businesses(
    db: &mut sqlx::PgConnection,
    jobs: &[Uuid],
) -> Result<Vec<Uuid>, QuotesError> {
    sqlx::query_scalar!(
        "SELECT DISTINCT business_id FROM quotes.quote \
         WHERE job_id = ANY($1) AND confirmed ORDER BY business_id",
        jobs
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(QuotesError::Database))
}
