//! The served business sign-up (BIZ-001, BIZ-016, BIZ-021, BIZ-030, CON-019, SEC-014, SEC-015,
//! SEC-019, SEC-034, SEC-042, SEC-048; T302, T459, D-2128, D-3641, D-3676).
//!
//! [`ServedSignUp`] holds the sign-up routes `build_router` merges through
//! `RouterParts::with_sign_up`, each without a session. `GET` [`SIGNUP_ROUTE`] sets the
//! pre-session `__Host-` cookie (`ensure_pre_session`), puts that cookie's CSRF token in the form
//! (SEC-042) and seals the form's shown channels for that token with `LAFTLY_ID_SECRET`
//! (`sealed_signup_page`), so a later post can prove the wording it saw; the E-SIGN box is never
//! ticked on the served form (CON-019). The category list is the stored switched-on categories,
//! labelled by the shipped class map (`stored_category_list`, BIZ-021); the fee box comes from the
//! Confirm window setting (BIZ-030).
//!
//! `POST` [`SIGNUP_FORM_ROUTE`] (T459) runs, in order: `admit_sign_up` (D-1951); the cross-site
//! and CSRF refusal, a `csrf_rejected` security event (SEC-048); the consent from `ChannelPost`
//! only when its seal verifies, the wording always `consent_wording` (CON-019); the names screened
//! (D-2943); the mailbox minted by `mailbox_for` (D-3262); `submit_stored_signup` (BIZ-001); the names,
//! the pest attestation and agency license (D-2711, D-2712); the ROC number bound once by
//! `check_license`, or kept until a list exists ([`Form::own_record`], D-7682); then `signup_record_pooled` read in this request decides the match and flag
//! (`record_match`, BIZ-016) and the screen: the masked contact, the saved-sign-up screen for
//! `NoContact` (needs review), or a bare 503 with `Retry-After` for `Unreadable` and `Unbound`.
//! The names and licenses are stored in the sign-up's own transaction (L-3451, D-7642).
//! The record is never stored, logged or put in an error, and every answer is `no-store`
//! (SEC-034). The sign-up is bound to the browser by the [`SIGNUP_COOKIE`] (SEC-019, D-3641),
//! checked by [`bound_signup`].
//!
//! T460 (BIZ-002, BIZ-026, TXT-038, D-3779): the identity steps ([`Ask`], `Form::step`, D-3769)
//! act only for the cookie's sign-up while it is open and `signup_progress` allows the step; the
//! record contact is read in that request, never stored or logged; codes go through
//! [`IdentityCodes`].
//!
//! T462 (BIZ-042, SEC-004, SEC-034, SEC-042, D-462, D-3676): [`INBOX_CHECK_ROUTE`] is served after
//! activation behind `business_principal`, not the binding cookie; it keeps the Business door, so
//! no business person gets the 401 sign-in answer. Its `GET` shows `email_check_page` for the
//! person's own `Acting` and `?app=`; its `POST` (CSRF-checked, cross-site refused, each a
//! `csrf_rejected` event) sends the sample card or stores the answer. No sample pick step here.
//!
//! T464 (BIZ-049, BIZ-004, BIZ-007, SEC-004, SEC-034, SEC-042, D-3676, D-3851): the capability
//! step, [`CAPABILITY_ROUTE`], is served beside the inbox check behind `business_principal` for
//! the owner only (another member is the one 404 with an `authz_denied` event). Its `GET` shows the
//! T368 checklist (`offer_for`: the license classes, agency licenses, pest attestation, handyman
//! standing and the stored category switch) with the market's towns, the one-page form unless
//! `?step=` names a guided screen. A `POST` shows the screen its `?step=` names; the check screen's
//! form is pointed at `?step=save`, whose post saves through `save_capability` (T369's after-hours
//! rule) and answers 303 to [`INBOX_CHECK_ROUTE`]; a tick outside the offer saves nothing and shows
//! the form again, saying so (422, D-7682).
//!
//! T461 (BIZ-016, BIZ-019, BIZ-040, BIZ-058, SEC-014, D-3676, D-3743, D-3830): after the identity
//! code, [`SERVICE_AREA_ROUTE`] saves the base ZIP and radius and sends the first email code;
//! [`EMAIL_CHECK_ROUTE`] takes it (`confirm_mailbox`, which settles the sign-up) and
//! [`EMAIL_RESEND_ROUTE`] sends a new one. Each send is admitted first under `CODE_SENDS_PER_IP`
//! and [`SIGNUP_EMAIL_CODES_PER_BUSINESS`]; a refused send opens and sends nothing. The code goes
//! only to the sign-up mailbox through [`SignupMail`] and is never logged or stored here. An
//! activating code clears the [`SIGNUP_COOKIE`], emails the owner's sign-in link and shows the
//! done screen; a flagged one shows `Screen::Review` and keeps the cookie.
//!
//! T488 (WEB-019, D-4561): `lang=es` serves every step in Spanish (`Asked`, `Form::page`).
//!
//! T490 (SEC-025, BIZ-040, OPS-038, D-3750, D-3805): [`ServedSignUp::from_settings`] builds the
//! code sender and the sign-in mailer over `crate::email_provider`'s one client and shared daily
//! limit ([`provider_mail`]); with no provider (dev and CI without the Resend key) nothing is
//! emailed, as before. [`send_signup_code`] is the one admitted code send both code routes use.
//!
//! T916 (BIZ-052, SEC-041, D-6165, D-6167): after `checked_form` and before the mailbox is minted,
//! `Form::links` passes the typed Google and Yelp links through `businesses::api::check_links`; a
//! refusal is the form again on `google_link` or `yelp_link` with every entry kept, nothing stored.
//! `submit_stored_signup` saves a non-blank checked pair (`save_checked_links`, field-only audit) and
//! opens the email check in the sign-up's one transaction; a save error is the bare failure with
//! no cookie and nothing stored (D-7423, L-0052). `SignupOpener` is `GuardedOpener` except
//! in a test-control build in dev or CI, where only the two fixture links open.

use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::{Arc, LazyLock};

use axum::extract::{FromRef, FromRequest, Query, Request, State};
use axum::http::header::{CACHE_CONTROL, HOST, HeaderValue, LOCATION, RETRY_AFTER, SET_COOKIE};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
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
use laftly_businesses::api::{
    BusinessesError, Known, TradeOffer, business_names, keep_typed_roc, needs_roc_number,
    offer_for, save_capability,
};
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
use laftly_catalog::api::{Catalog, parse as parse_catalog, service_area_towns};
use laftly_core::api::{
    Clock, Environment, IdSecret, LinkKind, LinkSalt, Settings, SystemClock, TEST_CONTROL_COMPILED,
    brand, link_token,
};
use laftly_intake::api::{Admission, Key, Limit, admit_with};
use laftly_licensing::api::{
    Agency, CityRecord, ClassMap, ImportError, PestAttestation, check_license, latest_check_active,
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
use laftly_portals::api::{
    CAPABILITY_ROUTE, CapabilityPage, CapabilityProblem, CapabilityStep, CapabilityValues,
    RequestSite, capability_page, note_request_site,
};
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

mod resume;
use resume::{SignupMailbox, Visit};

/// TXT-035, D-3881: the business line's own sending number, read from the pairs (the last wins).
const BUSINESS_NUMBER: &str = "LAFTLY_BUSINESS_NUMBER";

/// SEC-019, D-3641: the cookie binding a browser to its sign-up: `<sign-up ID>.<salt>.<MAC>`.
pub const SIGNUP_COOKIE: &str = "__Host-laftly-signup";

/// The binding cookie's life: 30 days, so the wait for an identity letter fits (D-3641).
const SIGNUP_COOKIE_SECS: i64 = 30 * 24 * 60 * 60;

/// LIC-008: how long a business waits before trying again after an unreadable record.
const TRY_AGAIN_SECS: &str = "30";

/// SEC-014, SEC-025, PICK-055 (T461): sign-up email code sends per business, 5 per Arizona day,
/// counted after `CODE_SENDS_PER_IP`, so the cookie's holder cannot flood the address.
pub const SIGNUP_EMAIL_CODES_PER_BUSINESS: Limit =
    Limit::daily("signup.email_codes_per_business", 5);

/// What the form `POST` calls besides the pool (T459), each built from settings by
/// [`ServedSignUp::from_settings`].
pub struct StartAdapters {
    /// `LAFTLY_ID_SECRET` as text: `submit_stored_signup`'s idempotency key input (SEC-018).
    pub id_secret: SecretString,
    /// The vault for the sign-up mailbox (D-3262) and the text phone's link (`ContactDirectory`);
    /// `None` in dev and CI without keys, where the form `POST` stores nothing.
    pub vault: Option<(Vault, ContactDirectory)>,
    /// The Stripe client for the customer (BIZ-001); `None` in dev and CI without it, where
    /// `customer_ready` stays false for `ensure_customer` to retry.
    pub stripe: Option<StripePayments>,
    /// The license records on `LAFTLY_LICENSE_BASE_URL` (D-2954); `None` in dev and CI without
    /// it, where every record read is unreadable.
    pub records: Option<LicenseLists>,
    /// The saved-sign-up screen's list delay (BIZ-026).
    pub settings: SignupSettings,
    /// TXT-038: the Verify client the identity codes are sent and checked through (T460).
    pub verify: IdentityCodes,
    /// BIZ-016, BIZ-040: the email code and the owner's sign-in link (T461).
    pub mail: SignupMail,
}

/// A boxed Verify answer, so [`IdentityCodes`] can hold any Verify client.
type Pending<'a, T> = Pin<Box<dyn Future<Output = Result<T, AdapterError>> + Send + 'a>>;

/// [`VerifyAdapter`] in a form that can sit behind `dyn`.
trait Codes: Send + Sync {
    fn send<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        to: &'a str,
        by: CodeChannel,
    ) -> Pending<'a, String>;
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

/// BIZ-002, TXT-038: the identity steps' Verify client, whichever one it is: Twilio's, the dev
/// and CI stand-in `NoVerify` (every send and check fails) or a test's fake. D-3855: a record
/// phone reaches it as the record wrote it (e.g. `928-555-0142`), so a US number is put in E.164
/// (`+1` and ten digits, `privacy::api::normalize_phone`) before each send and check; an email
/// address or anything else goes as it is.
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

/// BIZ-002, D-3855: `to` as Verify takes it: a US phone in E.164, anything else unchanged.
fn e164(to: &str) -> String {
    normalize_phone(to).unwrap_or_else(|_| to.to_owned())
}

/// What the routes read: the pool, the sealing key, the fee box's settings and the adapters.
struct Form {
    pool: PgPool,
    secret: IdSecret,
    confirm: ConfirmSettings,
    start: StartAdapters,
    business_number: Option<SendingNumber>,
    opener: SignupOpener,
}

/// BIZ-052, SEC-041, D-6165 (T916): what opens a review link typed at sign-up. Always
/// [`SignupOpener::Guarded`] (`businesses::api::GuardedOpener`), except in a build carrying the
/// test-control feature whose validated environment is dev or CI; no request or setting selects it
/// otherwise, and [`ServedSignUp::new`] is always guarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignupOpener {
    /// The guarded fetch under the site's policy (SEC-041).
    Guarded,
    /// Opens only the two synthetic fixture links, never the network (T851's journey).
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

/// T916, D-6165: the fixture opener's only open links, `https://g.page/<brand>-fixture-open` for
/// Google and `https://www.yelp.com/biz/<brand>-fixture-open` for Yelp, the brand's short name in
/// lower case (D-1932); every other link, the other site's included, does not open.
fn fixture_opens(site: ReviewSite, url: &str) -> bool {
    let at = match site {
        ReviewSite::Google => "https://g.page/",
        ReviewSite::Yelp => "https://www.yelp.com/biz/",
    };
    let slug = format!("{}-fixture-open", brand().short_name().to_ascii_lowercase());
    url.strip_prefix(at) == Some(slug.as_str())
}

/// Draft Spanish for the native-speaker review (WEB-019, D-180, D-6167): the wrong Google link.
const ES_GOOGLE_WRONG: &str = "Pegue el enlace de su perfil de negocio de Google, el que le da su botón Compartir. Debe empezar con https:// e ir a g.page, maps.app.goo.gl, share.google, g.co/kgs o google.com/maps, sin ningún número de teléfono.";

/// Draft Spanish for the native-speaker review (WEB-019, D-180, D-6167): the wrong Yelp link.
const ES_YELP_WRONG: &str = "Pegue el enlace de la página de su negocio en Yelp. Debe empezar con https://www.yelp.com/biz/ y no tener ningún número de teléfono.";

/// Draft Spanish for the native-speaker review (WEB-019, D-180, D-6167): a link that did not open.
const ES_LINK_CLOSED: &str = "No pudimos abrir esa página. Revise el enlace o déjelo en blanco.";

/// BIZ-052, A11Y-030, D-6167: the refused link's form field and its reason in `language`; the
/// English reason is `LinkRefusal::reason` unchanged.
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

/// The served sign-up routes (T302: the form page; T459: the form `POST`; T460: the identity
/// steps; T462: the inbox check behind the business session).
///
/// Review links (BIZ-052, T916, D-439, D-7423): the form `POST` checks the typed Google and Yelp
/// links before anything is stored (`Form::links`); `submit_stored_signup` saves a non-blank checked
/// pair with `save_checked_links` (one row, one field-only audit) and opens the sign-up email's
/// check in the sign-up's one transaction, so a save or check error stores no business and the
/// post answers the bare failure with no binding cookie (L-0052). A retry then starts clean,
/// with no half-stored business left behind for the same email or phone.
pub struct ServedSignUp(Router);

impl ServedSignUp {
    /// The form page and its `POST` over `pool`, sealing and binding with `secret` (CON-019,
    /// SEC-019, D-3602), showing the fee box with `confirm`'s window (BIZ-030) and storing the
    /// sign-up through `start`; `business_number` is the configured business sending number
    /// each page reads the texting switch with (TXT-035, D-3881).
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

    /// As [`ServedSignUp::new`], review links opened by `opener` (T916).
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
    /// vault, the Stripe client, the license records and the Verify client from `pairs` (D-2954,
    /// D-3055, TXT-038).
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

/// The form `POST`'s adapters from `pairs`, required in test and live as their own parts require
/// them (D-2954, D-3262).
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

/// SEC-025, BIZ-040, OPS-038 (T490, D-3750): the sign-up's code sender and sign-in mailer over
/// `crate::email_provider`'s one client, email key, postal line and shared daily limit, so code,
/// sign-in and account emails count against one daily quota; with no provider or no vault (dev and
/// CI without the Resend key) the code and link are stored but not emailed (D-3186).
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

/// A boxed email send's answer; the error carries no value (R5).
type Sent<'a> = Pin<Box<dyn Future<Output = Result<(), ()>> + Send + 'a>>;

/// When a sign-in link is made, and the time after which an earlier one makes it needless.
type LinkTimes = (Timestamp, Timestamp);

/// The two emails sign-up sends, in a form that can sit behind `dyn`.
trait Mails: Send + Sync {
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
    vault: Option<Arc<Vault>>,
    code: Option<MailboxCodeSender<E>>,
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

/// BIZ-016, BIZ-040, SEC-004, D-3743: what sign-up emails: the mailbox code, opened under
/// `AccountEmail` and sent by `MailboxCodeSender` to the sign-up mailbox only, and the owner's
/// normal sign-in link through `send_sign_in_link_pooled` and the server's [`SignInMailer`].
pub struct SignupMail(Box<dyn Mails>);

impl SignupMail {
    /// Codes opened in `vault` and sent by `code`, links sent by `link`; with no vault or no
    /// code sender no code is emailed (D-3186).
    #[must_use]
    pub fn new<E: EmailAdapter + Send + Sync + 'static>(
        vault: Option<Arc<Vault>>,
        code: Option<MailboxCodeSender<E>>,
        link: SignInMailer<E>,
    ) -> Self {
        Self(Box::new(Mailers { vault, code, link }))
    }
}

/// TXT-038, D-3216: the Twilio Verify client, or in dev and CI without Twilio settings the
/// `NoVerify` stand-in, as `ServedSignIn::from_settings` builds its own.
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

/// BIZ-021, CON-019, SEC-042: `GET` [`SIGNUP_ROUTE`], the form with the box unticked, the
/// pre-session cookie and its CSRF token, and the shown channels sealed for that token. Changes
/// nothing stored; any failure is a bare 500 logged once without values.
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

/// BIZ-021, LIC-003: the stored switched-on categories in code order, each "Open now" or
/// "Coming later" by the shipped class map; `None` when the database or the map fails.
async fn categories(pool: &PgPool) -> Option<Vec<(String, &'static str)>> {
    let mut conn = pool.acquire().await.ok()?;
    let enabled = stored_enabled(&mut conn).await.ok()?;
    let map = ClassMap::shipped().ok()?;
    let codes: Vec<&str> = enabled.iter().map(String::as_str).collect();
    Some(stored_category_list(map, &enabled, &codes))
}

/// SEC-014, SEC-015, SEC-042, SEC-048, D-1951: `POST` [`SIGNUP_FORM_ROUTE`]. `admit_sign_up`
/// first (a refusal is the bare failure and does nothing else); then a cross-site post or one
/// whose `csrf` field is not the pre-session cookie's token is a 403 and a `csrf_rejected`
/// security event, storing nothing else; then [`Form::submit`].
async fn start_post(State(form): State<Arc<Form>>, request: Request) -> Response {
    let now = Timestamp::now();
    let ip = security_event_client(&request);
    let admitted = admit_sign_up(&form.pool, ip, now).await;
    if !matches!(admitted, Ok(Admission::Admitted)) {
        return failure("sign-up limit");
    }
    match same_site(&form.pool, request, (SIGNUP_FORM_ROUTE, START_NAMES), now).await {
        Ok((fields, jar)) => {
            let posted = Posted(&fields);
            let asked = form.switched_now(posted.asked()).await;
            form.submit(&posted, (asked, jar, now)).await
        }
        Err(refused) => *refused,
    }
}

/// SEC-010, SEC-042, SEC-048: the fields and cookies of a same-site post to `route` whose `csrf`
/// is the cookie's token; else the 403 and `csrf_rejected` event ([`refuse`]), or a 400 for a body
/// that is no form, holds a name outside `names` or repeats a single-value name. A cross-site post
/// is refused before its body is read, so a broken one is recorded too (L-0055).
async fn same_site(
    pool: &PgPool,
    request: Request,
    (route, names): (&'static str, &'static [&'static str]),
    now: Timestamp,
) -> Result<(Vec<(String, String)>, CookieJar), Box<Response>> {
    let ip = security_event_client(&request);
    let headers = request.headers().clone();
    let host = headers.get(HOST).and_then(|h| h.to_str().ok());
    if is_cross_site(&headers, host) {
        return Err(Box::new(refuse(pool, (ip, route), &headers, now).await));
    }
    let parsed = axum::Form::<Vec<(String, String)>>::from_request(request, &()).await;
    let Some(fields) = parsed.ok().map(|f| f.0).filter(|f| strict_names(f, names)) else {
        return Err(Box::new(StatusCode::BAD_REQUEST.into_response()));
    };
    let jar = CookieJar::from_headers(&headers);
    if !csrf_matches(&jar, Posted(&fields).get("csrf")) {
        return Err(Box::new(refuse(pool, (ip, route), &headers, now).await));
    }
    Ok((fields, jar))
}

/// SEC-048: the 403 for a cross-site or wrong-CSRF post to `route`, with its security event
/// (request ID and route, no actor: there is no session) while the per-minute cap admits it.
async fn refuse(
    pool: &PgPool,
    (ip, route): (IpAddr, &'static str),
    headers: &HeaderMap,
    now: Timestamp,
) -> Response {
    let request_id = headers
        .get("x-request-id")
        .and_then(|id| Uuid::try_parse_ascii(id.as_bytes()).ok());
    let refusal = Refusal {
        kind: SecurityEventKind::CsrfRejected,
        route: route.to_owned(),
        request_id,
        client: ip,
        actor_ref: None,
    };
    record_refusal(pool, refusal, now).await;
    (StatusCode::FORBIDDEN, no_store()).into_response()
}

/// The posted form's fields, read by name.
struct Posted<'a>(&'a [(String, String)]);

impl<'a> Posted<'a> {
    /// The first value posted as `name`, or empty.
    fn get(&self, name: &str) -> &'a str {
        let found = self.0.iter().find(|(n, _)| n == name);
        found.map_or("", |(_, v)| v.as_str())
    }

    /// Every value posted as `name`.
    fn all(&self, name: &str) -> Vec<&'a str> {
        let named = self.0.iter().filter(|(n, _)| n == name);
        named.map(|(_, v)| v.as_str()).collect()
    }

    /// The value posted as `name` when it is not blank.
    fn given(&self, name: &str) -> Option<&'a str> {
        Some(self.get(name)).filter(|v| !v.trim().is_empty())
    }

    /// D-2943: the typed names, numbers and links, kept on the form again.
    fn fill(&self, entered: &mut Entered<'a>) {
        entered.business_name = self.get("business_name");
        entered.trade_name = self.get("trade_name");
        entered.roc_number = self.get("roc_number");
        entered.btr_number = self.get("btr_number");
        entered.city_license_number = self.get("city_license_number");
        entered.google_link = self.get("google_link");
        entered.yelp_link = self.get("yelp_link");
    }
}

impl Form {
    /// TXT-035, BIZ-036, D-3881: `asked` with the business-texting switch as stored now, failing
    /// closed: on only while the stored switch is on and the business number is configured.
    async fn switched<'a>(&self, db: &mut PgConnection, asked: Asked<'a>) -> Asked<'a> {
        let texting_on = business_texting_on(db, self.business_number.as_ref()).await;
        Asked {
            texting_on,
            ..asked
        }
    }

    /// As [`Form::switched`] on a connection of its own; none to be had counts as off.
    async fn switched_now<'a>(&self, asked: Asked<'a>) -> Asked<'a> {
        match self.pool.acquire().await {
            Ok(mut db) => self.switched(&mut db, asked).await,
            Err(_) => asked,
        }
    }

    /// CON-019, D-2943, D-3262, BIZ-001: the consent from the verified seal (else the form again
    /// with `CONSENT_AGAIN`), the names screened (else the form again with the reason), the box
    /// ticked (else `CONSENT_MISSING`, nothing minted), the text phone, categories and source
    /// code checked (`checked_form`, nothing minted), the mailbox minted from the typed address,
    /// then `submit_stored_signup`, unless [`Form::new_only`] answers a form posted again.
    async fn submit(&self, posted: &Posted<'_>, (csrf, jar, now): Visit<'_>) -> Response {
        let channels = ChannelPost::parse(posted.0, csrf.texting_on, (&self.secret, csrf.csrf));
        let (mut entered, ticks) = (channels.entered(), posted.all("category"));
        posted.fill(&mut entered);
        posted.keep(&mut entered, &ticks);
        let chosen = channels.consent_channels();
        let Some(chosen) = chosen.filter(|_| channels.problem().is_none()) else {
            return self.again(&entered, csrf).await;
        };
        let names = (posted.get("business_name"), posted.given("trade_name"));
        if let Err(refused) = screen_names(names.0, names.1, posted.given("city_license_number")) {
            let reason = refused.reason();
            entered.problem = Some((name_field(refused), reason.as_str()));
            return self.again(&entered, csrf).await;
        }
        if !entered.consent {
            return self.refused(&SignupRefusal::NoConsent, entered, csrf).await;
        }
        let (Some((vault, directory)), Ok(map)) = (&self.start.vault, ClassMap::shipped()) else {
            return failure("vault or class map");
        };
        let has_phone = channels.text_phone.is_some();
        let mut form = match checked_form(posted, (&self.pool, map), &chosen, has_phone).await {
            Ok(form) => form,
            Err(refusal) => return self.refused(&refusal, entered, csrf).await,
        };
        let links = match self.links(posted, &entered, csrf).await {
            Ok(links) => links,
            Err(again) => return *again,
        };
        // L-3318, D-7581: the same form posted again stores nothing new and shows its stored step.
        let typed = (&links, channels.text_phone.as_ref());
        let kept = (posted, &mut form, &entered);
        let minted = self.minted(vault, kept, typed, (csrf, jar, now));
        let tx = match minted.await {
            Ok(tx) => tx,
            Err(answer) => return *answer,
        };
        let consent = SignupConsent {
            ticked: entered.consent,
            channels: &chosen,
            text_phone: channels.text_phone.as_ref().map(|p| (directory, p)),
        };
        let keys = (&self.start.id_secret, map);
        match submit_stored_signup(tx, keys, (&form, &links), consent, now).await {
            Ok(open) => self.stored(open, posted, csrf, now).await,
            Err(refusal) => self.refused(&refusal, entered, csrf).await,
        }
    }

    /// BIZ-052, SEC-041, D-439 (T916): the typed Google and Yelp links through `check_links`
    /// (blank is none, shape before any fetch, Google before Yelp); a refusal is the field and
    /// reason on the form again with all of `entered`, so nothing is minted or stored.
    async fn links(
        &self,
        posted: &Posted<'_>,
        entered: &Entered<'_>,
        csrf: Asked<'_>,
    ) -> Result<ReviewLinks, Box<Response>> {
        let (google, yelp) = (posted.given("google_link"), posted.given("yelp_link"));
        match check_links(&self.opener, google, yelp).await {
            Ok(links) => Ok(links),
            Err(refused) => {
                let problem = Some(link_problem(refused, csrf.language));
                let again = Entered {
                    problem,
                    ..*entered
                };
                Err(Box::new(self.again(&again, csrf).await))
            }
        }
    }

    /// D-3262: mint inside the sign-up transaction so a switch change rolls back the mailbox.
    async fn mailbox(&self, vault: &Vault, address: &str) -> Option<SignupMailbox> {
        let mut tx = self.pool.begin().await.ok()?;
        match mailbox_for(&mut tx, vault, address).await {
            Ok(id) => Some((tx, Some(id))),
            Err(BusinessContactError::BadAddress) => Some((tx, None)),
            Err(_) => None,
        }
    }

    /// CON-019, A11Y-030: a refusal that stored nothing shows the form again (with its message
    /// when the form can fix it); any other is the bare failure.
    async fn refused(
        &self,
        refusal: &SignupRefusal,
        mut entered: Entered<'_>,
        csrf: Asked<'_>,
    ) -> Response {
        let fixable = matches!(
            refusal,
            SignupRefusal::NoConsent
                | SignupRefusal::NoTextPhone
                | SignupRefusal::NoRocNumber
                | SignupRefusal::Signup(
                    SignupError::NoEmail | SignupError::BadCategories | SignupError::BadSourceCode
                )
        );
        if !fixable {
            return failure("sign-up store");
        }
        entered.problem = refusal_problem(refusal);
        self.again(&entered, csrf).await
    }

    /// D-2943: the form again with what was typed and the reason, sealed for the same token.
    async fn again(&self, entered: &Entered<'_>, csrf: Asked<'_>) -> Response {
        let Some(categories) = categories(&self.pool).await else {
            return failure("category list");
        };
        match self.page(Screen::FormAgain(&categories, entered), csrf) {
            Some(html) => (no_store(), Html(html)).into_response(),
            None => failure("sign-up template"),
        }
    }

    /// The screen's page for `csrf`, its shown channels sealed (CON-019).
    fn page(&self, screen: Screen<'_>, csrf: Asked<'_>) -> Option<String> {
        let parts = Parts {
            texting_on: csrf.texting_on,
            language: csrf.language,
            csrf: csrf.csrf,
            fees: fee_numbers(self.confirm, WindowRules::default()),
        };
        sealed_signup_page(screen, &parts, &self.secret).ok()
    }

    /// SEC-019, D-3641, D-7423, D-7642: the rest of the sign-up `open`, then its commit.
    ///
    /// `submit_stored_signup` has written, on `open`'s transaction, the business, its owner, a
    /// chosen text phone, the consent rows, the checked review links (BIZ-052, T916) and the
    /// sign-up email's check, opened unsent so activation waits for it (BIZ-040, D-1846; its code
    /// is dropped and the email step opens a new one). A waitlist sign-up is only that.
    ///
    /// Here, on the same transaction: the names and licenses (L-3451). The binding cookie is made
    /// before the commit, so a failure up to it stores nothing and one after it, or a commit whose
    /// answer was lost, still sets the cookie: the same browser posts the form again or presses a
    /// step to go on ([`Form::matched`]). The contact screen's own record read decides the match
    /// ([`Self::contact`]). All `no-store` (SEC-034).
    async fn stored(
        &self,
        mut open: OpenSignUp,
        posted: &Posted<'_>,
        csrf: Asked<'_>,
        now: Timestamp,
    ) -> Response {
        let up = open.recorded();
        let stripe = Customers(self.start.stripe.as_ref());
        let keys = (&stripe, &self.start.id_secret);
        if up.waitlist {
            return match warn_no_customer(open.commit(&self.pool, keys).await) {
                Ok(_) => self.waitlist(up.business, csrf).await,
                Err(_) => failure("sign-up commit"),
            };
        }
        let Some(cookie) = binding_cookie(&self.secret, up.business) else {
            return failure("sign-up binding");
        };
        if licenses(open.db(), up.business, posted).await.is_err() {
            return failure("names or licenses");
        }
        let mut response = match warn_no_customer(open.commit(&self.pool, keys).await) {
            Ok(_) => self.contact(up.business, csrf, now).await,
            Err(_) => failure("sign-up commit"),
        };
        response.headers_mut().append(SET_COOKIE, cookie);
        (no_store(), response).into_response()
    }

    /// BIZ-016, LIC-008, LIC-011, LIC-048, SEC-034, D-2954: one `signup_record_pooled` read
    /// decides the match, the flag and the screen; nothing from the record is stored, logged or
    /// put in an error. `Unreadable` and `Unbound` change nothing and answer 503 with
    /// `Retry-After`. No connection is held during the outside lookup (L-3184).
    async fn contact(&self, business: Uuid, csrf: Asked<'_>, now: Timestamp) -> Response {
        let Ok(record) = self.own_record(business).await else {
            return failure("sign-up record");
        };
        if self.matched(business, &record, now).await.is_err() {
            return failure("record match");
        }
        let delay = self.start.settings.list_delay_days;
        let screen = match &record {
            SignupRecord::Read(found) => found
                .masked()
                .map_or(Screen::NumberOld(delay), |to| Screen::Contact(to, None)),
            SignupRecord::NoContact => Screen::NumberOld(delay),
            SignupRecord::Unreadable | SignupRecord::Unbound => return try_again(),
        };
        shown(self.page(screen, csrf))
    }

    /// BIZ-016, LIC-011: records the match and flag `record` gives `business`, in one transaction.
    /// The match is the stored license check's; with no check a found record passes (a city-list
    /// business). A record that could not be read records nothing.
    async fn matched(
        &self,
        business: Uuid,
        record: &SignupRecord,
        now: Timestamp,
    ) -> Result<(), ()> {
        let found = match record {
            SignupRecord::Read(_) => Some(true),
            SignupRecord::NoContact => None,
            SignupRecord::Unreadable | SignupRecord::Unbound => return Ok(()),
        };
        let mut tx = self.pool.begin().await.map_err(drop)?;
        let active = latest_check_active(&mut tx, business).await;
        let passed = active.map_err(drop)?.or(found);
        let matched = record_match(&mut tx, business, passed, record.flag(), now).await;
        matched.map_err(drop)?;
        tx.commit().await.map_err(drop)
    }
}

/// BIZ-002, BIZ-026: the identity step a `POST` asks for, one per route (D-3602, D-3676).
#[derive(Debug, Clone, Copy)]
enum Ask {
    /// "Send the code" and "Send a new code": the chain's next code (TXT-038).
    Send,
    /// "That number is old" and "Stop, I'll fix my record first" (D-288).
    Old,
    /// "Mail the letter".
    Letter,
    /// The typed identity code.
    Check,
}

impl Ask {
    /// The step's route, the security event's route (SEC-048).
    const fn path(self) -> &'static str {
        match self {
            Self::Send => CODE_SEND_ROUTE,
            Self::Old => NUMBER_OLD_ROUTE,
            Self::Letter => LETTER_ROUTE,
            Self::Check => IDENTITY_CHECK_ROUTE,
        }
    }
}

/// BIZ-026: `POST` [`CODE_SEND_ROUTE`], [`Ask::Send`].
async fn code_send(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Send).await
}

/// BIZ-026: `POST` [`NUMBER_OLD_ROUTE`], [`Ask::Old`].
async fn number_old(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Old).await
}

/// BIZ-026: `POST` [`LETTER_ROUTE`], [`Ask::Letter`].
async fn letter(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Letter).await
}

/// BIZ-002: `POST` [`IDENTITY_CHECK_ROUTE`], [`Ask::Check`].
async fn identity_check(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Check).await
}

/// SEC-019, SEC-042, SEC-048, D-3641: an identity step's `POST`. A cross-site or wrong-CSRF post
/// is the 403 with its security event; a missing or bad binding cookie is the bare 403; else
/// [`Form::step`] for the sign-up the cookie names. No posted ID or license number is read.
async fn step_post(form: Arc<Form>, request: Request, ask: Ask) -> Response {
    let now = Timestamp::now();
    let (fields, jar) = match same_site(&form.pool, request, ask.post(), now).await {
        Ok(posted) => posted,
        Err(refused) => return *refused,
    };
    let Some(business) = bound_signup(&jar, &form.secret) else {
        return not_now("binding");
    };
    let Ok(mut db) = form.pool.acquire().await else {
        return failure("database");
    };
    let posted = Posted(&fields);
    let asked = form.switched(&mut db, posted.asked()).await;
    let typed = (posted.get("code"), asked);
    form.step(db, (business, ask), typed, now).await
}

impl Form {
    /// BIZ-002, BIZ-016, BIZ-026, D-3641, D-3779: the business must be `Pending` or
    /// `NeedsReview` (`takes_identity_code`) and its code not done (else the bare 403); its record is read in this request
    /// (`signup_record_pooled`, the bound ROC number). `ask` acts only when `signup_progress`'s stored
    /// step allows it: a code send when the chain's next step is a text or email, the letter when
    /// it is the letter, the code check once any step was sent (so an early check takes no try);
    /// "That number is old" (D-178) any time, then the saved screen. While the sign-up waits on
    /// a new record (`waiting_on_record`, D-1712) every other press shows the saved screen and
    /// sends or checks nothing, so no code reaches the number called old. Any other press shows
    /// the stored state's screen and changes nothing. A sign-up whose form could not record its
    /// match has it recorded first (L-3451).
    async fn step(
        &self,
        conn: PoolConnection<Postgres>,
        (business, ask): (Uuid, Ask),
        (code, csrf): (&str, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let (at, matched) = match self.step_reached(conn, (business, ask), csrf).await {
            Ok(reached) => reached,
            Err(answer) => return *answer,
        };
        let Ok(record) = self.own_record(business).await else {
            return failure("sign-up record");
        };
        if !matched && self.matched(business, &record, now).await.is_err() {
            return failure("record match");
        }
        let found = match record {
            SignupRecord::Read(found) => found,
            SignupRecord::NoContact => return shown(self.saved(csrf)),
            SignupRecord::Unreadable | SignupRecord::Unbound => return try_again(),
        };
        let here = (&found, csrf);
        match (ask, at, next_step(found.contacts(), at)) {
            (Ask::Send, _, Some(Step::Text | Step::Email))
            | (Ask::Letter, _, Some(Step::Letter)) => self.send((business, at), here, now).await,
            (Ask::Send, _, Some(Step::Letter)) => self.screen(here, Some(Step::Letter), None),
            (Ask::Old, ..) => self.old(business, here, now).await,
            (Ask::Check, Some(at), _) => self.check((business, at), here, (code, now)).await,
            _ => self.screen(here, None, at.map(|s| (s, None))),
        }
    }

    /// The stored step `ask` acts on and whether the match is recorded, or the answer when it may
    /// not act now; `conn` goes back before the outside record is read (L-3184).
    async fn step_reached(
        &self,
        mut conn: PoolConnection<Postgres>,
        (business, ask): (Uuid, Ask),
        csrf: Asked<'_>,
    ) -> Result<(Option<Step>, bool), Box<Response>> {
        let db = &mut *conn;
        match stored_business(db, business).await {
            Ok(b) if b.status.takes_identity_code() => {}
            Ok(_) => return Err(Box::new(not_now("status"))),
            Err(_) => return Err(Box::new(failure("business"))),
        }
        let at = match signup_progress(db, business).await {
            Ok(progress) if !progress.code_done() => progress.step(),
            Ok(_) => return Err(Box::new(not_now("code done"))),
            Err(_) => return Err(Box::new(failure("sign-up progress"))),
        };
        match waiting_on_record(db, business).await {
            Ok(true) if !matches!(ask, Ask::Old) => Err(Box::new(shown(self.saved(csrf)))),
            Ok(_) => match match_recorded(db, business).await {
                Ok(matched) => Ok((at, matched)),
                Err(_) => Err(Box::new(failure("match read"))),
            },
            Err(_) => Err(Box::new(failure("waiting on record"))),
        }
    }

    /// D-178, D-1712: "That number is old", then the saved screen.
    async fn old(
        &self,
        business: Uuid,
        (found, csrf): (&RecordFound, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let Ok(mut db) = self.pool.acquire().await else {
            return failure("database");
        };
        let seen = (business, found.seen());
        match number_is_old(&mut db, &self.start.id_secret, seen, now).await {
            Ok(()) => shown(self.saved(csrf)),
            Err(_) => failure("number is old"),
        }
    }

    /// BIZ-002, TXT-038, D-1756: the chain's next code (a letter step is recorded), then its screen.
    async fn send(
        &self,
        (business, at): (Uuid, Option<Step>),
        (found, csrf): (&RecordFound, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let keys = (&self.start.verify, &self.start.id_secret);
        match send_code_pooled(&self.pool, keys, business, found.seen(), now).await {
            Ok(sent) => self.screen((found, csrf), None, sent.or(at).map(|s| (s, None))),
            Err(_) => failure("identity code send"),
        }
    }

    /// BIZ-002, BIZ-016, A11Y-030: the typed code checked by `check_code_pooled` for the stored step;
    /// right goes on to the service area (BIZ-058, T461), wrong shows the code screen again with
    /// `CodeProblem::Refused` (it answers only right or wrong, so an expired code is
    /// shown as refused).
    async fn check(
        &self,
        (business, at): (Uuid, Step),
        (found, csrf): (&RecordFound, Asked<'_>),
        (code, now): (&str, Timestamp),
    ) -> Response {
        let keys = (&self.start.verify, &self.start.id_secret);
        let typed = (code, now);
        match check_code_pooled(&self.pool, keys, business, found.contacts(), typed).await {
            Ok(true) => shown(self.page(Screen::ServiceArea(&AreaEntered::default()), csrf)),
            Ok(false) => self.screen((found, csrf), None, Some((at, Some(CodeProblem::Refused)))),
            Err(_) => failure("identity code check"),
        }
    }

    /// BIZ-026, SEC-034, D-3779: the screen for the stored state, the step from `signup_progress`
    /// (`code`: a sent step and its problem), never from `RecordFound::masked`: the code screen
    /// for a sent step; before any, the letter screen (`letter`, or a letter-only record) or the
    /// contact screen with any landline on the record; the saved screen when the record has no
    /// contact for the step. Always `no-store`.
    fn screen(
        &self,
        (found, csrf): (&RecordFound, Asked<'_>),
        letter: Option<Step>,
        code: Option<(Step, Option<CodeProblem>)>,
    ) -> Response {
        let delay = self.start.settings.list_delay_days;
        let first = letter.or_else(|| next_step(found.contacts(), None));
        let html = match (code, first) {
            (Some((at, problem)), _) => masked_for(found, at)
                .and_then(|to| self.page(Screen::IdentityCode(&to, problem), csrf)),
            (None, Some(Step::Letter)) => masked_for(found, Step::Letter)
                .and_then(|to| self.page(Screen::Letter(&to, delay), csrf)),
            (None, Some(step)) => masked_for(found, step).and_then(|to| {
                let landline = found.masked().filter(|m| m.kind() == ContactKind::Landline);
                self.page(Screen::Contact(&to, landline), csrf)
            }),
            (None, None) => None,
        };
        shown(html.or_else(|| self.saved(csrf)))
    }

    /// BIZ-026: the saved screen with the typical list delay.
    fn saved(&self, csrf: Asked<'_>) -> Option<String> {
        let delay = self.start.settings.list_delay_days;
        self.page(Screen::NumberOld(delay), csrf)
    }
}

/// BIZ-040, BIZ-058: a step after the identity code, one per route (D-3676).
#[derive(Debug, Clone, Copy)]
enum Later {
    /// The base ZIP and radius, then the first email code.
    Area,
    /// The typed email code.
    Check,
    /// "Send the email again".
    Resend,
}

impl Later {
    /// The step's route, the security event's route (SEC-048).
    const fn path(self) -> &'static str {
        match self {
            Self::Area => SERVICE_AREA_ROUTE,
            Self::Check => EMAIL_CHECK_ROUTE,
            Self::Resend => EMAIL_RESEND_ROUTE,
        }
    }
}

/// BIZ-058: `POST` [`SERVICE_AREA_ROUTE`], [`Later::Area`].
async fn area_post(State(form): State<Arc<Form>>, request: Request) -> Response {
    later_post(form, request, Later::Area).await
}

/// BIZ-040: `POST` [`EMAIL_CHECK_ROUTE`], [`Later::Check`].
async fn email_check(State(form): State<Arc<Form>>, request: Request) -> Response {
    later_post(form, request, Later::Check).await
}

/// BIZ-040: `POST` [`EMAIL_RESEND_ROUTE`], [`Later::Resend`].
async fn email_resend(State(form): State<Arc<Form>>, request: Request) -> Response {
    later_post(form, request, Later::Resend).await
}

/// SEC-019, SEC-042, SEC-048, D-3641: a later step's `POST`, as [`step_post`]: the cross-site or
/// wrong-CSRF 403 with its event, the bare 403 for a missing or bad binding cookie, then
/// [`Form::later`] for the cookie's sign-up and the client IP (SEC-040).
async fn later_post(form: Arc<Form>, request: Request, later: Later) -> Response {
    let now = Timestamp::now();
    let ip = security_event_client(&request);
    let (fields, jar) = match same_site(&form.pool, request, later.post(), now).await {
        Ok(posted) => posted,
        Err(refused) => return *refused,
    };
    let Some(business) = bound_signup(&jar, &form.secret) else {
        return not_now("binding");
    };
    let Ok(db) = form.pool.acquire().await else {
        return failure("database");
    };
    let posted = Posted(&fields);
    form.later(db, (business, later), &posted, (ip, now)).await
}

impl Form {
    /// BIZ-016, BIZ-058, D-3641, D-3779: the business must be `Pending` or `NeedsReview`, its
    /// identity code done and its email not yet verified (`signup_progress`), else the bare 403.
    /// The service area is taken once; the email steps only once it is saved (else the 403). The
    /// right email code posted again shows what it led to ([`Form::email_taken`], L-3446).
    async fn later(
        &self,
        mut conn: PoolConnection<Postgres>,
        (business, later): (Uuid, Later),
        posted: &Posted<'_>,
        (ip, now): (IpAddr, Timestamp),
    ) -> Response {
        let db = &mut *conn;
        if matches!(later, Later::Check) {
            let code = posted.get("code").trim();
            match signup_code_taken(db, &self.start.id_secret, business, code).await {
                Ok(Some(taken)) => {
                    let at = (now.max(taken), taken);
                    return self.email_taken(conn, business, posted.asked(), at).await;
                }
                Ok(None) => {}
                Err(_) => return failure("email code read"),
            }
        }
        match stored_business(db, business).await {
            Ok(b) if b.status.takes_identity_code() => {}
            Ok(_) => return not_now("status"),
            Err(_) => return failure("business"),
        }
        match signup_progress(db, business).await {
            Ok(p) if p.code_done() && !p.email_verified() => {}
            Ok(_) => return not_now("order"),
            Err(_) => return failure("sign-up progress"),
        }
        let Ok(area) = service_area(db, business).await else {
            return failure("service area");
        };
        let csrf = self.switched(db, posted.asked()).await;
        match (later, area.is_some()) {
            (Later::Area, false) => self.area(conn, business, (posted, csrf), (ip, now)).await,
            (Later::Area, true) => shown(self.page(Screen::EmailCode(None), csrf)),
            (Later::Check | Later::Resend, false) => not_now("no service area"),
            (Later::Resend, true) => self.email_code(conn, business, (ip, now), csrf).await,
            (Later::Check, true) => {
                let code = posted.get("code").trim();
                self.email_checked(conn, business, (code, csrf), now).await
            }
        }
    }

    /// BIZ-058, BIZ-049, A11Y-030: the base ZIP and radius parsed and saved, then the first
    /// email code; refused fields show the screen again with what was typed.
    async fn area(
        &self,
        db: PoolConnection<Postgres>,
        business: Uuid,
        (posted, csrf): (&Posted<'_>, Asked<'_>),
        (ip, now): (IpAddr, Timestamp),
    ) -> Response {
        let (base_zip, radius) = (posted.get("base_zip"), posted.get("radius"));
        let area = match ServiceArea::parse(base_zip, radius) {
            Ok(area) => area,
            Err(problems) => {
                let entered = AreaEntered {
                    base_zip,
                    radius,
                    problems: &problems,
                    carried: &[],
                };
                return shown(self.page(Screen::ServiceArea(&entered), csrf));
            }
        };
        let saved = self.save_area(db, (business, &area), (ip, now), csrf).await;
        let Ok(response) = saved else {
            return failure("service area save");
        };
        response
    }

    /// BIZ-040, SEC-014: one email code send ([`send_signup_code`]), then the email code
    /// screen, the same whether the send was admitted or refused.
    async fn email_code(
        &self,
        db: PoolConnection<Postgres>,
        business: Uuid,
        (ip, now): (IpAddr, Timestamp),
        csrf: Asked<'_>,
    ) -> Response {
        match self.send_email_code(db, business, (ip, now)).await {
            Ok(()) => shown(self.page(Screen::EmailCode(None), csrf)),
            Err(()) => failure("email code send"),
        }
    }

    /// [`send_signup_code`] with this form's pool, email key and mailers.
    async fn send_email_code(
        &self,
        db: PoolConnection<Postgres>,
        business: Uuid,
        (ip, now): (IpAddr, Timestamp),
    ) -> Result<(), ()> {
        let parts = (&self.start.id_secret, &self.start.mail);
        send_signup_code(parts, (&self.pool, db), business, (ip, now))
            .await
            .map_err(drop)
    }

    /// BIZ-040, BIZ-016, A11Y-030: the typed code through `confirm_mailbox`; a wrong or expired
    /// code (`confirm` answers only taken or not) shows `CodeProblem::Refused` and changes
    /// nothing else; a taken one leaves the business `Active` (`receives_cards`,
    /// [`Form::activated`]) or waiting in `NeedsReview` (`Screen::Review`, the cookie kept).
    async fn email_checked(
        &self,
        mut conn: PoolConnection<Postgres>,
        business: Uuid,
        (code, csrf): (&str, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let db = &mut *conn;
        let Ok(mailbox) = signup_mailbox(db, business).await else {
            return failure("sign-up mailbox");
        };
        let secret = &self.start.id_secret;
        match confirm_mailbox(db, secret, (business, mailbox), code, now).await {
            Ok(true) => {}
            Ok(false) => {
                let refused = Screen::EmailCode(Some(CodeProblem::Refused));
                return shown(self.page(refused, csrf));
            }
            Err(_) => return failure("email code check"),
        }
        let Ok(status) = stored_business(db, business).await.map(|b| b.status) else {
            return failure("business");
        };
        if status.receives_cards() {
            drop(conn);
            self.activated((business, mailbox), csrf, (now, now)).await
        } else if status.takes_identity_code() {
            shown(self.page(Screen::Review, csrf))
        } else {
            failure("status after email")
        }
    }

    /// L-3446, SEC-019: the right email code posted again with the binding cookie, as after a
    /// failed answer: the done screen of an active business or the review screen. An active one
    /// gets its sign-in link only when none was made since the code was taken (D-7642).
    async fn email_taken(
        &self,
        mut conn: PoolConnection<Postgres>,
        business: Uuid,
        csrf: Asked<'_>,
        at: LinkTimes,
    ) -> Response {
        let csrf = self.switched(&mut conn, csrf).await;
        match stored_business(&mut conn, business).await.map(|b| b.status) {
            Ok(status) if status.receives_cards() => {
                let Ok(mailbox) = signup_mailbox(&mut conn, business).await else {
                    return failure("sign-up mailbox");
                };
                drop(conn);
                self.activated((business, mailbox), csrf, at).await
            }
            Ok(status) if status.takes_identity_code() => shown(self.page(Screen::Review, csrf)),
            Ok(_) => not_now("status"),
            Err(_) => failure("business"),
        }
    }

    /// BIZ-016, SEC-004, D-3743: the owner's sign-in link to the sign-up mailbox (a failed send
    /// is logged once; the owner can ask for one at sign-in) unless one was made since the code
    /// was `taken`, then [`Form::finished`].
    async fn activated(
        &self,
        (business, mailbox): (Uuid, Uuid),
        csrf: Asked<'_>,
        (now, taken): LinkTimes,
    ) -> Response {
        let to = SignInAddress { business, mailbox };
        // Links are counted strictly after a time, and the first is made as the code is taken.
        let since = taken - SignedDuration::from_millis(1);
        if self
            .start
            .mail
            .0
            .link(&self.pool, to, (now, since))
            .await
            .is_err()
        {
            tracing::warn!("sign-up sign-in link not sent");
        }
        let Ok(mut db) = self.pool.acquire().await else {
            return failure("database");
        };
        self.finished(&mut db, business, csrf).await
    }

    /// BIZ-016, BIZ-031: the done screen and the cleared [`SIGNUP_COOKIE`]; a failed read keeps
    /// the cookie, so the same code posted again reaches the screen (L-3446).
    async fn finished(&self, db: &mut PgConnection, business: Uuid, csrf: Asked<'_>) -> Response {
        let Some(facts) = done(db, business, false).await else {
            return failure("done facts");
        };
        let mut response = shown(self.page(Screen::Done(&facts), csrf));
        let cleared =
            format!("{SIGNUP_COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=0");
        if let Ok(cleared) = HeaderValue::from_str(&cleared) {
            response.headers_mut().append(SET_COOKIE, cleared);
        }
        response
    }
}

/// BIZ-031: the done screen's facts for an active or waiting business, in its first sign-up trade by the
/// catalog's name; `None` when a read fails.
async fn done(db: &mut PgConnection, business: Uuid, waiting: bool) -> Option<DoneFacts> {
    let joined = join_facts(db, business).await.ok()??;
    let code = joined.trades().first()?.clone();
    let name = catalog_category(db, &code).await.ok()??.name;
    done_facts(db, business, (&code, &name), (waiting, !waiting))
        .await
        .ok()
}

/// BIZ-026, PRIV-016: the masked record contact `step` goes to; a letter's shows the record
/// address's town and ZIP, the part after its last comma in licensing's `street, town zip`.
fn masked_for(found: &RecordFound, step: Step) -> Option<MaskedContact> {
    let address = found.seen().address.map(ExposeSecret::expose_secret);
    let place = address.and_then(|a| a.rsplit_once(", "));
    let place = place.and_then(|(_, p)| p.rsplit_once(' '));
    MaskedContact::for_step(found.contacts(), step, place.unwrap_or_default())
}

/// SEC-034: a screen's page, `no-store`; a page that failed to render is the bare failure.
fn shown(html: Option<String>) -> Response {
    html.map_or_else(
        || failure("sign-up template"),
        |h| (no_store(), Html(h)).into_response(),
    )
}

/// LIC-008: an unreadable or unbound record changes nothing: 503 with `Retry-After`.
fn try_again() -> Response {
    let wait = [(RETRY_AFTER, HeaderValue::from_static(TRY_AGAIN_SECS))];
    (StatusCode::SERVICE_UNAVAILABLE, no_store(), wait).into_response()
}

/// SEC-019, D-3641: a step refused for its binding or the business's status: the bare 403,
/// `no-store`, nothing changed or sent, logged once by reason without values.
fn not_now(why: &'static str) -> Response {
    tracing::info!(why, "sign-up step refused");
    (StatusCode::FORBIDDEN, no_store()).into_response()
}

/// D-2943, D-2711, D-2712, LIC-015, LIC-016, LIC-047: the screened names, a pest business's
/// complete attestation, the `btr_number` for a home-inspection or alarm category (the BTR's
/// licenses, stored `typed_unchecked` until a BTR source checks it, LIC-034, D-4310; never for septic pumping, whose ADEQ license the form has no field for, D-3726) and
/// the ROC number bound once by `check_license`, or kept unbound before any ROC list (D-7682). An incomplete attestation or a blank agency number records nothing for that agency.
///
/// On the sign-up's transaction, so an error leaves nothing of the sign-up stored (L-3451).
async fn licenses(db: &mut PgConnection, business: Uuid, posted: &Posted<'_>) -> Result<(), ()> {
    let names = (posted.get("business_name"), posted.given("trade_name"));
    let city = posted.given("city_license_number");
    save_business_name(db, business, names, city)
        .await
        .map_err(|_| ())?;
    let actor = Actor::Business(business);
    let (pest, agencies) = typed_licenses(posted);
    if let Some(pest) = pest {
        let recorded = record_pest_attestation(db, business, &pest, actor).await;
        recorded.map_err(|_| ())?;
    }
    for typed in agencies {
        let recorded = record_typed_agency_number(db, business, typed, actor).await;
        recorded.map_err(|_| ())?;
    }
    let Some(roc) = posted.given("roc_number") else {
        return Ok(());
    };
    match check_license(db, business, roc).await {
        Ok(_) => Ok(()),
        Err(ImportError::NoList) => keep_typed_roc(db, business, roc).await.map_err(drop),
        Err(_) => Err(()),
    }
}

/// LIC-047, D-2712, D-4310: the pest attestation and agency numbers `posted` gives, as
/// [`licenses`] stores them.
fn typed_licenses<'a>(posted: &Posted<'a>) -> (Option<PestAttestation>, Vec<(Agency, &'a str)>) {
    let chosen = posted.all("category");
    let ticks = posted.all("pest_category");
    let pest = PestAttestation::new(
        posted.get("pest_license") == "yes",
        posted.get("pest_number"),
        ticks.contains(&"wood_destroying"),
        ticks.contains(&"weed_control"),
    );
    let pest = pest
        .ok()
        .filter(|_| chosen.contains(&Agency::PestManagement.category()));
    let btr = |a: &Agency| matches!(a, Agency::HomeInspector | Agency::AlarmBusiness);
    let agencies = chosen.iter().filter_map(|c| Agency::for_category(c));
    let number = posted.given("btr_number");
    let numbered = |agency| number.map(|number| (agency, number));
    (pest, agencies.filter(btr).filter_map(numbered).collect())
}

/// CON-019, BIZ-001, BIZ-019, BIZ-053, D-3725: the form's refusals that `submit_stored_signup` would give
/// after the mailbox is minted (no channel, a text box with no phone, a category or source code
/// `check_stored_signup` refuses) and a blank ROC number for a trade that needs one (LIC-006,
/// D-7682; not on the waitlist, which stores no license), checked first so a refused form leaves no `privacy.business_mailbox`
/// row behind. The mailbox is checked with a placeholder; the caller sets the minted one.
async fn checked_form(
    posted: &Posted<'_>,
    (pool, map): (&PgPool, &ClassMap),
    chosen: &[ConsentChannel],
    has_phone: bool,
) -> Result<SignUpForm, SignupRefusal> {
    if chosen.is_empty() {
        return Err(SignupRefusal::NoConsent);
    }
    if chosen.contains(&ConsentChannel::Text) && !has_phone {
        return Err(SignupRefusal::NoTextPhone);
    }
    let categories = posted.all("category").into_iter().map(str::to_owned);
    let form = SignUpForm {
        categories: categories.collect(),
        mailbox_id: Some(Uuid::nil()),
        heard_from: None,
        g_code: None,
    };
    let checked = check_stored_signup(pool, map, &form).await;
    let waitlist = checked.map_err(SignupRefusal::Signup)?;
    if !waitlist && posted.given("roc_number").is_none() {
        let needed = needs_roc_number(pool, &form.categories).await;
        if needed.map_err(|e| SignupRefusal::Signup(SignupError::Businesses(e)))? {
            return Err(SignupRefusal::NoRocNumber);
        }
    }
    Ok(form)
}

impl<'a> Posted<'a> {
    /// A11Y-012, CON-019, D-4052: keep email, phone, categories, pest attestation, pest license
    /// number, pest classes and E-SIGN box from this post alone on the form again, never from
    /// anything stored.
    fn keep<'b>(&self, entered: &mut Entered<'b>, categories: &'b [&'b str])
    where
        'a: 'b,
    {
        entered.email = self.get("email");
        entered.text_phone = self.get("text_phone");
        entered.categories = categories;
        entered.pest_license = self.get("pest_license") == "yes";
        entered.pest_number = self.get("pest_number");
        let pest_classes = self.all("pest_category");
        entered.pest_wood_destroying = pest_classes.contains(&"wood_destroying");
        entered.pest_weed_control = pest_classes.contains(&"weed_control");
        entered.consent = self.get("consent") == "yes";
    }
}

/// D-2943: the field a refused name is shown beside.
const fn name_field(refused: NameRefusal) -> &'static str {
    match refused {
        NameRefusal::CityLicense
        | NameRefusal::CityLicenseScreened(_)
        | NameRefusal::CityLicenseCharacters => "city_license_number",
        NameRefusal::Missing | NameRefusal::TooLong | NameRefusal::Screened(_) => "business_name",
    }
}

/// SEC-019, D-3641: the `Set-Cookie` value binding this browser to `signup`: its ID, a fresh
/// 128-bit salt and the `link_token` MAC over both; `None` when no random salt could be drawn.
fn binding_cookie(secret: &IdSecret, signup: Uuid) -> Option<HeaderValue> {
    let salt = LinkSalt::generate().ok()?;
    let mac = link_token(secret, LinkKind::Action, signup, &salt);
    let salt: String = salt.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let value = format!(
        "{SIGNUP_COOKIE}={signup}.{salt}.{}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={SIGNUP_COOKIE_SECS}",
        mac.as_str()
    );
    HeaderValue::from_str(&value).ok()
}

/// SEC-019, D-3641: the sign-up the request's [`SIGNUP_COOKIE`] names, only when its MAC is the
/// one `secret` makes over its ID and salt, compared in constant time; any other shape is `None`.
#[must_use]
pub fn bound_signup(jar: &CookieJar, secret: &IdSecret) -> Option<Uuid> {
    let cookie = jar.get(SIGNUP_COOKIE)?;
    let mut parts = cookie.value().split('.');
    let (id, salt, mac) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let id = Uuid::try_parse(id).ok()?;
    let salt = LinkSalt::from_bytes(&unhex(salt)?).ok()?;
    let want = link_token(secret, LinkKind::Action, id, &salt);
    let (want, got) = (Sha256::digest(want.as_str()), Sha256::digest(mac));
    let differ = want
        .iter()
        .zip(got.iter())
        .fold(0_u8, |acc, (a, b)| acc | (a ^ b));
    (differ == 0).then_some(id)
}

/// Lower-case or upper-case hex to bytes; `None` for an odd length or a non-hex digit.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let pairs = (0..text.len()).step_by(2);
    pairs
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// D-2954: the license records, or every read unreadable when none are configured (dev and CI).
struct Records<'a>(Option<&'a LicenseLists>);

impl LicenseRecords for Records<'_> {
    async fn lookup_record(&self, list: &str, number: &str) -> Result<Vec<u8>, AdapterError> {
        match self.0 {
            Some(lists) => lists.lookup_record(list, number).await,
            None => Err(AdapterError::NotSent),
        }
    }
}

/// BIZ-001: the Stripe customer through the client, or not made (dev and CI with no client), so
/// `customer_ready` stays false. The sign-up makes no other Stripe call; the rest refuse.
struct Customers<'a>(Option<&'a StripePayments>);

impl PaymentsAdapter for Customers<'_> {
    async fn create_customer(
        &self,
        idempotency: &IdempotencyKey,
        business_id: &str,
    ) -> Result<String, AdapterError> {
        match self.0 {
            Some(stripe) => stripe.create_customer(idempotency, business_id).await,
            None => Err(AdapterError::NotSent),
        }
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

/// BIZ-042, D-3676: the inbox check, served after activation behind the business session; a path
/// under `/b/signup` outside D-3641's nine open step paths, so it keeps the Business door.
pub const INBOX_CHECK_ROUTE: &str = "/b/signup/inbox";

/// The inbox check's state: the pool and the shared web security its CSRF check records through.
#[derive(Clone)]
struct Inbox {
    pool: PgPool,
    security: WebSecurity,
}

impl FromRef<Inbox> for WebSecurity {
    fn from_ref(inbox: &Inbox) -> Self {
        inbox.security.clone()
    }
}

/// The mail app the page's own `GET` form sends back (BIZ-042).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AppQuery {
    app: Option<String>,
}

/// The inbox check's posted form: the CSRF token, the mail app and either the send step or an
/// answer (`email_check.html`'s two forms, which post to their own path).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct InboxForm {
    csrf: String,
    app: Option<String>,
    step: Option<String>,
    answer: Option<String>,
}

impl CsrfField for InboxForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// SEC-034, SEC-042, D-3676: `GET` and `POST` [`INBOX_CHECK_ROUTE`] and [`CAPABILITY_ROUTE`] over
/// `pool`, every answer `no-store` and every cross-site `POST` refused with its security event.
fn inbox_routes(pool: PgPool) -> Router {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let security = WebSecurity::new(pool.clone(), clock);
    let state = Inbox {
        pool,
        security: security.clone(),
    };
    Router::new()
        .route(INBOX_CHECK_ROUTE, get(inbox_page).post(inbox_post))
        .route(CAPABILITY_ROUTE, get(capability_get).post(capability_post))
        .route_layer(from_fn(note_request_site))
        .with_state(state)
        .layer(from_fn_with_state(security, refuse_cross_site))
        .layer(from_fn(no_store_layer))
}

/// BIZ-042, SEC-004, D-3676: `GET` [`INBOX_CHECK_ROUTE`], the signed-in person's own inbox check
/// with the steps for the mail app `?app=` names; it changes nothing. No business person gets
/// [`signed_out`].
async fn inbox_page(
    State(inbox): State<Inbox>,
    jar: CookieJar,
    Query(query): Query<AppQuery>,
) -> Response {
    let by = match acting(&inbox.pool, &jar).await {
        Ok(by) => by,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = inbox.pool.acquire().await else {
        return failure("connection");
    };
    let Ok(check) = inbox_facts(&mut db, by).await else {
        return failure("inbox check");
    };
    let app = MailApp::from_code(query.app.as_deref().unwrap_or_default());
    let csrf = csrf_token(&jar).unwrap_or_default();
    shown(email_check_page(check, app, &csrf).ok())
}

/// BIZ-042, SEC-042, D-462, D-3676: `POST` [`INBOX_CHECK_ROUTE`] after the CSRF check: sends the
/// sample card (`step=send_sample`) or stores the person's answer, in one transaction, then
/// shows the page again (303); anything else is a 422 that changes nothing. There is no sample
/// pick step here (D-462).
async fn inbox_post(
    State(inbox): State<Inbox>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<InboxForm>,
) -> Response {
    let by = match acting(&inbox.pool, &jar).await {
        Ok(by) => by,
        Err(answer) => return *answer,
    };
    let answer = form.answer.as_deref().map(InboxAnswer::from_code);
    let (now, app) = (
        Timestamp::now(),
        MailApp::from_code(form.app.as_deref().unwrap_or_default()),
    );
    let Ok(mut tx) = inbox.pool.begin().await else {
        return failure("connection");
    };
    let done = match (form.step.as_deref(), answer) {
        (Some("send_sample"), None) => send_sample_card(&mut tx, by, now).await,
        (None, Some(Some(answer))) => record_inbox_answer(&mut tx, by, answer, now).await,
        _ => return (StatusCode::UNPROCESSABLE_ENTITY, no_store()).into_response(),
    };
    if done.is_err() || tx.commit().await.is_err() {
        return failure("inbox check");
    }
    let back = format!("{INBOX_CHECK_ROUTE}?app={}", app.code());
    match HeaderValue::from_str(&back) {
        Ok(to) => (StatusCode::SEE_OTHER, no_store(), [(LOCATION, to)]).into_response(),
        Err(_) => failure("inbox location"),
    }
}

/// The catalog file, compiled in and parsed once (LIC-001); `None` if it breaks a rule.
static CATALOG: LazyLock<Option<Catalog>> =
    LazyLock::new(|| parse_catalog(include_str!("../../../docs/catalog/categories.yaml")).ok());

/// D-3851: the `step` the check screen's form posts to save; every other value names a screen.
const SAVE_STEP: &str = "save";

/// The capability step's `?step=`: a screen's slug, or [`SAVE_STEP`] (BIZ-049).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StepQuery {
    step: Option<String>,
}

/// The capability step's posted `(name, value)` pairs; `job_type` and `town` repeat (BIZ-049).
/// A name outside `csrf` and the eight `CapabilityValues::from_pairs` reads, or another name
/// given twice, is axum's own 4xx (SEC-010).
#[derive(serde::Deserialize)]
#[serde(try_from = "Vec<(String, String)>")]
struct CapabilityForm(Vec<(String, String)>);

/// SEC-010: `csrf` and the names `CapabilityValues::from_pairs` reads.
const CAPABILITY_NAMES: [&str; 9] = [
    "csrf",
    "job_type",
    "town",
    "largest",
    "largest_amount",
    "recurring",
    "after_hours",
    "base_zip",
    "radius",
];

impl TryFrom<Vec<(String, String)>> for CapabilityForm {
    type Error = &'static str;

    /// SEC-010: the pairs, when every name is a capability name and only `job_type` and `town`
    /// repeat.
    fn try_from(pairs: Vec<(String, String)>) -> Result<Self, Self::Error> {
        if strict_names(&pairs, &CAPABILITY_NAMES) {
            Ok(Self(pairs))
        } else {
            Err("an unknown or repeated capability field")
        }
    }
}

/// The names that may repeat in a sign-up post: the start form's ticks and the capability
/// answers the service-area form carries (SEC-010).
const MULTI_VALUE: [&str; 4] = ["category", "pest_category", "job_type", "town"];

/// SEC-010: the names the start form (`business_signup.html`, `es_business_signup.html`) posts to
/// [`SIGNUP_FORM_ROUTE`].
const START_NAMES: &[&str] = &[
    "csrf",
    "lang",
    "consent_channels",
    "consent_seal",
    "business_name",
    "trade_name",
    "roc_number",
    "btr_number",
    "city_license_number",
    "google_link",
    "yelp_link",
    "email",
    "notice_channel",
    "text_phone",
    "category",
    "pest_license",
    "pest_number",
    "pest_category",
    "consent",
];

/// SEC-010: [`CODE_SEND_ROUTE`]'s button posts `csrf` and `lang`; `code` is posted by
/// `tests/business_signup_route.rs:783` and `roc_number` by `tests/business_signup_route.rs:850`.
const CODE_SEND_NAMES: &[&str] = &["csrf", "lang", "code", "roc_number"];

/// SEC-010: [`NUMBER_OLD_ROUTE`]'s and [`LETTER_ROUTE`]'s buttons post `csrf` and `lang`; `code`
/// is posted by `tests/business_signup_route.rs:783`.
const BUTTON_CODE_NAMES: &[&str] = &["csrf", "lang", "code"];

/// SEC-010: the code form on [`IDENTITY_CHECK_ROUTE`] posts `csrf`, `lang` and `code`.
const IDENTITY_CHECK_NAMES: &[&str] = &["csrf", "lang", "code"];

/// SEC-010: the service-area form posts `csrf`, `lang`, `base_zip`, `radius` and the carried
/// capability answers (`CapabilityValues::carried`); `code` is posted by
/// `tests/business_signup_route.rs:1040`.
const SERVICE_AREA_NAMES: &[&str] = &[
    "csrf",
    "lang",
    "base_zip",
    "radius",
    "job_type",
    "town",
    "largest",
    "largest_amount",
    "recurring",
    "after_hours",
    "code",
];

/// SEC-010: the code form on [`EMAIL_CHECK_ROUTE`] posts `csrf`, `lang` and `code`; `base_zip` and
/// `radius` are posted by `tests/business_signup_route.rs:1040`.
const EMAIL_CHECK_NAMES: &[&str] = &["csrf", "lang", "code", "base_zip", "radius"];

/// SEC-010: [`EMAIL_RESEND_ROUTE`]'s button posts `csrf` and `lang`; `base_zip`, `radius` and
/// `code` are posted by `tests/business_signup_route.rs:1040`.
const EMAIL_RESEND_NAMES: &[&str] = &["csrf", "lang", "base_zip", "radius", "code"];

/// SEC-010: whether every name in `fields` is in `names` and no name outside [`MULTI_VALUE`]
/// repeats.
fn strict_names(fields: &[(String, String)], names: &[&str]) -> bool {
    fields.iter().enumerate().all(|(i, (name, _))| {
        let multi = MULTI_VALUE.contains(&name.as_str());
        let once = multi || !fields[..i].iter().any(|(n, _)| n == name);
        once && names.contains(&name.as_str())
    })
}

impl Ask {
    /// The step's route and the names it takes (SEC-010, SEC-048).
    const fn post(self) -> (&'static str, &'static [&'static str]) {
        let names = match self {
            Self::Send => CODE_SEND_NAMES,
            Self::Old | Self::Letter => BUTTON_CODE_NAMES,
            Self::Check => IDENTITY_CHECK_NAMES,
        };
        (self.path(), names)
    }
}

impl Later {
    /// The step's route and the names it takes (SEC-010, SEC-048).
    const fn post(self) -> (&'static str, &'static [&'static str]) {
        let names = match self {
            Self::Area => SERVICE_AREA_NAMES,
            Self::Check => EMAIL_CHECK_NAMES,
            Self::Resend => EMAIL_RESEND_NAMES,
        };
        (self.path(), names)
    }
}

impl CsrfField for CapabilityForm {
    fn csrf(&self) -> &str {
        let token = self.0.iter().find(|(name, _)| name == "csrf");
        token.map_or("", |(_, value)| value.as_str())
    }
}

/// BIZ-001, FEE-036, R11 (Hermes L-3317): one warning, naming no value, when the committed
/// sign-up's Stripe customer was not made; the Confirm press makes it.
fn warn_no_customer(sent: Result<SignedUp, SignupRefusal>) -> Result<SignedUp, SignupRefusal> {
    if sent.as_ref().is_ok_and(|up| !up.customer_ready) {
        tracing::warn!("sign-up stored without its Stripe customer; Confirm retries it");
    }
    sent
}

/// What the capability step offers one business: the checklist, the city names it was read with
/// and the towns as (code, name).
struct Checklist {
    offer: Vec<TradeOffer>,
    city: Option<CityRecord>,
    towns: Vec<(String, String)>,
}

/// BIZ-049, BIZ-004, BIZ-010, LIC-043, D-2701: T368's checklist for `business` (`offer_for` over
/// its holder, with its own stored names for the city list, and the stored category switch) and
/// the market's towns; `None` when a read fails. No name is logged or stored.
async fn checklist(db: &mut PgConnection, business: Uuid) -> Option<Checklist> {
    let names = business_names(db, business).await.ok()?;
    let city = names.map(|n| CityRecord {
        business_name: n.business_name,
        trade_name: n.trade_name,
        owner_name: None,
        license_number: n.city_license_number,
    });
    let known = Known {
        roc_license: None,
        city_names: city.as_ref(),
    };
    let (map, catalog) = (ClassMap::shipped().ok()?, CATALOG.as_ref()?);
    let offer = offer_for(db, business, known, (map, catalog)).await.ok()?;
    let towns = service_area_towns().ok()?;
    let towns = towns.into_iter().map(|t| (t.code, t.name)).collect();
    Some(Checklist { offer, city, towns })
}

/// The screen a `?step=` names; none or an unknown one is the one-page form (BIZ-049).
fn step_of(slug: Option<&str>) -> CapabilityStep {
    slug.and_then(CapabilityStep::from_slug)
        .unwrap_or(CapabilityStep::All)
}

/// BIZ-049, BIZ-030, D-3851: `capability_page` for `step`; a check screen with every answer has
/// its form pointed at [`SAVE_STEP`], so only its "Save and continue" saves.
fn capability_shown(
    list: &Checklist,
    (step, values, problems): (CapabilityStep, &CapabilityValues, &[CapabilityProblem]),
    csrf: &str,
) -> Response {
    let page = CapabilityPage {
        step,
        offer: &list.offer,
        towns: &list.towns,
        values,
        problems,
        csrf,
    };
    let read_back = step == CapabilityStep::Check && values.answers(&list.towns).is_ok();
    let check = format!("?step={}\"", CapabilityStep::Check.slug());
    let html = match capability_page(&page) {
        Ok(html) if read_back => html
            .contains(&check)
            .then(|| html.replacen(&check, &format!("?step={SAVE_STEP}\""), 1)),
        Ok(html) => Some(html),
        Err(_) => None,
    };
    shown(html)
}

/// BIZ-049, A11Y-018, D-7682: the one-page form after a save that covered too much: a 422 saying
/// nothing was saved, or still the error it is when the page could not be drawn.
fn not_covered(list: &Checklist, values: &CapabilityValues, csrf: &str) -> Response {
    let problems = [CapabilityProblem::NotCovered];
    let mut page = capability_shown(list, (CapabilityStep::All, values, &problems), csrf);
    if page.status().is_success() {
        *page.status_mut() = StatusCode::UNPROCESSABLE_ENTITY;
    }
    page
}

/// BIZ-049, BIZ-004, SEC-004, D-3676: `GET` [`CAPABILITY_ROUTE`], the owner's checklist with every
/// job type the license covers ticked; it changes nothing.
async fn capability_get(
    State(inbox): State<Inbox>,
    Extension(site): Extension<RequestSite>,
    jar: CookieJar,
    Query(query): Query<StepQuery>,
) -> Response {
    let business = match owner(&inbox.pool, &jar, site).await {
        Ok(business) => business,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = inbox.pool.acquire().await else {
        return failure("connection");
    };
    let Some(list) = checklist(&mut db, business).await else {
        return failure("capability checklist");
    };
    let values = CapabilityValues::fresh(&list.offer);
    let step = step_of(query.step.as_deref());
    let csrf = csrf_token(&jar).unwrap_or_default();
    capability_shown(&list, (step, &values, &[]), &csrf)
}

/// BIZ-049, BIZ-004, BIZ-007, SEC-042, D-3676, D-3851: `POST` [`CAPABILITY_ROUTE`] after the CSRF
/// check. A `?step=` naming a screen shows it with the posted answers; [`SAVE_STEP`] saves them
/// through `save_capability` (an after-hours "yes" held back while nobody covers, T369) and
/// answers 303 to [`INBOX_CHECK_ROUTE`]. Missing answers show the one-page form again; so does a
/// tick outside the offer, as a 422 that says nothing was saved (`NotCovered`, D-7682).
async fn capability_post(
    State(inbox): State<Inbox>,
    Extension(site): Extension<RequestSite>,
    jar: CookieJar,
    Query(query): Query<StepQuery>,
    CsrfForm(form): CsrfForm<CapabilityForm>,
) -> Response {
    let business = match owner(&inbox.pool, &jar, site).await {
        Ok(business) => business,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = inbox.pool.acquire().await else {
        return failure("connection");
    };
    let Some(list) = checklist(&mut db, business).await else {
        return failure("capability checklist");
    };
    let values = CapabilityValues::from_pairs(&form.0);
    let csrf = csrf_token(&jar).unwrap_or_default();
    if query.step.as_deref() != Some(SAVE_STEP) {
        let step = step_of(query.step.as_deref());
        return capability_shown(&list, (step, &values, &[]), &csrf);
    }
    let answers = match values.answers(&list.towns) {
        Ok(answers) => answers,
        Err(found) => {
            return capability_shown(&list, (CapabilityStep::All, &values, &found), &csrf);
        }
    };
    let by = (Actor::Business(business), Timestamp::now());
    let known = Known {
        roc_license: None,
        city_names: list.city.as_ref(),
    };
    match save_capability(&mut db, business, known, &answers, by).await {
        Ok(_) => see_other(INBOX_CHECK_ROUTE),
        // L-2716: the offer changed since `list` was read, so draw the form from what holds now.
        Err(BusinessesError::NotCovered) => match checklist(&mut db, business).await {
            Some(list) => not_covered(&list, &values, &csrf),
            None => failure("capability checklist"),
        },
        Err(_) => failure("capability save"),
    }
}

/// SEC-004, SEC-019, SEC-048, D-3676: the signed-in owner's business, else the answer to send: no
/// business person gets [`signed_out`]; another member gets the one 404 with an `authz_denied`
/// event naming only the member's record ID, under the per-client cap; a client that hangs up can't
/// lose it.
async fn owner(pool: &PgPool, jar: &CookieJar, site: RequestSite) -> Result<Uuid, Box<Response>> {
    let Ok(mut db) = pool.acquire().await else {
        return Err(Box::new(failure("connection")));
    };
    let now = Timestamp::now();
    match business_principal(&mut db, jar, now).await {
        Ok(Some(who)) if who.is_owner() => Ok(who.business()),
        Ok(Some(who)) => {
            drop(db);
            let refusal = Refusal {
                kind: SecurityEventKind::AuthzDenied,
                route: CAPABILITY_ROUTE.to_owned(),
                request_id: site.request_id,
                client: site.client,
                actor_ref: Some(who.member()),
            };
            record_refusal(pool, refusal, now).await;
            Err(Box::new(
                (StatusCode::NOT_FOUND, no_store()).into_response(),
            ))
        }
        Ok(None) => Err(Box::new(signed_out())),
        Err(_) => Err(Box::new(failure("business principal"))),
    }
}

/// A 303 to `to`, `no-store`.
fn see_other(to: &'static str) -> Response {
    let to = HeaderValue::from_static(to);
    (StatusCode::SEE_OTHER, no_store(), [(LOCATION, to)]).into_response()
}

/// SEC-004, SEC-006, SEC-024: the signed-in business person as `Acting`, else the answer to send.
async fn acting(pool: &PgPool, jar: &CookieJar) -> Result<Acting, Box<Response>> {
    let Ok(mut db) = pool.acquire().await else {
        return Err(Box::new(failure("connection")));
    };
    match business_principal(&mut db, jar, Timestamp::now()).await {
        Ok(Some(who)) => Ok(Acting {
            business: who.business(),
            member: who.member(),
        }),
        Ok(None) => Err(Box::new(signed_out())),
        Err(_) => Err(Box::new(failure("business principal"))),
    }
}

/// SEC-004: the Business door's refusal for no business person: 401, a sign-in link, no detail.
fn signed_out() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Sign in</title></head><body><main>\
         <h1>Sign in to your business account</h1><p><a href=\"{SIGNIN_ROUTE}\">Sign in</a> to \
         see this page.</p></main></body></html>"
    );
    (StatusCode::UNAUTHORIZED, no_store(), Html(page)).into_response()
}

/// SEC-034: every sign-up answer is `Cache-Control: no-store`.
fn no_store() -> [(axum::http::HeaderName, HeaderValue); 1] {
    [(CACHE_CONTROL, HeaderValue::from_static("no-store"))]
}

fn failure(what: &'static str) -> Response {
    tracing::warn!(what, "business sign-up step failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// WEB-019, D-3144, D-3881, D-4561: what every sign-up page is served for: the session's CSRF
/// token (SEC-042) and the page language, Spanish only when the request carries `lang=es` (the
/// query of `GET` [`SIGNUP_ROUTE`], the hidden `lang` field each Spanish form posts); `Form::page`
/// sets `Parts.language` from it. No new route. `texting_on` is the business-texting switch
/// `Form::switched` read for this request (TXT-035, BIZ-036), off until then.
#[derive(Debug, Clone, Copy)]
struct Asked<'a> {
    csrf: &'a str,
    language: PageLanguage,
    texting_on: bool,
}

impl<'a> Asked<'a> {
    /// WEB-019: the `GET`'s token `csrf`, Spanish when its `query` holds `lang=es`.
    fn from_query(csrf: &'a str, query: Option<&str>) -> Self {
        let es = query.is_some_and(|q| q.split('&').any(|p| p == "lang=es"));
        Self::new(csrf, es)
    }

    /// WEB-019: the token `csrf`, Spanish when `es`, else English.
    const fn new(csrf: &'a str, es: bool) -> Self {
        let language = if es {
            PageLanguage::Es
        } else {
            PageLanguage::En
        };
        Self {
            csrf,
            language,
            texting_on: false,
        }
    }
}

impl<'a> Posted<'a> {
    /// WEB-019, SEC-042: the posted CSRF token and the language its hidden `lang` field asks for.
    fn asked(&self) -> Asked<'a> {
        let es = self.0.iter().any(|(n, v)| n == "lang" && v == "es");
        Asked::new(self.get("csrf"), es)
    }
}

/// SEC-014, SEC-015, SEC-025, BIZ-040: one sign-up email code send for `business` from `ip`,
/// admitted first under `CODE_SENDS_PER_IP` then [`SIGNUP_EMAIL_CODES_PER_BUSINESS`], counted on
/// the route's own connection `db` so the count never waits on a second (D-2206, L-0049; a
/// refusal or counter error opens and sends nothing, so the earlier code still works); then
/// `signup_check_to_mail` opens the check and `mail` sends the code to the mailbox it was opened
/// for alone (L-3464), `db` back in `pool` while the provider is called (L-3442).
/// The code is never logged or kept.
///
/// # Errors
///
/// A failed check, mailbox read or send, as a fixed sentence (the route shows its failure page).
pub async fn send_signup_code(
    (secret, mail): (&SecretString, &SignupMail),
    (pool, mut db): (&PgPool, PoolConnection<Postgres>),
    business: Uuid,
    (ip, now): (IpAddr, Timestamp),
) -> io::Result<()> {
    let failed = |_| io::Error::other("the sign-up email code send failed");
    let checks = [
        (CODE_SENDS_PER_IP, Key::Ip(ip)),
        (SIGNUP_EMAIL_CODES_PER_BUSINESS, Key::Record(business)),
    ];
    if !matches!(
        admit_with(&mut db, &checks, now).await,
        Ok(Admission::Admitted)
    ) {
        tracing::info!("sign-up email code send refused");
        return Ok(());
    }
    let opened = signup_check_to_mail(&mut db, secret, business, now).await;
    let Some((mailbox, code)) = opened.map_err(|_| failed(()))? else {
        return Ok(());
    };
    let code = SecretString::from(code);
    let sent = mail.0.code((pool, db), (mailbox, &code), now).await;
    sent.map_err(failed)
}

impl Form {
    /// BIZ-058, BIZ-040: only the first insert starts a send, after commit. A competing
    /// submission gets the same email screen unless the sign-up already moved on.
    async fn save_area(
        &self,
        mut db: PoolConnection<Postgres>,
        (business, area): (Uuid, &ServiceArea),
        (ip, now): (IpAddr, Timestamp),
        csrf: Asked<'_>,
    ) -> Result<Response, BusinessesError> {
        match save_signup_area(&mut db, business, area, now).await {
            Ok(true) => Ok(self.email_code(db, business, (ip, now), csrf).await),
            Ok(false) => Ok(shown(self.page(Screen::EmailCode(None), csrf))),
            Err(BusinessesError::MovedOn) => Ok(not_now("order")),
            Err(error) => Err(error),
        }
    }
}

impl Form {
    /// BIZ-021, BIZ-031: the waitlist finishes here, before licenses and identity codes.
    async fn waitlist(&self, business: Uuid, csrf: Asked<'_>) -> Response {
        let Ok(mut db) = self.pool.acquire().await else {
            return failure("database");
        };
        let Some(facts) = done(&mut db, business, true).await else {
            return failure("waitlist facts");
        };
        shown(self.page(Screen::Done(&facts), csrf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laftly_portals::api::save_checked_links;

    fn pairs(names: &[&str]) -> Vec<(String, String)> {
        names
            .iter()
            .map(|n| ((*n).to_owned(), "1".to_owned()))
            .collect()
    }

    #[test]
    fn sec_010_same_site_names_refuse_an_unknown_name() {
        let known = pairs(&["csrf", "lang", "code"]);
        assert!(strict_names(&known, IDENTITY_CHECK_NAMES));
        let planted = pairs(&["csrf", "code", "made_up"]);
        assert!(!strict_names(&planted, IDENTITY_CHECK_NAMES));
        let elsewhere = pairs(&["csrf", "business_name"]);
        assert!(!strict_names(&elsewhere, SERVICE_AREA_NAMES));
    }

    #[test]
    fn sec_010_same_site_names_refuse_a_repeated_single_value_name() {
        let ticks = pairs(&[
            "csrf",
            "category",
            "category",
            "pest_category",
            "pest_category",
        ]);
        assert!(strict_names(&ticks, START_NAMES));
        let planted = pairs(&["csrf", "email", "email"]);
        assert!(!strict_names(&planted, START_NAMES));
        let twice = pairs(&["csrf", "csrf", "code"]);
        assert!(!strict_names(&twice, IDENTITY_CHECK_NAMES));
    }

    /// Opens every link, so a test holds a well-shaped saved pair with no network.
    struct Opens;

    impl LinkOpener for Opens {
        async fn opens(&self, _: ReviewSite, _: &str) -> bool {
            true
        }
    }

    const GOOGLE: &str = "https://g.page/example-fixture-open";

    /// The fixture's exact link for `site`, built from the brand file as the fixture is.
    fn fixture(site: ReviewSite) -> String {
        let at = if site == ReviewSite::Google {
            "https://g.page/"
        } else {
            "https://www.yelp.com/biz/"
        };
        format!(
            "{at}{}-fixture-open",
            brand().short_name().to_ascii_lowercase()
        )
    }

    /// TD-BIZ-32, SEC-041, D-6165: the fixture only with the feature compiled and dev or CI.
    #[test]
    fn td_biz_32_fixture_opener_only_when_compiled_in_dev_or_ci() {
        for env in [
            Environment::Dev,
            Environment::Ci,
            Environment::Test,
            Environment::Live,
        ] {
            assert_eq!(SignupOpener::chosen(false, env), SignupOpener::Guarded);
        }
        assert_eq!(
            SignupOpener::chosen(true, Environment::Dev),
            SignupOpener::Fixture
        );
        assert_eq!(
            SignupOpener::chosen(true, Environment::Ci),
            SignupOpener::Fixture
        );
        assert_eq!(
            SignupOpener::chosen(true, Environment::Test),
            SignupOpener::Guarded
        );
        assert_eq!(
            SignupOpener::chosen(true, Environment::Live),
            SignupOpener::Guarded
        );
        let built = SignupOpener::chosen(TEST_CONTROL_COMPILED, Environment::Dev);
        assert_eq!(built == SignupOpener::Fixture, TEST_CONTROL_COMPILED);
    }

    /// TD-BIZ-32, D-6165: the fixture opens only its exact pair, each on its own site.
    #[test]
    fn td_biz_32_fixture_opens_only_the_exact_pair() {
        let (google, yelp) = (fixture(ReviewSite::Google), fixture(ReviewSite::Yelp));
        assert!(fixture_opens(ReviewSite::Google, &google));
        assert!(fixture_opens(ReviewSite::Yelp, &yelp));
        assert!(!fixture_opens(ReviewSite::Google, &yelp));
        assert!(!fixture_opens(ReviewSite::Yelp, &google));
        assert!(!fixture_opens(
            ReviewSite::Google,
            &format!("{google}-extra")
        ));
        assert!(!fixture_opens(
            ReviewSite::Yelp,
            &yelp.replace("-open", "-closed")
        ));
        assert!(!fixture_opens(ReviewSite::Google, GOOGLE));
    }

    /// TD-BIZ-32, SEC-041: a wrong-site link is refused on its field before any fetch, under
    /// either opener, and the fixture opens nothing in a build without the feature.
    #[tokio::test]
    async fn td_biz_32_wrong_site_refused_before_any_fetch() {
        let yelp = fixture(ReviewSite::Yelp);
        for opener in [SignupOpener::Guarded, SignupOpener::Fixture] {
            let refused = check_links(&opener, Some(yelp.as_str()), None).await;
            assert_eq!(refused, Err(LinkRefusal::WrongSite(ReviewSite::Google)));
            let refused = check_links(&opener, None, Some(GOOGLE)).await;
            assert_eq!(refused, Err(LinkRefusal::WrongSite(ReviewSite::Yelp)));
        }
        let google = fixture(ReviewSite::Google);
        let opened = SignupOpener::Fixture
            .opens(ReviewSite::Google, &google)
            .await;
        assert_eq!(opened, TEST_CONTROL_COMPILED);
    }

    /// BIZ-052, A11Y-030, D-6167: each refusal names its own field; English keeps the link
    /// check's reason, Spanish shows its own.
    #[test]
    fn td_biz_32_link_problem_names_the_field_in_each_language() {
        let closed = LinkRefusal::DoesNotOpen(ReviewSite::Yelp);
        assert_eq!(
            link_problem(closed, PageLanguage::En),
            ("yelp_link", closed.reason())
        );
        assert_eq!(
            link_problem(closed, PageLanguage::Es),
            ("yelp_link", ES_LINK_CLOSED)
        );
        let google = LinkRefusal::WrongSite(ReviewSite::Google);
        assert_eq!(
            link_problem(google, PageLanguage::Es),
            ("google_link", ES_GOOGLE_WRONG)
        );
        let yelp = LinkRefusal::WrongSite(ReviewSite::Yelp);
        assert_eq!(
            link_problem(yelp, PageLanguage::Es),
            ("yelp_link", ES_YELP_WRONG)
        );
        let shut = LinkRefusal::DoesNotOpen(ReviewSite::Google);
        assert_eq!(link_problem(shut, PageLanguage::En).0, "google_link");
    }

    /// TD-BIZ-32, D-6167: a save error is reported, never ignored (the sign-up then answers the
    /// bare failure with no cookie); both blank saves nothing and passes.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_biz_32_a_link_save_error_is_never_ignored(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let unknown = Uuid::from_u128(0x916);
        let links = check_links(&Opens, Some(GOOGLE), None)
            .await
            .expect("links");
        assert!(save_checked_links(&mut db, unknown, &links).await.is_err());
        let blank = check_links(&Opens, None, None).await.expect("blank");
        assert!(save_checked_links(&mut db, unknown, &blank).await.is_ok());
    }

    #[test]
    fn sec_010_capability_form_refuses_an_unknown_and_a_repeated_name() {
        let good = pairs(&["csrf", "job_type", "job_type", "town", "town", "largest"]);
        assert!(CapabilityForm::try_from(good).is_ok());
        let unknown = pairs(&["csrf", "job_type", "made_up"]);
        assert!(CapabilityForm::try_from(unknown).is_err());
        let repeated = pairs(&["csrf", "largest", "largest"]);
        assert!(CapabilityForm::try_from(repeated).is_err());
    }
}
