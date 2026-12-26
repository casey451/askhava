//! The served business job page, `GET /b/jobs/{j}` (CARD-023, CARD-019, CARD-020, BIZ-038,
//! PICK-024, PICK-051, SEC-019, SEC-034, PRIV-006; T666, D-4349, D-5526, D-5618 to D-5620).
//!
//! [`routes`] serves [`JOB_PAGE_ROUTE`], the address every job card email links to, the notice
//! link's sign-in lands on and the sign-up done screen links each open job by. Each request first
//! reads the person with `portals::api::business_principal`: no business person gets
//! `portals::api::signed_out` (the 4xx linking to the sign-in). `{j}` is a job number or a job
//! UUID; anything else is malformed. Before anything else is read the card is checked through
//! `quotes::api::carded_job` (by number) or `carded_job_id` (by UUID): a malformed `{j}`, an
//! unknown number or UUID and a job whose card never went to this business are the one not-found
//! answer with an `authz_denied` event (SEC-019, SEC-048). A carded UUID answers 303 to
//! `/b/jobs/<number>`. When the job's accepted pick (`picks::api::accepted_pick`) is this
//! business's and the person may "Confirm and billing", the answer is 303 to the release view
//! `/b/picks/{pick}` (PICK-024). Everyone else gets the page: the sent card as `PageParts`
//! (answers and later details empty until T745 and T746, D-4748), the current number sent and
//! quotes so far, the card photos and concept image through fresh short-lived `/photos/<token>`
//! links when the photo keys are configured (PRIV-014, PRIV-028), and the business's own quote
//! controls from `quotes::api::quote_standing` (closed once the job has an accepted pick), and
//! PICK-057's "Not a fit for us" with its four one-tap reasons (T668, D-5387), posting to T306's
//! `NOT_A_FIT_ROUTE` with `{token}` filled by [`JOB_PAGE_TOKEN`] (that route authorises by the
//! session and the card and never reads `{token}`; its thanks page then links back here). The
//! page never holds a homeowner contact detail (PRIV-006). Every response is `no-store` (SEC-034).
//!
//! T732 (PICK-051, SEC-019, CARD-019; D-4727, D-5782 to D-5784): `POST` [`WITHDRAW_ROUTE`], the
//! page's "Withdraw your quote" form, checks the CSRF token (`CsrfForm`), the signed-in person and
//! the card by number before anything else (any other `{j}`, and a member without "Cards and
//! quotes", is the same not-found answer), then calls `quotes::api::withdraw_quote`: withdrawn or
//! already withdrawn is a 303 back to the page, which then offers "Send a new quote"; a closed job
//! or no quote is a 409 with the page again and one line saying why, nothing changed.
//!
//! PICK-040, PICK-051: `POST` [`QUOTE_ROUTE`], the page's "Send a quote" and "Change your quote"
//! buttons, makes the same checks, then makes the person the Quote link their job card email
//! carries and answers 303 to it, so the one quote form serves both ways in. It is a `POST`
//! because a `GET` makes no link (SEC-026).

use std::sync::Arc;

use crate::business_portal::not_found;
use axum::Router;
use axum::extract::{Extension, FromRef, Path, State};
use axum::http::StatusCode;
use axum::http::header::LOCATION;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use jiff::Timestamp;
use laftly_core::api::{Clock, IdSecret, SystemClock, brand};
use laftly_jobs::api::job_number;
use laftly_picks::api::accepted_pick;
use laftly_portals::api::RequestSite as Site;
use laftly_portals::api::{
    ActionKind, ActionTarget, BusinessPrincipal, ButtonForm, CookieJar, CsrfForm,
    JOB_RELEASE_ROUTE, JobPageLinks, Need, NotAFitChoice, OwnQuote, QuoteControls, Refusal,
    SESSION_COOKIE, SecurityEventKind, WebSecurity, business_principal, csrf_token,
    job_details_page_choice, mint_action_link, no_store, not_a_fit_action, note_request_site,
    record_refusal, refuse_cross_site, signed_out,
};
use laftly_privacy::api::{issue_link, photo_path};
use laftly_quotes::api::{
    JobPage, PageParts, QUOTE_WINDOW, QuoteStanding, Withdrawal, carded_job, carded_job_id,
    job_page, quote_standing, sent_card, withdraw_quote,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// CARD-023, BIZ-038: the business job page of one job, by its number (or its UUID, D-5526).
pub const JOB_PAGE_ROUTE: &str = "/b/jobs/{j}";

/// PICK-051 (T732): the job page's "Withdraw your quote" form posts here, `{j}` the job number.
pub const WITHDRAW_ROUTE: &str = "/b/jobs/{j}/withdraw";

/// PICK-040, PICK-051: the job page's "Send a quote" and "Change your quote" buttons post here,
/// `{j}` the job number.
pub const QUOTE_ROUTE: &str = "/b/jobs/{j}/quote";

/// PICK-051 (T732): the line shown above the quote controls when the job has had a pick or has
/// closed, so the withdrawal was refused.
const CLOSED_LINE: &str = "The homeowner has already picked a quote, or the job has closed, so you \
                           can't withdraw your quote now. We didn't change anything.";

/// PICK-051 (T732): the line shown when the business has no quote on the job to withdraw.
const NO_QUOTE_LINE: &str = "You haven't sent a quote on this job, so there's nothing to withdraw.";

/// PICK-057, D-5387: the `{token}` this page's "Not a fit for us" form fills into
/// `NOT_A_FIT_ROUTE`. It is not hex, so it can never be a real Quote-link token; the `POST` route
/// never reads it, and its thanks page links back to [`JOB_PAGE_ROUTE`] when it sees it.
pub(crate) const JOB_PAGE_TOKEN: &str = "job-page";

/// The route's state: the photo link secret only when the photo keys are configured.
#[derive(Clone)]
struct Served {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
    photo_links: Option<Arc<IdSecret>>,
}

impl FromRef<Served> for WebSecurity {
    fn from_ref(served: &Served) -> Self {
        served.security.clone()
    }
}

/// What `{j}` names, parsed once at the edge (R1): a job number or a job ID (D-5526).
#[derive(Clone, Copy)]
enum Asked {
    Number(i64),
    Id(Uuid),
}

impl Asked {
    /// A 32-digit compact UUID is an ID (L-1445); else ASCII digits are a number; else a UUID; else `None`.
    fn parse(j: &str) -> Option<Self> {
        let digits = !j.is_empty() && j.bytes().all(|b| b.is_ascii_digit());
        if digits && j.len() != 32 {
            return j.parse().ok().map(Self::Number);
        }
        Uuid::try_parse(j).ok().map(Self::Id)
    }
}

/// CARD-023, SEC-034, PRIV-014: `GET` [`JOB_PAGE_ROUTE`] over `pool`, behind `no-store` and the
/// cross-site refusal; `id_secret` (`LAFTLY_ID_SECRET`, given only with the photo keys, whose
/// link secret it keys as version 1) issues the photo links, and without it the page shows none.
pub fn routes(pool: PgPool, id_secret: Option<&SecretString>) -> Router {
    let photo_links = id_secret.and_then(|s| IdSecret::new(1, s.clone()).ok());
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    let state = Served {
        pool,
        clock,
        security: security.clone(),
        photo_links: photo_links.map(Arc::new),
    };
    Router::new()
        .route(JOB_PAGE_ROUTE, get(page))
        .route(WITHDRAW_ROUTE, post(withdraw))
        .route(QUOTE_ROUTE, post(open_quote_form))
        .route_layer(from_fn(note_request_site))
        .with_state(state)
        .layer(from_fn(no_store))
        .layer(from_fn_with_state(security, refuse_cross_site))
}

/// A failed read or render: a bare 500, logged once here without values (R5).
fn failed(what: &'static str) -> Response {
    tracing::warn!(what, "business job page failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// A 303 to `to`.
fn see_other(to: &str) -> Response {
    (StatusCode::SEE_OTHER, [(LOCATION, to.to_owned())]).into_response()
}

/// SEC-048: records an `authz_denied` event for `site` with `actor`, under the per-client cap; a
/// failure to record is logged once and never changes the answer.
async fn denied_event(served: &Served, site: Site, actor: Option<Uuid>) {
    let refusal = Refusal {
        kind: SecurityEventKind::AuthzDenied,
        route: JOB_PAGE_ROUTE.to_owned(),
        request_id: site.request_id,
        client: site.client,
        actor_ref: actor,
    };
    record_refusal(&served.pool, refusal, served.clock.now()).await;
}

/// SEC-019, SEC-048: the one not-found answer for `who`, recorded as an `authz_denied` event.
async fn denied(served: &Served, site: Site, who: &BusinessPrincipal) -> Response {
    denied_event(served, site, Some(who.member())).await;
    not_found()
}

/// SEC-004, SEC-024: the signed-in business person, else the answer to send: a session that is
/// not a current business member's is recorded as an `authz_denied` event.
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

/// What the card check found for `who`: the job and its number, a 303 to the number's page (a
/// UUID asked), or nothing (the one not-found answer).
enum Found {
    Job(Uuid, i64),
    Moved(i64),
    Nothing,
}

/// SEC-019, D-4349, D-5526: the card check before anything else is read.
async fn find(
    db: &mut PgConnection,
    asked: Asked,
    who: &BusinessPrincipal,
) -> Result<Found, &'static str> {
    let business = who.business();
    let (job, moved) = match asked {
        Asked::Number(n) => (carded_job(db, (n, business)).await, false),
        Asked::Id(id) => (carded_job_id(db, (id, business)).await, true),
    };
    let Some(job) = job.map_err(|_| "card check")? else {
        return Ok(Found::Nothing);
    };
    let number = job_number(db, job).await.map_err(|_| "job number")?;
    Ok(if moved {
        Found::Moved(number)
    } else {
        Found::Job(job, number)
    })
}

/// `GET` [`JOB_PAGE_ROUTE`] (CARD-023, PICK-024, SEC-019, SEC-026): the job page, or the 303 to
/// the number's page or to the release view; it changes nothing but issuing photo links.
async fn page(
    State(served): State<Served>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(j): Path<String>,
) -> Response {
    let who = match signed_in(&served, site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Some(asked) = Asked::parse(&j) else {
        return denied(&served, site, &who).await;
    };
    let Ok(mut db) = served.pool.acquire().await else {
        return failed("connection");
    };
    let (job, number) = match find(&mut db, asked, &who).await {
        Ok(Found::Job(job, number)) => (job, number),
        Ok(Found::Moved(number)) => return see_other(&format!("/b/jobs/{number}")),
        Ok(Found::Nothing) => {
            drop(db);
            return denied(&served, site, &who).await;
        }
        Err(what) => return failed(what),
    };
    let Some(csrf) = csrf_token(&jar) else {
        return failed("csrf token");
    };
    match shown(&served, &mut db, (&who, job, number), (&csrf, None)).await {
        Ok(Some(answer)) => answer,
        Ok(None) => {
            drop(db);
            denied(&served, site, &who).await
        }
        Err(what) => failed(what),
    }
}

/// PICK-024, CARD-023, PICK-051: the 303 to the release view for a "Confirm and billing" person
/// of the business holding the job's accepted pick, else the rendered page; `None` when the job
/// has no sent card or no page for the business. With a refused withdrawal's `notice` there is
/// no 303: the page itself is shown with that line (T732).
async fn shown(
    served: &Served,
    db: &mut PgConnection,
    (who, job, number): (&BusinessPrincipal, Uuid, i64),
    (csrf, notice): (&str, Option<&str>),
) -> Result<Option<Response>, &'static str> {
    let business = who.business();
    let accepted = accepted_pick(db, job).await.map_err(|_| "accepted pick")?;
    if let Some(a) = accepted.filter(|a| a.business == business)
        && who.may(business, Need::ConfirmAndBilling)
        && notice.is_none()
    {
        let to = JOB_RELEASE_ROUTE.replace("{pick}", &a.pick.to_string());
        return Ok(Some(see_other(&to)));
    }
    let Some(card) = sent_card(db, job).await.map_err(|_| "sent card")? else {
        return Ok(None);
    };
    let parts = PageParts {
        card: card.card,
        answers: crate::job_answers::pairs(db, job)
            .await
            .map_err(|_| "job answers")?,
        later: Vec::new(),
    };
    let page = job_page(db, (job, business), &parts).await;
    let Some(page) = page.map_err(|_| "job page")? else {
        return Ok(None);
    };
    let standing = quote_standing(db, (job, business)).await;
    let standing = standing.map_err(|_| "quote standing")?;
    let state = if accepted.is_some() {
        OwnQuote::Closed
    } else {
        own_quote(standing)
    };
    let links = photo_links(served, db, &page).await;
    let html = render(&page, (job, number), &links, (state, csrf))?;
    Ok(Some(match notice {
        None => Html(html).into_response(),
        Some(line) => (StatusCode::CONFLICT, Html(with_notice(&html, line))).into_response(),
    }))
}

/// PICK-051: the portal's controls state for a [`QuoteStanding`].
fn own_quote(standing: QuoteStanding) -> OwnQuote {
    match standing {
        QuoteStanding::NotSent => OwnQuote::NotSent,
        QuoteStanding::Standing => OwnQuote::Standing,
        QuoteStanding::Withdrawn => OwnQuote::Withdrawn,
        QuoteStanding::Closed => OwnQuote::Closed,
    }
}

/// The page's photo links and concept link, each a fresh short-lived `/photos/<token>` path
/// (PRIV-014, PRIV-028); none without the photo keys. A photo whose link fails is left out, so
/// the page then shows no photo at all rather than a mismatched one (D-2874).
async fn photo_links(
    served: &Served,
    db: &mut PgConnection,
    page: &JobPage,
) -> (Vec<String>, Option<String>) {
    let Some(secret) = served.photo_links.as_deref() else {
        return (Vec::new(), None);
    };
    let now: Timestamp = served.clock.now();
    let mut photos = Vec::new();
    for photo in page.photos() {
        if let Ok(token) = issue_link(db, secret, photo, now).await {
            photos.push(photo_path(&token));
        }
    }
    let concept = match page.concept() {
        Some((id, _)) => issue_link(db, secret, id, now).await.ok(),
        None => None,
    };
    (photos, concept.map(|t| photo_path(&t)))
}

/// CARD-023, CARD-019, PICK-051, PICK-057, D-5618, D-5387: the page with the business's quote
/// controls and "Not a fit for us" bound to `job` and [`JOB_PAGE_TOKEN`]; the send and change
/// buttons post to [`QUOTE_ROUTE`] and the withdraw form to [`WITHDRAW_ROUTE`] (T732).
fn render(
    page: &JobPage,
    (job, number): (Uuid, i64),
    (photos, concept): &(Vec<String>, Option<String>),
    (state, csrf): (OwnQuote, &str),
) -> Result<String, &'static str> {
    let job_number = number.to_string();
    let quote = QUOTE_ROUTE.replace("{j}", &job_number);
    let withdraw = WITHDRAW_ROUTE.replace("{j}", &job_number);
    let links = JobPageLinks {
        job_number: &job_number,
        photos,
        concept: concept.as_deref(),
    };
    let controls = QuoteControls {
        state,
        edit_action: &quote,
        withdraw_action: &withdraw,
        csrf,
    };
    let action = not_a_fit_action(job, JOB_PAGE_TOKEN);
    let choice = NotAFitChoice {
        action: &action,
        csrf,
    };
    job_details_page_choice(page, &links, Some(controls), choice).map_err(|_| "render")
}

/// PICK-051 (T732): `html` with `line` (fixed text, no markup) as a status line right under the
/// "Your quote" heading, which the page always has, since it is always given its quote controls.
fn with_notice(html: &str, line: &str) -> String {
    let heading = "<h2>Your quote</h2>";
    let shown = format!("{heading}\n<p id=\"quote-notice\" role=\"status\">{line}</p>");
    html.replacen(heading, &shown, 1)
}

/// SEC-004, SEC-019, BIZ-023: who may act on their business's quote for job `j`: the signed-in
/// person with "Cards and quotes", the job and its number. Any other `{j}` (a UUID too) and a
/// member without that role are the one not-found answer.
async fn may_quote(
    served: &Served,
    site: Site,
    jar: &CookieJar,
    j: &str,
) -> Result<(BusinessPrincipal, Uuid, i64), Box<Response>> {
    let who = signed_in(served, site, jar).await?;
    let Ok(mut db) = served.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    let found = match Asked::parse(j) {
        Some(asked @ Asked::Number(_)) => find(&mut db, asked, &who).await,
        _ => Ok(Found::Nothing),
    };
    match found {
        Ok(Found::Job(job, number)) if who.may(who.business(), Need::CardsAndQuotes) => {
            Ok((who, job, number))
        }
        Ok(_) => {
            drop(db);
            Err(Box::new(denied(served, site, &who).await))
        }
        Err(what) => Err(Box::new(failed(what))),
    }
}

/// `POST` [`QUOTE_ROUTE`] (PICK-040, PICK-051, BIZ-038, SEC-025, SEC-026, SEC-042): after the CSRF
/// check and [`may_quote`], makes this person's Quote link for the job, working for the quote
/// window, and answers 303 to its form. Once the job takes no quotes it is a 303 to the job page,
/// which says so.
async fn open_quote_form(
    State(served): State<Served>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(j): Path<String>,
    CsrfForm(_): CsrfForm<ButtonForm>,
) -> Response {
    let (who, job, number) = match may_quote(&served, site, &jar, &j).await {
        Ok(found) => found,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = served.pool.acquire().await else {
        return failed("connection");
    };
    match quote_standing(&mut db, (job, who.business())).await {
        Ok(QuoteStanding::Closed) => {
            return see_other(&JOB_PAGE_ROUTE.replace("{j}", &number.to_string()));
        }
        Ok(_) => {}
        Err(_) => return failed("quote standing"),
    }
    let target = ActionTarget {
        kind: ActionKind::Quote,
        object: job,
        member: who.member(),
        business: who.business(),
    };
    let now = served.clock.now();
    let span = (now, now.saturating_add(QUOTE_WINDOW).unwrap_or(now));
    let link = mint_action_link(&mut db, target, None, span).await;
    let path = link.ok().and_then(|l| {
        let (_, path) = l.expose_secret().split_once(brand().domain())?;
        Some(path.to_owned())
    });
    path.map_or_else(|| failed("quote link"), |path| see_other(&path))
}

/// `POST` [`WITHDRAW_ROUTE`] (PICK-051, SEC-019, SEC-026, SEC-042; T732, D-4727): after the CSRF
/// check and [`may_quote`], `withdraw_quote` for the person's business: withdrawn or already
/// withdrawn is a 303 to the job page (a repeat is the same answer); a closed job or no quote
/// shows the page again with the line saying why.
async fn withdraw(
    State(served): State<Served>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(j): Path<String>,
    CsrfForm(_): CsrfForm<ButtonForm>,
) -> Response {
    let (who, job, number) = match may_quote(&served, site, &jar, &j).await {
        Ok(found) => found,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = served.pool.acquire().await else {
        return failed("connection");
    };
    let done = withdraw_quote(&mut db, (job, who.business()), served.clock.now()).await;
    let line = match done {
        Ok(Withdrawal::Withdrawn | Withdrawal::AlreadyWithdrawn) => {
            return see_other(&JOB_PAGE_ROUTE.replace("{j}", &number.to_string()));
        }
        Ok(Withdrawal::EditClosed) => CLOSED_LINE,
        Ok(Withdrawal::NoQuote) => NO_QUOTE_LINE,
        Err(_) => return failed("withdraw"),
    };
    let Some(csrf) = csrf_token(&jar) else {
        return failed("csrf token");
    };
    match shown(&served, &mut db, (&who, job, number), (&csrf, Some(line))).await {
        Ok(Some(answer)) => answer,
        Ok(None) => not_found(),
        Err(what) => failed(what),
    }
}

/// L-1445 (D-5526): `{j}` that is a 32-digit compact UUID is a job ID, including when every
/// character is a decimal digit; ordinary numbers stay numbers and malformed input stays `None`.
#[cfg(test)]
mod tests {
    use super::*;

    fn as_id(asked: Option<Asked>) -> Option<Uuid> {
        match asked {
            Some(Asked::Id(id)) => Some(id),
            Some(Asked::Number(_)) | None => None,
        }
    }

    fn as_number(asked: Option<Asked>) -> Option<i64> {
        match asked {
            Some(Asked::Number(n)) => Some(n),
            Some(Asked::Id(_)) | None => None,
        }
    }

    #[test]
    fn l1445_decimal_compact_uuid_is_a_job_id() {
        let compact = "12345678123412341234123456789012";
        let hyphenated = "12345678-1234-1234-1234-123456789012";
        let leading = "00000000000040008000000000000001";
        let leading_hyphenated = "00000000-0000-4000-8000-000000000001";
        let expect = Uuid::try_parse(hyphenated).expect("hyphenated");
        let leading_id = Uuid::try_parse(leading_hyphenated).expect("leading");
        assert_eq!(as_id(Asked::parse(compact)), Some(expect));
        assert_eq!(as_id(Asked::parse(hyphenated)), Some(expect));
        assert_eq!(as_id(Asked::parse(leading)), Some(leading_id));
        assert_eq!(as_id(Asked::parse(leading_hyphenated)), Some(leading_id));
        assert_eq!(as_number(Asked::parse("1001")), Some(1001));
        assert_eq!(as_number(Asked::parse("0001001")), Some(1001));
        assert!(Asked::parse("9223372036854775808").is_none());
        assert!(Asked::parse("not-a-job").is_none());
        assert!(Asked::parse("-1").is_none());
        assert!(Asked::parse("").is_none());
        let hex = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!(
            as_id(Asked::parse(hex)),
            Some(Uuid::try_parse(hex).expect("hex compact"))
        );
    }
}
