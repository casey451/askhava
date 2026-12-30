//! Serves job, billing, notice and complaint pages.
//! Requirements: BIZ-013, BIZ-015, BIZ-023, BIZ-029, BIZ-032, BIZ-035, BIZ-036, BIZ-040, FEE-014, FEE-041, PICK-022, PICK-024, SEC-009, SEC-010, SEC-019, SEC-024, SEC-042, TXT-035.

use super::*;

/// `GET` [`JOB_RELEASE_ROUTE`] (PICK-022 to PICK-024, BIZ-013): the released job's page,
/// read through `released_view` with `who`'s session proof on every load; another business's
/// pick, a member without "Confirm and billing" and an unknown or malformed ID are the one
/// not-found answer, with nothing read from the vault: [`released_number`] checks the pick's
/// business and role before reading the job number, and `released_view` checks again. The page
/// shows the real job number; one that does not read back is the failure answer, never job 0.
/// The call log is read only for a released pick (BIZ-035).
pub(super) async fn job_page(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(pick): Path<String>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let Ok(pick) = Uuid::try_parse(&pick) else {
        return denied(&portal, &site, &who).await;
    };
    let job_number = match released_number(&portal, &who, pick).await {
        Ok(Some(number)) => number,
        Ok(None) => return denied(&portal, &site, &who).await,
        Err(what) => return failed(what),
    };
    let Some(vault) = portal.vault.get() else {
        return failed("no vault");
    };
    let keys = (&portal.pool, vault, crate::session_minter());
    match job_release_page(keys, &who, (job_number, pick)).await {
        Ok(Some(html)) => Html(html).into_response(),
        Ok(None) => denied(&portal, &site, &who).await,
        Err(_) => failed("job release page"),
    }
}

/// The job number of `pick` when it is a pick of a business `who` may act for with "Confirm and
/// billing" (or as its owner), read through `own_pick_job`'s `pick_fee` read; `None` for another
/// business's pick, a cards-only member or an unknown pick, with no job or number read. A number
/// that does not read back is an error (PICK-024, BIZ-013, SEC-019).
async fn released_number(
    portal: &Portal,
    who: &BusinessPrincipal,
    pick: Uuid,
) -> Result<Option<i64>, &'static str> {
    let Ok(mut db) = portal.pool.acquire().await else {
        return Err("connection");
    };
    let fee = pick_fee(&mut db, pick).await.map_err(|_| "pick fee")?;
    let Some(fee) = fee.filter(|f| who.may(f.business.0, Need::ConfirmAndBilling)) else {
        return Ok(None);
    };
    let number = job_number(&mut db, fee.job).await;
    number.map(Some).map_err(|_| "job number")
}

/// `who` with the "Confirm and billing" role (or the owner) and this month's statement, else the
/// answer to send (BIZ-015, BIZ-023).
async fn billing_facts(
    portal: &Portal,
    site: &Site,
    jar: &CookieJar,
) -> Result<(Statement, Uuid), Box<Response>> {
    let who = signed_in(portal, site, jar).await?;
    if !who.may(who.business(), Need::ConfirmAndBilling) {
        return Err(Box::new(denied(portal, site, &who).await));
    }
    month_statement(portal, who.business(), this_month(portal.clock.now()))
        .await
        .map(|statement| (statement, who.business()))
        .ok_or_else(|| Box::new(failed("statement")))
}

/// `business`'s saved cards not removed, brand and last four only (FEE-014, BIZ-015).
async fn card_methods(portal: &Portal, business: Uuid) -> Option<Vec<PaymentMethod>> {
    let mut db = portal.pool.acquire().await.ok()?;
    let cards = saved_cards(&mut db, business).await.ok()?;
    let methods = cards.into_iter().map(|c| PaymentMethod {
        brand: c.brand,
        last4: c.last4,
    });
    Some(methods.collect())
}

/// The numbers of the statement's jobs, for the "Ask about" links (BIZ-032). Empty when one of
/// them has no number: the page then keeps its general link, rather than failing.
async fn charged_jobs(db: &mut PgConnection, statement: &Statement) -> Option<JobNumbers> {
    let jobs: BTreeSet<Uuid> = statement.lines.iter().filter_map(|l| l.job).collect();
    let jobs: Vec<Uuid> = jobs.into_iter().collect();
    match job_numbers(db, &jobs).await {
        Ok(numbers) => Some(numbers),
        Err(JobsError::NotFound) => Some(JobNumbers::new()),
        Err(_) => None,
    }
}

/// `GET` [`BILLING_ROUTE`]: this month's charges, refunds and credits from the ledger, the saved
/// cards' brand and last four, and the monthly limit the business set (BIZ-015, FEE-014, FEE-041).
pub(super) async fn billing(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
) -> Response {
    let (statement, business) = match billing_facts(&portal, &site, &jar).await {
        Ok(facts) => facts,
        Err(answer) => return *answer,
    };
    let Some(cards) = card_methods(&portal, business).await else {
        return failed("saved cards");
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    let Ok(limit) = fee_limit(&mut db, BusinessId(business)).await else {
        return failed("monthly limit");
    };
    let Some(numbers) = charged_jobs(&mut db, &statement).await else {
        return failed("job numbers");
    };
    match billing_page(&statement, &cards, limit, &numbers) {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("billing page"),
    }
}

/// `GET` [`STATEMENT_ROUTE`] (BIZ-015): this month's statement as a CSV download.
pub(super) async fn statement(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
) -> Response {
    let statement = match billing_facts(&portal, &site, &jar).await {
        Ok((statement, _)) => statement,
        Err(answer) => return *answer,
    };
    let headers = [
        (
            CONTENT_TYPE,
            HeaderValue::from_static("text/csv; charset=utf-8"),
        ),
        (
            CONTENT_DISPOSITION,
            HeaderValue::from_static("attachment; filename=\"statement.csv\""),
        ),
    ];
    (headers, statement_csv(&statement)).into_response()
}

/// The business's notice addresses (each person's, then any returned one), each opened from the
/// vault under `AccountEmail` with its verified and returned state; an address the vault no longer
/// holds is left out (BIZ-036, BIZ-040, SEC-024).
async fn notice_list(portal: &Portal, vault: &Vault, business: Uuid) -> Option<Vec<NoticeAddress>> {
    let mut db = portal.pool.acquire().await.ok()?;
    let purpose = NoticePurpose::PicksAndRelease;
    let ids = notice_addresses(&mut db, business, purpose).await.ok()?;
    let returned = returned_mailboxes(&mut db, business).await.ok()?;
    let mut list = Vec::with_capacity(ids.len());
    for (id, returned) in notice_ids(ids, returned) {
        let verified = may_get_notices(&mut db, business, id).await.ok()?;
        let shown = read_business_mailbox(&mut db, vault, BusinessPurpose::AccountEmail, id);
        let shown = match shown.await {
            Ok(address) => address.expose_secret().to_owned(),
            Err(BusinessContactError::NotFound) => continue,
            Err(_) => return None,
        };
        list.push(NoticeAddress {
            shown,
            verified,
            returned,
        });
    }
    Some(list)
}

/// `GET` [`NOTICE_SETTINGS_ROUTE`] (BIZ-036, BIZ-040, SEC-024): the notice addresses
/// and the channel, the form for the owner alone. Changes nothing.
pub(super) async fn notices(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let (Some(vault), Some(csrf)) = (portal.vault.get(), csrf_token(&jar)) else {
        return failed("no vault or csrf token");
    };
    let Some(addresses) = notice_list(&portal, vault, who.business()).await else {
        return failed("notice addresses");
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    let Ok(channel) = notice_channel(&mut db, who.business()).await else {
        return failed("notice channel");
    };
    let facts = ChannelFacts {
        channel,
        texting_on: business_texting_on(&mut db, portal.business_number.as_ref()).await,
    };
    match notice_settings_page(&who, &addresses, facts, &csrf) {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("notice settings page"),
    }
}

/// The channel form: its CSRF token and the chosen channel (BIZ-036). An unknown field or
/// channel value fails the parse, a 422 that stores nothing (SEC-010); a missing channel parses,
/// so the door's own answer comes first, and is then refused with 422 too.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChannelForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    channel: Option<ChannelChoice>,
}

/// The three channel values the form offers; any other value is refused (SEC-010).
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum ChannelChoice {
    Email,
    Text,
    Both,
}

impl CsrfField for ChannelForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `POST` [`NOTICE_SETTINGS_ROUTE`] (BIZ-036, TXT-035, SEC-024, SEC-042): the owner's channel
/// change, stored with its audit row; anyone else is refused, changes nothing and gets the
/// not-found answer with a security event; text or both while texting is off stores nothing.
pub(super) async fn save_channel(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<ChannelForm>,
) -> Response {
    let who = match signed_in(&portal, &site, &jar).await {
        Ok(who) => who,
        Err(answer) => return *answer,
    };
    let channel = match form.channel {
        Some(ChannelChoice::Email) => NoticeChannel::Email,
        Some(ChannelChoice::Text) => NoticeChannel::Text,
        Some(ChannelChoice::Both) => NoticeChannel::Both,
        None => return StatusCode::UNPROCESSABLE_ENTITY.into_response(),
    };
    let Ok(mut db) = portal.pool.acquire().await else {
        return failed("connection");
    };
    let facts = ChannelFacts {
        channel,
        texting_on: business_texting_on(&mut db, portal.business_number.as_ref()).await,
    };
    match change_channel(&mut db, &who, facts, portal.clock.now()).await {
        Ok(()) | Err(ChannelChangeError::TextingOff) => see_other(NOTICE_SETTINGS_ROUTE),
        Err(ChannelChangeError::NotOwner) => {
            drop(db);
            denied(&portal, &site, &who).await
        }
        Err(ChannelChangeError::Database) => failed("notice channel"),
    }
}

/// `who`, with the owner or "Confirm and billing" role, and the business's own complaints, else the
/// answer to send (BIZ-029, SEC-019).
async fn complaint_facts(
    portal: &Portal,
    site: &Site,
    jar: &CookieJar,
) -> Result<(BusinessPrincipal, Vec<Complaint>), Box<Response>> {
    let who = signed_in(portal, site, jar).await?;
    if !who.may(who.business(), Need::ConfirmAndBilling) {
        return Err(Box::new(denied(portal, site, &who).await));
    }
    let Ok(mut db) = portal.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    match complaints(&mut db, who.business()).await {
        Ok(list) => Ok((who, list)),
        Err(_) => Err(Box::new(failed("complaints"))),
    }
}

/// `GET` [`COMPLAINTS_ROUTE`] (BIZ-029): each complaint's kind and date, no homeowner
/// detail, the reply box while it is open. Changes nothing.
pub(super) async fn complaints_get(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
) -> Response {
    let list = match complaint_facts(&portal, &site, &jar).await {
        Ok((_, list)) => list,
        Err(answer) => return *answer,
    };
    let Some(csrf) = csrf_token(&jar) else {
        return failed("csrf token");
    };
    match complaints_page(&list, (portal.clock.now(), None), &csrf) {
        Ok(html) => Html(html).into_response(),
        Err(_) => failed("complaints page"),
    }
}

/// The reply form: its CSRF token and the reply's words (BIZ-029); any other field is refused
/// (SEC-010). No `Debug`: the words are the business's own.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReplyForm {
    #[serde(default)]
    pub(super) csrf: String,
    #[serde(default)]
    pub(super) reply: String,
}

impl CsrfField for ReplyForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `POST` [`COMPLAINT_REPLY_ROUTE`] (BIZ-029, SEC-009, SEC-042, SEC-019): the business's one
/// reply, stored before the box closes at exactly 5 days; a complaint not on its own list is the
/// not-found answer; an empty, too long or late reply stores nothing and shows why (422).
pub(super) async fn complaint_reply(
    State(portal): State<Portal>,
    Extension(site): Extension<Site>,
    jar: CookieJar,
    Path(complaint): Path<String>,
    CsrfForm(form): CsrfForm<ReplyForm>,
) -> Response {
    let (who, list) = match complaint_facts(&portal, &site, &jar).await {
        Ok(facts) => facts,
        Err(answer) => return *answer,
    };
    let id = Uuid::try_parse(&complaint).ok();
    let Some(id) = id.filter(|id| list.iter().any(|c| c.id == *id)) else {
        return denied(&portal, &site, &who).await;
    };
    let (now, Ok(mut db)) = (portal.clock.now(), portal.pool.acquire().await) else {
        return failed("connection");
    };
    let error = match reply_to_complaint(&mut db, &who, (id, &form.reply), now).await {
        Ok(()) => return see_other(COMPLAINTS_ROUTE),
        Err(ComplaintError::Database | ComplaintError::Audit) => return failed("complaint reply"),
        Err(error) => error,
    };
    let refused = RefusedReply {
        complaint: id,
        error,
        words: &form.reply,
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    match complaints_page(&list, (now, Some(refused)), &csrf) {
        Ok(html) => (StatusCode::UNPROCESSABLE_ENTITY, Html(html)).into_response(),
        Err(_) => failed("complaints page"),
    }
}
