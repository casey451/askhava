//! The served "Sign-in methods" page of the owner portal (SEC-005, SEC-006, SEC-007, SEC-034,
//! SEC-042, SEC-043, SEC-048, D-098; Hermes L-0437).
//!
//! [`routes`] serves `portals`' `owner_factors`: `GET` [`OWNER_SECURITY_ROUTE`] (reads only) and
//! the `POST`s that add a passkey, add and confirm an authenticator app, and remove a method. The
//! layers and their order are `owner_ai_routes`': every answer is `no-store`; every `POST` passes
//! `refuse_cross_site` and the CSRF form check before the owner-session check. A `POST` with no
//! second factor from the last 5 minutes is a 401 with the step-up form (one `authz_denied`
//! event) and changes nothing; a refused change is a 400 with the page's error summary.
//! [`OWNER_PASSWORD_ROUTE`] changes the password under the same layers (SEC-043, D-7686).

use std::sync::Arc;

use axum::extract::{Extension, FromRef, State};
use axum::http::StatusCode;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use jiff::Timestamp;
use laftly_core::api::{Clock, SystemClock, brand};
use laftly_portals::api::{
    ButtonForm, CookieJar, CsrfField, CsrfForm, FactorNote, NewMethod,
    OWNER_ADD_PASSKEY_OPTIONS_ROUTE, OWNER_ADD_PASSKEY_ROUTE, OWNER_ADD_TOTP_ROUTE,
    OWNER_CONFIRM_TOTP_ROUTE, OWNER_PASSWORD_ROUTE, OWNER_REMOVE_FACTOR_ROUTE,
    OWNER_SECURITY_ROUTE, OwnerAction, OwnerAuth, OwnerAuthError, OwnerPrincipal, PasswordNote,
    WebSecurity, change_owner_password, confirm_owner_totp, csrf_token,
    finish_passkey_registration, new_authenticator_page, new_password_problem, no_store,
    owner_password_page, owner_security_page, passkey_registration_options, recover_with_method,
    refuse_cross_site, remove_owner_factor, require_owner_step_up, start_owner_totp,
};
use laftly_privacy::api::Vault;
use serde::Deserialize;
use sqlx::pool::PoolConnection;
use sqlx::types::Uuid;
use sqlx::{PgPool, Postgres};

use crate::owner_signin::{
    Issued, OwnerSite, note_owner_site, owner_auth, require_owner, stale_factor, step_up_limited,
};

#[derive(Clone)]
struct Factors {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
    auth: Arc<OwnerAuth>,
}

impl FromRef<Factors> for WebSecurity {
    fn from_ref(factors: &Factors) -> Self {
        factors.security.clone()
    }
}

/// The browser's passkey answer to challenge `challenge` (`static/passkey_add.ts`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasskeyBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    challenge: String,
    #[serde(default)]
    passkey: String,
    #[serde(default)]
    recovery_code: String,
}

/// The first code of the authenticator whose key challenge `challenge` holds.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CodeBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    challenge: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    recovery_code: String,
}

/// The method to remove, by its row ID.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    factor: String,
}

/// The password change: the current password, the new one and its repeat, as typed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordBody {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    current: String,
    #[serde(default)]
    new: String,
    #[serde(default)]
    again: String,
}

impl CsrfField for PasswordBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl CsrfField for PasskeyBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl CsrfField for CodeBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl CsrfField for RemoveBody {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The routes `build_router` merges, over `pool`; `vault` seals a new authenticator's key, and with
/// none only a passkey can be added (L-0393).
pub fn routes(pool: PgPool, vault: Option<Arc<Vault>>) -> Router {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    let state = Factors {
        pool,
        clock,
        security: security.clone(),
        auth: Arc::new(owner_auth(brand().domain(), vault)),
    };
    Router::new()
        .route(OWNER_SECURITY_ROUTE, get(page))
        .route(OWNER_ADD_PASSKEY_OPTIONS_ROUTE, post(passkey_options))
        .route(OWNER_ADD_PASSKEY_ROUTE, post(add_passkey))
        .route(OWNER_ADD_TOTP_ROUTE, post(add_authenticator))
        .route(OWNER_CONFIRM_TOTP_ROUTE, post(confirm_authenticator))
        .route(OWNER_REMOVE_FACTOR_ROUTE, post(remove))
        .route(OWNER_PASSWORD_ROUTE, get(password).post(change_password))
        .route_layer(from_fn(note_owner_site))
        .with_state(state)
        .layer(from_fn_with_state(security, refuse_cross_site))
        .layer(from_fn(no_store))
}

/// A failed read or render: a bare 500, logged once here without values (R5).
fn failed(what: &'static str) -> Response {
    tracing::warn!(what, "owner sign-in methods failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// One owner request: who, when, the page's CSRF token and a connection.
struct Asked {
    principal: OwnerPrincipal,
    now: Timestamp,
    csrf: String,
    db: PoolConnection<Postgres>,
}

/// The owner behind `jar`, or the refusal to send.
async fn asked(state: &Factors, jar: &CookieJar, site: &OwnerSite) -> Result<Asked, Box<Response>> {
    let now = state.clock.now();
    let principal = require_owner(&state.pool, jar, site, now).await?;
    let csrf = csrf_token(jar).ok_or_else(|| Box::new(failed("csrf token")))?;
    let db = state.pool.acquire().await;
    let db = db.map_err(|_| Box::new(failed("database")))?;
    Ok(Asked {
        principal,
        now,
        csrf,
        db,
    })
}

/// The page saying `note`: 400 after a refusal, else 200 (A11Y-030).
async fn shown(mut a: Asked, note: Option<FactorNote>) -> Response {
    let refused = note.is_some_and(FactorNote::refused);
    let status = [StatusCode::OK, StatusCode::BAD_REQUEST][usize::from(refused)];
    match owner_security_page(&mut a.db, &a.principal, (&a.csrf, note), a.now).await {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("page"),
    }
}

/// What a failed change answers: the step-up form as a 401 for a stale factor, the page with
/// `refused` for a refusal, else a 500.
async fn not_changed(
    (pool, jar): (&PgPool, &CookieJar),
    a: Asked,
    (error, refused): (OwnerAuthError, FactorNote),
) -> Response {
    match error {
        OwnerAuthError::NeedsFreshFactor => {
            let now = a.now;
            drop(a.db);
            stale_factor(pool, jar, now).await
        }
        OwnerAuthError::Refused | OwnerAuthError::Passkey => shown(a, Some(refused)).await,
        OwnerAuthError::Vault => shown(a, Some(FactorNote::NoVault)).await,
        _ => failed("change"),
    }
}

/// `GET` [`OWNER_SECURITY_ROUTE`]: the owner's methods, for the owner only (SEC-006, SEC-034).
async fn page(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
) -> Response {
    match asked(&state, &jar, &site).await {
        Ok(a) => shown(a, None).await,
        Err(refused) => *refused,
    }
}

/// `POST` [`OWNER_ADD_PASSKEY_OPTIONS_ROUTE`]: a passkey registration challenge as JSON for
/// `passkey_add.ts`; a bare 401 for a stale factor, which the script answers with the step-up page.
async fn passkey_options(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(_): CsrfForm<ButtonForm>,
) -> Response {
    let mut a = match asked(&state, &jar, &site).await {
        Ok(a) => a,
        Err(refused) => return *refused,
    };
    let party = (state.auth.as_ref(), OWNER_ADD_PASSKEY_OPTIONS_ROUTE);
    match passkey_registration_options(&mut a.db, &a.principal, party, a.now).await {
        Ok((challenge, options)) => Json(Issued {
            challenge: challenge.to_string(),
            options,
        })
        .into_response(),
        Err(OwnerAuthError::NeedsFreshFactor) => StatusCode::UNAUTHORIZED.into_response(),
        Err(OwnerAuthError::Passkey) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        Err(_) => failed("passkey challenge"),
    }
}

/// `POST` [`OWNER_ADD_PASSKEY_ROUTE`]: registers the browser's passkey (SEC-005, SEC-043, D-098).
async fn add_passkey(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<PasskeyBody>,
) -> Response {
    let mut a = match asked(&state, &jar, &site).await {
        Ok(a) => a,
        Err(refused) => return *refused,
    };
    // An unreadable ID names no challenge, so `portals` refuses it after the step-up check.
    let challenge = Uuid::try_parse(body.challenge.trim()).unwrap_or_default();
    if a.principal.recovery_open(a.now) {
        let proof = (
            challenge,
            NewMethod::Passkey(&body.passkey),
            body.recovery_code.as_str(),
        );
        return recovered(&state, (&jar, &site), a, proof).await;
    }
    let party = state.auth.as_ref();
    let answer = (party, challenge, body.passkey.as_str(), site.matched());
    match finish_passkey_registration(&mut a.db, &a.principal, answer, a.now).await {
        Ok(()) => shown(a, Some(FactorNote::Added)).await,
        Err(error) => not_changed((&state.pool, &jar), a, (error, FactorNote::PasskeyFailed)).await,
    }
}

/// `POST` [`OWNER_ADD_TOTP_ROUTE`]: makes an authenticator key and shows it once; nothing is
/// registered yet (SEC-007, L-0437).
async fn add_authenticator(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(_): CsrfForm<ButtonForm>,
) -> Response {
    let mut a = match asked(&state, &jar, &site).await {
        Ok(a) => a,
        Err(refused) => return *refused,
    };
    let party = (state.auth.as_ref(), site.matched());
    match start_owner_totp(&mut a.db, &a.principal, party, a.now).await {
        Ok(new) => match new_authenticator_page(&a.csrf, &new, a.principal.recovery_open(a.now)) {
            Ok(html) => Html(html).into_response(),
            Err(_) => failed("key page"),
        },
        Err(error) => not_changed((&state.pool, &jar), a, (error, FactorNote::NoVault)).await,
    }
}

/// `POST` [`OWNER_CONFIRM_TOTP_ROUTE`]: registers the authenticator whose code was typed (SEC-007,
/// SEC-043, L-0437).
async fn confirm_authenticator(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<CodeBody>,
) -> Response {
    let mut a = match asked(&state, &jar, &site).await {
        Ok(a) => a,
        Err(refused) => return *refused,
    };
    let challenge = Uuid::try_parse(body.challenge.trim()).unwrap_or_default();
    if a.principal.recovery_open(a.now) {
        let proof = (
            challenge,
            NewMethod::Authenticator(&body.code),
            body.recovery_code.as_str(),
        );
        return recovered(&state, (&jar, &site), a, proof).await;
    }
    let party = state.auth.as_ref();
    let answer = (party, challenge, body.code.as_str(), site.matched());
    match confirm_owner_totp(&mut a.db, &a.principal, answer, a.now).await {
        Ok(()) => shown(a, Some(FactorNote::Added)).await,
        Err(error) => not_changed((&state.pool, &jar), a, (error, FactorNote::WrongCode)).await,
    }
}

/// The method a recovery session adds with a second paper code (SEC-007, D-7680). Each try counts
/// as a step-up try first, so codes cannot be guessed; past the limit the session ends.
async fn recovered(
    state: &Factors,
    (jar, site): (&CookieJar, &OwnerSite),
    a: Asked,
    (challenge, method, code): (Uuid, NewMethod<'_>, &str),
) -> Response {
    let Asked {
        principal,
        now,
        csrf,
        db,
    } = a;
    drop(db);
    if let Some(ended) = step_up_limited(&state.pool, (jar, &principal, site), now).await {
        return ended;
    }
    let Ok(db) = state.pool.acquire().await else {
        return failed("database");
    };
    let mut a = Asked {
        principal,
        now,
        csrf,
        db,
    };
    let proof = (state.auth.as_ref(), challenge, method, code, site.matched());
    match recover_with_method(&mut a.db, &a.principal, proof, a.now).await {
        Ok(note) => shown(a, Some(note)).await,
        Err(error) => not_changed((&state.pool, jar), a, (error, FactorNote::Gone)).await,
    }
}

/// `POST` [`OWNER_REMOVE_FACTOR_ROUTE`]: removes one method while two stay (SEC-007, SEC-043).
async fn remove(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<RemoveBody>,
) -> Response {
    let mut a = match asked(&state, &jar, &site).await {
        Ok(a) => a,
        Err(refused) => return *refused,
    };
    let factor = Uuid::try_parse(body.factor.trim()).unwrap_or_default();
    let which = (factor, site.matched());
    match remove_owner_factor(&mut a.db, &a.principal, which, a.now).await {
        Ok(note) => shown(a, Some(note)).await,
        Err(error) => not_changed((&state.pool, &jar), a, (error, FactorNote::Gone)).await,
    }
}

/// The password page saying `note`: 400 after a refusal, else 200 (A11Y-030).
fn password_shown(csrf: &str, note: Option<PasswordNote>, recovery: bool) -> Response {
    let refused = note.is_some_and(|n| n != PasswordNote::Changed);
    let status = [StatusCode::OK, StatusCode::BAD_REQUEST][usize::from(refused)];
    match owner_password_page(csrf, note, recovery) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("password page"),
    }
}

/// `GET` [`OWNER_PASSWORD_ROUTE`]: the form, or why a recovery session has none (SEC-043, D-7680).
async fn password(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
) -> Response {
    match asked(&state, &jar, &site).await {
        Ok(a) => password_shown(&a.csrf, None, a.principal.by_recovery(a.now)),
        Err(refused) => *refused,
    }
}

/// `POST` [`OWNER_PASSWORD_ROUTE`] (SEC-043): the fresh factor first, then what is wrong with the new
/// password alone, which costs no try, then one step-up try, then the current password.
async fn change_password(
    State(state): State<Factors>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<PasswordBody>,
) -> Response {
    let mut a = match asked(&state, &jar, &site).await {
        Ok(a) => a,
        Err(refused) => return *refused,
    };
    let action = (OwnerAction::Settings, site.matched());
    if let Err(error) = require_owner_step_up(&mut a.db, &a.principal, action, a.now).await {
        return not_changed((&state.pool, &jar), a, (error, FactorNote::Gone)).await;
    }
    if let Some(problem) = new_password_problem(&body.new, &body.again) {
        return password_shown(&a.csrf, Some(problem), false);
    }
    let Asked {
        principal,
        now,
        csrf,
        db,
    } = a;
    drop(db);
    if let Some(ended) = step_up_limited(&state.pool, (&jar, &principal, &site), now).await {
        return ended;
    }
    let Ok(mut db) = state.pool.acquire().await else {
        return failed("database");
    };
    let change = (body.current.as_str(), body.new.as_str(), site.matched());
    let note = match change_owner_password(&mut db, &principal, change, now).await {
        Ok(()) => PasswordNote::Changed,
        Err(OwnerAuthError::Refused) => PasswordNote::WrongCurrent,
        Err(OwnerAuthError::SamePassword) => PasswordNote::Same,
        Err(OwnerAuthError::WeakPassword(problem)) => PasswordNote::Weak(problem),
        Err(_) => return failed("password change"),
    };
    password_shown(&csrf, Some(note), false)
}
