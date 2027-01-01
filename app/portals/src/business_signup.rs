//! The business sign-up screens: the form, the code steps, what the business does, and done.
//!
//! This module renders and validates each screen. `server::business_signup` chooses the next one.
//! Never break: nothing is stored without the ticked agreement, and the stored wording is the
//! wording that was shown. The code goes only to the contact on the license record.
//! Requirements: BIZ-002, BIZ-004, BIZ-022, BIZ-024, BIZ-026, BIZ-027, BIZ-030, BIZ-031, BIZ-036,
//! BIZ-040, BIZ-042, BIZ-049, BIZ-052, BIZ-058, LIC-011, LIC-047, WEB-019, WEB-024, PICK-041,
//! PICK-049, CARD-001, A11Y-010, A11Y-012, A11Y-013, A11Y-030, CON-019, TXT-035.

use std::fmt;
use std::ops::Deref;

use askama::Template;
use jiff::Timestamp;
use laftly_adapters::api::PaymentsAdapter;
use laftly_businesses::api::{
    Acting, ConsentChannel, ConsentError, EmailCheckError, ReviewLinks, SenderLink, SignUpForm,
    SignedUp, SignupError, TeamError, add_owner, consent_box, link_phone, record_consent,
};
use laftly_businesses::api::{
    BusinessesError, ServiceArea, ServiceAreaProblem, service_area, towns as stored_towns,
};
use laftly_businesses::api::{CONSENT_VERSION, consent_wording, start_signup_check};
use laftly_businesses::api::{
    ContactKind, FeeNumbers, MaskedContact, NUMBER_OLD_BUTTON, SOMEONE_ELSE_LINE, STOP_FIX_BUTTON,
    fee_summary, fix_record_lines, record_sign_up, record_stored_signup, trade_count,
    with_customer,
};
use laftly_businesses::api::{
    REPEAT_FREE_DAYS, RecordedSignUp, save_review_links, waitlist_line, whole_dollars,
};
use laftly_core::api::{IdSecret, LinkKind, LinkSalt, LinkToken, link_token};
use laftly_licensing::api::ClassMap;
use laftly_payments::api::Tier;
use laftly_picks::api::{ConfirmSettings, WindowRules};
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use subtle::ConstantTimeEq;

use crate::business_portal::kind_words;
use crate::pick_flow::PageLanguage;

mod capability;
mod words;
pub use capability::{
    CAPABILITY_ROUTE, CAPABILITY_SAVE_STEP, CapabilityPage, CapabilityProblem, CapabilityStep,
    CapabilityValues, capability_page, capability_summary,
};
pub use words::{PHONE_ON_SIGN_UP, ROC_MISSING};

// --- How the sign-up screens fit together -------------------------------------------------------
// The form ([`Screen`]) asks for the names, the trades, the license numbers,
// the email, the review links and how to be told about jobs. The fee box sits
// above the Terms link and its numbers come from the fee settings. Anyone may
// fill the form in; the identity code still goes only to the contact on the
// license record.
//
// Then come the identity code or a mailed letter, the email code, what the
// business does and where ([`capability_page`]), and the done screen. A refused
// form comes back with what was typed ([`Entered`]) and the reason beside the
// field. A tick is shown again only when it was in that same post, never from
// anything stored.
//
// Agreement: the box is never ticked for the business, and what is stored must
// be the wording it saw. The channel is chosen in the browser but the wording
// is rendered on the server, so the form carries the channels its wording named
// and a seal over them. [`ChannelPost::parse`] keeps those channels only when
// the seal is right. If they don't cover the choice, the form comes back with
// the right wording and nothing is stored.
//
// [`submit_stored_signup`] writes the sign-up, the owner, the text phone, one
// consent row per channel and the email check in one transaction.
//
// Spanish uses `templates/es_business_signup.html` with the same fields. It is
// a draft until a native speaker has reviewed it. The consent wording stays
// what the record stores.

/// The sign-up's path on laftly.com; each step posts to a path under it.
pub const SIGNUP_ROUTE: &str = "/b/signup";
/// BIZ-024, CON-019: the form posts here.
pub const SIGNUP_FORM_ROUTE: &str = "/b/signup/start";
/// BIZ-026: "Send the code" on the contact screen and "Send a new code" by the identity code.
pub const CODE_SEND_ROUTE: &str = "/b/signup/send";
/// BIZ-026: "That number is old" and "Stop, I'll fix my record first".
pub const NUMBER_OLD_ROUTE: &str = "/b/signup/old";
/// BIZ-026: "Mail the letter".
pub const LETTER_ROUTE: &str = "/b/signup/letter";
/// BIZ-002, BIZ-026: the identity code sent to the record contact.
pub const IDENTITY_CHECK_ROUTE: &str = "/b/signup/identity-code";
/// BIZ-040, BIZ-042: the code emailed to the sign-up address.
pub const EMAIL_CHECK_ROUTE: &str = "/b/signup/email-code";
/// BIZ-042: the email code's resend button.
pub const EMAIL_RESEND_ROUTE: &str = "/b/signup/email-code/resend";

// --- The words around the form ------------------------------------------------------------------
// The notice line follows the business-texting switch: while it is off, no
// screen offers texts. The numbers in the fee box come from the fee settings,
// never typed here.

/// WEB-024: the notice line while business texting is off, English and Spanish.
/// Both Spanish lines here are drafts until a native speaker reviews them, as the Spanish text
/// templates are (`messaging/templates/es.json`, `"draft": true`).
pub const NOTICE_OFF: [&str; 2] = [
    "Job requests and picks come by email. We don't text or call businesses.",
    "Las solicitudes de trabajo y las selecciones llegan por correo electrónico. No enviamos \
mensajes de texto ni llamamos a los negocios.",
];
/// WEB-024, TXT-035, WORD-001: the notice line while business texting is on, English and Spanish,
/// with the brand file's display name and its Spanish form.
#[must_use]
pub fn notice_on() -> [String; 2] {
    let brand = laftly_core::api::brand();
    [
        format!(
            "Choose how you get job requests and picks: email, text or both. {} never calls you \
with a recording.",
            brand.display_name()
        ),
        format!(
            "Elija cómo recibir las solicitudes de trabajo y las selecciones: correo electrónico, \
texto o ambos. {} nunca le llama con una grabación.",
            brand.es().display_name()
        ),
    ]
}

/// LIC-047: the pest-control attestation and its record categories.
pub const PEST_ATTESTATION: &str =
    "I hold an active Arizona Department of Agriculture pest-management business license";

/// WEB-024, TXT-035: the notice line for the business-texting switch, in `language`, with
/// its `lang` code: the sign-up page is English, so a Spanish line is marked `lang="es"` (A11Y).
#[must_use]
pub fn notice_line(texting_on: bool, language: PageLanguage) -> (String, &'static str) {
    let [en, es] = if texting_on {
        notice_on()
    } else {
        NOTICE_OFF.map(String::from)
    };
    match language {
        PageLanguage::En => (en, "en"),
        PageLanguage::Es => (es, "es"),
    }
}

/// BIZ-030: the fee box's numbers from the fee settings: the three tiers
/// (`payments::api::Tier::cents`), the Confirm window and the emergency window.
#[must_use]
pub fn fee_numbers(confirm: ConfirmSettings, rules: WindowRules) -> FeeNumbers {
    FeeNumbers {
        tier_cents: Tier::ALL.map(Tier::cents),
        confirm_minutes: confirm.window_minutes,
        emergency_minutes: rules.emergency_minutes,
    }
}

// --- The done screen ----------------------------------------------------------------------------
// How many businesses do the trade so far, and the open jobs this one could
// quote on. Read here because `businesses` may not call `quotes`.

/// What the done screen counts (BIZ-031): the trade's name, its <n>, whether the business only
/// joined the waitlist, and the open jobs it can quote now (only once active).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoneFacts {
    /// The trade's name as shown, for example "Plumbing".
    pub trade: String,
    /// The businesses in the trade, counted as `businesses::api::trade_count` does.
    pub count: u32,
    /// Joined only the waitlist.
    pub waitlist: bool,
    /// The carded jobs still waiting for quotes, oldest first.
    pub open_jobs: Vec<Uuid>,
}

/// Why the done screen's facts could not be read; no value is carried (R5).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("the sign-up done screen could not be read")]
pub struct DoneError;

/// BIZ-031, CARD-018: the done screen's facts for `business` in trade `(code, name)`; the
/// open jobs are read only when `active` (`quotes::api::open_card_jobs`).
///
/// # Errors
/// [`DoneError`] when a read fails.
pub async fn done_facts(
    db: &mut PgConnection,
    business: Uuid,
    (category, trade): (&str, &str),
    (waitlist, active): (bool, bool),
) -> Result<DoneFacts, DoneError> {
    let count = trade_count(db, business, category, waitlist).await;
    let open_jobs = if active {
        let open = laftly_quotes::api::open_card_jobs(db, business).await;
        open.map_err(|_| DoneError)?
    } else {
        Vec::new()
    };
    Ok(DoneFacts {
        trade: trade.to_owned(),
        count: count.map_err(|_| DoneError)?,
        waitlist,
        open_jobs,
    })
}

/// BIZ-031: the done screen's lines and job links. One business so
/// far reads "the first", since "one of 1" is not plain English.
#[must_use]
pub fn done_lines(f: &DoneFacts) -> (Vec<String>, Vec<(String, String)>) {
    let (n, t) = (f.count, &f.trade);
    if f.waitlist {
        let who = if n == 1 {
            "the first business waiting".to_owned()
        } else {
            format!("one of {n} businesses waiting")
        };
        let line = format!(
            "You're on the waitlist for {t}, {who}. We'll email you once when it opens; your join date is kept."
        );
        return (vec![line, waitlist_line()], Vec::new());
    }
    let one_of = if n == 1 {
        format!("You're the first {t} business so far.")
    } else {
        format!("You're one of {n} businesses in {t} so far.")
    };
    let k = f.open_jobs.len();
    if k == 0 {
        let line =
            format!("{one_of} We'll tell you once, by email, when requests in your trade start.");
        return (vec![line], Vec::new());
    }
    let jobs = if k == 1 { "job" } else { "jobs" };
    let links = f.open_jobs.iter().enumerate();
    let links = links.map(|(i, j)| (format!("/b/jobs/{j}"), format!("Open {t} job {}", i + 1)));
    (
        vec![format!("{k} open {t} {jobs} you can quote now"), one_of],
        links.collect(),
    )
}

// --- The screens --------------------------------------------------------------------------------
// One value per screen, each with only what that screen shows. The English and
// the Spanish template render the same values.

/// One sign-up screen (BIZ-024, BIZ-026, BIZ-030, BIZ-031).
#[derive(Debug, Clone, Copy)]
pub enum Screen<'a> {
    /// The form: the category list with "Open now" or "Coming later" (BIZ-021) and the fee box.
    Form(&'a [(String, &'static str)]),
    /// Before any code: the record contact the code goes to, and a landline on the record, if any.
    Contact(&'a MaskedContact, Option<&'a MaskedContact>),
    /// "That number is old": saved, with the typical list delay in days.
    NumberOld(u32),
    /// Before a letter: the address's town and ZIP, and the typical list delay in days.
    Letter(&'a MaskedContact, u32),
    /// The done screen.
    Done(&'a DoneFacts),
    /// The form again after a refused name, license number or link, with what was typed and the
    /// reason by its field (BIZ-022, BIZ-052).
    FormAgain(&'a [(String, &'static str)], &'a Entered<'a>),
    /// The base ZIP and service radius, after the towns question (BIZ-058, BIZ-049).
    ServiceArea(&'a AreaEntered<'a>),
    /// After `Contact`: the code sent to the masked record contact, and a refused or expired one
    /// (BIZ-002, BIZ-026, A11Y-030).
    IdentityCode(&'a MaskedContact, Option<CodeProblem>),
    /// The code emailed to the sign-up address, with the resend button (BIZ-040, BIZ-042).
    EmailCode(Option<CodeProblem>),
    /// After the email code, a flagged sign-up waits in needs review: no facts, no date, no code
    /// (BIZ-016, BIZ-020).
    Review,
}

// --- The code screens ---------------------------------------------------------------------------
// One field for the whole code, which accepts a paste and the phone's own code
// suggestion. A wrong code comes back with the reason beside the field. The
// screen never says whose number or address the code went to beyond its masked
// form.

/// A11Y-030, BIZ-002, BIZ-040: why a typed sign-up code was refused, shown beside the code field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeProblem {
    /// The code does not match.
    Refused,
    /// The code has expired.
    Expired,
}

impl CodeProblem {
    /// A11Y-030: the message in the summary and beside the field.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Refused => "That code doesn't match. Check it and type it again.",
            Self::Expired => "That code has expired. Use the button below to get a new one.",
        }
    }
}

/// BIZ-016: the review screen's title.
const REVIEW_TITLE: &str = "We're checking your sign-up by hand";
/// BIZ-016, BIZ-020: the review screen's one line: it waits for review and its
/// status comes by email; no decision time, code, start date or name.
const REVIEW_LINE: &str = "Some sign-ups wait for a review by hand before they go live. We'll email you to say where yours stands.";

/// BIZ-042: the email code's hint, word for word.
pub const NO_EMAIL_HINT: &str = "No email? Check your Spam or Junk folder.";

// --- The service area ---------------------------------------------------------------------------
// A base ZIP and how many miles the business travels, asked after the towns.
// Both are carried as hidden fields, so the check screen can read them back
// before anything is saved.

/// Where the service-area screen posts (BIZ-058).
pub const SERVICE_AREA_ROUTE: &str = "/b/signup/service-area";
/// The radius question, with draft wording; its Spanish draft waits for the owner's review with the
/// other texts (BIZ-058, WORD-028).
pub const RADIUS_QUESTION: &str = "How many miles will you travel for a job?";

/// BIZ-058, A11Y-030: the form field a service-area problem links to.
#[must_use]
pub const fn area_field(p: ServiceAreaProblem) -> &'static str {
    match p {
        ServiceAreaProblem::BaseZip => "base_zip",
        ServiceAreaProblem::Radius => "radius",
    }
}

/// BIZ-058, A11Y-030: what to do about a service-area problem, in the summary and by the field.
#[must_use]
pub const fn area_message(p: ServiceAreaProblem) -> &'static str {
    match p {
        ServiceAreaProblem::BaseZip => "Enter your 5-digit base ZIP code.",
        ServiceAreaProblem::Radius => "Enter a number of miles from 1 to 100, like 25.",
    }
}

/// What the service-area screen shows (BIZ-058, A11Y-012): the typed values, kept after a
/// refusal, the problems from `ServiceArea::parse`, and the other sign-up answers as hidden
/// fields ([`CapabilityValues::carried`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct AreaEntered<'a> {
    /// The typed base ZIP.
    pub base_zip: &'a str,
    /// The typed radius.
    pub radius: &'a str,
    /// The refused fields, in page order; empty at first render.
    pub problems: &'a [ServiceAreaProblem],
    /// The other answers, posted again as hidden fields.
    pub carried: &'a [(&'static str, String)],
}

impl AreaEntered<'_> {
    /// The message by `field`, if it was refused (A11Y-030).
    fn error_for(&self, field: &str) -> Option<&'static str> {
        let found = self.problems.iter().find(|p| area_field(**p) == field);
        found.map(|p| area_message(*p))
    }

    /// WEB-019, A11Y-030: [`Self::error_for`] in Spanish, for the Spanish page.
    fn es_error_for(&self, field: &str) -> Option<&'static str> {
        self.error_for(field).map(|m| es_words(m).unwrap_or(m))
    }

    /// The carried answers to post again as hidden fields, less `base_zip` and `radius`, which
    /// this screen posts as its own inputs, so neither is ever posted twice (BIZ-058).
    fn hidden(&self) -> impl Iterator<Item = &(&'static str, String)> {
        let own = |n: &str| n == "base_zip" || n == "radius";
        self.carried.iter().filter(move |(n, _)| !own(n))
    }
}

/// BIZ-030, BIZ-058: the service area read back on the check screen.
#[must_use]
pub fn service_area_lines(area: &ServiceArea) -> [String; 2] {
    [
        format!("Base ZIP code: {}", area.base_zip()),
        format!("Miles you travel for a job: {}", area.radius_miles()),
    ]
}

/// Whether the business has towns served and a base ZIP with a radius. Only tests call this: the
/// served sign-up does not ask it (BIZ-049, BIZ-058).
///
/// # Errors
/// `BusinessesError::Database`.
pub async fn signup_can_finish(
    db: &mut PgConnection,
    business: Uuid,
) -> Result<bool, BusinessesError> {
    let has_towns = !stored_towns(db, business).await?.is_empty();
    Ok(has_towns && service_area(db, business).await?.is_some())
}

// --- A refused form -----------------------------------------------------------------------------
// What was typed comes back with the reason beside the field, so nobody types
// a form twice. The debug form of this struct leaves out the email and the
// phone.

/// What the business typed into the form, shown again with the reason when one field is refused
/// (BIZ-022, BIZ-052, LIC-011, A11Y-012). The fields post as
/// `business_name`, `trade_name`, `roc_number`, `btr_number`, `city_license_number`,
/// `google_link`, `yelp_link`, `email`, `text_phone`, `category`, `pest_license` and `consent`;
/// the server checks them, so none carries `required`. Its `Debug` never shows the email or phone.
#[derive(Clone, Copy, Default)]
pub struct Entered<'a> {
    /// The business name (required by the server).
    pub business_name: &'a str,
    /// The trade name or DBA.
    pub trade_name: &'a str,
    /// The ROC license number.
    pub roc_number: &'a str,
    /// The Board of Technical Registration number.
    pub btr_number: &'a str,
    /// The city license number of a no-license business (LIC-011).
    pub city_license_number: &'a str,
    /// The Google Business Profile link (BIZ-052).
    pub google_link: &'a str,
    /// The Yelp page link (BIZ-052).
    pub yelp_link: &'a str,
    /// The refused field's form name and the reason, from `businesses::api::NameRefusal` or
    /// `LinkRefusal`, or `consent` with [`refusal_problem`]'s message (CON-019).
    pub problem: Option<(&'static str, &'a str)>,
    /// The business chose texts (BIZ-036), so the consent box names texts too.
    pub text_chosen: bool,
    /// The notice choice as posted, kept on the form again (BIZ-036, A11Y-012).
    pub notice: NoticeChoice,
    /// The email as posted, shown again as the field's value (A11Y-012). Never log it.
    pub email: &'a str,
    /// The text phone as posted, shown again as the field's value (A11Y-012). Never log it.
    pub text_phone: &'a str,
    /// The category codes ticked in this post, ticked again (A11Y-012).
    pub categories: &'a [&'a str],
    /// The pest attestation was ticked in this post (LIC-047); never set from anything stored.
    pub pest_license: bool,
    /// The pest license number as posted, shown again as the field's value (A11Y-012, LIC-047).
    /// Never set from anything stored. Never log it.
    pub pest_number: &'a str,
    /// The wood-destroying pest class was ticked in this post (A11Y-012, LIC-047).
    pub pest_wood_destroying: bool,
    /// The weed-control pest class was ticked in this post (A11Y-012, LIC-047).
    pub pest_weed_control: bool,
    /// The E-SIGN box was ticked in this post (CON-019); never set from anything stored.
    pub consent: bool,
}

impl fmt::Debug for Entered<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entered")
            .field("problem", &self.problem)
            .field("text_chosen", &self.text_chosen)
            .field("notice", &self.notice)
            .field("categories", &self.categories)
            .field("pest_license", &self.pest_license)
            .field("pest_wood_destroying", &self.pest_wood_destroying)
            .field("pest_weed_control", &self.pest_weed_control)
            .field("consent", &self.consent)
            .finish_non_exhaustive()
    }
}

impl Entered<'_> {
    /// BIZ-036: the choice to check again; texts chosen with no choice posted reads as both.
    fn shown_choice(&self) -> NoticeChoice {
        if self.text_chosen && !self.notice.texts() {
            NoticeChoice::Both
        } else {
            self.notice
        }
    }
}

/// BIZ-036, TXT-035: how the business gets job requests and picks; email is the default and the
/// only choice while business texting is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoticeChoice {
    /// Email only.
    #[default]
    Email,
    /// Texts (account notices still come by email, CON-019).
    Text,
    /// Email and texts.
    Both,
}

impl NoticeChoice {
    /// Every choice, in page order.
    pub const ALL: [Self; 3] = [Self::Email, Self::Text, Self::Both];

    /// The posted `notice_channel` value.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Text => "text",
            Self::Both => "both",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Email => "Email",
            Self::Text => "Text messages",
            Self::Both => "Both",
        }
    }

    /// The choice a posted value names; anything else is `None`.
    #[must_use]
    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.value() == value)
    }

    /// BIZ-036: the choice includes texts.
    #[must_use]
    pub const fn texts(self) -> bool {
        matches!(self, Self::Text | Self::Both)
    }
}

/// CON-019, A11Y-030: the error beside the consent box when the form came without its tick.
pub const CONSENT_MISSING: &str = "Tick the box to agree to get notices. We send job requests by email, so we can't sign you up without it.";

/// CON-019, CALL-012, A11Y-030: the error beside the consent box when texts were chosen but no
/// phone came with the form (the box was ticked, so [`CONSENT_MISSING`] would mislead).
pub const TEXT_PHONE_MISSING: &str = "Add the phone number for job texts, or choose email only.";

mod submission;
pub(crate) use submission::seal_for;
pub use submission::{
    CONSENT_AGAIN, ChannelPost, OpenSignUp, Parts, SignupConsent, SignupRefusal, refusal_problem,
    save_checked_links, signup_channels,
};
use submission::{channels_value, submit_signup_on};

/// A code screen's form: where it posts, the hint under the label, and the refusal (A11Y-030).
#[derive(Debug, Clone, Copy)]
struct CodeForm {
    action: &'static str,
    hint: &'static str,
    error: Option<&'static str>,
}

#[derive(Template, Default)]
#[template(path = "business_signup.html")]
struct SignupView<'a> {
    title: &'static str,
    notice: String,
    notice_lang: &'static str,
    someone_else: &'static str,
    lines: Vec<String>,
    categories: Vec<(String, String, &'static str)>,
    pest: bool,
    pest_attestation: &'static str,
    fee_lines: Vec<String>,
    links: Vec<(String, String)>,
    buttons: Vec<(&'static str, &'static str, &'static str)>,
    csrf: &'a str,
    entered: Entered<'a>,
    area: Option<AreaEntered<'a>>,
    consent: String,
    texting_on: bool,
    choices: Vec<(&'static str, &'static str, bool)>,
    consent_channels: String,
    consent_seal: String,
    code_form: Option<CodeForm>,
}

impl SignupView<'_> {
    /// The reason shown by `field`, if it was the refused one (A11Y-030); a missing text phone
    /// shows by the phone field instead of the box.
    fn error_for(&self, field: &str) -> Option<&str> {
        let by_phone = self.phone_error().is_some();
        self.entered
            .problem
            .filter(|(f, _)| *f == field && !(by_phone && field == "consent"))
            .map(|(_, r)| r)
    }

    /// CON-019, A11Y-030: [`TEXT_PHONE_MISSING`] or the field's own error beside the text phone.
    fn phone_error(&self) -> Option<&str> {
        let missing = |r: &str| r == TEXT_PHONE_MISSING || es_words(TEXT_PHONE_MISSING) == Some(r);
        let shown = |p: &(&str, &str)| self.texting_on && (p.0 == "text_phone" || missing(p.1));
        self.entered.problem.filter(shown).map(|(_, r)| r)
    }

    /// A11Y-012, CON-019: a box (the pest attestation or the E-SIGN box) ticked again
    /// only when ticked in this same post, and never when [`CONSENT_AGAIN`] says its wording
    /// changed.
    fn ticked_again(&self, ticked: bool) -> bool {
        let again = |r: &str| r == CONSENT_AGAIN || es_words(CONSENT_AGAIN) == Some(r);
        ticked && !self.entered.problem.is_some_and(|(_, r)| again(r))
    }

    /// A11Y-012: the category `code` was ticked in this post.
    fn category_ticked(&self, code: &str) -> bool {
        self.entered.categories.contains(&code)
    }

    /// A11Y-012, LIC-047: the pest class `code` was ticked in this post.
    fn pest_category_ticked(&self, code: &str) -> bool {
        match code {
            "wood_destroying" => self.entered.pest_wood_destroying,
            "weed_control" => self.entered.pest_weed_control,
            _ => false,
        }
    }

    /// A11Y-030: the summary link's target, the field the message sits beside.
    fn problem_anchor(&self) -> String {
        match self.entered.problem {
            Some(_) if self.phone_error().is_some() => "text-phone".to_owned(),
            Some((field, _)) => field.replace('_', "-"),
            None => String::new(),
        }
    }
}

mod render;
use render::es_area_message;
pub use render::{es_words, sealed_signup_page, signup_page};

type SignupTx = sqlx::Transaction<'static, sqlx::Postgres>;

/// BIZ-021, LIC-002: where the category switches are read: the shipped file, or the stored ones
/// the served route's transaction locks.
enum Switches {
    File,
    Stored,
}

/// Stores a sign-up with the category switches read from the shipped file. Only tests call this;
/// the server uses [`submit_stored_signup`] (BIZ-021).
///
/// # Errors
/// [`SignupRefusal`] if any check or write fails.
pub async fn submit_signup<L: SenderLink>(
    pool: &PgPool,
    (stripe, id_secret, map): (&impl PaymentsAdapter, &SecretString, &ClassMap),
    fields: (&SignUpForm, &ReviewLinks),
    consent: SignupConsent<'_, L>,
    now: Timestamp,
) -> Result<SignedUp, SignupRefusal> {
    let tx = pool.begin().await;
    let tx = tx.map_err(|_| SignupRefusal::Team(TeamError::Database))?;
    let source = (tx, Switches::File);
    let open = submit_signup_on(source, (id_secret, map), fields, consent, now).await?;
    open.commit(pool, (stripe, id_secret)).await
}

/// BIZ-021, LIC-002: recheck the posted switches in the transaction holding the new
/// mailbox. The caller commits all sign-up writes together ([`OpenSignUp`]).
///
/// # Errors
/// [`SignupRefusal`] if any check or write fails.
pub async fn submit_stored_signup<L: SenderLink>(
    tx: SignupTx,
    keys: (&SecretString, &ClassMap),
    fields: (&SignUpForm, &ReviewLinks),
    consent: SignupConsent<'_, L>,
    now: Timestamp,
) -> Result<OpenSignUp, SignupRefusal> {
    submit_signup_on((tx, Switches::Stored), keys, fields, consent, now).await
}
