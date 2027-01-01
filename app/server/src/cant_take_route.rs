//! Serves the "Can't take it" page, where a picked business gives the job back.
//!
//! The confirm page and the pick email link here. Opening the page changes nothing; pressing the
//! button ends the pick, so the homeowner's next choice can go ahead. Only the owner or a "Confirm
//! and billing" member of the picked business may press it, while the pick still waits. Every other
//! case is the same not-found page.
//! Requirements: A11Y-007, PICK-050, SEC-009, SEC-019, SEC-026, SEC-034, SEC-042, SEC-048.

use std::sync::Arc;

use crate::business_portal::not_found;
use axum::Router;
use axum::extract::{Extension, FromRef, Path, State};
use axum::http::StatusCode;
use axum::http::header::{HeaderValue, LOCATION};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use laftly_core::api::{Clock, SystemClock};
use laftly_jobs::api::job_number;
use laftly_picks::api::cant_take_job;
use laftly_portals::api::RequestSite as Site;
use laftly_portals::api::{
    BUSINESS_HOME_ROUTE, BusinessPrincipal, ButtonForm, CookieJar, CsrfForm, Need, Refusal,
    SESSION_COOKIE, SecurityEventKind, WebSecurity, business_principal, cant_take_page,
    cant_take_pick, csrf_token, no_store, note_request_site, record_refusal, refuse_cross_site,
    signed_out,
};
use sqlx::PgPool;
use sqlx::types::Uuid;

/// PICK-050: the "Can't take it" page and button of one pick.
pub const CANT_TAKE_ROUTE: &str = "/b/picks/{pick}/cant-take";

/// The route's state.
#[derive(Clone)]
struct Served {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
}

impl FromRef<Served> for WebSecurity {
    fn from_ref(served: &Served) -> Self {
        served.security.clone()
    }
}

/// `GET` and `POST` [`CANT_TAKE_ROUTE`] over `pool`, behind `no-store` and the cross-site refusal,
/// timed by the system clock (PICK-050, SEC-026, SEC-034, SEC-042).
pub fn routes(pool: PgPool) -> Router {
    routes_at(pool, Arc::new(SystemClock))
}

/// [`routes`] timed by `clock`: the router's clock, so a press after the test
/// clock moved forward never ends a pick before it was made.
pub fn routes_at(pool: PgPool, clock: Arc<dyn Clock>) -> Router {
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    let state = Served {
        pool,
        clock,
        security: security.clone(),
    };
    Router::new()
        .route(CANT_TAKE_ROUTE, get(page).post(press))
        .route_layer(from_fn(note_request_site))
        .with_state(state)
        .layer(from_fn(no_store))
        .layer(from_fn_with_state(security, refuse_cross_site))
}

/// A failed read or render: a bare 500, logged once here without values.
fn failed(what: &'static str) -> Response {
    tracing::warn!(what, "can't take page failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// SEC-048: records an `authz_denied` event for `site` with `actor`, under the per-client cap; a
/// failure to record is logged once and never changes the answer.
async fn denied_event(served: &Served, site: Site, actor: Option<Uuid>) {
    let refusal = Refusal {
        kind: SecurityEventKind::AuthzDenied,
        route: CANT_TAKE_ROUTE.to_owned(),
        request_id: site.request_id,
        client: site.client,
        actor_ref: actor,
    };
    record_refusal(&served.pool, refusal, served.clock.now()).await;
}

/// The one not-found answer for `who`, recorded as an `authz_denied` event (SEC-019, SEC-048).
async fn denied(served: &Served, site: Site, who: &BusinessPrincipal) -> Response {
    denied_event(served, site, Some(who.member())).await;
    not_found()
}

/// The signed-in business person, else the answer to send: a session that is not a current business
/// member's is recorded as an `authz_denied` event (SEC-004, SEC-024).
async fn signed_in(
    served: &Served,
    site: Site,
    jar: &CookieJar,
) -> Result<BusinessPrincipal, Box<Response>> {
    let Ok(mut db) = served.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    match business_principal(&mut db, jar, served.clock.now()).await {
        Ok(Some(who)) => Ok(who),
        Ok(None) => {
            drop(db);
            if jar.get(SESSION_COOKIE).is_some() {
                denied_event(served, site, None).await;
            }
            Err(Box::new(signed_out()))
        }
        Err(_) => Err(Box::new(failed("business principal"))),
    }
}

/// The job number of `pick` while it waits for the Confirm of `who`'s business and `who` is its
/// owner or a "Confirm and billing" member, else `None`; read in a transaction that is rolled back,
/// so nothing changes (SEC-026, PICK-050, SEC-019).
async fn waiting_number(
    served: &Served,
    who: &BusinessPrincipal,
    pick: Uuid,
) -> Result<Option<i64>, &'static str> {
    if !who.may(who.business(), Need::ConfirmAndBilling) {
        return Ok(None);
    }
    let mut tx = served.pool.begin().await.map_err(|_| "transaction")?;
    let job = cant_take_job(&mut tx, pick, who.business()).await;
    let Some(job) = job.map_err(|_| "waiting pick")? else {
        return Ok(None);
    };
    let number = job_number(&mut tx, job).await.map_err(|_| "job number")?;
    tx.rollback().await.map_err(|_| "rollback")?;
    Ok(Some(number))
}

/// `GET` [`CANT_TAKE_ROUTE`] (PICK-050, SEC-019, SEC-026): the page with one CSRF button for a
/// pick `who` may end; it changes nothing. Anything else is the one not-found answer.
async fn page(
    State(served): State<Served>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(pick): Path<String>,
) -> Response {
    let who = match signed_in(&served, site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Ok(pick) = Uuid::try_parse(&pick) else {
        return denied(&served, site, &who).await;
    };
    let number = match waiting_number(&served, &who, pick).await {
        Ok(Some(number)) => number,
        Ok(None) => return denied(&served, site, &who).await,
        Err(what) => return failed(what),
    };
    let Some(csrf) = csrf_token(&jar) else {
        return failed("csrf token");
    };
    match cant_take_page(&number.to_string(), &csrf) {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("render"),
    }
}

/// `POST` [`CANT_TAKE_ROUTE`] (PICK-050, PICK-046, PICK-047, SEC-019, SEC-026, SEC-042): ends
/// the waiting pick through `cant_take_pick` in one transaction and answers 303 to the portal
/// home; a pick `who` may not end, or one no longer waiting (a second press), is the one
/// not-found answer and changes nothing.
async fn press(
    State(served): State<Served>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(pick): Path<String>,
    CsrfForm(_): CsrfForm<ButtonForm>,
) -> Response {
    let who = match signed_in(&served, site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Ok(pick) = Uuid::try_parse(&pick) else {
        return denied(&served, site, &who).await;
    };
    let Ok(mut tx) = served.pool.begin().await else {
        return failed("transaction");
    };
    match cant_take_pick(&mut tx, &who, pick, served.clock.now()).await {
        Ok(Some(_)) => match tx.commit().await {
            Ok(()) => (
                StatusCode::SEE_OTHER,
                [(LOCATION, HeaderValue::from_static(BUSINESS_HOME_ROUTE))],
            )
                .into_response(),
            Err(_) => failed("commit"),
        },
        Ok(None) => {
            drop(tx);
            denied(&served, site, &who).await
        }
        Err(_) => failed("can't take"),
    }
}
