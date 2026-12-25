//! The business sign-up screens (BIZ-024, BIZ-026, BIZ-027, BIZ-030, BIZ-031, LIC-047, WEB-024;
//! D-179, D-254, D-288, D-312, D-366, D-417, D-462, D-493).
//!
//! [`signup_page`] renders `templates/business_signup.html` for one [`Screen`]: the form (the
//! category list with the pest attestation, and the plain-words fee box above the Terms link), the
//! masked record contact and its kind before any code, the "That number is old" saved screen, the
//! letter step with its town and ZIP, and the done screen. Every screen shows the WEB-024 notice
//! line for the business-texting switch and BIZ-024's "Someone else filling this in?" line: anyone
//! may fill in the form, the code still goes only to the record contact. [`done_facts`] reads the
//! done screen's trade count through `businesses::api` and the open jobs through `quotes::api`
//! (`businesses` cannot call `quotes`, D-491). The fee box's numbers come from the fee settings
//! ([`fee_numbers`]). The routes that read the sign-up and post its steps are wired with the
//! business portal (D-1709).
//!
//! T165 added the business name and trade name, the license numbers (ROC, Board of Technical
//! Registration, a no-license business's city license number) and the Google and Yelp links to
//! the form; [`Screen::FormAgain`] shows the form again with what was typed ([`Entered`]) and the
//! refused field's reason (BIZ-022, BIZ-052, LIC-011, PICK-041; D-2943, D-2954). The checks are
//! `businesses::api::save_business_name` and `check_links`; the `POST` is T302's.
//!
//! T155 added the capability step (BIZ-049, BIZ-004, CARD-001; D-393, D-492): [`capability_page`]
//! over `templates/capability_setup.html` shows the checklist `businesses::api::checklist_offer`
//! builds from the license map (pre-ticked, untick any, no-license extras only), then towns,
//! largest job, recurring work and after-hours, as checkboxes on one page ([`CapabilityStep::All`])
//! or one question per guided screen; [`CapabilityValues`] reads either post the same way and
//! [`capability_summary`] reads the answers back on the check screen. Saving is
//! `businesses::api::save_capability`; the route waits with the rest of sign-up (D-1709).
//!
//! T248 added the service area beside towns served (BIZ-058, BIZ-049, A11Y-010 to A11Y-013;
//! D-1518, D-3116): [`Screen::ServiceArea`] asks the base ZIP and [`RADIUS_QUESTION`] on their own
//! screen after the towns question, with every typed value kept and a focused error summary;
//! `businesses::api::ServiceArea::parse` checks them. [`CapabilityValues`] carries both as hidden
//! fields, so the check screen reads them back ([`service_area_lines`], BIZ-030), and
//! [`signup_can_finish`] is false until a business has towns and a service area.
//!
//! T268 added the E-SIGN consent box (CON-019, PICK-049; D-1715, D-3187): the form shows
//! `businesses::api::consent_box` for [`signup_channels`] (email, and texts when the business chose
//! them), never ticked; [`submit_signup`] refuses a form without the tick before anything is stored
//! ([`SignupRefusal::NoConsent`], shown as [`CONSENT_MISSING`] by the box through
//! [`Entered::problem`] on the `consent` field, [`refusal_problem`]) and a text box with no phone
//! ([`SignupRefusal::NoTextPhone`], [`TEXT_PHONE_MISSING`]), then, in one transaction with the
//! sign-up itself, records the owner, links a chosen text phone, stores one consent row per
//! channel, the checked review links and the email check (D-7423).
//!
//! T450 added the code screens and the notice-channel choice (BIZ-002, BIZ-036, BIZ-040, BIZ-042,
//! CON-019, TXT-035, A11Y-030; D-3602): one route constant per sign-up `POST` step, every form's
//! `action` taken from them; [`Screen::IdentityCode`] and [`Screen::EmailCode`] with one
//! one-time-code input and the refusal beside it ([`CodeProblem`]); while texting is on, the email,
//! text or both choice and the text phone field, always rendered, never shown or hidden by script.
//! The consent wording is rendered on the server but the channel is chosen in the browser, so the
//! form carries the channels its wording named and their seal (`link_token` over the SHA256 of
//! the length-prefixed label, channels, [`CONSENT_VERSION`] and CSRF token, [`sealed_signup_page`]);
//! [`ChannelPost::parse`] keeps the shown channels only when the seal verifies (constant time), and
//! [`ChannelPost::consent_channels`] is `None` unless they cover the choice, so `FormAgain` comes
//! back with the wording naming texts and nothing is stored. The `POST` routes are T302's.
//!
//! T488 (WEB-019, D-180, D-3144, D-4561): with `Parts.language` Spanish, every [`Screen`] step is
//! rendered through `to_spanish` and `EsSignupView` over `templates/es_business_signup.html`, the
//! same fields in Spanish (a draft for native-speaker review); the consent wording stays
//! `consent_box`'s, since that is what the consent record stores ([`es_words`]).
//!
//! T588 (A11Y-012, CON-019, D-4052): a refused post comes back with the email, the text phone and
//! the ticked categories bound in [`Entered`]; the pest attestation and the E-SIGN box show ticked
//! again only when ticked in that same post, never on a fresh form, from anything stored, or under
//! [`CONSENT_AGAIN`]. A fresh form's tags are unchanged.

use std::collections::BTreeSet;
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
    Capability, CapabilityAnswers, JobTypeChoice, LargestJob, TradeOffer, kept_ticks, pre_ticked,
};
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

mod words;
pub use words::{PHONE_ON_SIGN_UP, ROC_MISSING};

/// The sign-up's path on laftly.com; each step posts to a path under it.
pub const SIGNUP_ROUTE: &str = "/b/signup";
/// BIZ-024, CON-019, D-3602: the form posts here.
pub const SIGNUP_FORM_ROUTE: &str = "/b/signup/start";
/// BIZ-026, D-3602: "Send the code" on the contact screen and "Send a new code" by the identity code.
pub const CODE_SEND_ROUTE: &str = "/b/signup/send";
/// BIZ-026, D-288: "That number is old" and "Stop, I'll fix my record first".
pub const NUMBER_OLD_ROUTE: &str = "/b/signup/old";
/// BIZ-026: "Mail the letter".
pub const LETTER_ROUTE: &str = "/b/signup/letter";
/// BIZ-002, BIZ-026, D-3602: the identity code sent to the record contact.
pub const IDENTITY_CHECK_ROUTE: &str = "/b/signup/identity-code";
/// BIZ-040, BIZ-042, D-3602: the code emailed to the sign-up address.
pub const EMAIL_CHECK_ROUTE: &str = "/b/signup/email-code";
/// BIZ-042, D-3602: the email code's resend button.
pub const EMAIL_RESEND_ROUTE: &str = "/b/signup/email-code/resend";

/// WEB-024, D-307, D-344: the notice line while business texting is off, English and Spanish.
/// Both Spanish lines here are drafts until a native speaker reviews them, as the Spanish text
/// templates are (`messaging/templates/es.json`, `"draft": true`; D-1709).
pub const NOTICE_OFF: [&str; 2] = [
    "Job requests and picks come by email. We don't text or call businesses.",
    "Las solicitudes de trabajo y las selecciones llegan por correo electrónico. No enviamos \
mensajes de texto ni llamamos a los negocios.",
];
/// WEB-024, TXT-035, WORD-001: the notice line while business texting is on, English and Spanish,
/// with the brand file's display name and its Spanish form (D-1932, T294).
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

/// LIC-047, D-417: the pest-control attestation and its record categories.
pub const PEST_ATTESTATION: &str =
    "I hold an active Arizona Department of Agriculture pest-management business license";

/// WEB-024, TXT-035, D-493: the notice line for the business-texting switch, in `language`, with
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

/// BIZ-030, D-173: the fee box's numbers from the fee settings: the three tiers
/// (`payments::api::Tier::cents`), the Confirm window and the emergency window.
#[must_use]
pub fn fee_numbers(confirm: ConfirmSettings, rules: WindowRules) -> FeeNumbers {
    FeeNumbers {
        tier_cents: [Tier::Small, Tier::Medium, Tier::Large].map(Tier::cents),
        confirm_minutes: confirm.window_minutes,
        emergency_minutes: rules.emergency_minutes,
    }
}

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

/// BIZ-031, CARD-018, D-462: the done screen's facts for `business` in trade `(code, name)`; the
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

/// BIZ-031, D-187, D-261, D-312, D-462: the done screen's lines and job links. One business so
/// far reads "the first", since "one of 1" is not plain English (D-1710).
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
    /// reason by its field (BIZ-022, BIZ-052, D-2943).
    FormAgain(&'a [(String, &'static str)], &'a Entered<'a>),
    /// The base ZIP and service radius, after the towns question (BIZ-058, BIZ-049).
    ServiceArea(&'a AreaEntered<'a>),
    /// After `Contact`: the code sent to the masked record contact, and a refused or expired one
    /// (BIZ-002, BIZ-026, A11Y-030).
    IdentityCode(&'a MaskedContact, Option<CodeProblem>),
    /// The code emailed to the sign-up address, with the resend button (BIZ-040, BIZ-042).
    EmailCode(Option<CodeProblem>),
    /// After the email code, a flagged sign-up waits in needs review: no facts, no date, no code
    /// (BIZ-016, BIZ-020, D-3830).
    Review,
}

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

/// BIZ-016, D-3830: the review screen's title.
const REVIEW_TITLE: &str = "We're checking your sign-up by hand";
/// BIZ-016, BIZ-020, D-349, D-3830: the review screen's one line: it waits for review and its
/// status comes by email; no decision time, code, start date or name.
const REVIEW_LINE: &str = "Some sign-ups wait for a review by hand before they go live. We'll email you to say where yours stands.";

/// BIZ-042: the email code's hint, word for word.
pub const NO_EMAIL_HINT: &str = "No email? Check your Spam or Junk folder.";

/// BIZ-058: the service-area screen posts here; the route waits with the rest of sign-up (D-1709).
pub const SERVICE_AREA_ROUTE: &str = "/b/signup/service-area";
/// BIZ-058, WORD-028: the radius question, draft copy for the copy panel; its Spanish draft is in
/// `docs/for-casey-review.md` (D-3116).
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

/// BIZ-058, BIZ-049: sign-up can finish only once the business has towns served and a base ZIP
/// with a radius stored.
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

/// What the business typed into the form, shown again with the reason when one field is refused
/// (BIZ-022, BIZ-052, LIC-011, A11Y-012, D-2943, D-2954, D-4052). The fields post as
/// `business_name`, `trade_name`, `roc_number`, `btr_number`, `city_license_number`,
/// `google_link`, `yelp_link`, `email`, `text_phone`, `category`, `pest_license` and `consent`;
/// the server checks them, so none carries `required`. Its `Debug` never shows the email or phone.
#[derive(Clone, Copy, Default)]
pub struct Entered<'a> {
    /// The business name (required by the server, D-2943).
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

/// CON-019, BIZ-036, TXT-035: the channels the sign-up's consent box covers: email, plus texts
/// when the business chose them while business texting is on.
#[must_use]
pub fn signup_channels(text_chosen: bool, texting_on: bool) -> Vec<ConsentChannel> {
    let mut channels = vec![ConsentChannel::Email];
    if text_chosen && texting_on {
        channels.push(ConsentChannel::Text);
    }
    channels
}

/// CON-019, A11Y-030, D-3602: the error by the box when the posted choice is not covered by the
/// wording she saw (or its seal failed); the box comes back unticked with the right wording.
pub const CONSENT_AGAIN: &str = "You changed how you get job requests, so the agreement below changed too. Read it, then tick \
the box to agree.";

/// The channels as the form's `consent_channels` field carries them, in a fixed order.
fn channels_value(channels: &[ConsentChannel]) -> String {
    let named = [
        (ConsentChannel::Email, "email"),
        (ConsentChannel::Text, "text"),
    ];
    let kept = named.iter().filter(|(c, _)| channels.contains(c));
    kept.map(|(_, n)| *n).collect::<Vec<_>>().join(",")
}

/// The channels a posted `consent_channels` value names; anything else is `None`.
fn channels_from(value: &str) -> Option<Vec<ConsentChannel>> {
    let (e, t) = (ConsentChannel::Email, ConsentChannel::Text);
    [vec![e], vec![t], vec![e, t]]
        .into_iter()
        .find(|c| channels_value(c) == value)
}

/// CON-019, SEC-037, D-3602: the seal over the shown channels, the wording `version` and the
/// page's CSRF token: `link_token` keyed by `ID_SECRET`, its record and salt the two halves of the
/// SHA256 of the length-prefixed fields.
pub(crate) fn seal_for(
    secret: &IdSecret,
    channels: &[ConsentChannel],
    version: &str,
    csrf: &str,
) -> Option<LinkToken> {
    let named = channels_value(channels);
    let mut hash = Sha256::new();
    for field in ["signup-consent", named.as_str(), version, csrf] {
        hash.update((field.len() as u64).to_be_bytes());
        hash.update(field.as_bytes());
    }
    let digest: [u8; 32] = hash.finalize().into();
    let (record, salt) = digest.split_at(16);
    let record = Uuid::from_bytes(record.try_into().ok()?);
    let salt = LinkSalt::from_bytes(salt).ok()?;
    Some(link_token(secret, LinkKind::Action, record, &salt))
}

/// CON-019, D-3602: the posted channels, only when the posted seal is theirs for this CSRF token
/// and [`CONSENT_VERSION`], compared in constant time.
fn verify_seal(
    (secret, csrf): (&IdSecret, &str),
    channels: Option<&str>,
    seal: Option<&str>,
) -> Option<Vec<ConsentChannel>> {
    let channels = channels_from(channels?)?;
    let want = seal_for(secret, &channels, CONSENT_VERSION, csrf)?;
    let same: bool = want.as_str().as_bytes().ct_eq(seal?.as_bytes()).into();
    same.then_some(channels)
}

/// BIZ-036, CON-019, TXT-035, D-3602: the form's channel, shown-wording and phone fields as
/// posted. Its `Debug` never shows the phone.
#[derive(Debug)]
pub struct ChannelPost {
    /// The notice choice; email whenever business texting is off (TXT-035).
    pub choice: NoticeChoice,
    /// The typed text phone, only while texts are chosen and texting is on. Never log it.
    pub text_phone: Option<SecretString>,
    /// The channels the shown wording named, only when their seal verified.
    pub shown: Option<Vec<ConsentChannel>>,
    texting_on: bool,
}

impl ChannelPost {
    /// BIZ-036, CON-019, TXT-035: reads `notice_channel`, `text_phone`, `consent_channels` and
    /// `consent_seal`; the caller passes `ID_SECRET` and the page's CSRF token.
    #[must_use]
    pub fn parse(pairs: &[(String, String)], texting_on: bool, seal: (&IdSecret, &str)) -> Self {
        let field = |name: &str| {
            pairs
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_str())
        };
        let posted = field("notice_channel").and_then(NoticeChoice::from_value);
        let choice = posted.filter(|_| texting_on).unwrap_or_default();
        let phone = field("text_phone").map(str::trim);
        let phone = phone.filter(|p| choice.texts() && !p.is_empty());
        Self {
            choice,
            text_phone: phone.map(|p| SecretString::from(p.to_owned())),
            shown: verify_seal(seal, field("consent_channels"), field("consent_seal")),
            texting_on,
        }
    }

    /// BIZ-036, TXT-035: texts were chosen while business texting is on.
    #[must_use]
    pub const fn text_chosen(&self) -> bool {
        self.texting_on && self.choice.texts()
    }

    /// CON-019: the channels to store, only when the verified shown channels cover the choice;
    /// `None` stores nothing and shows `FormAgain` with [`Self::entered`].
    #[must_use]
    pub fn consent_channels(&self) -> Option<Vec<ConsentChannel>> {
        let chosen = signup_channels(self.text_chosen(), self.texting_on);
        let shown = self.shown.as_ref()?;
        chosen.iter().all(|c| shown.contains(c)).then_some(chosen)
    }

    /// CON-019: the wording to store, built on the server from the verified shown channels.
    #[must_use]
    pub fn stored_wording(&self) -> Option<String> {
        self.consent_channels()?;
        self.shown.as_deref().map(consent_wording)
    }

    /// CON-019, A11Y-030: the problem `FormAgain` shows: an uncovered or forged choice first
    /// ([`CONSENT_AGAIN`]), then texts with no phone ([`TEXT_PHONE_MISSING`]).
    #[must_use]
    pub fn problem(&self) -> Option<(&'static str, &'static str)> {
        if self.consent_channels().is_none() {
            return Some(("consent", CONSENT_AGAIN));
        }
        let no_phone = self.text_chosen() && self.text_phone.is_none();
        no_phone.then_some(("consent", TEXT_PHONE_MISSING))
    }

    /// BIZ-036, CON-019: what `FormAgain` shows: the choice kept, texts named when chosen.
    #[must_use]
    pub fn entered<'a>(&self) -> Entered<'a> {
        Entered {
            problem: self.problem(),
            text_chosen: self.text_chosen(),
            notice: self.choice,
            ..Entered::default()
        }
    }
}

/// The consent box as posted: its tick and, when texts were chosen, the phone to link as the
/// main phone with the composition's sender directory (CALL-012).
pub struct SignupConsent<'a, L> {
    /// Whether the box was ticked.
    pub ticked: bool,
    /// The channels the box covered ([`signup_channels`]).
    pub channels: &'a [ConsentChannel],
    /// The directory and the number for a text box.
    pub text_phone: Option<(&'a L, &'a SecretString)>,
}

/// Why [`submit_signup`] stored nothing: every refusal rolls the whole sign-up back.
#[derive(Debug)]
pub enum SignupRefusal {
    /// The box was not ticked: nothing is stored ([`CONSENT_MISSING`]).
    NoConsent,
    /// The box was ticked for texts but no phone came with it: nothing is stored
    /// ([`TEXT_PHONE_MISSING`]).
    NoTextPhone,
    /// A chosen trade needs an ROC license number and none was typed ([`ROC_MISSING`]).
    NoRocNumber,
    /// The sign-up itself was refused or failed.
    Signup(SignupError),
    /// The owner or the phone could not be stored (a phone another business holds is
    /// [`TeamError::PhoneTaken`]).
    Team(TeamError),
    /// The consent could not be stored.
    Consent(ConsentError),
    /// The checked review links could not be saved (BIZ-052).
    Links(BusinessesError),
    /// The sign-up email's check could not be opened (BIZ-040).
    EmailCheck(EmailCheckError),
}

/// CON-019, BIZ-001, BIZ-040, BIZ-052, CALL-012, D-1715, D-7423: the form's post. Without the
/// tick, or with a text box and no phone, it stores nothing. Else one transaction holds the
/// business (`businesses::api::record_sign_up`), its owner, the text phone when chosen, one
/// consent row per channel with its version and time, the checked review links when any, and the
/// sign-up email's check opened unsent (its code is dropped; the email step opens a new one), so
/// a refusal at any step (a taken phone, a failed write) leaves no business behind (L-0223,
/// L-0052). [`OpenSignUp::commit`] keeps it.
///
/// # Errors
/// [`SignupRefusal`].
async fn submit_signup_on<L: SenderLink>(
    (mut tx, switches): (SignupTx, Switches),
    (id_secret, map): (&SecretString, &ClassMap),
    (form, links): (&SignUpForm, &ReviewLinks),
    consent: SignupConsent<'_, L>,
    now: Timestamp,
) -> Result<OpenSignUp, SignupRefusal> {
    let text = consent.channels.contains(&ConsentChannel::Text);
    if !consent.ticked || consent.channels.is_empty() {
        return Err(SignupRefusal::NoConsent);
    }
    if text && consent.text_phone.is_none() {
        return Err(SignupRefusal::NoTextPhone);
    }
    let recorded = match switches {
        Switches::File => record_sign_up(&mut tx, map, form, now).await,
        Switches::Stored => record_stored_signup(&mut tx, map, form, now).await,
    };
    let recorded = recorded.map_err(SignupRefusal::Signup)?;
    let mailbox = form
        .mailbox_id
        .ok_or(SignupRefusal::Signup(SignupError::NoEmail))?;
    let business = recorded.business;
    store_team(&mut tx, (business, mailbox), &consent, now).await?;
    store_checks(&mut tx, id_secret, (business, links), now).await?;
    Ok(OpenSignUp { tx, recorded })
}

/// L-3451, D-7642: a sign-up stored on its transaction and not yet committed, so the caller adds
/// its names and licenses to the same transaction; dropped, nothing of it is stored.
pub struct OpenSignUp {
    tx: SignupTx,
    recorded: RecordedSignUp,
}

impl OpenSignUp {
    /// The new business and whether it waits.
    #[must_use]
    pub const fn recorded(&self) -> RecordedSignUp {
        self.recorded
    }

    /// The sign-up's transaction.
    pub fn db(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// BIZ-001, R11: commits the sign-up, then makes its Stripe customer.
    ///
    /// # Errors
    /// [`SignupRefusal::Team`] when the commit fails.
    pub async fn commit(
        self,
        pool: &PgPool,
        keys: (&impl PaymentsAdapter, &SecretString),
    ) -> Result<SignedUp, SignupRefusal> {
        let committed = self.tx.commit().await;
        committed.map_err(|_| SignupRefusal::Team(TeamError::Database))?;
        Ok(with_customer(pool, keys, self.recorded).await)
    }
}

/// CON-019, CALL-012: the owner, the text phone when texts were chosen, and the consent rows, on
/// the sign-up's transaction.
async fn store_team<L: SenderLink>(
    tx: &mut PgConnection,
    (business, mailbox): (Uuid, Uuid),
    consent: &SignupConsent<'_, L>,
    now: Timestamp,
) -> Result<(), SignupRefusal> {
    let text = consent.channels.contains(&ConsentChannel::Text);
    let owner = add_owner(tx, business, mailbox, now)
        .await
        .map_err(SignupRefusal::Team)?;
    let phone = match consent.text_phone.filter(|_| text) {
        Some((dir, number)) => {
            let by = Acting {
                business,
                member: owner,
            };
            let line = link_phone(tx, dir, (by, true), number, now).await;
            Some(line.map_err(SignupRefusal::Team)?)
        }
        None => None,
    };
    record_consent(tx, (business, owner, phone), consent.channels, true, now)
        .await
        .map_err(SignupRefusal::Consent)
}

/// BIZ-052, BIZ-040, D-3641: the checked review links (both blank saves nothing) and the sign-up
/// email's check, opened unsent, on the sign-up's transaction.
async fn store_checks(
    tx: &mut PgConnection,
    id_secret: &SecretString,
    (business, links): (Uuid, &ReviewLinks),
    now: Timestamp,
) -> Result<(), SignupRefusal> {
    save_checked_links(tx, business, links)
        .await
        .map_err(SignupRefusal::Links)?;
    start_signup_check(tx, id_secret, business, now)
        .await
        .map(drop)
        .map_err(SignupRefusal::EmailCheck)
}

/// BIZ-052, D-439 (T916): saves `links` for `business` through `save_review_links` (one row, one
/// field-only audit); both blank saves nothing and passes.
///
/// # Errors
/// `save_review_links`'s error, never ignored.
pub async fn save_checked_links(
    conn: &mut PgConnection,
    business: Uuid,
    links: &ReviewLinks,
) -> Result<(), BusinessesError> {
    if links.google().is_none() && links.yelp().is_none() {
        return Ok(());
    }
    save_review_links(conn, business, links).await
}

/// A11Y-030, CON-019: the form field and message [`Entered::problem`] shows for a refusal that
/// stored nothing, or `None` for one the form cannot fix (a sign-up, team or consent failure).
#[must_use]
pub fn refusal_problem(refusal: &SignupRefusal) -> Option<(&'static str, &'static str)> {
    match refusal {
        SignupRefusal::NoConsent => Some(("consent", CONSENT_MISSING)),
        SignupRefusal::NoTextPhone => Some(("consent", TEXT_PHONE_MISSING)),
        SignupRefusal::NoRocNumber => Some(("roc_number", ROC_MISSING)),
        SignupRefusal::Signup(_)
        | SignupRefusal::Team(_)
        | SignupRefusal::Consent(_)
        | SignupRefusal::Links(_)
        | SignupRefusal::EmailCheck(_) => None,
    }
}

/// What every screen needs besides the screen itself.
#[derive(Debug, Clone, Copy)]
pub struct Parts<'a> {
    /// The business-texting switch (TXT-035).
    pub texting_on: bool,
    /// The page language of the WEB-024 line.
    pub language: PageLanguage,
    /// The session's CSRF token for the posted steps (SEC-042).
    pub csrf: &'a str,
    /// The fee box's numbers (BIZ-030).
    pub fees: FeeNumbers,
}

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

    /// A11Y-012, CON-019, D-4052: a box (the pest attestation or the E-SIGN box) ticked again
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

/// BIZ-022, BIZ-030, BIZ-036, LIC-047, CON-019, TXT-035: the form's title, categories, pest
/// fields, fee box, the notice choice while texting is on, and the box with its channels and their
/// seal; the title opens with "Error: " when a typed field was refused (A11Y-030).
fn fill_form<'a>(
    v: &mut SignupView<'a>,
    categories: &[(String, &'static str)],
    parts: &Parts<'a>,
    secret: Option<&IdSecret>,
) {
    v.title = if v.entered.problem.is_some() {
        "Error: Sign up your business"
    } else {
        "Sign up your business"
    };
    v.categories = categories
        .iter()
        .map(|(c, l)| (c.clone(), kind_words(c), *l))
        .collect();
    v.pest = categories.iter().any(|(c, _)| c == "pest_control");
    v.fee_lines = fee_summary(&parts.fees);
    v.texting_on = parts.texting_on;
    let chosen = v.entered.shown_choice();
    let choices = NoticeChoice::ALL.into_iter();
    v.choices = choices
        .map(|c| (c.value(), c.label(), c == chosen))
        .collect();
    let channels = signup_channels(v.entered.text_chosen, parts.texting_on);
    v.consent = consent_box(&channels).wording;
    v.consent_channels = channels_value(&channels);
    let seal = secret.and_then(|s| seal_for(s, &channels, CONSENT_VERSION, parts.csrf));
    v.consent_seal = seal.map(|t| t.as_str().to_owned()).unwrap_or_default();
}

/// BIZ-026: the identity code's hint; only a texted code may be filled in by the phone.
fn code_hint(to: &MaskedContact) -> &'static str {
    match to.kind() {
        ContactKind::Mobile => "Type or paste the code. Your phone may fill it in.",
        _ => "Type or paste the code.",
    }
}

/// BIZ-002, BIZ-026, BIZ-040, BIZ-042, A11Y-030: a code screen's title, lines, form and button.
fn fill_code(v: &mut SignupView<'_>, to: Option<&MaskedContact>, problem: Option<CodeProblem>) {
    let error = problem.map(CodeProblem::message);
    let (title, line, form, button) = match to {
        Some(to) => (
            [
                "Show this business is yours",
                "Error: Show this business is yours",
            ],
            format!(
                "We sent a 6-digit code to the {} on your ROC or city license record: {}.",
                to.kind().word(),
                to.shown()
            ),
            (IDENTITY_CHECK_ROUTE, code_hint(to)),
            (CODE_SEND_ROUTE, "new-code", "Send a new code"),
        ),
        None => (
            [
                "Check your email for a code",
                "Error: Check your email for a code",
            ],
            "We emailed a 6-digit code to the address you gave for job requests. Type it below."
                .to_owned(),
            (EMAIL_CHECK_ROUTE, NO_EMAIL_HINT),
            (EMAIL_RESEND_ROUTE, "resend", "Send the email again"),
        ),
    };
    v.title = title[usize::from(error.is_some())];
    v.lines = vec![line];
    v.code_form = Some(CodeForm {
        action: form.0,
        hint: form.1,
        error,
    });
    v.buttons = vec![button];
}

/// BIZ-058, A11Y-030: the service-area screen's title, opening with "Error: " after a refusal.
fn fill_area<'a>(v: &mut SignupView<'a>, area: &AreaEntered<'a>) {
    v.title = if area.problems.is_empty() {
        "How far do you travel for jobs?"
    } else {
        "Error: How far do you travel for jobs?"
    };
    v.area = Some(*area);
}

/// BIZ-024, BIZ-026, BIZ-030, BIZ-031, LIC-047, WEB-024: the page for `screen`; see the module
/// docs. The fee box (form only) sits above the Terms link. Its form carries no consent seal, so
/// a post of it stores no consent: serve a form through [`sealed_signup_page`] (D-3602).
///
/// # Errors
/// The template's render error.
pub fn signup_page(screen: Screen<'_>, parts: &Parts<'_>) -> Result<String, askama::Error> {
    render_signup(screen, parts, None)
}

/// CON-019, D-3602: [`signup_page`] with the form's shown channels sealed with `secret`
/// (`ID_SECRET`) for `parts.csrf`, so [`ChannelPost::parse`] can verify them.
///
/// # Errors
/// The template's render error.
pub fn sealed_signup_page(
    screen: Screen<'_>,
    parts: &Parts<'_>,
    secret: &IdSecret,
) -> Result<String, askama::Error> {
    render_signup(screen, parts, Some(secret))
}

fn render_signup(
    screen: Screen<'_>,
    parts: &Parts<'_>,
    secret: Option<&IdSecret>,
) -> Result<String, askama::Error> {
    let (notice, notice_lang) = notice_line(parts.texting_on, parts.language);
    let mut v = SignupView {
        notice,
        notice_lang,
        someone_else: SOMEONE_ELSE_LINE,
        pest_attestation: PEST_ATTESTATION,
        csrf: parts.csrf,
        ..SignupView::default()
    };
    match screen {
        Screen::Form(categories) => fill_form(&mut v, categories, parts, secret),
        Screen::FormAgain(categories, entered) => {
            v.entered = *entered;
            fill_form(&mut v, categories, parts, secret);
        }
        Screen::IdentityCode(to, problem) => fill_code(&mut v, Some(to), problem),
        Screen::EmailCode(problem) => fill_code(&mut v, None, problem),
        Screen::ServiceArea(area) => fill_area(&mut v, area),
        other => fill_record(&mut v, other),
    }
    match parts.language {
        PageLanguage::En => v.render(),
        PageLanguage::Es => {
            to_spanish(&mut v, screen, &parts.fees);
            EsSignupView { v }.render()
        }
    }
}

/// BIZ-026, BIZ-031: the record-contact, saved, letter and done screens.
fn fill_record(v: &mut SignupView<'_>, screen: Screen<'_>) {
    match screen {
        Screen::Contact(to, landline) => {
            v.title = "Where your code goes";
            let shown = landline.into_iter().chain([to]);
            v.lines = shown.map(MaskedContact::line).collect();
            v.buttons = vec![
                (CODE_SEND_ROUTE, "send", "Send the code"),
                (NUMBER_OLD_ROUTE, "old", NUMBER_OLD_BUTTON),
            ];
        }
        Screen::NumberOld(delay) => {
            v.title = "Your sign-up is saved";
            v.lines = fix_record_lines(delay).to_vec();
        }
        Screen::Letter(to, delay) => {
            v.title = "Your code comes by letter";
            v.lines = [to.line()]
                .into_iter()
                .chain(fix_record_lines(delay))
                .collect();
            v.links = vec![(
                "https://roc.az.gov".to_owned(),
                "How to update your ROC record".to_owned(),
            )];
            v.buttons = vec![
                (LETTER_ROUTE, "letter", "Mail the letter"),
                (NUMBER_OLD_ROUTE, "old", STOP_FIX_BUTTON),
            ];
        }
        Screen::Done(facts) => {
            v.title = "You're signed up";
            (v.lines, v.links) = done_lines(facts);
        }
        Screen::Review => {
            v.title = REVIEW_TITLE;
            v.lines = vec![REVIEW_LINE.to_owned()];
        }
        _ => {}
    }
}

/// WEB-019, D-180, D-3144: the Spanish sign-up page, `templates/es_business_signup.html`, over the
/// same fields as [`SignupView`] (reached through `Deref`); [`to_spanish`] fills them in Spanish.
/// All its Spanish is a draft marked for native-speaker review.
#[derive(Template)]
#[template(path = "es_business_signup.html")]
struct EsSignupView<'a> {
    v: SignupView<'a>,
}

impl<'a> Deref for EsSignupView<'a> {
    type Target = SignupView<'a>;

    fn deref(&self) -> &Self::Target {
        &self.v
    }
}

/// WEB-019, D-180: the sign-up's fixed English words beside their Spanish drafts (titles, buttons,
/// hints, choices, category labels and the messages the form shows), for native-speaker review.
const ES_WORDS: [(&str, &str); 33] = [
    ("Sign up your business", "Registre su negocio"),
    ("Error: Sign up your business", "Error: Registre su negocio"),
    (
        "Show this business is yours",
        "Demuestre que este negocio es suyo",
    ),
    (
        "Error: Show this business is yours",
        "Error: Demuestre que este negocio es suyo",
    ),
    (
        "Check your email for a code",
        "Busque el código en su correo electrónico",
    ),
    (
        "Error: Check your email for a code",
        "Error: Busque el código en su correo electrónico",
    ),
    (
        "How far do you travel for jobs?",
        "¿Qué tan lejos viaja para hacer trabajos?",
    ),
    (
        "Error: How far do you travel for jobs?",
        "Error: ¿Qué tan lejos viaja para hacer trabajos?",
    ),
    ("Where your code goes", "A dónde enviamos su código"),
    ("Your sign-up is saved", "Su registro está guardado"),
    ("Your code comes by letter", "Su código llega por carta"),
    ("You're signed up", "Ya está registrado"),
    (REVIEW_TITLE, "Estamos revisando su registro a mano"),
    ("Send the code", "Enviar el código"),
    (NUMBER_OLD_BUTTON, "Ese número ya no es el mío"),
    (
        STOP_FIX_BUTTON,
        "Espere, primero voy a corregir mi registro",
    ),
    ("Mail the letter", "Enviar la carta"),
    ("Send a new code", "Enviar un código nuevo"),
    ("Send the email again", "Enviar el correo otra vez"),
    (
        "Type or paste the code. Your phone may fill it in.",
        "Escriba o pegue el código. Su teléfono puede llenarlo solo.",
    ),
    ("Type or paste the code.", "Escriba o pegue el código."),
    (
        NO_EMAIL_HINT,
        "¿No le llegó? Revise su carpeta de spam o de correo no deseado.",
    ),
    (
        CodeProblem::Refused.message(),
        "Ese código no coincide. Revíselo y escríbalo otra vez.",
    ),
    (
        CodeProblem::Expired.message(),
        "Ese código ya venció. Use el botón de abajo para pedir uno nuevo.",
    ),
    ("Email", "Correo electrónico"),
    ("Text messages", "Mensajes de texto"),
    ("Both", "Los dos"),
    ("Open now", "Ya disponible"),
    ("Coming later", "Próximamente"),
    (
        CONSENT_MISSING,
        "Marque la casilla para aceptar los avisos. Enviamos las solicitudes de trabajo por correo electrónico, así que sin su permiso no podemos registrarlo.",
    ),
    (
        TEXT_PHONE_MISSING,
        "Agregue el número de celular para los mensajes de trabajo, o elija solo correo electrónico.",
    ),
    (
        CONSENT_AGAIN,
        "Cambió cómo quiere recibir las solicitudes de trabajo, así que el acuerdo de abajo también cambió. Léalo y luego marque la casilla para aceptar.",
    ),
    (
        SOMEONE_ELSE_LINE,
        "¿Está llenando esto por otra persona? Pídale al dueño que le lea el código de 6 dígitos o que le reenvíe el mensaje de texto.",
    ),
];

/// WEB-019, D-180: more fixed words, the pest attestation, the name refusals and the service-area
/// messages, beside their Spanish drafts.
const ES_MORE: [(&str, &str); 5] = [
    (
        PEST_ATTESTATION,
        "Tengo una licencia vigente de negocio de control de plagas del Departamento de Agricultura de Arizona",
    ),
    (
        "Enter your business name.",
        "Escriba el nombre de su negocio.",
    ),
    (
        "Keep each name to 200 characters or fewer.",
        "Use 200 caracteres o menos en cada nombre.",
    ),
    (
        area_message(ServiceAreaProblem::BaseZip),
        "Escriba el código postal de 5 dígitos de su base.",
    ),
    (
        area_message(ServiceAreaProblem::Radius),
        "Escriba un número de millas del 1 al 100, como 25.",
    ),
];

/// WEB-019, D-180: the Spanish draft of the sign-up words `en`, or `None` when it has none (a
/// refusal from another crate's check stays as written).
#[must_use]
pub fn es_words(en: &str) -> Option<&'static str> {
    let all = ES_WORDS.iter().chain(&ES_MORE).chain(&words::ES_LATER);
    all.into_iter().find(|(e, _)| *e == en).map(|(_, es)| *es)
}

/// BIZ-058, WEB-019: [`area_message`] in Spanish, for the Spanish page's summary and fields.
fn es_area_message(p: ServiceAreaProblem) -> &'static str {
    es_words(area_message(p)).unwrap_or(area_message(p))
}

/// WEB-019, BIZ-024 to BIZ-031, D-3144: the English view's words in Spanish for `screen`. The
/// consent wording and the notice line are left as they are: the wording is what the consent
/// record stores (CON-019), and the notice line is already in the page language.
fn to_spanish(v: &mut SignupView<'_>, screen: Screen<'_>, fees: &FeeNumbers) {
    let es = |en: &'static str| es_words(en).unwrap_or(en);
    v.title = es(v.title);
    v.someone_else = es(v.someone_else);
    v.pest_attestation = es(v.pest_attestation);
    v.buttons.iter_mut().for_each(|b| b.2 = es(b.2));
    v.choices.iter_mut().for_each(|c| c.1 = es(c.1));
    v.categories.iter_mut().for_each(|c| c.2 = es(c.2));
    if let Some(code) = v.code_form.as_mut() {
        code.hint = es(code.hint);
        code.error = code.error.map(es);
    }
    v.entered.problem = v
        .entered
        .problem
        .map(|(f, r)| (f, es_words(r).unwrap_or(r)));
    if !v.fee_lines.is_empty() {
        v.fee_lines = es_fee_lines(fees);
    }
    es_lines(v, screen);
}

/// BIZ-026, BIZ-031, WEB-019: the Spanish lines and links of the code, record, done and review
/// screens; the form and service-area screens have none.
fn es_lines(v: &mut SignupView<'_>, screen: Screen<'_>) {
    match screen {
        Screen::Contact(to, landline) => {
            let shown = landline.into_iter().chain([to]);
            v.lines = shown.map(es_contact_line).collect();
        }
        Screen::NumberOld(delay) => v.lines = es_fix_lines(delay).to_vec(),
        Screen::Letter(to, delay) => {
            v.lines = [es_contact_line(to)].into_iter().chain(es_fix_lines(delay)).collect();
            let roc = ("https://roc.az.gov".to_owned(), "Cómo actualizar su registro del ROC (en inglés)".to_owned());
            v.links = vec![roc];
        }
        Screen::Done(facts) => (v.lines, v.links) = es_done_lines(facts),
        Screen::Review => v.lines = vec!["Algunos registros esperan una revisión a mano antes de activarse. Le enviaremos un correo electrónico para decirle cómo va el suyo.".to_owned()],
        Screen::IdentityCode(to, _) => {
            let to_word = match to.kind() {
                ContactKind::Mobile => "al celular",
                ContactKind::Landline => "al teléfono fijo",
                ContactKind::Email => "al correo electrónico",
                ContactKind::MailingAddress => "a la dirección postal",
            };
            v.lines = vec![format!("Enviamos un código de 6 dígitos {to_word} de su registro del ROC o de su licencia de la ciudad: {}.", to.shown())];
        }
        Screen::EmailCode(_) => v.lines = vec!["Enviamos un código de 6 dígitos a la dirección de correo que nos dio para las solicitudes de trabajo. Escríbalo abajo.".to_owned()],
        Screen::Form(..) | Screen::FormAgain(..) | Screen::ServiceArea(_) => {}
    }
}

/// BIZ-026, D-366, WEB-019: `MaskedContact::line` in Spanish.
fn es_contact_line(to: &MaskedContact) -> String {
    let s = to.shown();
    match to.kind() {
        ContactKind::Landline => format!(
            "El teléfono de su registro, {s}, es fijo. No podemos enviarle mensajes de texto ahí, y nunca llamamos. Su código va al correo electrónico de su registro. Si no hay correo, va por carta."
        ),
        ContactKind::MailingAddress => format!(
            "Le enviaremos por correo postal una carta con su código de 6 dígitos a la dirección de su registro en {s}."
        ),
        ContactKind::Mobile => format!(
            "Le enviaremos su código de 6 dígitos por mensaje de texto al celular de su registro del ROC o de su licencia de la ciudad: {s}."
        ),
        ContactKind::Email => format!(
            "Le enviaremos su código de 6 dígitos al correo electrónico de su registro del ROC o de su licencia de la ciudad: {s}."
        ),
    }
}

/// BIZ-026, D-288, WEB-019: `businesses::api::fix_record_lines` in Spanish.
fn es_fix_lines(delay_days: u32) -> [String; 3] {
    [
        "Para cambiarlo, actualice sus datos de contacto en el Registro de Contratistas de Arizona (ROC). Si solo tiene una licencia de negocio de la ciudad, pida el cambio en la ciudad.".to_owned(),
        format!("Los cambios normalmente nos llegan unos {delay_days} días después de que usted los hace."),
        "Cuando veamos el cambio, le enviaremos por correo electrónico un enlace para terminar. Su código irá a su nuevo número o correo.".to_owned(),
    ]
}

/// BIZ-031, D-1710, WEB-019: [`done_lines`] in Spanish; the trade's name stays as the catalog
/// writes it.
fn es_done_lines(f: &DoneFacts) -> (Vec<String>, Vec<(String, String)>) {
    let (n, t) = (f.count, &f.trade);
    if f.waitlist {
        let who = if n == 1 {
            "el primer negocio en espera".to_owned()
        } else {
            format!("uno de {n} negocios en espera")
        };
        let line = format!(
            "Está en la lista de espera de {t}, {who}. Le enviaremos un solo correo cuando abramos {t}. Guardamos la fecha en que se anotó."
        );
        let why = "Los servicios que eligió aún no están disponibles. Nadie tiene prioridad. Avisamos al mismo tiempo a todos los que esperan.";
        return (vec![line, why.to_owned()], Vec::new());
    }
    let one_of = if n == 1 {
        format!("Es el primer negocio de {t} hasta ahora.")
    } else {
        format!("Es uno de {n} negocios de {t} hasta ahora.")
    };
    let k = f.open_jobs.len();
    if k == 0 {
        let line = format!(
            "{one_of} Le avisaremos una sola vez, por correo electrónico, cuando empiecen a llegar solicitudes para su oficio."
        );
        return (vec![line], Vec::new());
    }
    let open = if k == 1 {
        format!("1 trabajo de {t} abierto que puede cotizar ahora")
    } else {
        format!("{k} trabajos de {t} abiertos que puede cotizar ahora")
    };
    let links = f.open_jobs.iter().enumerate();
    let links = links.map(|(i, j)| {
        (
            format!("/b/jobs/{j}"),
            format!("Abrir el trabajo {} de {t}", i + 1),
        )
    });
    (vec![open, one_of], links.collect())
}

/// BIZ-030, D-173, WEB-019, WORD-013: `businesses::api::fee_summary` in Spanish over the same
/// numbers, less the business statement, which the Spanish page writes as template text.
fn es_fee_lines(n: &FeeNumbers) -> Vec<String> {
    let [s, m, l] = n.tier_cents.map(whole_dollars);
    let (h, min) = (n.confirm_minutes / 60, n.confirm_minutes % 60);
    let hour = if h == 1 { "hora" } else { "horas" };
    let minutes = |m: i64| if m == 1 { "minuto" } else { "minutos" };
    let minute = minutes(i64::from(min));
    let window = match (h, min) {
        (_, 0) => format!("{h} {hour}"),
        (0, _) => format!("{min} {minute}"),
        _ => format!("{h} {hour} y {min} {minute}"),
    };
    let emergency_unit = minutes(n.emergency_minutes);
    let brand = laftly_core::api::brand();
    let brand = brand.es();
    vec![
        format!("Registrarse es gratis. Pague solo cuando confirme que un propietario lo eligió: {s} / {m} / {l} según el tamaño del trabajo. Reembolso si no logra comunicarse con el propietario."),
        format!("Cuando un propietario lo elige, tiene {window} para confirmar. Solo cuentan las horas de 8 a.m. a 8 p.m., todos los días. Para un trabajo de emergencia tiene {} {emergency_unit}. ¿Revisa su correo solo una o dos veces al día? Agregue también el correo de alguien que lo revise más seguido.", n.emergency_minutes),
        "Es una tarifa de presentación por un propietario que lo eligió a usted.".to_owned(),
        format!("Usted paga una sola tarifa fija cuando confirma que un propietario lo eligió: {s}, {m} o {l} según el tamaño del trabajo. No es un porcentaje del trabajo. ¿Llamó dos veces en el horario del propietario y no le contestó? Le devolvemos la tarifa sin que tenga que pedirlo."),
        "Es una tarifa de presentación fija, nunca un porcentaje del trabajo, y no depende de que el trabajo se haga o se pague.".to_owned(),
        "El propietario ve todas las cotizaciones y elige solo un negocio. Si lo elige a usted, el trabajo no se le pasa a nadie más.".to_owned(),
        "Una tarifa nueva nunca se aplica hasta que usted la acepte.".to_owned(),
        format!("Si el mismo propietario lo vuelve a elegir dentro de {REPEAT_FREE_DAYS} días después de que se cierra el trabajo, no paga."),
        "Las tarifas siguen la lista publicada, y un cambio necesita su aprobación primero.".to_owned(),
        "Puede descargar sus estados de cuenta en un archivo CSV.".to_owned(),
        format!("Si en su oficio muchos propietarios lo eligen y luego no lo contratan, el dueño de {} revisa el caso y puede darle un crédito.", brand.display_name()),
    ]
}

/// BIZ-049: the capability step's path; `?step=<slug>` picks one guided screen.
pub const CAPABILITY_ROUTE: &str = "/b/signup/capability";

/// BIZ-049, D-393: one screen of the capability step. `All` is every question as checkboxes on
/// one page; the others are the guided sequence, one question per screen, in [`Self::GUIDED`]
/// order, ending with `Check`, which reads the answers back (BIZ-030).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityStep {
    /// Every question on one page.
    All,
    /// The job-type checklist.
    JobTypes,
    /// The towns served (BIZ-010).
    Towns,
    /// The largest job.
    Largest,
    /// Recurring work.
    Recurring,
    /// After-hours emergency jobs (BIZ-007).
    AfterHours,
    /// The answers read back before saving.
    Check,
}

impl CapabilityStep {
    /// The guided sequence, in order.
    pub const GUIDED: [Self; 6] = [
        Self::JobTypes,
        Self::Towns,
        Self::Largest,
        Self::Recurring,
        Self::AfterHours,
        Self::Check,
    ];

    /// The `step` value in the path.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::JobTypes => "jobs",
            Self::Towns => "towns",
            Self::Largest => "largest",
            Self::Recurring => "recurring",
            Self::AfterHours => "after-hours",
            Self::Check => "check",
        }
    }

    /// The step a `step` value names; unknown is `None`.
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        [Self::All]
            .into_iter()
            .chain(Self::GUIDED)
            .find(|s| s.slug() == slug)
    }

    /// The guided screen after this one; `None` after `Check` and for `All`.
    #[must_use]
    pub fn next(self) -> Option<Self> {
        let at = Self::GUIDED.iter().position(|s| *s == self)?;
        Self::GUIDED.get(at + 1).copied()
    }
}

/// BIZ-049: a missing or bad capability answer, with its field and message (A11Y-030).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityProblem {
    /// No town chosen or a selected town is no longer offered.
    Towns,
    /// No largest-job choice, or a typed amount that is not money.
    Largest,
    /// No recurring-work answer.
    Recurring,
    /// No after-hours answer.
    AfterHours,
    /// A ticked job type the license does not cover: the save stored nothing.
    NotCovered,
}

impl CapabilityProblem {
    /// The form element the summary links to.
    #[must_use]
    pub const fn field(self) -> &'static str {
        match self {
            Self::Towns => "towns",
            Self::Largest => "largest",
            Self::Recurring => "recurring",
            Self::AfterHours => "after_hours",
            Self::NotCovered => "job-types",
        }
    }

    /// What to do, shown in the summary and by the field.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Towns => "Choose at least one town you work in.",
            Self::Largest => {
                "Choose the largest job you'll quote, or type an amount in dollars, like 2500."
            }
            Self::Recurring => "Choose yes or no for recurring work.",
            Self::AfterHours => "Choose yes or no for after-hours emergency jobs.",
            Self::NotCovered => words::NOT_COVERED,
        }
    }
}

/// BIZ-049, A11Y-012: the capability answers so far, read from posted `(name, value)` pairs.
/// Every screen carries the other answers as hidden fields, so the guided sequence and the
/// one-page form post the same pairs and reach the same answers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapabilityValues {
    /// The ticked job types.
    pub ticked: BTreeSet<JobTypeChoice>,
    /// The ticked town codes.
    pub towns: BTreeSet<String>,
    /// The largest-job choice: `none`, `1500`, `5000` or `typed`.
    pub largest: String,
    /// The typed amount.
    pub amount: String,
    /// `yes` or `no` for recurring work.
    pub recurring: String,
    /// `yes` or `no` for after-hours emergency jobs.
    pub after_hours: String,
    /// The typed base ZIP, carried from the service-area screen (BIZ-058).
    pub base_zip: String,
    /// The typed radius in miles, carried from the service-area screen (BIZ-058).
    pub radius: String,
}

/// A job type's form value, "category:job type".
fn choice_value(c: &JobTypeChoice) -> String {
    format!("{}:{}", c.category, c.job_type)
}

impl CapabilityValues {
    /// BIZ-049: the first screen's values: every job type the license covers ticked.
    #[must_use]
    pub fn fresh(offer: &[TradeOffer]) -> Self {
        Self {
            ticked: pre_ticked(offer).into_iter().collect(),
            ..Self::default()
        }
    }

    /// The values a post holds; `job_type` and `town` repeat, the rest keep the last value.
    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let mut v = Self::default();
        for (name, value) in pairs {
            match name.as_str() {
                "job_type" => v
                    .ticked
                    .extend(value.split_once(':').map(|(c, t)| JobTypeChoice::new(c, t))),
                "town" => drop(v.towns.insert(value.clone())),
                "largest" => v.largest.clone_from(value),
                "largest_amount" => v.amount.clone_from(value),
                "recurring" => v.recurring.clone_from(value),
                "after_hours" => v.after_hours.clone_from(value),
                "base_zip" => v.base_zip.clone_from(value),
                "radius" => v.radius.clone_from(value),
                _ => {}
            }
        }
        v
    }

    /// The hidden fields that carry every answer but `step`'s own (A11Y-012).
    #[must_use]
    pub fn carried(&self, step: CapabilityStep) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if step != CapabilityStep::JobTypes {
            out.extend(self.ticked.iter().map(|c| ("job_type", choice_value(c))));
        }
        if step != CapabilityStep::Towns {
            out.extend(self.towns.iter().map(|t| ("town", t.clone())));
        }
        let singles = [
            (CapabilityStep::Largest, "largest", &self.largest),
            (CapabilityStep::Largest, "largest_amount", &self.amount),
            (CapabilityStep::Recurring, "recurring", &self.recurring),
            (CapabilityStep::AfterHours, "after_hours", &self.after_hours),
        ];
        let kept = singles
            .into_iter()
            .filter(|(s, _, v)| *s != step && !v.is_empty());
        out.extend(kept.map(|(_, n, v)| (n, v.clone())));
        out.extend(self.area_fields());
        out
    }

    /// The typed base ZIP and radius as hidden fields, on every capability screen, the one-page
    /// form included (BIZ-058, A11Y-012).
    #[must_use]
    pub fn area_fields(&self) -> Vec<(&'static str, String)> {
        let pairs = [("base_zip", &self.base_zip), ("radius", &self.radius)];
        let typed = pairs.into_iter().filter(|(_, v)| !v.is_empty());
        typed.map(|(n, v)| (n, v.clone())).collect()
    }

    /// BIZ-049, A11Y-012: validate every selected town against the current checklist
    /// before reading back or saving the answers. Report problems in page order.
    ///
    /// # Errors
    /// The [`CapabilityProblem`]s found.
    pub fn answers(
        &self,
        towns: &[(String, String)],
    ) -> Result<CapabilityAnswers, Vec<CapabilityProblem>> {
        let yes_no = |s: &str| match s {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        };
        let largest = LargestJob::parse(&self.largest, &self.amount);
        let (recurring, after_hours) = (yes_no(&self.recurring), yes_no(&self.after_hours));
        let unavailable = self
            .towns
            .iter()
            .any(|selected| !towns.iter().any(|(code, _)| code == selected));
        let problems: Vec<CapabilityProblem> = [
            (
                self.towns.is_empty() || unavailable,
                CapabilityProblem::Towns,
            ),
            (largest.is_none(), CapabilityProblem::Largest),
            (recurring.is_none(), CapabilityProblem::Recurring),
            (after_hours.is_none(), CapabilityProblem::AfterHours),
        ]
        .into_iter()
        .filter_map(|(bad, p)| bad.then_some(p))
        .collect();
        match (largest, recurring, after_hours) {
            (Some(largest), Some(recurring), Some(after_hours)) if problems.is_empty() => {
                Ok(CapabilityAnswers {
                    ticked: self.ticked.iter().cloned().collect(),
                    towns: self.towns.iter().cloned().collect(),
                    capability: Capability { largest, recurring },
                    after_hours,
                })
            }
            _ => Err(problems),
        }
    }
}

/// BIZ-049, BIZ-030: the answers read back on the check screen, towns by their names in
/// `towns`; a recurring "no" leaves the recurring job types out, as saving does.
#[must_use]
pub fn capability_summary(
    offer: &[TradeOffer],
    towns: &[(String, String)],
    answers: &CapabilityAnswers,
) -> Vec<String> {
    let kept = kept_ticks(offer, answers);
    let mut lines: Vec<String> = offer
        .iter()
        .filter_map(|t| {
            let jobs: Vec<&str> = t
                .rows
                .iter()
                .filter(|r| kept.contains(&r.choice))
                .map(|r| r.choice.job_type.as_str())
                .collect();
            (!jobs.is_empty()).then(|| format!("{}: {}", t.name, jobs.join(", ")))
        })
        .collect();
    if lines.is_empty() {
        lines.push("Jobs: none ticked".to_owned());
    }
    let named = towns.iter().filter(|(c, _)| answers.towns.contains(c));
    let names: Vec<&str> = named.map(|(_, n)| n.as_str()).collect();
    let yes = |b: bool| if b { "Yes" } else { "No" };
    lines.extend([
        format!("Towns: {}", names.join(", ")),
        format!(
            "Largest job you'll quote: {}",
            answers.capability.largest.line()
        ),
        format!("Recurring work: {}", yes(answers.capability.recurring)),
        format!("After-hours emergency jobs: {}", yes(answers.after_hours)),
    ]);
    lines
}

/// What the capability step's page shows (BIZ-049).
#[derive(Debug, Clone, Copy)]
pub struct CapabilityPage<'a> {
    /// The screen.
    pub step: CapabilityStep,
    /// The checklist from `businesses::api::checklist_offer`.
    pub offer: &'a [TradeOffer],
    /// The towns the business may pick, as (code, name).
    pub towns: &'a [(String, String)],
    /// The answers so far.
    pub values: &'a CapabilityValues,
    /// The problems after a failed save; empty at first render.
    pub problems: &'a [CapabilityProblem],
    /// The session's CSRF token (SEC-042).
    pub csrf: &'a str,
}

#[derive(Template)]
#[template(path = "capability_setup.html")]
struct CapabilityView<'a> {
    page: &'a CapabilityPage<'a>,
    problems: Vec<CapabilityProblem>,
    title: &'static str,
    show: [bool; 5],
    carried: Vec<(&'static str, String)>,
    summary: Vec<String>,
    next: String,
    button: &'static str,
}

impl CapabilityView<'_> {
    /// Whether the job type is ticked now.
    fn ticked(&self, c: &JobTypeChoice) -> bool {
        self.page.values.ticked.contains(c)
    }

    /// The form value of a job type.
    fn value(c: &JobTypeChoice) -> String {
        choice_value(c)
    }

    /// Whether the town `code` is ticked now.
    fn town_ticked(&self, code: &str) -> bool {
        self.page.values.towns.contains(code)
    }

    /// Whether no row of `trade` needs a license, so its legend says "(no license needed)"; in a
    /// mixed trade each no-license row says it instead.
    fn no_license(trade: &TradeOffer) -> bool {
        trade.rows.iter().all(|r| !r.licensed)
    }

    /// The problem message for `field`, if any.
    fn error_for(&self, field: &str) -> Option<&'static str> {
        let found = self.problems.iter().find(|p| p.field() == field);
        found.map(|p| p.message())
    }
}

/// BIZ-030, BIZ-058: the check screen's lines: the capability answers, then the carried base ZIP
/// and radius when they parse.
fn check_summary(page: &CapabilityPage<'_>, answers: &CapabilityAnswers) -> Vec<String> {
    let area = ServiceArea::parse(&page.values.base_zip, &page.values.radius);
    let area_lines = area.iter().flat_map(service_area_lines);
    let lines = capability_summary(page.offer, page.towns, answers);
    lines.into_iter().chain(area_lines).collect()
}

/// BIZ-049, BIZ-004, BIZ-007, BIZ-010, BIZ-030, A11Y-012, A11Y-030: the capability step's page
/// over `templates/capability_setup.html`: the checklist pre-ticked from the license, the
/// no-license extras, towns, largest job, recurring work and after-hours, all on one page or one
/// per guided screen; the check screen reads the answers back. The form posts to
/// [`CAPABILITY_ROUTE`] with `step` set to the next screen. D-2511: a check screen whose answers
/// are incomplete offers no "Save and continue"; it shows the one-page form with the missing
/// answers as problems.
///
/// # Errors
/// The template's render error.
pub fn capability_page(page: &CapabilityPage<'_>) -> Result<String, askama::Error> {
    use CapabilityStep as S;
    let answers = page.values.answers(page.towns);
    let mut problems = page.problems.to_vec();
    let step = match (page.step, &answers) {
        (S::Check, Err(found)) => {
            problems.extend(found.iter().filter(|f| !page.problems.contains(f)));
            S::All
        }
        (s, _) => s,
    };
    let all = step == S::All;
    let show = [
        S::JobTypes,
        S::Towns,
        S::Largest,
        S::Recurring,
        S::AfterHours,
    ]
    .map(|s| all || s == step);
    let summary = match (step, answers) {
        (S::Check, Ok(a)) => check_summary(page, &a),
        _ => Vec::new(),
    };
    let (title, button) = match step {
        S::All => ("Pick the jobs we send you", "Check your answers"),
        S::Check => ("Check your answers", "Save and continue"),
        _ => ("Pick the jobs we send you", "Next"),
    };
    let carried = if all {
        page.values.area_fields()
    } else {
        page.values.carried(step)
    };
    let next = step.next().unwrap_or(S::Check).slug().to_owned();
    CapabilityView {
        page,
        problems,
        title,
        show,
        carried,
        summary,
        next,
        button,
    }
    .render()
}

type SignupTx = sqlx::Transaction<'static, sqlx::Postgres>;

/// BIZ-021, LIC-002: where the category switches are read: the shipped file, or the stored ones
/// the served route's transaction locks.
enum Switches {
    File,
    Stored,
}

/// BIZ-021: submit a file-based sign-up with a previously issued mailbox ID.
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
