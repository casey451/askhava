//! The Confirm page's addresses and the routes the server mounts.
//!
//! `confirm_routes_for_env` is what the server mounts. The other two builders are for tests.
//! Never break: every route sits behind `no-store` and the refusal of requests from other sites.
//! Requirements: FEE-016, PICK-021, SEC-012, SEC-014, SEC-019, SEC-027, SEC-034, SEC-042.

use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::{get, post};
use laftly_businesses::api::ConfirmTerms;
use laftly_core::api::Environment;
use laftly_payments::api::{IntentStripe, ReleaseSink, StripeWebhook};

use super::codes::PressCodes;
use super::press::press;
use super::press_code::send_code;
use super::show_page::load;
use super::stripe_calls::{ApprovalSecret, ConfirmSettings};
use crate::security::{WebSecurity, no_store, note_request_site, refuse_cross_site};

/// The page's address. `GET` shows it, or its state as JSON when the script asks; `POST` is the
/// press.
pub const CONFIRM_ROUTE: &str = "/b/picks/{pick}/confirm";

/// Where "Text me a code" posts (SEC-027).
pub const CONFIRM_SEND_ROUTE: &str = "/b/picks/{pick}/confirm/code";

/// What the route is built from: the payments webhook's state, the card settings and the Stripe
/// calls above.
pub struct ConfirmRoute<S, R> {
    /// The Stripe webhook's state.
    pub hooks: Arc<StripeWebhook<S, R>>,
    /// `main`'s settings part; none serves the page with [`CARD_OFF_LINE`] and charges nothing.
    pub settings: Option<ConfirmSettings>,
    /// Each attempt's confirm, keeping a bank approval's client secret from its own answer.
    pub approval: Arc<dyn ApprovalSecret>,
}

/// The state every handler gets: the route, the web security checks, the codes and the terms.
/// `terms` is `None` when no terms may be served in this environment; the page and the press then
/// refuse.
pub(super) struct Served<S, R> {
    pub(super) route: Arc<ConfirmRoute<S, R>>,
    pub(super) security: WebSecurity,
    pub(super) codes: Option<PressCodes>,
    pub(super) terms: Option<ConfirmTerms<'static, &'static str>>,
}

impl<S, R> Served<S, R> {
    pub(super) fn new(
        route: ConfirmRoute<S, R>,
        security: WebSecurity,
        codes: Option<PressCodes>,
        terms: Option<ConfirmTerms<'static, &'static str>>,
    ) -> Self {
        Self {
            route: Arc::new(route),
            security,
            codes,
            terms,
        }
    }
}

impl<S, R> Clone for Served<S, R> {
    fn clone(&self) -> Self {
        Self {
            route: Arc::clone(&self.route),
            security: self.security.clone(),
            codes: self.codes.clone(),
            terms: self.terms,
        }
    }
}

impl<S, R> FromRef<Served<S, R>> for WebSecurity {
    fn from_ref(served: &Served<S, R>) -> Self {
        served.security.clone()
    }
}

/// The routes with no codes and the development environment. Only tests call this (PICK-021,
/// FEE-016).
pub fn confirm_routes<S, R>(route: ConfirmRoute<S, R>) -> Router
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    confirm_routes_with(route, None)
}

/// The routes with `codes` in the development environment, where draft terms may be shown. Only
/// tests and [`confirm_routes`] call this; the server uses [`confirm_routes_for_env`] (SEC-027).
pub fn confirm_routes_with<S, R>(route: ConfirmRoute<S, R>, codes: Option<PressCodes>) -> Router
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    confirm_routes_for_env((route, codes), Environment::Dev)
}

/// The routes the server mounts: the page, its press and "Text me a code", behind `no-store` and
/// the refusal of requests from other sites. Only the page carries [`StripeConfirmCsp`]. Without
/// `codes`, a press that owes one is refused (SEC-012, SEC-014, SEC-019, SEC-027, SEC-034,
/// SEC-042).
pub fn confirm_routes_for_env<S, R>(
    (route, codes): (ConfirmRoute<S, R>, Option<PressCodes>),
    environment: Environment,
) -> Router
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    let security = WebSecurity::new(route.hooks.pool.clone(), Arc::clone(&route.hooks.clock));
    let terms = ConfirmTerms::served(environment, route.hooks.mode);
    let state = Served::new(route, security.clone(), codes, terms);
    Router::new()
        .route(CONFIRM_ROUTE, get(load::<S, R>).post(press::<S, R>))
        .route(CONFIRM_SEND_ROUTE, post(send_code::<S, R>))
        .route_layer(from_fn(note_request_site))
        .with_state(state)
        .layer(from_fn(no_store))
        .layer(from_fn_with_state(security, refuse_cross_site))
}
