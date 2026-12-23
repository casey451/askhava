//! The app's router: the parts `main` hands it, and every module's routes merged once.
//!
//! [`build_router`] keeps the security headers as its outermost layer (SEC-012); a new route is
//! merged here or in the page group it belongs to (D-481).
//! Requirements: SEC-012, SEC-016, SEC-029, SEC-035, SEC-039.

use std::sync::Arc;

use axum::body::Body;
use axum::{Extension, Router};
use laftly_adapters::api::TwilioVerify;
use laftly_core::api::{Clock, Environment, IdSecret, OwnerFlagLimits, SystemClock, request_span};
use laftly_payments::api::stripe_webhook_routes;
use laftly_portals::api::{ConfirmSettings, PickCodeKeys, pick_flow_routes, security_headers};
use laftly_privacy::api::Vault;
use sqlx::PgPool;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

use super::{
    RequestTimeout, StaticRoot, action_links, address_changes, business_leave_routes,
    business_signin, business_signup, call_status, chat_codes, healthz, help_forms,
    homeowner_portal, inbound_text, inbound_voice, offdb_stream, owner_reports, owner_tools,
    release_sink, request_timeout, vendor_alerts, voice_status, webhook_refusals,
};

mod pages;
mod parts;

use pages::{business_pages, link_and_site_pages, quote_routes};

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
    pages: laftly_site::api::SitePages,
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
            pages: laftly_site::api::SitePages::default(),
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
    step_up: Option<laftly_portals::api::StepUpCodes>,
    address: Option<address_changes::AddressParts>,
    vault: Option<Arc<Vault>>,
    confirm: Option<ConfirmSettings>,
    confirm_codes: Option<laftly_portals::api::PressCodes>,
    homeowner: Option<homeowner_portal::HomeownerVerify>,
    photos: Option<homeowner_portal::PhotoParts>,
    data_link_postal: Option<laftly_messaging::api::PostalAddress>,
    business_number: Option<laftly_messaging::api::SendingNumber>,
    help_mail: Option<help_forms::HelpMail>,
    report: owner_tools::SecretReport,
    reports: owner_reports::ReportSettings,
    owner_flags: OwnerFlagLimits,
    card_detach: business_leave_routes::ServedDetach,
    /// BIZ-027: checked `LAFTLY_BIZ_REVIEW_TARGET_DAYS`, else the default of 4.
    review_target_days: Option<u32>,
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
/// they apply to them. `test_control` is `laftly_core::api::TestControl::router()`, which has no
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
