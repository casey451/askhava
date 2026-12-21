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

use askama::Template;
use askhava_adapters::api::{
    AdapterError, Email, EmailAdapter, IdempotencyKey, VerifiedWebhook, WebhookVendor,
};
use askhava_core::api::brand;
use askhava_ops::api::{NewAlert, Severity, raise_alert, raise_kind_once};
use askhava_privacy::api::{
    ConversationAddress, Field, Purpose, Reader, Vault, VaultError, read_contact,
    read_conversation_for_send, read_update_address,
};
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool, Postgres, pool::PoolConnection};

use crate::models::{self, EmailError, EmailLog};
use crate::rules::CONFIRMATION_TEMPLATE;
use crate::templates::{Audience, Language, Registry};
use crate::update_emails::{DATA_REQUEST_TEMPLATE, DataLinkKind, bounced, is_update_email};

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
/// How long a provider limit refusal waits while today's count is still under the daily limit.
const PROVIDER_PAUSE: SignedDuration = SignedDuration::from_mins(1);

/// What kind of mailbox Ask Hava LLC's postal address is (SEC-028). There is no home-address kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxKind {
    /// A post office box ("PO Box" and its number in the line).
    PoBox,
    /// A registered private mailbox ("PMB" and its number in the line).
    PrivateMailbox,
}

/// Ask Hava LLC's checked postal address for the footer: never empty, and a P.O. box or private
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

/// `templates/email_layout.html`, which every email extends (SEC-028, D-491), with one paragraph
/// per line of the message: one for every notice but the open-cards list (CARD-022).
#[derive(Template)]
#[template(
    source = "{% extends \"email_layout.html\" %}{% block content %}\n{% for line in lines %}<p>{{ line }}</p>\n{% endfor %}{% endblock %}",
    ext = "html"
)]
struct Layout<'a> {
    lang: &'a str,
    subject: &'a str,
    lines: Vec<&'a str>,
    why: &'a str,
    manage_url: &'a str,
    manage_label: &'a str,
    legal: &'a str,
    postal: &'a str,
}

/// The SEC-028 why-line, naming the brand's display name (D-1932), and the "Manage email notices"
/// label for an audience and language.
pub(crate) fn footer_lines(audience: Audience, language: Language) -> (String, &'static str) {
    let name = display_name(language);
    match (language, audience) {
        (Language::En, Audience::Business) => (
            format!(
                "You get these emails because your business signed up for job requests from {name}."
            ),
            "Manage email notices",
        ),
        (Language::En, Audience::Homeowner) => (
            format!("You get these emails because you asked {name} for quotes."),
            "Manage email notices",
        ),
        (Language::Es, Audience::Business) => (
            format!(
                "Recibe estos correos porque su negocio se inscribió para recibir solicitudes de trabajo de {name}."
            ),
            "Administrar avisos por correo",
        ),
        (Language::Es, Audience::Homeowner) => (
            format!("Recibe estos correos porque pidió cotizaciones a {name}."),
            "Administrar avisos por correo",
        ),
    }
}

/// The subject and message of `notice` for `to` (TXT-014, CON-028); the opt-out confirmation is
/// the CON-009 text itself, `opt_out_confirmation` in the person's language (CON-035).
fn notice_lines(notice: Notice<'_>, to: &Recipient<'_>) -> Result<(String, String), EmailError> {
    let es = to.language == Language::Es;
    let short = short_name(to.language);
    Ok(match notice {
        Notice::TextFailed(text) => text_failed_lines(text, to),
        Notice::OwnerReply { words } => owner_reply_lines(words, short, to.language),
        Notice::OptedOut => {
            let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
            let text = registry
                .render(CONFIRMATION_TEMPLATE, to.language, true, &[])
                .map_err(|_| EmailError::Template)?;
            let subject = if es {
                format!("{short}: Ya no recibirá mensajes de texto")
            } else {
                format!("{short}: You're unsubscribed from texts")
            };
            (subject, text.body)
        }
        Notice::StillOpen(n) if es => (
            format!("{short}: La solicitud {n} sigue abierta"),
            format!("Su solicitud {n} sigue abierta. Ciérrela en su página de cotizaciones."),
        ),
        Notice::StillOpen(n) => (
            format!("{short}: Request {n} is still open"),
            format!("Your request {n} is still open. Close it on your quote page."),
        ),
        Notice::PickLapsed {
            business,
            quotes_link,
        } => pick_lapsed_lines(business, quotes_link, to.language),
        Notice::OpenCards { subject, lines } => (
            subject.to_owned(),
            format!("{}\n{}", lines.join("\n"), browser_line(to.language)),
        ),
        Notice::Update {
            words,
            quote_link,
            confirm_link,
        } => update_lines(words, (quote_link, confirm_link), to),
        Notice::DataRequestLink { kind, link } => data_request_lines(kind, link, to.language),
        Notice::MissedCards { line, missed, got } if es => (
            format!(
                "{short}: {missed} de sus {got} solicitudes de trabajo se cerraron antes de que cotizara"
            ),
            line.to_owned(),
        ),
        Notice::MissedCards { line, missed, got } => (
            format!("{short}: {missed} of your {got} job requests closed before you quoted"),
            line.to_owned(),
        ),
    })
}

/// OPS-036, D-6594, A11Y-034: the subject and body of the owner's reply email in her language;
/// the English body is exactly "Reply from the <short name> owner: <words>", the Spanish one
/// uses `portals::owner_help::reply_body`'s opening (draft, TXT-003); the words go out as typed.
fn owner_reply_lines(words: &str, short: &str, language: Language) -> (String, String) {
    match language {
        Language::En => (
            format!("{short}: The owner wrote back to you"),
            format!("Reply from the {short} owner: {words}"),
        ),
        Language::Es => (
            format!("{short}: El dueño le respondió"),
            format!("Respuesta del dueño de {short}: {words}"),
        ),
    }
}

/// PRIV-031, TXT-018, TXT-003, D-5339: the subject and lines of the data-request link email:
/// which request, the link, that it works once and runs out in 15 minutes, that she can ignore
/// it if she did not ask and that nothing happens unless it is opened. The Spanish lines are drafts for native-speaker review (TXT-003).
fn data_request_lines(kind: DataLinkKind, link: &str, language: Language) -> (String, String) {
    let which = match (language, kind) {
        (Language::En, DataLinkKind::Copy) => "You asked for a copy of your data.",
        (Language::En, DataLinkKind::Delete) => "You asked us to delete your data.",
        (Language::Es, DataLinkKind::Copy) => "Usted pidió una copia de sus datos.",
        (Language::Es, DataLinkKind::Delete) => "Usted nos pidió borrar sus datos.",
    };
    let (subject, open, once) = match language {
        Language::En => (
            "Confirm your data request",
            "To confirm, open this link:",
            "The link works once and runs out in 15 minutes. If you didn't ask, just ignore this email. Nothing happens unless the link is opened.",
        ),
        Language::Es => (
            "Confirme su solicitud de datos",
            "Para confirmar, abra este enlace:",
            "El enlace sirve una sola vez y vence en 15 minutos. Si no lo pidió, puede ignorar este correo. No pasará nada si no se abre el enlace.",
        ),
    };
    (
        subject.to_owned(),
        format!("{which} {open}\n{link}\n{once}"),
    )
}

/// TXT-018, SEC-028, CON-035, D-5340: the subject and lines of an update email: her words, her
/// quote page, the confirm link while unconfirmed, then how to stop update emails on her quote
/// page, whose "Get updates by text only" sets the one channel.
fn update_lines(
    words: &str,
    (page, confirm): (&str, Option<&str>),
    to: &Recipient<'_>,
) -> (String, String) {
    let short = short_name(to.language);
    let es = to.language == Language::Es;
    let mut lines = vec![words.to_owned()];
    lines.push(if es {
        format!("Su página de cotizaciones: {page}")
    } else {
        format!("Your quote page: {page}")
    });
    if let Some(confirm) = confirm {
        lines.push(if es {
            format!("Confirme este correo: {confirm}")
        } else {
            format!("Confirm this email: {confirm}")
        });
    }
    lines.push(if es {
        format!("Para dejar de recibir estos correos, elija recibir avisos solo por texto: {page}")
    } else {
        format!("To stop update emails, choose updates by text only: {page}")
    });
    let subject = if es {
        format!("{short}: Actualización de su solicitud")
    } else {
        format!("{short}: An update on your request")
    };
    (subject, lines.join("\n"))
}

/// BIZ-038: the line every email with action links carries, in the person's language.
fn browser_line(language: Language) -> &'static str {
    match language {
        Language::En => {
            "If a link asks you to sign in, open it in your phone's browser (tap ⋯, then Open in browser)."
        }
        Language::Es => {
            "Si un enlace le pide iniciar sesión, ábralo en el navegador de su teléfono (toque ⋯ y luego Abrir en el navegador)."
        }
    }
}

/// PICK-046, D-3880: the subject and message of the lapsed-pick email, PICK-046's text with
/// "email" for "text": her quote-page link while other quotes remain, else the wait-or-call line.
fn pick_lapsed_lines(business: &str, link: Option<&str>, language: Language) -> (String, String) {
    let short = short_name(language);
    match (language, link) {
        (Language::En, Some(link)) => (
            format!("{short}: {business} couldn't take it this time"),
            format!(
                "{business} couldn't take it this time. You still have other quotes. You can pick another one on your quote page: {link}"
            ),
        ),
        (Language::En, None) => (
            format!("{short}: {business} couldn't take it this time"),
            format!(
                "{business} couldn't take it this time. We'll email you when another quote comes in. If it can't wait, it's fine to call a company you know."
            ),
        ),
        (Language::Es, Some(link)) => (
            format!("{short}: {business} no pudo tomarlo esta vez"),
            format!(
                "{business} no pudo tomarlo esta vez. Todavía tiene otras cotizaciones. Puede elegir otra en su página de cotizaciones: {link}"
            ),
        ),
        (Language::Es, None) => (
            format!("{short}: {business} no pudo tomarlo esta vez"),
            format!(
                "{business} no pudo tomarlo esta vez. Le avisaremos por correo cuando llegue otra cotización. Si no puede esperar, puede llamar a una compañía que conozca."
            ),
        ),
    }
}

/// The subject and message of a failed important text sent by email, pointing to where the
/// portal shows it: the homeowner's quote page or the business portal (TXT-014).
fn text_failed_lines(text: &str, to: &Recipient<'_>) -> (String, String) {
    let (name, short) = (display_name(to.language), short_name(to.language));
    let page = match (to.language, to.audience) {
        (Language::En, Audience::Homeowner) => "You can also see it on your quote page.".to_owned(),
        (Language::En, Audience::Business) => format!("You can also see it in your {name} portal."),
        (Language::Es, Audience::Homeowner) => {
            "También puede verlo en su página de cotizaciones.".to_owned()
        }
        (Language::Es, Audience::Business) => {
            format!("También puede verlo en su portal de {name}.")
        }
    };
    match to.language {
        Language::En => (
            format!("{short}: A text to you didn't go through"),
            format!("This text to you didn't go through, so here it is by email: {text} {page}"),
        ),
        Language::Es => (
            format!("{short}: No le llegó un mensaje de texto"),
            format!(
                "Este mensaje de texto no le llegó, así que se lo enviamos por correo: {text} {page}"
            ),
        ),
    }
}

/// Renders `notice` for `to` inside the layout, with the SEC-028 footer and `postal` (SEC-028,
/// A11Y-034); the plain-text part carries the same lines.
///
/// # Errors
///
/// [`EmailError::Template`] if the layout fails to render.
pub fn render(
    postal: &PostalAddress,
    to: &Recipient<'_>,
    notice: Notice<'_>,
) -> Result<Rendered, EmailError> {
    let (subject, message) = notice_lines(notice, to)?;
    let (why, manage_label) = footer_lines(to.audience, to.language);
    let lang = match to.language {
        Language::En => "en",
        Language::Es => "es",
    };
    let lines = match notice {
        Notice::OpenCards { .. } | Notice::Update { .. } | Notice::DataRequestLink { .. } => {
            message.lines().collect()
        }
        _ => vec![message.as_str()],
    };
    let layout = Layout {
        lang,
        subject: &subject,
        lines,
        why: &why,
        manage_url: to.manage_url,
        manage_label,
        legal: legal_name(to.language),
        postal: &postal.0,
    };
    let html = layout.render().map_err(|_| EmailError::Template)?;
    let plain = format!(
        "{message}\n\n--\n{why}\n{manage_label}: {}\n{}, {}\n",
        to.manage_url,
        legal_name(to.language),
        postal.0
    );
    Ok(Rendered {
        subject,
        html,
        plain,
    })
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

/// PICK-030, D-050, D-6793: the opted-out pick emails (the Terms-line email and the pick
/// confirmation, T578), sent only to her conversation address
/// (`privacy::api::read_conversation_for_send`), never to `privacy.contact.email`.
pub const CONVERSATION_TEMPLATES: [&str; 2] =
    ["opted_out_pick_terms_email", "opted_out_pick_done_email"];

/// Where an email goes, resolved at send time; it must name the kind it was queued for.
#[derive(Clone, Copy)]
pub enum EmailTo<'a> {
    /// A homeowner: her address is read from the vault under `messaging`'s send grant.
    Homeowner(&'a Vault),
    /// A business sign-in address, given by the caller from `businesses`.
    Business(&'a str),
}

/// What [`send_email`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmailSent {
    /// The provider took it; its email ID.
    Sent(String),
    /// It waits until then: the daily-limit share (OPS-038), a provider limit refusal, or an
    /// earlier wait not yet over.
    Waiting(Timestamp),
    /// It was already sent; the provider is not called again.
    AlreadySent,
}

/// Sends email row `id` to `to` at `now` once, under the key re-derived from its stored IDs
/// (SEC-018, OPS-038, SEC-037). No transaction is open during the provider call.
///
/// # Errors
///
/// [`EmailError::NotFound`], [`EmailError::RecipientKind`], [`EmailError::NoAddress`] (none on
/// file), [`EmailError::AddressUnread`] (the vault read failed, D-7412), [`EmailError::Refused`] (a 400 or 422: the row is `dropped` with one alert, D-4327),
/// [`EmailError::Provider`] (a resend carries the same key) or
/// [`EmailError::Database`].
pub async fn send_email(
    db: &mut PgConnection,
    (secret, provider, limit): (&SecretString, &impl EmailAdapter, DailyLimit),
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    send_email_on(
        EmailConnection::Borrowed(db),
        (secret, provider, limit),
        id,
        to,
        now,
    )
    .await
}

/// An owned checkout can be returned between the committed claim and its completion.
/// Existing senders with caller-owned connections retain their original contract.
pub(crate) enum EmailConnection<'a> {
    Borrowed(&'a mut PgConnection),
    Pooled(&'a PgPool, PoolConnection<Postgres>),
}

impl EmailConnection<'_> {
    pub(crate) fn db(&mut self) -> &mut PgConnection {
        match self {
            Self::Borrowed(db) => db,
            Self::Pooled(_, db) => db,
        }
    }
}

/// Both paths share the daily reservation, lease and provider response handling.
pub(crate) async fn send_email_on(
    mut connection: EmailConnection<'_>,
    (secret, provider, limit): (&SecretString, &impl EmailAdapter, DailyLimit),
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    let plan = prepare_email(connection.db(), secret, limit, id, to, now).await?;
    let mail = match plan {
        EmailPlan::Done(result) => return Ok(result),
        EmailPlan::Send(mail) => mail,
    };
    match connection {
        EmailConnection::Borrowed(db) => mail.deliver(provider).await.record(db).await,
        EmailConnection::Pooled(pool, db) => {
            drop(db);
            let reply = mail.deliver(provider).await;
            let mut fresh = pool.acquire().await.map_err(|_| EmailError::Database)?;
            reply.record(&mut fresh).await
        }
    }
}

/// The High alert raised once per row the provider refused (a 400 or 422, D-4327).
pub const REFUSED_ALERT: &str = "messaging.email_refused";
/// The High alert a 401, 403 or 404 opens once while open: a key or domain fault (D-4327).
pub const SETUP_ALERT: &str = "messaging.email_provider_setup";
/// The subject kind of an alert about one email row; it names the row ID only (PRIV-016).
pub const EMAIL_ROW: &str = "messaging.email_outbox";

/// What the provider's `answer` on row `id` means (SEC-018, OPS-038, D-4327): sent; a 429 holds
/// it (until the reset when the day is `full`); a 400 or 422 drops it with one alert; a 401, 403
/// or 404 opens one setup alert; any other answer has an unknown outcome and records the lease's
/// start in `first_unsure_at`. Only an unknown outcome remains reserved for retry.
async fn provider_answer(
    db: &mut PgConnection,
    (id, pending): (Uuid, &mut Option<DeliveryAlert>),
    answer: Result<String, AdapterError>,
    full: bool,
    (now, lease_start): (Timestamp, Timestamp),
) -> Result<EmailSent, EmailError> {
    let status = match answer {
        Ok(provider_id) => {
            models::mark_email_sent(db, id, &provider_id, now).await?;
            return Ok(EmailSent::Sent(provider_id));
        }
        Err(AdapterError::Vendor { status, .. }) => Some(status),
        Err(_) => None,
    };
    match status {
        Some(429) => {
            let until = if full {
                next_reset(now)
            } else {
                now + PROVIDER_PAUSE
            };
            models::hold_email(db, id, until, "provider_limit").await?;
            Ok(EmailSent::Waiting(until))
        }
        Some(400 | 422) => {
            if models::drop_email(db, id).await? {
                let subject = Some((EMAIL_ROW, id));
                let alert = NewAlert {
                    kind: REFUSED_ALERT,
                    severity: Severity::High,
                    subject,
                };
                // L-2134: commit a definitive refusal before attempting its
                // alert. A failed alert must never put this email back in play.
                *pending = Some(DeliveryAlert::Refused(alert));
            }
            Err(EmailError::Refused)
        }
        Some(401 | 403 | 404) => {
            models::cancel_admission(db, id, lease_start).await?;
            // This setup failure is a known non-delivery even if the
            // alert cannot be stored. Do not reserve uncertain usage.
            *pending = Some(DeliveryAlert::Setup);
            Err(EmailError::Provider)
        }
        _ => {
            models::mark_unsure(db, id, lease_start).await?;
            Err(EmailError::Provider)
        }
    }
}

/// The stored kind a send destination must match.
fn send_kind(to: EmailTo<'_>) -> &'static str {
    match to {
        EmailTo::Homeowner(_) => "homeowner",
        EmailTo::Business(_) => "business",
    }
}

/// Why row `id` was not claimed: sent already, still waiting, or a bulk email OPS-038 now holds
/// until the reset.
async fn waiting_or_sent(
    db: &mut PgConnection,
    id: Uuid,
    hold: bool,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    let row = models::email_row(db, id)
        .await?
        .ok_or(EmailError::NotFound)?;
    if row.sent_at.is_some() {
        return Ok(EmailSent::AlreadySent);
    }
    if row.not_before > now {
        return Ok(EmailSent::Waiting(row.not_before));
    }
    if row.bulk && hold {
        let until = next_reset(now);
        models::hold_email(db, id, until, "daily_limit").await?;
        return Ok(EmailSent::Waiting(until));
    }
    Err(EmailError::RecipientKind)
}

/// The address to send to: a homeowner's from the vault (PRIV-004), her quote-page update
/// address for an update email and never for anything else (TXT-018, PICK-029; a bounced one, or
/// one whose row is not in the email's subject IDs because she replaced the address, is none and
/// the email is dropped), PRIV-031's data-request link only to that address while confirmed
/// (D-5340, D-5670; a new address clears `confirmed_at`), an opted-out pick email only to her
/// conversation address (PICK-030, D-050, D-6793: none drops it, never the contact email), a
/// business's as given.
async fn email_address(
    db: &mut PgConnection,
    to: EmailTo<'_>,
    claim: &models::ClaimedEmail,
) -> Result<SecretString, EmailError> {
    match to {
        EmailTo::Business(address) => Ok(SecretString::from(address.to_owned())),
        EmailTo::Homeowner(vault) if claim.template_id == DATA_REQUEST_TEMPLATE => {
            read_update_address(db, vault, claim.recipient)
                .await
                .map_err(address_unread)?
                .filter(|u| u.status.confirmed)
                .map(|u| u.address)
                .ok_or(EmailError::NoAddress)
        }
        EmailTo::Homeowner(vault) if is_update_email(&claim.template_id) => {
            read_update_address(db, vault, claim.recipient)
                .await
                .map_err(address_unread)?
                .filter(|u| !u.status.bounced && claim.subject.contains(&u.status.row))
                .map(|u| u.address)
                .ok_or(EmailError::NoAddress)
        }
        EmailTo::Homeowner(vault)
            if CONVERSATION_TEMPLATES.contains(&claim.template_id.as_str()) =>
        {
            read_conversation_for_send(db, vault, claim.recipient)
                .await
                .map_err(address_unread)?
                .map(ConversationAddress::into_secret)
                .ok_or(EmailError::NoAddress)
        }
        EmailTo::Homeowner(vault) => homeowner_email(db, vault, claim.recipient)
            .await?
            .ok_or(EmailError::NoAddress),
    }
}

/// Homeowner `contact`'s email on file, if any, read under `messaging`'s send grant (PRIV-004).
pub(crate) async fn homeowner_email(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<Option<SecretString>, EmailError> {
    read_contact(
        db,
        vault,
        (Reader::Messaging, Purpose::Send),
        contact,
        &[Field::Email],
    )
    .await
    .map(|c| c.email)
    .map_err(address_unread)
}

/// D-7412 (L-2121, L-2128): what a failed vault read of a homeowner's address means for the send.
/// Only a contact that does not exist has no address ([`EmailError::NoAddress`], dropped by the
/// drain, D-3889); every other failure says nothing about the address and may pass (the database,
/// the audit write, a key that does not open the value), so it is [`EmailError::AddressUnread`],
/// which the drain backs off until the row's 72-hour expiry alert.
fn address_unread(error: VaultError) -> EmailError {
    match error {
        VaultError::NotFound => EmailError::NoAddress,
        _ => EmailError::AddressUnread,
    }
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

/// The ops alert kind raised for every provider spam complaint (SEC-050).
pub const COMPLAINT_ALERT: &str = "messaging.email_complaint";
/// The ops alert kind raised when emails were sent but no webhook came for 24 hours (SEC-051).
pub const WEBHOOKS_SILENT_ALERT: &str = "messaging.email_webhooks_silent";
/// The `messaging.webhook_event` source of an email-provider event (SEC-051).
const RESEND_SOURCE: &str = "resend";

/// What [`receive_email_event`] did with a verified provider webhook (SEC-051).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailEvent {
    /// Stored for the first time; acknowledge it.
    Recorded,
    /// Its message ID was stored before; acknowledge it and change nothing.
    Repeat,
    /// A well-formed event that is not about an email (not `email.*`, such as `contact.created`
    /// or `domain.updated`); acknowledge it and store nothing, so it is not sent again.
    Ignored,
}

/// The fields read from a Resend event body.
#[derive(serde::Deserialize)]
struct ResendEvent {
    #[serde(rename = "type")]
    kind: String,
    created_at: String,
    data: ResendData,
}

/// The email a Resend event is about; empty when the event has none (a `contact.*` or
/// `domain.*` event).
#[derive(serde::Deserialize)]
struct ResendData {
    #[serde(default)]
    email_id: String,
}

/// Stores one verified email-provider webhook at `now` (SEC-050, SEC-051): deduplicated by its
/// Svix message ID and stored with the provider's event time in one transaction, so `Ok` (and
/// only `Ok`) may be acknowledged; a complaint raises the [`COMPLAINT_ALERT`] in that transaction.
/// An event whose type is not `email.*` is [`EmailEvent::Ignored`] before anything is written, so
/// the table's checks never turn a valid provider event into a 500 sent again forever. The
/// signature, constant-time comparison and 5-minute tolerance are `adapters`' (T018).
/// An `email.bounced` event on an update email to her current update address sets her channel
/// back to text and marks the address bounced in the same transaction (TXT-018, D-5442).
///
/// # Errors
///
/// [`EmailError::BadWebhook`] (not Resend's, no message ID, an unreadable body, or an `email.*`
/// event with a malformed type or an empty or over-long email ID; nothing is stored) or
/// [`EmailError::Database`] (answer 500 so the provider sends it again).
pub async fn receive_email_event(
    db: &mut PgConnection,
    hook: &VerifiedWebhook,
    now: Timestamp,
) -> Result<EmailEvent, EmailError> {
    let key = hook
        .event_key()
        .filter(|_| hook.vendor() == WebhookVendor::Resend);
    let key = key.ok_or(EmailError::BadWebhook)?;
    let Some((event, event_at)) = parse_event(hook.body())? else {
        return Ok(EmailEvent::Ignored);
    };
    let mut tx = db.begin().await.map_err(|_| EmailError::Database)?;
    let first = models::first_event(&mut tx, (RESEND_SOURCE, key.as_str()), now)
        .await
        .map_err(|_| EmailError::Database)?;
    if !first {
        return Ok(EmailEvent::Repeat);
    }
    let fields = (event.data.email_id.as_str(), event.kind.as_str());
    let about = models::insert_email_event(&mut tx, fields, (event_at, now)).await?;
    if event.kind == "email.complained" {
        let alert = NewAlert {
            kind: COMPLAINT_ALERT,
            severity: Severity::High,
            subject: about.map(|id| ("messaging.email_outbox", id)),
        };
        raise_alert(&mut tx, &alert)
            .await
            .map_err(|_| EmailError::Database)?;
    }
    if let (Some(email), "email.bounced") = (about, event.kind.as_str()) {
        bounced(&mut tx, email, now).await?;
    }
    tx.commit().await.map_err(|_| EmailError::Database)?;
    Ok(EmailEvent::Recorded)
}

/// The longest provider email ID `messaging.email_event` stores (its `provider_id` check).
const MAX_PROVIDER_ID: usize = 128;
/// The longest event name after `email.` that `messaging.email_event` stores (its `kind` check).
const MAX_EVENT_NAME: usize = 32;

/// Reads a Resend event body and checks it against `messaging.email_event`'s checks (SEC-051):
/// `None` for a type outside `email.*`, the event and its time otherwise.
fn parse_event(body: &[u8]) -> Result<Option<(ResendEvent, Timestamp)>, EmailError> {
    let event: ResendEvent = serde_json::from_slice(body).map_err(|_| EmailError::BadWebhook)?;
    let Some(name) = event.kind.strip_prefix("email.") else {
        return Ok(None);
    };
    let name_ok = (1..=MAX_EVENT_NAME).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    let id = event.data.email_id.as_str();
    if !name_ok || id.is_empty() || id.len() > MAX_PROVIDER_ID {
        return Err(EmailError::BadWebhook);
    }
    let event_at = event
        .created_at
        .parse()
        .map_err(|_| EmailError::BadWebhook)?;
    Ok(Some((event, event_at)))
}

/// The latest provider event of email `provider_id` by the provider's event time, such as
/// `email.delivered` or `email.bounced` (SEC-051, BIZ-045); a late-arriving earlier event never
/// replaces a later one.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn email_status(
    db: &mut PgConnection,
    provider_id: &str,
) -> Result<Option<String>, EmailError> {
    models::latest_email_event(db, provider_id).await
}

/// How long a sent email has to produce a provider webhook before its silence counts (SEC-051):
/// an email sent more recently than this says nothing about whether webhooks arrive.
pub const WEBHOOK_GRACE: SignedDuration = SignedDuration::from_hours(1);

/// Raises the [`WEBHOOKS_SILENT_ALERT`] when no provider webhook arrived in the 24 hours before
/// `now` while emails were sent in them (SEC-051, OPS-004); returns whether it raised a new one.
/// Only emails sent at least [`WEBHOOK_GRACE`] before `now` count, so an email sent minutes ago
/// never raises it. A scheduled task calls it, so it raises through `ops::api::raise_kind_once`
/// (D-3144): while webhooks stay silent one alert stays open and a later run raises none; a new
/// one opens only after that one is resolved.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn check_webhook_silence(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<bool, EmailError> {
    let since = now - SignedDuration::from_hours(24);
    let sent = models::emails_sent_between(db, (since, now - WEBHOOK_GRACE)).await?;
    if sent == 0 || models::email_events_since(db, since).await? > 0 {
        return Ok(false);
    }
    let raised = raise_kind_once(db, WEBHOOKS_SILENT_ALERT, Severity::High)
        .await
        .map_err(|_| EmailError::Database)?;
    Ok(raised.is_some())
}

/// OPS-038, SEC-018, L-2067: the claim and address are complete before provider I/O.
/// Nothing from this point borrows a connection. The caller chooses when to check it back in.
pub(crate) enum EmailPlan {
    Done(EmailSent),
    Send(Box<PreparedEmail>),
}

/// Own the rendered parts and secret address only until the provider returns.
pub(crate) struct PreparedEmail {
    key: IdempotencyKey,
    address: SecretString,
    rendered: Rendered,
    attempt: EmailAttempt,
}

/// Only outcome bookkeeping survives until the completion checkout.
struct EmailAttempt {
    id: Uuid,
    full: bool,
    now: Timestamp,
    lease_start: Timestamp,
}

/// The provider answer paired with the original claim for completion.
pub(crate) struct EmailReply {
    attempt: EmailAttempt,
    answer: Result<String, AdapterError>,
}

/// OPS-038, D-4327: commit admission, then obtain the address and derive the stable key.
/// A held or sent row completes without calling the provider.
pub(crate) async fn prepare_email(
    db: &mut PgConnection,
    secret: &SecretString,
    limit: DailyLimit,
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailPlan, EmailError> {
    prepare_attempt(db, secret, limit, id, to, (now, None)).await
}

/// A drain may admit only its own queued lease. Producers have no prior
/// lease and must wait for a competing claim even when bulk capacity is full.
pub(crate) async fn prepare_attempt(
    db: &mut PgConnection,
    secret: &SecretString,
    limit: DailyLimit,
    id: Uuid,
    to: EmailTo<'_>,
    (now, lease): (Timestamp, Option<Timestamp>),
) -> Result<EmailPlan, EmailError> {
    let mut tx = db.begin().await.map_err(|_| EmailError::Database)?;
    let (sent, pending) =
        models::email_capacity(&mut tx, id, (day_start(now), next_reset(now))).await?;
    let (status, claimed, matching) = models::locked_email(&mut tx, id, lease).await?;
    if lease.is_some() {
        if !matching || status != "queued" {
            return Err(EmailError::Provider);
        }
    } else if let Some(start) = claimed {
        let retry = start + crate::email_due::STALE_AFTER;
        if retry > now {
            return Ok(EmailPlan::Done(EmailSent::Waiting(retry)));
        }
        // A crashed attempt may already have reached the provider. Retain
        // its uncertainty and issue a distinct timestamp for the new attempt.
        if status == "sending" {
            models::mark_unsure(&mut tx, id, start).await?;
        }
        models::release_producer(&mut tx, id, start).await?;
    }
    let hold = limit.holds_bulk(sent + pending);
    let Some(claim) = models::claim_email(&mut tx, id, (send_kind(to), hold), now).await? else {
        let result = waiting_or_sent(&mut tx, id, hold, now).await?;
        tx.commit().await.map_err(|_| EmailError::Database)?;
        return Ok(EmailPlan::Done(result));
    };
    tx.commit().await.map_err(|_| EmailError::Database)?;
    let address = attempt_address(db, to, &claim, id, lease).await?;
    let key = email_key(
        secret,
        (&claim.template_id, claim.recipient, &claim.subject),
    );
    let attempt = EmailAttempt {
        id,
        full: sent >= i64::from(limit.per_day),
        now,
        lease_start: claim.lease_start,
    };
    Ok(EmailPlan::Send(Box::new(PreparedEmail {
        key,
        address,
        rendered: claim.rendered,
        attempt,
    })))
}

/// Release the attempt on an address failure, retaining any existing worker lease.
async fn attempt_address(
    db: &mut PgConnection,
    to: EmailTo<'_>,
    claim: &models::ClaimedEmail,
    id: Uuid,
    lease: Option<Timestamp>,
) -> Result<SecretString, EmailError> {
    let address = match email_address(db, to, claim).await {
        Ok(address) => address,
        Err(error) => {
            if lease.is_some() {
                models::cancel_admission(db, id, claim.lease_start).await?;
            } else {
                models::release_producer(db, id, claim.lease_start).await?;
            }
            return Err(error);
        }
    };
    Ok(address)
}

impl PreparedEmail {
    /// SEC-018: use the original key for every retry of this email.
    pub(crate) async fn deliver(self, provider: &impl EmailAdapter) -> EmailReply {
        let (from, reply_to) = (FROM.to_string(), reply_to());
        let email = Email {
            from: &from,
            to: self.address.expose_secret(),
            reply_to: &reply_to,
            subject: &self.rendered.subject,
            html: &self.rendered.html,
            text: &self.rendered.plain,
        };
        let answer = provider.send_email(&self.key, &email).await;
        EmailReply {
            attempt: self.attempt,
            answer,
        }
    }
}

impl EmailReply {
    /// D-4327: apply the answer to the original row using the original lease time.
    pub(crate) async fn record(self, db: &mut PgConnection) -> Result<EmailSent, EmailError> {
        let (id, start) = (self.attempt.id, self.attempt.lease_start);
        let mut tx = db.begin().await.map_err(|_| EmailError::Database)?;
        let (status, _, matching) = models::locked_email(&mut tx, id, Some(start)).await?;
        if status == "sent" {
            return Ok(EmailSent::AlreadySent);
        }
        if !matching || status != "sending" {
            return Err(EmailError::Provider);
        }
        let mut pending = None;
        let result = self.record_before_alert(&mut tx, &mut pending).await;
        match result {
            Err(EmailError::Provider) => models::release_producer(&mut tx, id, start).await?,
            Err(EmailError::Refused) | Ok(_) => {}
            Err(error) => return Err(error),
        }
        tx.commit().await.map_err(|_| EmailError::Database)?;
        if let Some(alert) = pending {
            alert.raise(db).await?;
        }
        result
    }

    /// The drain commits the fenced row update before publishing any alert.
    pub(crate) async fn record_before_alert(
        self,
        db: &mut PgConnection,
        pending: &mut Option<DeliveryAlert>,
    ) -> Result<EmailSent, EmailError> {
        let a = self.attempt;
        provider_answer(
            db,
            (a.id, pending),
            self.answer,
            a.full,
            (a.now, a.lease_start),
        )
        .await
    }
}

/// D-4327: one refusal per row or one setup alert while the fault remains.
pub(crate) enum DeliveryAlert {
    Refused(NewAlert),
    Setup,
}

impl DeliveryAlert {
    pub(crate) async fn raise(self, db: &mut PgConnection) -> Result<(), EmailError> {
        match self {
            Self::Refused(alert) => raise_alert(db, &alert).await.map(drop),
            Self::Setup => raise_kind_once(db, SETUP_ALERT, Severity::High)
                .await
                .map(drop),
        }
        .map_err(|_| EmailError::Database)
    }
}

/// D-2349, D-3041, L-2689: as [`send_email`], taking ownership of a checkout from
/// `pool`. Return it after preparation and acquire another only to record the answer.
///
/// # Errors
/// As [`send_email`], including [`EmailError::Database`] if the completion checkout fails.
pub async fn send_email_pooled(
    (pool, db): (&PgPool, PoolConnection<Postgres>),
    keys: (&SecretString, &impl EmailAdapter, DailyLimit),
    id: Uuid,
    to: EmailTo<'_>,
    now: Timestamp,
) -> Result<EmailSent, EmailError> {
    send_email_on(EmailConnection::Pooled(pool, db), keys, id, to, now).await
}
