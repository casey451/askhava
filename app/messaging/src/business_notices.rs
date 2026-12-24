//! Business notices by the business's chosen channels (BIZ-019, BIZ-036, BIZ-037, CARD-020,
//! TXT-014, TXT-035 to TXT-037, QH-005, PRIV-027, PICK-024; D-303, D-306 to D-308, D-491 to D-493,
//! D-1715, D-1760, D-1761; PICK-037, PICK-050, BIZ-043, D-6494, D-6517, D-6520).
//!
//! `messaging` never calls `businesses`. The enqueuing module (`quotes` for cards, `picks` for
//! pick, release and money notices, `businesses` for account notices) resolves the people through
//! `businesses::api::notice_recipients` (or the older `notice_addresses`) and queues one
//! [`BUSINESS_NOTICE_KIND`] task: `template` (the notice's words, the email's too), an optional
//! `text_template` (the text's words when they differ, as the release's), an optional
//! `business`, the `pick` or `job` it is about, `to` (opaque email IDs),
//! `texts` (`[{mailbox, phone}]`, phone line IDs, only when the business chose text) and `values`.
//! A job card adds `card` (the card text, no homeowner detail, CARD-005), `statement` (WORD-002)
//! and `page` (the signed-in job page; never image bytes, PRIV-027).
//!
//! [`business_notice`] holds the whole notice, email and text together, outside 8 a.m. to 8 p.m.
//! Arizona time by queueing itself again at 8 a.m. (QH-005), except an EMERGENCY job card: a
//! payload with `emergency: true` carries its own `subject` and `first_line` (CARD-021) and is
//! sent when it is due, since `quotes::queue_emergency_card` already chose who gets it at night
//! (QH-004, BIZ-037) and queued the rest for 8 a.m. (T313, D-2203), and except an EMERGENCY pick
//! notice whose `night_to` lists the people switched on at a business ticked after-hours: it goes
//! at once by email to exactly those people, with no text and nothing to the others (PICK-044,
//! D-2011 (4)). An EMERGENCY pick made by day whose notice runs just after 8 p.m. goes at once too,
//! by email to everyone, until its `at_once_until` (PICK-044, D-7599). In the window `{time}` is set at the
//! send (D-1828): a card's `quote_hours` from now, a pick's "Accept by" from the composition's
//! [`SendChecks::accept_by`], a null time by the notice's `_untimed` variant. Each text candidate is
//! checked through [`SendChecks::may_text`] (`businesses::api::may_text`, read now, D-1715,
//! D-1760) and the business line's open sender (TXT-035); a refused phone, or a closed line, sends
//! that person the email instead (BIZ-019). A pick notice's email (`pick_notice`,
//! `pick_notice_emergency`, their reminders too) opens with PICK-037's fee sentence
//! (`pick_notice_email`, or `pick_notice_email_free` when no fee is due) under PICK-037's subject
//! and carries the recipient's own Confirm link in its link slot, from
//! [`SendChecks::pick_email`] (the composition binds the mailbox to its member and mints the link
//! through `portals`, which `messaging` cannot call); no link means no email to that mailbox, and
//! the link is never logged. The text keeps its template. A `{link}` is a per-recipient signed sign-in link
//! ([`sign_in_link`], D-1761); a notice with `{link}` and no job number fails, never falling back
//! to the shared portal address. [`card_notices_accepted`] is what `quotes`' sent count reads
//! (CARD-019, TD-TXT-22). [`run_business_notice`] is the worker's handler: it loads the stored
//! [`Lines`] (T279) and runs [`business_notice`] in one transaction at the worker clock's now.
//!
//! Not here yet (D-1826): TXT-045's List-Unsubscribe and List-Unsubscribe-Post headers on card
//! emails (the email outbox stores no headers), the portal copy of each notice, Spanish business
//! emails (BIZ-018), and the send of a stored business text (no business phone number is
//! configured anywhere yet, D-492, so the handler's business line has no sender and every text
//! candidate gets the email).

use std::future::Future;
use std::sync::Arc;

use askama::Template;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::IdempotencyKey;
use laftly_core::api::{
    Claimed, Clock, HandlerError, IdSecret, LinkKind, LinkSalt, NewTask, link_token,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::Value;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::email::{
    EMAIL_ACTION, MailboxKind, OnDomain, PostalAddress, Rendered, audience_kind, footer_lines,
    legal_name, short_name,
};
use crate::mode::{Lines, SendingNumber};
use crate::mode_state::load_lines;
use crate::models::{self, EmailError};
use crate::service::{NewText, Relation, enqueue};
use crate::templates::{Audience, Language, Registry};

/// The `core.task` kind of every business notice (D-491).
pub const BUSINESS_NOTICE_KIND: &str = "messaging.business_notice";
/// The job card's template (CARD-020): its words are the text and the email's first line.
pub const JOB_CARD_TEMPLATE: &str = "job_card_notice";
/// The business sign-in page every signed `{link}` opens, on the brand's domain (PICK-024, D-1761,
/// D-1932).
pub const SIGN_IN_URL: OnDomain = OnDomain("/b/sign-in");
/// How long a signed sign-in link lasts (D-1761).
pub const LINK_LIFE: SignedDuration = SignedDuration::from_hours(7 * 24);
const PORTAL: OnDomain = OnDomain("/b");
const ARIZONA: &str = "America/Phoenix";
/// The pick notices whose "Accept by" is set when they are sent (PICK-019, D-1503, D-1828).
const PICK_TEMPLATES: [&str; 2] = ["pick_notice", EMERGENCY_PICK_TEMPLATE];
/// The one template whose `night_to` is read (QH-004).
const EMERGENCY_PICK_TEMPLATE: &str = "pick_notice_emergency";
/// The suffix of a notice's variant without `{time}`, used when its time is null: the card-fix
/// window stopped by the charging pause (FEE-020, FEE-038, D-1828).
const UNTIMED: &str = "_untimed";

/// The pick email's own words: PICK-037's fee sentence, and its "tap Confirm" variant (D-478).
const PICK_EMAIL: [&str; 2] = ["pick_notice_email", "pick_notice_email_free"];

/// PICK-037, D-6494: which pick email the composition is asked for: the pick, its business, the
/// mailbox the email goes to and the link's life, from the send (`now`) to the "Accept by" end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickEmailAsk {
    /// The pick.
    pub pick: Uuid,
    /// The picked business.
    pub business: Uuid,
    /// The opaque email ID the email goes to (a member's main or backup address).
    pub mailbox: Uuid,
    /// The send.
    pub now: Timestamp,
    /// The notice's "Accept by", where the link stops working.
    pub ends: Timestamp,
}

/// PICK-037, PICK-021: what the composition gives a pick email: the recipient's own Confirm link
/// and the card's facts and fee the body's opening sentence shows.
pub struct PickEmail {
    /// The Confirm link minted for the mailbox's member; secret, never logged or stored in a task.
    pub link: SecretString,
    /// The job type as the business saw it on the card.
    pub job_type: String,
    /// The card's town.
    pub town: String,
    /// The introduction fee by job size fixed at the pick, in cents; 0 when no fee is due.
    pub fee_cents: u64,
}

/// The send-time checks the composition supplies, since `messaging` cannot call `businesses` or
/// `picks` (D-1715, D-1760, D-1828).
pub trait SendChecks: Send + Sync {
    /// CON-019: `businesses::api::may_text` for `phone`, a linked phone of `business`, now.
    ///
    /// # Errors
    /// [`EmailError::Database`] when the consent could not be read: never a refusal, so nothing
    /// is sent, the notice task fails for the queue to retry and a queued text is held (D-7412).
    fn may_text(
        &self,
        conn: &mut PgConnection,
        business: Uuid,
        phone: Uuid,
    ) -> impl Future<Output = Result<bool, EmailError>> + Send;

    /// PICK-019, PICK-044, D-1503, D-7403: the "Accept by" of pick `pick` when its notice is sent
    /// at `now`: `picks::api::notice_sent` (which starts the Confirm window there), or `now` plus
    /// 60 minutes for an emergency job; `Ok(None)` when the pick moved on, and then nothing is
    /// sent.
    ///
    /// # Errors
    /// [`EmailError::Database`] when the pick could not be read or its window not started: the
    /// notice task fails and the queue tries it again, never dropped as moved on (L-1477).
    fn accept_by(
        &self,
        conn: &mut PgConnection,
        pick: Uuid,
        now: Timestamp,
    ) -> impl Future<Output = Result<Option<Timestamp>, EmailError>> + Send;

    /// PICK-037, PICK-021, BIZ-043, D-6494: the pick email for `ask.mailbox`: a Confirm link for
    /// that pick, that business and the mailbox's own member, working from `ask.now` to
    /// `ask.ends`, with the card's facts and the fixed fee. `Ok(None)` (the default) sends no
    /// email.
    ///
    /// # Errors
    /// [`EmailError::Database`] when a read the email needs failed: the notice task fails for the
    /// queue to retry, never stored as "no email for this mailbox" (D-7412).
    fn pick_email(
        &self,
        conn: &mut PgConnection,
        ask: PickEmailAsk,
    ) -> impl Future<Output = Result<Option<PickEmail>, EmailError>> + Send {
        let _ = (conn, ask);
        async { Ok(None) }
    }
}

/// The keys and the footer's postal line a business notice needs (SEC-028, SEC-018, SEC-037).
pub struct NoticeSender {
    secret: SecretString,
    links: IdSecret,
    postal: String,
    business: Option<SendingNumber>,
}

impl NoticeSender {
    /// Checks `postal` as `kind` of mailbox before keeping it (SEC-028).
    ///
    /// # Errors
    /// [`EmailError::PostalAddress`] for a line that is not that kind of mailbox.
    pub fn new(
        (secret, links): (SecretString, IdSecret),
        postal: &str,
        kind: MailboxKind,
    ) -> Result<Self, EmailError> {
        PostalAddress::new(postal, kind)?;
        let postal = postal.trim().to_owned();
        Ok(Self {
            secret,
            links,
            postal,
            business: None,
        })
    }

    /// TXT-035, D-3882: the sender with the configured business sending `number`, the only
    /// number a business text goes from; with none (the default) every notice goes by email.
    #[must_use]
    pub fn with_business_number(mut self, number: Option<SendingNumber>) -> Self {
        self.business = number;
        self
    }
}

/// What [`business_notice`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeOutcome {
    /// Outside the window: the whole notice was queued again for `until` (QH-005).
    Held {
        /// 8 a.m. Arizona time, when every channel goes together.
        until: Timestamp,
    },
    /// Nothing sent: the pick this notice asks to accept moved on before the send (D-1503).
    Dropped,
    /// Sent now: `emails` email rows and `texts` text rows were stored.
    Sent {
        /// Email rows stored (fallbacks included).
        emails: usize,
        /// Text rows stored.
        texts: usize,
    },
}

/// PICK-024, SEC-025, D-1761: the signed sign-in link of `person` for job `job`, valid until
/// `expires`: `core`'s Action token over the person, salted with the job number and the expiry
/// (8 big-endian bytes each), the three values beside it in the URL. One person, one link; `None`
/// only if the salt could not be built, and then no link is sent.
#[must_use]
pub fn sign_in_link(
    links: &IdSecret,
    person: Uuid,
    job: i64,
    expires: Timestamp,
) -> Option<String> {
    let bytes = [job.to_be_bytes(), expires.as_second().to_be_bytes()].concat();
    let salt = LinkSalt::from_bytes(&bytes).ok()?;
    let token = link_token(links, LinkKind::Action, person, &salt);
    Some(format!(
        "{SIGN_IN_URL}?p={person}&j={job}&e={}&t={}",
        expires.as_second(),
        token.as_str()
    ))
}

/// QH-005, QH-001: `None` from 8:00:00 to 19:59:59 Arizona time, else the next 8 a.m. there.
#[must_use]
pub fn held_until(now: Timestamp) -> Option<Timestamp> {
    let local = now.in_tz(ARIZONA).ok()?;
    if (8..20).contains(&local.hour()) {
        return None;
    }
    let day = if local.hour() < 8 {
        local.date()
    } else {
        local.date().tomorrow().ok()?
    };
    day.at(8, 0, 0, 0)
        .in_tz(ARIZONA)
        .ok()
        .map(|z| z.timestamp())
}

/// One parsed notice (R1): read once at the edge.
struct Parsed {
    template: String,
    text_template: String,
    business: Uuid,
    pick: Option<Uuid>,
    /// A pick notice's "Accept by", once known (given in `values.time` or set at the send).
    deadline: Option<Timestamp>,
    subject: Vec<Uuid>,
    job: Option<i64>,
    quote_hours: Option<i64>,
    to: Vec<Uuid>,
    texts: Vec<(Uuid, Uuid)>,
    values: Vec<(String, String)>,
    card: Option<[String; 3]>,
    /// CARD-021: an EMERGENCY card's own subject and first line; such a notice is never held.
    emergency: Option<[String; 2]>,
    /// QH-004, BIZ-037: who an EMERGENCY pick notice is emailed to at night; empty (a missing or
    /// any other template's list too) holds it to 8 a.m.
    night_to: Vec<Uuid>,
    /// PICK-044, D-7599: the second until which an EMERGENCY pick made by day goes at once whatever
    /// the hour; none on any other notice.
    at_once_until: Option<i64>,
}

impl Parsed {
    /// PICK-044, QH-004, D-7599: whether this notice still goes at once at `now`, past 8 p.m.; it
    /// then goes to everyone by email only. False changes nothing.
    fn goes_at_once(&mut self, now: Timestamp) -> bool {
        let goes = self.at_once_until.is_some_and(|t| now.as_second() <= t);
        if goes {
            self.texts.clear();
        }
        goes
    }

    /// QH-004, BIZ-037: keeps only the `night_to` people and no text; false, changing nothing,
    /// when there are none.
    fn narrow_to_night(&mut self) -> bool {
        if self.night_to.is_empty() {
            return false;
        }
        self.to = std::mem::take(&mut self.night_to);
        self.texts.clear();
        true
    }
}

fn ids(v: &Value) -> Option<Vec<Uuid>> {
    // Only a missing list is empty; one of another shape would lose everyone in it (L-2080).
    let list = if v.is_null() { &[][..] } else { v.as_array()? };
    list.iter()
        .map(|x| x.as_str().and_then(|s| Uuid::parse_str(s).ok()))
        .collect()
}

fn uuid(v: &Value) -> Option<Uuid> {
    v.as_str().and_then(|s| Uuid::parse_str(s).ok())
}

/// The Arizona clock time of `seconds`, "4 p.m. Arizona time" or "4:30 p.m. Arizona time"
/// (TXT-033's style; business notices carry no second zone).
fn clock(seconds: i64) -> Option<String> {
    let t = Timestamp::from_second(seconds).ok()?.in_tz(ARIZONA).ok()?;
    let (h, m) = (t.hour(), t.minute());
    let half = if h < 12 { "a.m." } else { "p.m." };
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    Some(match m {
        0 => format!("{h12} {half} Arizona time"),
        _ => format!("{h12}:{m:02} {half} Arizona time"),
    })
}

fn values(v: &Value) -> Vec<(String, String)> {
    let map = v.as_object().into_iter().flatten();
    map.filter_map(|(k, x)| {
        let s = match (k.as_str(), x) {
            ("time", Value::Number(n)) => clock(n.as_i64()?)?,
            (_, Value::String(s)) => s.clone(),
            (_, Value::Number(n)) => n.to_string(),
            _ => return None,
        };
        Some((k.clone(), s))
    })
    .collect()
}

/// D-7599: a notice's `at_once_until` second: `Some(None)` when it has none or is not an EMERGENCY
/// pick's, `None` (a malformed notice) for anything but a whole second.
#[expect(
    clippy::option_option,
    reason = "the outer None is a malformed notice, as in `parse`"
)]
fn at_once_until(template: &str, v: &Value) -> Option<Option<i64>> {
    if v.is_null() {
        return Some(None);
    }
    let until = v.as_i64()?;
    Some((template == EMERGENCY_PICK_TEMPLATE).then_some(until))
}

fn parse(p: &Value) -> Option<Parsed> {
    let template = p["template"].as_str()?.to_owned();
    let business = uuid(&p["business"])?;
    let about = [uuid(&p["job"]), uuid(&p["pick"])];
    let texts = p["texts"].as_array().map_or(&[][..], Vec::as_slice);
    let texts = texts
        .iter()
        .map(|t| Some((uuid(&t["mailbox"])?, uuid(&t["phone"])?)))
        .collect::<Option<Vec<_>>>()?;
    let card = [&p["card"], &p["statement"], &p["page"]].map(|v| v.as_str().map(str::to_owned));
    let card = match card {
        [Some(a), Some(b), Some(c)] => Some([a, b, c]),
        _ => None,
    };
    let emergency = match p["emergency"].as_bool() {
        Some(true) => {
            Some([&p["subject"], &p["first_line"]].map(|v| v.as_str().map(str::to_owned)))
        }
        _ => None,
    };
    let emergency = match emergency {
        Some([Some(subject), Some(first)]) => Some([subject, first]),
        Some(_) => return None,
        None => None,
    };
    let night_to = match template == EMERGENCY_PICK_TEMPLATE {
        true => ids(&p["night_to"])?,
        false => Vec::new(),
    };
    let at_once_until = at_once_until(&template, &p["at_once_until"])?;
    Some(Parsed {
        text_template: p["text_template"].as_str().unwrap_or(&template).to_owned(),
        template,
        subject: std::iter::once(business)
            .chain(about.into_iter().flatten())
            .collect(),
        business,
        pick: uuid(&p["pick"]),
        deadline: p["values"]["time"]
            .as_i64()
            .and_then(|t| Timestamp::from_second(t).ok()),
        job: p["values"]["job"].as_i64(),
        quote_hours: p["values"]["quote_hours"].as_i64(),
        to: ids(&p["to"])?,
        texts,
        values: values(&p["values"]),
        card,
        emergency,
        night_to,
        at_once_until,
    })
}

#[derive(Template)]
#[template(
    ext = "html",
    source = r#"{% extends "email_layout.html" %}{% block content %}
{% for line in lines %}<p>{{ line }}</p>
{% endfor %}{% if let Some(url) = link %}<p><a href="{{ url }}" style="color:#245849;text-decoration:underline;">{{ url }}</a></p>{% endif %}
{% endblock %}"#
)]
struct NoticeView<'a> {
    lang: &'a str,
    subject: &'a str,
    lines: &'a [String],
    link: Option<&'a str>,
    why: &'a str,
    manage_url: &'a str,
    manage_label: &'a str,
    legal: &'a str,
    postal: &'a str,
}

/// The words of `id` for `person`, `{link}` filled with their own signed link (D-1761); a
/// template that needs a value the notice lacks, `{link}` included, is an error.
fn words(n: &Parsed, id: &str, link: Option<&str>) -> Result<String, EmailError> {
    let mut pairs: Vec<(&str, &str)> = n
        .values
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    pairs.extend(link.map(|l| ("link", l)));
    let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
    let text = registry.render(id, Language::En, false, &pairs);
    Ok(text.map_err(|_| EmailError::Template)?.body)
}

/// CARD-020: "<short_name>: New <category> job in <town>. Quote by <time>." from the card's
/// values; the short name is the brand's (WORD-008, D-1932).
fn card_subject(n: &Parsed) -> String {
    let value = |key: &str| {
        let found = n.values.iter().find(|(k, _)| k == key);
        found.map_or("", |(_, v)| v.as_str())
    };
    let (trade, town, time) = (value("trade"), value("town"), value("time"));
    let short = short_name(Language::En);
    format!("{short}: New {trade} job in {town}. Quote by {time}.")
}

/// CARD-021, CARD-020: an EMERGENCY card's own subject, else the card's CARD-020 subject, else
/// the first sentence of `body`.
fn subject_of(n: &Parsed, body: &str) -> String {
    match (&n.emergency, &n.card) {
        (Some([subject, _]), _) => subject.clone(),
        (None, Some(_)) => card_subject(n),
        (None, None) => body
            .split_inclusive(". ")
            .next()
            .unwrap_or(body)
            .trim()
            .to_owned(),
    }
}

/// BIZ-019, CARD-020, CARD-021, PRIV-027, SEC-028: the email to `person`: an EMERGENCY card's
/// first line, the notice's words, its `{link}` as a link of its own below them (and, for a card,
/// the card, the WORD-002 statement and one link to the signed-in job page; no image), in the
/// layout with the business footer, under [`subject_of`].
fn render(sender: &NoticeSender, n: &Parsed, link: Option<&str>) -> Result<Rendered, EmailError> {
    const MARK: &str = "\u{1}";
    let marked = words(n, &n.template, Some(MARK))?;
    if marked.contains(MARK) && link.is_none() {
        return Err(EmailError::Template);
    }
    let body = marked.replace(MARK, "").trim_end().to_owned();
    let subject = subject_of(n, &body);
    let mut lines: Vec<String> = n.emergency.iter().map(|[_, f]| f.clone()).collect();
    lines.push(body);
    let mut page = link.filter(|_| marked.contains(MARK));
    if let Some([card, statement, url]) = &n.card {
        lines.extend([card.clone(), statement.clone()]);
        page = Some(url.as_str());
    }
    laid_out(sender, (subject, &lines), page)
}

/// SEC-028: `lines` and the optional `page` link in the email layout with the business footer,
/// as HTML and plain text, under `subject` (English, BIZ-018).
fn laid_out(
    sender: &NoticeSender,
    (subject, lines): (String, &[String]),
    page: Option<&str>,
) -> Result<Rendered, EmailError> {
    let (why, manage_label) = footer_lines(Audience::Business, Language::En);
    let (portal, legal) = (PORTAL.to_string(), legal_name(Language::En));
    let view = NoticeView {
        lang: "en",
        subject: &subject,
        lines,
        link: page,
        why: &why,
        manage_url: &portal,
        manage_label,
        legal,
        postal: &sender.postal,
    };
    let html = view.render().map_err(|_| EmailError::Template)?;
    let page = page.map(|u| format!("{u}\n")).unwrap_or_default();
    let plain = format!(
        "{}\n{page}\n--\n{why}\n{manage_label}: {portal}\n{legal}, {}\n",
        lines.join("\n"),
        sender.postal
    );
    Ok(Rendered {
        subject,
        html,
        plain,
    })
}

/// PICK-037: "25" for 2500 cents, "12.50" for 1250: the fixed fee as the body shows it.
fn dollars(cents: u64) -> String {
    match cents % 100 {
        0 => (cents / 100).to_string(),
        rest => format!("{}.{rest:02}", cents / 100),
    }
}

/// PICK-037's subject: an emergency reminder's own (`n.emergency`), else the notice's own words
/// up to its "Can't take it" sentence, as "Laftly: A homeowner picked your quote for job <n>.
/// Accept by <time>." (the EMERGENCY one for `pick_notice_emergency`).
fn pick_subject(n: &Parsed) -> Result<String, EmailError> {
    if let Some([subject, _]) = &n.emergency {
        return Ok(subject.clone());
    }
    let words = words(n, &n.template, None)?;
    let (subject, _) = words
        .split_once(" Can't take it:")
        .ok_or(EmailError::Template)?;
    Ok(subject.to_owned())
}

/// PICK-037, PICK-050, PICK-021, D-478, D-6520: the pick email: an emergency reminder's first
/// line, then the body opening with PICK-037's fee sentence ("tap Confirm and pay $<fee>", or
/// "tap Confirm" alone when no fee is due) and the "Can't take it" line, under PICK-037's subject,
/// with the recipient's own Confirm link in the link slot.
fn render_pick(
    sender: &NoticeSender,
    n: &Parsed,
    email: &PickEmail,
) -> Result<Rendered, EmailError> {
    let fee = dollars(email.fee_cents);
    let mut pairs: Vec<(&str, &str)> = n
        .values
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let facts = [("job_type", &email.job_type), ("town", &email.town)];
    pairs.extend(facts.map(|(k, v)| (k, v.as_str())));
    pairs.push(("fee", &fee));
    let id = PICK_EMAIL[usize::from(email.fee_cents == 0)];
    let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
    let body = registry.render(id, Language::En, false, &pairs);
    let body = body.map_err(|_| EmailError::Template)?.body;
    let mut lines: Vec<String> = n.emergency.iter().map(|[_, f]| f.clone()).collect();
    lines.push(body);
    laid_out(
        sender,
        (pick_subject(n)?, &lines),
        Some(email.link.expose_secret()),
    )
}

/// PICK-037, D-6494: the pick email for `person` (a mailbox), or none: no "Accept by", or no link
/// from the composition (which mints none for an end not after `now`), sends that mailbox no
/// email; a failed read there is the composition's error and fails the task (D-7412).
async fn pick_rendered(
    db: &mut PgConnection,
    (sender, checks): (&NoticeSender, &impl SendChecks),
    n: &Parsed,
    (person, now): (Uuid, Timestamp),
) -> Result<Option<Rendered>, EmailError> {
    let pick = n.pick.ok_or(EmailError::Template)?;
    let Some(ends) = n.deadline else {
        return Ok(None);
    };
    let ask = PickEmailAsk {
        pick,
        business: n.business,
        mailbox: person,
        now,
        ends,
    };
    match checks.pick_email(db, ask).await? {
        Some(email) => render_pick(sender, n, &email).map(Some),
        None => Ok(None),
    }
}

/// D-1761: `person`'s signed link, or none without a job number; a template with `{link}` then
/// fails rather than send the shared, unsigned portal address.
fn link_for(sender: &NoticeSender, n: &Parsed, person: Uuid, now: Timestamp) -> Option<String> {
    n.job
        .and_then(|job| sign_in_link(&sender.links, person, job, now + LINK_LIFE))
}

/// True only for a new email row. A pick without a link and a replay both return false.
async fn store_email(
    db: &mut PgConnection,
    (sender, checks): (&NoticeSender, &impl SendChecks),
    n: &Parsed,
    (person, now): (Uuid, Timestamp),
) -> Result<bool, EmailError> {
    let rendered = if PICK_TEMPLATES.contains(&n.template.as_str()) {
        match pick_rendered(db, (sender, checks), n, (person, now)).await? {
            Some(rendered) => rendered,
            None => return Ok(false),
        }
    } else {
        render(sender, n, link_for(sender, n, person, now).as_deref())?
    };
    let mut parts = vec![n.template.clone(), person.to_string()];
    parts.extend(n.subject.iter().map(Uuid::to_string));
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let key = IdempotencyKey::derive(&sender.secret, EMAIL_ACTION, &parts);
    let ids = (n.template.as_str(), person, n.subject.as_slice());
    let kind = audience_kind(Audience::Business);
    let args = (key.as_str(), ids, kind, false);
    let (_, created) = models::insert_email(db, args, &rendered, now).await?;
    Ok(created)
}

/// Stores the texts the gate and the line allow and returns the people who get email instead; a
/// gate that could not be read fails the notice (D-7412), never sends the person email instead.
async fn store_texts(
    db: &mut PgConnection,
    (sender, gate, lines): (&NoticeSender, &impl SendChecks, &Lines),
    n: &Parsed,
    now: Timestamp,
) -> Result<(usize, Vec<Uuid>), EmailError> {
    let (mut sent, mut fallback) = (0, Vec::new());
    let open = lines.line(Audience::Business).sender().is_some();
    for &(person, phone) in &n.texts {
        if !open || !gate.may_text(db, n.business, phone).await? {
            fallback.push(person);
            continue;
        }
        let link = link_for(sender, n, person, now);
        let body = words(n, &n.text_template, link.as_deref())?;
        let text = NewText {
            template_id: &n.text_template,
            subject: &n.subject,
            recipient: phone,
            relation: Relation::Business,
            body: &body,
        };
        let (_, created) = enqueue(db, &sender.secret, &text)
            .await
            .map_err(|_| EmailError::Database)?;
        sent += usize::from(created);
    }
    Ok((sent, fallback))
}

/// D-1828: fills `{time}` at the send. A card's `quote_hours` count from `now` (CARD-020: the
/// 24-hour window starts when the notice goes, so a night card held to 8 a.m. says 8 a.m. the next
/// day); a pick notice's "Accept by" is `checks.accept_by` (false: the pick moved on, send
/// nothing; its error fails the task, D-7403); a notice whose time is null uses its [`UNTIMED`]
/// variant. A given time is kept.
async fn set_time(
    db: &mut PgConnection,
    checks: &impl SendChecks,
    n: &mut Parsed,
    now: Timestamp,
) -> Result<bool, EmailError> {
    if n.values.iter().any(|(k, _)| k == "time") {
        return Ok(true);
    }
    let due = if let Some(hours) = n.quote_hours {
        Some(now + SignedDuration::from_hours(hours))
    } else if PICK_TEMPLATES.contains(&n.template.as_str()) {
        let pick = n.pick.ok_or(EmailError::Template)?;
        match checks.accept_by(db, pick, now).await? {
            Some(due) => Some(due),
            None => return Ok(false),
        }
    } else {
        None
    };
    n.deadline = due;
    match due.and_then(|t| clock(t.as_second())) {
        Some(time) => n.values.push(("time".to_owned(), time)),
        None => untimed(n)?,
    }
    Ok(true)
}

/// Switches a notice with no time to its [`UNTIMED`] variant, when it has one (FEE-038).
fn untimed(n: &mut Parsed) -> Result<(), EmailError> {
    let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
    for id in [&mut n.template, &mut n.text_template] {
        let other = format!("{id}{UNTIMED}");
        if registry.template(&other, Language::En).is_some() {
            *id = other;
        }
    }
    Ok(())
}

/// The [`BUSINESS_NOTICE_KIND`] notice at `now` (see the module docs): held as a whole at night
/// unless it is an EMERGENCY card (CARD-021, QH-004, QH-005, BIZ-037) or an EMERGENCY pick notice
/// with people to email at night, which goes to them alone, or one just made by day, which goes to
/// everyone by email (PICK-044, D-7599), otherwise every text and
/// email stored; safe to run twice (JOB-006, SEC-018).
///
/// # Errors
/// [`EmailError::Template`] for a malformed payload (an `emergency: true` one without its
/// `subject` or `first_line` included) or render, [`EmailError::Database`] otherwise.
pub async fn business_notice(
    db: &mut PgConnection,
    (sender, gate, lines): (&NoticeSender, &impl SendChecks, &Lines),
    (task_id, payload): (i64, &Value),
    now: Timestamp,
) -> Result<NoticeOutcome, EmailError> {
    let mut n = parse(payload).ok_or(EmailError::Template)?;
    if n.emergency.is_none()
        && let Some(until) = held_until(now)
        && !n.narrow_to_night()
        && !n.goes_at_once(now)
    {
        let mut again = NewTask::new(BUSINESS_NOTICE_KIND, payload.clone(), until);
        again.dedupe_key = Some(format!("{BUSINESS_NOTICE_KIND}.held.{task_id}"));
        laftly_core::api::enqueue(db, &again)
            .await
            .map_err(|_| EmailError::Database)?;
        return Ok(NoticeOutcome::Held { until });
    }
    if !set_time(db, gate, &mut n, now).await? {
        return Ok(NoticeOutcome::Dropped);
    }
    let (texts, fallback) = store_texts(db, (sender, gate, lines), &n, now).await?;
    let people: std::collections::BTreeSet<_> = n.to.iter().copied().chain(fallback).collect();
    let mut emails = 0;
    for &person in &people {
        emails += usize::from(store_email(db, (sender, gate), &n, (person, now)).await?);
    }
    Ok(NoticeOutcome::Sent { emails, texts })
}

/// What the worker's [`BUSINESS_NOTICE_KIND`] handler holds: the sender, the composition's
/// [`SendChecks`] and the worker's clock (D-1826 (1), D-2203).
pub struct NoticeWorker<C> {
    /// The keys and the footer's checked postal line.
    pub sender: NoticeSender,
    /// `businesses::api::may_text` and `picks::api::notice_sent`, supplied by `server`.
    pub checks: C,
    /// The worker's clock; its now is the send time (`{time}`, the night rule).
    pub clock: Arc<dyn Clock>,
}

/// BIZ-019, CARD-020, CARD-021, QH-005, TXT-035 (T313, D-2203): the [`BUSINESS_NOTICE_KIND`]
/// handler: the stored [`Lines`] (`load_lines`, with the sender's business number, D-3882) and
/// [`business_notice`] at the clock's now, in one transaction; a retry stores nothing twice.
///
/// # Errors
/// A fixed sentence for a malformed notice or a failed statement; the queue tries again.
pub async fn run_business_notice<C: SendChecks>(
    pool: PgPool,
    worker: Arc<NoticeWorker<C>>,
    task: Claimed,
) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("business notice could not be stored");
    let now = worker.clock.now();
    let mut tx = pool.begin().await.map_err(|_| FAILED)?;
    let lines = load_lines(&mut tx, (None, worker.sender.business.clone()))
        .await
        .map_err(|_| FAILED)?;
    let parts = (&worker.sender, &worker.checks, &lines);
    business_notice(&mut tx, parts, (task.id, &task.payload), now)
        .await
        .map_err(|e| match e {
            EmailError::Template => HandlerError("business notice is malformed"),
            _ => FAILED,
        })?;
    tx.commit().await.map_err(|_| FAILED)
}

/// CARD-019, TD-TXT-22: how many of `businesses` had their card notice for `job` accepted by the
/// email provider (sent, and not every such email hard-bounced) or by the texting provider, in
/// one statement however many there are (L-2925).
///
/// # Errors
/// [`EmailError::Database`].
pub async fn card_notices_accepted(
    db: &mut PgConnection,
    job: Uuid,
    businesses: &[Uuid],
) -> Result<u32, EmailError> {
    let accepted = sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM unnest($3::uuid[]) AS b (id) \
         WHERE EXISTS (SELECT 1 FROM messaging.email_outbox o WHERE o.template_id = $1 \
         AND o.subject_ids @> ARRAY[$2, b.id]::uuid[] AND o.status = 'sent' AND NOT EXISTS \
         (SELECT 1 FROM messaging.email_event e WHERE e.provider_id = o.provider_id \
         AND e.kind = 'email.bounced')) OR EXISTS (SELECT 1 FROM messaging.outbox t \
         WHERE t.template_id = $1 AND t.subject_ids @> ARRAY[$2, b.id]::uuid[] \
         AND t.status = 'sent')",
        JOB_CARD_TEMPLATE,
        job,
        businesses
    )
    .fetch_one(db)
    .await
    .map_err(|_| EmailError::Database)?;
    u32::try_from(accepted).map_err(|_| EmailError::Database)
}

#[cfg(test)]
mod token_tests {
    //! TD-WEB-11 (WEB-027, D-3878): a notice email with its link, layout included, holds only
    //! section 2's colours and no text under 16 px. Fake keys, IDs and link only.

    use laftly_core::api::IdSecret;
    use secrecy::SecretString;
    use sqlx::types::Uuid;

    use super::{MailboxKind, NoticeSender, Parsed, render};
    use crate::checkin_email::design_tokens::{off_token_colours, small_font_sizes};

    /// TD-WEB-11: the release notice and its sign-in link use only design tokens.
    #[test]
    fn td_web_11_notice_email_uses_only_design_tokens() {
        let key = SecretString::from("test-only-link-secret-not-a-real-key".to_owned());
        let secret = SecretString::from("fake-email-key-secret-0000000003".to_owned());
        let links = IdSecret::new(1, key).expect("secret");
        let postal = "PO Box 1234, Lake Havasu City, AZ 86405";
        let sender = NoticeSender::new((secret, links), postal, MailboxKind::PoBox).expect("ok");
        let notice = Parsed {
            template: "release_notice".to_owned(),
            text_template: "release_text".to_owned(),
            business: Uuid::from_u128(0xb1),
            pick: None,
            deadline: None,
            subject: Vec::new(),
            job: Some(1042),
            quote_hours: None,
            to: Vec::new(),
            texts: Vec::new(),
            values: vec![("job".to_owned(), "1042".to_owned())],
            card: None,
            emergency: None,
            night_to: Vec::new(),
            at_once_until: None,
        };
        let link = Some("https://example.test/s/fake-link");
        let mail = render(&sender, &notice, link).expect("renders");
        assert!(off_token_colours(&mail.html).is_empty(), "{}", mail.html);
        assert!(small_font_sizes(&mail.html).is_empty(), "{}", mail.html);
        assert!(
            mail.html.contains("fake-link\" style=\"color:#245849;"),
            "{}",
            mail.html
        );
    }
}

#[cfg(test)]
mod night_tests {
    //! QH-004, BIZ-037, D-7591: who an emergency pick notice is narrowed to at night. Fake IDs.

    use jiff::Timestamp;
    use serde_json::{Value, json};
    use sqlx::types::Uuid;

    use super::{Parsed, parse};

    const DAY: Uuid = Uuid::from_u128(0xd1);
    const NIGHT: Uuid = Uuid::from_u128(0xd2);

    fn body(template: &str, night_to: &[Uuid]) -> Value {
        let texts = json!([{"mailbox": DAY, "phone": Uuid::from_u128(0xf1)}]);
        json!({
            "template": template, "business": Uuid::from_u128(0xb1), "to": [DAY, NIGHT],
            "texts": texts, "night_to": night_to, "values": {"job": 1042},
        })
    }

    fn notice(template: &str, night_to: &[Uuid]) -> Parsed {
        parse(&body(template, night_to)).expect("a notice")
    }

    /// Only the switched-on people, by email: the texts of a business that chose text go too.
    #[test]
    fn a_night_emergency_pick_goes_to_its_night_people_with_no_text() {
        let mut n = notice("pick_notice_emergency", &[NIGHT]);
        assert!(n.narrow_to_night());
        assert_eq!(n.to, [NIGHT]);
        assert!(n.texts.is_empty(), "no text at night");
    }

    /// With nobody switched on, or on any other notice, nothing changes and the notice is held.
    #[test]
    fn any_other_notice_is_held_whole() {
        for (template, night) in [
            ("pick_notice_emergency", &[][..]),
            ("pick_notice", &[NIGHT]),
        ] {
            let mut n = notice(template, night);
            assert!(!n.narrow_to_night(), "{template}");
            assert_eq!((n.to.len(), n.texts.len()), (2, 1), "{template}");
        }
    }
    /// D-7599: a day pick's notice goes until its last second, then is held; `to` stays whole and no
    /// text goes.
    #[test]
    fn a_day_pick_goes_at_once_until_its_time_with_no_text() {
        let second = |t: i64| Timestamp::from_second(t).expect("second");
        let grace = |template: &str| {
            let mut payload = body(template, &[]);
            payload["at_once_until"] = json!(1_000);
            parse(&payload).expect("a notice")
        };
        let mut late = grace("pick_notice_emergency");
        assert!(!late.goes_at_once(second(1_001)));
        assert_eq!(late.texts.len(), 1, "held whole");
        let mut in_time = grace("pick_notice_emergency");
        assert!(in_time.goes_at_once(second(1_000)));
        assert_eq!(in_time.to, [DAY, NIGHT]);
        assert!(in_time.texts.is_empty(), "no text at night");
        assert!(!grace("pick_notice").goes_at_once(second(1_000)), "held");
        assert!(!notice("pick_notice_emergency", &[]).goes_at_once(second(0)));
    }

    /// A time that is not a whole second is a malformed notice.
    #[test]
    fn a_malformed_time_is_refused() {
        for bad in [json!("soon"), json!(1.5)] {
            let mut payload = body("pick_notice_emergency", &[]);
            payload["at_once_until"] = bad;
            assert!(parse(&payload).is_none());
        }
    }
}

#[cfg(test)]
mod list_tests {
    //! L-2080: a recipient list of the wrong shape fails the notice, never empties it.

    use serde_json::json;
    use sqlx::types::Uuid;

    use super::ids;

    #[test]
    fn only_a_missing_list_reads_as_empty() {
        let id = Uuid::from_u128(7);
        assert_eq!(ids(&json!([id.to_string()])), Some(vec![id]));
        assert_eq!(ids(&json!([])), Some(Vec::new()));
        assert_eq!(ids(&json!(null)), Some(Vec::new()));
        for wrong in [
            json!(id.to_string()),
            json!({"0": id}),
            json!(7),
            json!([7]),
        ] {
            assert_eq!(ids(&wrong), None, "{wrong}");
        }
    }
}
