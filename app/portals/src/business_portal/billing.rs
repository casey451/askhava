//! Renders billing and complaint pages and applies their changes.
//! Requirements: BIZ-015, BIZ-029, BIZ-032, BIZ-047, FEE-014, FEE-015, FEE-041, SEC-038.

use super::*;

/// The billing page's path (BIZ-015).
pub const BILLING_ROUTE: &str = "/b/billing";
/// The CSV statement's path; V1 offers no PDF statement (BIZ-015).
pub const STATEMENT_ROUTE: &str = "/b/billing/statement.csv";
/// The complaints page's path (BIZ-029).
pub const COMPLAINTS_ROUTE: &str = "/b/complaints";
/// The reply form's path; `{complaint}` is the complaint ID (BIZ-029).
pub const COMPLAINT_REPLY_ROUTE: &str = "/b/complaints/{complaint}/reply";

/// A saved payment method as the billing page shows it: brand and last four only (FEE-014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentMethod {
    /// The card brand, such as `visa`.
    pub brand: String,
    /// The card's last four digits.
    pub last4: String,
}

/// BIZ-015: a ledger entry in the business's words and its direction (1 for money
/// the business paid, -1 for money back to it: refunds, credits, disputes); `None` for Laftly's
/// own Stripe costs (processing fees, countering fees, payouts), which are not the business's money.
/// A won dispute's `dispute-reversal` (a `Dispute` line with negative cents) is the
/// fee back on the business's account, and its `countering-fee-return` moves none of its money.
fn entry_label(kind: EntryKind, cents: i64) -> Option<(&'static str, i64)> {
    match kind {
        EntryKind::Dispute if cents < 0 => Some(("Bank dispute closed: fee owed again", -1)),
        EntryKind::CounteringFeeReturn => Some(("Bank dispute closed: no cost to you", 0)),
        EntryKind::Charge => Some(("Introduction fee by job size", 1)),
        EntryKind::Refund => Some(("Refund", -1)),
        EntryKind::Credit => Some(("Credit", -1)),
        EntryKind::FreeFirstWin => Some(("Free first win", 1)),
        EntryKind::RepeatCustomer => Some(("Repeat customer: no fee", 1)),
        EntryKind::FeeFreeJobType => Some(("No fee for this job type", 1)),
        EntryKind::Dispute => Some(("You disputed this charge with your bank", -1)),
        EntryKind::CounteringFee | EntryKind::ProcessingFee | EntryKind::Payout => None,
    }
}

/// One statement row the business sees: Arizona date, words, job and signed cents (negative for
/// money back to the business; a dispute without Stripe's dispute fee, as `MoneyView` splits it).
struct Row {
    pub(super) date: String,
    pub(super) what: &'static str,
    pub(super) job: Option<Uuid>,
    pub(super) cents: i64,
}

/// BIZ-015: the statement's business rows, in ledger order.
fn statement_rows(statement: &Statement) -> Vec<Row> {
    let date = |t: Timestamp| {
        t.in_tz("America/Phoenix")
            .map_or_else(|_| String::new(), |z| z.strftime("%Y-%m-%d").to_string())
    };
    (statement.lines.iter())
        .filter_map(|l| {
            let fee = if l.kind == EntryKind::Dispute {
                l.amount_cents.clamp(0, DISPUTE_FEE_CENTS)
            } else {
                0
            };
            let (what, sign) = entry_label(l.kind, l.amount_cents)?;
            Some(Row {
                date: date(l.recorded_at),
                what,
                job: l.job,
                cents: sign * (l.amount_cents - fee),
            })
        })
        .collect()
}

/// Signed cents as dollars for the page, "$" and thousands groups.
pub(super) fn signed_money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{}", money(cents.unsigned_abs()))
}

/// BIZ-015: the statement as CSV (date, entry, job, amount in dollars, negative
/// for money back to the business), one line per business row of the ledger; the only statement
/// format in V1.
#[must_use]
pub fn statement_csv(statement: &Statement) -> String {
    let mut csv = String::from("date,entry,job,amount\n");
    for r in statement_rows(statement) {
        let abs = r.cents.unsigned_abs();
        let sign = if r.cents < 0 { "-" } else { "" };
        let amount = format!("{sign}{}.{:02}", abs / 100, abs % 100);
        let job = r.job.map(|j| j.to_string()).unwrap_or_default();
        csv.push_str(&format!("{},{},{job},{amount}\n", r.date, r.what));
    }
    csv
}

#[derive(Template)]
#[template(path = "business_billing.html")]
struct BillingView<'a> {
    pub(super) statement_route: &'static str,
    pub(super) totals: [(&'static str, String); 4],
    pub(super) rows: Vec<BillingRow>,
    pub(super) ask_route: String,
    pub(super) methods: Vec<(String, &'a str)>,
    pub(super) limit: Option<String>,
}

/// Job numbers by job ID, for the billing page's "Ask about" links.
pub type JobNumbers = std::collections::HashMap<Uuid, i64>;

/// The "Ask about a charge" link: the Get help form with the topic, and `job`'s number if any,
/// filled in (BIZ-032, BIZ-047).
fn ask_about_charge(job: Option<i64>) -> String {
    crate::help::get_help_about(crate::help::Topic::Charge, job)
}

/// One row of the billing page's table.
struct BillingRow {
    pub(super) date: String,
    pub(super) what: &'static str,
    pub(super) amount: String,
    /// For a row that charged the business: the job number and the "Ask about" link.
    pub(super) ask: Option<(i64, String)>,
}

impl BillingRow {
    pub(super) fn new(row: Row, numbers: &JobNumbers) -> Self {
        let charged = row.job.filter(|_| row.cents > 0);
        let number = charged.and_then(|job| numbers.get(&job)).copied();
        Self {
            date: row.date,
            what: row.what,
            amount: signed_money(row.cents),
            ask: number.map(|n| (n, ask_about_charge(Some(n)))),
        }
    }
}

/// The billing page from `statement` (the ledger), the saved `methods`, the monthly fee `limit` in
/// cents and the statement's job `numbers`; the statement link is CSV only. "Ask about a charge"
/// opens the Get help form with the topic, and on a charge's row the job number, filled in
/// (BIZ-015, BIZ-032, FEE-041).
///
/// # Errors
/// [`askama::Error`] when the template fails.
pub fn billing_page(
    statement: &Statement,
    methods: &[PaymentMethod],
    limit: Option<u32>,
    numbers: &JobNumbers,
) -> Result<String, askama::Error> {
    let free = (statement.lines.iter())
        .filter(|l| l.kind == EntryKind::FreeFirstWin)
        .count();
    let t = &statement.totals;
    let view = BillingView {
        statement_route: STATEMENT_ROUTE,
        totals: [
            ("Introduction fees charged", signed_money(t.charges)),
            ("Free first win", free.to_string()),
            ("Refunds to you", signed_money(t.refunds)),
            ("Credits to you", signed_money(t.credits)),
        ],
        rows: (statement_rows(statement).into_iter())
            .map(|r| BillingRow::new(r, numbers))
            .collect(),
        ask_route: ask_about_charge(None),
        methods: (methods.iter())
            .map(|m| (kind_words(&m.brand), m.last4.as_str()))
            .collect(),
        limit: limit.map(|c| money(u64::from(c))),
    };
    view.render()
}

/// Why a billing change did not go ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BillingChangeError {
    /// The person is neither the owner nor a "Confirm and billing" member.
    #[error("this person may not change billing")]
    Role,
    /// The step-up gate refused or failed (SEC-038).
    #[error(transparent)]
    StepUp(#[from] StepUpError),
    /// `payments` refused the change or failed.
    #[error("the payments change failed")]
    Payments,
}

/// Checks the role, then the SEC-038 step-up for `change` on [`BILLING_ROUTE`].
async fn billing_gate(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    change: SensitiveChange,
    now: Timestamp,
) -> Result<(), BillingChangeError> {
    if !principal.may(principal.business, Need::ConfirmAndBilling) {
        return Err(BillingChangeError::Role);
    }
    require_step_up(db, principal, (change, BILLING_ROUTE), now).await?;
    Ok(())
}

/// SEC-038, FEE-041: sets (or with `None` removes) the monthly fee limit, only for the owner
/// or a "Confirm and billing" member with a Verify code from the last 5 minutes.
///
/// # Errors
/// [`BillingChangeError`].
pub async fn change_fee_limit(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    limit_cents: Option<u32>,
    now: Timestamp,
) -> Result<(), BillingChangeError> {
    billing_gate(db, principal, SensitiveChange::MonthlyLimit, now).await?;
    let business = BusinessId(principal.business);
    set_fee_limit(db, business, limit_cents)
        .await
        .map_err(|_| BillingChangeError::Payments)
}

/// SEC-038, FEE-014, FEE-015: saves a new card with the authorization accepted `now`, only for the
/// owner or a "Confirm and billing" member with a Verify code from the last 5 minutes.
///
/// # Errors
/// [`BillingChangeError`].
pub async fn change_saved_card(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    card: &SavedCard,
    now: Timestamp,
) -> Result<(), BillingChangeError> {
    billing_gate(db, principal, SensitiveChange::SavedCard, now).await?;
    save_card(db, BusinessId(principal.business), card, now)
        .await
        .map(|_| ())
        .map_err(|_| BillingChangeError::Payments)
}

/// One complaint as the page shows it: no homeowner detail and no job (BIZ-029). `error` and
/// `kept` are the inline message and the typed words of a refused reply (A11Y-030).
struct ComplaintRow {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) date: String,
    pub(super) until: String,
    pub(super) reply: Option<String>,
    pub(super) open: bool,
    pub(super) action: String,
    pub(super) error: Option<&'static str>,
    pub(super) kept: String,
}

#[derive(Template)]
#[template(path = "business_complaints.html")]
struct ComplaintsView<'a> {
    pub(super) rows: Vec<ComplaintRow>,
    pub(super) summary: Option<&'static str>,
    pub(super) summary_link: Option<String>,
    pub(super) csrf: &'a str,
}

/// A reply the business sent that `businesses::api::reply` refused: which complaint, why, and
/// the words as typed, so the page can keep them (BIZ-029, A11Y-030).
#[derive(Debug, Clone, Copy)]
pub struct RefusedReply<'a> {
    /// The complaint the reply was for.
    pub complaint: Uuid,
    /// Why it was refused.
    pub error: ComplaintError,
    /// The words the business typed.
    pub words: &'a str,
}

/// BIZ-029, A11Y-030: what to tell the business about a refused reply. Only empty or
/// over-long words are the field's fault; a closed or used box, or a lost complaint, is not.
pub(super) const fn refusal_words(error: ComplaintError) -> &'static str {
    match error {
        ComplaintError::BadReply => "Write a reply of up to 1,000 characters, then send it.",
        ComplaintError::Closed | ComplaintError::BoxOpen | ComplaintError::Unknown => {
            "Your reply was not sent because the reply box for this complaint is closed."
        }
        ComplaintError::Database | ComplaintError::Audit | ComplaintError::BadKind => {
            "Your reply was not sent. Please send it again."
        }
    }
}

/// BIZ-029: one complaint's row at `now`, with the refused reply's message and words when it is
/// this complaint's and its box still shows.
fn complaint_row(
    c: &Complaint,
    now: Timestamp,
    refused: Option<&RefusedReply<'_>>,
) -> ComplaintRow {
    let at = |t: Timestamp| {
        t.in_tz("America/Phoenix").map_or_else(
            |_| String::new(),
            |z| z.strftime("%b %-d, %Y, %-I:%M %p").to_string(),
        )
    };
    let open = c.reply.is_none() && c.received_at <= now && now < c.reply_until;
    let mine = refused.filter(|r| open && r.complaint == c.id);
    let id = c.id.to_string();
    ComplaintRow {
        action: COMPLAINT_REPLY_ROUTE.replace("{complaint}", &id),
        id,
        kind: kind_words(&c.kind),
        date: at(c.received_at),
        until: at(c.reply_until),
        reply: c.reply.clone(),
        open,
        error: mine.map(|r| refusal_words(r.error)),
        kept: mine.map_or_else(String::new, |r| r.words.to_owned()),
    }
}

/// BIZ-029: the complaints page: each complaint's kind and date, the reply if
/// written, and the reply box while it is open (before exactly 5 days). A `refused` reply gives the
/// A11Y-030 error summary with that refusal's own words, a link to the reply box only while the
/// box shows, the same words by the box and the typed words kept in it.
///
/// # Errors
/// [`askama::Error`] when the template fails.
pub fn complaints_page(
    list: &[Complaint],
    (now, refused): (Timestamp, Option<RefusedReply<'_>>),
    csrf: &str,
) -> Result<String, askama::Error> {
    let rows: Vec<ComplaintRow> = (list.iter())
        .map(|c| complaint_row(c, now, refused.as_ref()))
        .collect();
    let summary_link = (rows.iter())
        .find(|r| r.error.is_some())
        .map(|r| format!("#reply-{}", r.id));
    ComplaintsView {
        rows,
        summary: refused.map(|r| refusal_words(r.error)),
        summary_link,
        csrf,
    }
    .render()
}

/// A code (`no_show`, `visa`, `hvac_repair`) in words, first letter capital ("No show", "Visa",
/// "HVAC repair"); the sign-up form's category names use it too.
pub(crate) fn kind_words(code: &str) -> String {
    let words = code.split('_').map(|word| match word {
        "hvac" => "HVAC",
        "rv" => "RV",
        "arizona" => "Arizona",
        other => other,
    });
    let words = words.collect::<Vec<_>>().join(" ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// BIZ-029: stores the signed-in person's business's one reply to `complaint` through
/// `businesses::api::reply` (refused at exactly 5 days, empty or over 1,000 characters).
///
/// # Errors
/// `laftly_businesses::api::ComplaintError`.
pub async fn reply_to_complaint(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    (complaint, words): (Uuid, &str),
    now: Timestamp,
) -> Result<(), ComplaintError> {
    reply(db, (principal.business, complaint), words, now).await
}
