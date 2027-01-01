//! Serves business sign-up: the form, the identity code, the service area and the email check.
//!
//! No step has a session. A signed cookie ties the browser to its sign-up, and each step acts only
//! for that sign-up. The form seals the consent wording it showed, so the post can prove what the
//! person saw. The public license record decides the match but is never stored, logged or shown
//! unmasked. The inbox check and the job types come after activation, behind the business session.
//! The inbox page sends a sample card. The job page handles the separate sample pick (BIZ-042).
//! Requirements: BIZ-001, BIZ-002, BIZ-004, BIZ-007, BIZ-016, BIZ-019, BIZ-021, BIZ-026, BIZ-030,
//! BIZ-040, BIZ-042, BIZ-049, BIZ-052, BIZ-058, CON-019, OPS-038, SEC-004, SEC-014, SEC-015,
//! SEC-019, SEC-025, SEC-034, SEC-041, SEC-042, SEC-048, TXT-038, WEB-019.

use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;

use axum::Router;
use axum::extract::{FromRef, FromRequest, Query, Request, State};
use axum::http::header::{CACHE_CONTROL, HOST, HeaderValue, LOCATION, RETRY_AFTER, SET_COOKIE};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, Charge, CodeChannel, EmailAdapter, IdempotencyKey, LicenseLists, LicenseRecords,
    PaymentIntent, PaymentsAdapter, ResendEmail, StripePayments, TwilioConfig, VerifyAdapter,
    twilio_clients,
};
use laftly_businesses::api::{
    Acting, InboxAnswer, ServiceArea, confirm_mailbox, email_check as inbox_facts, join_facts,
    record_inbox_answer, save_signup_area, send_sample_card, service_area, signup_check_to_mail,
    signup_code_taken, signup_mailbox,
};
use laftly_businesses::api::{BusinessesError, keep_typed_roc, needs_roc_number};
use laftly_businesses::api::{
    ConsentChannel, ContactKind, MaskedContact, NameRefusal, RecordFound, SignUpForm, SignedUp,
    SignupError, SignupRecord, SignupSettings, Step, business as stored_business,
    check_code_pooled, check_stored_signup, match_recorded, next_step, number_is_old, record_match,
    save_business_name, screen_names, send_code_pooled, signup_progress, stored_category_list,
    stored_enabled, waiting_on_record,
};
use laftly_businesses::api::{
    GuardedOpener, LinkOpener, LinkRefusal, ReviewLinks, ReviewSite, check_links,
};
use laftly_catalog::api::category as catalog_category;
use laftly_core::api::{
    Clock, Environment, IdSecret, LinkKind, LinkSalt, Settings, SystemClock, TEST_CONTROL_COMPILED,
    brand, link_token,
};
use laftly_intake::api::{Admission, Key, Limit, admit_with};
use laftly_licensing::api::{
    Agency, ClassMap, ImportError, PestAttestation, check_license, latest_check_active,
    record_pest_attestation, record_typed_agency_number,
};
use laftly_messaging::api::{MailboxCodeSender, SendingNumber};
use laftly_ops::api::Actor;
use laftly_picks::api::{ConfirmSettings, WindowRules};
use laftly_portals::api::{
    AreaEntered, CODE_SEND_ROUTE, ChannelPost, CodeProblem, CookieJar, Entered,
    IDENTITY_CHECK_ROUTE, LETTER_ROUTE, NUMBER_OLD_ROUTE, OpenSignUp, PageLanguage, Parts, Refusal,
    SIGNUP_FORM_ROUTE, SIGNUP_ROUTE, Screen, SecurityEventKind, SignupConsent, SignupRefusal,
    admit_sign_up, csrf_matches, csrf_token, ensure_pre_session, fee_numbers, is_cross_site,
    record_refusal, refusal_problem, sealed_signup_page, security_event_client,
    send_sign_in_link_pooled, submit_stored_signup,
};
use laftly_portals::api::{CAPABILITY_ROUTE, RequestSite, note_request_site};
use laftly_portals::api::{
    CODE_SENDS_PER_IP, CsrfField, CsrfForm, DoneFacts, EMAIL_CHECK_ROUTE, EMAIL_RESEND_ROUTE,
    MailApp, SERVICE_AREA_ROUTE, SIGNIN_ROUTE, SignInAddress, WebSecurity, business_principal,
    done_facts, email_check_page, no_store as no_store_layer, refuse_cross_site,
};
use laftly_privacy::api::{
    BusinessContactError, BusinessPurpose, Vault, mailbox_for, normalize_phone,
    read_business_mailbox,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool, Postgres, pool::PoolConnection};

use super::business_contacts::ContactDirectory;
use super::business_portal::business_texting_on;
use super::business_signin::{NoVerify, SignInMailer};

// The checklist saves the owner's choices only on final review. Earlier screens carry them
// forward so the owner can change the answers before committing them.
mod capability;

// A repeat submission from the same browser resumes the matching sign-up without creating another.
mod resume;

use capability::{capability_get, capability_post};
use resume::{SignupMailbox, Visit};

/// TXT-035: the business line's own sending number, read from the pairs (the last wins).
const BUSINESS_NUMBER: &str = "LAFTLY_BUSINESS_NUMBER";

/// SEC-019: the cookie binding a browser to its sign-up: `<sign-up ID>.<salt>.<MAC>`.
/// The MAC is made with `LAFTLY_ID_SECRET`, so a browser can't name somebody else's sign-up, and the
/// `__Host-` prefix keeps the cookie to this host over HTTPS. [`bound_signup`] is its only reader.
pub const SIGNUP_COOKIE: &str = "__Host-laftly-signup";

/// The binding cookie's life: 30 days, so the wait for an identity letter fits. After it the person
/// starts the form again.
const SIGNUP_COOKIE_SECS: i64 = 30 * 24 * 60 * 60;

/// How long a business waits before trying again after an unreadable record, in seconds. It is the
/// `Retry-After` value of the 503 from [`try_again`] (LIC-008).
const TRY_AGAIN_SECS: &str = "30";

/// Sign-up email code sends per business, 5 per Arizona day, counted after `CODE_SENDS_PER_IP`, so
/// the cookie's holder cannot flood the address (SEC-014, SEC-025, PICK-055).
pub const SIGNUP_EMAIL_CODES_PER_BUSINESS: Limit =
    Limit::daily("signup.email_codes_per_business", 5);

/// What the form `POST` calls besides the pool, each built from settings by
/// [`ServedSignUp::from_settings`].
pub struct StartAdapters {
    /// `LAFTLY_ID_SECRET` as text: `submit_stored_signup`'s idempotency key input (SEC-018).
    pub id_secret: SecretString,
    /// The vault for the sign-up mailbox and the text phone's link (`ContactDirectory`);
    /// `None` in dev and CI without keys, where the form `POST` stores nothing.
    pub vault: Option<(Vault, ContactDirectory)>,
    /// The Stripe client for the customer (BIZ-001); `None` in dev and CI without it, where
    /// `customer_ready` stays false for `ensure_customer` to retry.
    pub stripe: Option<StripePayments>,
    /// The license records on `LAFTLY_LICENSE_BASE_URL`; `None` in dev and CI without
    /// it, where every record read is unreadable.
    pub records: Option<LicenseLists>,
    /// The saved-sign-up screen's list delay (BIZ-026).
    pub settings: SignupSettings,
    /// TXT-038: the Verify client the identity codes are sent and checked through.
    pub verify: IdentityCodes,
    /// The email code and the owner's sign-in link (BIZ-016, BIZ-040).
    pub mail: SignupMail,
}

/// A boxed Verify answer, so [`IdentityCodes`] can hold any Verify client.
type Pending<'a, T> = Pin<Box<dyn Future<Output = Result<T, AdapterError>> + Send + 'a>>;

/// [`VerifyAdapter`] in a form that can sit behind `dyn`.
trait Codes: Send + Sync {
    /// Sends a code to `to`, once per `key`, and gives the provider's ID for the send.
    fn send<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        to: &'a str,
        by: CodeChannel,
    ) -> Pending<'a, String>;
    /// Whether `code` is the one last sent to `to`.
    fn check<'a>(&'a self, to: &'a str, code: &'a str) -> Pending<'a, bool>;
}

impl<V: VerifyAdapter + Send + Sync> Codes for V {
    fn send<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        to: &'a str,
        by: CodeChannel,
    ) -> Pending<'a, String> {
        Box::pin(self.send_code(key, to, by))
    }

    fn check<'a>(&'a self, to: &'a str, code: &'a str) -> Pending<'a, bool> {
        Box::pin(self.check_code(to, code))
    }
}

/// The identity steps' Verify client, whichever one it is: Twilio's, the dev and CI stand-in
/// `NoVerify` (every send and check fails) or a test's fake.
///
/// A record phone reaches it as the record wrote it (e.g. `928-555-0142`), so a US number is put in
/// E.164 (`+1` and ten digits, `privacy::api::normalize_phone`) before each send and check; an
/// email address or anything else goes as it is (BIZ-002, TXT-038).
pub struct IdentityCodes(Box<dyn Codes>);

impl IdentityCodes {
    /// The identity steps' codes through `verify`.
    #[must_use]
    pub fn new<V: VerifyAdapter + Send + Sync + 'static>(verify: V) -> Self {
        Self(Box::new(verify))
    }
}

impl VerifyAdapter for IdentityCodes {
    async fn send_code(
        &self,
        idempotency: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.0.send(idempotency, &e164(to), channel).await
    }

    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        self.0.check(&e164(to), code).await
    }
}

/// BIZ-002: `to` as Verify takes it: a US phone in E.164, anything else unchanged.
fn e164(to: &str) -> String {
    normalize_phone(to).unwrap_or_else(|_| to.to_owned())
}

/// What the routes read: the pool, the sealing key, the fee box's settings and the adapters.
struct Form {
    /// The app's database pool.
    pool: PgPool,
    /// Seals the shown consent wording and signs the binding cookie.
    secret: IdSecret,
    /// The confirm window the fee box names.
    confirm: ConfirmSettings,
    /// The vault and the vendors the form's `POST` calls.
    start: StartAdapters,
    /// The number business texts would come from; with none, texting counts as off (TXT-035).
    business_number: Option<SendingNumber>,
    /// What opens a typed review link.
    opener: SignupOpener,
}

/// What opens a review link typed at sign-up.
///
/// Always [`SignupOpener::Guarded`] (`businesses::api::GuardedOpener`), except in a build carrying
/// the test-control feature whose validated environment is dev or CI; no request or setting selects
/// it otherwise, and [`ServedSignUp::new`] is always guarded (BIZ-052, SEC-041).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignupOpener {
    /// The guarded fetch under the site's policy (SEC-041).
    Guarded,
    /// Opens only the two made-up links of the browser test of a sign-up, and never the network.
    /// No build that serves real people can choose it.
    Fixture,
}

impl SignupOpener {
    /// The fixture only when the feature is `compiled` and `environment` is dev or CI.
    const fn chosen(compiled: bool, environment: Environment) -> Self {
        match environment {
            Environment::Dev | Environment::Ci if compiled => Self::Fixture,
            _ => Self::Guarded,
        }
    }
}

impl LinkOpener for SignupOpener {
    async fn opens(&self, site: ReviewSite, url: &str) -> bool {
        match self {
            Self::Guarded => GuardedOpener.opens(site, url).await,
            Self::Fixture => TEST_CONTROL_COMPILED && fixture_opens(site, url),
        }
    }
}

/// The fixture opener's only open links, `https://g.page/<brand>-fixture-open` for
/// Google and `https://www.yelp.com/biz/<brand>-fixture-open` for Yelp, the brand's short name in
/// lower case; every other link, the other site's included, does not open.
fn fixture_opens(site: ReviewSite, url: &str) -> bool {
    let at = match site {
        ReviewSite::Google => "https://g.page/",
        ReviewSite::Yelp => "https://www.yelp.com/biz/",
    };
    let slug = format!("{}-fixture-open", brand().short_name().to_ascii_lowercase());
    url.strip_prefix(at) == Some(slug.as_str())
}

/// Draft Spanish for the native-speaker review (WEB-019): the wrong Google link.
const ES_GOOGLE_WRONG: &str = "Pegue el enlace de su perfil de negocio de Google, el que le da su botón Compartir. Debe empezar con https:// e ir a g.page, maps.app.goo.gl, share.google, g.co/kgs o google.com/maps, sin ningún número de teléfono.";

/// Draft Spanish for the native-speaker review (WEB-019): the wrong Yelp link.
const ES_YELP_WRONG: &str = "Pegue el enlace de la página de su negocio en Yelp. Debe empezar con https://www.yelp.com/biz/ y no tener ningún número de teléfono.";

/// Draft Spanish for the native-speaker review (WEB-019): a link that did not open.
const ES_LINK_CLOSED: &str = "No pudimos abrir esa página. Revise el enlace o déjelo en blanco.";

/// The refused link's form field and its reason in `language`; the English reason is
/// `LinkRefusal::reason` unchanged (BIZ-052, A11Y-030).
fn link_problem(refused: LinkRefusal, language: PageLanguage) -> (&'static str, &'static str) {
    let (LinkRefusal::WrongSite(site) | LinkRefusal::DoesNotOpen(site)) = refused;
    let field = match site {
        ReviewSite::Google => "google_link",
        ReviewSite::Yelp => "yelp_link",
    };
    let reason = match (language, refused) {
        (PageLanguage::En, _) => refused.reason(),
        (PageLanguage::Es, LinkRefusal::WrongSite(ReviewSite::Google)) => ES_GOOGLE_WRONG,
        (PageLanguage::Es, LinkRefusal::WrongSite(ReviewSite::Yelp)) => ES_YELP_WRONG,
        (PageLanguage::Es, LinkRefusal::DoesNotOpen(_)) => ES_LINK_CLOSED,
    };
    (field, reason)
}

/// The served sign-up routes. The first nine need no session; the last two need the business's.
///
/// 1. `GET` [`SIGNUP_ROUTE`] shows the form. It sets the cookie its CSRF token hangs on, and seals
///    the consent wording and channels it shows. The consent box is never ticked for the person
///    (CON-019). The trades listed are the ones switched on now (BIZ-021).
/// 2. `POST` [`SIGNUP_FORM_ROUTE`] stores the sign-up, in one transaction and in this order: the
///    limit, the cross-site and CSRF checks, the consent (only when its seal verifies), the names,
///    the mailbox, the business, then its licenses. It then reads the public license record, which
///    decides the match and the next screen (BIZ-001, BIZ-016).
/// 3. `POST` [`CODE_SEND_ROUTE`] sends the identity code to the contact on that record. The
///    record's contact is read in the request, never stored or logged (BIZ-002, TXT-038).
/// 4. `POST` [`NUMBER_OLD_ROUTE`] says that the number on the record is out of date (BIZ-026).
/// 5. `POST` [`LETTER_ROUTE`] asks for a letter with the code instead (BIZ-026).
/// 6. `POST` [`IDENTITY_CHECK_ROUTE`] checks the identity code (BIZ-002).
/// 7. `POST` [`SERVICE_AREA_ROUTE`] saves the base ZIP and radius and sends the first email code
///    (BIZ-058).
/// 8. `POST` [`EMAIL_CHECK_ROUTE`] takes the email code. The right one settles the sign-up: an
///    active business gets its owner's sign-in link by email and the cookie is cleared, and a
///    flagged one waits for the owner's review and keeps the cookie (BIZ-040).
/// 9. `POST` [`EMAIL_RESEND_ROUTE`] sends a new email code (BIZ-040).
/// 10. [`INBOX_CHECK_ROUTE`] helps the signed-in person check that job emails reach their inbox:
///     the page shows steps for their mail app, and the form sends a sample card or stores the
///     answer (BIZ-042).
/// 11. [`CAPABILITY_ROUTE`] is where the owner ticks the job types and towns. A tick the license
///     doesn't cover saves nothing and shows the form again (BIZ-049, BIZ-004).
///
/// Steps 3 to 9 act only for the sign-up the browser's [`SIGNUP_COOKIE`] names, and only when that
/// sign-up is at that step ([`bound_signup`], SEC-019). A code send is counted per address and per
/// business first, and a refused one sends nothing (SEC-014). Steps 10 and 11 come after
/// activation, so they read the signed-in person instead of the cookie (SEC-004). A member can
/// try the optional sample pick on a job page after sign-up (BIZ-042). Every answer is
/// `no-store`, and `lang=es` serves the pages in Spanish (WEB-019).
///
/// Review links (BIZ-052): the form `POST` checks the typed Google and Yelp
/// links before anything is stored (`Form::links`); `submit_stored_signup` saves a non-blank checked
/// pair with `save_checked_links` (one row, one field-only audit) and opens the sign-up email's
/// check in the sign-up's one transaction, so a save or check error stores no business and the
/// post answers the bare failure with no binding cookie. A retry then starts clean,
/// with no half-stored business left behind for the same email or phone.
pub struct ServedSignUp(Router);

impl ServedSignUp {
    /// The form page and its `POST` over `pool`, sealing and binding with `secret` (CON-019,
    /// SEC-019), showing the fee box with `confirm`'s window (BIZ-030) and storing the
    /// sign-up through `start`; `business_number` is the configured business sending number
    /// each page reads the texting switch with (TXT-035).
    #[must_use]
    pub fn new(
        pool: PgPool,
        secret: IdSecret,
        (confirm, business_number): (ConfirmSettings, Option<SendingNumber>),
        start: StartAdapters,
    ) -> Self {
        let opener = SignupOpener::Guarded;
        Self::opening(pool, secret, (confirm, business_number), start, opener)
    }

    /// As [`ServedSignUp::new`], review links opened by `opener`. A new sign-up route is added here,
    /// or in [`inbox_routes`] when it needs the business's session.
    fn opening(
        pool: PgPool,
        secret: IdSecret,
        (confirm, business_number): (ConfirmSettings, Option<SendingNumber>),
        start: StartAdapters,
        opener: SignupOpener,
    ) -> Self {
        let inbox_pool = pool.clone();
        let state = Arc::new(Form {
            pool,
            secret,
            confirm,
            start,
            business_number,
            opener,
        });
        let routes = Router::new()
            .route(SIGNUP_ROUTE, get(form_page))
            .route(SIGNUP_FORM_ROUTE, post(start_post))
            .route(CODE_SEND_ROUTE, post(code_send))
            .route(NUMBER_OLD_ROUTE, post(number_old))
            .route(LETTER_ROUTE, post(letter))
            .route(IDENTITY_CHECK_ROUTE, post(identity_check))
            .route(SERVICE_AREA_ROUTE, post(area_post))
            .route(EMAIL_CHECK_ROUTE, post(email_check))
            .route(EMAIL_RESEND_ROUTE, post(email_resend))
            .with_state(state);
        Self(routes.merge(inbox_routes(inbox_pool)))
    }

    /// The part `main` passes to `build_router`: `LAFTLY_ID_SECRET`, the Confirm window, the
    /// vault, the Stripe client, the license records and the Verify client from `pairs`
    /// (TXT-038).
    ///
    /// # Errors
    ///
    /// A missing or weak `LAFTLY_ID_SECRET`; a bad setting; in test or live a missing vault,
    /// Stripe, Twilio or `LAFTLY_LICENSE_BASE_URL` setting. Never a value.
    pub fn from_settings<I>(pool: PgPool, pairs: I) -> io::Result<Self>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        Self::built(pool, pairs, (None, None))
    }

    /// As [`ServedSignUp::from_settings`], the identity codes going through `verify` instead
    /// (route tests' fake Verify, TXT-038).
    ///
    /// # Errors
    ///
    /// As [`ServedSignUp::from_settings`].
    pub fn with_verify<I, V>(pool: PgPool, pairs: I, verify: V) -> io::Result<Self>
    where
        I: IntoIterator<Item = (String, String)>,
        V: VerifyAdapter + Send + Sync + 'static,
    {
        Self::built(pool, pairs, (Some(IdentityCodes::new(verify)), None))
    }

    /// As [`ServedSignUp::with_verify`], the email code and sign-in link going through `mail`
    /// (route tests' recording provider, BIZ-040).
    ///
    /// # Errors
    ///
    /// As [`ServedSignUp::from_settings`].
    pub fn with_mail<I, V>(pool: PgPool, pairs: I, verify: V, mail: SignupMail) -> io::Result<Self>
    where
        I: IntoIterator<Item = (String, String)>,
        V: VerifyAdapter + Send + Sync + 'static,
    {
        Self::built(pool, pairs, (Some(IdentityCodes::new(verify)), Some(mail)))
    }

    /// The parts all three builders share. `verify` and `mail` replace the real ones in route tests;
    /// every other part is read from `pairs`.
    fn built<I>(
        pool: PgPool,
        pairs: I,
        (verify, mail): (Option<IdentityCodes>, Option<SignupMail>),
    ) -> io::Result<Self>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let pairs: Vec<(String, String)> = pairs.into_iter().collect();
        let raw = pairs
            .iter()
            .find(|(k, v)| k == "LAFTLY_ID_SECRET" && !v.trim().is_empty())
            .map(|(_, v)| SecretString::from(v.trim().to_owned()))
            .ok_or_else(|| io::Error::other("missing LAFTLY_ID_SECRET"))?;
        let secret = IdSecret::new(1, raw.clone()).map_err(io::Error::other)?;
        let confirm = ConfirmSettings::from_pairs(pairs.clone()).map_err(io::Error::other)?;
        let mail = match mail {
            Some(mail) => mail,
            None => provider_mail(&pairs)?,
        };
        let number = pairs.iter().rev().find(|(k, _)| k == BUSINESS_NUMBER);
        let number = super::business_number(number.map(|(_, v)| v.as_str()))?;
        let settings = Settings::from_pairs(pairs.clone()).map_err(io::Error::other)?;
        let opener = SignupOpener::chosen(TEST_CONTROL_COMPILED, settings.environment());
        let start = start_adapters(raw, &pairs, (verify, mail))?;
        Ok(Self::opening(
            pool,
            secret,
            (confirm, number),
            start,
            opener,
        ))
    }

    /// The routes, state applied, ready to merge.
    pub fn into_router(self) -> Router {
        self.0
    }
}

/// The form `POST`'s vault, Stripe client, license records and Verify client from `pairs`.
///
/// In test and live a missing one stops the start, so a real sign-up never runs without a check. In
/// dev and CI each may be missing, and the step that needs it then stores nothing, sends nothing
/// or says to try again.
fn start_adapters(
    id_secret: SecretString,
    pairs: &[(String, String)],
    (verify, mail): (Option<IdentityCodes>, SignupMail),
) -> io::Result<StartAdapters> {
    let settings = Settings::from_pairs(pairs.to_vec()).map_err(io::Error::other)?;
    let vault = super::vault_from(&settings, pairs.to_vec())?;
    let linked = super::vault_from(&settings, pairs.to_vec())?.map(ContactDirectory::new);
    let records = match settings.license_base_url() {
        Some(url) => Some(LicenseLists::new(url).map_err(io::Error::other)?),
        None => match settings.environment() {
            Environment::Dev | Environment::Ci => None,
            Environment::Test | Environment::Live => {
                return Err(io::Error::other(
                    "the sign-up needs LAFTLY_LICENSE_BASE_URL",
                ));
            }
        },
    };
    Ok(StartAdapters {
        id_secret,
        vault: vault.zip(linked),
        stripe: super::stripe_client(&settings, pairs)?,
        records,
        settings: SignupSettings::from_pairs(pairs.to_vec()).map_err(io::Error::other)?,
        verify: match verify {
            Some(verify) => verify,
            None => identity_codes(&settings, pairs)?,
        },
        mail,
    })
}

/// The sign-up's code sender and sign-in mailer over `crate::email_provider`'s one client, email
/// key, postal line and shared daily limit, so code, sign-in and account emails count against one
/// daily quota.
///
/// With no provider or no vault (dev and CI without the Resend key) the code and link
/// are stored but not emailed (SEC-025, BIZ-040, OPS-038).
///
/// # Errors
///
/// A bad setting, or a missing Resend or vault setting in test and live; never a value.
pub fn provider_mail(pairs: &[(String, String)]) -> io::Result<SignupMail> {
    let settings = Settings::from_pairs(pairs.to_vec()).map_err(io::Error::other)?;
    let vault = super::vault_from(&settings, pairs.to_vec())?.map(Arc::new);
    let provider = crate::email_provider::email_provider(&settings, pairs.to_vec())?;
    let link = provider.as_ref().map(|p| p.sign_in_sender()).transpose()?;
    let code = provider.as_ref().map(|p| {
        let keys = (p.secret().clone(), p.client().clone());
        MailboxCodeSender::new(keys.0, keys.1, p.postal(), p.daily_limit())
            .map_err(|_| io::Error::other("setting LAFTLY_POSTAL_ADDRESS has an invalid value"))
    });
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let link = SignInMailer::<ResendEmail>::new(clock, vault.clone(), link);
    Ok(SignupMail::new(vault, code.transpose()?, link))
}

/// A boxed email send's answer; the error carries no value.
type Sent<'a> = Pin<Box<dyn Future<Output = Result<(), ()>> + Send + 'a>>;

/// When a sign-in link is made, and the time after which an earlier one makes it needless.
type LinkTimes = (Timestamp, Timestamp);

/// The two emails sign-up sends, in a form that can sit behind `dyn`.
trait Mails: Send + Sync {
    /// The mailbox code, to the mailbox it was opened for. `on` gives the connection back to the
    /// pool while the provider is called, so a slow provider never holds one.
    fn code<'a>(
        &'a self,
        on: (&'a PgPool, PoolConnection<Postgres>),
        to: (Uuid, &'a SecretString),
        now: Timestamp,
    ) -> Sent<'a>;
    /// The sign-in link at a time, unless one was made after the other time.
    fn link<'a>(&'a self, pool: &'a PgPool, to: SignInAddress, at: LinkTimes) -> Sent<'a>;
}

/// The vault the code's address is opened in, the code mailer and the sign-in mailer.
struct Mailers<E> {
    /// With no vault (dev and CI) no address can be opened, so nothing is sent.
    vault: Option<Arc<Vault>>,
    /// Sends the mailbox code.
    code: Option<MailboxCodeSender<E>>,
    /// Sends the owner's sign-in link once the business is active.
    link: SignInMailer<E>,
}

impl<E: EmailAdapter + Send + Sync + 'static> Mails for Mailers<E> {
    fn code<'a>(
        &'a self,
        (pool, mut db): (&'a PgPool, PoolConnection<Postgres>),
        (mailbox, code): (Uuid, &'a SecretString),
        now: Timestamp,
    ) -> Sent<'a> {
        Box::pin(async move {
            let (Some(vault), Some(sender)) = (&self.vault, &self.code) else {
                return Ok(());
            };
            let purpose = BusinessPurpose::AccountEmail;
            let address = read_business_mailbox(&mut db, vault, purpose, mailbox).await;
            let to = (mailbox, &address.map_err(|_| ())?);
            let sent = sender.send_pooled((pool, db), to, code, now).await;
            sent.map(|_| ()).map_err(|_| ())
        })
    }

    fn link<'a>(&'a self, pool: &'a PgPool, to: SignInAddress, at: LinkTimes) -> Sent<'a> {
        Box::pin(async move {
            let sent = send_sign_in_link_pooled(pool, &self.link, to, at).await;
            sent.map_err(|_| ())
        })
    }
}

/// What sign-up emails: the mailbox code, opened under `AccountEmail` and sent by
/// `MailboxCodeSender` to the sign-up mailbox only, and the owner's normal sign-in link through
/// `send_sign_in_link_pooled` and the server's [`SignInMailer`] (BIZ-016, BIZ-040, SEC-004).
pub struct SignupMail(Box<dyn Mails>);

impl SignupMail {
    /// Codes opened in `vault` and sent by `code`, links sent by `link`; with no vault or no
    /// code sender no code is emailed.
    #[must_use]
    pub fn new<E: EmailAdapter + Send + Sync + 'static>(
        vault: Option<Arc<Vault>>,
        code: Option<MailboxCodeSender<E>>,
        link: SignInMailer<E>,
    ) -> Self {
        Self(Box::new(Mailers { vault, code, link }))
    }
}

/// TXT-038: the Twilio Verify client, or in dev and CI without Twilio settings the
/// `NoVerify` stand-in, as `ServedSignIn::from_settings` builds its own. The stand-in fails every
/// send and check, so a missing setting can never let an identity through.
fn identity_codes(settings: &Settings, pairs: &[(String, String)]) -> io::Result<IdentityCodes> {
    match TwilioConfig::from_settings(settings, pairs.to_vec()) {
        Ok(config) => {
            let (_, _, verify) = twilio_clients(&config).map_err(io::Error::other)?;
            Ok(IdentityCodes::new(verify))
        }
        Err(error) => match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(IdentityCodes::new(NoVerify)),
            Environment::Test | Environment::Live => Err(io::Error::other(error)),
        },
    }
}

/// `GET` [`SIGNUP_ROUTE`], the form with the box unticked, the pre-session cookie and its CSRF
/// token, and the shown channels sealed for that token. Changes nothing stored; any failure is a
/// bare 500 logged once without values (BIZ-021, CON-019, SEC-042).
async fn form_page(State(form): State<Arc<Form>>, uri: Uri, jar: CookieJar) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        return failure("pre-session cookie");
    };
    let Some(csrf) = csrf_token(&jar) else {
        return failure("csrf token");
    };
    let Some(categories) = categories(&form.pool).await else {
        return failure("category list");
    };
    let asked = Asked::from_query(&csrf, uri.query());
    let asked = form.switched_now(asked).await;
    match form.page(Screen::Form(&categories), asked) {
        Some(html) => (jar, no_store(), Html(html)).into_response(),
        None => failure("sign-up template"),
    }
}

/// The stored switched-on categories in code order, each "Open now" or "Coming later" by the
/// shipped class map; `None` when the database or the map fails (BIZ-021, LIC-003).
async fn categories(pool: &PgPool) -> Option<Vec<(String, &'static str)>> {
    let mut conn = pool.acquire().await.ok()?;
    let enabled = stored_enabled(&mut conn).await.ok()?;
    let map = ClassMap::shipped().ok()?;
    let codes: Vec<&str> = enabled.iter().map(String::as_str).collect();
    Some(stored_category_list(map, &enabled, &codes))
}

mod registration;
use registration::{
    Ask, Posted, code_send, identity_check, letter, number_old, same_site, start_post,
};

mod identity;
pub use identity::bound_signup;
use identity::typed_licenses;
use identity::{
    Customers, Later, Records, area_post, binding_cookie, checked_form, done, email_check,
    email_resend, licenses, masked_for, name_field, not_now, shown, try_again,
};

mod inbox;
use inbox::{
    Asked, START_NAMES, failure, inbox_routes, no_store, owner, strict_names, warn_no_customer,
};
use inbox::{CapabilityForm, Inbox, StepQuery, see_other};
#[cfg(test)]
use inbox::{IDENTITY_CHECK_NAMES, SERVICE_AREA_NAMES};
pub use inbox::{INBOX_CHECK_ROUTE, send_signup_code};

#[cfg(test)]
#[path = "tests/business_signup.rs"]
mod tests;
