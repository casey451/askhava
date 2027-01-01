//! The business's "Why was I charged?" page for one charge.
//!
//! It shows the fee, the quote it was based on, how the job's size was decided and the refund
//! rules. Every receipt email links to it.
//! Never break: how the fee was set is not stored, so the route works it out from the quote. When
//! that gives a different fee from the one charged, the page leaves the reason out instead of
//! guessing ([`why_charged_page_without_basis`]).
//! Requirements: FEE-005, FEE-031, FEE-053.

use askama::Template;
use laftly_payments::api::{ChargeReceipt, IntentText, Tier};

use crate::confirm_pay::{REFUND_LINE, money};

/// The page's route; the receipt email's link is this path on laftly.com (FEE-031).
pub const WHY_CHARGED_ROUTE: &str = "/b/charges/{pick}";

/// What the page shows for one charge (FEE-031).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyCharged {
    /// The charge, read through `payments::api::receipt_for` for the signed-in business.
    pub receipt: ChargeReceipt,
    /// The job's request number.
    pub job_number: i64,
    /// The chosen quote as the business sent it, for example "$480.00, fixed price".
    pub quote: String,
    /// How the fee basis was set at the pick (FEE-003, FEE-004, FEE-044).
    pub basis: Basis,
}

/// How `payments` set the fee basis at the pick, as the route passes it (FEE-003, FEE-004,
/// FEE-044).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// The price is set on site, so the category's usual visit fee was used (FEE-004).
    OnSite,
    /// A one-time quote's basis in cents: its price, or a range's midpoint (FEE-003).
    Quote(u64),
    /// A repeating job's basis in cents: 4 months of the regular price (FEE-044, REC-002).
    FourMonths(u64),
}

#[derive(Template)]
#[template(path = "why_charged.html")]
struct WhyView<'a> {
    job_number: i64,
    line: String,
    fee: String,
    quote: &'a str,
    tier_line: String,
    basis: Option<String>,
    refund: &'static str,
}

/// The tier's name and the basis range it covers (FEE-001).
const fn tier_words(tier: Tier) -> (&'static str, &'static str) {
    match tier {
        Tier::Small => ("small job", "under $500.00"),
        Tier::Medium => ("medium job", "from $500.00 to $1,500.00"),
        Tier::Large => ("large job", "over $1,500.00"),
    }
}

/// FEE-031, FEE-039, WORD-001: how the basis was set, and its tier range checked against the tier
/// charged: when they differ (a recurring cap, FEE-039, or a flat fee, FEE-007) the page says the
/// fee for this kind of job is set at the charged tier's fee instead of claiming the basis set it.
pub(crate) fn basis_line(charged: Option<Tier>, basis: Basis) -> String {
    let cents = match basis {
        Basis::OnSite => {
            let lead = format!(
                "You set your price after seeing the job, so {} used the usual visit fee for this kind of work.",
                laftly_core::api::brand().display_name()
            );
            return charged.map_or_else(
                || lead.clone(),
                |tier| format!("{lead} That makes it a {}.", tier_words(tier).0),
            );
        }
        Basis::Quote(cents) | Basis::FourMonths(cents) => cents,
    };
    let lead = match basis {
        Basis::FourMonths(_) => format!(
            "This is a repeat job, so the fee basis is 4 months at your regular price: {}.",
            money(cents)
        ),
        _ => format!("The fee basis from your quote is {}.", money(cents)),
    };
    let (name, range) = tier_words(Tier::for_basis(cents));
    match charged {
        Some(tier) if tier == Tier::for_basis(cents) => {
            format!("{lead} That is {range}, so this is a {name}.")
        }
        Some(tier) => format!(
            "{lead} That is {range}, which would usually be a {name}, but this kind of job pays the {} fee.",
            tier_words(tier).0
        ),
        None => format!("{lead} That is {range}."),
    }
}

/// FEE-031, FEE-053: the page for `facts`; see the module docs.
///
/// # Errors
/// The template's render error, or a job number too long for the charge description.
pub fn why_charged_page(facts: &WhyCharged) -> Result<String, askama::Error> {
    render(facts, Some(basis_line(facts.receipt.tier, facts.basis)))
}

/// FEE-031: the page for `facts` with no basis line, for a charge whose basis
/// derived from the accepted quote gives another tier than the fee fixed at the pick; `basis` is
/// not shown. Every other line is [`why_charged_page`]'s.
///
/// # Errors
/// The template's render error, or a job number too long for the charge description.
pub fn why_charged_page_without_basis(facts: &WhyCharged) -> Result<String, askama::Error> {
    render(facts, None)
}

/// FEE-031, FEE-053: renders `facts` with the basis line `basis`, if any.
fn render(facts: &WhyCharged, basis: Option<String>) -> Result<String, askama::Error> {
    let line = IntentText::for_job(facts.job_number)
        .map_err(|e| askama::Error::Custom(Box::new(e)))?
        .description();
    let fee = money(facts.receipt.fee_cents);
    let tier_line = facts.receipt.tier.map_or_else(
        || format!("Introduction fee by job size: {fee}."),
        |tier| {
            format!(
                "Introduction fee by job size: {fee} ({}).",
                tier_words(tier).0
            )
        },
    );
    WhyView {
        job_number: facts.job_number,
        line,
        fee,
        quote: &facts.quote,
        tier_line,
        basis,
        refund: REFUND_LINE,
    }
    .render()
}

/// BIZ-032, BIZ-047. Only the billing seat gets charge facts. A job number
/// that does not identify this business's charge keeps the general help answer.
pub(crate) async fn help_answer(
    db: &mut sqlx::PgConnection,
    who: &crate::business_auth::BusinessPrincipal,
    topic: crate::help::Topic,
    number: Option<u32>,
) -> Result<Vec<String>, crate::help::HelpError> {
    use crate::business_auth::Need;
    use crate::help::{HelpError, Topic, get_help_answer};
    let mut answer = get_help_answer(topic)?;
    let business = who.business();
    if topic != Topic::Charge || !who.may(business, Need::ConfirmAndBilling) {
        return Ok(answer);
    }
    let job = if let Some(number) = number {
        let found = laftly_jobs::api::job_by_number(db, i64::from(number))
            .await
            .map_err(|_| HelpError::Answer)?;
        if found.is_none() {
            return Ok(answer);
        }
        found
    } else {
        None
    };
    let receipt = laftly_payments::api::latest_receipt(db, business, job)
        .await
        .map_err(|_| HelpError::Answer)?;
    if let Some(receipt) = receipt {
        let job = laftly_jobs::api::job_number(db, receipt.job)
            .await
            .map_err(|_| HelpError::Answer)?;
        let got_it = answer.pop().ok_or(HelpError::Answer)?;
        answer = receipt_lines(receipt, job);
        answer.push(got_it);
    }
    Ok(answer)
}

/// Use the amount actually stored, even if it no longer matches a current tier.
fn receipt_lines(receipt: ChargeReceipt, job: i64) -> Vec<String> {
    let fee = money(receipt.fee_cents);
    let tier = receipt
        .tier
        .map_or_else(String::new, |tier| format!(" for a {}", tier_words(tier).0));
    let link = format!(
        "{}{}",
        laftly_messaging::api::WHY_CHARGED_PREFIX,
        receipt.pick
    );
    vec![
        format!("The introduction fee for job {job} was {fee}{tier}."),
        format!("Why was I charged? {link}"),
        crate::business_actions::charge_reply_line(),
    ]
}

/// Only a link to a receipt on the configured domain can become a link on the help page.
pub(crate) fn receipt_link(line: &str) -> Option<&str> {
    let url = line.strip_prefix("Why was I charged? ")?;
    let pick = url.strip_prefix(&laftly_messaging::api::WHY_CHARGED_PREFIX.to_string())?;
    sqlx::types::Uuid::try_parse(pick).ok().map(|_| url)
}

/// BIZ-032. A charge answer and its email use the stored amount, and the page
/// links to the pick even when the historical charge has no current tier.
#[test]
fn charge_answer_keeps_the_amount_and_links_to_the_pick() {
    use crate::help::{GetHelpScreen, get_help_page};
    use sqlx::types::Uuid;
    let mut charge = ChargeReceipt {
        pick: Uuid::from_u128(123),
        business: Uuid::from_u128(321),
        job: Uuid::from_u128(456),
        fee_cents: 7500,
        tier: Some(Tier::Medium),
        charged_at: jiff::Timestamp::UNIX_EPOCH,
    };
    let mut lines = receipt_lines(charge, 1042);
    assert!(lines[0].contains("1042 was $75.00 for a medium job"));
    let url = format!(
        "{}{}",
        laftly_messaging::api::WHY_CHARGED_PREFIX,
        charge.pick
    );
    assert_eq!(lines[1], format!("Why was I charged? {url}"));
    lines.push("Got it.".to_owned());
    let page = get_help_page("fake", GetHelpScreen::Sent(&lines)).expect("page");
    assert!(page.contains(&format!("<a href=\"{url}\">Why was I charged?</a>")));
    charge.fee_cents = 3050;
    charge.tier = None;
    assert_eq!(
        receipt_lines(charge, 1042)[0],
        "The introduction fee for job 1042 was $30.50."
    );
}
