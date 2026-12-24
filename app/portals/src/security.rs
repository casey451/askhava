//! The shared web security every browser-facing router uses (SEC-009, SEC-011, SEC-012, SEC-013,
//! SEC-034, SEC-042, SEC-048, D-480, D-943).
//!
//! [`security_headers`] sets the SEC-012 headers on every response (`server` layers it over the
//! whole app); [`no_store`] adds `Cache-Control: no-store` on contact and photo pages (SEC-034).
//! The CSP allows scripts, styles, images and fonts from the app's own origin only, so no
//! third-party script or font host can load (SEC-013). [`refuse_cross_site`] turns away a
//! state-changing request a browser marks as cross-site by `Sec-Fetch-Site` or `Origin`; it is
//! layered on the portal and site routers, never on webhooks, whose callers send neither header.
//! [`CsrfForm`] parses a posted form and refuses it unless its `csrf` field matches the request's
//! own cookie. Each refusal is a 403 and a security event: one log line with kind, route template,
//! request ID and actor reference only, and a row whose count per kind over the last hour raises
//! one High alert at [`EVENTS_PER_HOUR_ALERT`], at most one per kind per hour (SEC-048).
//! Autoescaping is never turned off (SEC-011): the template scan in `scripts/check_rust_rules.py`
//! and this file's test guard it.
//!
//! [`admit_security_event`] caps the rows before any pool connection is taken (SEC-048, D-2207,
//! D-3445): at most N rows per minute per (kind, client address as SEC-040 reads it, route), and
//! at most N per (kind, route) across all addresses, so a forged client-address header buys no
//! fresh cap. The rest are only counted, one log line per minute with the count and no address.
//! N is [`configure_security_events`]'s setting, never below [`EVENTS_PER_HOUR_ALERT`], so the
//! hourly burst alert still fires from the stored rows.
//!
//! The one exception to the own-origin CSP is the business Confirm page (FEE-014, D-1480 (c),
//! D-3813): its route puts [`StripeConfirmCsp`] on its response, and [`security_headers`] then
//! sends [`CONFIRM_CONTENT_SECURITY_POLICY`], the same policy plus Stripe.js from
//! `https://js.stripe.com` in `script-src` and `frame-src`, `https://hooks.stripe.com` (the bank
//! approval) in `frame-src` and `https://api.stripe.com` in `connect-src`. The layer reads the marker from the response's extensions, never a header a
//! handler wrote, and the marker never reaches the wire; every other response, error pages
//! included, gets [`CONTENT_SECURITY_POLICY`]. Guarded by `src/tests/csp_marker.rs`.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, RwLock};

use axum::body::{Body, Bytes};
use axum::extract::{
    ConnectInfo, Form, FromRef, FromRequest, FromRequestParts, MatchedPath, Request, State,
};
use axum::http::header::{self, HeaderName, HeaderValue};
use axum::http::request::Parts;
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, IntoResponseParts, Response, ResponseParts};
use axum_extra::extract::cookie::CookieJar;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::{ClientIpPolicy, Clock};
use laftly_ops::api::{NewAlert, Severity, raise_alert};
use serde::de::{DeserializeOwned, IgnoredAny};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};
use tracing::Instrument;
use tracing::instrument::WithSubscriber;

use crate::session::{PortalsError, csrf_matches, current_session};

/// The `Content-Security-Policy`: own origin only, no inline or eval script, no plugins, no
/// framing (SEC-012, SEC-013). A page that needs an inline script adds a per-response nonce.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; \
    style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; form-action 'self'; \
    base-uri 'none'; object-src 'none'; frame-ancestors 'none'";
/// The Confirm page's policy: [`CONTENT_SECURITY_POLICY`] plus Stripe.js, a bank's 3-D Secure step
/// (`https://hooks.stripe.com`, D-7662) and Stripe's API, with no inline or eval script (SEC-012,
/// FEE-014, D-3813). Sent only on a response carrying [`StripeConfirmCsp`].
pub const CONFIRM_CONTENT_SECURITY_POLICY: &str = "default-src 'self'; \
    script-src 'self' https://js.stripe.com; style-src 'self'; img-src 'self'; font-src 'self'; \
    connect-src 'self' https://api.stripe.com; frame-src 'self' https://js.stripe.com \
    https://hooks.stripe.com; \
    form-action 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'";
/// One year with subdomains and no `preload`: the app is the only HSTS source (SEC-012, SEC-054).
pub const STRICT_TRANSPORT_SECURITY: &str = "max-age=31536000; includeSubDomains";
/// Camera, microphone and geolocation off (SEC-012).
pub const PERMISSIONS_POLICY: &str = "camera=(), microphone=(), geolocation=()";

const SECURITY_HEADERS: [(HeaderName, &str); 5] = [
    (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
    (header::STRICT_TRANSPORT_SECURITY, STRICT_TRANSPORT_SECURITY),
    (
        HeaderName::from_static("permissions-policy"),
        PERMISSIONS_POLICY,
    ),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    // Sent on every page, which covers every token page (SEC-012, SEC-033).
    (header::REFERRER_POLICY, "no-referrer"),
];

/// Within an hour, the count of one security event kind that raises its High alert (SEC-048,
/// TD-SEC-26, D-943).
pub const EVENTS_PER_HOUR_ALERT: i64 = 50;

/// The default and the floor of the security-event cap: [`EVENTS_PER_HOUR_ALERT`] as a row
/// count (SEC-048, D-2207).
pub const SECURITY_EVENT_CAP_FLOOR: u32 = 50;
const _: () = assert!(SECURITY_EVENT_CAP_FLOOR as i64 == EVENTS_PER_HOUR_ALERT);

/// The rows per minute each cap key may store; [`configure_security_events`] sets it.
static EVENT_CAP: AtomicU32 = AtomicU32::new(SECURITY_EVENT_CAP_FLOOR);
/// How the client address is read (SEC-040); unset, the default policy.
static CLIENT_IP: RwLock<Option<ClientIpPolicy>> = RwLock::new(None);
/// This process's per-minute counts.
static WINDOW: LazyLock<Mutex<CapWindow>> = LazyLock::new(Mutex::default);

/// The cap a setting gives: `None` is [`SECURITY_EVENT_CAP_FLOOR`], and a lower value is raised
/// to it, since the burst alert counts stored rows (SEC-048, D-2207).
#[must_use]
pub fn security_event_cap(setting: Option<u32>) -> u32 {
    setting.map_or(SECURITY_EVENT_CAP_FLOOR, |n| {
        n.max(SECURITY_EVENT_CAP_FLOOR)
    })
}

/// The process-wide setter `server`'s `main` calls once at start-up (D-3134): the cap from
/// `LAFTLY_SECURITY_EVENTS_PER_MINUTE` (a value below the floor is raised and logged) and the
/// SEC-040 client-address policy. Never called (tests), the floor and the default policy hold.
/// Returns the cap in force.
pub fn configure_security_events(setting: Option<u32>, client_ip: ClientIpPolicy) -> u32 {
    let cap = security_event_cap(setting);
    if let Some(asked) = setting.filter(|&n| n < cap) {
        tracing::warn!(
            asked,
            cap,
            "security event cap raised to the alert threshold"
        );
    }
    EVENT_CAP.store(cap, Ordering::Relaxed);
    *CLIENT_IP.write().unwrap_or_else(PoisonError::into_inner) = Some(client_ip);
    cap
}

/// The request's client address as SEC-040 takes it: the configured policy over the headers and
/// the socket peer (`0.0.0.0` when the router was served without connect info).
#[must_use]
pub fn security_event_client(request: &Request) -> IpAddr {
    client_of(request.headers(), request.extensions())
}

/// [`security_event_client`] as a handler's argument, for a limit counted per address (SEC-014,
/// SEC-040, D-7640).
#[derive(Debug, Clone, Copy)]
pub struct ClientAddress(pub(crate) IpAddr);

impl<S: Send + Sync> FromRequestParts<S> for ClientAddress {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Self(client_of(&parts.headers, &parts.extensions)))
    }
}

/// The client address of a request with `headers` and `extensions` (SEC-040).
fn client_of(headers: &HeaderMap, extensions: &Extensions) -> IpAddr {
    let peer = extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |info| info.0.ip());
    let policy = CLIENT_IP.read().unwrap_or_else(PoisonError::into_inner);
    match policy.as_ref() {
        Some(policy) => policy.client_ip(headers, peer),
        None => ClientIpPolicy::from_pairs(std::iter::empty())
            .map_or(peer, |policy| policy.client_ip(headers, peer)),
    }
}

/// Whether a security event of `kind` from `client` on `route` at `now` may store its row: true
/// for the first N per (kind, client, route) and per (kind, route) in its minute; the rest are
/// counted and logged once per minute, count only (SEC-048, SEC-016, D-2207). Checked before any
/// pool connection is taken; the 403 is the caller's either way. The count of a minute is logged
/// when the first event of a later minute arrives (no timer, D-3472): after a flood's last minute
/// it waits for the next security event, and none is lost from the rows or the hourly alert.
pub fn admit_security_event(
    kind: SecurityEventKind,
    client: IpAddr,
    route: &str,
    now: Timestamp,
) -> bool {
    let minute = now.as_second().div_euclid(60);
    let cap = EVENT_CAP.load(Ordering::Relaxed);
    let mut window = WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    window.roll(minute);
    window.admit(minute, (kind, client, route), cap)
}

/// The per-minute counts. Keys carry their minute, so a request timed by an earlier clock counts
/// in its own minute; a new latest minute drops keys older than the minute before it and logs
/// the held counts of earlier minutes (only then, D-3472). A key per address is made only while
/// its route is under the ceiling, so a minute holds at most N address keys per kind and route.
#[derive(Default)]
struct CapWindow {
    latest: i64,
    rows: HashMap<(i64, SecurityEventKind, IpAddr, String), u32>,
    routes: HashMap<(i64, SecurityEventKind, String), u32>,
    held: HashMap<i64, u64>,
}

impl CapWindow {
    fn roll(&mut self, minute: i64) {
        if minute <= self.latest {
            return;
        }
        self.latest = minute;
        self.rows.retain(|key, _| key.0 >= minute - 1);
        self.routes.retain(|key, _| key.0 >= minute - 1);
        for (held_minute, held) in self.held.extract_if(|key, _| *key < minute) {
            tracing::warn!(
                minute = held_minute,
                held,
                "security events over the cap counted, not stored"
            );
        }
    }

    fn admit(&mut self, minute: i64, key: (SecurityEventKind, IpAddr, &str), cap: u32) -> bool {
        let (kind, client, route) = key;
        let route_key = (minute, kind, route.to_owned());
        let route_rows = self.routes.get(&route_key).copied().unwrap_or(0);
        let client_key = (minute, kind, client, route.to_owned());
        let client_rows = self.rows.get(&client_key).copied().unwrap_or(0);
        if route_rows >= cap || client_rows >= cap {
            *self.held.entry(minute).or_default() += 1;
            return false;
        }
        self.routes.insert(route_key, route_rows + 1);
        self.rows.insert(client_key, client_rows + 1);
        true
    }
}

/// The response marker of the business Confirm page, the one page that loads Stripe.js
/// (FEE-014, SEC-012, D-3813). Only the Confirm route returns it, as a response part:
/// `(StripeConfirmCsp, page).into_response()`. It lives in the response's extensions, so no
/// handler header can stand in for it and it is never sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripeConfirmCsp;

impl IntoResponseParts for StripeConfirmCsp {
    type Error = std::convert::Infallible;

    fn into_response_parts(self, mut parts: ResponseParts) -> Result<ResponseParts, Self::Error> {
        parts.extensions_mut().insert(self);
        Ok(parts)
    }
}

/// Middleware: the SEC-012 headers on every response, replacing any a handler set. The CSP is
/// [`CONTENT_SECURITY_POLICY`], or [`CONFIRM_CONTENT_SECURITY_POLICY`] when the response carries
/// [`StripeConfirmCsp`] (SEC-012, SEC-013, D-3813).
pub async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    for (name, value) in SECURITY_HEADERS {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    if response.extensions().get::<StripeConfirmCsp>().is_some() {
        response.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CONFIRM_CONTENT_SECURITY_POLICY),
        );
    }
    response
}

/// Middleware for every page showing a homeowner's contact details or job photos:
/// `Cache-Control: no-store` (SEC-034).
pub async fn no_store(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// What the refusals need: the pool for the security event and the clock (SEC-048).
#[derive(Clone)]
pub struct WebSecurity {
    pool: PgPool,
    clock: Arc<dyn Clock>,
}

impl WebSecurity {
    /// The refusals' state over `pool`, timed by `clock`.
    #[must_use]
    pub fn new(pool: PgPool, clock: Arc<dyn Clock>) -> Self {
        Self { pool, clock }
    }

    /// The one 403 for `site`, recorded as a `kind` event. It is `no-store` here, so no router's
    /// layer order can leave the header off (SEC-034, Hermes L-0158, L-3328).
    async fn refuse(&self, kind: SecurityEventKind, site: EventSite) -> Response {
        let refusal = Refusal {
            kind,
            route: site.route,
            request_id: site.request_id,
            client: site.client,
            actor_ref: None,
        };
        let now = self.clock.real_now();
        record(&self.pool, refusal, Some(site.jar), now).await;
        let kept = [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))];
        (StatusCode::FORBIDDEN, kept).into_response()
    }
}

/// A refused request, for [`record_refusal`]: code names and IDs only, and the client address,
/// which keys the cap and is never stored or logged (SEC-048, SEC-040).
#[derive(Debug, Clone)]
pub struct Refusal {
    /// What was refused.
    pub kind: SecurityEventKind,
    /// The matched route template, such as `/q/{token}`, or `unmatched`.
    pub route: String,
    /// The request's `x-request-id`, when it was a UUID.
    pub request_id: Option<Uuid>,
    /// The client address as [`security_event_client`] reads it.
    pub client: IpAddr,
    /// The session or record ID of the actor, when known.
    pub actor_ref: Option<Uuid>,
}

/// Records `refusal` at `now` as one security event, once [`admit_security_event`] lets it in; a
/// failure to record is logged once and never changes the caller's answer (SEC-048).
///
/// The write runs in a task of its own, which this waits for: a client that hangs up, or the
/// request's time limit, ends the wait and not the write, so an admitted event is never lost with
/// its request (Hermes L-0170). The cap is checked before the task exists, so a flood starts at most
/// the cap's tasks a minute per route.
pub async fn record_refusal(pool: &PgPool, refusal: Refusal, now: Timestamp) {
    record(pool, refusal, None, now).await;
}

/// [`record_refusal`], naming as the actor the live session `cookies` hold when given.
async fn record(pool: &PgPool, refusal: Refusal, cookies: Option<CookieJar>, now: Timestamp) {
    if !admit_security_event(refusal.kind, refusal.client, &refusal.route, now) {
        return;
    }
    let write = store_refusal(pool.clone(), refusal, cookies, now);
    let write = write.in_current_span().with_current_subscriber();
    if tokio::spawn(write).await.is_err() {
        tracing::error!("the security event's write stopped");
    }
}

/// The body of [`record`]'s task: the event on a connection of its own.
async fn store_refusal(pool: PgPool, refusal: Refusal, cookies: Option<CookieJar>, now: Timestamp) {
    let mut event = SecurityEvent {
        kind: refusal.kind,
        route: &refusal.route,
        request_id: refusal.request_id,
        actor_ref: refusal.actor_ref,
    };
    let Ok(mut db) = pool.acquire().await else {
        return event.log_failure(&PortalsError::Database);
    };
    if let Some(jar) = cookies {
        // The session's row ID only, never the phone or name behind it (SEC-048).
        event.actor_ref = match current_session(&mut db, &jar, now).await {
            Ok(session) => session.map(|session| session.id()),
            Err(_) => None,
        };
    }
    if let Err(error) = record_security_event(&mut db, &event, now).await {
        event.log_failure(&error);
    }
}

/// The route template, request ID and cookies of a request, never its path (SEC-048, SEC-033).
/// The cookies only find the session whose row ID is the event's actor reference; the client
/// address only keys the cap and is never stored or logged.
struct EventSite {
    route: String,
    request_id: Option<Uuid>,
    jar: CookieJar,
    client: IpAddr,
}

tokio::task_local! {
    /// The ID of the request this task is answering, as [`refuse_cross_site`] read it.
    static REQUEST_ID: Option<Uuid>;
}

/// SEC-048 (L-0282): the `x-request-id` of the request being answered, for an event stored where
/// no request is in hand; `None` when it was not a UUID, so no other text can reach the event
/// (PRIV-016), or outside a route behind [`refuse_cross_site`].
pub(crate) fn current_request_id() -> Option<Uuid> {
    REQUEST_ID.try_with(|id| *id).unwrap_or_default()
}

/// The request's `x-request-id`, when it is a UUID (SEC-048, PRIV-016).
fn request_id_of(headers: &HeaderMap) -> Option<Uuid> {
    let id = headers.get("x-request-id")?;
    Uuid::try_parse_ascii(id.as_bytes()).ok()
}

impl EventSite {
    fn of(request: &Request) -> Self {
        let route = request
            .extensions()
            .get::<MatchedPath>()
            .map_or("unmatched", MatchedPath::as_str);
        Self {
            route: route.to_owned(),
            request_id: request_id_of(request.headers()),
            jar: CookieJar::from_headers(request.headers()),
            client: security_event_client(request),
        }
    }
}

/// Whether a request that changes state comes from another site (SEC-042, SEC-012, D-4292).
///
/// When `Sec-Fetch-Site` is present it alone decides, since a page cannot set it: `same-origin`
/// is not cross-site whatever `Origin` says, and `same-site`, `cross-site`, `none` or any other
/// value is. This matters because every page sends `Referrer-Policy: no-referrer`, and under that
/// policy the Fetch standard's "append a request `Origin` header" serializes the origin of every
/// non-`GET`/`HEAD` request whose mode is not `cors` (every HTML form post) as `null`, so a
/// browser's own form post arrives as `Sec-Fetch-Site: same-origin` with `Origin: null`.
///
/// Without `Sec-Fetch-Site` (a browser before Fetch Metadata), `Origin: https://<host>` is not
/// cross-site; `Origin: null` is not refused here and is left to the route's token check; any
/// other `Origin` (a plain `http://` one too, as the app is served over HTTPS only), or none, is
/// cross-site. The `null` fallback is safe only because every route behind this check also
/// checks the CSRF token bound to the `__Host-` session or pre-session cookie (`CsrfForm`,
/// `csrf_matches`), and that `SameSite=Lax` cookie is not sent on a cross-site `POST` (SEC-009).
#[must_use]
pub fn is_cross_site(headers: &HeaderMap, host: Option<&str>) -> bool {
    if let Some(site) = headers.get("sec-fetch-site") {
        return site.as_bytes() != b"same-origin";
    }
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    if origin.as_bytes() == b"null" {
        return false;
    }
    let origin_host = origin
        .to_str()
        .ok()
        .and_then(|origin| origin.strip_prefix("https://"));
    !matches!((origin_host, host), (Some(origin), Some(host)) if origin.eq_ignore_ascii_case(host))
}

/// Middleware: a cross-site POST, PUT, PATCH or DELETE is refused with a 403 and a
/// `csrf_rejected` security event (SEC-042, SEC-048, TD-SEC-21). Every other request is answered
/// with its ID kept for [`current_request_id`].
pub async fn refuse_cross_site(
    State(security): State<WebSecurity>,
    request: Request,
    next: Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .or_else(|| request.uri().authority().map(|a| a.as_str()));
    if request.method().is_safe() || !is_cross_site(request.headers(), host) {
        let id = request_id_of(request.headers());
        return REQUEST_ID.scope(id, next.run(request)).await;
    }
    let site = EventSite::of(&request);
    security.refuse(SecurityEventKind::CsrfRejected, site).await
}

/// A posted form type that carries the page's CSRF token in its `csrf` field (SEC-009).
pub trait CsrfField {
    /// The token the form posted.
    fn csrf(&self) -> &str;
}

/// A form whose only field is its CSRF token: an action page's single button (SEC-009, SEC-026).
/// A post without the field reaches the check as an empty token and is refused with a 403.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonForm {
    #[serde(default)]
    csrf: String,
}

impl CsrfField for ButtonForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// A posted form whose CSRF token matched the request's own session or pre-session cookie
/// (SEC-009, SEC-042). A missing or wrong token is a 403 and a `csrf_rejected` security event; a
/// form the server cannot parse is axum's own 4xx, and one with two `csrf` fields a 422
/// (SEC-010). Forms post with `novalidate` and keep their
/// submit button enabled; a double submit is the handler's idempotency key's to refuse (A11Y-030,
/// A11Y-031).
#[derive(Debug)]
pub struct CsrfForm<T>(pub T);

impl<S, T> FromRequest<S> for CsrfForm<T>
where
    S: Send + Sync,
    T: DeserializeOwned + CsrfField + Send,
    WebSecurity: FromRef<S>,
{
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Response> {
        let site = EventSite::of(&request);
        let form = read_once::<S, T>(request, state).await.map_err(|r| *r)?;
        if csrf_matches(&site.jar, form.csrf()) {
            return Ok(Self(form));
        }
        let security = WebSecurity::from_ref(state);
        Err(security.refuse(SecurityEventKind::CsrfRejected, site).await)
    }
}

/// A posted form's `csrf` field alone: serde refuses it given twice, and [`read_once`] then parses the
/// same body into its own strict type, which refuses every field it does not name (SEC-010).
#[derive(serde::Deserialize)]
struct TokenOnce {
    #[serde(default)]
    csrf: IgnoredAny,
}

/// The posted form, refused with a 422 when it carries `csrf` more than once: a form type that reads
/// its fields by hand cannot let one through, and the check never has two tokens to choose from
/// (SEC-010, Hermes L-0015).
async fn read_once<S, T>(request: Request, state: &S) -> Result<T, Box<Response>>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    let (parts, body) = request.into_parts();
    let head = Request::from_parts(parts.clone(), body);
    let bytes = Bytes::from_request(head, state)
        .await
        .map_err(|refused| Box::new(refused.into_response()))?;
    let again = |parts| Request::from_parts(parts, Body::from(bytes.clone()));
    let Form(TokenOnce { csrf: IgnoredAny }) = Form::from_request(again(parts.clone()), state)
        .await
        .map_err(|refused| Box::new(refused.into_response()))?;
    let Form(form) = Form::<T>::from_request(again(parts), state)
        .await
        .map_err(|refused| Box::new(refused.into_response()))?;
    Ok(form)
}

/// The kinds of security event SEC-048 logs and counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecurityEventKind {
    /// A failed sign-in step.
    AuthFailed,
    /// A signed-in person asked for something not theirs.
    AuthzDenied,
    /// A cross-site request or a missing or wrong CSRF token.
    CsrfRejected,
    /// A webhook whose signature did not verify.
    WebhookSignatureFailed,
}

impl SecurityEventKind {
    /// The code name stored in `portals.security_event.kind` and logged.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuthFailed => "auth_failed",
            Self::AuthzDenied => "authz_denied",
            Self::CsrfRejected => "csrf_rejected",
            Self::WebhookSignatureFailed => "webhook_signature_failed",
        }
    }

    fn alert_kind(self) -> &'static str {
        match self {
            Self::AuthFailed => "portals.auth_failed_burst",
            Self::AuthzDenied => "portals.authz_denied_burst",
            Self::CsrfRejected => "portals.csrf_rejected_burst",
            Self::WebhookSignatureFailed => "portals.webhook_signature_failed_burst",
        }
    }
}

/// One security event. Every field is a code name, a route template or an ID: there is no
/// place for a phone, a name or a path (SEC-048, PRIV-016).
#[derive(Debug, Clone, Copy)]
pub struct SecurityEvent<'a> {
    /// What happened.
    pub kind: SecurityEventKind,
    /// The matched route template, such as `/q/{token}`, or `unmatched`.
    pub route: &'a str,
    /// The request's `x-request-id`, when it was a UUID.
    pub request_id: Option<Uuid>,
    /// The session or record ID of the actor, when known.
    pub actor_ref: Option<Uuid>,
}

impl SecurityEvent<'_> {
    /// Logs once that `error` stopped this event's record: a failed burst alert, whose row is
    /// stored, reads differently from a row that is not (SEC-048, Hermes L-3322).
    pub fn log_failure(&self, error: &PortalsError) {
        let request_id = self.request_id.map(|id| id.to_string());
        let (kind, route) = (self.kind.as_str(), self.route);
        let request_id = request_id.as_deref();
        if *error == PortalsError::Alert {
            tracing::error!(%error, kind, route, request_id, "security event alert not raised");
        } else {
            tracing::error!(%error, kind, route, request_id, "security event not recorded");
        }
    }
}

/// Logs `event` once and stores it; the event that brings its kind's count over the last hour to
/// at least [`EVENTS_PER_HOUR_ALERT`] raises one High alert, unless an event of that kind in the
/// last hour already raised one, so a steady attack raises at most one alert per kind per hour
/// (SEC-048, TD-SEC-26). Returns whether it did. One lock per kind makes concurrent events count
/// one at a time, so the alert is raised once.
///
/// # Errors
///
/// [`PortalsError::Database`] or [`PortalsError::Alert`]; the event is stored even if the alert fails.
pub async fn record_security_event(
    db: &mut PgConnection,
    event: &SecurityEvent<'_>,
    now: Timestamp,
) -> Result<bool, PortalsError> {
    let request_id = event.request_id.map(|id| id.to_string());
    let actor_ref = event.actor_ref.map(|id| id.to_string());
    tracing::warn!(
        kind = event.kind.as_str(),
        route = event.route,
        request_id = request_id.as_deref(),
        actor_ref = actor_ref.as_deref(),
        "security event"
    );
    let mut tx = db.begin().await.map_err(|_| PortalsError::Database)?;
    // The lock comes first, in its own statement, so the count below sees every event committed
    // before it.
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtext($1))) AS lock"#,
        event.kind.alert_kind(),
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| PortalsError::Database)?;
    let failed = |_| PortalsError::Database;
    // L-0550: the row and its alert share a savepoint. A failed alert insert rolls both back and
    // the row is stored again without the mark, so the next event retries the alert.
    let mut step = tx.begin().await.map_err(failed)?;
    let alert = store_event(&mut step, event, now, EVENTS_PER_HOUR_ALERT).await?;
    if alert && !raise_burst(&mut step, event.kind).await {
        step.rollback().await.map_err(failed)?;
        store_event(&mut tx, event, now, i64::MAX).await?;
        tx.commit().await.map_err(failed)?;
        return Err(PortalsError::Alert);
    }
    step.commit().await.map_err(failed)?;
    tx.commit().await.map_err(failed)?;
    Ok(alert)
}

/// [`record_security_event`] for a refusal whose answer waits on its record: a failed burst alert is
/// logged here and is no error, since the row is stored and the next event retries the alert, so the
/// person still gets the refusal's own answer, never a failure page (SEC-048, D-7661).
///
/// # Errors
///
/// [`PortalsError::Database`]: the row is not stored.
pub(crate) async fn store_security_event(
    db: &mut PgConnection,
    event: &SecurityEvent<'_>,
    now: Timestamp,
) -> Result<(), PortalsError> {
    match record_security_event(db, event, now).await {
        Err(error @ PortalsError::Alert) => {
            event.log_failure(&error);
            Ok(())
        }
        recorded => recorded.map(|_| ()),
    }
}

/// Raises the High burst alert of `kind`; false when its insert failed (SEC-048).
async fn raise_burst(db: &mut PgConnection, kind: SecurityEventKind) -> bool {
    let burst = NewAlert {
        kind: kind.alert_kind(),
        severity: Severity::High,
        subject: None,
    };
    raise_alert(db, &burst).await.is_ok()
}

/// Stores the event's row, marked `raised_alert` when it is the hour's `alert_at`th event or later
/// of its kind and none is marked yet; returns the mark (SEC-048).
async fn store_event(
    db: &mut PgConnection,
    event: &SecurityEvent<'_>,
    now: Timestamp,
    alert_at: i64,
) -> Result<bool, PortalsError> {
    sqlx::query_scalar!(
        r#"WITH recent AS (
             SELECT count(*) AS events, coalesce(bool_or(raised_alert), false) AS raised
             FROM portals.security_event WHERE kind = $1 AND at > $6)
           INSERT INTO portals.security_event
             (kind, route, request_id, actor_ref, at, raised_alert)
           SELECT $1, $2, $3, $4, $5, recent.events + 1 >= $7 AND NOT recent.raised FROM recent
           RETURNING raised_alert"#,
        event.kind.as_str(),
        event.route,
        event.request_id,
        event.actor_ref,
        now.to_sqlx(),
        (now - SignedDuration::from_hours(1)).to_sqlx(),
        alert_at,
    )
    .fetch_one(&mut *db)
    .await
    .map_err(|_| PortalsError::Database)
}

/// The request ID and client address of a request, for its security events; the address only
/// keys the cap and is never stored or logged (SEC-048, SEC-040).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestSite {
    /// The request's `x-request-id`, when it is a UUID.
    pub request_id: Option<Uuid>,
    /// The client address as [`security_event_client`] reads it.
    pub client: IpAddr,
}

/// Notes the request's [`RequestSite`] in its extensions for the handlers behind this route layer
/// (SEC-048, SEC-040).
pub async fn note_request_site(mut request: Request, next: Next) -> Response {
    let request_id = request_id_of(request.headers());
    let client = security_event_client(&request);
    request
        .extensions_mut()
        .insert(RequestSite { request_id, client });
    next.run(request).await
}

#[cfg(test)]
mod tests {
    //! Autoescaping is on through the shared layout (TD-SEC-04; SEC-011).

    use askama::Template;

    #[derive(Template)]
    #[template(
        source = "{% extends \"base.html\" %}{% block title %}Test{% endblock %}\
                  {% block main %}<p>{{ text }}</p>{% endblock %}",
        ext = "html"
    )]
    struct Echo<'a> {
        text: &'a str,
    }

    /// Homeowner text with a script tag renders as text inside the shared layout (TD-SEC-04).
    #[test]
    fn homeowner_text_renders_as_text() {
        let page = Echo {
            text: "<script>alert(1)</script> & \"Fake Name\"",
        }
        .render()
        .unwrap_or_default();
        assert!(
            page.contains("<main id=\"main\""),
            "the shared layout rendered"
        );
        assert!(
            page.contains("&#60;script&#62;alert(1)&#60;/script&#62; &#38; &#34;Fake Name&#34;")
        );
        assert!(!page.contains("<script"));
    }
}
