//! Serves the signed-in job-type checklist and validates submitted choices.
//! Requirements: BIZ-004, BIZ-049, BIZ-050, SEC-004, SEC-010, SEC-019, SEC-042.

use super::{Portal, Site, denied, failed, signed_in};
use axum::extract::{Extension, State};
use axum::response::{Html, IntoResponse, Response};
use jiff::Timestamp;
use laftly_businesses::api::{
    BusinessesError, JobTypeChoice, JobTypeOffer, TradeOffer, business as read_business,
    capabilities, job_types, save_current_job_types,
};
use laftly_portals::api::{
    BusinessPrincipal, CookieJar, CsrfField, CsrfForm, JobTypesOutcome, JobTypesPage, Need,
    csrf_token, job_types_page, posted_choice, shown_offer, within,
};
use sqlx::{PgConnection, types::Uuid};
use std::collections::BTreeSet;

/// `who` when the owner or a "Confirm and billing" member, else the answer to send (the one
/// not-found answer for a "Cards and quotes" member, a security event) (BIZ-004, SEC-019).
async fn job_types_who(
    portal: &Portal,
    site: &Site,
    jar: &CookieJar,
) -> Result<BusinessPrincipal, Box<Response>> {
    let who = signed_in(portal, site, jar).await?;
    if !who.may(who.business(), Need::ConfirmAndBilling) {
        return Err(Box::new(denied(portal, site, &who).await));
    }
    Ok(who)
}

/// The offer `business`'s page shows (the offer from what it holds now, so a job type a license
/// change removed is not in it, its recurring rows left out after a recurring "no") and its stored
/// ticks; `None` when a read fails. Only `business` is read (BIZ-004, BIZ-049, BIZ-050, LIC-043).
async fn job_types_view(
    db: &mut PgConnection,
    business: Uuid,
) -> Option<(Vec<TradeOffer>, BTreeSet<JobTypeChoice>)> {
    let offer = JobTypeOffer::load(db, business).await.ok()?.trades;
    let answers = capabilities(db, &[business]).await.ok()?;
    let recurring = answers.get(&business).is_none_or(|c| c.recurring);
    let ticked = job_types(db, business).await.ok()?.into_iter().collect();
    Some((shown_offer(offer, recurring), ticked))
}

/// The Job types page's answer over [`job_types_page`].
fn job_types_html(
    (offer, ticked): (&[TradeOffer], &BTreeSet<JobTypeChoice>),
    outcome: Option<JobTypesOutcome>,
    csrf: &str,
) -> Response {
    let page = JobTypesPage {
        offer,
        ticked,
        outcome,
        csrf,
    };
    match job_types_page(&page) {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("job types page"),
    }
}

/// `GET` [`super::JOB_TYPES_ROUTE`] (BIZ-004, BIZ-049, BIZ-050, SEC-004, SEC-019): the caller's own
/// business's checklist with its stored ticks. Changes nothing.
pub(super) async fn job_types_get(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
) -> Response {
    let who = match job_types_who(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let (Some(csrf), Ok(mut db)) = (csrf_token(&jar), portal.pool.acquire().await) else {
        return failed("csrf token or connection");
    };
    match job_types_view(&mut db, who.business()).await {
        Some((offer, ticked)) => job_types_html((&offer, &ticked), None, &csrf),
        None => failed("job types"),
    }
}

/// The Job types form: its CSRF token and the ticked job types (BIZ-004).
#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Vec<(String, String)>")]
pub(super) struct JobTypesForm {
    csrf: String,
    ticks: Vec<JobTypeChoice>,
}

impl TryFrom<Vec<(String, String)>> for JobTypesForm {
    type Error = String;

    /// Splits the posted pairs into the token and the ticks; refuses an unknown field name or a
    /// tick with no category (SEC-010).
    fn try_from(pairs: Vec<(String, String)>) -> Result<Self, String> {
        let mut form = Self {
            csrf: String::new(),
            ticks: Vec::new(),
        };
        for (name, value) in pairs {
            match name.as_str() {
                "csrf" => form.csrf = value,
                "job_type" => form
                    .ticks
                    .push(posted_choice(&value).ok_or("a job type with no category")?),
                _ => return Err(format!("unknown field `{name}`")),
            }
        }
        Ok(form)
    }
}

impl CsrfField for JobTypesForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// Stores `ticks` for `business` through `save_current_job_types` (the offer rebuilt server-side, a
/// `no_covered_job_type` pause lifted in the same transaction when the rules allow); `NotCovered`
/// stores nothing. `None` on any other failure (BIZ-004, BIZ-050).
async fn save_ticks(
    db: &mut PgConnection,
    business: Uuid,
    ticks: &[JobTypeChoice],
    now: Timestamp,
) -> Option<JobTypesOutcome> {
    let was_off = !read_business(db, business)
        .await
        .ok()?
        .status
        .receives_cards();
    match save_current_job_types(db, business, ticks, now).await {
        Ok(status) if was_off && status.receives_cards() => Some(JobTypesOutcome::Resumed),
        Ok(_) => Some(JobTypesOutcome::Saved),
        Err(BusinessesError::NotCovered) => Some(JobTypesOutcome::NotSaved),
        Err(_) => None,
    }
}

/// `POST` [`super::JOB_TYPES_ROUTE`] (BIZ-004, BIZ-049, BIZ-050, SEC-004, SEC-019, SEC-042): the
/// owner's or a "Confirm and billing" member's ticks for their own business; a tick outside the
/// shown offer stores nothing. Shows the page again with the result.
pub(super) async fn job_types_post(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<JobTypesForm>,
) -> Response {
    let who = match job_types_who(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    let id = who.business();
    let Some((offer, _)) = job_types_view(&mut db, id).await else {
        return failed("job types");
    };
    let outcome = if within(&offer, &form.ticks) {
        save_ticks(&mut db, id, &form.ticks, portal.clock.now()).await
    } else {
        Some(JobTypesOutcome::NotSaved)
    };
    let (Some(outcome), Some((offer, stored))) = (outcome, job_types_view(&mut db, id).await)
    else {
        return failed("job types save");
    };
    let posted: BTreeSet<JobTypeChoice> = form.ticks.into_iter().collect();
    let shown = if outcome == JobTypesOutcome::NotSaved {
        &posted
    } else {
        &stored
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    job_types_html((&offer, shown), Some(outcome), &csrf)
}
