//! Handles signed actions for availability, charges and phones.
//! Requirements: BIZ-009, BIZ-010, BIZ-023, BIZ-028, BIZ-032, BIZ-033, BIZ-034, BIZ-038, BIZ-049, BIZ-051, CALL-011, CALL-012, FEE-031, OPS-036, OPS-039, PICK-040, PICK-052, PRIV-028, SEC-004, SEC-014, SEC-025, SEC-026, SEC-038, SEC-048.

use super::*;

/// The signed-in person acting on their own business through the session link `kind` on `object`,
/// used in `tx`: `None` when signed out (before any token read); another person's link, one naming
/// another business or a kind `session_may` refuses is the one not-found answer. The session is
/// read at `real` (`real_now()`), the link at `now` (SEC-004, SEC-025, SEC-026).
pub(super) async fn acting_by_link(
    tx: &mut PgConnection,
    (kind, object, token): (ActionKind, Uuid, &str),
    jar: &CookieJar,
    (now, real): (Timestamp, Timestamp),
) -> Result<Option<Acting>, Stop> {
    let principal = business_principal(tx, jar, real).await.map_err(failed)?;
    let Some(principal) = principal else {
        return Ok(None);
    };
    let grant = use_action_link(tx, (kind, object), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    let business = grant.business();
    let may = session_may(&principal, kind, business);
    if !grant.same_person(&principal) || !may || object != business {
        return Err(Stop::NotFound);
    }
    Ok(Some(Acting {
        business,
        member: principal.member(),
    }))
}

/// The Busy link's `POST` (object: the business), by the link's own person's session as
/// [`away_post`]. Days that are not 1 to 60 show the page again with `BUSY_DAYS_ERROR` (422,
/// A11Y-030); a refused `set_busy` (the business is not active) says why (409); both roll back, so
/// the link stays unused. Done, it answers with `busy_until_line` from today's Arizona date
/// (BIZ-028, BIZ-038, BIZ-010, SEC-004, SEC-025, SEC-026).
pub(super) async fn busy_post(
    links: &Links,
    (object, token): (Uuid, &str),
    jar: &CookieJar,
    days: &str,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let target = (ActionKind::Busy, object, token);
    let at = (now, links.clock.real_now());
    let Some(by) = acting_by_link(&mut tx, target, jar, at).await? else {
        return Ok(signed_out());
    };
    let Some(n) = busy_days(days) else {
        tx.rollback().await.map_err(failed)?;
        return busy_again(&csrf_token(jar).unwrap_or_default(), days);
    };
    match set_busy(&mut tx, by, n, now).await {
        Ok(_) => {
            tx.commit().await.map_err(failed)?;
            let line = busy_until_line(arizona_time(now).date(), n);
            let body = format!("<p id=\"busy-until\">{}</p>", escaped(&line));
            Ok(done(StatusCode::OK, "Busy set", &body))
        }
        Err(BusinessesError::Refused | BusinessesError::MovedOn) => {
            tx.rollback().await.map_err(failed)?;
            let why = "<p id=\"why\">Only an active account can set Busy. Nothing changed.</p>";
            Ok(done(StatusCode::CONFLICT, "Busy not set", why))
        }
        Err(_) => Err(Stop::Failed),
    }
}

/// A11Y-030: the Busy page again with the posted `days` kept and `BUSY_DAYS_ERROR` by the field
/// (422); nothing changed and the link stays unused.
fn busy_again(csrf: &str, days: &str) -> Result<Response, Stop> {
    let facts = ActionFacts {
        kind: ActionKind::Busy,
        job_number: "",
        ends_at: None,
        signed_in: true,
        days: Some(days),
        csrf,
    };
    let html = action_page(&facts).map_err(failed)?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, Html(html)).into_response())
}

/// BIZ-034: bounds `hours` (a whole number from 1 to the setting's limit, read as the AWAY
/// text reads it, `away_for`) and stores the end with `set_away` in `tx`; the inner error is the
/// refusal's reason (`None`: the hours themselves, which the page's field error names). Hours in
/// range always pass `away_for` for a person `session_may` allowed, so its refusal is a failure.
pub(super) async fn away_set(
    tx: &mut PgConnection,
    by: Acting,
    hours: &str,
    now: Timestamp,
) -> Result<Result<Timestamp, Option<&'static str>>, Stop> {
    let rules = WindowRules::default();
    let Some(hours) = away_hours(hours, away_form(None, None).max_hours) else {
        return Ok(Err(None));
    };
    let until = away_for(Roles::BOTH, now, hours, rules).map_err(failed)?;
    match set_away(tx, by, until, now).await {
        Ok(()) => Ok(Ok(until)),
        Err(BusinessesError::Refused) => Ok(Err(Some(AWAY_REFUSED))),
        Err(_) => Err(Stop::Failed),
    }
}

/// Why a valid away time was not stored (BIZ-034, BIZ-023).
const AWAY_REFUSED: &str = "Only the owner or a \"Confirm and billing\" member can set an away time. Nothing changed. Ask one of them to set it.";

/// BIZ-034: the stored away time's answer, "Away until <time>" in Arizona time.
pub(super) fn away_done(until: Timestamp) -> Response {
    let end = arizona_time(until)
        .strftime("%-I:%M %p on %A, %B %-d")
        .to_string();
    let body = format!(
        "<p id=\"away-until\">Away until {end}, Arizona time.</p>\
         <p>A new pick's time to confirm starts when you're back. Emergency picks still start right away.</p>"
    );
    done(StatusCode::OK, "Away time set", &body)
}

/// A11Y-030: the Away page again with the posted `hours` kept and the refusal's reason by the
/// field (422 for the hours, 409 for a refused person); nothing changed and the link stays unused.
pub(super) fn away_again(csrf: &str, hours: &str, refused: Option<&str>) -> Result<Response, Stop> {
    let facts = ActionFacts {
        kind: ActionKind::Away,
        job_number: "",
        ends_at: None,
        signed_in: true,
        days: None,
        csrf,
    };
    let html = away_page(&facts, away_form(Some(hours), refused)).map_err(failed)?;
    let status = match refused {
        Some(_) => StatusCode::CONFLICT,
        None => StatusCode::UNPROCESSABLE_ENTITY,
    };
    Ok((status, Html(html)).into_response())
}

/// A self pause: done, or refused because the business is not active (BIZ-028, BIZ-010).
pub(super) fn paused(moved: Result<impl Sized, BusinessesError>) -> Result<Outcome, Stop> {
    Ok(match moved {
        Ok(_) => Outcome::Done(
            "Job cards paused",
            "<p>We won't send you new job cards until you tap Resume.</p>".to_owned(),
        ),
        Err(BusinessesError::Refused | BusinessesError::MovedOn) => Outcome::Refused(
            "Job cards not paused",
            "Only an active account can pause its job cards. Nothing changed.",
        ),
        Err(_) => return Err(Stop::Failed),
    })
}

/// A resume: done, or refused because the pause is not the business's own (BIZ-028, BIZ-009,
/// BIZ-010).
pub(super) fn resumed(moved: Result<impl Sized, BusinessesError>) -> Result<Outcome, Stop> {
    Ok(match moved {
        Ok(_) => Outcome::Done(
            "Job cards resumed",
            "<p>We'll send you new job cards again.</p>".to_owned(),
        ),
        Err(BusinessesError::Refused | BusinessesError::MovedOn) => Outcome::Refused(
            "Job cards not resumed",
            "Only a pause you set yourself can be resumed here. Nothing changed.",
        ),
        Err(_) => return Err(Stop::Failed),
    })
}

/// The charge of `pick` for `business` (another business's or no charge is the one not-found
/// answer), its help request queued, and the answer: its job number, amount and tier, the "Why was
/// I charged?" link and the 2-day line (BIZ-032, FEE-031, OPS-036).
pub(super) async fn ask_charge(
    tx: &mut PgConnection,
    business: Uuid,
    pick: Uuid,
    now: Timestamp,
) -> Result<Outcome, Stop> {
    let receipt = receipt_for(tx, pick, business).await.map_err(failed)?;
    let receipt = receipt.ok_or(Stop::NotFound)?;
    let asked = ChargeAsked {
        business,
        charge: pick,
        job: receipt.job,
    };
    ask_about_charge(tx, asked, now).await.map_err(failed)?;
    let number = job_number(tx, receipt.job)
        .await
        .map_err(failed)?
        .to_string();
    let why = WHY_CHARGED_ROUTE.replace("{pick}", &pick.to_string());
    let answer = match receipt.tier {
        Some(tier) => charge_answer(&number, tier, &why),
        None => format!("Your charge for job {number}. {}", charge_reply_line()),
    };
    let body = format!(
        "<p id=\"charge-answer\">{}</p><p><a href=\"{why}\">Why was I charged?</a></p>",
        escaped(&answer)
    );
    Ok(Outcome::Done("We got your question", body))
}

/// `text` safe inside an HTML element.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A session action's page with `status`, heading `title` and `body` HTML.
pub(super) fn done(status: StatusCode, title: &str, body: &str) -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{title}</title>\
         </head><body><main><h1>{title}</h1>{body}</main></body></html>"
    );
    (status, Html(page)).into_response()
}

/// The Approve link's `POST`. Signed out is the sign-in answer; a person who may not approve is the
/// one not-found answer; without a step-up in the last 5 minutes (`require_step_up` on its own
/// connection, so its `authz_denied` event is kept) the step-up answer; then the link is used, must
/// be the signed-in owner's own, and [`approve`] decides in the same transaction, rolled back
/// unless the phone was approved, so every refusal leaves the link unused (BIZ-033, BIZ-038,
/// SEC-004, SEC-025, SEC-038, SEC-048).
pub(super) async fn approve_post(
    links: &Links,
    (line, token): (Uuid, &str),
    jar: &CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let change = (ActionKind::Approve, SensitiveChange::ApprovePhone);
    let principal = match fresh_person(links, jar, change, now).await? {
        Fresh::Person(principal) => principal,
        Fresh::First(page) => return Ok(page),
    };
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let kind_line = (ActionKind::Approve, line);
    let grant = use_action_link(&mut tx, kind_line, token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    if !grant.same_person(&principal) {
        return Err(Stop::NotFound);
    }
    Ok(match approve(&mut tx, &grant, line, now).await? {
        Outcome::Done(title, body) => {
            tx.commit().await.map_err(failed)?;
            done(StatusCode::OK, title, &body)
        }
        Outcome::Refused(title, why) => {
            tx.rollback().await.map_err(failed)?;
            let body = format!("<p id=\"why\">{why}</p>");
            done(StatusCode::CONFLICT, title, &body)
        }
    })
}

/// BIZ-033: approves `line` as the number its owner was emailed about. A link
/// issued before the phone's current `number_set_at` approves nothing (a newer email is queued).
/// A line not waiting for this business has no number to name, so `approve_phone` is
/// asked with the link's issue time and only says why (`NotWaiting` for the business's own
/// approved phone, `UnknownPhone` for a declined or another business's phone); it cannot approve.
async fn approve(
    tx: &mut PgConnection,
    grant: &ActionGrant,
    line: Uuid,
    now: Timestamp,
) -> Result<Outcome, Stop> {
    let by = Acting {
        business: grant.business(),
        member: grant.member(),
    };
    let waiting = waiting_phones(tx, by.business).await.map_err(failed)?;
    let set_at = waiting
        .iter()
        .find(|p| p.line == line)
        .map(|p| p.number_set_at);
    if set_at.is_some_and(|at| grant.issued_at() < at) {
        return Ok(Outcome::Refused(NOT_APPROVED, NEWER_EMAIL));
    }
    let named = set_at.unwrap_or_else(|| grant.issued_at());
    Ok(match approve_phone(tx, by, (line, named), now).await {
        Ok(()) => Outcome::Done(
            "Phone approved",
            "<p>This phone now works for your business.</p>".to_owned(),
        ),
        Err(TeamError::NotWaiting | TeamError::PhoneTaken | TeamError::NumberChanged) => {
            Outcome::Refused(NOT_APPROVED, COULD_NOT)
        }
        Err(TeamError::UnknownPhone | TeamError::NotAllowed) => return Err(Stop::NotFound),
        Err(_) => return Err(Stop::Failed),
    })
}

/// The heading of a refused approval.
const NOT_APPROVED: &str = "Phone not approved";
/// A refused approval: approved already, its number taken or changed (BIZ-033).
const COULD_NOT: &str = "We could not approve this phone. Nothing changed.";
/// A link from an email about an earlier number.
const NEWER_EMAIL: &str = "This phone's number changed after this email was sent, so nothing \
was approved. A newer email about the new number is on its way.";

/// The Link this phone link's `POST` (object: the blocked call's pending link). [`fresh_person`]
/// answers first, before any token read; the link is used in the action's transaction and must be
/// the signed-in person's own, else the one not-found answer; then `calls::api::link_by_action`
/// links the pending phone as that person. A refusal rolls back, so the link stays unused and
/// nothing changes; no number is read or shown (CALL-011, CALL-012, BIZ-033, BIZ-038, SEC-004,
/// SEC-025, SEC-026, SEC-038).
pub(super) async fn link_phone_post(
    links: &Links,
    (object, token): (Uuid, &str),
    jar: &CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let kind = ActionKind::LinkPhone;
    let change = (kind, SensitiveChange::LinkPhone);
    let principal = match fresh_person(links, jar, change, now).await? {
        Fresh::Person(principal) => principal,
        Fresh::First(page) => return Ok(page),
    };
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let grant = use_action_link(&mut tx, (kind, object), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    if !grant.same_person(&principal) {
        return Err(Stop::NotFound);
    }
    let (business, member) = (grant.business(), principal.member());
    let linked = link_by_action(&mut tx, Acting { business, member }, object, now).await;
    let body = match linked.map_err(failed)? {
        LinkAction::Refused => {
            tx.rollback().await.map_err(failed)?;
            let why = format!("<p id=\"why\">{NOT_LINKED}</p>");
            return Ok(done(StatusCode::CONFLICT, "Phone not linked", &why));
        }
        LinkAction::Linked => LINKED,
        LinkAction::Waiting => LINKED_WAITING,
    };
    tx.commit().await.map_err(failed)?;
    let body = format!("<p id=\"linked\">{body}</p>");
    Ok(done(StatusCode::OK, "Phone linked", &body))
}

/// CALL-011: the owner linked the blocked phone.
const LINKED: &str = "This phone is now linked to your business account.";
/// A member linked the blocked phone; it waits for the owner (CALL-012, BIZ-033).
const LINKED_WAITING: &str = "The owner must approve this phone before it works.";
/// The Link this phone link's refusal: nothing changed and the link is unused.
const NOT_LINKED: &str = "We could not link this phone. Nothing changed.";

/// SEC-004: a session kind's `POST` with no business person: 401, a link to sign in, no detail.
pub(super) fn signed_out() -> Response {
    let body = format!("<p><a href=\"{SIGNIN_ROUTE}\">Sign in</a>, then open the link again.</p>");
    done(
        StatusCode::UNAUTHORIZED,
        "Sign in to your business account",
        &body,
    )
}

/// SEC-014: the page a refused quote gets; nothing was stored.
pub(super) const TRY_LATER: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>Quote not sent</title></head><body><main><h1>Your quote wasn't sent</h1><p>Your quote \
did not go out. We got too many quotes from your connection in a short time. Please try again \
in a little while.</p></main></body></html>";

/// What a Quote `POST` came to.
pub(super) enum Sent {
    /// The form again with its message, or the job page after the quote was stored.
    Page(Option<String>),
    /// `admit_quote` refused it (SEC-014).
    TryLater,
}

/// Whether `admitted` let the quote through. A limit that could not be checked refuses it like a full
/// one and is logged here, so an outage does
/// not look like too many quotes (SEC-014).
pub(super) fn quote_admitted(admitted: &Result<Admission, LimitError>) -> bool {
    if let Err(error) = admitted {
        tracing::error!(%error, "quote limit not checked");
    }
    matches!(admitted, Ok(Admission::Admitted))
}

/// Uses the Quote link and sends the quote in one transaction, committed only when the quote was
/// stored (SEC-026, PICK-040, BIZ-049).
pub(super) async fn send_quote(
    links: &Links,
    (job, token): (Uuid, &str),
    ip: IpAddr,
    posted: &ActionLinkForm,
    csrf: &str,
) -> Result<Sent, Stop> {
    // Admission commits independently of form errors and needs the lookup connection back.
    let target = {
        let mut db = links.pool.acquire().await.map_err(failed)?;
        quote_link_target(&mut db, job, token, links.clock.now())
            .await
            .map_err(link_stop)?
    };
    let business = target.business;
    let admitted = admit_quote(&links.pool, (business, Some(ip)), links.clock.real_now()).await;
    if !quote_admitted(&admitted) {
        return Ok(Sent::TryLater);
    }
    let mut tx = links.pool.begin().await.map_err(failed)?;
    // BIZ-051: departure locks the business before ending action links.
    if !laftly_businesses::api::lock_business_not_left(&mut tx, business)
        .await
        .map_err(failed)?
    {
        return Err(Stop::NotFound);
    }
    let now = links.clock.now();
    let grant = use_action_link(&mut tx, (ActionKind::Quote, job), token, None, now)
        .await
        .map_err(link_stop)?;
    if grant.business() != business || grant.member() != target.member {
        return Err(Stop::NotFound);
    }
    let link = JobLink { job, business };
    let form = read_form(&mut tx, link, posted.certified == "yes").await?;
    match checked(&mut tx, link, &form, posted).await? {
        Checked::Again(problems) => {
            tx.rollback().await.map_err(failed)?;
            note_returned(links, link, &problems).await?;
            Ok(Sent::Page(again(&form, csrf, posted, &problems)))
        }
        Checked::Ready(ready) => {
            save_quote(&mut tx, link, &ready, now).await?;
            let action = not_a_fit_action(job, token);
            let choice = NotAFitChoice {
                action: &action,
                csrf,
            };
            let shown = done_page(&mut tx, link, &form, choice).await?;
            tx.commit().await.map_err(failed)?;
            Ok(Sent::Page(shown))
        }
    }
}

/// When the form goes back with a note problem (`check_note`'s refusal or `parse_quote`'s note
/// bounce), records it with `record_note_returned` on its own connection, after the quote's
/// transaction rolled back, so the row is kept; the note's text is never stored. A price-only
/// bounce writes nothing (PICK-052, OPS-039, PRIV-028).
async fn note_returned(links: &Links, link: JobLink, problems: &Problems) -> Result<(), Stop> {
    let Some(problem) = problems.note else {
        return Ok(());
    };
    let mut db = links.pool.acquire().await.map_err(failed)?;
    let recorded = record_note_returned(&mut db, (link.job, link.business), problem).await;
    recorded.map_err(failed)
}

/// What the form shows again: the problems found and any largest-job warning.
#[derive(Default)]
pub(super) struct Problems {
    pub(super) facts: Vec<laftly_portals::api::FactProblem>,
    pub(super) price: Option<PriceProblem>,
    pub(super) note: Option<NoteProblem>,
    pub(super) warning: Option<LargestWarning>,
}

/// The quote and optional pilot timing from the same checked form (PICK-040).
pub(super) struct ReadyQuote {
    pub(super) quote: laftly_quotes::api::Quote,
    pub(super) facts: laftly_quotes::api::QuoteFacts,
    pub(super) minutes: Option<i32>,
    pub(super) schedule: Option<VisitSchedule>,
}

/// PICK-040: keep the timing in the link transaction, only for a saved quote.
async fn save_quote(
    tx: &mut PgConnection,
    link: JobLink,
    ready: &ReadyQuote,
    now: Timestamp,
) -> Result<(), Stop> {
    let ids = (link.job, link.business);
    let stored =
        submit_scheduled_quote_with_facts(tx, ids, &ready.quote, &ready.facts, ready.schedule, now);
    if stored.await.map_err(failed)? != Submitted::Saved {
        return Err(Stop::NotFound);
    }
    if let Some(minutes) = ready.minutes
        && !record_quote_minutes(tx, ids, minutes)
            .await
            .map_err(failed)?
    {
        return Err(Stop::Failed);
    }
    Ok(())
}
