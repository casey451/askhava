//! Who may open or press the Confirm page, and when a one-time code is owed.
//!
//! Every request first passes `mine`, which answers 401, 404 or the pick this person may act on.
//! Only the owner or a "Confirm and billing" member of the picked business gets in.
//! Never break: when a person's inbox is marked shared, being signed in is not enough and each
//! press needs its own code.
//! Requirements: A11Y-011, A11Y-012, OPS-037, PICK-033, SEC-004, SEC-019, SEC-027, SEC-048.

use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum_extra::extract::CookieJar;
use jiff::Timestamp;
use laftly_businesses::api::members;
use laftly_core::api::Clock;
use laftly_messaging::api::{NoticeKind, notice_log, record_first_open};
use laftly_payments::api::{StoredPickFee, pick_fee};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::press_reply::PORTAL_LINK;
use super::routes::CONFIRM_ROUTE;
use super::{ConfirmFailure, database};
use crate::action_links::{ActionKind, fresh_code_needed};
use crate::business_auth::{BusinessPrincipal, Need, SIGNIN_ROUTE, business_principal};
use crate::business_portal::inbox_shared;
use crate::security::{Refusal, RequestSite as Site, SecurityEventKind, record_refusal};
use crate::session::PortalsError;

/// Whether `principal` may open or press the Confirm of a pick of `picked_business`: a signed-in
/// owner or "Confirm and billing" member of that business only; no session, another business or
/// a "Cards and quotes" member alone may not (PICK-033, SEC-019).
#[must_use]
pub fn may_confirm(principal: Option<&BusinessPrincipal>, picked_business: Uuid) -> bool {
    principal.is_some_and(|p| p.may(picked_business, Need::ConfirmAndBilling))
}

/// The code step on the page: the line about the last send, and what was wrong with the typed code.
/// `Default` is the step before any code was asked for (SEC-027, A11Y-011, A11Y-012).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CodeStep {
    /// What the last "Text me a code" did ([`CodeSent::line`]).
    pub line: Option<&'static str>,
    /// Why the code field failed ([`CodeCheck::error`]); the page then says "Error: " first.
    pub error: Option<&'static str>,
}

/// Whether `member` owes a fresh code to Confirm. True while "This inbox is shared" is on, even
/// inside a live session (`signed_in`) (SEC-027).
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn confirm_code_needed(
    db: &mut PgConnection,
    member: Uuid,
    signed_in: bool,
) -> Result<bool, PortalsError> {
    let shared = inbox_shared(db, member)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(fresh_code_needed(ActionKind::Confirm, signed_in, shared))
}

/// Records the first time `member` opened the page from their own pick notice for `job`, once. A
/// later opening, another business's notice or a person with no pick notice changes nothing. True
/// when this opening was the first (OPS-037).
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn open_confirm_page(
    db: &mut PgConnection,
    (business, job, member): (Uuid, Uuid, Uuid),
    now: Timestamp,
) -> Result<bool, PortalsError> {
    let people = members(db, business)
        .await
        .map_err(|_| PortalsError::Database)?;
    let Some(person) = people.into_iter().find(|m| m.id == member) else {
        return Ok(false);
    };
    let log = notice_log(db, business, job)
        .await
        .map_err(|_| PortalsError::Database)?;
    let pick = log
        .iter()
        .rev()
        .find(|e| e.kind == NoticeKind::Pick && e.mailbox == person.mailbox);
    match pick {
        Some(entry) => record_first_open(db, entry.id, now)
            .await
            .map_err(|_| PortalsError::Database),
        None => Ok(false),
    }
}

/// The pick as its own business sees it: who is asking, and the fee fixed at the pick. Only
/// [`mine`] makes one, so holding it means the access checks passed.
pub(super) struct Mine {
    pub(super) who: BusinessPrincipal,
    pub(super) pick: Uuid,
    pub(super) fee: StoredPickFee,
}

/// The pick this request may act on, or the answer to send instead. Only the signed-in owner or a
/// "Confirm and billing" member of the pick's business passes; a refusal of someone signed in is
/// recorded as an `authz_denied` event. Sessions and event limits use the real clock, never a
/// test's advanced one (PICK-033, SEC-004, SEC-019, SEC-048).
pub(super) async fn mine(
    pool: &PgPool,
    jar: &CookieJar,
    (pick, site): (&str, Site),
    clock: &dyn Clock,
) -> Result<Mine, Box<Response>> {
    // Real time, so moving a test clock never ends a session.
    let real = clock.real_now();
    let mut db = pool
        .acquire()
        .await
        .map_err(database())
        .map_err(|reason| Box::new(failed(reason)))?;
    let who = match business_principal(&mut db, jar, real).await {
        Ok(Some(who)) => who,
        Ok(None) => return Err(Box::new(signed_out())),
        Err(_) => return Err(Box::new(failed(ConfirmFailure::Session))),
    };
    let Ok(pick) = Uuid::try_parse(pick) else {
        drop(db);
        return Err(Box::new(denied(pool, site, &who, real).await));
    };
    let fee = pick_fee(&mut db, pick)
        .await
        .map_err(|_| Box::new(failed(ConfirmFailure::Pick)))?;
    drop(db);
    // Someone else's pick and an unknown one get the same answer, so nobody learns which exist.
    match fee.filter(|f| may_confirm(Some(&who), f.business.0)) {
        Some(fee) => Ok(Mine { who, pick, fee }),
        None => Err(Box::new(denied(pool, site, &who, real).await)),
    }
}

/// SEC-019, SEC-048: [`not_found`] for the signed-in `who`, recorded as an `authz_denied` event
/// on [`CONFIRM_ROUTE`] through [`record_refusal`], so a client that hangs up can't lose it; the
/// caller holds no connection.
async fn denied(pool: &PgPool, site: Site, who: &BusinessPrincipal, now: Timestamp) -> Response {
    let refusal = Refusal {
        kind: SecurityEventKind::AuthzDenied,
        route: CONFIRM_ROUTE.to_owned(),
        request_id: site.request_id,
        client: site.client,
        actor_ref: Some(who.member()),
    };
    record_refusal(pool, refusal, now).await;
    not_found()
}

/// SEC-004: the answer to a request with no business person: 401, a link to sign in, no detail;
/// `server`'s business portal routes answer with this one copy.
#[must_use]
pub fn signed_out() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Sign in</title></head><body><main>\
         <h1>Sign in to your business account</h1><p><a href=\"{SIGNIN_ROUTE}\">Sign in</a> to \
         see this page.</p></main></body></html>"
    );
    (StatusCode::UNAUTHORIZED, Html(page)).into_response()
}

/// SEC-019: the one not-found answer for another business's, a "Cards and quotes" member's or an
/// unknown pick.
fn not_found() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Page not found</title></head><body><main>\
         <h1>We can't find that page</h1><p>The link may be old, or it may be for a different \
         business account. <a href=\"{PORTAL_LINK}\">Go to your business home</a>.</p>\
         </main></body></html>"
    );
    (StatusCode::NOT_FOUND, Html(page)).into_response()
}

/// A failed read or write: a bare 500, logged without values (R5).
pub(super) fn failed(reason: ConfirmFailure) -> Response {
    tracing::warn!(?reason, "confirm route failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}
