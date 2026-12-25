//! The email pipeline every sender uses (SEC-028, OPS-038, A11Y-034, SEC-018, SEC-037, D-491).
//!
//! [`queue_email`] renders one email inside `templates/email_layout.html` (the SEC-028 footer: the
//! why-line for its audience, "Manage email notices" and the LLC postal address; `lang` on the
//! root) and stores it once in `messaging.email_outbox` under a key derived from its template,
//! recipient and subject IDs. [`send_email`] sends a due row once: it holds a `Bulk` email (open
//! cards, missed cards, the weekly digest) while more than the limit's share of today's emails
//! went or are reserved (OPS-038), claims the row, reads a homeowner's address from the vault (a business's comes
//! from the caller), calls the provider outside any transaction and marks it sent with no body
//! left. A provider refusal for a sending limit (HTTP 429) is never dropped: the row waits for the
//! reset and the notice log shows it (`email_log`, BIZ-045). A module beside or below `messaging`
//! never calls the provider itself: it asks `messaging` through a `core.task` event (D-491).
//! Verified email-provider webhooks are stored once in event-time order, a complaint raises an
//! alert, and 24 hours of sends with no webhook raises another (SEC-050, SEC-051). The
//! homeowner's update channel (TXT-018) is read and written here too; an update email
//! (`Notice::Update`, `update_emails`) goes to her quote-page update address, and its hard
//! bounce sets the channel back to text (D-5442). PRIV-031's data-request link
//! (`Notice::DataRequestLink`, T816) goes only to that address while it is confirmed (D-5340).

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::IdempotencyKey;
use laftly_core::api::brand;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, EmailError, EmailLog};
use crate::templates::{Audience, Language};
use crate::update_emails::DataLinkKind;

mod delivery;
mod refusals;
mod webhooks;
mod wording;

pub use delivery::{
    CONVERSATION_TEMPLATES, EMAIL_ROW, EmailSent, EmailTo, REFUSED_ALERT, SETUP_ALERT, send_email,
    send_email_pooled,
};
pub(crate) use delivery::{
    EmailConnection, EmailPlan, EmailReply, homeowner_email, prepare_attempt, prepare_email,
    send_email_on,
};
pub(crate) use refusals::raise_missed;
pub use webhooks::{
    COMPLAINT_ALERT, EmailEvent, WEBHOOK_GRACE, WEBHOOKS_SILENT_ALERT, check_webhook_silence,
    email_status, receive_email_event,
};
pub(crate) use wording::footer_lines;
pub use wording::render;

/// The From of every email: `"<email_from_name>" <<email_from_address>>` from the brand file
/// (SEC-025, D-1932). It displays, so `format!("{FROM}")` and `FROM.to_string()` read it.
pub const FROM: Sender = Sender;

/// The type of [`FROM`]: the brand's one email sender, written when displayed (SEC-025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sender;

impl fmt::Display for Sender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let brand = brand();
        write!(
            f,
            "\"{}\" <{}>",
            brand.email_from_name(),
            brand.email_from_address()
        )
    }
}

/// A link on the brand's domain: displays as `https://<domain><path>`, so a constant of it reads in
/// `format!` like a string while the domain comes from the brand file (TXT-006, SEC-025, D-1932).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnDomain(pub &'static str);

impl fmt::Display for OnDomain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "https://{}{}", brand().domain(), self.0)
    }
}

/// The monitored help address every email replies to, `help@` the brand's domain; never a
/// no-reply address (SEC-025, D-1932).
#[must_use]
pub fn reply_to() -> String {
    format!("help@{}", brand().domain())
}

/// The brand's display name in `language`: the why-lines and the portal's name (WORD-001, D-1932).
pub(crate) fn display_name(language: Language) -> &'static str {
    match language {
        Language::En => brand().display_name(),
        Language::Es => brand().es().display_name(),
    }
}

/// The brand's short name in `language`: every subject opens `<short_name>:` (WORD-008, D-1932);
/// `picks`' emails open with it too.
pub fn short_name(language: Language) -> &'static str {
    match language {
        Language::En => brand().short_name(),
        Language::Es => brand().es().short_name(),
    }
}

/// The brand's legal name in `language`: the footer's entity before the postal address (SEC-028,
/// WORD-001, D-1932).
pub(crate) fn legal_name(language: Language) -> &'static str {
    match language {
        Language::En => brand().legal_name(),
        Language::Es => brand().es().legal_name(),
    }
}
/// The action every email's idempotency key is derived under (SEC-018).
pub const EMAIL_ACTION: &str = "email.send";

/// What kind of mailbox Laftly LLC's postal address is (SEC-028). There is no home-address kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxKind {
    /// A post office box ("PO Box" and its number in the line).
    PoBox,
    /// A registered private mailbox ("PMB" and its number in the line).
    PrivateMailbox,
}

/// Laftly LLC's checked postal address for the footer: never empty, and a P.O. box or private
/// mailbox, never a home address (SEC-028, TD-BIZ-26).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostalAddress(String);

impl PostalAddress {
    /// Checks `line` against `kind`: a `PoBox` line names a box, a `PrivateMailbox` line a PMB,
    /// each as whole words with its number; a bare `#` unit is a street address (SEC-028, L-2078).
    ///
    /// # Errors
    ///
    /// [`EmailError::PostalAddress`] for an empty line or one that is not that kind of mailbox.
    pub fn new(line: &str, kind: MailboxKind) -> Result<Self, EmailError> {
        let folded = line.trim().to_ascii_lowercase().replace('.', "");
        let words: Vec<&str> = folded
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
        let fits = match kind {
            MailboxKind::PoBox => words
                .windows(3)
                .any(|w| w[0] == "po" && w[1] == "box" && number(w[2])),
            MailboxKind::PrivateMailbox => {
                words.windows(2).any(|w| w[0] == "pmb" && number(w[1]))
                    || words
                        .iter()
                        .any(|w| w.strip_prefix("pmb").is_some_and(number))
            }
        };
        if fits {
            Ok(Self(line.trim().to_owned()))
        } else {
            Err(EmailError::PostalAddress)
        }
    }
}

/// Whether OPS-038 may hold an email above the daily limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailClass {
    /// Job cards, picks, reminders, codes, receipts, card-fix, release, help: always go.
    Notice,
    /// Open-cards emails (CARD-022), the monthly missed-cards email (BIZ-044) and the weekly digest
    /// (OPS-030): wait for the reset above the limit's share (OPS-038).
    Bulk,
}

/// What an email says; each has an English and a draft Spanish line (TXT-014, CON-028, TD-CON-28,
/// PICK-046).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice<'a> {
    /// An important text that failed 3 retries, its body as sent (TXT-014).
    TextFailed(&'a str),
    /// OPS-036, D-6594: the owner's screened reply, sent as its own email notice.
    OwnerReply {
        /// The exact words supplied by the owner.
        words: &'a str,
    },
    /// The confirmation of an opt-out recorded through any channel, never by text (CON-035).
    OptedOut,
    /// After an opt-out from a number with a live job, request `n` is still open (CON-028).
    StillOpen(i64),
    /// PICK-046's notice by email when she can't be texted (D-3579, D-3880): the lapsed business's
    /// public name and, while other quotes remain, her quote-page link; with none, the "we'll
    /// email you" line. No amount and no other business's contact.
    PickLapsed {
        /// The lapsed business's public name.
        business: &'a str,
        /// Her quote page, only when another pickable quote remains.
        quotes_link: Option<&'a str>,
    },
    /// CARD-022, D-1993: the open-cards email as `picks` composed it in the person's language,
    /// one paragraph per line, picks first; BIZ-038's "open it in your phone's browser" line is
    /// added here. Queued as [`EmailClass::Bulk`] (OPS-038).
    OpenCards {
        /// The subject `picks::api::open_cards_email` built.
        subject: &'a str,
        /// Its lines: each waiting pick, then each open card (trade, town, end, Quote link).
        lines: &'a [String],
    },
    /// TXT-018, SEC-028, CON-035, D-5340: a quote update she chose to get by email: the text's
    /// rendered words, her quote page, and while her update address is unconfirmed its single-use
    /// "Confirm this email" link; a line saying how to stop update emails follows.
    Update {
        /// The update text's words as rendered.
        words: &'a str,
        /// Her quote page, which holds the "Get updates by text only" control (an update naming
        /// no quote page is never emailed, D-5562).
        quote_link: &'a str,
        /// Her quote page with T729's confirm token, only while the address is unconfirmed.
        confirm_link: Option<&'a str>,
    },
    /// BIZ-044, D-331, D-1994: the monthly missed-cards account email to the owner, its one line
    /// as `picks::api::missed_cards_line` built it in the owner's language (the counts, the inbox
    /// steps link and the backup-address link); the subject names the counts. Queued as
    /// [`EmailClass::Bulk`] (OPS-038).
    MissedCards {
        /// The line `missed_cards_line` built.
        line: &'a str,
        /// Cards that ended without a quote last month.
        missed: u32,
        /// Cards got last month.
        got: u32,
    },
    /// PRIV-031, TXT-018, SEC-028, D-5339: the single-use link that confirms her own delete or
    /// copy request, sent only to her confirmed update address; it carries no code.
    DataRequestLink {
        /// Which request the link confirms.
        kind: DataLinkKind,
        /// The absolute single-use link `portals` built.
        link: &'a str,
    },
}

/// Who an email goes to: the opaque ID (a vault contact or a business address), the audience the
/// why-line names, the person's language and their portal link (SEC-028, BIZ-018).
#[derive(Debug, Clone, Copy)]
pub struct Recipient<'a> {
    /// The vault contact or business address ID, never the address.
    pub id: Uuid,
    /// Homeowner or business.
    pub audience: Audience,
    /// The language the caller chose for this person (TXT-039, BIZ-018).
    pub language: Language,
    /// The person's portal page, the "Manage email notices" link.
    pub manage_url: &'a str,
}

/// One email to queue: its template ID, the record IDs it is about, its class and what it says.
#[derive(Debug, Clone, Copy)]
pub struct NewEmail<'a> {
    /// The email's template ID; with the recipient and subject IDs it makes the key.
    pub template_id: &'a str,
    /// The record IDs the email identifies.
    pub subject: &'a [Uuid],
    /// Whether OPS-038 may hold it.
    pub class: EmailClass,
    /// What it says.
    pub notice: Notice<'a>,
}

/// A rendered email: subject, HTML and plain-text parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The subject line, stating the fact.
    pub subject: String,
    /// The HTML part, `email_layout.html` with `lang` set (A11Y-034).
    pub html: String,
    /// The plain-text part.
    pub plain: String,
}

/// Renders and queues `email` to `to` once at `now` (SEC-018, SEC-028); returns the row ID and
/// whether this call created it.
///
/// # Errors
///
/// [`EmailError::Template`] or [`EmailError::Database`].
pub async fn queue_email(
    db: &mut PgConnection,
    (secret, postal): (&SecretString, &PostalAddress),
    to: &Recipient<'_>,
    email: &NewEmail<'_>,
    now: Timestamp,
) -> Result<(Uuid, bool), EmailError> {
    let rendered = render(postal, to, email.notice)?;
    let ids = (email.template_id, to.id, email.subject);
    let key = email_key(secret, ids);
    let kind = audience_kind(to.audience);
    let bulk = email.class == EmailClass::Bulk;
    models::insert_email(db, (key.as_str(), ids, kind, bulk), &rendered, now).await
}

/// The key of an email: [`EMAIL_ACTION`] over its template, recipient and sorted subject IDs, no
/// personal data (SEC-018).
fn email_key(
    secret: &SecretString,
    (template, to, subject): (&str, Uuid, &[Uuid]),
) -> IdempotencyKey {
    let mut sorted = subject.to_vec();
    sorted.sort_unstable();
    let ids: Vec<String> = [template.to_owned(), to.to_string()]
        .into_iter()
        .chain(sorted.iter().map(Uuid::to_string))
        .collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    IdempotencyKey::derive(secret, EMAIL_ACTION, &ids)
}

/// The stored recipient kind of an audience.
pub(crate) fn audience_kind(audience: Audience) -> &'static str {
    match audience {
        Audience::Homeowner => "homeowner",
        Audience::Business => "business",
    }
}

/// The provider's daily sending limit and the share above which `Bulk` emails wait (OPS-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyLimit {
    per_day: u32,
    hold_above_percent: u8,
}

impl DailyLimit {
    /// A limit of `per_day` emails (100 on the free plan) holding bulk email above
    /// `hold_above_percent` of it (90, a setting, OPS-038).
    ///
    /// # Errors
    ///
    /// [`EmailError::Limit`] for a zero limit or a share outside 1 to 100.
    pub fn new(per_day: u32, hold_above_percent: u8) -> Result<Self, EmailError> {
        if per_day == 0 || !(1..=100).contains(&hold_above_percent) {
            return Err(EmailError::Limit);
        }
        Ok(Self {
            per_day,
            hold_above_percent,
        })
    }

    /// Whether, with `sent_today` sent, a bulk email waits: more than the share went (OPS-038).
    #[must_use]
    pub fn holds_bulk(self, sent_today: i64) -> bool {
        sent_today * 100 > i64::from(self.per_day) * i64::from(self.hold_above_percent)
    }
}

/// When the provider's daily count resets: the next midnight UTC after `now` (OPS-038, D-1379).
#[must_use]
pub fn next_reset(now: Timestamp) -> Timestamp {
    day_start(now) + SignedDuration::from_hours(24)
}

/// The midnight UTC that began `now`'s sending day.
fn day_start(now: Timestamp) -> Timestamp {
    let secs = now.as_second().div_euclid(86_400) * 86_400;
    Timestamp::from_second(secs).unwrap_or(now)
}

/// Email row `id`'s notice-log state: queued time, sent time, and what it waits for until when
/// (BIZ-045, OPS-038).
///
/// # Errors
///
/// [`EmailError::NotFound`] or [`EmailError::Database`].
pub async fn email_log(db: &mut PgConnection, id: Uuid) -> Result<EmailLog, EmailError> {
    models::email_row(db, id).await?.ok_or(EmailError::NotFound)
}

/// How a homeowner gets quote updates (TXT-018); no choice stored means text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateChannel {
    /// By text, the default.
    Text,
    /// By email instead.
    Email,
    /// By text and email.
    Both,
}

impl UpdateChannel {
    /// The stored name.
    fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Email => "email",
            Self::Both => "both",
        }
    }
}

/// Homeowner `contact`'s update channel (TXT-018): text unless she chose otherwise.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn update_channel(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<UpdateChannel, EmailError> {
    Ok(
        match models::update_channel(db, contact).await?.as_deref() {
            Some("email") => UpdateChannel::Email,
            Some("both") => UpdateChannel::Both,
            _ => UpdateChannel::Text,
        },
    )
}

/// Stores homeowner `contact`'s update channel at `now` (TXT-018; the quote-page control is T095's).
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn set_update_channel(
    db: &mut PgConnection,
    contact: Uuid,
    channel: UpdateChannel,
    now: Timestamp,
) -> Result<(), EmailError> {
    models::put_update_channel(db, contact, channel.as_str(), now).await
}
