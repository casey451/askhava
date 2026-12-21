//! The composition root both binaries share (`docs/architecture.md` section 2; SEC-029, D-481).
//!
//! `server` (the `web` process) and `worker` call only what is here: the TLS
//! provider every outside connection uses, the settings and logging start-up,
//! the router, and the shutdown signal. Later tasks add each module's routes to [`build_router`] and its task
//! handlers to a `register_handlers()` beside it; nothing else in the app
//! knows about HTTP status codes or process signals.

use std::io;
use std::sync::{Arc, OnceLock};

use askhava_adapters::api::{
    LicenseLists, LocalStorage, StorageAdapter, TwilioConfig, TwilioMessageReader, TwilioSms,
    TwilioVerify, twilio_clients,
};
use askhava_core::api::{
    Brand, ClientIpPolicy, Clock, Environment, IdSecret, LogGuard, OwnerFlagLimits, Registry,
    Settings, SystemClock, init_logging, install_brand, request_span,
};
use askhava_intake::api::JobTextKeys;
use askhava_intake::api::rules::Settings as IntakeSettings;
use askhava_payments::api::{Minter, stripe_webhook_routes};
use askhava_portals::api::{
    Answer, ApprovalSecret, ConfirmRoute, ConfirmSettings, PickCodeKeys, SecretAnswer,
    confirm_routes_for_env, feedback_routes, pick_flow_routes, quote_page_routes_with,
    security_headers,
};
use askhava_privacy::api::{SessionMint, Vault};
use askhava_recovery::api::{RESTORE_FAILED_ACTION, RESTORE_PASSED_ACTION};
use axum::body::Body;
use axum::{Extension, Router};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tokio::signal::unix::{SignalKind, signal};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

pub mod account_directory;
pub mod action_links;
pub mod address_changes;
pub mod ai_client;
pub mod business_contacts;
pub mod business_guarded_changes;
pub mod business_leave_routes;
pub mod business_portal;
pub mod business_settings_routes;
pub mod business_signin;
pub mod business_signup;
pub mod business_step_up;
pub mod business_text_phone;
pub mod call_status;
pub mod cant_take_route;
pub mod catalog_start;
pub mod chat_codes;
pub mod checkin;
pub mod digest_email;
pub mod email_due;
pub mod email_provider;
mod env_pairs;
pub mod health_watch;
pub mod healthz;
pub mod help_forms;
pub mod homeowner_portal;
pub mod inbound_retry;
pub mod inbound_text;
pub mod inbound_voice;
pub mod job_answers;
pub mod job_page_route;
pub mod liveness;
pub mod no_handler_alert;
pub mod offdb_stream;
pub mod owner_ai_routes;
pub mod owner_portal;
pub mod owner_reports;
pub mod owner_signin;
pub mod owner_tools;
pub mod payment_jobs;
pub mod phone_approval;
pub mod picture_media;
pub mod release_hold;
pub mod release_sink;
pub mod request_timeout;
pub mod rotate_keys;
pub mod static_files;
pub mod text_consent;
pub mod vendor_alerts;
pub mod voice_status;
pub mod watch_checks;
pub mod webhook_refusals;

pub use env_pairs::env_pairs;
use request_timeout::RequestTimeout;
use static_files::StaticRoot;

/// Installs rustls' aws-lc-rs provider as the process default, so sqlx and
/// reqwest share one TLS provider (D-481, D-488). Call it first in `main`.
///
/// # Errors
///
/// Fails if a provider is already installed in this process, which means
/// something ran before `main` set it up.
pub fn install_crypto_provider() -> io::Result<()> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| io::Error::other("a rustls crypto provider is already installed"))
}

/// Checks and installs the compiled-in brand file before anything renders (WORD-001, D-1932),
/// then reads the settings from [`env_pairs`] and starts the JSON log
/// and Sentry, so a bad configuration stops the process before it serves or
/// claims anything (SEC-002, SEC-036, PRIV-016, PRIV-017). Hold the guard
/// for the life of `main`. Unrelated non-Unicode environment entries are ignored.
///
/// # Errors
///
/// A bad brand field (the error names the field), or any settings or logging error; its message
/// names a key, never a value.
pub fn start_up() -> io::Result<(Settings, LogGuard)> {
    let brand = Brand::embedded().map_err(io::Error::other)?;
    install_brand(brand).map_err(io::Error::other)?;
    let pairs = env_pairs()?;
    let settings = Settings::from_pairs(pairs.clone()).map_err(io::Error::other)?;
    askhava_businesses::api::SignupSettings::from_pairs(pairs).map_err(io::Error::other)?;
    let guard = init_logging(&settings).map_err(io::Error::other)?;
    Ok((settings, guard))
}

/// `build_router`'s optional parts: Twilio's text and voice webhooks, the page pick's keys and the
/// Stripe webhook.
pub type Hooks = (
    Option<Arc<inbound_text::Webhooks>>,
    Option<Arc<inbound_voice::VoiceHooks>>,
    Option<PickCodeKeys<TwilioVerify>>,
    Option<release_sink::StripeHooks>,
);

/// `build_router`'s third argument: the optional [`Hooks`], the whole-request time limit
/// (D-1870) and the built files' folder (D-2633). `main` passes `(hooks,
/// RequestTimeout::from_settings(&settings), StaticRoot::from_settings(&settings))`; bare
/// [`Hooks`] take [`RequestTimeout::DEFAULT`], and both shorter forms the image's folder.
pub struct RouterParts {
    hooks: Hooks,
    limit: RequestTimeout,
    statics: StaticRoot,
    business: BusinessParts,
    site: SiteParts,
    main_number: Extension<inbound_voice::MainNumber>,
}

/// The site pages' parts: the home page's settings (T102), the environment the AI switch is read
/// in (T221, T201, T489), the web chat's code-step keys (T489) and the pages' clock (D-5836).
struct SiteParts {
    pages: askhava_site::api::SitePages,
    environment: Environment,
    chat: Option<chat_codes::ChatParts>,
    link_codes: Option<action_links::LinkCodes>,
    quote_keys: Option<(Vault, IdSecret)>,
    /// The pick flow's, quote page's, feedback's, check-in's and action links' clock: the system
    /// clock unless [`build_router_with_clock`] sets it (D-5836).
    clock: Arc<dyn Clock>,
}

impl Default for SiteParts {
    fn default() -> Self {
        Self {
            pages: askhava_site::api::SitePages::default(),
            environment: Environment::Dev,
            chat: None,
            link_codes: None,
            quote_keys: None,
            clock: Arc::new(SystemClock),
        }
    }
}

/// The business pages' parts: the served sign-in (T280), sign-up (T302), the portal's vault
/// (T300) and the Confirm route's settings (T261); each absent part serves less (sign-in,
/// sign-up), reads the webhooks' vault (portal) or charges nothing (Confirm).
#[derive(Default)]
struct BusinessParts {
    signin: Option<business_signin::ServedSignIn>,
    signup: Option<business_signup::ServedSignUp>,
    step_up: Option<askhava_portals::api::StepUpCodes>,
    address: Option<address_changes::AddressParts>,
    vault: Option<Arc<Vault>>,
    confirm: Option<ConfirmSettings>,
    confirm_codes: Option<askhava_portals::api::PressCodes>,
    homeowner: Option<homeowner_portal::HomeownerVerify>,
    photos: Option<homeowner_portal::PhotoParts>,
    data_link_postal: Option<askhava_messaging::api::PostalAddress>,
    business_number: Option<askhava_messaging::api::SendingNumber>,
    help_mail: Option<help_forms::HelpMail>,
    report: owner_tools::SecretReport,
    reports: owner_reports::ReportSettings,
    owner_flags: OwnerFlagLimits,
    card_detach: business_leave_routes::ServedDetach,
    /// BIZ-027: checked `ASKHAVA_BIZ_REVIEW_TARGET_DAYS`, else the default of 4.
    review_target_days: Option<u32>,
}

impl RouterParts {
    /// Adds the served business sign-in pages (T280, D-3055); without it none are served.
    #[must_use]
    pub fn with_sign_in(mut self, signin: business_signin::ServedSignIn) -> Self {
        self.business.signin = Some(signin);
        self
    }

    /// Adds the served business sign-up (T302, D-3676); without it none is served.
    #[must_use]
    pub fn with_sign_up(mut self, signup: business_signup::ServedSignUp) -> Self {
        self.business.signup = Some(signup);
        self
    }

    /// Adds the leave button's Stripe card detach (T734, D-5670;
    /// `business_leave_routes::card_detach`); without it the leave is served and every detach is
    /// counted as failed.
    #[must_use]
    pub fn with_card_detach(mut self, detach: business_leave_routes::ServedDetach) -> Self {
        self.business.card_detach = detach;
        self
    }

    /// Adds the step-up page's Verify part (T364, D-3744; `business_step_up::step_up_codes`);
    /// without it the step-up routes are still served and a send sends nothing.
    #[must_use]
    pub fn with_step_up(mut self, codes: Option<askhava_portals::api::StepUpCodes>) -> Self {
        self.business.step_up = codes;
        self
    }

    /// Adds the notice and backup address changes' vault, ID secret and code mailer (T542;
    /// `address_changes::address_parts`); without it the page is served and a change answers 500.
    #[must_use]
    pub fn with_address_changes(mut self, parts: Option<address_changes::AddressParts>) -> Self {
        self.business.address = parts;
        self
    }

    /// Adds the homeowner sign-in's Verify part (T307, D-3877; `homeowner_portal::homeowner_verify`);
    /// without it the homeowner portal is still served, a code send sends nothing and a code check
    /// calls nothing.
    #[must_use]
    pub fn with_homeowner_verify(
        mut self,
        verify: Option<homeowner_portal::HomeownerVerify>,
    ) -> Self {
        self.business.homeowner = verify;
        self
    }

    /// Adds the homeowner photo routes' keys (T674; `homeowner_portal::photo_parts`); without
    /// them an upload fails and every `/photos/{token}` is the 404.
    #[must_use]
    pub fn with_photos(mut self, photos: Option<homeowner_portal::PhotoParts>) -> Self {
        self.business.photos = photos;
        self
    }

    /// Adds the data-request link email's footer postal line (T804; [`data_link_postal`]);
    /// without it a listed number's portal request gets no link and is told nothing was sent.
    #[must_use]
    pub fn with_data_link_postal(
        mut self,
        postal: Option<askhava_messaging::api::PostalAddress>,
    ) -> Self {
        self.business.data_link_postal = postal;
        self
    }

    /// Adds the configured business sending number ([`business_number`]) the portal's notice
    /// settings read the texting switch with (T526, TXT-035, D-3881); without it business texting
    /// counts as off there.
    #[must_use]
    pub fn with_business_number(
        mut self,
        number: Option<askhava_messaging::api::SendingNumber>,
    ) -> Self {
        self.business.business_number = number;
        self
    }

    /// Adds the Get help answer email's key and postal line (T309, BIZ-047; [`help_forms::help_mail`]);
    /// without it the help forms are served and a checked Get help post answers 500.
    #[must_use]
    pub fn with_help_mail(mut self, mail: Option<help_forms::HelpMail>) -> Self {
        self.business.help_mail = mail;
        self
    }

    /// Adds what the owner health page shows of the settings (T304, OPS-008, D-3890;
    /// [`owner_tools::SecretReport::from_settings`]); without it the page says nothing was checked.
    #[must_use]
    pub fn with_secret_report(mut self, report: owner_tools::SecretReport) -> Self {
        self.business.report = report;
        self
    }

    /// Adds what the owner reports take from the settings (T305, OPS-039, OPS-040, FEE-046,
    /// D-3890, D-5318; [`owner_reports::ReportSettings::from_settings`]); without it the defaults.
    #[must_use]
    pub fn with_report_settings(mut self, reports: owner_reports::ReportSettings) -> Self {
        self.business.reports = reports;
        self
    }

    /// Adds the owner digest page's flag numbers (T815, OPS-027, OPS-031, OPS-034;
    /// `Settings::owner_flag_limits`); without it the defaults.
    #[must_use]
    pub fn with_owner_flag_limits(mut self, limits: OwnerFlagLimits) -> Self {
        self.business.owner_flags = limits;
        self
    }

    /// Adds the checked BIZ-027 review target (`ASKHAVA_BIZ_REVIEW_TARGET_DAYS`); without it
    /// the owner home uses the default of 4.
    #[must_use]
    pub fn with_review_target_days(mut self, days: u32) -> Self {
        self.business.review_target_days = Some(days);
        self
    }

    /// Adds the vault the business portal's vault pages read (T300); without it they read the
    /// webhooks' vault, else none (`business_portal::PortalVault`).
    #[must_use]
    pub fn with_vault(mut self, vault: Option<Vault>) -> Self {
        self.business.vault = vault.map(Arc::new);
        self
    }

    /// Adds the Confirm route's settings (T261, D-3813, D-3717): Stripe's publishable key, the
    /// launch instant and `ASKHAVA_ID_SECRET`, which [`confirm_settings`] reads. Without them the
    /// Confirm page shows "Card payments can't be taken right now." and a press charges nothing.
    #[must_use]
    pub fn with_confirm_settings(
        mut self,
        publishable_key: String,
        launch: jiff::Timestamp,
        id_secret: SecretString,
    ) -> Self {
        self.business.confirm = Some(ConfirmSettings {
            publishable_key,
            launch,
            secret: id_secret,
        });
        self
    }

    /// Adds the site pages' settings (T102): WEB-028's threshold and the "Who runs" block's facts;
    /// without them the home page uses the default threshold of 50 and leaves those facts out.
    #[must_use]
    pub fn with_site_pages(mut self, pages: askhava_site::api::SitePages) -> Self {
        self.site.pages = pages;
        self
    }

    /// Adds the web chat's code-step keys (T489, D-3144, [`chat_codes::chat_keys`]); without them
    /// the chat's code step sends and stores nothing and says codes can't be sent right now.
    #[must_use]
    pub fn with_chat_codes(mut self, chat: Option<chat_codes::ChatParts>) -> Self {
        self.site.chat = chat;
        self
    }

    /// Gives the web chat's code-step keys the web process's one AI client (T1000, AI-029,
    /// D-2065, [`chat_codes::ChatParts::with_ai`]); without keys or a client the page turn runs
    /// on the AI-off path.
    #[must_use]
    pub fn with_chat_ai(mut self, ai: Option<askhava_intake::api::SharedAi>) -> Self {
        if let Some(ai) = ai {
            self.site.chat = self.site.chat.map(|chat| chat.with_ai(ai));
        }
        self
    }

    /// Sets the environment the data pages read the AI switch in (AI-018, T221); without it they
    /// read it as `Dev`.
    #[must_use]
    pub fn with_environment(mut self, environment: askhava_core::api::Environment) -> Self {
        self.site.environment = environment;
        self
    }

    /// Adds the Confirm email link's Verify codes (T457, SEC-004, D-3889,
    /// [`action_links::confirm_link_codes`]); without them that link sends and checks no code.
    #[must_use]
    pub fn with_confirm_link_codes(mut self, codes: action_links::LinkCodes) -> Self {
        self.site.link_codes = Some(codes);
        self
    }

    /// Adds the quote page's update keys (T729, TXT-018, D-5442, [`quote_page_keys`]): the vault
    /// that seals an update address and the ID secret of its confirm link; without them the update
    /// choice stores nothing.
    #[must_use]
    pub fn with_quote_page_keys(mut self, keys: Option<(Vault, IdSecret)>) -> Self {
        self.site.quote_keys = keys;
        self
    }

    /// Adds the Confirm page's shared-inbox Verify codes (T810, SEC-027, D-5313,
    /// [`action_links::confirm_link_codes`]); without them "Text me a code" sends none and a
    /// press that owes a code is refused.
    #[must_use]
    pub fn with_confirm_codes(mut self, codes: action_links::LinkCodes) -> Self {
        self.business.confirm_codes = Some(askhava_portals::api::PressCodes::new(codes));
        self
    }

    /// Adds the Laftly main number, whose callers hear the greeting (T688, CALL-020, D-5534);
    /// `None` (the default) means no main number, so a call to it hangs up.
    #[must_use]
    pub fn with_main_number(mut self, number: Option<String>) -> Self {
        self.main_number = Extension(number.into());
        self
    }

    /// [`Self::with_confirm_settings`] with [`confirm_settings`]'s answer; `None` adds nothing.
    #[must_use]
    pub fn with_confirm_part(self, part: Option<(String, jiff::Timestamp, SecretString)>) -> Self {
        match part {
            Some((key, launch, secret)) => self.with_confirm_settings(key, launch, secret),
            None => self,
        }
    }
}

impl From<Hooks> for RouterParts {
    fn from(hooks: Hooks) -> Self {
        Self {
            hooks,
            limit: RequestTimeout::DEFAULT,
            statics: StaticRoot::default(),
            business: BusinessParts::default(),
            site: SiteParts::default(),
            main_number: Extension::default(),
        }
    }
}

impl From<(Hooks, RequestTimeout)> for RouterParts {
    fn from((hooks, limit): (Hooks, RequestTimeout)) -> Self {
        let statics = StaticRoot::default();
        Self {
            hooks,
            limit,
            statics,
            business: BusinessParts::default(),
            site: SiteParts::default(),
            main_number: Extension::default(),
        }
    }
}

impl From<(Hooks, RequestTimeout, StaticRoot)> for RouterParts {
    fn from((hooks, limit, statics): (Hooks, RequestTimeout, StaticRoot)) -> Self {
        Self {
            hooks,
            limit,
            statics,
            business: BusinessParts::default(),
            site: SiteParts::default(),
            main_number: Extension::default(),
        }
    }
}

/// FEE-014, FEE-016, D-2076, D-3717, D-3719: each Confirm attempt's confirm, posted through the
/// Stripe client, with the client secret of its own answer (never a replayed PaymentIntent
/// create, whose key Stripe forgets after about 24 hours).
struct StripeApproval(askhava_adapters::api::StripePayments);

impl ApprovalSecret for StripeApproval {
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a askhava_adapters::api::IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> SecretAnswer<'a> {
        Box::pin(async move {
            let answer = self.0.confirm_payment_intent(key, intent, payment_method);
            let answer = answer.await?;
            Ok((answer.intent, answer.client_secret))
        })
    }

    /// FEE-048, T541: the confirm with `setup_future_usage=off_session`.
    fn confirm_saving<'a>(
        &'a self,
        key: &'a askhava_adapters::api::IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> Answer<'a, askhava_adapters::api::ConfirmedIntent> {
        Box::pin(
            self.0
                .confirm_payment_intent_saving(key, intent, payment_method),
        )
    }

    /// FEE-014, T541: Stripe's type, brand and last four for a charge or a `pm_…`.
    fn read_card<'a>(&'a self, id: &'a str) -> Answer<'a, askhava_adapters::api::CardFacts> {
        Box::pin(self.0.fetch_card_facts(id))
    }

    /// FEE-011, D-6225 (T929): the same read with Stripe's card fingerprint.
    fn read_card_with_fingerprint<'a>(
        &'a self,
        id: &'a str,
    ) -> Answer<'a, askhava_adapters::api::CardRead> {
        Box::pin(self.0.fetch_card_read(id))
    }

    /// FEE-048, T541: a $0 Confirm's off-session SetupIntent, created and confirmed.
    fn set_up_card<'a>(
        &'a self,
        key: &'a askhava_adapters::api::IdempotencyKey,
        form: &'a [(&'a str, &'a str)],
        payment_method: &'a str,
    ) -> Answer<'a, askhava_adapters::api::SetUpIntent> {
        Box::pin(self.0.set_up_card(key, form, payment_method))
    }
}

/// The owner's pages from `parts`, including the checked BIZ-027 review target.
fn owner_routes(
    pool: &PgPool,
    webhooks: Option<&Arc<inbound_text::Webhooks>>,
    parts: &BusinessParts,
) -> Router {
    owner_pages(
        pool,
        webhooks,
        (
            parts.vault.clone(),
            parts.reports.clone(),
            parts.owner_flags,
            parts.review_target_days,
        ),
    )
}

/// The owner's sign-in ([`owner_signin`], T303), home, settings and switches ([`owner_portal`],
/// T310, the opt-out with `vault`), scorecard, intake report and money view
/// ([`owner_reports`], T305, with `reports`), help requests (`portals`' T530), AI page
/// ([`owner_ai_routes`], T737) and weekly digest (`portals`' T815, with `flags`).
fn owner_pages(
    pool: &PgPool,
    webhooks: Option<&Arc<inbound_text::Webhooks>>,
    (vault, reports, flags, review_days): (
        Option<Arc<Vault>>,
        owner_reports::ReportSettings,
        OwnerFlagLimits,
        Option<u32>,
    ),
) -> Router {
    let review_days = review_days
        .unwrap_or(askhava_businesses::api::SignupSettings::default().review_target_days);
    let owner = owner_signin::routes(pool.clone())
        .merge(owner_portal::routes(
            pool.clone(),
            vault,
            webhooks,
            review_days,
        ))
        .merge(owner_reports::routes(pool.clone(), reports))
        .merge(owner_ai_routes::routes(pool.clone()));
    let digest = askhava_portals::api::DigestInputs {
        limits: flags,
        restore_actions: [RESTORE_PASSED_ACTION, RESTORE_FAILED_ACTION],
    };
    owner
        .merge(askhava_portals::api::owner_digest_routes(
            pool.clone(),
            Arc::new(SystemClock),
            Some(session_minter()),
            digest,
        ))
        .merge(askhava_portals::api::owner_help_routes(
            pool.clone(),
            Arc::new(SystemClock),
            Some(session_minter()),
            webhooks.map(|hooks| hooks.id_secret.clone()),
        ))
}

/// The step-up-guarded changes (T565) and the leave and pause-question routes with their card
/// detach (T734, BIZ-051).
fn guarded_pages(pool: &PgPool, detach: business_leave_routes::ServedDetach) -> Router {
    business_guarded_changes::routes(pool.clone())
        .merge(business_leave_routes::routes(pool.clone(), detach))
}

/// The served business sign-in (T280) and sign-up (T302) routes, each only when its part is given,
/// the business portal (T300) over `pool`, always (`business_portal::served`), and the Confirm
/// route (T261) from the Stripe hooks, with the parts' Confirm settings, else none; the "Can't
/// take it" page and button ([`cant_take_route`], T472, on the router's clock, D-6837), always; the business job page
/// ([`job_page_route`], T666, with photo links only with the photo parts and the webhooks' ID
/// secret), always; the business step-up page
/// ([`business_step_up`], T364), always, sending codes only with its part, with the team page
/// (T544, the portal's vault), and the role, removal
/// and monthly-limit changes behind it ([`business_guarded_changes`], T565), the service-area
/// settings, shared-inbox switch and contact card ([`business_settings_routes`], T733, the card
/// with the voice hooks' pool numbers), and the notice and
/// backup address changes ([`address_changes`], T542, changing only with their part), and the
/// owner's waiting-phones page ([`phone_approval`], T397, with the portal's vault), and the Get
/// help form and the site help form's post ([`help_forms`], T309, with the portal's vault and the
/// parts' help mail), always; and the owner's sign-in, step-up and sign-out routes ([`owner_signin`], T303) and home, settings and
/// switches ([`owner_portal`], T310, the opt-out with the portal's vault), AI page
/// ([`owner_ai_routes`], T737) and refund review, audit
/// log and health page ([`owner_tools`], T304, refunding only with the Stripe hooks and the
/// Confirm settings' ID secret), always; and the
/// homeowner portal's sign-in, home, texts-off and data routes ([`homeowner_portal`], T307,
/// T561), always,
/// with the webhooks' vault and ID secret and the parts' Verify client.
fn business_pages(
    (parts, environment): (BusinessParts, Environment),
    (pool, clock): (PgPool, Arc<dyn Clock>),
    (webhooks, voice, stripe): (
        &Option<Arc<inbound_text::Webhooks>>,
        &Option<Arc<inbound_voice::VoiceHooks>>,
        &Option<release_sink::StripeHooks>,
    ),
) -> Router {
    let (webhooks, voice) = (webhooks.as_ref(), voice.as_ref());
    let confirm = stripe.as_ref().map_or_else(Router::new, |hooks| {
        let route = ConfirmRoute {
            hooks: Arc::clone(hooks),
            settings: parts.confirm.clone(),
            approval: Arc::new(StripeApproval(hooks.stripe.clone())),
        };
        confirm_routes_for_env((route, parts.confirm_codes.clone()), environment)
    });
    let owner = owner_routes(&pool, webhooks, &parts);
    let tools = owner_tools::routes(pool.clone(), stripe, &parts.confirm, parts.report);
    let links = webhooks.filter(|_| parts.photos.is_some());
    let job_page = job_page_route::routes(pool.clone(), links.map(|hooks| &hooks.id_secret));
    let homeowner = homeowner_portal::routes(
        pool.clone(),
        webhooks,
        (parts.homeowner, parts.data_link_postal),
        parts.photos,
    );
    let step_up = business_step_up::routes(pool.clone(), parts.step_up, parts.vault.clone())
        .merge(guarded_pages(&pool, parts.card_detach))
        .merge(address_changes::routes(pool.clone(), parts.address))
        .merge(vault_pages(
            &pool,
            (parts.vault.clone(), webhooks),
            parts.help_mail,
        ))
        .merge(business_settings_routes::served(pool.clone(), voice))
        .merge(cant_take_route::routes_at(pool.clone(), clock))
        .merge(text_consent::routes(pool.clone()));
    let portal_parts = (parts.vault, parts.business_number);
    let portal = business_portal::served(pool, portal_parts, (webhooks, voice))
        .merge(confirm)
        .merge(job_page)
        .merge(step_up);
    (parts.signin)
        .map_or_else(Router::new, business_signin::ServedSignIn::into_router)
        .merge(
            parts
                .signup
                .map_or_else(Router::new, business_signup::ServedSignUp::into_router),
        )
        .merge(portal)
        .merge(owner)
        .merge(tools)
        .merge(homeowner)
}

/// The owner's waiting-phones page ([`phone_approval`], T397) and the help forms ([`help_forms`],
/// T309), each reading the portal's `vault`, else the webhooks'; the Get help answer email is
/// queued with `mail`.
fn vault_pages(
    pool: &PgPool,
    (vault, webhooks): (Option<Arc<Vault>>, Option<&Arc<inbound_text::Webhooks>>),
    mail: Option<help_forms::HelpMail>,
) -> Router {
    phone_approval::routes(pool.clone(), vault.clone(), webhooks).merge(help_forms::routes(
        pool.clone(),
        vault,
        (webhooks, mail),
    ))
}

/// The feedback page (T230), the check-in answer page (T231), the email action links (T301), the
/// built browser files (T362), the site's stylesheet (T101), the site pages with `site`'s
/// settings (T102), and the legal, data, services, coverage and help pages (T221, T201) with the AI
/// switch read in `environment`, each over `pool`; and the request page and web chat (T489) with
/// the chat's code-step keys and the intake settings the SMS path uses (`webhooks`'), behind
/// [`chat_codes::guard`]'s request checks (D-3882). Its fallback, `site::api::not_found`, answers
/// every path no route serves with the styled 404 page (T615, D-4252). `GET /help` gets the help
/// form's pre-session token from [`help_forms::guard`] (T309, D-3890). The feedback, check-in and
/// action-link pages and the web chat run on `clock` (D-5836, D-6925).
fn link_and_site_pages(
    pool: &PgPool,
    statics: &StaticRoot,
    site: SiteParts,
    webhooks: Option<&inbound_text::Webhooks>,
) -> Router {
    let intake = webhooks.map_or_else(IntakeSettings::default, |h| h.intake);
    let SiteParts {
        pages: site,
        environment,
        chat,
        link_codes,
        quote_keys: _,
        clock,
    } = site;
    let not_found = askhava_site::api::not_found(pool.clone());
    let chat = askhava_site::api::chat_routes(
        pool.clone(),
        (environment, intake),
        (
            chat_codes::scrubbed,
            chat.map(|c| {
                c.with_clock(Arc::clone(&clock))
                    .with_environment(environment)
            }),
        ),
    );
    feedback_routes(pool.clone(), Arc::clone(&clock))
        .merge(checkin::routes(pool.clone(), Arc::clone(&clock)))
        .merge(action_links::routes_with(pool.clone(), clock, link_codes))
        .merge(static_files::router(statics))
        .merge(askhava_site::api::site_routes())
        .merge(chat_codes::home_guard(askhava_site::api::page_routes(
            pool.clone(),
            site,
        )))
        .merge(askhava_site::api::legal_routes(pool.clone(), environment))
        .merge(help_forms::guard(askhava_site::api::help_routes(
            pool.clone(),
            environment,
        )))
        .merge(chat_codes::guard(chat, pool.clone()))
        .fallback(not_found)
}

/// The five `/webhooks` routers merged, each Twilio and Stripe route under its refusal log and all
/// under [`vendor_alerts::layer`], which audits each 5xx answer and each route's first 2xx in a
/// 5-minute window (OPS-004, D-3877, D-4880). `None` hooks add no routes; `main`, the main
/// number's extension, is layered on the voice route alone (CALL-020, D-5534).
fn webhook_routes(
    pool: &PgPool,
    webhooks: Option<Arc<inbound_text::Webhooks>>,
    voice: Option<Arc<inbound_voice::VoiceHooks>>,
    stripe: Option<release_sink::StripeHooks>,
    main: Extension<inbound_voice::MainNumber>,
) -> Router {
    // Each 403 of these four is a source or signature refusal, recorded as a capped
    // `webhook_signature_failed` security event (SEC-048, SEC-016, T319).
    let refusals = webhook_refusals::RefusalLog::new(pool.clone(), Arc::new(SystemClock));
    let refused = |router| webhook_refusals::layer(router, refusals.clone());
    let calls = webhooks
        .clone()
        .map_or_else(Router::new, |h| refused(voice_status::routes(h)));
    let twilio = webhooks.map_or_else(Router::new, |h| refused(inbound_text::routes(h)));
    let dialed = voice.as_ref().map_or_else(Router::new, |v| {
        call_status::routes(Arc::clone(&v.hooks), refusals.clone())
    });
    let voice = voice.map_or_else(Router::new, |v| {
        refused(inbound_voice::routes(v)).layer(main)
    });
    let stripe = stripe.map_or_else(Router::new, |s| refused(stripe_webhook_routes(s)));
    let routes = Router::new()
        .merge(twilio)
        .merge(voice)
        .merge(dialed)
        .merge(calls)
        .merge(stripe);
    vendor_alerts::layer(routes, pool.clone(), Arc::new(SystemClock))
}

/// The app's router: every module's routes, merged once here (D-481), under
/// the request-ID and tracing layers, so every request log line carries the
/// request ID and the matched route template, never the URI (PRIV-016,
/// PRIV-028), and every request hands its request-log line to a background writer that queues it
/// for the off-database stream over `pool`, so no response waits on the database (OPS-011, D-734,
/// D-737). Call it inside the runtime (it spawns that writer). Merge routes before the layers so
/// they apply to them. `test_control` is `askhava_core::api::TestControl::router()`, which has no
/// routes in the release build (SEC-035, D-739). The outermost layer sets the SEC-012 security
/// headers on every response, a 404 included (T051). The parts' served business sign-in
/// ([`business_signin::ServedSignIn`], T280) adds the two sign-in routes, always with the
/// new-device code; its served sign-up ([`business_signup::ServedSignUp`], T302, T459) the form
/// page at `/b/signup` and its `POST` at `/b/signup/start`. The business portal
/// ([`business_portal`], T300) is always merged; its vault pages read the parts' vault
/// ([`RouterParts::with_vault`]), else the webhooks'. The homeowner's quote page is `portals`'
/// (`/q/{token}`, T052); its pick review step posts to the same path (`pick_flow`, T055); the
/// private feedback page after Done is `/f/{token}` (`feedback`, T230); the check-in answer page
/// the emailed check-in's buttons open is `/c/{token}/{answer}` ([`checkin`], T231); the email
/// action links are `/b/a/{kind}/{object}/{token}` ([`action_links`], T301). The built
/// browser files are served at `/static/<crate>/` from the parts' folder ([`static_files`], T362).
/// The owner's sign-in, passkey challenge, step-up and sign-out routes are always merged
/// ([`owner_signin`], T303), with the passkey relying party on the brand file's domain (D-3844).
/// The site's compiled-in stylesheet is at `/static/site/<name>` (`site::api::site_routes`, T101);
/// the home and how-it-works pages and the old directory paths are `site::api::page_routes`, with
/// the parts' site settings ([`RouterParts::with_site_pages`], T102); the services, coverage, help
/// and ROC complaint pages are `site::api::help_routes`, with the AI switch read in the parts'
/// environment (T201), `GET /help` behind [`help_forms::guard`]'s pre-session token (T309); the request page and web chat at `/request` are `site::api::chat_routes`
/// behind [`chat_codes::guard`], with the parts' chat keys ([`RouterParts::with_chat_codes`],
/// T489) and the webhooks' intake settings (default without them). A path no route serves gets
/// `site::api::not_found`, the router's one fallback (set on the site pages' router, kept by every
/// merge): the styled 404 page with `no-store` under every layer below, its banner read at most
/// once a minute (WEB-027, WEB-007, T615, D-4252).
/// `webhooks` ([`webhooks`]) adds Twilio's signature-checked inbound-text and status routes
/// (`inbound_text`, SEC-016, SEC-039, T241) and the placed calls' status and safety-key routes
/// (`voice_status`, CALL-022, OPS-028, T378); `None` adds none. `voice` ([`voice_hooks`]) adds the
/// pool numbers' signature-checked voice webhook (`inbound_voice`, SEC-016, SEC-017, T262) and
/// the dialed leg's status callbacks (`call_status`, CALL-008, T271), which applies the refusal
/// layer itself (D-3525).
/// `pick_keys` ([`pick_code_keys`])
/// let the page pick send its code and store the pick (T246, D-1516); `None` keeps the page's
/// "Nothing was picked" lines. `stripe` ([`release_sink::stripe_webhook`]) adds `payments`' Stripe
/// webhook route, whose cleared picks [`release_sink::PickReleaser`] settles, mints and releases
/// (PICK-022, SEC-039, D-1480, D-1739); serve with connect info, so the socket peer is known
/// (SEC-040). `None` adds none. The business Confirm route (`portals::api::confirm_routes_for_env`,
/// T261, D-3813) is merged from the same Stripe hooks, with the parts' Confirm settings
/// ([`RouterParts::with_confirm_settings`]) and shared-inbox codes
/// ([`RouterParts::with_confirm_codes`], T810). Inside the request-ID and security-headers layers, every route
/// runs under the whole-request time limit (`request_timeout`, 503 with `Retry-After`, D-1870)
/// and, innermost, the panic layer (500 naming no panic message, D-2208).
pub fn build_router(pool: PgPool, test_control: Router, parts: impl Into<RouterParts>) -> Router {
    let RouterParts {
        hooks,
        limit,
        statics,
        business,
        mut site,
        main_number: main,
    } = parts.into();
    let clock = Arc::clone(&site.clock);
    let (webhooks, voice, pick_keys, stripe) = hooks;
    let business = business_pages(
        (business, site.environment),
        (pool.clone(), Arc::clone(&clock)),
        (&webhooks, &voice, &stripe),
    );
    let quote_page = quote_routes(&pool, &mut site);
    let pick_flow = pick_flow_routes(pool.clone(), clock, pick_keys);
    let pages = link_and_site_pages(&pool, &statics, site, webhooks.as_deref());
    let webhooks = webhook_routes(&pool, webhooks, voice, stripe, main);
    let health = healthz::routes(pool.clone());
    let (log, _writer) = offdb_stream::RequestLog::spawn(pool);
    Router::new()
        .merge(test_control)
        .merge(health)
        .merge(quote_page)
        .merge(pick_flow)
        .merge(pages)
        .merge(webhooks)
        .merge(business)
        .layer(request_timeout::catch_panic())
        .layer(axum::middleware::from_fn_with_state(
            limit,
            request_timeout::limit_request,
        ))
        .layer(axum::middleware::from_fn_with_state(
            log,
            offdb_stream::log_request,
        ))
        .layer(TraceLayer::new_for_http().make_span_with(request_span::<Body>))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(axum::middleware::from_fn(security_headers))
}

/// [`build_router`] on `clock` (D-5836): the web binary passes `TestControl::clock()`, the
/// system clock in the release build (SEC-035). The pick flow, quote page, feedback, check-in,
/// action-link and "Can't take it" pages and the web chat read it (D-6837, D-6925); the webhooks and Stripe hooks carry their own (built with
/// [`webhooks_with_clock`] and [`release_sink::stripe_webhook_with_clock`]). The business
/// portal, owner pages, help, digest, job page, sign-in, sign-up and the refusal log stay on the
/// system clock.
pub fn build_router_with_clock(
    pool: PgPool,
    test_control: Router,
    parts: impl Into<RouterParts>,
    clock: Arc<dyn Clock>,
) -> Router {
    let mut parts = parts.into();
    parts.site.clock = clock;
    build_router(pool, test_control, parts)
}

/// The Confirm route's settings part from `settings` and `pairs` (T261, D-3813, D-3717): the
/// publishable key, the launch date and `ASKHAVA_ID_SECRET`, all three or `None` in dev and CI;
/// in the test and live projects a missing one is an error naming its key, so the server does
/// not start without them.
///
/// # Errors
/// A missing key in test or live, named, never a value.
pub fn confirm_settings<I>(
    settings: &Settings,
    pairs: I,
) -> io::Result<Option<(String, jiff::Timestamp, SecretString)>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let secret = pairs
        .into_iter()
        .find(|(k, v)| k == "ASKHAVA_ID_SECRET" && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let key = settings.stripe_publishable_key().map(str::to_owned);
    let missing = match (key, settings.launch_date(), secret) {
        (Some(key), Some(launch), Some(secret)) => return Ok(Some((key, launch, secret))),
        (None, _, _) => "ASKHAVA_STRIPE_PUBLISHABLE_KEY",
        (_, None, _) => "ASKHAVA_LAUNCH_DATE",
        (_, _, None) => "ASKHAVA_ID_SECRET",
    };
    match settings.environment() {
        Environment::Dev | Environment::Ci => Ok(None),
        Environment::Test | Environment::Live => {
            Err(io::Error::other(format!("missing {missing}")))
        }
    }
}

/// The vault's sealing keys, named as in `docs/architecture.md` (PRIV-002, PRIV-024).
const VAULT_KEY: &str = "VAULT_KEY";
/// The vault's blind-index keys (PRIV-002).
const VAULT_INDEX_KEY: &str = "VAULT_INDEX_KEY";

/// The keys of `intake`'s homeowner job-text sender (D-1302, D-1306): the `ID_SECRET` as the
/// quote-page link key (version 1) and the outbox key, and the vault built from `VAULT_KEY` and
/// `VAULT_INDEX_KEY` in `pairs` (a blank value counts as unset). With neither vault key it is
/// `None` in dev and CI (no sender is registered) and an error in the test and live projects;
/// one key without the other is an error everywhere, never a quiet "no sender". With
/// `ASKHAVA_POSTAL_ADDRESS` set the keys carry the footer line PICK-046's email needs (T446).
///
/// # Errors
///
/// A weak `ID_SECRET`, a bad vault key, a half-set pair, no vault keys in the test or live
/// project, or a postal line that is no mailbox; the message names the key, never a value.
pub fn job_text_keys<I>(
    settings: &Settings,
    id_secret: &SecretString,
    pairs: I,
) -> io::Result<Option<JobTextKeys>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let Some(vault) = vault_from(settings, pairs)? else {
        return Ok(None);
    };
    let link = IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let keys = JobTextKeys::new(link, id_secret.clone(), vault);
    Ok(Some(match settings.postal_address() {
        Ok(line) => keys.with_postal(checked_postal(line)?),
        Err(_) => keys,
    }))
}

/// T446 (PICK-046, SEC-028): the footer postal line PICK-046's email needs, a P.O. box or else a
/// private mailbox, as [`email_parts`] reads it; a line that is neither stops the start.
fn checked_postal(line: &str) -> io::Result<askhava_messaging::api::PostalAddress> {
    use askhava_messaging::api::{MailboxKind, PostalAddress};
    PostalAddress::new(line, MailboxKind::PoBox)
        .or_else(|_| PostalAddress::new(line, MailboxKind::PrivateMailbox))
        .map_err(|_| bad_postal())
}

/// The version of the published homeowner Terms (`core::api::homeowner_terms`, TERMS-016).
/// `pub(crate)` so this file's own tests still find it when
/// `tests/integration/tests/task_registry.rs` compiles the file in place (T327).
pub(crate) fn terms_version() -> String {
    askhava_core::api::homeowner_terms().0.to_owned()
}

/// The page pick's keys (T246, D-1516), built from `settings` and `pairs` as [`job_text_keys`]
/// builds the sender's (D-1302): with both vault keys, the Verify client from
/// `adapters::api::twilio_clients`, the vault, a strong `ASKHAVA_ID_SECRET` and the compiled-in
/// homeowner Terms, and the client-IP policy (`ASKHAVA_CLIENT_IP_HEADER`, `ASKHAVA_PROXIED_HOSTS`)
/// the per-IP code limits read (SEC-014, SEC-040, D-3144), and the homeowner number and Gate C
/// date ([`homeowner_number`], `ASKHAVA_LAUNCH_DATE`) that route the code by email or a tapped
/// call while homeowner texting is not live (PICK-029, D-5997); with neither, `None` in dev and CI (the page sends nothing and says so) and an
/// error in the test and live projects; one key without the other is an error everywhere.
///
/// # Errors
///
/// A missing or bad key, named, never its value.
pub fn pick_code_keys<I>(
    settings: &Settings,
    pairs: I,
) -> io::Result<Option<PickCodeKeys<TwilioVerify>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(vault) = vault_from(settings, pairs.clone())? else {
        return Ok(None);
    };
    let id_secret = pairs
        .iter()
        .find(|(k, v)| k == ID_SECRET && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing ASKHAVA_ID_SECRET"))?;
    IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let client_ip = ClientIpPolicy::from_pairs(pairs.clone()).map_err(io::Error::other)?;
    let texting = homeowner_number(settings, &pairs)?;
    let twilio = TwilioConfig::from_settings(settings, pairs).map_err(io::Error::other)?;
    let (_, _, verify) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let terms = (terms_version(), askhava_core::api::homeowner_terms().1);
    let keys = PickCodeKeys::new(verify, vault, id_secret, terms);
    Ok(Some(
        keys.with_client_ip(client_ip)
            .with_homeowner_texting(texting, settings.launch_date()),
    ))
}

/// The quote page's routes on `clock` with the parts' update keys, taken out of `site` (T729,
/// TXT-018, D-5836).
fn quote_routes(pool: &PgPool, site: &mut SiteParts) -> Router {
    let clock = Arc::clone(&site.clock);
    quote_page_routes_with(pool.clone(), clock, site.quote_keys.take())
}

/// The quote page's update keys (T729, TXT-018, D-5340): the vault from [`vault_from`] and
/// `ASKHAVA_ID_SECRET`, checked as the webhooks check it; `None` when either is unset (the update
/// choice then stores nothing).
///
/// # Errors
///
/// [`vault_from`]'s, or a too-short ID secret, named, never its value.
pub fn quote_page_keys<I>(settings: &Settings, pairs: I) -> io::Result<Option<(Vault, IdSecret)>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(vault) = vault_from(settings, pairs.clone())? else {
        return Ok(None);
    };
    let Some((_, secret)) = pairs
        .into_iter()
        .find(|(k, v)| k == ID_SECRET && !v.trim().is_empty())
    else {
        return Ok(None);
    };
    let secret = IdSecret::new(1, SecretString::from(secret.trim().to_owned()));
    Ok(Some((vault, secret.map_err(io::Error::other)?)))
}

/// The vault from `VAULT_KEY` and `VAULT_INDEX_KEY` in `pairs` (D-1302, D-1306): with neither,
/// `None` in dev and CI and an error in the test and live projects; one without the other is an
/// error everywhere.
pub(crate) fn vault_from<I>(settings: &Settings, pairs: I) -> io::Result<Option<Vault>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let (seal, index) = match vault_keys(pairs) {
        (Some(seal), Some(index)) => (seal, index),
        (None, None) => {
            return match settings.environment() {
                Environment::Dev | Environment::Ci => Ok(None),
                Environment::Test | Environment::Live => {
                    Err(io::Error::other("missing VAULT_KEY and VAULT_INDEX_KEY"))
                }
            };
        }
        (Some(_), None) => return Err(io::Error::other("VAULT_KEY set without VAULT_INDEX_KEY")),
        (None, Some(_)) => return Err(io::Error::other("VAULT_INDEX_KEY set without VAULT_KEY")),
    };
    Vault::new(&seal, &index, settings.database_url())
        .map(Some)
        .map_err(io::Error::other)
}

/// The index key start check both binaries run once after building their vault and connecting,
/// before they serve a request or run a task (PRIV-024, CON-035, D-4418, D-4473): `privacy`
/// settles the homeowner-phone index under the configured versions, then `messaging` checks that
/// no opt-out is held under a version the key set lacks. A failure, or a database that cannot be
/// read, logs one line naming versions and a count only and refuses the start, so nothing is
/// texted; the host's health check keeps the previous release serving. No vault: skipped.
///
/// # Errors
///
/// The refusal, naming no digest, contact or key.
pub async fn check_index_keys(pool: &PgPool, vault: Option<&Vault>) -> io::Result<()> {
    let Some(vault) = vault else {
        return Ok(());
    };
    let refuse = |error: String| {
        tracing::error!(%error, "start refused: index key versions (D-4418)");
        io::Error::other(error)
    };
    let mut conn = pool.acquire().await.map_err(|e| refuse(e.to_string()))?;
    askhava_privacy::api::settle_index_versions(&mut conn, vault)
        .await
        .map_err(|e| refuse(e.to_string()))?;
    askhava_messaging::api::check_suppression_versions(&mut conn, vault)
        .await
        .map_err(|e| refuse(e.to_string()))
}

/// The `ID_SECRET` setting, read here for the webhook routes' outbox keys (SEC-018).
const ID_SECRET: &str = "ASKHAVA_ID_SECRET";

/// What Twilio's webhook routes need (T241, SEC-016, D-1216), from `settings` and the same
/// `pairs`: with `ASKHAVA_PUBLIC_BASE_URL` set, the Twilio auth token ([`TwilioConfig`]), the
/// `ID_SECRET` (checked as `job_text_keys` checks it, `IdSecret::new`) and both vault keys are
/// required, a half-set pair naming the missing key (D-1306); unset, `None` in dev and CI (no
/// routes) and an error in the test and live projects, which Twilio must reach.
///
/// # Errors
///
/// A missing or bad key, named, never its value.
pub fn webhooks<I>(
    settings: &Settings,
    pool: PgPool,
    pairs: I,
) -> io::Result<Option<Arc<inbound_text::Webhooks>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    webhooks_with_clock(settings, pool, pairs, Arc::new(SystemClock))
}

/// [`webhooks`] on `clock` (D-5836): the web binary passes the test-control clock, which the
/// inbound-text, voice, voice-status and call-status routes share through the one `Arc`; the
/// release build's clock is the system clock (SEC-035).
///
/// # Errors
///
/// As [`webhooks`].
pub fn webhooks_with_clock<I>(
    settings: &Settings,
    pool: PgPool,
    pairs: I,
    clock: Arc<dyn Clock>,
) -> io::Result<Option<Arc<inbound_text::Webhooks>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let Some(base) = settings.public_base_url() else {
        return match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(None),
            Environment::Test | Environment::Live => {
                Err(io::Error::other("missing ASKHAVA_PUBLIC_BASE_URL"))
            }
        };
    };
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let twilio = TwilioConfig::from_settings(settings, pairs.clone()).map_err(io::Error::other)?;
    let id_secret = pairs
        .iter()
        .find(|(k, v)| k == ID_SECRET && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing ASKHAVA_ID_SECRET"))?;
    IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let (seal, index) = match vault_keys(pairs) {
        (Some(seal), Some(index)) => (seal, index),
        (None, None) => return Err(io::Error::other("missing VAULT_KEY and VAULT_INDEX_KEY")),
        (Some(_), None) => return Err(io::Error::other("VAULT_KEY set without VAULT_INDEX_KEY")),
        (None, Some(_)) => return Err(io::Error::other("VAULT_INDEX_KEY set without VAULT_KEY")),
    };
    let vault = Vault::new(&seal, &index, settings.database_url()).map_err(io::Error::other)?;
    Ok(Some(Arc::new(inbound_text::Webhooks {
        pool,
        clock,
        public_base: base.to_owned(),
        auth_token: twilio.auth_token().clone(),
        id_secret,
        vault,
        environment: settings.environment(),
        intake: askhava_intake::api::rules::Settings::default(),
    })))
}

/// The voice webhook's state (T262, D-1755): with `webhooks`, the masked pool from the Twilio
/// settings in `pairs` and the PIN wait (`ASKHAVA_PIN_WAIT_SECONDS`); `None` without `webhooks`.
///
/// # Errors
///
/// A bad Twilio setting or PIN wait, named, never its value.
pub fn voice_hooks<I>(
    settings: &Settings,
    webhooks: Option<&Arc<inbound_text::Webhooks>>,
    pairs: I,
) -> io::Result<Option<Arc<inbound_voice::VoiceHooks>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let Some(hooks) = webhooks else {
        return Ok(None);
    };
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let twilio = TwilioConfig::from_settings(settings, pairs.clone()).map_err(io::Error::other)?;
    let wait = askhava_calls::api::PinWait::from_pairs(pairs).map_err(io::Error::other)?;
    Ok(Some(Arc::new(inbound_voice::VoiceHooks {
        hooks: Arc::clone(hooks),
        pool: twilio.pool().clone(),
        wait,
    })))
}

/// `VAULT_KEY` and `VAULT_INDEX_KEY` from `pairs`, each `None` when absent or blank.
fn vault_keys<I>(pairs: I) -> (Option<SecretString>, Option<SecretString>)
where
    I: IntoIterator<Item = (String, String)>,
{
    let (mut seal, mut index) = (None, None);
    for (key, value) in pairs.into_iter().filter(|(_, v)| !v.trim().is_empty()) {
        match key.as_str() {
            VAULT_KEY => seal = Some(SecretString::from(value)),
            VAULT_INDEX_KEY => index = Some(SecretString::from(value)),
            _ => {}
        }
    }
    (seal, index)
}

/// `intake`'s no-reply reminder and close (INT-019), a business's "Ask about a charge" help request
/// (OPS-036, T151) and the emergency address asked again on `picks.address_needed` (INT-029,
/// T255), the first and last with the `ID_SECRET` as outbox key, all three on the worker clock
/// (D-4310); and the High call-back alert of a refused INT-004 text raised again (TXT-023, T873,
/// D-6101).
fn register_intake_asks(registry: &mut Registry, id_secret: &SecretString, clock: &Arc<dyn Clock>) {
    let (secret, at) = (id_secret.clone(), Arc::clone(clock));
    registry.register(askhava_intake::api::NO_REPLY_KIND, move |pool, task| {
        askhava_intake::api::run_no_reply_at(pool, secret.clone(), task, at.now())
    });
    let help_clock = Arc::clone(clock);
    registry.register(
        askhava_portals::api::HELP_REQUEST_KIND,
        move |pool, task| {
            askhava_intake::api::run_help_request_opened(pool, task, help_clock.now())
        },
    );
    let (asked, at) = (id_secret.clone(), Arc::clone(clock));
    registry.register(
        askhava_picks::api::ADDRESS_NEEDED_KIND,
        move |pool, task| {
            askhava_intake::api::run_address_needed_at(pool, asked.clone(), task, at.now())
        },
    );
    registry.register(
        askhava_intake::api::SAFETY_CALL_BACK_KIND,
        askhava_intake::api::run_safety_call_back,
    );
}

/// `intake`'s card timers: the text card's approval auto-send and its next-job continuation
/// (INT-041, T718) and the page card's timer, started only by a render (INT-041, T860), both on
/// the worker clock (D-4310).
fn register_card_timers(registry: &mut Registry, id_secret: &SecretString, clock: &Arc<dyn Clock>) {
    let (secret, at) = (id_secret.clone(), Arc::clone(clock));
    registry.register(askhava_intake::api::CARD_TIMER_KIND, move |pool, task| {
        askhava_intake::api::run_card_timer_next_at(pool, secret.clone(), task, at.now())
    });
    let page_clock = Arc::clone(clock);
    registry.register(
        askhava_intake::api::PAGE_CARD_TIMER_KIND,
        move |pool, task| askhava_intake::api::run_page_card_timer_at(pool, task, page_clock.now()),
    );
}

/// Every module's `core.task` handlers, one `register` call per kind (D-481, D-491). The worker
/// runs what it returns; tests hold it in a `OnceLock`. A kind with no handler is failed with
/// `NO_HANDLER` and dead-lettered after its attempts (JOB-006). `stream` is the off-database
/// stream writer and its nightly check (OPS-011, PRIV-029, D-734); `jobs` runs the job status
/// timers (JOB-003, JOB-006); `quotes` the every-window-ended check (TXT-042, JOB-025); `intake` the
/// no-reply reminder and close (INT-019), the card approval auto-send (INT-041), the emergency
/// address asked again on `picks.address_needed` (INT-029, T255); `picks` the FEE-020
/// card-fix notice on `payments`' event (D-492) and the ended pick's next quote on
/// `payments.pick_ended` (FEE-018, FEE-041, PICK-046, T328, on the stream's clock), and with `confirm` (read once from
/// `ASKHAVA_PICK_CONFIRM_WINDOW_MINUTES`) the pick notice (PICK-037, D-1503) and the Confirm
/// window's end (PICK-019); `intake` the accepted-quote email after a Confirm, still with no sender
/// although the footer postal setting now exists, so it sends nothing until a follow-up builds
/// one (PICK-042, D-3077, D-3098 (2)); `ops` the safe-mode check (OPS-001, T487); `payments` the pause watch that stops and resumes
/// the payment timers with the charging pause (FEE-038, D-1427); and, with
/// `texts` ([`job_text_keys`]), the homeowner job texts `jobs` and `picks` queue (JOB-010 to
/// JOB-012, TXT-042, PICK-046, D-1030 (A)) on the stream's clock. It takes the release mint first, through [`release_minter`], so a second
/// minter stops the start rather than a payment (SEC-030, D-488).
#[must_use]
pub fn register_handlers<S>(
    stream: Arc<offdb_stream::OffDbStream<S>>,
    texts: Option<Arc<JobTextKeys>>,
    confirm: askhava_picks::api::ConfirmSettings,
) -> Registry
where
    S: StorageAdapter + Send + Sync + 'static,
{
    release_minter();
    let clock = Arc::clone(&stream.clock);
    let mut registry = Registry::new();
    register_intake_asks(&mut registry, &stream.id_secret, &clock);
    askhava_intake::api::register_request_wait(
        &mut registry,
        &stream.id_secret,
        texts.clone(),
        &clock,
    );
    register_card_timers(&mut registry, &stream.id_secret, &clock);
    askhava_intake::api::register_ai_turn(&mut registry, &stream.id_secret);
    offdb_stream::register(&mut registry, stream);
    registry.register(askhava_jobs::api::TIMER_KIND, askhava_jobs::api::run_timer);
    registry.register(
        askhava_jobs::api::CHECK_IN_KIND,
        askhava_jobs::api::run_check_in,
    );
    register_request_counts(&mut registry, Arc::clone(&clock));
    register_safe_mode(&mut registry, Arc::clone(&clock));
    register_late_cards(&mut registry, Arc::clone(&clock));
    registry.register(
        askhava_quotes::api::WINDOWS_KIND,
        askhava_quotes::api::run_windows_end,
    );
    registry.register(
        askhava_payments::api::CARD_FIX_KIND,
        askhava_picks::api::run_card_fix_notice,
    );
    registry.register(
        askhava_payments::api::RECEIPT_KIND,
        askhava_picks::api::run_receipt_notice,
    );
    let ended_clock = Arc::clone(&clock);
    registry.register(askhava_payments::api::PICK_ENDED_KIND, move |pool, task| {
        let now = ended_clock.now();
        askhava_picks::api::run_pick_ended(pool, task, now)
    });
    register_pick_notices(&mut registry, confirm, Arc::clone(&clock));
    let pause_clock = Arc::clone(&clock);
    registry.register(askhava_payments::api::PAUSE_KIND, move |pool, _task| {
        let now = pause_clock.now();
        async move { askhava_payments::api::run_pause_watch(&pool, now).await }
    });
    register_purge_handlers(&mut registry, &clock);
    if let Some(keys) = texts {
        register_job_texts(&mut registry, &keys, &clock);
    }
    registry
}

/// `quotes`' late cards on `businesses.became_eligible` (CARD-018, CARD-020, T677, D-4360) on
/// the worker's clock.
fn register_late_cards(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(
        askhava_businesses::api::BECAME_ELIGIBLE_KIND,
        move |pool, task| {
            let now = clock.now();
            askhava_quotes::api::run_became_eligible(pool, task, now)
        },
    );
}

/// `intake`'s homeowner job texts (`jobs.homeowner_text`, D-1030 (A)) and quote-count update
/// texts (`quotes.count_update`, TXT-017, T583) on the worker's clock.
fn register_job_texts(registry: &mut Registry, keys: &Arc<JobTextKeys>, clock: &Arc<dyn Clock>) {
    let (text_keys, text_clock) = (Arc::clone(keys), Arc::clone(clock));
    registry.register(askhava_jobs::api::TEXT_KIND, move |pool, task| {
        let now = text_clock.now();
        askhava_intake::api::run_job_text_at(pool, Arc::clone(&text_keys), task, now)
    });
    let (update_keys, update_clock) = (Arc::clone(keys), Arc::clone(clock));
    registry.register(askhava_quotes::api::COUNT_UPDATE_KIND, move |pool, task| {
        let now = update_clock.now();
        askhava_intake::api::run_quote_update_at(pool, Arc::clone(&update_keys), task, now)
    });
}

/// Registers `picks.held_success` (`picks::api::HELD_SUCCESS_KIND`, T408's held-release payload)
/// to T408's `run_held_release`, so a held success the Payment pending wait found is re-fetched,
/// checked and released once (PICK-022, OPS-024, T663, D-4349); with no Stripe settings a run is a
/// handler error, as the held release's is.
fn register_held_success(registry: &mut Registry, hooks: Option<release_sink::StripeHooks>) {
    registry.register(askhava_picks::api::HELD_SUCCESS_KIND, move |pool, task| {
        let hooks = hooks.clone();
        async move {
            let hooks = hooks.ok_or(askhava_core::api::HandlerError(
                "no Stripe settings for a held success",
            ))?;
            release_hold::run_held_release(&pool, &hooks, &task.payload).await
        }
    });
}

/// `picks`' notices to the business: the pick notice with the worker's Confirm window and its end
/// (PICK-019, PICK-037, T063), the window's end and its lapse on the worker clock (PICK-046,
/// PICK-047, T491, D-3882), the Confirm reminders' run (PICK-037, PICK-044, T682, D-4361), the
/// Payment pending wait's end on the worker clock (JOB-014, T663,
/// D-4349), "This job is no longer active." on a final move (PICK-026, T681, D-4361) and the
/// withdrawn-pick notice (PICK-032, CON-029, T330).
fn register_pick_notices(
    registry: &mut Registry,
    confirm: askhava_picks::api::ConfirmSettings,
    clock: Arc<dyn Clock>,
) {
    registry.register(askhava_picks::api::PICK_MADE_KIND, move |pool, task| {
        askhava_picks::api::run_pick_notice(pool, confirm, task)
    });
    let ends_clock = Arc::clone(&clock);
    registry.register(askhava_picks::api::CONFIRM_ENDS_KIND, move |pool, task| {
        let now = ends_clock.now();
        askhava_picks::api::run_confirm_ends_at(pool, task, now)
    });
    let remind_clock = Arc::clone(&clock);
    let kind = askhava_picks::api::CONFIRM_REMINDER_KIND;
    registry.register(kind, move |pool, task| {
        let (rules, now) = (
            askhava_picks::api::WindowRules::default(),
            remind_clock.now(),
        );
        askhava_picks::api::run_confirm_reminder_at(pool, rules, task, now)
    });
    registry.register(
        askhava_jobs::api::PAYMENT_RETURNED_KIND,
        move |pool, task| {
            let now = clock.now();
            askhava_picks::api::run_payment_returned(pool, task, now)
        },
    );
    registry.register(
        askhava_jobs::api::FINAL_STATUS_KIND,
        askhava_picks::api::run_final_status,
    );
    registry.register(
        askhava_picks::api::PICK_WITHDRAWN_KIND,
        askhava_picks::api::run_pick_withdrawn,
    );
}

/// Registers `jobs`' hourly request count (`jobs.request_counts`) on the worker clock: it reports
/// each trade's requests this month to `ops` for the coverage alert (OPS-006, T105, D-3844).
fn register_request_counts(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(
        askhava_jobs::api::REQUEST_COUNTS_KIND,
        move |pool, _task| {
            let now = clock.now();
            async move { askhava_jobs::api::run_request_counts(&pool, now).await }
        },
    );
}

/// Registers `ops`' safe-mode check (`ops.safe_mode_check`) on the worker clock: each minute it
/// turns safe mode on or off from the pushed High alerts (OPS-001, OPS-023, T487, D-3878).
fn register_safe_mode(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(askhava_ops::api::SAFE_MODE_KIND, move |pool, _task| {
        let now = clock.now();
        async move { askhava_ops::api::run_safe_mode_check(&pool, now).await }
    });
}

/// Registers `jobs`' daily timer backstop (`jobs.timer_backstop`) on the worker clock: it revives
/// a non-final job's dead or missing timer (JOB-003, JOB-006, OPS-004, PRIV-007, T366, D-2640).
fn register_timer_backstop(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(askhava_jobs::api::BACKSTOP_KIND, move |pool, _task| {
        let now = clock.now();
        async move { askhava_jobs::api::run_backstop(&pool, now).await }
    });
}

/// Registers `businesses`' daily license-map re-apply (`businesses.license_reapply`, T372,
/// BIZ-050, D-2705) and daily deliverability re-test run (`businesses.deliverability_retests`,
/// T686, BIZ-042, D-4361) on the worker clock; `worker.rs`'s `schedule_start` seeds the first and
/// its `schedule_checks` the second.
fn register_license_reapply(registry: &mut Registry, clock: Arc<dyn Clock>) {
    let retest_clock = Arc::clone(&clock);
    registry.register(askhava_businesses::api::REAPPLY_KIND, move |pool, _task| {
        let now = clock.now();
        async move { askhava_businesses::api::run_reapply(&pool, now).await }
    });
    registry.register(askhava_businesses::api::RETEST_KIND, move |pool, _task| {
        let now = retest_clock.now();
        async move { askhava_businesses::api::run_retests(&pool, now).await }
    });
}

/// `businesses`' active ROC businesses with their checked numbers, for the daily list run's
/// lookups (LIC-039, D-2704; licensing may not call `businesses`).
struct ActiveRoc;

impl askhava_licensing::api::ActiveLicenses for ActiveRoc {
    async fn active_after(
        &self,
        conn: &mut sqlx::PgConnection,
        after: Option<Uuid>,
        limit: u32,
    ) -> Result<Vec<(Uuid, String)>, askhava_licensing::api::ImportError> {
        askhava_businesses::api::active_license_numbers(conn, after, limit)
            .await
            .map_err(|_| askhava_licensing::api::ImportError::Database)
    }
}

/// Registers `licensing`'s daily ROC and city list run (`licensing.daily_lists`, T371, D-2704,
/// LIC-007, LIC-039) on the worker clock over `ASKHAVA_LICENSE_BASE_URL` with the
/// `DailyListSettings` in `pairs`; `worker.rs`'s `schedule_start` seeds it. Without the base URL
/// a run does nothing and queues no next run in dev and CI; in test and live it is a start error
/// (D-2954). With the same settings and clock it registers `businesses`' unknown-license run
/// (`businesses.license_standing`, T655, LIC-008, D-4310), which reads the database only and so
/// runs with or without the base URL; `schedule_start` seeds it too.
fn register_daily_lists(
    registry: &mut Registry,
    settings: &Settings,
    clock: Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let lists =
        askhava_licensing::api::DailyListSettings::from_pairs(pairs).map_err(io::Error::other)?;
    let source = match settings.license_base_url() {
        Some(url) => Some(LicenseLists::new(url).map_err(io::Error::other)?),
        None => match settings.environment() {
            Environment::Dev | Environment::Ci => None,
            Environment::Test | Environment::Live => {
                return Err(io::Error::other(
                    "the daily license lists need ASKHAVA_LICENSE_BASE_URL",
                ));
            }
        },
    };
    let check_clock = Arc::clone(&clock);
    registry.register(
        askhava_licensing::api::ACTIVE_CHECK_KIND,
        move |pool, task| {
            let now = check_clock.now();
            async move { askhava_businesses::api::run_active_check(&pool, &task, now).await }
        },
    );
    let standing_clock = Arc::clone(&clock);
    registry.register(
        askhava_businesses::api::STANDING_KIND,
        move |pool, _task| {
            let now = standing_clock.now();
            async move { askhava_businesses::api::run_standing(&pool, now, lists).await }
        },
    );
    let source = Arc::new(source);
    registry.register(
        askhava_licensing::api::DAILY_LISTS_KIND,
        move |pool, task| {
            let (source, now) = (Arc::clone(&source), clock.now());
            async move {
                let Some(source) = source.as_ref() else {
                    return Ok(());
                };
                let parts = (source, &ActiveRoc);
                askhava_licensing::api::run_daily_list(&pool, parts, &task, (now, lists))
                    .await
                    .map(|_| ())
            }
        },
    );
    Ok(())
}

/// Registers `businesses`' daily record resume run (`businesses.record_resume`) and its
/// per-sign-up lookup (`businesses.record_resume_one`, T690, BIZ-026, D-4361) on the worker clock
/// with the `DailyListSettings` and `ASKHAVA_BIZ_RESUME_BATCH` in `pairs`; the lookup uses
/// `ASKHAVA_LICENSE_BASE_URL`, the Twilio Verify client and the ID secret, and without the base
/// URL or Twilio (dev and CI) does nothing. `worker.rs`'s `schedule_licenses` seeds the run.
fn register_record_resume(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use askhava_businesses::api::{
        RESUME_KIND, RESUME_ONE_KIND, run_record_resume, run_resume_one,
    };
    let lists = askhava_licensing::api::DailyListSettings::from_pairs(pairs.clone())
        .map_err(io::Error::other)?;
    let batch = askhava_businesses::api::resume_batch(pairs.clone()).map_err(io::Error::other)?;
    let source = settings.license_base_url().map(LicenseLists::new);
    let source = source.transpose().map_err(io::Error::other)?;
    let verify = twilio_config(settings, pairs)?.map(|c| twilio_clients(&c).map(|(_, _, v)| v));
    let verify = verify.transpose().map_err(io::Error::other)?;
    let parts = Arc::new(source.zip(verify).map(|p| (p, id_secret.clone())));
    let run_clock = Arc::clone(clock);
    registry.register(RESUME_KIND, move |pool, task| {
        let now = run_clock.now();
        async move { run_record_resume(&pool, &task, now, (lists, batch)).await }
    });
    let clock = Arc::clone(clock);
    registry.register(RESUME_ONE_KIND, move |pool, task| {
        let (parts, clock) = (Arc::clone(&parts), Arc::clone(&clock));
        async move {
            let Some(((source, verify), secret)) = parts.as_ref() else {
                return Ok(());
            };
            run_resume_one(&pool, &task, (source, verify, secret), &*clock).await
        }
    });
    Ok(())
}

/// The production worker's whole registry (T327, D-2285): [`register_handlers`], then what only
/// the worker adds: `privacy`'s sealed photo delete over the stream's store (PRIV-009, T276),
/// `messaging`'s paused-emergency follow-up on the call list (TXT-023, T279), with the footer
/// postal setting (required in test and live) `messaging`'s business notices and charge receipts
/// ([`register_notice_senders`], T313), the hourly
/// dead-letter check ([`no_handler_alert`], OPS-004), `jobs`' daily timer backstop
/// ([`register_timer_backstop`], T366), `businesses`' daily license-map re-apply and
/// deliverability re-test run ([`register_license_reapply`], T372, T686), `licensing`'s daily ROC and city list run
/// ([`register_daily_lists`], T371), `businesses`' record resume ([`register_record_resume`], T690) and, with the Twilio settings in `pairs`
/// (required in test and live, D-1688), `messaging`'s day-31 body delete (PRIV-027), `picks`'
/// masked-line retry (CALL-001), the safety voice call ([`register_safety_call`], T330, D-3134)
/// and, with the vault keys too, `messaging`'s outbox sender
/// (`messaging.send_due`, [`outbox_sender`], T356, D-2628); with both vault keys, `intake`'s card
/// sender ([`register_card_sender`], T251); `intake`'s opt-out event
/// ([`register_opted_out_live`], T330); and `messaging`'s opt-out follow-up emails
/// ([`register_optout_followup`], T357); and the seven Stripe `payments` jobs over the same Stripe
/// client ([`payment_jobs`], T433). `worker.rs` runs it and `tests/integration/tests/task_registry.rs`
/// checks every queued kind against it (TD-OPS-36).
///
/// # Errors
///
/// A missing or bad Twilio or postal-address setting or a missing `ASKHAVA_DB_VOLUME_BYTES`
/// (`watch_checks`, T525) in test or live, a postal address that is not
/// a P.O. box or private mailbox, or a Twilio client that cannot be built, named, never its value.
pub fn worker_registry<I>(
    settings: &Settings,
    stream: offdb_stream::OffDbStream<LocalStorage>,
    (texts, confirm): (
        Option<Arc<JobTextKeys>>,
        askhava_picks::api::ConfirmSettings,
    ),
    pairs: I,
) -> io::Result<Registry>
where
    I: IntoIterator<Item = (String, String)>,
{
    let (clock, stream) = (Arc::clone(&stream.clock), Arc::new(stream));
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let (photos, id_secret) = (Arc::new(stream.storage.clone()), stream.id_secret.clone());
    let senders = notice_senders(settings, &id_secret)?;
    let mut registry = register_handlers(Arc::clone(&stream), texts, confirm);
    if let Some(senders) = senders {
        register_notice_senders(&mut registry, senders, (Arc::clone(&clock), confirm));
    }
    askhava_privacy::api::register_photo_deletes(
        &mut registry,
        Arc::clone(&photos),
        id_secret.clone(),
        Arc::clone(&clock),
    );
    register_alert_emails(&mut registry, settings, &clock, pairs.clone())?;
    register_business_handlers(&mut registry, settings, &clock, pairs.clone())?;
    register_email_due(&mut registry, settings, &clock, pairs.clone())?;
    register_paused_safety(&mut registry);
    register_alert_checks(&mut registry, settings, &stream, pairs.clone())?;
    watch_checks::register(&mut registry, settings, &clock)?;
    register_timer_backstop(&mut registry, Arc::clone(&clock));
    register_license_reapply(&mut registry, Arc::clone(&clock));
    register_daily_lists(&mut registry, settings, Arc::clone(&clock), pairs.clone())?;
    register_record_resume(&mut registry, settings, (&id_secret, &clock), pairs.clone())?;
    register_card_sender(&mut registry, settings, (&id_secret, &clock), pairs.clone())?;
    register_consent_sweep(&mut registry, settings, &clock, pairs.clone())?;
    register_opted_out_live(&mut registry, settings, &id_secret, pairs.clone())?;
    register_optout_followup(&mut registry, settings, &id_secret, pairs.clone())?;
    let hooks = stripe_hooks(settings, &pairs)?;
    let stripe = hooks.as_ref().map(|h| h.stripe.clone());
    register_held_success(&mut registry, hooks.clone());
    release_hold::register_held_release(&mut registry, hooks);
    let parts = (&id_secret, &clock);
    register_unreachable(
        &mut registry,
        settings,
        parts,
        stripe.clone(),
        pairs.clone(),
    )?;
    let detach = business_leave_routes::card_detach(settings, pairs.clone())?;
    business_leave_routes::register_detach(&mut registry, detach);
    payment_jobs::register(&mut registry, stripe, id_secret.clone(), Arc::clone(&clock));
    register_recovery(&mut registry, settings, &photos, &id_secret, &clock)?;
    register_whos_calling(&mut registry, settings, (&id_secret, &clock), pairs.clone())?;
    let twilio = (id_secret, clock, confirm, photos);
    register_twilio_handlers(&mut registry, settings, twilio, pairs)?;
    Ok(registry)
}

/// Register export and restore on the same clock as the other worker handlers.
fn register_recovery(
    registry: &mut Registry,
    settings: &Settings,
    photos: &Arc<LocalStorage>,
    id_secret: &SecretString,
    clock: &Arc<dyn Clock>,
) -> io::Result<()> {
    let export = (Arc::clone(photos), id_secret.clone(), Arc::clone(clock));
    askhava_recovery::api::register_export(registry, settings, export).map_err(io::Error::other)?;
    askhava_recovery::api::register_restore(registry, settings, Arc::clone(clock))
        .map_err(io::Error::other)
}

/// The handlers that need the Twilio settings: the inbound retry, the safety call, the two owner
/// calls (T484), `intake`'s picture texts over the photo storage `photos` (T675,
/// [`register_picture_text`]), the outbox
/// sender (with both vault keys), the body deletes and the masked-line handlers. With no Twilio
/// settings (dev and CI only) none is registered.
fn register_twilio_handlers(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock, confirm, photos): (
        SecretString,
        Arc<dyn Clock>,
        askhava_picks::api::ConfirmSettings,
        Arc<LocalStorage>,
    ),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(twilio) = twilio_config(settings, pairs.clone())? else {
        return Ok(());
    };
    register_inbound_retry(
        registry,
        settings,
        (&twilio, &id_secret, &clock),
        pairs.clone(),
    )?;
    register_safety_call(
        registry,
        settings,
        (&twilio, &id_secret, &clock),
        pairs.clone(),
    )?;
    register_owner_calls(registry, settings, (&twilio, &id_secret), pairs.clone())?;
    let (sms, _, _) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let sms = with_status_url(settings, sms);
    let pictures = (photos, &id_secret, &clock);
    register_picture_text(registry, (&twilio, sms.clone()), pictures, pairs.clone())?;
    let vaults = (
        vault_from(settings, pairs.clone())?,
        vault_from(settings, pairs.clone())?,
    );
    if let (Some(vault), Some(phones)) = vaults {
        let keys = (id_secret.clone(), vault);
        let sender = outbox_sender(settings, keys, sms.clone(), (&pairs, Arc::clone(&clock)))?;
        let waiver = PickWaiver::from_settings(settings, &id_secret);
        let gate = NoticeChecks { confirm, waiver };
        let phones = business_text_phone::BusinessTextPhone::new(phones);
        let number = business_number(settings.business_number())?;
        let sender = sender.with_business((gate, phones), number);
        askhava_messaging::api::register_send_due(registry, Arc::new(sender));
    }
    let (sms, scan_clock) = (Arc::new(sms), Arc::clone(&clock));
    askhava_messaging::api::register_body_deletes(registry, sms, id_secret, scan_clock);
    let masked = (twilio.pool().clone(), clock);
    register_masked(registry, settings, masked, pairs)?;
    Ok(())
}

/// INT-044, SEC-041, PRIV-014 (T675, D-5337, D-5459): the production
/// `intake::api::PictureSource`: the photo storage, the seal from `VAULT_KEY` (as
/// `homeowner_portal::PhotoParts::new` builds it), the ID secret, T794's
/// `picture_media::TwilioPictureMedia` and the configured Twilio account SID, from which alone
/// each media URL is rebuilt.
struct ServerPictures {
    storage: Arc<LocalStorage>,
    seal: askhava_privacy::api::PhotoSeal,
    id_secret: SecretString,
    media: picture_media::TwilioPictureMedia,
    account: String,
}

impl ServerPictures {
    /// The Twilio media URL of `tail`, exactly `{message SID}/{media SID}` (D-5459); `None` for
    /// any other shape.
    fn url(&self, tail: &str) -> Option<String> {
        let (message, media) = tail.split_once('/')?;
        let sid = |s: &str| s.len() == 34 && s.bytes().all(|b| b.is_ascii_alphanumeric());
        (sid(message) && sid(media)).then(|| {
            format!(
                "https://api.twilio.com/2010-04-01/Accounts/{}/Messages/{message}/Media/{media}",
                self.account
            )
        })
    }
}

impl askhava_intake::api::PictureSource for ServerPictures {
    /// SEC-041, INT-044: prepare over the rebuilt URL, before the intake write lock.
    async fn fetch(
        &self,
        url: &str,
        min_side: u32,
    ) -> Result<Option<askhava_privacy::api::PreparedPicture>, askhava_privacy::api::PhotoError>
    {
        use askhava_privacy::api::{PreparedPicture, prepare_picture_text};
        let Some(url) = self.url(url) else {
            return Ok(Some(PreparedPicture::declined()));
        };
        prepare_picture_text(&self.media, &url, min_side)
            .await
            .map(Some)
    }

    /// INT-044, PRIV-014: store only under intake's revalidated request lock.
    async fn store(
        &self,
        db: &mut sqlx::PgConnection,
        job: Uuid,
        prepared: askhava_privacy::api::PreparedPicture,
        at: jiff::Timestamp,
    ) -> Result<askhava_privacy::api::PhotoTaken, askhava_privacy::api::PhotoError> {
        let keys = (&self.seal, &*self.storage, &self.id_secret);
        askhava_privacy::api::store_prepared_picture(db, keys, job, prepared, at).await
    }

    /// SEC-018, PRIV-014: normal provider cleanup after the outer commit.
    async fn delete(&self, job: Uuid, url: &str) -> askhava_privacy::api::MediaState {
        use askhava_privacy::api::{MediaState, delete_picture_text};
        let Some(url) = self.url(url) else {
            return MediaState::NothingToDelete;
        };
        delete_picture_text(&self.media, &self.id_secret, (job, &url)).await
    }

    /// INT-044, SEC-018: deletes the media at Twilio, keyed on its URL.
    async fn discard(&self, url: &str) -> bool {
        use askhava_privacy::api::PictureTextMedia;
        let Some(url) = self.url(url) else {
            return false;
        };
        let key = askhava_adapters::api::IdempotencyKey::derive(
            &self.id_secret,
            "picture_text.media_discard",
            &[&url],
        );
        self.media.delete_media(&key, &url).await.is_ok()
    }
}

/// INT-044 (T675, D-5251, D-5337): `intake.picture_text` and T783's `intake.picture_delete` over
/// [`ServerPictures`]; with no `VAULT_KEY` (dev and CI only) nothing is registered.
fn register_picture_text(
    registry: &mut Registry,
    (twilio, sms): (&TwilioConfig, TwilioSms),
    (photos, id_secret, clock): (Arc<LocalStorage>, &SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(key) = vault_keys(pairs).0 else {
        return Ok(());
    };
    let seal = askhava_privacy::api::PhotoSeal::new(&key).map_err(io::Error::other)?;
    let source = ServerPictures {
        storage: photos,
        seal,
        id_secret: id_secret.clone(),
        media: picture_media::TwilioPictureMedia::new(sms),
        account: twilio.account_sid().to_owned(),
    };
    let secret = id_secret.clone();
    let keys = Arc::new(askhava_intake::api::PictureKeys { source, secret });
    let at = Arc::clone(clock);
    let deletes = Arc::clone(&keys);
    registry.register(askhava_intake::api::PICTURE_DELETE_KIND, move |_, task| {
        askhava_intake::api::run_picture_delete(Arc::clone(&deletes), task)
    });
    registry.register(askhava_intake::api::PICTURE_TEXT_KIND, move |pool, task| {
        askhava_intake::api::run_picture_text_at(pool, Arc::clone(&keys), task, at.now())
    });
    Ok(())
}

/// The OPS-035 alert address key, a secret never logged (T204, D-3882).
const ALERT_EMAIL: &str = "ASKHAVA_ALERT_EMAIL";

/// OPS-029, OPS-032, OPS-035, SEC-051 (T204, D-2207, D-3144, D-4044): `messaging`'s every-minute
/// alert push and hourly checks, and OPS-036's HELP notification email (T151), always registered. The sender is built from T469's
/// [`email_provider::email_provider`] and [`ALERT_EMAIL`], sending as `EmailTo::Business` to that
/// address; with no provider or no address in dev and Ci it is `None` and sends nothing, and a
/// missing address in test and live is an error naming the key, never its value.
fn register_alert_emails(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use askhava_messaging::api::{
        AlertEmailSender, EmailLimits, HelpSender, register_alert_emails, register_help_notices,
    };
    let address = pairs
        .iter()
        .find(|(k, v)| k == ALERT_EMAIL && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let daily = pairs
        .iter()
        .find(|(k, _)| k == "ASKHAVA_EMAIL_DAILY_LIMIT")
        .and_then(|(_, v)| v.trim().parse::<u32>().ok())
        .unwrap_or(100);
    let provider = email_provider::email_provider(settings, pairs)?;
    let sender = match (provider, address) {
        (Some(p), Some(address)) => {
            let limits = EmailLimits::new(daily, p.monthly_limit())
                .ok_or_else(|| io::Error::other("invalid ASKHAVA_EMAIL_DAILY_LIMIT"))?;
            let help = HelpSender::new(
                (p.secret().clone(), p.client().clone()),
                p.postal(),
                p.daily_limit(),
                address.clone(),
            );
            let built = AlertEmailSender::new(
                (p.secret().clone(), p.client().clone()),
                p.postal(),
                p.daily_limit(),
                (address, limits),
            );
            let help = Arc::new(help.map_err(|_| bad_postal())?);
            Some((Arc::new(built.map_err(|_| bad_postal())?), help))
        }
        (_, None) if !matches!(settings.environment(), Environment::Dev | Environment::Ci) => {
            return Err(io::Error::other(format!("missing {ALERT_EMAIL}")));
        }
        _ => None,
    };
    let (sender, help) = sender.unzip();
    register_alert_emails(registry, sender, clock);
    register_help_notices(registry, help, clock);
    Ok(())
}

/// `messaging`'s paused-emergency follow-up on the call list only (TXT-023, T279, D-2186).
fn register_paused_safety(registry: &mut Registry) {
    let safety = Arc::new(askhava_messaging::api::SafetySender::call_list_only());
    registry.register(
        askhava_messaging::api::PAUSED_SAFETY_KIND,
        move |pool, task| {
            askhava_messaging::api::run_paused_safety(pool, Arc::clone(&safety), task)
        },
    );
}

/// The handlers that open a masked line: `picks.line_retry` (`picks::api::retry_line`, D-1688,
/// T254) and, with both vault keys, `intake.address_in`'s re-release (T255, D-1739).
fn register_masked(
    registry: &mut Registry,
    settings: &Settings,
    (masked, clock): (askhava_adapters::api::MaskedPool, Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let at = Arc::clone(&clock);
    release_sink::register_address_in(registry, settings, (masked.clone(), at), pairs)?;
    registry.register(askhava_picks::api::LINE_RETRY_KIND, move |pool, task| {
        askhava_picks::api::retry_line(pool, masked.clone(), task, clock.now())
    });
    Ok(())
}

/// T330 (CON-028, CON-029, D-2288): `intake.opted_out_live_job` ([`askhava_intake::api::run_opted_out_live`]),
/// always registered, so a CANCEL's waiting picks are withdrawn; the CON-028 email's sender only
/// with the footer postal line and both vault keys (required in test and live), else none.
fn register_opted_out_live(
    registry: &mut Registry,
    settings: &Settings,
    id_secret: &SecretString,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use askhava_intake::api::{OPTED_OUT_LIVE_KIND, StillOpenSender, run_opted_out_live};
    let sender = match email_parts(settings, pairs)? {
        Some((postal, vault)) => Some(Arc::new(
            StillOpenSender::new(id_secret.clone(), postal, vault).map_err(|_| bad_postal())?,
        )),
        None => None,
    };
    registry.register(OPTED_OUT_LIVE_KIND, move |pool, task| {
        run_opted_out_live(pool, sender.clone(), task)
    });
    Ok(())
}

/// T563 (CON-022, D-3844, D-4418): `intake`'s daily consent sweep (`intake.consent_sweep`,
/// [`askhava_intake::api::run_consent_sweep_at`]) at the worker's clock, with the vault when both
/// vault keys are set (without them, dev and CI only, no phone is cleared).
fn register_consent_sweep(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let vault = vault_from(settings, pairs)?.map(Arc::new);
    let at = Arc::clone(clock);
    registry.register(
        askhava_intake::api::CONSENT_SWEEP_KIND,
        move |pool, task| {
            askhava_intake::api::run_consent_sweep_at(pool, vault.clone(), task, at.now())
        },
    );
    Ok(())
}

/// T357 (CON-016, CON-030, D-2629, D-3118): `messaging.optout_followup`
/// ([`askhava_messaging::api::run_optout_followup`]), always registered (TD-OPS-36); its
/// `OptOutEmailSender` is built from `ASKHAVA_ID_SECRET`, the footer postal line and both vault
/// keys only when all are set, else none and each run sends nothing and is done (dev and CI).
fn register_optout_followup(
    registry: &mut Registry,
    settings: &Settings,
    id_secret: &SecretString,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use askhava_messaging::api::{OPTOUT_FOLLOWUP_KIND, OptOutEmailSender, run_optout_followup};
    let sender = match email_parts(settings, pairs)? {
        Some((postal, vault)) => Some(Arc::new(
            OptOutEmailSender::new(id_secret.clone(), postal, vault).map_err(|_| bad_postal())?,
        )),
        None => None,
    };
    use askhava_messaging::api::{DELIVERY_REFRESH_KIND, run_delivery_refresh};
    use askhava_messaging::api::{SUPPRESSION_RECOVERY_KIND, run_suppression_recovery};
    registry.register(SUPPRESSION_RECOVERY_KIND, run_suppression_recovery);
    registry.register(DELIVERY_REFRESH_KIND, run_delivery_refresh);
    registry.register(OPTOUT_FOLLOWUP_KIND, move |pool, task| {
        run_optout_followup(pool, sender.clone(), task)
    });
    Ok(())
}

/// The footer postal line with its mailbox kind (a P.O. box when it reads as one, else a private
/// mailbox) and the vault, for the opt-out emails' senders (CON-028, CON-030, D-3463); `None`
/// unless `ASKHAVA_POSTAL_ADDRESS` and both vault keys are set.
fn email_parts(
    settings: &Settings,
    pairs: Vec<(String, String)>,
) -> io::Result<Option<((&str, askhava_messaging::api::MailboxKind), Vault)>> {
    use askhava_messaging::api::{MailboxKind, PostalAddress};
    let vault = vault_from(settings, pairs)?;
    Ok(match (settings.postal_address(), vault) {
        (Ok(postal), Some(vault)) => {
            let kind = match PostalAddress::new(postal, MailboxKind::PoBox) {
                Ok(_) => MailboxKind::PoBox,
                Err(_) => MailboxKind::PrivateMailbox,
            };
            Some(((postal, kind), vault))
        }
        _ => None,
    })
}

/// The start error for a postal line a sender refuses, naming the key, never its value.
fn bad_postal() -> io::Error {
    io::Error::other("setting ASKHAVA_POSTAL_ADDRESS has an invalid value")
}

/// T281 (FEE-022, FEE-052, TXT-030, D-1845, D-3490): `picks.unreachable_step`,
/// `picks.fraud_warning` and T314's `picks.dispute_opened` (FEE-050, D-2204), always registered, over `picks::api::StepParts`: the worker's Stripe client
/// ([`stripe_client`]: unset in dev and CI, required in test and live), `ID_SECRET`, the vault and the footer postal line when set; a step
/// that needs a missing part fails and is retried, then dead-lettered with its alert.
fn register_unreachable(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    stripe: Option<askhava_adapters::api::StripePayments>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use askhava_messaging::api::{MailboxKind, PostalAddress};
    use askhava_picks::api::{StepParts, run_dispute_opened, run_fraud_warning};
    let postal = settings.postal_address().ok().and_then(|line| {
        PostalAddress::new(line, MailboxKind::PoBox)
            .or_else(|_| PostalAddress::new(line, MailboxKind::PrivateMailbox))
            .ok()
    });
    register_missed_cards(registry, (id_secret, clock), postal.clone());
    register_open_cards(registry, (id_secret, clock), postal.clone());
    let parts = Arc::new(StepParts {
        stripe,
        secret: id_secret.clone(),
        vault: vault_from(settings, pairs)?,
        postal,
    });
    register_unreachable_step(registry, Arc::clone(&parts), Arc::clone(clock));
    let (dispute_parts, dispute_clock) = (Arc::clone(&parts), Arc::clone(clock));
    registry.register(
        askhava_payments::api::DISPUTE_OPENED_KIND,
        move |pool, task| {
            run_dispute_opened(pool, Arc::clone(&dispute_parts), task, dispute_clock.now())
        },
    );
    let fraud_clock = Arc::clone(clock);
    registry.register(
        askhava_payments::api::FRAUD_WARNING_KIND,
        move |pool, task| run_fraud_warning(pool, Arc::clone(&parts), task, fraud_clock.now()),
    );
    Ok(())
}

/// T590 (TXT-030, TXT-039, D-4052 item B22): `picks.unreachable_step` through
/// `picks::api::run_unreachable_step_consented` with [`job_language`], so the missed-call text and
/// its email copy go in her request's language, and (T693, CON-005, D-6926) [`job_sms`], so a
/// request without its own `sms` consent record gets no missed-call text.
fn register_unreachable_step(
    registry: &mut Registry,
    parts: Arc<askhava_picks::api::StepParts<askhava_adapters::api::StripePayments>>,
    clock: Arc<dyn Clock>,
) {
    registry.register(
        askhava_picks::api::UNREACHABLE_STEP_KIND,
        move |pool, task| {
            let parts = Arc::clone(&parts);
            askhava_picks::api::run_unreachable_step_consented(
                pool,
                parts,
                (job_language, job_sms),
                task,
                clock.now(),
            )
        },
    );
}

/// T685 (BIZ-044, OPS-038, D-4361, D-7247): `picks.missed_cards_email`, the daily run that on
/// the first of the month queues the missed-cards email to each due owner, always registered, at
/// the worker clock's now, with D-1994's settings; its inbox-steps link is the business help page
/// (`portals::api::GET_HELP_ROUTE`) and its backup link the address page
/// (`portals::api::ADDRESS_CHANGE_ROUTE`). Without the footer postal line a run queues only the
/// next one.
fn register_missed_cards(
    registry: &mut Registry,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    postal: Option<askhava_messaging::api::PostalAddress>,
) {
    use askhava_messaging::api::{MissedSettings, OnDomain};
    use askhava_picks::api::{MISSED_CARDS_EMAIL_KIND, MissedCardsParts, run_missed_cards_email};
    use askhava_portals::api::{ADDRESS_CHANGE_ROUTE, GET_HELP_ROUTE};
    let parts = Arc::new(MissedCardsParts {
        secret: id_secret.clone(),
        postal,
        settings: MissedSettings::default(),
        fix_link: OnDomain(GET_HELP_ROUTE).to_string(),
        backup_link: OnDomain(ADDRESS_CHANGE_ROUTE).to_string(),
    });
    let clock = Arc::clone(clock);
    registry.register(MISSED_CARDS_EMAIL_KIND, move |pool, task| {
        run_missed_cards_email(pool, Arc::clone(&parts), task, clock.now())
    });
}

/// T684 (CARD-022, BIZ-038, OPS-038, D-4361, D-5017): `picks.open_cards_email`, the hourly
/// open-cards email run at the worker clock's now, always registered; without the footer postal
/// line (dev and CI) a run queues only the next one.
fn register_open_cards(
    registry: &mut Registry,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    postal: Option<askhava_messaging::api::PostalAddress>,
) {
    use askhava_picks::api::{OPEN_CARDS_EMAIL_KIND, OpenCardsParts, run_open_cards_email};
    let parts = Arc::new(OpenCardsParts {
        secret: id_secret.clone(),
        postal,
        links: PortalDigestLinks,
    });
    let clock = Arc::clone(clock);
    registry.register(OPEN_CARDS_EMAIL_KIND, move |pool, task| {
        run_open_cards_email(pool, Arc::clone(&parts), task, clock.now())
    });
}

/// The open-cards email's signed Quote and Confirm links (BIZ-038, SEC-025, T684, D-5017):
/// `portals::api::mint_action_link`'s, each for one person and one job or pick, working only
/// until that card's quote window or that pick's Confirm window ends.
struct PortalDigestLinks;

impl askhava_picks::api::OpenCardsLinks for PortalDigestLinks {
    async fn link(
        &self,
        db: &mut sqlx::PgConnection,
        (business, member): (Uuid, Uuid),
        to: askhava_picks::api::DigestLink,
        now_ends: (jiff::Timestamp, jiff::Timestamp),
    ) -> Result<SecretString, askhava_core::api::HandlerError> {
        use askhava_picks::api::DigestLink;
        use askhava_portals::api::{ActionKind, ActionTarget, mint_action_link};
        let (kind, object) = match to {
            DigestLink::Quote(job) => (ActionKind::Quote, job),
            DigestLink::Confirm(pick) => (ActionKind::Confirm, pick),
        };
        let target = ActionTarget {
            kind,
            object,
            member,
            business,
        };
        mint_action_link(db, target, None, now_ends)
            .await
            .map_err(|_| askhava_core::api::HandlerError("the email link could not be made"))
    }
}

/// The worker's one Stripe client, the Stripe webhook's ([`stripe_hooks`]); `None` in dev and CI
/// without the webhook secret.
///
/// # Errors
/// A missing or bad Stripe setting in test or live, named, never its value.
fn stripe_client(
    settings: &Settings,
    pairs: &[(String, String)],
) -> io::Result<Option<askhava_adapters::api::StripePayments>> {
    Ok(stripe_hooks(settings, pairs)?.map(|h| h.stripe.clone()))
}

/// `server replay <plain-dump-file> <export-object-name> <backup-time>` (T206; OPS-013, OPS-018,
/// OPS-019; D-3889, D-4932): restores the operator's already-decrypted `pg_dump -Fc` file into the
/// fresh database behind `ASKHAVA_MIGRATION_DATABASE_URL` and replays there from Twilio's sent log
/// and Stripe's charge list (`recovery::api::run_drill`), waiting while a vendor is unreachable,
/// then prints the counts. The object is fetched and `age -d` run by the operator, with the key
/// off this host (PRIV-024, PRIV-029). `backup-time` is the export's RFC 3339 instant.
///
/// # Errors
///
/// A wrong argument, a missing Twilio, Stripe, vault or homeowner-number setting (named, never a
/// value), or the drill's own error.
pub async fn replay_drill(
    settings: &Settings,
    pairs: Vec<(String, String)>,
    args: &[String],
) -> io::Result<()> {
    use askhava_messaging::api::{LaunchChannel, Line, Lines};
    use askhava_recovery::api::{Drill, ReplaySources, Retry, run_drill};
    let usage = "usage: server replay <plain-dump-file> <export-object-name> <backup-time>";
    let [dump, object, since] = args else {
        return Err(io::Error::other(usage));
    };
    let charges_since: jiff::Timestamp = since.parse().map_err(|_| io::Error::other(usage))?;
    let url = settings
        .migration_database_url()
        .map_err(io::Error::other)?;
    let missing = |what: &str| io::Error::other(format!("server replay needs the {what} settings"));
    let twilio = twilio_config(settings, pairs.clone())?.ok_or_else(|| missing("Twilio"))?;
    let (sms, _, _) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let stripe = stripe_hooks(settings, &pairs)?.ok_or_else(|| missing("Stripe"))?;
    let number = homeowner_number(settings, &pairs)?;
    let from = ReplaySources {
        sms: &sms,
        stripe: &stripe.stripe,
        vault: &vault_from(settings, pairs)?.ok_or_else(|| missing("vault"))?,
        lines: &Lines {
            homeowner: Line::at_launch(LaunchChannel::Sms, number),
            business: Line::at_launch(LaunchChannel::Sms, None),
        },
        charges_since,
        retry: Retry::STANDARD,
    };
    let drill = Drill::new(dump.into(), object, url.clone(), Retry::STANDARD);
    let drill = drill.map_err(io::Error::other)?;
    let done = run_drill(&drill, &from, jiff::Timestamp::now()).await;
    let done = done.map_err(io::Error::other)?;
    let replay = done.replay;
    let out = format!(
        "Drill recorded after {} replay round(s): {} texts marked sent, {} left to send, \
         {} charges booked, {} already booked (any an earlier round booked are counted here), \
         {} listed for Casey\n",
        done.rounds,
        replay.texts_marked,
        replay.texts_unsent,
        replay.charges_booked,
        replay.charges_already,
        replay.items.len()
    );
    io::Write::write_all(&mut io::stdout(), out.as_bytes())
}

/// The worker's Stripe webhook state (`release_sink::stripe_webhook`, read when
/// [`stripe_wanted`]): its one Stripe client, shared by `picks`' steps and [`payment_jobs`]
/// (D-3118, D-3134, T433), and the held-release task's client, account and releaser (T408,
/// D-3144); `None` in dev and CI without the webhook secret.
///
/// # Errors
/// A missing or bad Stripe setting in test or live, named, never its value.
fn stripe_hooks(
    settings: &Settings,
    pairs: &[(String, String)],
) -> io::Result<Option<release_sink::StripeHooks>> {
    use secrecy::ExposeSecret;
    if !stripe_wanted(settings, pairs) {
        return Ok(None);
    }
    let lazy = PgPool::connect_lazy(settings.database_url().expose_secret())
        .map_err(|_| io::Error::other("setting ASKHAVA_DATABASE_URL has an invalid value"))?;
    release_sink::stripe_webhook(settings, lazy, pairs.to_vec())
}

/// Whether the Stripe webhook's settings are read for the worker: in test and live always (they
/// are required there), elsewhere only when its signing secret is set.
fn stripe_wanted(settings: &Settings, pairs: &[(String, String)]) -> bool {
    let set = pairs
        .iter()
        .any(|(k, v)| k == release_sink::WEBHOOK_SECRET && !v.trim().is_empty());
    set || matches!(
        settings.environment(),
        Environment::Test | Environment::Live
    )
}

/// What the `calls.safety_call` handler dials with (CALL-019, CALL-022, D-3134): the Twilio voice
/// client and masked pool of the Twilio settings, `ASKHAVA_MAIN_NUMBER`, the `ID_SECRET`, the
/// public base URL, the vault (both vault keys) and the worker clock; none of it is read while
/// the stored switch is off.
struct SafetyParts {
    voice: askhava_adapters::api::TwilioVoice,
    pool: askhava_adapters::api::MaskedPool,
    main: Option<String>,
    secret: SecretString,
    public_base: Option<String>,
    vault: Option<Vault>,
    clock: Arc<dyn Clock>,
}

const SAFETY_FAILED: askhava_core::api::HandlerError =
    askhava_core::api::HandlerError("the safety call step failed");

/// The `calls.safety_call` handler (CALL-019, CALL-022, D-1705, D-3134, D-3890): reads the stored
/// owner-portal switch first (`calls::api::safety_switch`, on every run, so a change after start
/// is honoured by the next task, T407); off (the default) or with no main number set, no call is
/// placed and the task completes. On, it dials from the first pool number that is not the main
/// number through `calls::api::place_safety_call`, which re-checks the switch, the 30 minutes,
/// the calling number and the suppression list and dials at most once per alert; a missing
/// public base URL or vault, or no pool number other than the main number, fails the task, never
/// dials.
async fn run_safety_call(
    pool: PgPool,
    parts: Arc<SafetyParts>,
    task: askhava_core::api::Claimed,
) -> Result<(), askhava_core::api::HandlerError> {
    use askhava_calls::api::{SafetyCall, SafetyDialer, place_safety_call, safety_switch};
    let call = SafetyCall::from_payload(&task.payload).ok_or(askhava_core::api::HandlerError(
        "safety call payload is malformed",
    ))?;
    let mut db = pool.acquire().await.map_err(|_| SAFETY_FAILED)?;
    let switch = safety_switch(&mut db).await.map_err(|_| SAFETY_FAILED)?;
    drop(db);
    let p = &*parts;
    let (true, Some(main)) = (switch.is_on(), &p.main) else {
        return Ok(());
    };
    let (Some(public_base), Some(vault)) = (&p.public_base, &p.vault) else {
        return Err(SAFETY_FAILED);
    };
    let numbers = p.pool.numbers();
    let from = numbers
        .iter()
        .find(|n| n.as_str() != main)
        .ok_or(SAFETY_FAILED)?;
    let dialer = SafetyDialer {
        voice: &p.voice,
        from,
        main,
        switch,
        secret: &p.secret,
        public_base,
    };
    place_safety_call(&pool, vault, &dialer, &call, p.clock.as_ref())
        .await
        .map(|_| ())
        .map_err(|_| SAFETY_FAILED)
}

/// What both owner calls dial with (OPS-028, OPS-035, D-3890): the Twilio voice client, the first
/// pool number that is not the main number, `ASKHAVA_OWNER_PHONE`, the `ID_SECRET`, the public base
/// URL and the vault (the bridge's read of her phone).
struct OwnerCallParts {
    voice: askhava_adapters::api::TwilioVoice,
    from: Option<askhava_adapters::api::PoolNumber>,
    owner_phone: Option<SecretString>,
    secret: SecretString,
    public_base: Option<String>,
    vault: Option<Vault>,
}

impl OwnerCallParts {
    /// The dialer, or `None` (fail closed, nothing dialled) when Casey's phone, a pool number
    /// other than the main number or the public base URL is missing.
    fn dialer(
        &self,
    ) -> Option<askhava_calls::api::OwnerDialer<'_, askhava_adapters::api::TwilioVoice>> {
        Some(askhava_calls::api::OwnerDialer {
            voice: &self.voice,
            secret: &self.secret,
            owner_phone: self.owner_phone.as_ref()?,
            from: self.from.as_ref()?,
            public_base: self.public_base.as_deref()?,
        })
    }
}

const OWNER_CALL_FAILED: askhava_core::api::HandlerError =
    askhava_core::api::HandlerError("the owner call step failed");

/// T484 (OPS-028, OPS-035, D-3880, D-3890): registers `calls.owner_alert_call` (T204 queues it per
/// critical alert) and `calls.owner_bridge` (the owner portal's press) beside the safety call. In
/// test and live the dialer must be complete. In dev and CI both handlers register
/// but a run without a known alternate, owner phone or callback origin dials nothing.
fn register_owner_calls(
    registry: &mut Registry,
    settings: &Settings,
    (twilio, id_secret): (&TwilioConfig, &SecretString),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let owner_phone = settings.owner_phone().cloned();
    let from = settings
        .main_number()
        .and_then(|main| twilio.pool().numbers().iter().find(|n| n.as_str() != main));
    if matches!(
        settings.environment(),
        Environment::Test | Environment::Live
    ) {
        require_owner_dialer(settings, from.is_some())?;
    }
    let (_, voice, _) = twilio_clients(twilio).map_err(io::Error::other)?;
    let parts = Arc::new(OwnerCallParts {
        voice,
        from: from.cloned(),
        owner_phone,
        secret: id_secret.clone(),
        public_base: settings.public_base_url().map(str::to_owned),
        vault: vault_from(settings, pairs)?,
    });
    let bridge = Arc::clone(&parts);
    registry.register(
        askhava_messaging::api::OWNER_ALERT_CALL_KIND,
        move |pool, task| run_owner_alert_call(pool, Arc::clone(&parts), task),
    );
    registry.register(askhava_calls::api::OWNER_BRIDGE_KIND, move |pool, task| {
        run_owner_bridge(pool, Arc::clone(&bridge), task)
    });
    Ok(())
}

/// A task payload's ID field `key`.
fn payload_id(task: &askhava_core::api::Claimed, key: &str) -> Option<Uuid> {
    task.payload.get(key)?.as_str()?.parse().ok()
}

/// OPS-035 (D-3890): the job number of `contact`'s newest job (the highest number), `None` when she
/// has none or no contact is known.
async fn newest_job_number(
    db: &mut sqlx::PgConnection,
    contact: Option<Uuid>,
) -> Result<Option<i64>, askhava_core::api::HandlerError> {
    let Some(contact) = contact else {
        return Ok(None);
    };
    let jobs = askhava_intake::api::jobs_of_contact(db, contact)
        .await
        .map_err(|_| OWNER_CALL_FAILED)?;
    let mut newest = None;
    for job in jobs {
        let number = askhava_jobs::api::job_number(db, job)
            .await
            .map_err(|_| OWNER_CALL_FAILED)?;
        newest = newest.max(Some(number));
    }
    Ok(newest)
}

/// `calls.owner_alert_call` (OPS-035, D-3880, D-3890): one say-only call to Casey naming the alert
/// kind and her newest job number, at any hour and whatever the texting number's state; the call
/// is keyed by the alert, so a rerun is the provider's same call. No owner phone: fails, no dial.
async fn run_owner_alert_call(
    pool: PgPool,
    parts: Arc<OwnerCallParts>,
    task: askhava_core::api::Claimed,
) -> Result<(), askhava_core::api::HandlerError> {
    let alert = payload_id(&task, "alert").ok_or(OWNER_CALL_FAILED)?;
    let dialer = parts.dialer().ok_or(OWNER_CALL_FAILED)?;
    let mut db = pool.acquire().await.map_err(|_| OWNER_CALL_FAILED)?;
    let facts = askhava_calls::api::alert_facts(&mut db, alert).await;
    let (kind, contact) = facts.ok().flatten().ok_or(OWNER_CALL_FAILED)?;
    let job = newest_job_number(&mut db, contact).await?;
    drop(db);
    askhava_calls::api::place_owner_alert_call(&dialer, alert, (&kind, job))
        .await
        .map(drop)
        .map_err(|_| OWNER_CALL_FAILED)
}

/// `calls.owner_bridge` (OPS-028, D-3753, D-3890): one press of "Call from the" brand "number":
/// rings Casey and bridges him to the alert's homeowner with the INT-004 words read first, keyed
/// by alert and press. No owner phone, vault or known contact: fails, no dial.
async fn run_owner_bridge(
    pool: PgPool,
    parts: Arc<OwnerCallParts>,
    task: askhava_core::api::Claimed,
) -> Result<(), askhava_core::api::HandlerError> {
    let ids = payload_id(&task, "alert").zip(payload_id(&task, "press"));
    let (alert, press) = ids.ok_or(OWNER_CALL_FAILED)?;
    let (Some(dialer), Some(vault)) = (parts.dialer(), parts.vault.as_ref()) else {
        return Err(OWNER_CALL_FAILED);
    };
    let words = askhava_messaging::api::render(
        askhava_intake::api::rules::SAFETY_TEMPLATE,
        askhava_messaging::api::Language::En,
        false,
        &[],
    )
    .map_err(|_| OWNER_CALL_FAILED)?;
    let mut db = pool.acquire().await.map_err(|_| OWNER_CALL_FAILED)?;
    let facts = askhava_calls::api::alert_facts(&mut db, alert).await;
    let (_, contact) = facts.ok().flatten().ok_or(OWNER_CALL_FAILED)?;
    drop(db);
    let ids = (alert, press, contact.ok_or(OWNER_CALL_FAILED)?);
    askhava_calls::api::bridge_owner(&pool, vault, &dialer, ids, &words.body)
        .await
        .map(drop)
        .map_err(|_| OWNER_CALL_FAILED)
}

/// T590 (TXT-039, D-4052 item B22): the `calls::api::JobLanguage` the call texts read her language
/// through: `intake::api::job_language` (Spanish only for a Spanish request with Spanish
/// conversations on); `None` on a failed read, which the texts send in English.
fn job_language(
    db: &mut sqlx::PgConnection,
    job: Uuid,
) -> std::pin::Pin<
    Box<dyn std::future::Future<Output = Option<askhava_messaging::api::Language>> + Send + '_>,
> {
    Box::pin(async move { askhava_intake::api::job_language(db, job).await.ok() })
}

/// T693 (CON-005, CON-021, D-5848, D-6926): the `calls::api::JobSms` the call texts read her
/// consent through: `intake::api::job_sms_consented` (the request's own `sms` record); `None` on
/// a failed read, which fails the task (fail closed).
fn job_sms(
    db: &mut sqlx::PgConnection,
    job: Uuid,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<bool>> + Send + '_>> {
    Box::pin(async move { askhava_intake::api::job_sms_consented(db, job).await.ok() })
}

/// T318 (TXT-027, QH-004, D-1687): with both vault keys, `calls.whos_calling`
/// (`calls::api::run_whos_calling_consented`, T590: in her request's language through
/// [`job_language`]; T693: only for a request with its own `sms` record through [`job_sms`])
/// with the `ID_SECRET` as outbox key and the vault for her send window; without them (dev and
/// CI) nothing is registered and the tasks wait, as `vault_from` allows.
fn register_whos_calling(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(vault) = vault_from(settings, pairs)? else {
        return Ok(());
    };
    let keys = Arc::new((vault, id_secret.clone()));
    let clock = Arc::clone(clock);
    registry.register(askhava_calls::api::WHOS_CALLING_KIND, move |pool, task| {
        let (keys, now) = (Arc::clone(&keys), clock.now());
        async move {
            let keys_ref = (&keys.0, &keys.1);
            use askhava_calls::api::{CallRelease, JobLanguage, JobSms};
            let sources: (JobLanguage, JobSms, CallRelease) =
                (job_language, job_sms, |db, call| {
                    Box::pin(askhava_picks::api::calling_release(db, call))
                });
            askhava_calls::api::run_whos_calling_consented(pool, keys_ref, sources, task, now).await
        }
    });
    Ok(())
}

/// T330 (CALL-019, CALL-022, D-2288, D-3134): registers `calls.safety_call` inside the Twilio
/// settings branch, over the same settings as `picks.line_retry`, with [`SafetyParts`] built once;
/// the switch is not captured (`calls::api::safety_switch` is read on each run, T407). T571
/// (CON-035, D-4051): beside it `calls.safety_key_retry` over the same parts' vault and clock.
fn register_safety_call(
    registry: &mut Registry,
    settings: &Settings,
    (twilio, id_secret, clock): (&TwilioConfig, &SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let (_, voice, _) = twilio_clients(twilio).map_err(io::Error::other)?;
    let parts = Arc::new(SafetyParts {
        voice,
        pool: twilio.pool().clone(),
        main: settings.main_number().map(str::to_owned),
        secret: id_secret.clone(),
        public_base: settings.public_base_url().map(str::to_owned),
        vault: vault_from(settings, pairs)?,
        clock: Arc::clone(clock),
    });
    let retry = Arc::clone(&parts);
    registry.register(askhava_calls::api::SAFETY_CALL_KIND, move |pool, task| {
        run_safety_call(pool, Arc::clone(&parts), task)
    });
    registry.register(
        askhava_calls::api::SAFETY_KEY_RETRY_KIND,
        move |pool, task| {
            let parts = Arc::clone(&retry);
            async move {
                let now = parts.clock.now();
                askhava_calls::api::run_safety_key_retry(pool, parts.vault.as_ref(), task, now)
                    .await
            }
        },
    );
    Ok(())
}

/// T251 (D-3180; CARD-025, INT-029, TXT-032): with both vault keys, `intake`'s card sender on
/// `intake.cards_approved` and `intake.emergency_released`, with the `ID_SECRET` as outbox key and
/// the vault for the cards-out text's send window, on the worker clock (PICK-001, D-4196);
/// without them (dev and CI) nothing is registered and the events wait, as `vault_from` allows.
fn register_card_sender(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(vault) = vault_from(settings, pairs)? else {
        return Ok(());
    };
    let number = business_number(settings.business_number())?;
    let keys = askhava_intake::api::CardsOutKeys::new(id_secret.clone(), vault);
    let keys = Arc::new(keys.with_business_number(number));
    let (approved, at) = (Arc::clone(&keys), Arc::clone(clock));
    registry.register(
        askhava_intake::api::CARDS_APPROVED_KIND,
        move |pool, task| {
            askhava_intake::api::run_cards_approved_at(pool, Arc::clone(&approved), task, at.now())
        },
    );
    let at = Arc::clone(clock);
    registry.register(
        askhava_intake::api::EMERGENCY_RELEASED_KIND,
        move |pool, task| {
            askhava_intake::api::run_emergency_released_at(pool, Arc::clone(&keys), task, at.now())
        },
    );
    Ok(())
}

/// T377 (D-2761; TXT-013, SEC-016): the texting client asking Twilio for status callbacks at
/// `ASKHAVA_PUBLIC_BASE_URL` plus [`inbound_text::STATUS_PATH`], the URL the status route
/// rebuilds to check the signature; without a public base URL (dev and CI without webhooks) it
/// asks for none.
fn with_status_url(settings: &Settings, sms: TwilioSms) -> TwilioSms {
    match settings.public_base_url() {
        Some(base) => sms.with_status_callback(format!("{base}{}", inbound_text::STATUS_PATH)),
        None => sms,
    }
}

/// T336 (D-2307, D-3137, D-3173): registers `messaging.inbound_retry` over the Twilio Messages
/// reader and the vault from both vault keys in `pairs`, with the worker's `ID_SECRET` and clock.
/// Without both vault keys it registers nothing in dev and CI (as before T336) and is an error in
/// test and live.
fn register_inbound_retry(
    registry: &mut Registry,
    settings: &Settings,
    (twilio, id_secret, clock): (&TwilioConfig, &SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let (Some(seal), Some(index)) = vault_keys(pairs) else {
        return match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(()),
            Environment::Test | Environment::Live => Err(io::Error::other(
                "the inbound retry needs VAULT_KEY and VAULT_INDEX_KEY",
            )),
        };
    };
    let vault = Vault::new(&seal, &index, settings.database_url()).map_err(io::Error::other)?;
    let reader = TwilioMessageReader::new(twilio).map_err(io::Error::other)?;
    let keys = inbound_retry::RetryKeys {
        id_secret: id_secret.clone(),
        vault,
        intake: askhava_intake::api::rules::Settings::default(),
        clock: Arc::clone(clock),
    };
    inbound_retry::register(registry, Arc::new(reader), Arc::new(keys));
    Ok(())
}

/// The homeowner line's configured number, `ASKHAVA_HOMEOWNER_NUMBER` (TXT-022, D-2628).
const HOMEOWNER_NUMBER: &str = "ASKHAVA_HOMEOWNER_NUMBER";

/// `messaging`'s outbox sender (T356, D-2628): the `ID_SECRET` and vault, the Twilio texting
/// client, the configured homeowner number from `pairs`, the footer's postal line when set (else
/// no email copy) and the worker's clock. The number is required in test and live, as the Twilio
/// and postal settings are (D-1688, D-3095): unset there the worker refuses to start naming the
/// key, since a line with no sender texts nothing and every CON-009 confirmation would expire
/// unsent (D-3149); unset in dev and CI the line has no sender and rows wait (TXT-022). The caller
/// adds the business side (`with_business`: [`NoticeChecks`] as the CON-019 gate and
/// `business_text_phone` as the phone reader, D-4051, D-4913); its number is `None` until T526
/// passes the configured one, so business rows wait. A given-up homeowner text's call-back takes
/// its urgency from `intake` ([`IntakeUrgency`], INT-023, TXT-015, D-4052).
///
/// # Errors
///
/// A missing number in test or live, a number that is not `+1` and ten digits, or a broken
/// area-code table, named.
fn outbox_sender(
    settings: &Settings,
    keys: (SecretString, Vault),
    sms: askhava_adapters::api::TwilioSms,
    (pairs, clock): (&[(String, String)], Arc<dyn askhava_core::api::Clock>),
) -> io::Result<askhava_messaging::api::OutboxSender<askhava_adapters::api::TwilioSms>> {
    use askhava_messaging::api::{MailboxKind, OutboxSender, PostalAddress};
    let number = homeowner_number(settings, pairs)?;
    let postal = settings.postal_address().ok().and_then(|line| {
        PostalAddress::new(line, MailboxKind::PoBox)
            .or_else(|_| PostalAddress::new(line, MailboxKind::PrivateMailbox))
            .ok()
    });
    OutboxSender::new(keys, sms, (number, postal), clock)
        .map(|sender| sender.with_urgency(Arc::new(IntakeUrgency)))
        .map_err(io::Error::other)
}

/// The outbox sender's call-back urgency source (INT-023, TXT-015, D-4052):
/// `intake::api::contact_urgent`, `Urgent` when her open or latest request counts as urgent; a
/// read error is an error, so the sender holds the row for its retry.
struct IntakeUrgency;

impl askhava_messaging::api::UrgencySource for IntakeUrgency {
    fn urgency<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        contact: Uuid,
        now: jiff::Timestamp,
    ) -> askhava_messaging::api::UrgencyRead<'a> {
        use askhava_messaging::api::{OutboxError, Urgency};
        Box::pin(async move {
            match askhava_intake::api::contact_urgent(conn, contact, now).await {
                Ok(true) => Ok(Urgency::Urgent),
                Ok(false) => Ok(Urgency::NoRush),
                Err(_) => Err(OutboxError::Database),
            }
        })
    }
}

/// TXT-035, D-3881, D-3882 (T526): the business line's own sending number from the trimmed
/// `ASKHAVA_BUSINESS_NUMBER` value `raw` (`Settings::business_number`, or the sign-up's pairs);
/// `None` when unset in every environment, and business texting then counts as off.
///
/// # Errors
///
/// A value that is not `+1` and ten digits, naming the key, never the value.
pub fn business_number(
    raw: Option<&str>,
) -> io::Result<Option<askhava_messaging::api::SendingNumber>> {
    raw.map(|raw| askhava_messaging::api::SendingNumber::parse(raw.trim()))
        .transpose()
        .map_err(|_| io::Error::other("setting ASKHAVA_BUSINESS_NUMBER has an invalid value"))
}

/// `ASKHAVA_HOMEOWNER_NUMBER` from `pairs` (the last one wins): `None` when unset in dev and CI,
/// an error naming the key when unset in test and live (D-3149) or not `+1` and ten digits. The
/// sender, the drill and the home pages' texting number (T725, WEB-017, D-4709) read it here.
///
/// # Errors
///
/// The missing or invalid setting, named, never its value.
pub fn homeowner_number(
    settings: &Settings,
    pairs: &[(String, String)],
) -> io::Result<Option<askhava_messaging::api::SendingNumber>> {
    use askhava_messaging::api::SendingNumber;
    match pairs.iter().rev().find(|(k, _)| k == HOMEOWNER_NUMBER) {
        Some((_, raw)) => SendingNumber::parse(raw.trim())
            .map(Some)
            .map_err(|_| io::Error::other("setting ASKHAVA_HOMEOWNER_NUMBER has an invalid value")),
        None => match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(None),
            Environment::Test | Environment::Live => Err(io::Error::other(
                "missing required setting ASKHAVA_HOMEOWNER_NUMBER",
            )),
        },
    }
}

/// The Twilio settings the masked-line retry (its pool, CALL-001, CALL-017, D-1688) and the day-31
/// body delete (PRIV-027) use; without them `None` in dev and CI (no handler, so those tasks wait)
/// and an error in the test and live projects.
fn twilio_config<I>(settings: &Settings, pairs: I) -> io::Result<Option<TwilioConfig>>
where
    I: IntoIterator<Item = (String, String)>,
{
    match TwilioConfig::from_settings(settings, pairs) {
        Ok(config) => Ok(Some(config)),
        Err(error) => match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(None),
            Environment::Test | Environment::Live => Err(io::Error::other(error)),
        },
    }
}

/// The composition's send-time checks for a business notice (D-1715, D-1760, D-1828): CON-019's
/// `businesses::api::may_text` read at the send ([`notice_may_text`]), PICK-019's "Accept by" from
/// `picks::api::notice_sent` with the worker's Confirm window ([`accept_by`]), and the pick email
/// ([`pick_email`]); a pick that moved on sends no pick notice, while a failed consent or pick
/// email read is an error, never a refusal or "no email"; the task fails for the queue to retry (D-7403, D-7412).
struct NoticeChecks {
    confirm: askhava_picks::api::ConfirmSettings,
    waiver: PickWaiver,
}

/// PICK-019, PICK-044, D-1503, D-1828, D-7403 (L-1477): the pick notice's "Accept by" from
/// `notice_sent`'s answer for a send at `now`. A started window gives its end; `Ok(None)` is an
/// emergency job, whose notice still goes, with `now` plus PICK-044's 60 clock minutes
/// (`WindowRules::emergency_minutes`); only [`PicksError::MovedOn`] is a pick that moved on
/// (`Ok(None)`: nothing sent); any other error is [`EmailError::Database`], so the notice task fails
/// and is tried again rather than dropped.
///
/// # Errors
/// [`EmailError::Database`] for a failed read or write of the pick or its job.
///
/// [`PicksError::MovedOn`]: askhava_picks::api::PicksError::MovedOn
/// [`EmailError::Database`]: askhava_messaging::api::EmailError::Database
fn accept_by(
    sent: Result<Option<jiff::Timestamp>, askhava_picks::api::PicksError>,
    now: jiff::Timestamp,
) -> Result<Option<jiff::Timestamp>, askhava_messaging::api::EmailError> {
    use askhava_messaging::api::EmailError;
    use askhava_picks::api::{PicksError, WindowRules};
    let emergency = jiff::SignedDuration::from_mins(WindowRules::default().emergency_minutes);
    match sent {
        Ok(Some(due)) => Ok(Some(due)),
        Ok(None) => now
            .checked_add(emergency)
            .map(Some)
            .map_err(|_| EmailError::Database),
        Err(PicksError::MovedOn) => Ok(None),
        Err(_) => Err(EmailError::Database),
    }
}

/// What the pick email's fee check runs `portals::api::decide_at_confirm` with (FEE-010, PICK-037,
/// D-3813, D-6682): `ASKHAVA_ID_SECRET` and the launch setting (`None`: no launch window, so no
/// free first win, as at Confirm).
#[derive(Clone)]
pub struct PickWaiver {
    /// The entity-key secret Confirm's waiver check uses.
    pub secret: SecretString,
    /// `ASKHAVA_LAUNCH_DATE`.
    pub launch: Option<jiff::Timestamp>,
}

impl PickWaiver {
    /// The worker's waiver settings: `id_secret` and `settings`' launch date.
    #[must_use]
    pub fn from_settings(settings: &Settings, id_secret: &SecretString) -> Self {
        Self {
            secret: id_secret.clone(),
            launch: settings.launch_date(),
        }
    }
}

impl askhava_messaging::api::SendChecks for NoticeChecks {
    async fn may_text(
        &self,
        conn: &mut sqlx::PgConnection,
        business: Uuid,
        phone: Uuid,
    ) -> Result<bool, askhava_messaging::api::EmailError> {
        notice_may_text(conn, business, phone).await
    }

    async fn accept_by(
        &self,
        conn: &mut sqlx::PgConnection,
        pick: Uuid,
        now: jiff::Timestamp,
    ) -> Result<Option<jiff::Timestamp>, askhava_messaging::api::EmailError> {
        accept_by(
            askhava_picks::api::notice_sent(conn, pick, now, self.confirm).await,
            now,
        )
    }

    async fn pick_email(
        &self,
        conn: &mut sqlx::PgConnection,
        ask: askhava_messaging::api::PickEmailAsk,
    ) -> Result<Option<askhava_messaging::api::PickEmail>, askhava_messaging::api::EmailError> {
        pick_email(conn, ask, &self.waiver).await
    }
}

/// CON-019, D-7412 (L-1476, L-2088): whether a business notice may text `phone` of `business`
/// now, by `businesses::api::may_text`. A consent that could not be read is
/// [`EmailError::Database`](askhava_messaging::api::EmailError::Database), never a refusal: the
/// notice task fails for the queue to retry and a queued text is held, not expired or swapped for
/// an email.
///
/// # Errors
/// [`EmailError::Database`](askhava_messaging::api::EmailError::Database) for a failed read.
pub async fn notice_may_text(
    conn: &mut sqlx::PgConnection,
    business: Uuid,
    phone: Uuid,
) -> Result<bool, askhava_messaging::api::EmailError> {
    askhava_businesses::api::may_text(conn, business, phone)
        .await
        .map_err(|_| askhava_messaging::api::EmailError::Database)
}

/// A failed read behind the pick email (D-7412): the notice task fails and is tried again.
const PICK_EMAIL_UNREAD: askhava_messaging::api::EmailError =
    askhava_messaging::api::EmailError::Database;

/// PICK-037, PICK-021, BIZ-043, SEC-025, D-6494, D-7412: the pick email for `ask.mailbox`. The
/// mailbox is bound to its member only through `businesses::api::notice_mailboxes` (a backup gets
/// its member's link; an unmatched mailbox gets none); the Confirm link is minted by
/// `portals::api::mint_action_link` for that pick, business and member, from the send to the
/// "Accept by" end; the fee is the one Confirm would charge now ([`fee_due`]: 0 for a fee-free job
/// type, a free first win or a repeat customer, D-478, D-6682), the town and job type the sent
/// card's. `Ok(None)` (no email, nothing logged) when there is no such fee, card, category or
/// member mailbox, the fee is no tier or the mint is refused (an ended window, a role without the
/// action).
///
/// # Errors
/// [`EmailError::Database`](askhava_messaging::api::EmailError::Database) when a read or the
/// link store failed (L-2086): the notice task fails for the queue to retry, never "no email".
pub async fn pick_email(
    conn: &mut sqlx::PgConnection,
    ask: askhava_messaging::api::PickEmailAsk,
    waiver: &PickWaiver,
) -> Result<Option<askhava_messaging::api::PickEmail>, askhava_messaging::api::EmailError> {
    use askhava_portals::api::{ActionKind, ActionLinkError, ActionTarget, mint_action_link};
    let fee = askhava_payments::api::pick_fee(conn, ask.pick).await;
    let Some(fee) = fee.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(None);
    };
    if fee.business.0 != ask.business {
        return Ok(None);
    }
    let Some((member, job_type, town)) = pick_email_facts(conn, &ask, fee.job).await? else {
        return Ok(None);
    };
    let Some(fee_cents) = fee_due(conn, &fee, ask.pick, waiver).await? else {
        return Ok(None);
    };
    let target = ActionTarget {
        kind: ActionKind::Confirm,
        object: ask.pick,
        member,
        business: ask.business,
    };
    let link = match mint_action_link(conn, target, None, (ask.now, ask.ends)).await {
        Ok(link) => link,
        Err(ActionLinkError::Store(_)) => return Err(PICK_EMAIL_UNREAD),
        Err(_) => return Ok(None),
    };
    Ok(Some(askhava_messaging::api::PickEmail {
        link,
        job_type,
        town,
        fee_cents,
    }))
}

/// The pick email's member, job type and town for `ask.mailbox` (PICK-037, BIZ-043, D-6494):
/// `Ok(None)` for a mailbox that is no member's under "Picks and release" or a job with no sent
/// card or no such category; a failed read is an error (D-7412).
async fn pick_email_facts(
    conn: &mut sqlx::PgConnection,
    ask: &askhava_messaging::api::PickEmailAsk,
    job: Uuid,
) -> Result<Option<(Uuid, String, String)>, askhava_messaging::api::EmailError> {
    use askhava_businesses::api::{NoticePurpose, notice_mailboxes};
    let people = notice_mailboxes(conn, ask.business, NoticePurpose::PicksAndRelease).await;
    let people = people.map_err(|_| PICK_EMAIL_UNREAD)?;
    let Some(member) = people.into_iter().find(|p| p.mailbox == ask.mailbox) else {
        return Ok(None);
    };
    let card = askhava_quotes::api::sent_card(conn, job).await;
    let Some(card) = card.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(None);
    };
    let category = askhava_catalog::api::category(conn, &card.facts.category).await;
    let Some(category) = category.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(None);
    };
    let town = card.card.town().to_owned();
    Ok(Some((member.member, category.name, town)))
}

/// FEE-010 to FEE-013, FEE-045, PICK-037, D-478, D-6682: the fee Confirm would charge for `pick`
/// now: 0 for a fee-free job type, else `portals::api::decide_at_confirm` run in a transaction
/// (a savepoint inside a caller's) that is always rolled back, so nothing is written: 0 for a free
/// first win or a repeat customer, the stored fee otherwise or when another Confirm raced it (as
/// the Confirm page's own check). `Ok(None)` when the stored fee is no tier or the waiver check
/// refused for another reason.
///
/// # Errors
/// [`EmailError::Database`](askhava_messaging::api::EmailError::Database) when the transaction, the
/// homeowner's jobs, the join dates or a free-win read or write failed (D-7412).
async fn fee_due(
    conn: &mut sqlx::PgConnection,
    fee: &askhava_payments::api::StoredPickFee,
    pick: Uuid,
    waiver: &PickWaiver,
) -> Result<Option<u64>, askhava_messaging::api::EmailError> {
    use askhava_payments::api::{FreeWinError, LedgerError};
    use askhava_portals::api::{ConfirmFee, ConfirmWaiverError, ConfirmedPick, decide_at_confirm};
    use sqlx::Connection as _;
    if !fee.charged {
        return Ok(Some(0));
    }
    let Some(picked) = charged_fee(fee.cents) else {
        return Ok(None);
    };
    let mut tx = conn.begin().await.map_err(|_| PICK_EMAIL_UNREAD)?;
    let jobs = her_jobs(&mut tx, fee.job).await?;
    let confirmed = ConfirmedPick {
        pick,
        business: fee.business,
        job: fee.job,
        picked: &picked,
        same_customer_jobs: &jobs,
    };
    let decided = decide_at_confirm(&mut tx, &waiver.secret, confirmed, waiver.launch).await;
    tx.rollback().await.map_err(|_| PICK_EMAIL_UNREAD)?;
    match decided {
        Ok(ConfirmFee::NoFee(_)) => Ok(Some(0)),
        Ok(ConfirmFee::Charge) | Err(ConfirmWaiverError::FreeWin(FreeWinError::Race)) => {
            Ok(Some(fee.cents))
        }
        Err(
            ConfirmWaiverError::JoinDates
            | ConfirmWaiverError::FreeWin(
                FreeWinError::Database | FreeWinError::Ledger(LedgerError::Database),
            ),
        ) => Err(PICK_EMAIL_UNREAD),
        Err(_) => Ok(None),
    }
}

/// FEE-005, D-3717: a stored charged fee of `cents` as the `PickedFee` the waiver check reads,
/// rebuilt through `payments::api::fee_at_pick` with its tier as a flat edit; `None` for no tier.
fn charged_fee(cents: u64) -> Option<askhava_payments::api::PickedFee> {
    use askhava_payments::api::{
        FeeJob, FeeMode, FeeQuote, PeriodJob, RecurringCap, Service, VisitTier, fee_at_pick,
        tier_of_fee,
    };
    let job = PeriodJob {
        job: FeeJob {
            diagnostic_visit: false,
            visit_tier: VisitTier::DEFAULT,
            fee_free: false,
        },
        service: Service::NotRecurring,
        cap: RecurringCap::DEFAULT,
    };
    let tier = Some(tier_of_fee(cents)?);
    fee_at_pick(FeeQuote::Fixed(cents), None, job, FeeMode::Flat, tier).ok()
}

/// FEE-013, D-3719: the jobs of the homeowner of `job` (her vault contact's, through
/// `intake::api::job_homeowner` and `jobs_of_contact`), so the waiver check finds a repeat
/// customer; none when no open request opened the job.
///
/// # Errors
/// [`EmailError::Database`](askhava_messaging::api::EmailError::Database) when a read fails
/// (D-7412).
async fn her_jobs(
    conn: &mut sqlx::PgConnection,
    job: Uuid,
) -> Result<Vec<Uuid>, askhava_messaging::api::EmailError> {
    use askhava_intake::api::{job_homeowner, jobs_of_contact};
    let her = job_homeowner(conn, job).await;
    let Some(her) = her.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(Vec::new());
    };
    jobs_of_contact(conn, her.contact)
        .await
        .map_err(|_| PICK_EMAIL_UNREAD)
}

/// The business-notice and receipt senders over the footer's postal line (SEC-028, D-1826 (1)),
/// and the pick email's waiver settings (D-6682).
type NoticeSenders = (
    askhava_messaging::api::NoticeSender,
    askhava_messaging::api::ReceiptSender,
    PickWaiver,
);

/// Both senders from `ASKHAVA_POSTAL_ADDRESS` (a P.O. box or private mailbox, whichever the line
/// names) and `ID_SECRET` (the email key and the version-1 link key, as [`job_text_keys`]); with no
/// postal setting `None` in dev and CI (nothing registered, so those tasks wait) and an error
/// naming the key in test and live, as [`twilio_config`] (T313, D-3095).
fn notice_senders(
    settings: &Settings,
    id_secret: &SecretString,
) -> io::Result<Option<NoticeSenders>> {
    use askhava_messaging::api::{MailboxKind, NoticeSender, PostalAddress, ReceiptSender};
    let postal = match settings.postal_address() {
        Ok(postal) => postal,
        Err(missing) => match settings.environment() {
            Environment::Dev | Environment::Ci => return Ok(None),
            Environment::Test | Environment::Live => return Err(io::Error::other(missing)),
        },
    };
    let kind = match PostalAddress::new(postal, MailboxKind::PoBox) {
        Ok(_) => MailboxKind::PoBox,
        Err(_) => MailboxKind::PrivateMailbox,
    };
    let invalid = |_| io::Error::other("setting ASKHAVA_POSTAL_ADDRESS has an invalid value");
    let links = IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let notice = NoticeSender::new((id_secret.clone(), links), postal, kind).map_err(invalid)?;
    let notice = notice.with_business_number(business_number(settings.business_number())?);
    let receipt = ReceiptSender::new(id_secret.clone(), postal, kind).map_err(invalid)?;
    let waiver = PickWaiver::from_settings(settings, id_secret);
    Ok(Some((notice, receipt, waiver)))
}

/// Registers `messaging.business_notice` (`run_business_notice` with [`NoticeChecks`] and the
/// worker's clock: CARD-020, CARD-021, BIZ-019, QH-005, D-2203) and `messaging.charge_receipt`
/// (`run_receipt_email`, FEE-031, D-2287), the two senders [`notice_senders`] built (with the
/// pick email's [`PickWaiver`]).
fn register_notice_senders(
    registry: &mut Registry,
    (notice, receipt, waiver): NoticeSenders,
    (clock, confirm): (
        Arc<dyn askhava_core::api::Clock>,
        askhava_picks::api::ConfirmSettings,
    ),
) {
    use askhava_messaging::api::{
        BUSINESS_NOTICE_KIND, NoticeWorker, RECEIPT_EMAIL_KIND, run_business_notice,
        run_receipt_email,
    };
    let worker = Arc::new(NoticeWorker {
        sender: notice,
        checks: NoticeChecks { confirm, waiver },
        clock,
    });
    registry.register(BUSINESS_NOTICE_KIND, move |pool, task| {
        run_business_notice(pool, Arc::clone(&worker), task)
    });
    let receipt = Arc::new(receipt);
    registry.register(RECEIPT_EMAIL_KIND, move |pool, task| {
        run_receipt_email(pool, Arc::clone(&receipt), task)
    });
}

/// The coverage notice's owner-inbox address key, a secret never logged (OPS-041, T490, D-3882).
const OWNER_INBOX_EMAIL: &str = "ASKHAVA_OWNER_INBOX_EMAIL";

/// The business-account handlers (T490, D-3750, D-3882, D-4293): the complaint box's close
/// (BIZ-029, T083), the end of a "Busy for <n> days" pause at the clock (BIZ-028, T463), a removed member's sessions and links ended (SEC-004, SEC-024, T084), the
/// OPS-041 owner-inbox email of a not-covered request (T215), the welcome and phone-stopped emails
/// (CON-020, BIZ-017, T268), the business account event emails (`NOTICE_KINDS`, T329) and the
/// accepted-quote email ([`register_accepted_quote`]). Every mailer is built from
/// [`email_provider::email_provider`] (one client, one shared daily limit) and reads addresses
/// through [`account_directory::VaultAccountDirectory`]; with no provider or vault (dev and CI
/// without the Resend key) each is `None` as before: those tasks fail with `NO_ACCOUNT_SENDER`
/// and are tried again, so a welcome is never marked sent without its email (D-3186). The
/// coverage notice also needs [`OWNER_INBOX_EMAIL`], whose absence is an error naming the key in
/// test and live.
fn register_business_handlers(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use askhava_businesses::api::{run_coverage_notice, run_phone_stopped, run_welcome};
    let provider = email_provider::email_provider(settings, pairs.clone())?;
    let vault = vault_from(settings, pairs.clone())?.map(Arc::new);
    let coverage = coverage_mailer(settings, provider.as_ref(), clock, &pairs)?;
    let account = provider.as_ref().zip(vault).map(|(p, vault)| {
        let directory = || account_directory::VaultAccountDirectory::new(Arc::clone(&vault));
        let welcome = Arc::new(account_mailer(p, directory(), clock));
        (
            welcome,
            Arc::new(account_mailer(p, notice_directory(directory()), clock)),
        )
    });
    let (welcome, notices) = account.unzip();
    registry.register(askhava_intake::api::NOT_COVERED_KIND, move |pool, task| {
        run_coverage_notice(pool, coverage.clone(), task)
    });
    register_business_clocked(registry, clock);
    registry.register(
        askhava_businesses::api::MEMBER_REMOVED_KIND,
        askhava_portals::api::run_member_removed,
    );
    let stopped = welcome.clone();
    registry.register(askhava_businesses::api::WELCOME_KIND, move |pool, task| {
        run_welcome(pool, welcome.clone(), task)
    });
    registry.register(
        askhava_businesses::api::PHONE_STOPPED_KIND,
        move |pool, task| run_phone_stopped(pool, stopped.clone(), task),
    );
    for kind in askhava_businesses::api::NOTICE_KINDS {
        let notices = notices.clone();
        registry.register(kind, move |pool, task| {
            askhava_businesses::api::run_notice_email(pool, notices.clone(), task)
        });
    }
    register_accepted_quote(registry, settings, provider.as_ref(), pairs)
}

/// BIZ-029, BIZ-028, D-4196: `businesses`' complaint reply-box close and Busy end, each on the
/// worker clock.
fn register_business_clocked(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(
        askhava_businesses::api::BOX_CLOSED_KIND,
        move |pool, task| askhava_businesses::api::run_box_closed_at(pool, task, at.now()),
    );
    let at = Arc::clone(clock);
    registry.register(askhava_businesses::api::BUSY_END_KIND, move |pool, task| {
        askhava_businesses::api::run_busy_end(pool, task, at.now())
    });
}

/// The 5-minute health check ([`health_watch`], T624, D-4280) with its `/healthz` limits from
/// `pairs`, the hourly dead-letter check ([`no_handler_alert`]) and the 5-minute
/// Stripe-or-webhook-errors check ([`vendor_alerts`], T518, D-3877); all raise only in test and
/// live (OPS-004).
///
/// # Errors
///
/// A bad health-limit setting in `pairs`, named, never its value.
fn register_alert_checks(
    registry: &mut Registry,
    settings: &Settings,
    stream: &Arc<offdb_stream::OffDbStream<LocalStorage>>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let limits = healthz::HealthLimits::from_pairs(pairs)?;
    health_watch::register(registry, settings.environment(), limits, Arc::clone(stream));
    no_handler_alert::register(registry, settings.environment(), Arc::clone(&stream.clock));
    vendor_alerts::register(registry, settings.environment(), Arc::clone(&stream.clock));
    Ok(())
}

/// SEC-025, OPS-038, D-3750 (T470): `messaging.email_due`, always registered: with T469's
/// provider and the vault the drain sends queued emails, its business addresses through
/// [`email_due::NoticeAddresses`] and its coverage rows to [`OWNER_INBOX_EMAIL`]; without either
/// (dev and CI without the Resend key) a run does nothing and queues no next run.
/// It also registers the weekly digest check ([`digest_email::register`], T524, OPS-030).
fn register_email_due(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use askhava_messaging::api::{EmailDrain, register_email_due};
    digest_email::register(registry, settings, clock, pairs.clone())?;
    let provider = email_provider::email_provider(settings, pairs.clone())?;
    let vault = vault_from(settings, pairs.clone())?.map(Arc::new);
    let inbox = pairs
        .iter()
        .find(|(k, v)| k == OWNER_INBOX_EMAIL && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let drain = provider.zip(vault).map(|(p, vault)| {
        let resolver = email_due::NoticeAddresses::new(Arc::clone(&vault), inbox);
        let keys = (p.secret().clone(), p.client().clone(), p.daily_limit());
        Arc::new(EmailDrain::new(keys, (vault, resolver), Arc::clone(clock)))
    });
    register_email_due(registry, drain);
    Ok(())
}

/// D-3750 (T470): whether the worker has what `messaging.email_due` sends with (the email
/// provider and the vault), so its first run is queued at start only then.
///
/// # Errors
///
/// A bad email provider or vault setting, named, never its value.
pub fn email_drain_ready<I>(settings: &Settings, pairs: I) -> io::Result<bool>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let provider = email_provider::email_provider(settings, pairs.clone())?;
    Ok(provider.is_some() && vault_from(settings, pairs)?.is_some())
}

/// TXT-018, SEC-028 (T730): sets the update emails' footer postal line from the email provider's
/// settings once the provider and the vault are both set, so a homeowner who chose email gets her
/// updates by email; otherwise they stay text. Returns whether it was set.
///
/// # Errors
///
/// A bad email provider or vault setting, named, never its value.
pub fn set_update_footer_from<I>(settings: &Settings, pairs: I) -> io::Result<bool>
where
    I: IntoIterator<Item = (String, String)>,
{
    let postal = data_link_postal(settings, pairs)?;
    Ok(postal.is_some_and(askhava_messaging::api::set_update_footer))
}

/// PRIV-031, SEC-028 (T804, D-5339): the footer postal line of the data-request link email, the
/// update emails' own ([`set_update_footer_from`]'s rule); `None` while those stay text, and
/// then a listed number's portal request gets no link.
///
/// # Errors
///
/// A bad email provider or vault setting, named, never its value.
pub fn data_link_postal<I>(
    settings: &Settings,
    pairs: I,
) -> io::Result<Option<askhava_messaging::api::PostalAddress>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(provider) = email_provider::email_provider(settings, pairs.clone())? else {
        return Ok(None);
    };
    if vault_from(settings, pairs)?.is_none() {
        return Ok(None);
    }
    let (postal, kind) = provider.postal();
    let postal =
        askhava_messaging::api::PostalAddress::new(postal, kind).map_err(io::Error::other)?;
    Ok(Some(postal))
}

/// An account mailer over provider `p`'s client, email key, postal line and shared daily limit,
/// reading addresses through `directory` (SEC-025, OPS-038, T490).
fn account_mailer<D>(
    p: &email_provider::EmailProvider,
    directory: D,
    clock: &Arc<dyn Clock>,
) -> askhava_businesses::api::AccountMailer<askhava_adapters::api::ResendEmail, D> {
    let (postal, kind) = p.postal();
    askhava_businesses::api::AccountMailer {
        secret: p.secret().clone(),
        postal: (postal.to_owned(), kind),
        provider: p.client().clone(),
        limit: p.daily_limit(),
        directory,
        clock: Arc::clone(clock),
    }
}

/// OPS-041, D-3882: the not-covered email's mailer over `provider` and [`OWNER_INBOX_EMAIL`];
/// `None` without either in dev and CI, and a missing address in test and live is an error naming
/// the key, never its value.
fn coverage_mailer(
    settings: &Settings,
    provider: Option<&email_provider::EmailProvider>,
    clock: &Arc<dyn Clock>,
    pairs: &[(String, String)],
) -> io::Result<
    Option<Arc<askhava_businesses::api::CoverageMailer<askhava_adapters::api::ResendEmail>>>,
> {
    let inbox = pairs
        .iter()
        .find(|(k, v)| k == OWNER_INBOX_EMAIL && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let dev_or_ci = matches!(settings.environment(), Environment::Dev | Environment::Ci);
    if inbox.is_none() && !dev_or_ci {
        return Err(io::Error::other(format!("missing {OWNER_INBOX_EMAIL}")));
    }
    Ok(provider.zip(inbox).map(|(p, owner_inbox)| {
        let (postal, kind) = p.postal();
        Arc::new(askhava_businesses::api::CoverageMailer {
            secret: p.secret().clone(),
            postal: (postal.to_owned(), kind),
            provider: p.client().clone(),
            limit: p.daily_limit(),
            owner_inbox,
            clock: Arc::clone(clock),
        })
    }))
}

/// How long the BIZ-033 Approve link in the owner's phone-linked email works (D-3683).
const APPROVE_LINK_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_hours(7 * 24);

/// The business event emails' parts (T329, D-3112, D-3684, T490): each address through
/// [`account_directory::VaultAccountDirectory`] (D-4293); no name, digits or language choice is
/// readable yet (D-3186), so English is used; the Approve link is
/// `portals::api::mint_action_link`'s and the re-test link is the Emergency emails page.
struct PortalNoticeParts(account_directory::VaultAccountDirectory);

impl askhava_businesses::api::NoticeParts for PortalNoticeParts {
    async fn address(
        &self,
        db: &mut sqlx::PgConnection,
        mailbox: Uuid,
    ) -> Result<Option<SecretString>, askhava_core::api::HandlerError> {
        askhava_businesses::api::AccountDirectory::address(&self.0, db, mailbox).await
    }
    async fn spanish(
        &self,
        _: &mut sqlx::PgConnection,
        _: Uuid,
    ) -> Result<bool, askhava_core::api::HandlerError> {
        Ok(false)
    }
    async fn member_name(
        &self,
        _: &mut sqlx::PgConnection,
        _: Uuid,
    ) -> Result<Option<String>, askhava_core::api::HandlerError> {
        Ok(None)
    }
    async fn line_last4(
        &self,
        _: &mut sqlx::PgConnection,
        _: (Uuid, Uuid),
    ) -> Result<Option<String>, askhava_core::api::HandlerError> {
        Ok(None)
    }
    async fn approve_link(
        &self,
        db: &mut sqlx::PgConnection,
        (business, owner, line): (Uuid, Uuid, Uuid),
        now: jiff::Timestamp,
    ) -> Result<SecretString, askhava_core::api::HandlerError> {
        use askhava_portals::api::{ActionKind, ActionTarget, mint_action_link};
        let target = ActionTarget {
            kind: ActionKind::Approve,
            object: line,
            member: owner,
            business,
        };
        let ends = now.saturating_add(APPROVE_LINK_LIFE).unwrap_or(now);
        mint_action_link(db, target, None, (now, ends))
            .await
            .map_err(|_| askhava_core::api::HandlerError("the Approve link could not be made"))
    }
    fn retest_link(&self) -> String {
        let route = askhava_portals::api::EMERGENCY_SWITCH_ROUTE;
        format!("https://{}{route}", askhava_core::api::brand().domain())
    }
    async fn retain_old_mailbox(
        &self,
        db: &mut sqlx::PgConnection,
        mailbox: Uuid,
        now: jiff::Timestamp,
    ) -> Result<(), askhava_core::api::HandlerError> {
        askhava_privacy::api::retain_old_mailbox(db, mailbox, now)
            .await
            .map_err(|_| askhava_core::api::HandlerError("old mailbox retention failed"))
    }
}

/// SEC-024: use the same mailbox directory for notice delivery and retention.
pub fn notice_directory(
    directory: account_directory::VaultAccountDirectory,
) -> impl askhava_businesses::api::NoticeParts {
    PortalNoticeParts(directory)
}

/// `intake`'s accepted-quote email after a Confirm (PICK-042, T388, T490, D-3882), its sender
/// built from `provider`'s email key and postal line and the vault; with no provider or vault (dev
/// and CI) each task ends done with nothing sent (D-3077).
fn register_accepted_quote(
    registry: &mut Registry,
    settings: &Settings,
    provider: Option<&email_provider::EmailProvider>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let sender = match (provider, vault_from(settings, pairs)?) {
        (Some(p), Some(vault)) => {
            let built = askhava_messaging::api::AcceptedQuoteSender::new(
                p.secret().clone(),
                p.postal(),
                vault,
            );
            Some(Arc::new(built.map_err(|_| bad_postal())?))
        }
        _ => None,
    };
    registry.register(
        askhava_picks::api::ACCEPTED_QUOTE_KIND,
        move |pool, task| askhava_intake::api::run_accepted_quote(pool, sender.clone(), task),
    );
    Ok(())
}

/// The retention purge (PRIV-007 to PRIV-009, D-491), every handler at `clock`'s now (the worker's
/// clock, SEC-035, D-2641): `messaging`'s daily body cut (TXT-020, D-1854); `jobs`' daily sweep and
/// stage tasks, with `intake`'s sweep of requests that never got a job on the same daily task (the
/// sweep and the cut queue the next day's run first); on a stage task or `privacy`'s re-check,
/// `businesses` queues its complaint hold events and `payments` places its dispute holds before
/// `privacy` decides (a re-check that queued new events waits for them, D-1799); `privacy` applies
/// the complaint events and hands the contact and text stages to `intake`, `quotes` and, on the
/// text stage, the feedback words' step ([`feedback_step`], T315). Each purge task's last failed
/// attempt, the daily sweep's and cut's too, raises an alert ([`alert_if_last`]).
fn register_purge_handlers(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    register_daily_purges(registry, clock);
    register_purge_stages(registry, clock);
    register_daily_sweeps(registry, clock);
    let at = Arc::clone(clock);
    registry.register(
        askhava_businesses::api::COMPLAINT_HOLD_KIND,
        move |pool, task| {
            let now = at.now();
            async move {
                let outcome =
                    askhava_privacy::api::run_complaint_hold_at(pool.clone(), task.clone(), now);
                alert_if_last(&pool, &task, outcome.await).await
            }
        },
    );
    let at = Arc::clone(clock);
    registry.register(askhava_privacy::api::PURGE_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = purge_step(&pool, &task, now).await;
            alert_if_last(&pool, &task, outcome).await
        }
    });
    register_feedback_purge(registry, clock);
    let at = Arc::clone(clock);
    registry.register(
        askhava_intake::api::REQUEST_PURGE_KIND,
        move |pool, task| {
            let now = at.now();
            async move {
                let outcome =
                    askhava_intake::api::run_request_purge_at(pool.clone(), task.clone(), now);
                alert_if_last(&pool, &task, outcome.await).await
            }
        },
    );
}

/// PRIV-007 to PRIV-009, TXT-020, D-2641, D-1840: the daily body cut, the daily cut of kept
/// problem words and the daily purge sweep (with `intake`'s request sweep, then the business contact
/// sweep, T415) at `clock`'s now; a run's last failed attempt raises one
/// `privacy.purge_failed` alert, and the next day's run is already queued.
fn register_daily_purges(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(askhava_messaging::api::CUT_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = askhava_messaging::api::run_cut_at(pool.clone(), task.clone(), now);
            alert_if_last(&pool, &task, outcome.await).await
        }
    });
    let at = Arc::clone(clock);
    registry.register(askhava_privacy::api::CUT_WORDS_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = askhava_privacy::api::run_words_cut_at(pool.clone(), task.clone(), now);
            alert_if_last(&pool, &task, outcome.await).await
        }
    });
    let at = Arc::clone(clock);
    registry.register(askhava_jobs::api::SWEEP_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = async {
                askhava_jobs::api::run_sweep_at(pool.clone(), task.clone(), now).await?;
                askhava_intake::api::run_request_sweep_at(pool.clone(), task.clone(), now).await?;
                business_contacts::sweep_business_contacts(&pool, now)
                    .await
                    .map(|_| ())
            };
            alert_if_last(&pool, &task, outcome.await).await
        }
    });
}

/// SEC-004, SEC-014, SEC-040, D-2207, D-2306 (T436): `portals`' daily sweep of sessions expired
/// more than a day earlier and `core`'s daily prune of rate-limit windows older than the longest
/// window plus a day, both scheduled at `clock`'s now with their cutoff at its `real_now()`
/// (D-5836); each queues the next day's run first, and
/// `schedule_start` in `worker.rs` seeds both. OPS-046, D-3883 (T531): `messaging`'s daily
/// deferral check the same way; CON-024, D-3881 (T107): its weekly opt-out rate check.
fn register_daily_sweeps(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(askhava_calls::api::CLOSE_EXPIRED_KIND, move |pool, task| {
        askhava_calls::api::run_close_expired_at(pool, task, at.now())
    });
    let at = Arc::clone(clock);
    registry.register(askhava_jobs::api::LINE_CLOSE_KIND, move |pool, task| {
        askhava_calls::api::run_close_line(pool, task, at.now())
    });
    askhava_messaging::api::register_deferral_check(registry, Arc::clone(clock));
    askhava_messaging::api::register_optout_rate_check(registry, Arc::clone(clock));
    let at = Arc::clone(clock);
    registry.register(
        askhava_portals::api::SESSION_SWEEP_KIND,
        move |pool, task| {
            askhava_portals::api::run_session_sweep_on(pool, task, (at.now(), at.real_now()))
        },
    );
    let at = Arc::clone(clock);
    registry.register(
        askhava_core::api::RATE_LIMIT_PRUNE_KIND,
        move |pool, task| {
            askhava_core::api::run_rate_limit_prune_on(pool, task, (at.now(), at.real_now()))
        },
    );
}

/// PRIV-007 to PRIV-009, D-1799, D-2641: `jobs`' stage tasks and `privacy`'s re-check at `clock`'s
/// now: the complaint and dispute hold steps, then `privacy`'s decision.
fn register_purge_stages(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    for kind in [
        askhava_jobs::api::PURGE_DUE_KIND,
        askhava_privacy::api::RECHECK_KIND,
    ] {
        let at = Arc::clone(clock);
        registry.register(kind, move |pool, task| {
            let now = at.now();
            async move {
                let outcome = stage_step(&pool, &task, now).await;
                alert_if_last(&pool, &task, outcome).await
            }
        });
    }
}

/// PRIV-007 to PRIV-009, D-1799: one stage task or re-check at `now`: `businesses`' complaint hold
/// events, `payments`' dispute holds, then `privacy`'s decision.
async fn stage_step(
    pool: &PgPool,
    task: &askhava_core::api::Claimed,
    now: jiff::Timestamp,
) -> Result<(), askhava_core::api::HandlerError> {
    let queued =
        askhava_businesses::api::run_complaint_holds_at(pool.clone(), task.clone(), now).await?;
    askhava_payments::api::run_dispute_holds_at(pool.clone(), task.clone(), now).await?;
    askhava_privacy::api::run_purge_due_after_at(pool.clone(), task.clone(), (queued, now)).await
}

/// PRIV-007, PRIV-008, D-491, D-1840: one `privacy.purge` task at `now`: `intake`'s rows,
/// `quotes`' text, `privacy`'s kept problem words and, on the text stage, the feedback words' step.
async fn purge_step(
    pool: &PgPool,
    task: &askhava_core::api::Claimed,
    now: jiff::Timestamp,
) -> Result<(), askhava_core::api::HandlerError> {
    askhava_intake::api::run_purge_at(pool.clone(), task.clone(), now).await?;
    askhava_quotes::api::run_text_purge(pool.clone(), task.clone()).await?;
    askhava_privacy::api::run_words_purge(pool.clone(), task.clone()).await?;
    match askhava_privacy::api::purge_target(task)? {
        (job, askhava_privacy::api::PurgeStage::Text) => feedback_step(pool, job, now).await,
        _ => Ok(()),
    }
}

/// PRIV-009, D-3264: the held feedback's daily ask-again task runs [`feedback_step`].
fn register_feedback_purge(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(askhava_jobs::api::FEEDBACK_PURGE_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let job = task.payload["job"]
                .as_str()
                .and_then(|s| Uuid::parse_str(s).ok())
                .ok_or(askhava_core::api::HandlerError(
                    "feedback purge payload is not a job",
                ));
            let outcome = match job {
                Ok(job) => feedback_step(&pool, job, now).await,
                Err(e) => Err(e),
            };
            alert_if_last(&pool, &task, outcome).await
        }
    });
}

/// PRIV-009, PRIV-007, JOB-017 (T315, D-2205, D-3264): the text stage's feedback step: `privacy`
/// says whether job `job` is held (an open dispute or complaint), and `jobs` blanks its feedback
/// words when not, or keeps them and asks again in a day, at `now` (the worker's clock, D-2641).
async fn feedback_step(
    pool: &PgPool,
    job: Uuid,
    now: jiff::Timestamp,
) -> Result<(), askhava_core::api::HandlerError> {
    let failed = askhava_core::api::HandlerError("feedback purge database call failed");
    let mut conn = pool.acquire().await.map_err(|_| failed)?;
    let held = askhava_privacy::api::is_held(&mut conn, job)
        .await
        .map_err(|_| failed)?;
    askhava_jobs::api::feedback_text_stage(&mut conn, (job, held), now)
        .await
        .map(|_| ())
        .map_err(|_| failed)
}

/// PRIV-007, OPS-001, D-1799: a purge task that failed on its last attempt is dead-lettered and
/// never queued again (its dedupe key stays), so it also raises one High `privacy.purge_failed`
/// alert naming the job or request by ID; `outcome` is returned unchanged.
///
/// # Errors
/// `outcome`'s own error, unchanged; a failure to store the alert is logged, never returned.
pub async fn alert_if_last(
    pool: &PgPool,
    task: &askhava_core::api::Claimed,
    outcome: Result<(), askhava_core::api::HandlerError>,
) -> Result<(), askhava_core::api::HandlerError> {
    if outcome.is_ok() || task.attempts < askhava_core::api::DEFAULT_MAX_ATTEMPTS {
        return outcome;
    }
    let id = |key: &str| {
        task.payload[key]
            .as_str()
            .and_then(|s| sqlx::types::Uuid::parse_str(s).ok())
    };
    let subject = id("job")
        .map(|job| ("jobs.job", job))
        .or_else(|| id("conversation").map(|c| ("intake.conversation", c)));
    let alert = askhava_ops::api::NewAlert {
        kind: "privacy.purge_failed",
        severity: askhava_ops::api::Severity::High,
        subject,
    };
    let raised = match pool.acquire().await {
        Ok(mut conn) => askhava_ops::api::raise_alert(&mut conn, &alert)
            .await
            .is_ok(),
        Err(_) => false,
    };
    if !raised {
        tracing::error!("purge failure alert could not be stored");
    }
    outcome
}

/// `payments`' release minter, made from `privacy`'s mint the first time it is asked for, so the
/// mint is taken once per process however often the composition is built; the Stripe webhook route
/// (T224) hands it verified events (SEC-030, D-488, D-1477).
pub fn release_minter() -> &'static Minter {
    static MINTER: OnceLock<Minter> = OnceLock::new();
    MINTER.get_or_init(|| Minter::new(askhava_privacy::api::release_mint()))
}

/// `privacy`'s session mint, taken the first time it is asked for, so it is taken once per process
/// however often the composition is built and every server test file shares it; the business
/// session extractor makes its `BusinessSessionProof` with it for `picks`' released view (SEC-046,
/// D-488, D-1739).
pub fn session_minter() -> &'static SessionMint {
    static MINT: OnceLock<SessionMint> = OnceLock::new();
    MINT.get_or_init(askhava_privacy::api::session_mint)
}

/// Registers SIGINT and SIGTERM now and returns a future that finishes on the
/// first of them, so the web server drains and the worker stops claiming
/// before the host's grace period ends (a container stop sends SIGTERM; D-491).
///
/// # Errors
///
/// Fails if the operating system refuses a signal handler. Must be called
/// inside the Tokio runtime.
pub fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}

/// L-1472, OPS-028, OPS-035: name only the setting that prevents both calls.
/// Settings already validates phone and callback formats when present.
fn require_owner_dialer(settings: &Settings, alternate: bool) -> io::Result<()> {
    if settings.owner_phone().is_none() {
        return Err(io::Error::other("missing setting ASKHAVA_OWNER_PHONE"));
    }
    if settings.public_base_url().is_none() {
        return Err(io::Error::other("missing setting ASKHAVA_PUBLIC_BASE_URL"));
    }
    if settings.main_number().is_none() {
        return Err(io::Error::other("missing setting ASKHAVA_MAIN_NUMBER"));
    }
    if !alternate {
        return Err(io::Error::other(
            "ASKHAVA_MASKED_NUMBERS needs a number other than ASKHAVA_MAIN_NUMBER",
        ));
    }
    Ok(())
}

/// The job-text wiring (D-1302, D-1306): `job_text_keys` per environment and per half-set pair,
/// and `register_handlers` registering the sender under `jobs::api::TEXT_KIND` only with keys;
/// the webhook wiring (T241, D-1311): `webhooks` per environment and per missing key. Fake keys
/// are built at run time; the pool is lazy, so nothing here touches a database.
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use askhava_core::api::{Settings, SystemClock};
    use askhava_jobs::api::TEXT_KIND;
    use askhava_picks::api::ConfirmSettings;
    use secrecy::SecretString;

    use crate::offdb_stream::OffDbStream;
    use crate::{job_text_keys, pick_code_keys, register_handlers, webhooks};

    const TEST_LIST: &str =
        "twilio:ACtestfake01,stripe:acct_testfake,resend:test.example.com,bucket:askhava-test";
    const LIVE_LIST: &str =
        "twilio:AClivefake01,stripe:acct_livefake,resend:mail.example.com,bucket:askhava-live";

    fn pairs(env: &str, extra: &[(&str, &str)]) -> Vec<(String, String)> {
        let base = [
            ("ASKHAVA_APP_ENV", env),
            ("ASKHAVA_DATABASE_URL", "postgres://fake@localhost/fake"),
            (
                "ASKHAVA_STORAGE_BASE_URL",
                "file:///nonexistent/askhava-fake",
            ),
        ];
        base.iter()
            .chain(extra)
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    fn settings(env: &str) -> Settings {
        let extra: &[(&str, &str)] = match env {
            "test" => &[("ASKHAVA_ALLOW_LIST_TEST", TEST_LIST)],
            "live" => &[
                ("ASKHAVA_ALLOW_LIST_TEST", TEST_LIST),
                ("ASKHAVA_ALLOW_LIST_LIVE", LIVE_LIST),
                ("ASKHAVA_TWILIO_ACCOUNT_SID", "AClivefake01"),
                ("ASKHAVA_STRIPE_ACCOUNT_ID", "acct_livefake"),
                ("ASKHAVA_RESEND_DOMAIN", "mail.example.com"),
                ("ASKHAVA_STORAGE_BUCKET", "askhava-live"),
            ],
            _ => &[],
        };
        Settings::from_pairs(pairs(env, extra)).expect("settings")
    }

    fn id_secret() -> SecretString {
        SecretString::from("test-only-id-secret-not-a-real-key-000".to_owned())
    }

    /// Two distinct fake 32-byte keys, version 1: all 0x00 and all 0x04.
    fn vault_pairs(seal: bool, index: bool) -> Vec<(String, String)> {
        let keys = [
            ("VAULT_KEY", format!("1:{}=", "A".repeat(43)), seal),
            (
                "VAULT_INDEX_KEY",
                format!("1:{}BAQ=", "BAQE".repeat(10)),
                index,
            ),
        ];
        keys.into_iter()
            .filter(|(_, _, on)| *on)
            .map(|(k, v, _)| (k.to_owned(), v))
            .collect()
    }

    fn keys(env: &str, seal: bool, index: bool) -> std::io::Result<bool> {
        job_text_keys(&settings(env), &id_secret(), vault_pairs(seal, index)).map(|k| k.is_some())
    }

    fn error(env: &str, seal: bool, index: bool) -> String {
        keys(env, seal, index).expect_err("refused").to_string()
    }

    #[test]
    fn no_vault_keys_is_no_sender_in_dev_and_ci_and_an_error_in_test_and_live() {
        for env in ["dev", "ci"] {
            assert!(!keys(env, false, false).expect("no sender"), "{env}");
        }
        for env in ["test", "live"] {
            assert_eq!(
                error(env, false, false),
                "missing VAULT_KEY and VAULT_INDEX_KEY"
            );
        }
    }

    #[test]
    fn a_half_set_pair_names_the_missing_key_in_every_environment() {
        for env in ["dev", "ci", "test", "live"] {
            assert_eq!(
                error(env, true, false),
                "VAULT_KEY set without VAULT_INDEX_KEY"
            );
            assert_eq!(
                error(env, false, true),
                "VAULT_INDEX_KEY set without VAULT_KEY"
            );
        }
        let blank = [("VAULT_KEY".to_owned(), " ".to_owned())];
        let index = vault_pairs(false, true).into_iter().chain(blank);
        let err = job_text_keys(&settings("dev"), &id_secret(), index).map(|k| k.is_some());
        assert_eq!(
            err.expect_err("refused").to_string(),
            "VAULT_INDEX_KEY set without VAULT_KEY"
        );
    }

    #[test]
    fn both_vault_keys_build_the_sender_keys() {
        for env in ["dev", "ci", "test", "live"] {
            assert!(keys(env, true, true).expect("keys"), "{env}");
        }
        let weak = SecretString::from("short".to_owned());
        assert!(job_text_keys(&settings("dev"), &weak, vault_pairs(true, true)).is_err());
    }

    #[test]
    fn the_sender_is_registered_under_text_kind_only_with_keys() {
        let dev = settings("dev");
        let stream = || {
            let clock = Arc::new(SystemClock);
            let all = pairs(
                "dev",
                &[(
                    "ASKHAVA_ID_SECRET",
                    "test-only-id-secret-not-a-real-key-000",
                )],
            );
            Arc::new(OffDbStream::from_settings(&dev, all, clock).expect("stream"))
        };
        let texts = job_text_keys(&dev, &id_secret(), vault_pairs(true, true))
            .expect("keys")
            .map(Arc::new);
        let with = format!(
            "{:?}",
            register_handlers(stream(), texts, ConfirmSettings::default())
        );
        let without = format!(
            "{:?}",
            register_handlers(stream(), None, ConfirmSettings::default())
        );
        assert!(with.contains(&format!("{TEXT_KIND:?}")), "{with}");
        assert!(!without.contains(&format!("{TEXT_KIND:?}")), "{without}");
    }

    const BASE: (&str, &str) = ("ASKHAVA_PUBLIC_BASE_URL", "https://hooks.example.test");
    const ID: (&str, &str) = (
        "ASKHAVA_ID_SECRET",
        "test-only-id-secret-not-a-real-key-000",
    );
    const TOKEN: (&str, &str) = ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token");
    /// Ten distinct fake numbers in the 555-01xx fiction range (CALL-017's pool size).
    const NUMBERS: &str = "+19285550101,+19285550102,+19285550103,+19285550104,+19285550105,\
        +19285550106,+19285550107,+19285550108,+19285550109,+19285550110";
    /// The Twilio keys `TwilioConfig::from_settings` needs in dev, but the auth token.
    const TWILIO: [(&str, &str); 3] = [
        ("ASKHAVA_TWILIO_ACCOUNT_SID", "ACtestfake01"),
        (
            "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("ASKHAVA_MASKED_NUMBERS", NUMBERS),
    ];

    /// `webhooks` over `env`'s fake pairs plus `extra` and the vault keys chosen: `Some` or not.
    fn hooks(env: &str, extra: &[(&str, &str)], vault: (bool, bool)) -> std::io::Result<bool> {
        let lists = settings_pairs(env);
        let all: Vec<(String, String)> = pairs(env, &[lists.as_slice(), extra].concat())
            .into_iter()
            .chain(vault_pairs(vault.0, vault.1))
            .collect();
        let settings = Settings::from_pairs(all.clone()).expect("settings");
        let pool = sqlx::PgPool::connect_lazy("postgres://fake@localhost/fake").expect("pool");
        webhooks(&settings, pool, all).map(|h| h.is_some())
    }

    /// The allow lists and accounts `settings(env)` adds, as pairs.
    fn settings_pairs(env: &str) -> Vec<(&'static str, &'static str)> {
        match env {
            "test" => vec![("ASKHAVA_ALLOW_LIST_TEST", TEST_LIST)],
            "live" => vec![
                ("ASKHAVA_ALLOW_LIST_TEST", TEST_LIST),
                ("ASKHAVA_ALLOW_LIST_LIVE", LIVE_LIST),
                ("ASKHAVA_TWILIO_ACCOUNT_SID", "AClivefake01"),
                ("ASKHAVA_STRIPE_ACCOUNT_ID", "acct_livefake"),
                ("ASKHAVA_RESEND_DOMAIN", "mail.example.com"),
                ("ASKHAVA_STORAGE_BUCKET", "askhava-live"),
            ],
            _ => Vec::new(),
        }
    }

    fn hooks_error(env: &str, extra: &[(&str, &str)], vault: (bool, bool)) -> String {
        hooks(env, extra, vault).expect_err("refused").to_string()
    }

    /// T241 (D-1216): with no public base URL, dev and CI build no webhook routes, whatever else
    /// is set; the test and live projects, which Twilio must reach, refuse to start.
    #[tokio::test]
    async fn no_public_base_url_is_no_routes_in_dev_and_ci_and_an_error_in_test_and_live() {
        for env in ["dev", "ci"] {
            assert!(!hooks(env, &[], (true, true)).expect("no routes"), "{env}");
        }
        for env in ["test", "live"] {
            assert_eq!(
                hooks_error(env, &[], (true, true)),
                "missing ASKHAVA_PUBLIC_BASE_URL"
            );
        }
    }

    /// T241 (SEC-016, SEC-018, D-1306, D-1311): with the base URL set the Twilio auth token, a
    /// strong `ID_SECRET` and both vault keys are required, each error naming the key.
    #[tokio::test]
    async fn with_a_public_base_url_every_key_is_required_and_named() {
        let twilio = [TWILIO.as_slice(), &[TOKEN]].concat();
        let full = [&[BASE, ID], twilio.as_slice()].concat();
        assert!(hooks("dev", &full, (true, true)).expect("routes"));
        let no_token = hooks_error(
            "dev",
            &[&[BASE, ID], TWILIO.as_slice()].concat(),
            (true, true),
        );
        assert!(no_token.contains("ASKHAVA_TWILIO_AUTH_TOKEN"), "{no_token}");
        let no_id = [&[BASE], twilio.as_slice()].concat();
        assert_eq!(
            hooks_error("dev", &no_id, (true, true)),
            "missing ASKHAVA_ID_SECRET"
        );
        let weak = [&[BASE, ("ASKHAVA_ID_SECRET", "short")], twilio.as_slice()].concat();
        assert_eq!(
            hooks_error("dev", &weak, (true, true)),
            "the ID secret is too short or has no version"
        );
        let cases = [
            ((false, false), "missing VAULT_KEY and VAULT_INDEX_KEY"),
            ((true, false), "VAULT_KEY set without VAULT_INDEX_KEY"),
            ((false, true), "VAULT_INDEX_KEY set without VAULT_KEY"),
        ];
        for (vault, message) in cases {
            assert_eq!(hooks_error("dev", &full, vault), message);
        }
    }

    /// `pick_code_keys` over `env`'s fake pairs plus `extra` and the vault keys chosen.
    fn picks(env: &str, extra: &[(&str, &str)], vault: (bool, bool)) -> std::io::Result<bool> {
        let lists = settings_pairs(env);
        let all: Vec<(String, String)> = pairs(env, &[lists.as_slice(), extra].concat())
            .into_iter()
            .chain(vault_pairs(vault.0, vault.1))
            .collect();
        let settings = Settings::from_pairs(all.clone()).expect("settings");
        pick_code_keys(&settings, all).map(|k| k.is_some())
    }

    /// T246 (D-1516, D-1302): without vault keys dev and CI build no page-pick keys (the page keeps
    /// its "Nothing was picked" lines) and the test and live projects refuse to start; with them
    /// the Twilio keys and a strong `ID_SECRET` are required, each error naming the key; the
    /// compiled-in Terms name their version.
    #[test]
    fn page_pick_keys_need_the_vault_the_id_secret_and_twilio() {
        let twilio = [TWILIO.as_slice(), &[TOKEN]].concat();
        let full = [&[ID], twilio.as_slice()].concat();
        for env in ["dev", "ci"] {
            assert!(
                !picks(env, &full, (false, false)).expect("no keys"),
                "{env}"
            );
        }
        for env in ["test", "live"] {
            let refused = picks(env, &[ID], (false, false)).expect_err("refused");
            assert_eq!(refused.to_string(), "missing VAULT_KEY and VAULT_INDEX_KEY");
        }
        assert!(picks("dev", &full, (true, true)).expect("keys"));
        let no_id = picks("dev", &twilio, (true, true)).expect_err("refused");
        assert_eq!(no_id.to_string(), "missing ASKHAVA_ID_SECRET");
        let no_token = picks("dev", &[&[ID], TWILIO.as_slice()].concat(), (true, true));
        let message = no_token.expect_err("refused").to_string();
        assert!(message.contains("ASKHAVA_TWILIO_AUTH_TOKEN"), "{message}");
        let half = picks("dev", &full, (true, false)).expect_err("refused");
        assert_eq!(half.to_string(), "VAULT_KEY set without VAULT_INDEX_KEY");
        assert_ne!(crate::terms_version(), "unversioned");
    }

    /// `notice_senders` over `env`'s fake pairs plus `ASKHAVA_POSTAL_ADDRESS` when given.
    fn senders(env: &str, postal: Option<&str>) -> std::io::Result<bool> {
        let lists = settings_pairs(env);
        let extra: Vec<(&str, &str)> = postal
            .map(|p| ("ASKHAVA_POSTAL_ADDRESS", p))
            .into_iter()
            .collect();
        let all = pairs(env, &[lists.as_slice(), extra.as_slice()].concat());
        let settings = Settings::from_pairs(all).expect("settings");
        super::notice_senders(&settings, &id_secret()).map(|s| s.is_some())
    }

    /// T356 (D-3149): without `ASKHAVA_HOMEOWNER_NUMBER` dev and CI have no homeowner sender and
    /// the test and live projects refuse to start naming the key; a `+1` ten-digit number is
    /// taken in every project, and any other value is refused naming the key.
    #[test]
    fn the_homeowner_number_is_required_in_test_and_live() {
        let number = |env: &str, value: Option<&str>| {
            let lists = settings_pairs(env);
            let settings = Settings::from_pairs(pairs(env, &lists)).expect("settings");
            let extra: Vec<(String, String)> = value
                .map(|v| (super::HOMEOWNER_NUMBER.to_owned(), v.to_owned()))
                .into_iter()
                .collect();
            super::homeowner_number(&settings, &extra).map(|n| n.is_some())
        };
        for env in ["dev", "ci"] {
            assert!(!number(env, None).expect("no number"), "{env}");
        }
        for env in ["test", "live"] {
            let refused = number(env, None).expect_err("refused").to_string();
            assert_eq!(
                refused, "missing required setting ASKHAVA_HOMEOWNER_NUMBER",
                "{env}"
            );
        }
        for env in ["dev", "ci", "test", "live"] {
            assert!(number(env, Some("+19285550100")).expect("number"), "{env}");
            let bad = number(env, Some("555-0100")).expect_err("bad").to_string();
            assert_eq!(
                bad, "setting ASKHAVA_HOMEOWNER_NUMBER has an invalid value",
                "{env}"
            );
        }
    }

    /// T313 (D-3095, D-1826 (1)): without the postal setting dev and CI build no business-notice
    /// or receipt sender and the test and live projects refuse to start naming the key; a P.O.
    /// box or private mailbox line builds both; any other line is refused naming the key.
    #[test]
    fn the_notice_senders_need_the_postal_setting_in_test_and_live() {
        for env in ["dev", "ci"] {
            assert!(!senders(env, None).expect("no sender"), "{env}");
        }
        for env in ["test", "live"] {
            let refused = senders(env, None).expect_err("refused").to_string();
            assert_eq!(
                refused, "missing required setting ASKHAVA_POSTAL_ADDRESS",
                "{env}"
            );
        }
        assert!(senders("test", Some("PO Box 0000, Faketown, AZ 86400")).expect("box"));
        assert!(senders("ci", Some("100 Fake Rd PMB 7, Faketown, AZ 86400")).expect("pmb"));
        let home = senders("dev", Some("100 Fake Rd, Faketown, AZ 86400"));
        let message = home.expect_err("refused").to_string();
        assert_eq!(
            message,
            "setting ASKHAVA_POSTAL_ADDRESS has an invalid value"
        );
    }

    /// Exercise the worker's owner-call registration with fake credentials.
    fn owner_calls(env: &str, omit: &str, main_only: bool) -> std::io::Result<()> {
        let main = "+19285550101";
        let mut entries = settings_pairs(env);
        if env != "live" {
            entries.push(TWILIO[0]);
        }
        entries.extend([
            TWILIO[1],
            TOKEN,
            BASE,
            ("ASKHAVA_OWNER_PHONE", "+19285550150"),
            ("ASKHAVA_MAIN_NUMBER", main),
            (
                "ASKHAVA_MASKED_POOL_SIZE",
                if main_only { "1" } else { "10" },
            ),
            (
                "ASKHAVA_MASKED_NUMBERS",
                if main_only { main } else { NUMBERS },
            ),
        ]);
        entries.retain(|(key, _)| *key != omit);
        let all = pairs(env, &entries);
        let settings = Settings::from_pairs(all.clone()).expect("settings");
        let config = super::TwilioConfig::from_settings(&settings, all).expect("Twilio");
        super::register_owner_calls(
            &mut super::Registry::new(),
            &settings,
            (&config, &id_secret()),
            vault_pairs(true, true),
        )
    }

    /// L-1472, OPS-028, OPS-035: incomplete dialers cannot start a deployed worker.
    #[test]
    fn owner_calls_require_a_callback_and_a_non_main_caller() {
        for env in ["test", "live"] {
            for key in [
                "ASKHAVA_OWNER_PHONE",
                "ASKHAVA_PUBLIC_BASE_URL",
                "ASKHAVA_MAIN_NUMBER",
            ] {
                let err = owner_calls(env, key, false).expect_err("missing key");
                assert_eq!(err.to_string(), format!("missing setting {key}"));
            }
            let err = owner_calls(env, "", true).expect_err("main alone");
            assert_eq!(
                err.to_string(),
                "ASKHAVA_MASKED_NUMBERS needs a number other than ASKHAVA_MAIN_NUMBER"
            );
            owner_calls(env, "", false).expect("complete dialer");
        }
        for env in ["dev", "ci"] {
            owner_calls(env, "ASKHAVA_MAIN_NUMBER", false).expect("optional main");
            owner_calls(env, "ASKHAVA_PUBLIC_BASE_URL", false).expect("optional callback");
            owner_calls(env, "", true).expect("optional alternate");
        }
    }

    /// T377 (D-2761; TXT-013, SEC-016): with a public base URL the texting client asks for status
    /// callbacks at it plus the status route's path; without one it asks for none.
    #[test]
    fn the_texting_client_asks_for_status_callbacks_only_with_a_public_base_url() {
        let client = |extra: &[(&str, &str)]| {
            let all = pairs("dev", &[TWILIO.as_slice(), &[TOKEN], extra].concat());
            let settings = Settings::from_pairs(all.clone()).expect("settings");
            let twilio = askhava_adapters::api::TwilioConfig::from_settings(&settings, all);
            let (sms, _, _) = super::twilio_clients(&twilio.expect("config")).expect("clients");
            format!("{:?}", super::with_status_url(&settings, sms))
        };
        let with = client(&[BASE]);
        assert!(
            with.contains("Some(\"https://hooks.example.test/webhooks/twilio/status\")"),
            "{with}"
        );
        assert!(client(&[]).contains("status_callback: None"));
    }

    /// T206 (OPS-013, D-4932): `server replay` takes exactly a plain dump file, an object name and
    /// an RFC 3339 backup time, and refuses anything else before it reads a setting or a vendor.
    #[tokio::test]
    async fn server_replay_refuses_wrong_arguments() {
        let lists = settings_pairs("ci");
        let settings = Settings::from_pairs(pairs("ci", &lists)).expect("settings");
        let arg = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        for args in [arg(&[]), arg(&["fake.dump", "exports/1.age", "yesterday"])] {
            let refused = super::replay_drill(&settings, Vec::new(), &args).await;
            let said = refused.expect_err("refused").to_string();
            assert!(said.starts_with("usage: server replay"), "{said}");
        }
    }

    /// L-0156: isolated Unix child so a crafted process environment cannot leak into other tests.
    const L0156_CASE: &str = "L0156_STARTUP_CASE";
    const L0156_CHILD: &str = "tests::l0156_startup_child";
    const L0156_BAD_VALUE: &str = "nope-SECRETVALUE";

    fn l0156_output(out: &std::process::Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }

    #[cfg(unix)]
    fn l0156_spawn(
        case: &str,
        extra: impl FnOnce(&mut std::process::Command),
    ) -> std::process::Output {
        let mut cmd = std::process::Command::new(std::env::current_exe().expect("test binary"));
        cmd.env(L0156_CASE, case)
            .env("ASKHAVA_APP_ENV", "ci")
            .env("ASKHAVA_DATABASE_URL", "postgres://fake@127.0.0.1:1/none")
            .args(["--exact", L0156_CHILD, "--nocapture"]);
        extra(&mut cmd);
        cmd.output().expect("spawn isolated startup child")
    }

    /// `lib.rs` is also compiled into integration crates with `#[path]`, where `crate::Hooks`
    /// is a different type. These spawn tests run only in this crate's unit-test binary.
    fn l0156_in_server_unit_tests() -> bool {
        module_path!() == "askhava_server::tests"
    }

    fn l0156_router() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let pool = sqlx::postgres::PgPoolOptions::new()
                .connect_lazy("postgres://fake@127.0.0.1:1/none")
                .expect("lazy pool");
            let _ = super::owner_portal::routes(pool.clone(), None, None, 4);
            let hooks: super::Hooks = (None, None, None, None);
            let _ = super::build_router(pool, axum::Router::new(), hooks);
        });
    }

    /// Child entry: runs only when the parent sets [`L0156_CASE`].
    #[cfg(unix)]
    #[test]
    fn l0156_startup_child() {
        let Ok(case) = std::env::var(L0156_CASE) else {
            return;
        };
        match case.as_str() {
            "unrelated" => {
                let (_settings, _guard) =
                    super::start_up().expect("unrelated non-Unicode must not abort start-up");
                l0156_router();
                println!("l0156-ok");
            }
            "invalid-unicode" | "invalid-number" => match super::start_up() {
                Ok(_) => {
                    eprintln!("recognized setting must fail start-up");
                    std::process::exit(3);
                }
                Err(err) => {
                    println!("{err}");
                    std::process::exit(2);
                }
            },
            other => panic!("unknown L-0156 case {other}"),
        }
    }

    /// L-0156: unrelated non-Unicode names and values must not panic start-up or router construction.
    #[cfg(unix)]
    #[test]
    fn l0156_unrelated_non_unicode_env_does_not_abort_startup() {
        if !l0156_in_server_unit_tests() {
            return;
        }
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let out = l0156_spawn("unrelated", |cmd| {
            cmd.env(
                OsString::from_vec(b"ZZ_UNRELATED_\xff".to_vec()),
                OsString::from_vec(b"value_\xfeSECRET".to_vec()),
            );
        });
        let text = l0156_output(&out);
        assert!(out.status.success(), "{text}");
        assert!(text.contains("l0156-ok"), "{text}");
        assert!(!text.contains("SECRET"), "{text}");
        assert!(!text.contains('\u{fffd}'), "{text}");
    }

    /// L-0156: a recognized sign-up key with a non-Unicode value names the key, never the value.
    #[cfg(unix)]
    #[test]
    fn l0156_non_unicode_recognized_setting_names_the_key() {
        if !l0156_in_server_unit_tests() {
            return;
        }
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let raw = vec![0xff, 0xfe, b'S', b'E', b'C'];
        let out = l0156_spawn("invalid-unicode", |cmd| {
            cmd.env(
                "ASKHAVA_BIZ_REVIEW_TARGET_DAYS",
                OsString::from_vec(raw.clone()),
            );
        });
        let text = l0156_output(&out);
        assert!(!out.status.success(), "{text}");
        assert!(text.contains("ASKHAVA_BIZ_REVIEW_TARGET_DAYS"), "{text}");
        assert!(!text.contains("SEC"), "{text}");
        assert!(!text.contains('\u{fffd}'), "{text}");
    }

    /// L-0156: a recognized sign-up key with an invalid number names the key, never the value.
    #[cfg(unix)]
    #[test]
    fn l0156_invalid_recognized_setting_names_the_key() {
        if !l0156_in_server_unit_tests() {
            return;
        }
        let out = l0156_spawn("invalid-number", |cmd| {
            cmd.env("ASKHAVA_BIZ_REVIEW_TARGET_DAYS", L0156_BAD_VALUE);
        });
        let text = l0156_output(&out);
        assert!(!out.status.success(), "{text}");
        assert!(text.contains("ASKHAVA_BIZ_REVIEW_TARGET_DAYS"), "{text}");
        assert!(!text.contains(L0156_BAD_VALUE), "{text}");
    }
}
