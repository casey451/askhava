//! Optional pick alert check on a business's own card (BIZ-042, SEC-019, SEC-026).
use super::{Asked, Found, Served, Site, denied, failed, find, see_other, signed_in};
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use laftly_businesses::api::{Acting, answer_sample_pick, send_sample_pick};
use laftly_portals::api::{
    CookieJar, CsrfField, CsrfForm, MailApp, Need, csrf_token, sample_pick_for_job,
};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
    app: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Form {
    csrf: String,
    app: Option<String>,
    step: Option<String>,
    alert: Option<String>,
    queued: Option<i64>,
}

impl CsrfField for Form {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

async fn allowed(
    served: &Served,
    site: Site,
    jar: &CookieJar,
    number: i64,
) -> Result<Acting, Box<Response>> {
    let who = signed_in(served, site, jar).await?;
    if who.may(who.business(), Need::ConfirmAndBilling) {
        let mut db = served
            .pool
            .acquire()
            .await
            .map_err(|_| Box::new(failed("connection")))?;
        match find(&mut db, Asked::Number(number), &who).await {
            Ok(Found::Job(job, _)) => {
                let card = laftly_quotes::api::sent_card(&mut db, job)
                    .await
                    .map_err(|_| Box::new(failed("sample card check")))?;
                if card.is_some() {
                    return Ok(who.acting());
                }
            }
            Err(reason) => return Err(Box::new(failed(reason))),
            _ => (),
        }
    }
    Err(Box::new(denied(served, site, &who).await))
}

fn screen(
    jar: &CookieJar,
    number: i64,
    app: Option<&str>,
    help: bool,
    sent: Option<i64>,
) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    let app = MailApp::from_code(app.unwrap_or_default());
    match sample_pick_for_job(app, help, &csrf, (number, sent)) {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("sample pick render"),
    }
}

pub(super) async fn page(
    State(served): State<Served>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(number): Path<i64>,
    Query(selection): Query<Selection>,
) -> Response {
    if let Err(answer) = allowed(&served, site, &jar, number).await {
        return *answer;
    }
    screen(&jar, number, selection.app.as_deref(), true, None)
}

pub(super) async fn submit(
    State(served): State<Served>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(number): Path<i64>,
    CsrfForm(form): CsrfForm<Form>,
) -> Response {
    let by = match allowed(&served, site, &jar, number).await {
        Ok(by) => by,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = served.pool.acquire().await else {
        return failed("connection");
    };
    let now = served.clock.now();
    let app = form.app.as_deref();
    match (form.step.as_deref(), form.alert.as_deref(), form.queued) {
        (Some("send_pick"), None, _) => match send_sample_pick(&mut db, by, now).await {
            Ok(receipt) => screen(&jar, number, app, false, Some(receipt)),
            Err(_) => failed("sample pick queue"),
        },
        (None, Some(answer @ ("yes" | "no")), Some(receipt)) => {
            let yes = answer == "yes";
            match answer_sample_pick(&mut db, by, (receipt, yes), now).await {
                Ok(true) if yes => see_other(&format!("/b/jobs/{number}")),
                Ok(true) => screen(&jar, number, app, true, None),
                Ok(false) => StatusCode::BAD_REQUEST.into_response(),
                Err(_) => failed("sample pick answer"),
            }
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}
