//! Serves inbox settings, notice history and fee explanations.
//! Requirements: BIZ-007, BIZ-037, BIZ-042, BIZ-045, FEE-003, FEE-004, FEE-031, FEE-044, OPS-037, OPS-039, PICK-057, SEC-004, SEC-010, SEC-019, SEC-024, SEC-034, SEC-042, SEC-047.

use super::*;

/// The switch page for `by` now, with the after-hours box for the owner or a "Confirm and billing"
/// member (BIZ-007, BIZ-042).
async fn switch_html(
    db: &mut PgConnection,
    by: Acting,
    csrf: &str,
    now: Timestamp,
) -> Result<String, SwitchError> {
    let state = switch_state(db, by, (now, EMERGENCY_YES_LIFE)).await?;
    let warns = state.on && switch_off_warns(db, by).await?;
    let after_hours = after_hours_box(db, by).await?.map(|t| AfterHoursBox {
        ticked: t.ticked,
        refused: false,
        suspended: t.suspended,
    });
    emergency_switch_page_with_box(state, (warns, false), after_hours, csrf)
        .map_err(|_| SwitchError::Database)
}

/// `GET` [`EMERGENCY_SWITCH_ROUTE`] (BIZ-007, BIZ-037, BIZ-042): the caller's own switch. Changes
/// nothing.
pub(super) async fn switch_get(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let (Some(csrf), Ok(mut db)) = (csrf_token(&jar), portal.pool.acquire().await) else {
        return failed("csrf token or connection");
    };
    match switch_html(&mut db, who.acting(), &csrf, portal.clock.now()).await {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("emergency switch page"),
    }
}

/// The switch form: its CSRF token and the step (BIZ-007, BIZ-042); any other field is refused
/// (SEC-010).
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StepForm {
    #[serde(default)]
    pub(super) csrf: String,
    #[serde(default)]
    pub(super) step: String,
}

impl CsrfField for StepForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `POST` [`EMERGENCY_SWITCH_ROUTE`] (BIZ-007, BIZ-037, BIZ-042, SEC-042): one step for the
/// caller's own person (`Acting` from the session); the after-hours step by anyone but the owner
/// or a "Confirm and billing" member is the not-found answer; an unknown step is a 422; a Yes
/// before a test changes nothing and shows the page again.
pub(super) async fn switch_post(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<StepForm>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Some(step) = SwitchStep::from_form(&form.step) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    match post_step(&mut db, who.acting(), (step, &csrf), portal.clock.now()).await {
        Ok(html) => Html(html).into_response(),
        Err(SwitchError::NotAllowed | SwitchError::UnknownMember) => {
            drop(db);
            denied(&portal, &site, &who).await
        }
        Err(SwitchError::NoTest | SwitchError::NoCover) => see_other(EMERGENCY_SWITCH_ROUTE),
        Err(SwitchError::Database) => failed("emergency switch"),
    }
}

/// `raw`'s job when it is a pick of `who`'s business (`pick_fee`, as the Confirm page reads it),
/// else `None`; read before anything from the vault (BIZ-045, SEC-019).
pub(super) async fn own_pick_job(
    db: &mut PgConnection,
    who: &BusinessPrincipal,
    raw: &str,
) -> Result<Option<Uuid>, ()> {
    let Ok(pick) = Uuid::try_parse(raw) else {
        return Ok(None);
    };
    let fee = pick_fee(db, pick).await.map_err(|_| ())?;
    Ok(fee
        .filter(|f| who.may(f.business.0, Need::Member))
        .map(|f| f.job))
}

/// The notice addresses of `business` (each purpose's and any returned one) that `entries` name,
/// and no other, by mailbox ID, opened from the vault on the route's own connection `db`, so the
/// notice log never holds one connection while it waits for another; an address the vault no longer
/// holds is left out (BIZ-045, SEC-024, SEC-047).
async fn log_addresses(
    db: &mut PgConnection,
    vault: &Vault,
    (business, entries): (Uuid, &[NoticeEntry]),
) -> Option<Vec<(Uuid, String)>> {
    let mut ids: Vec<Uuid> = returned_mailboxes(db, business).await.ok()?;
    for purpose in [
        NoticePurpose::Cards,
        NoticePurpose::PicksAndRelease,
        NoticePurpose::Account,
        NoticePurpose::Money,
    ] {
        ids.extend(notice_addresses(db, business, purpose).await.ok()?);
    }
    ids.sort_unstable();
    ids.dedup();
    ids.retain(|id| entries.iter().any(|e| e.mailbox == *id));
    let mut list = Vec::with_capacity(ids.len());
    for id in ids {
        match read_business_mailbox(db, vault, BusinessPurpose::AccountEmail, id).await {
            Ok(address) => list.push((id, address.expose_secret().to_owned())),
            Err(BusinessContactError::NotFound) => {}
            Err(_) => return None,
        }
    }
    Some(list)
}

/// `GET` [`NOTICE_LOG_ROUTE`] (BIZ-045, OPS-037, SEC-019): the notice log of the job of
/// the caller's own pick; another business's or an unknown pick is the not-found answer with
/// nothing read from the vault. Changes nothing but the vault's read audit.
pub(super) async fn notice_log(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(pick): Path<String>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    let job = match own_pick_job(&mut db, &who, &pick).await {
        Ok(Some(job)) => job,
        Ok(None) => {
            drop(db);
            return denied(&portal, &site, &who).await;
        }
        Err(()) => return failed("pick fee"),
    };
    let (Some(vault), Ok(number)) = (portal.vault.get(), job_number(&mut db, job).await) else {
        return failed("no vault or job number");
    };
    let entries = match notice_log_entries(&mut db, who.business(), job).await {
        Ok(Some(entries)) => entries,
        Ok(None) => {
            drop(db);
            return denied(&portal, &site, &who).await;
        }
        Err(_) => return failed("notice log"),
    };
    let own = (who.business(), entries.as_slice());
    let Some(addresses) = log_addresses(&mut db, vault, own).await else {
        return failed("notice addresses");
    };
    let number = u32::try_from(number).unwrap_or(0);
    match notice_log_view(number, &entries, &addresses) {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("notice log page"),
    }
}

/// How the fee `fixed` at `pick` was set, as [`fee_shown`] works it out, in this page's words;
/// `None` when that is unknown (FEE-031, FEE-003, FEE-004, FEE-044).
async fn shown_basis(
    db: &mut PgConnection,
    pick: Uuid,
    fixed: &StoredPickFee,
) -> Result<Option<Basis>, &'static str> {
    let shown = fee_shown(db, pick, fixed).await.map_err(|_| "fee basis")?;
    Ok(shown.set_by.and_then(|by| match by {
        FeeSetBy::VisitFee => Some(Basis::OnSite),
        FeeSetBy::Price(cents) | FeeSetBy::Midpoint(cents) => Some(Basis::Quote(cents)),
        FeeSetBy::FourMonths(b) => u64::try_from(b.basis_cents).ok().map(Basis::FourMonths),
    }))
}

/// The page facts of `raw` when it is a charged pick of `who`'s business and `who` is its owner or
/// a "Confirm and billing" member, with whether the basis line shows; `None` for any other pick or
/// a quote that no longer reads back (FEE-031, SEC-019).
async fn charge_facts(
    db: &mut PgConnection,
    who: &BusinessPrincipal,
    raw: &str,
) -> Result<Option<(WhyCharged, bool)>, &'static str> {
    let Ok(pick) = Uuid::try_parse(raw) else {
        return Ok(None);
    };
    let fixed = pick_fee(db, pick).await.map_err(|_| "pick fee")?;
    let Some(fixed) = fixed.filter(|f| who.may(f.business.0, Need::ConfirmAndBilling)) else {
        return Ok(None);
    };
    let receipt = receipt_for(db, pick, who.business()).await;
    let Some(receipt) = receipt.map_err(|_| "receipt")? else {
        return Ok(None);
    };
    let job = receipt.job;
    let job_number = job_number(db, job).await.map_err(|_| "job number")?;
    let accepted = accepted_quote(db, (job, who.business())).await;
    let Some(quote) = accepted.map_err(|_| "accepted quote")? else {
        return Ok(None);
    };
    let basis = shown_basis(db, pick, &fixed).await?;
    let facts = WhyCharged {
        receipt,
        job_number,
        quote: format!(
            "{}, {}",
            quote.amount(false),
            quote.kind(false).to_lowercase()
        ),
        basis: basis.unwrap_or(Basis::OnSite),
    };
    Ok(Some((facts, basis.is_some())))
}

/// `GET` [`WHY_CHARGED_ROUTE`] (FEE-031, SEC-019, SEC-034): "Why was I charged?"
/// for the caller's own charged pick; another business's pick, an uncharged or unknown one, a
/// missing role or a quote that no longer reads back is the not-found answer. Changes nothing.
pub(super) async fn why_charged(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(pick): Path<String>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    let (facts, with_basis) = match charge_facts(&mut db, &who, &pick).await {
        Ok(Some(found)) => found,
        Ok(None) => {
            drop(db);
            return denied(&portal, &site, &who).await;
        }
        Err(what) => return failed(what),
    };
    let page = if with_basis {
        why_charged_page(&facts)
    } else {
        why_charged_page_without_basis(&facts)
    };
    page.map_or_else(
        |_| failed("why charged page"),
        |html| Html(html).into_response(),
    )
}

/// The "Not a fit for us" form: its CSRF token and the tapped reason (PICK-057); any other field
/// is refused (SEC-010); a missing or unknown reason shows the reasons again.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FitForm {
    #[serde(default)]
    pub(super) csrf: String,
    #[serde(default)]
    pub(super) reason: Option<String>,
}

impl CsrfField for FitForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// PICK-057: the page after a tap on `job` (number `number`), linking back to the business
/// job page when `token` is [`JOB_PAGE_TOKEN`] (the tap came from there), else to its Quote link
/// page.
fn fit_page(state: NotAFitState<'_>, number: i64, (job, token): (Uuid, &str)) -> Response {
    let back = if token == JOB_PAGE_TOKEN {
        JOB_PAGE_ROUTE.replace("{j}", &number.to_string())
    } else {
        (ACTION_ROUTE.replace("{kind}", ActionKind::Quote.slug()))
            .replace("{object}", &job.to_string())
            .replace("{token}", token)
    };
    let status = match state {
        NotAFitState::Refused(_) => StatusCode::UNPROCESSABLE_ENTITY,
        NotAFitState::Saved(_) | NotAFitState::AlreadyAnswered => StatusCode::OK,
    };
    match not_a_fit_page(state, &number.to_string(), &back) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("not a fit page"),
    }
}

/// `POST` [`NOT_A_FIT_ROUTE`] (PICK-057, OPS-039, SEC-004, SEC-019, SEC-042): the signed-in
/// owner or "Cards and quotes" member's answer for a job its business holds a card for, stored
/// through `answer_not_a_fit` (no routing or fee change); any other job is the not-found answer.
pub(super) async fn not_a_fit(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path((object, token)): Path<(String, String)>,
    CsrfForm(form): CsrfForm<FitForm>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let (job, Ok(mut db)) = (Uuid::try_parse(&object).ok(), portal.pool.acquire().await) else {
        return failed("connection");
    };
    let holds = match job {
        Some(job) => card_holders(&mut db, job)
            .await
            .map(|h| h.contains(&who.business())),
        None => Ok(false),
    };
    let (Some(job), Ok(true)) = (
        job.filter(|_| who.may(who.business(), Need::CardsAndQuotes)),
        holds,
    ) else {
        drop(db);
        return denied(&portal, &site, &who).await;
    };
    let Ok(number) = job_number(&mut db, job).await else {
        return failed("job number");
    };
    let Some(reason) = parse_reason(form.reason.as_deref()) else {
        let (action, csrf) = (
            not_a_fit_action(job, &token),
            csrf_token(&jar).unwrap_or_default(),
        );
        let choice = NotAFitChoice {
            action: &action,
            csrf: &csrf,
        };
        return fit_page(NotAFitState::Refused(choice), number, (job, &token));
    };
    let state =
        match answer_not_a_fit(&mut db, (job, who.business()), reason, portal.clock.now()).await {
            Ok(NotAFitOutcome::Saved) => NotAFitState::Saved(reason),
            Ok(NotAFitOutcome::AlreadyAnswered) => NotAFitState::AlreadyAnswered,
            Ok(NotAFitOutcome::NoCard) => {
                drop(db);
                return denied(&portal, &site, &who).await;
            }
            Err(_) => return failed("not a fit"),
        };
    fit_page(state, number, (job, &token))
}
