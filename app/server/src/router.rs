//! The app's router: the parts `main` hands it, and every module's routes merged once.
//!
//! [`build_router`] keeps the security headers as its outermost layer (SEC-012); a new route is
//! merged here or in the page group it belongs to.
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
/// and the built files' folder. `main` passes `(hooks,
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

/// The site pages' parts: the home page's settings, the environment the AI switch is read
/// in, the web chat's code-step keys and the pages' clock.
struct SiteParts {
    pages: laftly_site::api::SitePages,
    environment: Environment,
    chat: Option<chat_codes::ChatParts>,
    link_codes: Option<action_links::LinkCodes>,
    quote_keys: Option<(Vault, IdSecret)>,
    /// The pick flow's, quote page's, feedback's, check-in's and action links' clock: the system
    /// clock unless [`build_router_with_clock`] sets it.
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

/// The business pages' parts: the served sign-in, sign-up, the portal's vault
/// and the Confirm route's settings; each absent part serves less (sign-in,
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
/// 5-minute window (OPS-004). `None` hooks add no routes; `main`, the main
/// number's extension, is layered on the voice route alone (CALL-020).
fn webhook_routes(
    pool: &PgPool,
    webhooks: Option<Arc<inbound_text::Webhooks>>,
    voice: Option<Arc<inbound_voice::VoiceHooks>>,
    stripe: Option<release_sink::StripeHooks>,
    main: Extension<inbound_voice::MainNumber>,
) -> Router {
    // Each 403 of these four is a source or signature refusal, recorded as a capped
    // `webhook_signature_failed` security event (SEC-048, SEC-016).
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

/// The app's router: every module's routes, merged once. `docs/architecture.md` section 13 lists
/// every route.
///
/// Merge a new route before the `.layer(...)` calls, or it runs without them. From the inside out
/// the layers are: the panic answer, the whole-request time limit (`request_timeout`), the request
/// log for the off-database copy (OPS-011), the trace span, the request ID, and last the security
/// headers, so every answer has them, a 404 included (SEC-012). A log line names the route
/// template and never the URI, which can hold a private link (PRIV-016, PRIV-028).
///
/// Optional `parts` and what is missing without them (`main` requires them in test and live):
///
/// - `webhooks` ([`webhooks`]): Twilio's texts and delivery reports (`inbound_text`, SEC-016,
///   SEC-039) and the reports on placed calls (`voice_status`, CALL-022, OPS-028).
/// - `voice` ([`voice_hooks`]): calls to the masked numbers (`inbound_voice`, SEC-017) and the
///   reports on their second leg (`call_status`, CALL-008).
/// - `pick_keys` ([`pick_code_keys`]): sending a code and storing a pick from the quote page, which
///   says "Nothing was picked" without them.
/// - `stripe` ([`release_sink::stripe_webhook`]): the Stripe webhook, whose cleared picks
///   [`release_sink::PickReleaser`] releases (PICK-022), and the confirm page's payments.
///
/// `test_control` has no routes in the release build (SEC-035). A path no route serves gets
/// `site::api::not_found` (WEB-007, WEB-027). Call this inside the runtime, since it starts the
/// request log's writer, and serve with connect info so the socket peer is known (SEC-040).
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

/// [`build_router`] on `clock`: the web binary passes `TestControl::clock()`, the
/// system clock in the release build (SEC-035). The pick flow, quote page, feedback, check-in,
/// action-link and "Can't take it" pages and the web chat read it; the webhooks and Stripe hooks carry their own (built with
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
