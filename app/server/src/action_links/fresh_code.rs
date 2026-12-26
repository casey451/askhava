//! Checks for a fresh code before an email link approves or links a phone.
//!
//! [`fresh_person`] answers with the signed-in person only when their session has a business, their
//! role allows the action and they passed a code in the last 5 minutes. It runs on its own
//! connection, before the action's transaction opens, so a refusal's `authz_denied` event is kept
//! and the link stays unused.
//! Requirements: SEC-004, SEC-019, SEC-038.

use axum::http::StatusCode;
use axum::response::Response;
use jiff::Timestamp;
use laftly_portals::api::{
    ACTION_ROUTE, ActionKind, BUSINESS_STEP_UP_ROUTE, BusinessPrincipal, CookieJar,
    SensitiveChange, StepUpError, business_principal, require_step_up, session_may,
};

use super::{Links, Stop, done, failed, signed_out};

/// What [`fresh_person`] found.
pub(super) enum Fresh {
    /// The person may act now.
    Person(BusinessPrincipal),
    /// The page to send instead: sign in, or get a code first.
    First(Response),
}

/// The signed-in person who may make `change` through a `kind` link at `now`. Signed out is the
/// sign-in page; a role without the action is not found; no code in the last 5 minutes is the
/// step-up page (SEC-004, SEC-019, SEC-038).
pub(super) async fn fresh_person(
    links: &Links,
    jar: &CookieJar,
    (kind, change): (ActionKind, SensitiveChange),
    now: Timestamp,
) -> Result<Fresh, Stop> {
    let mut conn = links.pool.acquire().await.map_err(failed)?;
    let principal = business_principal(&mut conn, jar, links.clock.real_now())
        .await
        .map_err(failed)?;
    let Some(principal) = principal else {
        return Ok(Fresh::First(signed_out()));
    };
    if !session_may(&principal, kind, principal.business()) {
        return Err(Stop::NotFound);
    }
    match require_step_up(&mut conn, &principal, (change, ACTION_ROUTE), now).await {
        Ok(()) => Ok(Fresh::Person(principal)),
        Err(StepUpError::NeedsCode) => Ok(Fresh::First(step_up_first())),
        Err(StepUpError::Database) => Err(Stop::Failed),
    }
}

/// SEC-038: the 401 page linking to the step-up page; the link is not used.
fn step_up_first() -> Response {
    let body = format!(
        "<p><a href=\"{BUSINESS_STEP_UP_ROUTE}\">Get a code</a>, then open the link again.</p>"
    );
    done(StatusCode::UNAUTHORIZED, "Confirm it's you", &body)
}
