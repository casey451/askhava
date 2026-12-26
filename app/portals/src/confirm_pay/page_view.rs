//! What the Confirm page says, and how it is turned into HTML.
//!
//! `ConfirmFacts` goes in and HTML from `templates/confirm_pay.html` comes out; nothing here reads
//! the database or calls Stripe. A pick that no longer waits gets `confirm_moved_on.html`. A paid Confirm has Stripe's card field and an unticked "Save this
//! card" box. A $0 Confirm has only the button and the box. A paused job gets a refusal with no
//! button.
//! `static/confirm_pay.ts` is the page's script.
//! Never break: no other page loads Stripe.js.
//! Requirements: CON-029, FEE-001, FEE-005, FEE-007, FEE-010, FEE-013, FEE-014, FEE-015, FEE-016,
//! FEE-045, PICK-021, PICK-050, SEC-027, SEC-042, TERMS-033.

use askama::Template;
use laftly_businesses::api::ConfirmTerms;
use laftly_core::api::{Cents, dollars};
use laftly_payments::api::{AUTHORIZATION_TEXT, Fee, Tier};
use sqlx::types::Uuid;

use super::access::CodeStep;
use super::fee_words::FeeWords;

/// The one refund line every Confirm page shows (PICK-021).
pub const REFUND_LINE: &str = "Refund if you can't reach them: 2 call attempts at least 3 hours \
apart, inside their window, within 72 hours. They can be on different days.";

/// The line shown when the job type carries no fee (FEE-045).
pub const FEE_FREE_LINE: &str = "No introduction fee for this job.";

/// Why no fee is due although the job type carries one (PICK-021, FEE-010, FEE-013, FEE-045).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoFee {
    /// The business's free first win (FEE-010).
    FreeFirstWin,
    /// The same homeowner hired this business before (FEE-013).
    RepeatCustomer,
}

/// The fee the page states (PICK-021, FEE-005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFee {
    /// The job type carries no fee (FEE-045).
    Free,
    /// The amount stored at the pick, which Confirm charges.
    Charged {
        /// The amount in cents.
        cents: u64,
        /// The size of job the amount stands for. None when the fee table changed after the pick,
        /// so the page names no size.
        tier: Option<Tier>,
        /// The one price that set the fee. Only tests give it: the served page asks `picks` how the
        /// fee was set.
        basis: Option<u64>,
    },
}

impl From<Fee> for PageFee {
    fn from(fee: Fee) -> Self {
        match fee {
            Fee::Charged { basis, tier } => Self::Charged {
                cents: tier.cents(),
                tier: Some(tier),
                basis,
            },
            Fee::FeeFree { .. } => Self::Free,
        }
    }
}

/// What the server knows about one pick when its Confirm page loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmFacts {
    /// The pick.
    pub pick: Uuid,
    /// The job's request number.
    pub job_number: i64,
    /// The fee fixed at the pick (FEE-005).
    pub fee: PageFee,
    /// A waiver already decided for this business and job, if any (FEE-010, FEE-013).
    pub waived: Option<NoFee>,
    /// The business terms version the business accepted (FEE-007, FEE-015).
    pub terms_version: i32,
    /// The job is paused by the homeowner (CON-029).
    pub paused: bool,
    /// The form's one-time press ID (FEE-016).
    pub press: Uuid,
    /// The form's CSRF token (SEC-042).
    pub csrf: String,
    /// Stripe's publishable key for this mode (`pk_test_…` or `pk_live_…`; public by design).
    pub stripe_key: String,
}

#[derive(Template)]
#[template(path = "confirm_pay.html")]
struct ConfirmView<'a> {
    pick: Uuid,
    job_number: i64,
    paused: bool,
    /// The amount charged, "$75"; empty when nothing is.
    fee: String,
    /// The chosen package and how the fee was set.
    words: FeeWords,
    no_fee_line: &'static str,
    button: String,
    paid: bool,
    authorization: &'static str,
    refund: &'static str,
    terms: PageTerms,
    press: Uuid,
    csrf: &'a str,
    stripe_key: &'a str,
    code: Option<CodeStep>,
    card_off: Option<&'static str>,
    answers: &'a [(String, String)],
}

/// The terms version the page shows and the digest its form posts back. The served route gives
/// both. A page rendered from facts alone shows a number and has no digest, so it can't be
/// submitted (TERMS-033).
pub(super) struct PageTerms {
    pub(super) version: String,
    pub(super) digest: String,
}

impl From<&ConfirmFacts> for PageTerms {
    fn from(facts: &ConfirmFacts) -> Self {
        Self {
            version: facts.terms_version.to_string(),
            digest: String::new(),
        }
    }
}

impl From<ConfirmTerms<'static, &'static str>> for PageTerms {
    fn from(terms: ConfirmTerms<'static, &'static str>) -> Self {
        Self {
            version: terms.version.to_owned(),
            digest: terms.digest(),
        }
    }
}

/// The page's name for the tier (FEE-001).
pub(super) const fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Small => "small job",
        Tier::Medium => "medium job",
        Tier::Large => "large job",
    }
}

/// `$1,234.56` for `cents`: how the portals' money pages write an amount.
pub(crate) fn money(cents: u64) -> String {
    dollars(cents, Cents::Always)
}

/// Renders the page for `facts` without a code step. Only tests call this; the served page goes
/// through [`render_page`] with the fee words read for the pick (PICK-021, FEE-014, FEE-015,
/// FEE-045, CON-029).
///
/// # Errors
/// The template's render error.
pub fn confirm_page(facts: &ConfirmFacts) -> Result<String, askama::Error> {
    confirm_page_with_code(facts, None)
}

/// Renders the page for `facts`, with the code step when `code` is given. Only tests call this.
/// "Can't take it" stays on every page that has a form (SEC-027, PICK-050).
///
/// # Errors
/// The template's render error.
pub fn confirm_page_with_code(
    facts: &ConfirmFacts,
    code: Option<CodeStep>,
) -> Result<String, askama::Error> {
    let words = FeeWords::of(facts.fee);
    render_page((facts, facts.into()), (code, words), None, &[])
}

#[derive(Template)]
#[template(path = "confirm_moved_on.html")]
struct MovedOnView {
    job_number: i64,
    line: &'static str,
}

/// PICK-021, PICK-022: the page once the pick no longer waits: `line` alone, with the portal link.
///
/// # Errors
/// The template's render error.
pub(super) fn moved_on_page(job_number: i64, line: &'static str) -> Result<String, askama::Error> {
    MovedOnView { job_number, line }.render()
}

/// The page saying `words` about the fee, with `card_off` (the served route's [`CARD_OFF_LINE`] or
/// [`FEE_TERMS_LINE`]) shown in place of the card section and both scripts dropped.
/// `answers` are what the homeowner told us about the job.
pub(super) fn render_page(
    (facts, terms): (&ConfirmFacts, PageTerms),
    (code, words): (Option<CodeStep>, FeeWords),
    card_off: Option<&'static str>,
    answers: &[(String, String)],
) -> Result<String, askama::Error> {
    let (fee, no_fee_line) = match (facts.fee, facts.waived) {
        (PageFee::Free, _) => (String::new(), FEE_FREE_LINE),
        (PageFee::Charged { cents, .. }, None) => (dollars(cents, Cents::IfAny), ""),
        (PageFee::Charged { .. }, Some(_)) => (String::new(), "No fee is due for this job."),
    };
    let paid = no_fee_line.is_empty();
    let button = if paid {
        format!("Confirm and pay {fee}")
    } else {
        "Confirm".to_owned()
    };
    ConfirmView {
        pick: facts.pick,
        job_number: facts.job_number,
        paused: facts.paused,
        fee,
        words,
        no_fee_line,
        button,
        paid,
        authorization: AUTHORIZATION_TEXT,
        refund: REFUND_LINE,
        terms,
        press: facts.press,
        csrf: &facts.csrf,
        stripe_key: &facts.stripe_key,
        code,
        card_off,
        answers,
    }
    .render()
}
