//! Serves the business owner's job checklist and saves only the final review.
//! Requirements: BIZ-049, BIZ-004, BIZ-007, BIZ-010, BIZ-030, LIC-043, SEC-004, SEC-042.

use axum::Extension;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use jiff::Timestamp;
use laftly_businesses::api::{BusinessesError, JobTypeOffer};
use laftly_catalog::api::service_area_towns;
use laftly_portals::api::{
    CAPABILITY_SAVE_STEP, CapabilityPage, CapabilityProblem, CapabilityStep, CapabilityValues,
    CookieJar, CsrfForm, RequestSite, capability_page, csrf_token,
};
use sqlx::{PgConnection, types::Uuid};

use super::{
    CapabilityForm, INBOX_CHECK_ROUTE, Inbox, StepQuery, failure, owner, see_other, shown,
};

/// What the capability step offers one business: the checklist, the city names it was read with
/// and the towns as (code, name).
struct Checklist {
    offer: JobTypeOffer,
    towns: Vec<(String, String)>,
}

/// The checklist for `business` (`offer_for` over its holder, with its own stored names for the
/// city list, and the stored category switch) and the market's towns; `None` when a read fails. No
/// name is logged or stored (BIZ-049, BIZ-004, BIZ-010, LIC-043).
async fn checklist(db: &mut PgConnection, business: Uuid) -> Option<Checklist> {
    let offer = JobTypeOffer::load(db, business).await.ok()?;
    let towns = service_area_towns().ok()?;
    let towns = towns.into_iter().map(|t| (t.code, t.name)).collect();
    Some(Checklist { offer, towns })
}

/// The screen a `?step=` names; none or an unknown one is the one-page form (BIZ-049).
fn step_of(slug: Option<&str>) -> CapabilityStep {
    slug.and_then(CapabilityStep::from_slug)
        .unwrap_or(CapabilityStep::All)
}

/// `capability_page` for `step`; a check screen with every answer has its form pointed at
/// [`CAPABILITY_SAVE_STEP`], so only its "Save and continue" saves (BIZ-049, BIZ-030).
fn capability_shown(
    list: &Checklist,
    (step, values, problems): (CapabilityStep, &CapabilityValues, &[CapabilityProblem]),
    csrf: &str,
) -> Response {
    let page = CapabilityPage {
        step,
        offer: &list.offer.trades,
        towns: &list.towns,
        values,
        problems,
        csrf,
    };
    shown(capability_page(&page).ok())
}

/// The one-page form after a save that covered too much: a 422 saying nothing was saved, or still
/// the error it is when the page could not be drawn (BIZ-049, A11Y-018).
fn not_covered(list: &Checklist, values: &CapabilityValues, csrf: &str) -> Response {
    let problems = [CapabilityProblem::NotCovered];
    let mut page = capability_shown(list, (CapabilityStep::All, values, &problems), csrf);
    if page.status().is_success() {
        *page.status_mut() = StatusCode::UNPROCESSABLE_ENTITY;
    }
    page
}

/// `GET` [`super::CAPABILITY_ROUTE`], the owner's checklist with every job type the license covers ticked;
/// it changes nothing (BIZ-049, BIZ-004, SEC-004).
pub(super) async fn capability_get(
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
    let values = CapabilityValues::fresh(&list.offer.trades);
    let step = step_of(query.step.as_deref());
    let csrf = csrf_token(&jar).unwrap_or_default();
    capability_shown(&list, (step, &values, &[]), &csrf)
}

/// `POST` [`super::CAPABILITY_ROUTE`] after the CSRF check. A `?step=` naming a screen shows it with the
/// posted answers; [`CAPABILITY_SAVE_STEP`] saves them through `save_capability` (an after-hours "yes" held
/// back while nobody covers) and answers 303 to [`INBOX_CHECK_ROUTE`]. Missing answers show the
/// one-page form again; so does a tick outside the offer, as a 422 that says nothing was saved
/// (`NotCovered`) (BIZ-049, BIZ-004, BIZ-007, SEC-042).
pub(super) async fn capability_post(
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
    if query.step.as_deref() != Some(CAPABILITY_SAVE_STEP) {
        let step = step_of(query.step.as_deref());
        return capability_shown(&list, (step, &values, &[]), &csrf);
    }
    let answers = match values.answers(&list.towns) {
        Ok(answers) => answers,
        Err(found) => {
            return capability_shown(&list, (CapabilityStep::All, &values, &found), &csrf);
        }
    };
    match list
        .offer
        .save_signup(&mut db, &answers, Timestamp::now())
        .await
    {
        Ok(_) => see_other(INBOX_CHECK_ROUTE),
        // The offer changed since `list` was read, so draw the form from what holds now.
        Err(BusinessesError::NotCovered) => match checklist(&mut db, business).await {
            Some(list) => not_covered(&list, &values, &csrf),
            None => failure("capability checklist"),
        },
        Err(_) => failure("capability save"),
    }
}
