//! Asking for help: the business portal's form, and the message form on the public help page.
//!
//! Each message opens one help request and tells the owner at once. The business gets the matching
//! help answer straight away, on screen and by email.
//! On the public form an opt-out with a mobile number stops our texts to it at once. A delete
//! request deletes nothing here: the answer links to the homeowner's sign-in, where a code proves
//! who is asking.
//! Never break: the public form's limits run before anything else, and the number is never stored
//! with the request, logged or shown. `server` serves both forms.
//! Requirements: BIZ-047, OPS-036, CON-034, CON-035, PRIV-031, SEC-014.

use std::net::IpAddr;

use askama::Template;
use jiff::Timestamp;
use laftly_core::api::brand;
use laftly_intake::api::{Admission, Key, Limit, admit, business_help, receive_help_email};
use laftly_messaging::api::{
    Language, MailboxKind, OutboxError, RevokeChannel, defer_suppression, detect_opt_out,
    queue_account_email, render, suppress,
};
use laftly_ops::api::{Severity, raise_kind_once};
use laftly_privacy::api::{
    CommonWords, EmailAuth, Flags, InboundEmail, Known, NameMemory, ScrubbedText, SenderIndex,
    Standing, Vault, scrub,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use thiserror::Error;

use crate::business_auth::BusinessPrincipal;
use crate::homeowner_portal::HOMEOWNER_SIGNIN_ROUTE;

/// The Get help form: `GET` shows it to a signed-in business, `POST` sends it (BIZ-047).
pub const GET_HELP_ROUTE: &str = "/b/help";
/// The site help page's message form posts here (OPS-036, CON-035).
pub const HELP_FORM_ROUTE: &str = "/help";
/// The longest Get help message, in characters (BIZ-047's "short message").
pub const GET_HELP_MESSAGE_MAX: usize = 500;
/// SEC-014: help-form posts one client IP (an IPv6 /64) may send per hour.
pub const HELP_FORM_PER_IP: Limit = Limit::hourly("portals.help_form_per_ip", 5);
/// SEC-014, SEC-015: help-form posts everyone together may send per Arizona day; the
/// first refusal raises one High alert.
pub const HELP_FORM_ALL: Limit = Limit::daily("portals.help_form_all", 200);
/// The template the Get help answer email and screen use for "Something else" (BIZ-047).
pub const GET_HELP_ANSWER_TEMPLATE: &str = "business_get_help_answer";

/// Why a help step failed; no variant carries a value (R3, SEC-001).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum HelpError {
    /// The rate-limit counter or its alert failed.
    #[error("the help form limit could not be checked")]
    Limit,
    /// The help request could not be opened.
    #[error("the help request could not be opened")]
    Request,
    /// The answer template or email failed.
    #[error("the help answer could not be made")]
    Answer,
}

/// What a Get help message is about (BIZ-047).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    /// A job.
    Job,
    /// A charge.
    Charge,
    /// Signing in.
    SignIn,
    /// Emails not arriving.
    Emails,
    /// Something else.
    Other,
}

impl Topic {
    /// Every topic in the order the form lists them.
    pub const ALL: [Self; 5] = [
        Self::Job,
        Self::Charge,
        Self::SignIn,
        Self::Emails,
        Self::Other,
    ];

    /// The form value.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Job => "job",
            Self::Charge => "charge",
            Self::SignIn => "sign_in",
            Self::Emails => "emails",
            Self::Other => "other",
        }
    }

    /// The label the form shows.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Job => "A job",
            Self::Charge => "A charge",
            Self::SignIn => "Signing in",
            Self::Emails => "Emails not arriving",
            Self::Other => "Something else",
        }
    }

    /// BIZ-047: the answer template: the topic's help answer then the "Got it" line.
    #[must_use]
    pub const fn template(self) -> &'static str {
        match self {
            Self::Job => "business_get_help_job",
            Self::Charge => "business_get_help_charge",
            Self::SignIn => "business_get_help_sign_in",
            Self::Emails => "business_get_help_emails",
            Self::Other => GET_HELP_ANSWER_TEMPLATE,
        }
    }

    fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.code() == code)
    }
}

/// The values a Get help post carried, kept as typed for the form shown again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GetHelpInput {
    /// The topic's form value.
    pub topic: String,
    /// The job number as typed.
    pub job: String,
    /// The message as typed.
    pub message: String,
}

impl GetHelpInput {
    /// The form's first values from a link another page gave (BIZ-032, BIZ-047): a topic the form
    /// lists and a job number in digits. Anything else is left empty, never shown back.
    #[must_use]
    pub fn asked(topic: &str, job: &str) -> Self {
        let topic = Topic::parse(topic).map_or("", Topic::code);
        let job = job
            .parse::<u32>()
            .map_or_else(|_| String::new(), |n| n.to_string());
        Self {
            topic: topic.to_owned(),
            job,
            message: String::new(),
        }
    }
}

/// The address of the Get help form with `topic`, and `job`'s number if any, filled in (BIZ-047).
#[must_use]
pub fn get_help_about(topic: Topic, job: Option<i64>) -> String {
    let job = job.map_or_else(String::new, |n| format!("&job={n}"));
    format!("{GET_HELP_ROUTE}?topic={}{job}", topic.code())
}

/// A checked Get help message (R1, R2): a topic, an optional job number and 1 to
/// [`GET_HELP_MESSAGE_MAX`] characters of message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetHelpForm {
    topic: Topic,
    job: Option<u32>,
    message: String,
}

/// One form problem: the field's ID and what to do.
pub type Problem = (&'static str, &'static str);

impl GetHelpForm {
    /// BIZ-047, A11Y-030: checks `input` once; the problems are in form order.
    ///
    /// # Errors
    ///
    /// Each field that is missing or wrong, with what to do.
    pub fn parse(input: &GetHelpInput) -> Result<Self, Vec<Problem>> {
        let topic = Topic::parse(input.topic.trim());
        let job = input.job.trim();
        let job_number = (!job.is_empty()).then(|| job.parse::<u32>().ok());
        let message = input.message.trim();
        let mut problems = Vec::new();
        if topic.is_none() {
            problems.push(("topic", "Pick what your message is about."));
        }
        if job_number == Some(None) {
            problems.push((
                "job",
                "Enter the job number in digits, like 1042, or leave it blank.",
            ));
        }
        if message.is_empty() {
            problems.push(("message", "Write your message."));
        } else if message.chars().count() > GET_HELP_MESSAGE_MAX {
            problems.push(("message", "Make your message 500 characters or fewer."));
        }
        match (topic, problems.is_empty()) {
            (Some(topic), true) => Ok(Self {
                topic,
                job: job_number.flatten(),
                message: message.to_owned(),
            }),
            _ => Err(problems),
        }
    }

    /// The topic.
    #[must_use]
    pub const fn topic(&self) -> Topic {
        self.topic
    }
}

/// BIZ-047: the answer for `topic` as paragraphs, the "Got it" line last.
///
/// # Errors
///
/// [`HelpError::Answer`] when the template is missing.
pub fn get_help_answer(topic: Topic) -> Result<Vec<String>, HelpError> {
    let text = render(topic.template(), Language::En, false, &[]).map_err(|_| HelpError::Answer)?;
    Ok(text.body.lines().map(str::to_owned).collect())
}

/// What a sent Get help message gave back: the answer shown and the queued email's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetHelpSent {
    /// The answer paragraphs, "Got it" last.
    pub answer: Vec<String>,
    /// The queued answer email; the caller sends it after commit with `messaging::api::send_email`.
    pub email: Uuid,
}

/// BIZ-047, OPS-036: opens or joins `who`'s business help request with the topic, job
/// number and message (scrubbed, the CARD-008 gate before the owner sees it), then queues the
/// answer email to the person signed in, keyed by the request so a joined message mails nothing new.
///
/// # Errors
///
/// [`HelpError::Request`] or [`HelpError::Answer`].
pub async fn send_get_help(
    db: &mut PgConnection,
    mail: (&SecretString, (&str, MailboxKind)),
    who: &BusinessPrincipal,
    form: &GetHelpForm,
    now: Timestamp,
) -> Result<GetHelpSent, HelpError> {
    // The job goes last: a number before a word reads to `scrub` as a street address.
    let job = form.job.map_or_else(String::new, |n| format!(" Job {n}."));
    let said = format!("Get help: {}. {}{job}", form.topic.label(), form.message);
    let words = scrubbed(&said);
    let opened = business_help(db, (Uuid::new_v4(), who.business()), &words, now)
        .await
        .map_err(|_| HelpError::Request)?;
    let answer = crate::receipts_page::help_answer(db, who, form.topic, form.job).await?;
    let subject = format!("{}: Got it", brand().short_name());
    let ids = (form.topic.template(), who.member(), &[opened.request()][..]);
    let (email, _) = queue_account_email(db, mail, ids, (&subject, &answer), now)
        .await
        .map_err(|_| HelpError::Answer)?;
    Ok(GetHelpSent { answer, email })
}

fn scrubbed(raw: &str) -> ScrubbedText {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(raw, &known, &mut NameMemory::default())
}

#[derive(Template)]
#[template(path = "get_help.html")]
struct GetHelpView<'a> {
    csrf: &'a str,
    topics: Vec<(&'static str, &'static str)>,
    kept: &'a GetHelpInput,
    problems: &'a [Problem],
    answer: Option<(&'a [String], &'a str)>,
    message_max: usize,
}

impl GetHelpView<'_> {
    fn error_for(&self, field: &str) -> Option<&'static str> {
        self.problems.iter().find(|p| p.0 == field).map(|p| p.1)
    }
}

/// Which Get help screen to show.
#[derive(Debug, Clone, Copy)]
pub enum GetHelpScreen<'a> {
    /// The empty form.
    Ask,
    /// The form with what a link from another page filled in ([`GetHelpInput::asked`]).
    AskAbout(&'a GetHelpInput),
    /// The form again with the values kept and its problems (A11Y-030).
    Problems(&'a GetHelpInput, &'a [Problem]),
    /// The answer after a send (BIZ-047).
    Sent(&'a [String]),
}

/// BIZ-047, A11Y-030: the Get help page for `screen`, its form carrying `csrf` (SEC-042).
///
/// # Errors
///
/// The template's render error.
pub fn get_help_page(csrf: &str, screen: GetHelpScreen<'_>) -> Result<String, askama::Error> {
    let empty = GetHelpInput::default();
    let (kept, problems, answer) = match screen {
        GetHelpScreen::Ask => (&empty, &[][..], None),
        GetHelpScreen::AskAbout(kept) => (kept, &[][..], None),
        GetHelpScreen::Problems(kept, problems) => (kept, problems, None),
        GetHelpScreen::Sent(lines) => (&empty, &[][..], lines.split_last()),
    };
    GetHelpView {
        csrf,
        topics: Topic::ALL.iter().map(|t| (t.code(), t.label())).collect(),
        kept,
        problems,
        answer: answer.map(|(last, first)| (first, last.as_str())),
        message_max: GET_HELP_MESSAGE_MAX,
    }
    .render()
}

/// The client IP a limit counts: an IPv4 address as is, also when it comes written as an IPv6 one
/// (`::ffff:192.0.2.7`), and an IPv6 address by its /64.
#[must_use]
pub fn help_form_client(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        v4 @ IpAddr::V4(_) => v4,
        IpAddr::V6(v6) => IpAddr::V6((u128::from(v6) & !((1u128 << 64) - 1)).into()),
    }
}

/// SEC-014, SEC-015: admits one help-form post from `ip` (as
/// `portals::api::security_event_client` reads it) before anything else runs.
///
/// # Errors
///
/// [`HelpError::Limit`] when the counter or alert fails.
pub async fn admit_help_form(
    pool: &PgPool,
    ip: IpAddr,
    now: Timestamp,
) -> Result<Admission, HelpError> {
    let checks = [
        (HELP_FORM_PER_IP, Key::Ip(help_form_client(ip))),
        (HELP_FORM_ALL, Key::All),
    ];
    admit(pool, &checks, now)
        .await
        .map_err(|_| HelpError::Limit)
}

/// What the site help form shows after a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpFormScreen {
    /// The message went to the owner.
    Sent,
    /// Receipt for a request to stop texts with a number, never proof of suppression (CON-035).
    OptedOut,
    /// It asked to stop texts with no number: add one or reply STOP.
    NeedsNumber,
    /// The post was refused by [`admit_help_form`]; nothing else ran.
    TooMany,
}

/// OPS-036, CON-035, PRIV-031: an admitted help-form post: an opt-out with a `mobile`
/// number suppresses it (`RevokeChannel::HelpForm`, the result never shown), and the message
/// opens one help request with no record tied to it; it deletes or copies nothing.
///
/// # Errors
///
/// [`HelpError::Request`] when the help request cannot be opened.
pub async fn send_help_form(
    db: &mut PgConnection,
    vault: &Vault,
    (message, mobile): (&str, Option<&str>),
    now: Timestamp,
) -> Result<HelpFormScreen, HelpError> {
    let mobile = mobile.map(str::trim).filter(|m| !m.is_empty());
    let screen = match (detect_opt_out(message), mobile) {
        (None, _) => HelpFormScreen::Sent,
        (Some(_), None) => HelpFormScreen::NeedsNumber,
        (Some(how), Some(phone)) => {
            let how = how.label();
            let source = (RevokeChannel::HelpForm, how.as_str());
            if let Err(OutboxError::Database) = suppress(db, vault, phone, source, now).await
                && defer_suppression(db, vault, phone, source, now)
                    .await
                    .is_err()
            {
                tracing::error!("help form opt-out could not be stored or deferred");
                if raise_kind_once(db, "portals.help_opt_out_failed", Severity::High)
                    .await
                    .is_err()
                {
                    tracing::error!("help form opt-out alert failed");
                }
            }
            HelpFormScreen::OptedOut
        }
    };
    receive_help_email(db, &site_email(message), now)
        .await
        .map_err(|_| HelpError::Request)?;
    Ok(screen)
}

/// `message` as the help email `intake::api::receive_help_email` takes: scrubbed, with
/// no sender, so it ties to no record.
pub(crate) fn site_email(message: &str) -> InboundEmail {
    InboundEmail {
        flags: Flags::default(),
        text: scrubbed(message),
        auth: EmailAuth {
            spf: true,
            dkim: true,
            dmarc: true,
        },
        standing: Standing::Authenticated,
        sender: SenderIndex {
            business: Vec::new(),
            homeowner: Vec::new(),
        },
    }
}

#[derive(Template)]
#[template(
    ext = "html",
    source = r#"{% extends "base.html" %}{% block title %}Help{% endblock %}{% block main %}
<h1>{% if too_many %}Too many messages{% else %}Message sent{% endif %}</h1>
<div id="help-answer" role="status" tabindex="-1" autofocus>
{% for line in lines %}<p>{{ line }}</p>
{% endfor %}</div>
{% if !too_many %}<p>To get a copy of your data or have it deleted, <a href="{{ sign_in }}">sign in with your phone number</a>. We'll text a code to the number we have on file. Once you're in, ask from your account. We reply within 30 days.</p>
{% endif %}<p><a href="/help">Back to Help</a></p>
{% endblock %}"#
)]
struct HelpFormView<'a> {
    too_many: bool,
    lines: Vec<String>,
    sign_in: &'a str,
}

/// OPS-036, CON-035, PRIV-031, SEC-014, WORD-029: the page the site help form
/// answers with; every screen but [`HelpFormScreen::TooMany`] links the homeowner sign-in, and
/// none promises a reply, since the form keeps no sender address.
///
/// # Errors
///
/// The template's render error.
pub fn help_form_page(screen: HelpFormScreen) -> Result<String, askama::Error> {
    let b = brand();
    let got = format!(
        "The {} owner has your message. In an emergency, call 911.",
        b.display_name()
    );
    let lines = match screen {
        HelpFormScreen::Sent => vec![got],
        HelpFormScreen::OptedOut => vec![
            "We received your request to stop texts. If you get another text from us, reply STOP.".to_owned(),
            got,
        ],
        HelpFormScreen::NeedsNumber => vec![
            "We can't stop texts without your mobile number. Send this form again with it, or reply \
             STOP to any text from us.".to_owned(),
            got,
        ],
        HelpFormScreen::TooMany => vec![format!(
            "Too many messages. Try again later, or email help@{}; reply STOP to any text to stop texts.",
            b.domain()
        )],
    };
    HelpFormView {
        too_many: screen == HelpFormScreen::TooMany,
        lines,
        sign_in: HOMEOWNER_SIGNIN_ROUTE,
    }
    .render()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod db_tests;
