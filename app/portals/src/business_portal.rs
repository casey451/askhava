//! The business portal's home, billing and complaints pages, and the fresh-code gate.
//!
//! `server::business_portal` serves them. What a page shows is read by the server or through
//! another crate's `api`, and written the same way.
//! Never break: a sensitive change checks the role, then [`require_step_up`], before anything is
//! stored; and no page here shows a homeowner's contact details.
//! Requirements: BIZ-015, BIZ-025, BIZ-029, BIZ-032, BIZ-044, BIZ-046, BIZ-052, CARD-022, FEE-041, SEC-027,
//! SEC-038, SEC-048, CALL-017, OPS-026.

use askama::Template;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::PoolNumber;
use laftly_businesses::api::{
    Complaint, ComplaintError, LinkOpener, LinkRefusal, OpenCardsTime, OpenCardsTimes, ReviewLinks,
    ReviewSite, check_links, has_fresh_step_up, reply, save_review_links, set_open_cards_times,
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

// The home page combines personal inbox settings with business-wide owner controls.

/// The home's "This inbox is shared" switch for the signed-in person (SEC-027).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InboxSwitch {
    /// Whether the person's notice inbox is marked shared now ([`inbox_shared`]).
    pub shared: bool,
    /// Whether the person has a phone that gets texts; without one the switch can't be turned on.
    pub text_phone: bool,
}

/// The portal home's path.
pub const BUSINESS_HOME_ROUTE: &str = "/b";
/// BIZ-044: where the owner changes the monthly email setting.
pub const MONTHLY_EMAIL_ROUTE: &str = "/b/missed-cards-email";
/// Where the open-cards times form posts.
pub const OPEN_CARDS_ROUTE: &str = "/b/open-cards";
/// Where the Google and Yelp links form posts (BIZ-052).
pub const REVIEW_LINKS_ROUTE: &str = "/b/review-links";

// [`require_step_up`] stands in front of every sensitive change. A live
// session alone is insufficient. The member must have passed a code in
// this session in the last five minutes. A refusal records one
// `authz_denied` event. The server then sends the member to the code
// page before they can try the change again.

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
    let by = principal.acting();
    // A code accepted in another browser belongs to another session. A failed read
    // must return a database error before we record a refusal against this member.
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

/// The signed-in member's home, including only the controls the server offers them.
#[derive(Template)]
#[template(path = "business_home.html")]
struct HomeView<'a> {
    lines: Vec<Line>,
    typical: Vec<(&'a str, String)>,
    boxes: Vec<TimeBox>,
    too_many: bool,
    retry_only: bool,
    monthly_email: Option<bool>,
    may_edit_job_types: bool,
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
    /// BIZ-049: the signed-in person may open the job type checklist.
    pub may_edit_job_types: bool,
    /// BIZ-044: the monthly email setting, visible only to the owner.
    pub monthly_email: Option<bool>,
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
        monthly_email: extras.monthly_email,
        may_edit_job_types: extras.may_edit_job_types,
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
    let mut db = pool
        .acquire()
        .await
        .map_err(database_failure(LinksChangeError::Database))?;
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
    let by = principal.acting();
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

mod billing;
pub(crate) use billing::kind_words;
pub use billing::{
    BILLING_ROUTE, BillingChangeError, COMPLAINT_REPLY_ROUTE, COMPLAINTS_ROUTE, JobNumbers,
    PaymentMethod, RefusedReply, STATEMENT_ROUTE, billing_page, change_fee_limit,
    change_saved_card, complaints_page, reply_to_complaint, statement_csv,
};

#[cfg(test)]
use billing::{refusal_words, signed_money};

#[cfg(test)]
mod tests;
