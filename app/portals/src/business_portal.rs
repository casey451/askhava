//! The business portal's home, billing and complaints pages, and the fresh-code gate.
//!
//! `server::business_portal` serves them. What a page shows is read by the server or through
//! another crate's `api`, and written the same way.
//! Never break: a sensitive change checks the role, then [`require_step_up`], before anything is
//! stored; and no page here shows a homeowner's contact details.
//! Requirements: BIZ-015, BIZ-025, BIZ-029, BIZ-032, BIZ-046, BIZ-052, CARD-022, FEE-041, SEC-027,
//! SEC-038, SEC-048, CALL-017, OPS-026.

use askama::Template;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::PoolNumber;
use laftly_businesses::api::{
    Acting, Complaint, ComplaintError, LinkOpener, LinkRefusal, OpenCardsTime, OpenCardsTimes,
    ReviewLinks, ReviewSite, check_links, has_fresh_step_up, reply, save_review_links,
    set_open_cards_times,
};
use laftly_core::api::brand;
use laftly_core::api::database_failure;
use laftly_payments::api::{
    BusinessId, DISPUTE_FEE_CENTS, EntryKind, SavedCard, Statement, save_card, set_fee_limit,
};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::business_auth::{BusinessPrincipal, CodeTo, Need};
use crate::confirm_pay::money;
use crate::security::{SecurityEvent, SecurityEventKind, current_request_id, store_security_event};

// --- What is here -------------------------------------------------------------------------------
// The home page: the "Your numbers" panel, the person's own times for the
// open-cards email, the numbers homeowners may call from, the review and
// dispute lines, and the Google and Yelp links the owner can change.
//
// Billing: the statement on screen and as CSV, straight from the ledger (there
// is no PDF), the monthly fee limit and the saved card. A won dispute shows as
// won.
//
// Complaints: kind and date only, with a reply box open for 5 days.

/// The portal home's path.
pub const BUSINESS_HOME_ROUTE: &str = "/b";
/// Where the open-cards times form posts.
pub const OPEN_CARDS_ROUTE: &str = "/b/open-cards";
/// Where the Google and Yelp links form posts (BIZ-052).
pub const REVIEW_LINKS_ROUTE: &str = "/b/review-links";

// --- The fresh-code gate ------------------------------------------------------------------------
// [`require_step_up`] stands in front of every sensitive change. A live
// 30-day session is not enough: the person must have passed a code in this
// same session in the last 5 minutes. A refusal is one `authz_denied`
// security event, and the server sends the person to the page that asks for
// the code.

/// A change SEC-038 guards with a fresh Verify code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitiveChange {
    /// A notice address.
    NoticeAddress,
    /// The backup address.
    BackupAddress,
    /// Linking a phone.
    LinkPhone,
    /// Approving a phone a member linked.
    ApprovePhone,
    /// A team member's role.
    TeamRole,
    /// The saved card.
    SavedCard,
    /// The monthly limit.
    MonthlyLimit,
    /// Opting in to auto-confirm.
    AutoConfirm,
    /// Marking the notice inbox shared, or not (SEC-027).
    SharedInbox,
}

impl SensitiveChange {
    /// Every guarded change.
    pub const ALL: [Self; 9] = [
        Self::NoticeAddress,
        Self::BackupAddress,
        Self::LinkPhone,
        Self::ApprovePhone,
        Self::TeamRole,
        Self::SavedCard,
        Self::MonthlyLimit,
        Self::AutoConfirm,
        Self::SharedInbox,
    ];
}

/// Why a guarded change did not go ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StepUpError {
    /// No Verify code in the last 5 minutes; the person is asked for a new one (SEC-038).
    #[error("this change needs a fresh code")]
    NeedsCode,
    /// A database call failed.
    #[error("step-up database call failed")]
    Database,
}

/// SEC-038, SEC-048: `Ok` only when `principal` passed a Verify code in its own
/// session no more than 5 minutes before `now`; else one `authz_denied` event for `route` with
/// the member as actor and the ID of the request being answered, and one log line naming `change`
/// (no value). When only that event's burst alert can't be raised, the event is stored and the
/// answer is still [`StepUpError::NeedsCode`], so the person gets the code step, never an error
/// page.
///
/// The refusal's event is written on `db`, so call this on a connection whose work is kept, never
/// inside a transaction the caller rolls back when this refuses: the rollback would drop the
/// `authz_denied` event SEC-048 requires. Check first, then open the change's transaction.
///
/// # Errors
/// [`StepUpError`].
pub async fn require_step_up(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    (change, route): (SensitiveChange, &str),
    now: Timestamp,
) -> Result<(), StepUpError> {
    let by = Acting {
        business: principal.business,
        member: principal.member,
    };
    let fresh = has_fresh_step_up(db, by, principal.session, now).await;
    if fresh.map_err(|_| StepUpError::Database)? {
        return Ok(());
    }
    tracing::warn!(change = ?change, "sensitive change needs a fresh code");
    let event = SecurityEvent {
        kind: SecurityEventKind::AuthzDenied,
        route,
        request_id: current_request_id(),
        actor_ref: Some(principal.member),
    };
    store_security_event(db, &event, now)
        .await
        .map_err(|_| StepUpError::Database)?;
    Err(StepUpError::NeedsCode)
}

// --- The home page ------------------------------------------------------------------------------
// Every count is read by the server and handed in, so this part only words
// them.

/// This month's "Your numbers", counted by the composition from the ledger and the jobs (BIZ-025).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YourNumbers {
    /// Job cards sent.
    pub cards: u32,
    /// Cards that ended without a quote.
    pub cards_without_quote: u32,
    /// Quotes sent.
    pub quotes: u32,
    /// Picks.
    pub picks: u32,
    /// Picks confirmed.
    pub confirms: u32,
    /// Introduction fees charged, in cents.
    pub fees_cents: u64,
    /// Picks that ran out of time.
    pub lapsed_picks: u32,
    /// Picked jobs by the homeowner's DONE, NO and OTHER replies.
    pub finished: (u32, u32, u32),
    /// The typical (median) quotes per job in each trade, in tenths: (trade, tenths).
    pub typical_quotes: Vec<(String, u32)>,
}

/// One labelled number of the panel.
struct Line {
    label: &'static str,
    value: String,
}

/// BIZ-025: the panel's lines in order; fee per win is fees over confirms, none before one.
fn number_lines(n: &YourNumbers) -> Vec<Line> {
    let per_win = (n.confirms > 0).then(|| money(n.fees_cents / u64::from(n.confirms)));
    let (done, no, other) = n.finished;
    let rows: [(&'static str, String); 11] = [
        ("Job requests sent to you", n.cards.to_string()),
        (
            "Requests that closed before you quoted",
            n.cards_without_quote.to_string(),
        ),
        ("Quotes you sent", n.quotes.to_string()),
        ("Times you were picked", n.picks.to_string()),
        ("Picks you confirmed", n.confirms.to_string()),
        ("Introduction fees charged", money(n.fees_cents)),
        (
            "Average introduction fee per confirmed pick",
            per_win.unwrap_or_else(|| "None yet".to_owned()),
        ),
        ("Picks not confirmed in time", n.lapsed_picks.to_string()),
        ("Homeowner said it's done", done.to_string()),
        ("Homeowner said it isn't done", no.to_string()),
        ("Homeowner gave another answer", other.to_string()),
    ];
    rows.into_iter()
        .map(|(label, value)| Line { label, value })
        .collect()
}

/// One open-cards time box.
struct TimeBox {
    code: &'static str,
    label: &'static str,
    checked: bool,
}

#[derive(Template)]
#[template(path = "business_home.html")]
struct HomeView<'a> {
    lines: Vec<Line>,
    typical: Vec<(&'a str, String)>,
    boxes: Vec<TimeBox>,
    too_many: bool,
    retry_only: bool,
    csrf: &'a str,
    card: Vec<String>,
    card_name: String,
    card_note: String,
    inbox: &'a InboxSwitch,
    away: Option<String>,
    link_fields: [(&'static str, &'static str, Option<&'a str>); 2],
    link_error: Option<(&'static str, &'static str)>,
    waiting: &'a [(i64, String)],
}

/// The optional parts of the home; the review links are the saved ones or the ones just refused.
#[derive(Debug, Clone, Copy, Default)]
pub struct HomeExtras<'a> {
    /// Render only the refused form. Carries the submitted time codes, empty for links.
    pub retry_only: Option<&'a [String]>,
    /// The date the owner is away until (`ops::api::away_until`), `None` while not away.
    pub away_until: Option<Date>,
    /// The Google Business Profile link shown in the form.
    pub google: Option<&'a str>,
    /// The Yelp page link shown in the form.
    pub yelp: Option<&'a str>,
    /// Why the links just sent were refused (BIZ-052); nothing was stored.
    pub refused: Option<LinkRefusal>,
    /// The job number and Confirm page path of each pick this person may confirm now (BIZ-038).
    pub waiting: &'a [(i64, String)],
}

/// The home's "This inbox is shared" switch for the signed-in person (SEC-027).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InboxSwitch {
    /// Whether the person's notice inbox is marked shared now ([`inbox_shared`]).
    pub shared: bool,
    /// Whether the person has a phone that gets texts; without one the switch can't be turned on.
    pub text_phone: bool,
}

/// The home without its optional parts; only tests call this. The masked `pool` numbers are the
/// current ones, so a change shows at the next load (BIZ-025, CARD-022, BIZ-046, A11Y-030).
///
/// # Errors
/// [`askama::Error`] when the template fails.
pub fn business_home_page(
    numbers: &YourNumbers,
    (times, too_many): (OpenCardsTimes, bool),
    (pool, inbox): (&[PoolNumber], &InboxSwitch),
    csrf: &str,
) -> Result<String, askama::Error> {
    let extras = HomeExtras::default();
    business_home_page_with(numbers, (times, too_many), (pool, inbox), &extras, csrf)
}

/// [`business_home_page`] with `extras`: the away date in the review and dispute lines, the links
/// form with a refusal's reason beside its field, and the waiting picks (OPS-026, BIZ-052, BIZ-038).
///
/// # Errors
/// [`askama::Error`] when the template fails.
pub fn business_home_page_with(
    numbers: &YourNumbers,
    (times, too_many): (OpenCardsTimes, bool),
    (pool, inbox): (&[PoolNumber], &InboxSwitch),
    extras: &HomeExtras<'_>,
    csrf: &str,
) -> Result<String, askama::Error> {
    let chosen = times.times();
    let label = |t: OpenCardsTime| match t {
        OpenCardsTime::EightAm => "8 a.m.",
        OpenCardsTime::Noon => "Noon",
        OpenCardsTime::FivePm => "5 p.m.",
    };
    let google = ("google", "Google Business Profile link", extras.google);
    let yelp = ("yelp", "Yelp page link", extras.yelp);
    let view = HomeView {
        retry_only: extras.retry_only.is_some(),
        lines: number_lines(numbers),
        typical: (numbers.typical_quotes.iter())
            .map(|(trade, t)| (trade.as_str(), format!("{}.{}", t / 10, t % 10)))
            .collect(),
        boxes: (OpenCardsTime::ALL.into_iter())
            .map(|t| TimeBox {
                code: t.code(),
                label: label(t),
                checked: match extras.retry_only {
                    Some(codes) => codes.iter().any(|c| c == t.code()),
                    None => chosen.contains(&t),
                },
            })
            .collect(),
        too_many,
        csrf,
        card: pool.iter().map(|n| shown_number(n.as_str())).collect(),
        card_name: contact_card_name(),
        card_note: contact_card_note(),
        inbox,
        away: (extras.away_until).map(|d| d.strftime("%B %-d").to_string()),
        link_fields: [google, yelp],
        waiting: extras.waiting,
        link_error: extras.refused.map(|r| (refused_field(r), r.reason())),
    };
    view.render()
}

/// The form field a link refusal belongs to.
const fn refused_field(refusal: LinkRefusal) -> &'static str {
    use LinkRefusal::{DoesNotOpen, WrongSite};
    match refusal {
        WrongSite(ReviewSite::Google) | DoesNotOpen(ReviewSite::Google) => "google",
        WrongSite(ReviewSite::Yelp) | DoesNotOpen(ReviewSite::Yelp) => "yelp",
    }
}

/// Why [`save_home_links`] stored nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinksChangeError {
    /// Only the business's owner changes its public links.
    #[error("only the owner changes the review links")]
    Role,
    /// A link is not on its site's domain or did not open (BIZ-052).
    #[error("review link refused")]
    Refused(LinkRefusal),
    /// The store failed.
    #[error("review links store failed")]
    Database,
}

/// BIZ-052, SEC-041: checks `(google, yelp)` with `businesses::api::check_links`
/// (each optional, only on its own site's domain, and it must open through `opener`) and stores
/// them for `principal`'s business, owner only; a refused link stores nothing. It takes the pool, so
/// no connection is held while the two outside pages are opened.
///
/// # Errors
/// [`LinksChangeError`].
pub async fn save_home_links(
    pool: &PgPool,
    opener: &impl LinkOpener,
    principal: &BusinessPrincipal,
    (google, yelp): (Option<&str>, Option<&str>),
) -> Result<ReviewLinks, LinksChangeError> {
    if !principal.is_owner() {
        return Err(LinksChangeError::Role);
    }
    let links = (check_links(opener, google, yelp).await).map_err(LinksChangeError::Refused)?;
    let mut db = (pool.acquire().await).map_err(database_failure(LinksChangeError::Database))?;
    save_review_links(&mut db, principal.business, &links)
        .await
        .map_err(|_| LinksChangeError::Database)?;
    Ok(links)
}

/// CARD-022: stores the form's `codes` as `principal`'s own open-cards times. `Ok(None)`
/// for more than two times or an unknown value (nothing stored); the page shows the error.
///
/// # Errors
/// `laftly_businesses::api::BusinessesError` when the person is no longer on the team or the
/// database fails.
pub async fn save_open_cards_times(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    codes: &[String],
    now: Timestamp,
) -> Result<Option<OpenCardsTimes>, laftly_businesses::api::BusinessesError> {
    let parsed: Option<Vec<_>> = codes.iter().map(|c| OpenCardsTime::parse(c)).collect();
    let Some(times) = parsed.and_then(|p| OpenCardsTimes::new(&p)) else {
        return Ok(None);
    };
    let by = Acting {
        business: principal.business,
        member: principal.member,
    };
    set_open_cards_times(db, by, times, now).await?;
    Ok(Some(times))
}

/// The portal's contact-card download (BIZ-046); the done screen and the welcome email link here.
pub const CONTACT_CARD_ROUTE: &str = "/b/contact-card.vcf";
/// Where the "This inbox is shared" switch posts (SEC-027).
pub const SHARED_INBOX_ROUTE: &str = "/b/shared-inbox";

/// BIZ-046: the card's name, "<brand> homeowner calls".
#[must_use]
pub fn contact_card_name() -> String {
    format!("{} homeowner calls", brand().display_name())
}

/// BIZ-046: the line the card, the done screen and the portal carry.
#[must_use]
pub fn contact_card_note() -> String {
    let name = brand().display_name();
    format!(
        "Calls from these numbers are homeowners who chose your quote, calling on a {name} \
         masked number. {name} never calls you."
    )
}

/// A `+1` number as people write it (928-555-0100); any other number as stored.
fn shown_number(e164: &str) -> String {
    match e164.strip_prefix("+1") {
        Some(d) if d.len() == 10 && d.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{}-{}-{}", &d[..3], &d[3..6], &d[6..])
        }
        _ => e164.to_owned(),
    }
}

/// RFC 6350 text escaping for a vCard value.
fn vcard_text(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

/// The card's shape: `{name}`, `{numbers}` (one `TEL` line each) and `{note}` are filled in.
const CARD: &str = include_str!("../templates/contact_card.vcf");

/// BIZ-046, CALL-017: the "<brand> homeowner calls" vCard holding exactly the current
/// masked `pool` numbers, CRLF line ends; served at [`CONTACT_CARD_ROUTE`], so a pool change gives
/// an updated card. No business or homeowner number is ever on it. The template is plain text
/// with `{name}`, `{numbers}` and `{note}` slots (no HTML escaping applies to a vCard, SEC-011).
#[must_use]
pub fn contact_card(pool: &[PoolNumber]) -> String {
    let numbers: String = (pool.iter())
        .map(|n| format!("TEL;TYPE=VOICE:{}\n", n.as_str()))
        .collect();
    let card = (CARD.replace("{name}", &vcard_text(&contact_card_name())))
        .replace("{note}", &vcard_text(&contact_card_note()))
        .replace("{numbers}", &numbers);
    card.replace('\n', "\r\n")
}

/// Why the "This inbox is shared" switch did not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SharedInboxError {
    /// The person has no phone that gets texts; an email code would land in the shared inbox.
    #[error("link a phone that gets texts first")]
    NeedsTextPhone,
    /// No Verify code in the last 5 minutes (SEC-038).
    #[error("this change needs a fresh code")]
    NeedsCode,
    /// A database call failed.
    #[error("shared-inbox database call failed")]
    Database,
}

/// SEC-027: whether `member` marked their notice inbox "This inbox is shared".
///
/// # Errors
/// [`SharedInboxError::Database`].
pub async fn inbox_shared(db: &mut PgConnection, member: Uuid) -> Result<bool, SharedInboxError> {
    let shared = sqlx::query_scalar!(
        "SELECT shared FROM portals.shared_inbox WHERE member_id = $1",
        member
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(SharedInboxError::Database))?;
    Ok(shared.unwrap_or(false))
}

/// SEC-027, SEC-038: sets `principal`'s own "This inbox is shared" switch. Turning
/// it on needs a phone that gets texts (`code_to` is [`CodeTo::Phone`]); either way the person
/// must have passed a Verify code in the last 5 minutes ([`require_step_up`], checked before the
/// change is written).
///
/// # Errors
/// [`SharedInboxError`].
pub async fn set_inbox_shared(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    (shared, code_to): (bool, &CodeTo),
    now: Timestamp,
) -> Result<(), SharedInboxError> {
    if shared && !matches!(code_to, CodeTo::Phone(_)) {
        return Err(SharedInboxError::NeedsTextPhone);
    }
    let change = (SensitiveChange::SharedInbox, SHARED_INBOX_ROUTE);
    require_step_up(db, principal, change, now)
        .await
        .map_err(|e| match e {
            StepUpError::NeedsCode => SharedInboxError::NeedsCode,
            StepUpError::Database => SharedInboxError::Database,
        })?;
    sqlx::query!(
        "INSERT INTO portals.shared_inbox (member_id, business_id, shared, changed_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (member_id) \
         DO UPDATE SET shared = $3, changed_at = $4",
        principal.member,
        principal.business,
        shared,
        now.to_sqlx() as _,
    )
    .execute(db)
    .await
    .map_err(database_failure(SharedInboxError::Database))?;
    Ok(())
}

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
    date: String,
    what: &'static str,
    job: Option<Uuid>,
    cents: i64,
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
fn signed_money(cents: i64) -> String {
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
    statement_route: &'static str,
    totals: [(&'static str, String); 4],
    rows: Vec<BillingRow>,
    ask_route: String,
    methods: Vec<(String, &'a str)>,
    limit: Option<String>,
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
    date: String,
    what: &'static str,
    amount: String,
    /// For a row that charged the business: the job number and the "Ask about" link.
    ask: Option<(i64, String)>,
}

impl BillingRow {
    fn new(row: Row, numbers: &JobNumbers) -> Self {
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
    id: String,
    kind: String,
    date: String,
    until: String,
    reply: Option<String>,
    open: bool,
    action: String,
    error: Option<&'static str>,
    kept: String,
}

#[derive(Template)]
#[template(path = "business_complaints.html")]
struct ComplaintsView<'a> {
    rows: Vec<ComplaintRow>,
    summary: Option<&'static str>,
    summary_link: Option<String>,
    csrf: &'a str,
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
const fn refusal_words(error: ComplaintError) -> &'static str {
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

#[cfg(test)]
mod tests {
    use laftly_businesses::api::{
        BusinessesError, NewComplaint, add_owner, complaints, create, open_cards_times,
        record_complaint, record_session_step_up,
    };
    use laftly_payments::api::MoneyView;

    use super::*;

    type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

    /// TD-PICK-17 and TD-BIZ-11 page cases (BIZ-025): every panel number shows as given, fee per
    /// win is fees over confirms, and the typical quotes per trade show.
    #[test]
    fn td_pick_17_your_numbers_panel_shows_each_number() {
        let n = YourNumbers {
            cards: 12,
            cards_without_quote: 7,
            quotes: 5,
            picks: 3,
            confirms: 2,
            fees_cents: 10_000,
            lapsed_picks: 1,
            finished: (4, 2, 9),
            typical_quotes: vec![("Plumbing".to_owned(), 25)],
        };
        let off = InboxSwitch::default();
        let page = business_home_page(&n, (OpenCardsTimes::DEFAULT, false), (&[], &off), "t");
        let page = page.expect("page");
        for want in [
            "<dd>12</dd>",
            "<dd>7</dd>",
            "$100.00",
            "<dd>$50.00</dd>",
            "<dd>9</dd>",
        ] {
            assert!(page.contains(want), "{want}");
        }
        assert!(page.contains("Plumbing: 2.5"));
        assert!(page.contains(r#"value="5pm" checked"#), "5 p.m. by default");
        assert!(!page.contains("role=\"alert\""));
        let none = business_home_page(
            &YourNumbers::default(),
            (OpenCardsTimes::DEFAULT, true),
            (&[], &off),
            "t",
        );
        let none = none.expect("page");
        assert!(none.contains("None yet") && none.contains("<title>Error: "));
        assert!(none.contains(r#"aria-describedby="times-hint times-error""#));
        assert!(!page.contains("times-error"));
    }

    /// CARD-022: the person's own times are stored; more than two times or an unknown
    /// value stores nothing; a person not on the business's team is refused.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn card_022_save_open_cards_times_for_the_person_only(mut db: Db) {
        let at = Timestamp::from_second(1_790_000_000).expect("time");
        let business = create(&mut db, false, at).await.expect("business");
        let member = add_owner(&mut db, business, Uuid::from_u128(0xd1), at).await;
        let me = BusinessPrincipal {
            member: member.expect("owner"),
            business,
            owner: true,
            roles: (true, true),
            session: Uuid::new_v4(),
        };
        let codes = |c: &[&str]| c.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        for bad in [codes(&["8am", "noon", "5pm"]), codes(&["9am"])] {
            let none = save_open_cards_times(&mut db, &me, &bad, at).await;
            assert_eq!(none.expect("ok"), None, "{bad:?}");
        }
        let unchanged = open_cards_times(&mut db, me.member).await.expect("read");
        assert_eq!(unchanged, OpenCardsTimes::DEFAULT, "nothing stored");
        let saved = save_open_cards_times(&mut db, &me, &codes(&["noon"]), at).await;
        let noon = OpenCardsTimes::new(&[OpenCardsTime::Noon]).expect("one");
        assert_eq!(saved.expect("ok"), Some(noon));
        assert_eq!(open_cards_times(&mut db, me.member).await.expect("r"), noon);
        let stranger = BusinessPrincipal {
            member: Uuid::from_u128(0xd2),
            ..me
        };
        let refused = save_open_cards_times(&mut db, &stranger, &codes(&["8am"]), at).await;
        assert_eq!(refused, Err(BusinessesError::UnknownBusiness));
    }

    fn t(secs: i64) -> Timestamp {
        Timestamp::from_second(1_790_000_000 + secs).expect("time")
    }

    const LEDGER_JOB: Uuid = Uuid::from_u128(0x10b);

    /// A fake ledger: a free first win, a $75 fee refunded, a $25 credit, a $199 fee disputed (with
    /// the dispute fee on the dispute line) and one of Laftly's own processing fees.
    fn ledger() -> Statement {
        let job = LEDGER_JOB;
        let entries = [
            (EntryKind::FreeFirstWin, 0),
            (EntryKind::Charge, 7_500),
            (EntryKind::ProcessingFee, 248),
            (EntryKind::Refund, 7_500),
            (EntryKind::Credit, 2_500),
            (EntryKind::Charge, 19_900),
            (EntryKind::Dispute, 19_900 + DISPUTE_FEE_CENTS),
        ];
        let lines: Vec<_> = (entries.iter())
            .map(
                |&(kind, amount_cents)| laftly_payments::api::StatementLine {
                    kind,
                    job: Some(job),
                    amount_cents,
                    recorded_at: t(0),
                },
            )
            .collect();
        let totals = MoneyView::from_entries(entries).expect("ledger totals");
        Statement { lines, totals }
    }

    /// TD-BIZ-04 page case (BIZ-015): the totals and rows equal the
    /// ledger's business lines (a dispute without the dispute fee; money back shown negative), Ask
    /// Hava's own costs are left out, the cards show brand and last four, and no PDF is offered.
    #[test]
    fn td_biz_04_billing_page_equals_the_ledger() {
        let statement = ledger();
        let visa = PaymentMethod {
            brand: "visa".to_owned(),
            last4: "4242".to_owned(),
        };
        let page =
            billing_page(&statement, &[visa], Some(50_000), &JobNumbers::new()).expect("page");
        for want in [
            "<dd>$274.00</dd>",
            "<dd>1</dd>",
            "<dd>$75.00</dd>",
            "<dd>$25.00</dd>",
        ] {
            assert!(page.contains(want), "{want}");
        }
        assert!(page.contains("Visa card ending in 4242") && page.contains("$500.00"));
        assert!(page.contains(STATEMENT_ROUTE) && !page.to_lowercase().contains("pdf"));
        assert!(!page.contains("$2.48") && page.contains("<td>$199.00</td>"));
        assert!(page.contains("<td>-$75.00</td>") && page.contains("<td>-$25.00</td>"));
        assert!(page.contains("<td>-$199.00</td>") && page.contains("minus sign"));
    }

    /// TD-BIZ-04 CSV case (BIZ-015): one line per business row, money back to the
    /// business negative, so the amount column sums to what the business paid net.
    #[test]
    fn td_biz_04_csv_equals_the_ledger() {
        let (statement, job) = (ledger(), LEDGER_JOB);
        let csv = statement_csv(&statement);
        let rows: Vec<&str> = csv.lines().collect();
        assert_eq!(rows.len(), 7, "header and six business lines");
        assert_eq!(rows[0], "date,entry,job,amount");
        assert_eq!(
            rows[2],
            format!("2026-09-21,Introduction fee by job size,{job},75.00")
        );
        assert!(rows[3].starts_with("2026-09-21,Refund,") && rows[3].ends_with(",-75.00"));
        assert!(rows[4].ends_with(",-25.00") && rows[5].ends_with(",199.00"));
        assert!(rows[6].ends_with(",-199.00") && rows.iter().all(|r| r.split(',').count() == 4));
        let sum: f64 = (rows[1..].iter())
            .map(|r| {
                r.rsplit(',')
                    .next()
                    .and_then(|a| a.parse().ok())
                    .unwrap_or(f64::NAN)
            })
            .sum();
        assert!(
            (sum + 25.0).abs() < 0.001,
            "75 - 75 - 25 + 199 - 199 = -25, got {sum}"
        );
    }

    /// TD-BIZ-04 empty case (BIZ-015): an empty ledger shows no card, no limit and a header-only
    /// CSV; a negative amount keeps its sign.
    #[test]
    fn td_biz_04_empty_statement() {
        let empty = Statement {
            lines: Vec::new(),
            totals: MoneyView::default(),
        };
        let none = billing_page(&empty, &[], None, &JobNumbers::new()).expect("page");
        assert!(none.contains("No card saved.") && none.contains("haven't set a monthly limit"));
        assert_eq!(statement_csv(&empty), "date,entry,job,amount\n");
        assert_eq!(signed_money(-150), "-$1.50");
    }

    /// TD-BIZ-09 page case (BIZ-029): kind and date only, no job; the box is open at
    /// 4 days 23:59 and closed at exactly 5 days; a written reply shows; a refusal is summarized in
    /// its own words, linked and repeated by the box with the words kept only while the box shows.
    #[test]
    fn td_biz_09_complaint_shows_kind_and_date_and_a_five_day_box() {
        let job = Uuid::from_u128(0x10c);
        let c = complaint();
        let open_at = t(5 * 86_400 - 60);
        let open = complaints_page(std::slice::from_ref(&c), (open_at, None), "t").expect("page");
        assert!(open.contains("No show, Sep 21, 2026") && open.contains("<textarea"));
        assert!(!open.contains(&job.to_string()) && !open.contains("role=\"alert\""));
        let replied = Complaint {
            reply: Some("We came on Tuesday.".to_owned()),
            ..c
        };
        let page = complaints_page(&[replied], (open_at, None), "t").expect("page");
        assert!(page.contains("Your reply: We came on Tuesday.") && !page.contains("<textarea"));
        let none = complaints_page(&[], (open_at, None), "t").expect("page");
        assert!(none.contains("No complaints."));
        assert_eq!(kind_words(""), "");
        assert_eq!(kind_words("hvac_repair"), "HVAC repair");
        assert_eq!(kind_words("car_truck_and_rv"), "Car truck and RV");
    }

    /// A fake no-show complaint received at `t(0)`, not replied to.
    fn complaint() -> Complaint {
        Complaint {
            id: Uuid::from_u128(0xc1),
            kind: "no_show".to_owned(),
            received_at: t(0),
            reply_until: t(0) + laftly_businesses::api::REPLY_BOX,
            reply: None,
        }
    }

    /// TD-BIZ-09 refusal case (BIZ-029, A11Y-030): a closed box gets the closed message,
    /// no link and no field; too-long words get the field message, linked, repeated by the box,
    /// with the words kept; a failed save asks to send again.
    #[test]
    fn td_biz_09_a_refused_reply_says_why() {
        let (c, open_at) = (complaint(), t(5 * 86_400 - 60));
        let refused = |error, words| RefusedReply {
            complaint: c.id,
            error,
            words,
        };
        let closed = Some(refused(ComplaintError::Closed, "We came."));
        let shut = complaints_page(std::slice::from_ref(&c), (t(5 * 86_400), closed), "t");
        let shut = shut.expect("page");
        assert!(!shut.contains("<textarea") && shut.contains("reply box closed"));
        assert!(shut.contains("<title>Error: ") && !shut.contains("href=\"#reply-"));
        assert!(shut.contains("box for this complaint is closed") && !shut.contains("1,000 char"));
        assert!(!shut.contains("We came.") && !shut.contains("-error\""));
        let long = "x".repeat(1_001);
        let words = Some(refused(ComplaintError::BadReply, long.as_str()));
        let bad = complaints_page(std::slice::from_ref(&c), (open_at, words), "t").expect("page");
        let field = format!("reply-{}", c.id);
        assert!(bad.contains(&format!(
            "<a href=\"#{field}\">Write a reply of up to 1,000"
        )));
        assert!(bad.contains(&format!("<p id=\"{field}-error\">Error: Write a reply")));
        assert!(bad.contains(&format!("hint-{} {field}-error\" aria-invalid", c.id)));
        assert!(bad.contains(&format!(">\n{long}</textarea>")));
        assert!(bad.contains(&format!("action=\"/b/complaints/{}/reply\"", c.id)));
        let lost = Some(refused(ComplaintError::Database, "We came."));
        let again = complaints_page(std::slice::from_ref(&c), (open_at, lost), "t");
        assert!(again.expect("page").contains("Please send it again."));
        let other = RefusedReply {
            complaint: Uuid::from_u128(0xc2),
            ..refused(ComplaintError::Unknown, "We came.")
        };
        let gone = complaints_page(std::slice::from_ref(&c), (open_at, Some(other)), "t");
        let gone = gone.expect("page");
        assert!(gone.contains("<p>Your reply was not sent because") && !gone.contains("We came."));
        assert_eq!(
            refusal_words(ComplaintError::BoxOpen),
            refusal_words(ComplaintError::Closed)
        );
        assert_eq!(
            refusal_words(ComplaintError::Audit),
            refusal_words(ComplaintError::BadKind)
        );
    }

    async fn owner(db: &mut Db) -> (Acting, BusinessPrincipal) {
        let business = create(db, false, t(0)).await.expect("business");
        let member = add_owner(db, business, Uuid::from_u128(0xd1), t(0)).await;
        let member = member.expect("owner");
        let me = BusinessPrincipal {
            member,
            business,
            owner: true,
            roles: (true, true),
            session: Uuid::new_v4(),
        };
        (Acting { business, member }, me)
    }

    /// TD-SEC-17 billing cases (SEC-038, FEE-041): the fee limit and the card change need
    /// the role and a Verify code from the last 5 minutes: none is refused before `payments` is
    /// called, at 4 minutes `payments` decides (a 0 limit is its refusal), at 5:01 it is refused.
    /// A member without the billing role is refused on role even with no Verify code.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_sec_17_billing_changes_need_a_fresh_code(mut db: Db) {
        let (who, me) = owner(&mut db).await;
        let needs = Err(BillingChangeError::StepUp(StepUpError::NeedsCode));
        let none = change_fee_limit(&mut db, &me, Some(0), t(10)).await;
        assert_eq!(none, needs, "the gate refuses before payments sees the 0");
        let card = SavedCard::new("pm_fake1", "card", "visa", "4242").expect("card");
        assert_eq!(change_saved_card(&mut db, &me, &card, t(10)).await, needs);
        let cards_only = BusinessPrincipal {
            member: me.member,
            business: me.business,
            owner: false,
            roles: (true, false),
            session: me.session,
        };
        let no_role = Err(BillingChangeError::Role);
        let limit = change_fee_limit(&mut db, &cards_only, None, t(10)).await;
        assert_eq!(limit, no_role, "role before a step-up prompt");
        let saved = change_saved_card(&mut db, &cards_only, &card, t(10)).await;
        assert_eq!(saved, no_role, "role before a step-up prompt");
        let code = record_session_step_up(&mut db, who, me.session(), t(100));
        code.await.expect("code");
        let zero = change_fee_limit(&mut db, &me, Some(0), t(100 + 240)).await;
        assert_eq!(zero, Err(BillingChangeError::Payments), "payments reached");
        let ok = change_fee_limit(&mut db, &me, Some(9_000), t(100 + 240)).await;
        assert_eq!(ok, Ok(()));
        let late = change_fee_limit(&mut db, &me, Some(0), t(100 + 301)).await;
        assert_eq!(late, needs);
        let role = change_fee_limit(&mut db, &cards_only, None, t(120)).await;
        assert_eq!(role, Err(BillingChangeError::Role));
        let fresh = change_saved_card(&mut db, &me, &card, t(120)).await;
        assert_eq!(
            fresh,
            Err(BillingChangeError::Payments),
            "no Stripe customer"
        );
    }

    /// TD-BIZ-09 In case (BIZ-029): through `businesses::api`, a reply at 4 days 23:59 is
    /// accepted and shown; at exactly 5 days it is refused.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_biz_09_reply_through_the_portal(mut db: Db) {
        let (who, me) = owner(&mut db).await;
        let mut ids = Vec::new();
        for job in [0xa1, 0xa2] {
            let new = NewComplaint {
                business: who.business,
                job: Uuid::from_u128(job),
                kind: "no_show",
                words: "Nobody came.",
            };
            ids.push(record_complaint(&mut db, &new, t(0)).await.expect("in").id);
        }
        let first = reply_to_complaint(&mut db, &me, (ids[0], "We came."), t(5 * 86_400 - 60));
        assert_eq!(first.await, Ok(()));
        let late = reply_to_complaint(&mut db, &me, (ids[1], "We came."), t(5 * 86_400));
        assert_eq!(late.await, Err(ComplaintError::Closed));
        let list = complaints(&mut db, who.business).await.expect("list");
        let page = complaints_page(&list, (t(5 * 86_400), None), "t").expect("page");
        assert!(page.contains("Your reply: We came.") && !page.contains("Nobody came."));
    }
}
