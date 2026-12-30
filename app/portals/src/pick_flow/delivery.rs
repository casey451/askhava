//! Chooses delivery and validates the requested quote and backups.
//! Requirements: PICK-008, PICK-010, PICK-011, PICK-012, PICK-013, PICK-029, PICK-032, PICK-045, PICK-047, PICK-053, PICK-055, PRIV-005, PRIV-016, SEC-014, SEC-020, SEC-037.

use super::*;

/// PICK-029, PICK-013, SEC-014, TD-PICK-76: with texting off, her conversation address
/// first, behind the same per-IP send limit and `CAPPED` line (with the form) as the SMS path; with
/// none, the call offer (no send, so not counted) or, on her tap, the counted call. Opted out
/// (`opted_out` holds the line [`refusal_line`] chose) with no address: that line, nothing sent.
pub(super) async fn route_off_text<V: VerifyAdapter>(
    flow: &PickFlow<V>,
    mut db: PoolConnection<Postgres>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    ids: (Uuid, Uuid),
    (opted_out, tapped): (Option<PageLine>, bool),
) -> Result<Start, StatusCode> {
    let when = (flow.clock.now(), keys.threshold);
    let code_keys = keys.code_keys();
    let address = conversation_address(&mut db, &code_keys, ids.1)
        .await
        .map_err(|_| failed("conversation address"))?;
    drop(db);
    if let Some(to) = address {
        if !send_admitted(flow, keys, ip).await? {
            return Ok(Start::Delivery(CAPPED, true, Some(CodeChannel::Email)));
        }
        let verify = (code_keys.verify, code_keys.secret);
        let sent = send_email_code(&flow.pool, verify, ids, &to, when).await;
        return Ok(delivery(sent, CodeChannel::Email));
    }
    if let Some(line) = opted_out {
        return Ok(Start::Line(line, false));
    }
    if !tapped {
        return Ok(Start::Delivery(CALL_OFFER, false, Some(CodeChannel::Call)));
    }
    if !send_admitted(flow, keys, ip).await? {
        return Ok(Start::Delivery(CALL_UNAVAILABLE, false, None));
    }
    let ask = SendAsk {
        via: CodeVia::CallTapped,
        ..PAGE_ASK
    };
    let sent = send_page_code(&flow.pool, &code_keys, ids, ask, when).await;
    Ok(delivery(sent, CodeChannel::Call))
}

/// PICK-013, PICK-055: explain the actual delivery result, without a destination value. A send
/// that failed is logged once by its fixed error text, never a phone, address or code (PRIV-016).
pub(super) fn delivery(
    sent: Result<CodeSent, laftly_picks::api::PicksError>,
    channel: CodeChannel,
) -> Start {
    if let Err(error) = &sent {
        tracing::warn!(step = "code send", %error, "pick flow step failed");
    }
    let line = match sent {
        Ok(CodeSent::Sent) => match channel {
            CodeChannel::Email => EMAIL_SENT,
            CodeChannel::Call => CALL_SENT,
            _ => CODE_SENT,
        },
        Ok(CodeSent::Refused(SendRefused::CoolingDown(_))) => COOLING_DOWN,
        Ok(CodeSent::Refused(_)) if channel == CodeChannel::Call => {
            return Start::Delivery(CALL_UNAVAILABLE, false, None);
        }
        Ok(CodeSent::Refused(_)) => CAPPED,
        Err(_) if channel == CodeChannel::Call => {
            return Start::Delivery(CALL_UNAVAILABLE, false, None);
        }
        Err(_) => NOT_SENT,
    };
    Start::Delivery(line, true, Some(channel))
}

/// SEC-014, PICK-055: whether one pick code send from `ip` passes the
/// per-IP send limit, with no contact (`picks` counts the per-number and global caps itself). A
/// threshold that does not fit an `i32` refuses the send; a failed count is a bare 500. Counted
/// at `real_now()`; `send_page_code`'s per-number cap stays on `now()` (C2).
pub(super) async fn send_admitted<V>(
    flow: &PickFlow<V>,
    keys: &PickCodeKeys<V>,
    ip: IpAddr,
) -> Result<bool, StatusCode> {
    let Ok(threshold) = i32::try_from(keys.threshold) else {
        return Ok(false);
    };
    let when = (flow.clock.real_now(), threshold);
    match admit_code_send(&flow.pool, (ip, None), when).await {
        Ok(admission) => Ok(!matches!(admission, Admission::Refused(_))),
        Err(_) => Err(failed("send limit")),
    }
}

/// SEC-020: whether one shaped pick code try from `ip` passes the per-IP try limit,
/// counted at `real_now()`; a failed count is a bare 500.
pub(super) async fn try_admitted<V>(flow: &PickFlow<V>, ip: IpAddr) -> Result<bool, StatusCode> {
    match admit_code_try(&flow.pool, (ip, None), flow.clock.real_now()).await {
        Ok(admission) => Ok(!matches!(admission, Admission::Refused(_))),
        Err(_) => Err(failed("try limit")),
    }
}

/// The page code's send: a text, outside any session, no local-hour rule (PICK-013).
pub(super) const PAGE_ASK: SendAsk = SendAsk {
    via: CodeVia::Text,
    own_session: false,
    local_hour: 0,
};

/// A bare 500 for a failed `step`, logged once with the step's name only (R5, PRIV-016).
pub(super) fn failed(step: &'static str) -> StatusCode {
    tracing::warn!(step, "pick flow step failed");
    StatusCode::INTERNAL_SERVER_ERROR
}

/// The result page for quote `quote` of request `request` (PICK-045).
pub(super) async fn done<V>(
    flow: &PickFlow<V>,
    job: Uuid,
    (request, quote): (i64, usize),
    token: String,
) -> Response {
    // PICK-045. The pick already committed. If the channel cannot be confirmed,
    // point to the page without promising a text or reporting a failed pick.
    let mut view = ReviewView::review(request, quote, token, String::new());
    view.done = true;
    view.texted = match flow.pool.acquire().await {
        Ok(mut db) => {
            laftly_intake::api::job_sms_consented(&mut db, job).await == Ok(true)
                && will_text(flow, &mut db, job).await == Some(true)
        }
        Err(_) => false,
    };
    render(view)
}

/// `view` as a `noindex` page, or a bare 500 (logged once) when the template fails.
pub(super) fn render(view: impl Template) -> Response {
    match view.render() {
        Ok(html) => page(html),
        Err(_) => {
            tracing::warn!("pick review template failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// True while the job takes a page pick: [`JobStatus::takes_pick`], Quotes ready and Awaiting
/// confirm, where a new pick replaces the waiting one until the business confirms (PICK-012,
/// PICK-032, PICK-045).
pub(crate) const fn takes_pick(status: JobStatus) -> bool {
    status.takes_pick()
}

// --- Is it still the quote that was shown? ------------------------------------------------------
// The page numbers quotes by the number each kept since it was first shown, and the forms also
// carry which business that number was. If the two no longer match, the quote can't be picked and
// the page goes back to the card, so nobody picks a business they didn't choose.

/// What a quote behind a token is to the pick flow.
pub(super) enum Pickable {
    /// The job takes a pick and the quote is on the page and available.
    Open {
        /// The job.
        job: Uuid,
        /// Its request number.
        request: i64,
        /// The quote's number, business and list place.
        bound: Bound,
        /// The other available quotes' `(number, list place)`, by number (PICK-047's choices).
        backups: Vec<(usize, usize)>,
        /// The page's quotes this answer was read from.
        quotes: Vec<Numbered>,
    },
    /// The business already confirmed a pick (Payment pending on, before a final status).
    Confirmed {
        /// The job.
        job: Uuid,
        /// The request number.
        request: i64,
    },
    /// Nothing to pick: back to the card.
    No,
}

/// Whether the posted quote behind token `raw` can be picked now: the link opens (SEC-037,
/// PICK-011), the job takes a pick ([`takes_pick`]: PICK-012, PICK-032) and the shown number is on
/// the page, available and, when the form names one, shown for that business (PICK-008, PRIV-005);
/// a confirmed job is [`Pickable::Confirmed`]. `Err(404)` for a bad link,
/// `Err(500)` on a failed read (logged once, with no value).
pub(super) async fn pickable<V>(
    flow: &PickFlow<V>,
    raw: &str,
    form: &impl Posted,
) -> Result<Pickable, StatusCode> {
    let token = LinkToken::parse(raw).map_err(|_| StatusCode::NOT_FOUND)?;
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let job = resolve(&mut db, &token)
        .await
        .map_err(|_| failed("token"))?;
    let job = job.ok_or(StatusCode::NOT_FOUND)?;
    let row = current(&mut db, job).await.map_err(|_| failed("job"))?;
    if token_expired(row.status.is_final(), row.status_at, flow.clock.now()) {
        return Err(StatusCode::NOT_FOUND);
    }
    if matches!(stage(row.status), Stage::Accepted) {
        let request = job_number(&mut db, job)
            .await
            .map_err(|_| failed("number"))?;
        return Ok(Pickable::Confirmed { job, request });
    }
    if !takes_pick(row.status) {
        return Ok(Pickable::No);
    }
    let quotes = shown_page(&mut db, job)
        .await
        .map_err(|_| failed("quotes"))?;
    let (quote, posted) = form.posted();
    let arrival = arrival(&quotes);
    let Some(bound) = bound_at(&quotes, &arrival, (quote, posted)).filter(|b| b.open) else {
        return Ok(Pickable::No);
    };
    let request = job_number(&mut db, job)
        .await
        .map_err(|_| failed("number"))?;
    let backups = if form.chooses_backup() && quotes.len() > 1 {
        automatic_backups(&mut db, job, quote, &quotes, &arrival).await?
    } else {
        Vec::new()
    };
    Ok(Pickable::Open {
        job,
        request,
        bound,
        backups,
        quotes,
    })
}

/// PICK-053: a backup names a quote, never a package. Use the same choices
/// for the review and the final press, including posts from older pages.
async fn automatic_backups(
    db: &mut sqlx::PgConnection,
    job: Uuid,
    quote: usize,
    quotes: &[Numbered],
    arrival: &[Uuid],
) -> Result<Vec<(usize, usize)>, StatusCode> {
    let packages = quote_packages(db, job, quotes)
        .await
        .map_err(|_| failed("backup packages"))?;
    Ok(quotes
        .iter()
        .filter(|q| q.number != quote && !packages.iter().any(|(n, _)| *n == q.number))
        .filter_map(|q| bound_at(quotes, arrival, (q.number, "")).filter(|b| b.open))
        .map(|b| (b.number, b.place))
        .collect())
}

/// The businesses of `quotes` in arrival order, whose places `picks`' page calls resolve.
pub(super) fn arrival(quotes: &[Numbered]) -> Vec<Uuid> {
    let mut arrival: Vec<_> = quotes
        .iter()
        .map(|q| (q.quote.received_at, q.quote.business))
        .collect();
    arrival.sort_unstable();
    arrival.into_iter().map(|(_, business)| business).collect()
}

/// PICK-008, PRIV-005: shown number `number` among `quotes`, the business it was
/// shown for and that business's list place in arrival order (the place `picks`' page calls still
/// resolve); `None` when no quote has that number or `posted`, when not empty, names another
/// business, which is `Taken`: nothing is stored, notified or charged for another business.
pub(super) fn bound_in(quotes: &[Numbered], number: usize, posted: &str) -> Option<Bound> {
    bound_at(quotes, &arrival(quotes), (number, posted))
}

/// [`bound_in`] with the [`arrival`] order of `quotes` worked out once for many numbers.
fn bound_at(
    quotes: &[Numbered],
    arrival: &[Uuid],
    (number, posted): (usize, &str),
) -> Option<Bound> {
    let quote = &quotes.iter().find(|q| q.number == number)?.quote;
    let posted = posted.trim();
    if !posted.is_empty() && posted.parse::<Uuid>().ok() != Some(quote.business) {
        return None;
    }
    let place = arrival.iter().position(|b| *b == quote.business)? + 1;
    Some(Bound {
        number,
        business: quote.business,
        place,
        open: !quote.unavailable,
    })
}

/// A quote as a pick form names it (PICK-008): its shown number, the business it was
/// shown for and that business's list place in arrival order.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bound {
    /// The shown number, never changed.
    pub(super) number: usize,
    /// The business the number was shown for.
    pub(super) business: Uuid,
    /// Its list place, what `picks`' page calls other than `bound_pick` still take.
    pub(super) place: usize,
    /// It can be picked: not withdrawn or unavailable.
    pub(super) open: bool,
}

/// A posted pick form: its shown number and the business it carries, empty when none.
pub(super) trait Posted {
    /// `(quote, business)` as posted.
    fn posted(&self) -> (usize, &str);

    /// Only review and final Pick forms need the available backup quotes.
    fn chooses_backup(&self) -> bool;
}

impl Posted for PickForm {
    fn chooses_backup(&self) -> bool {
        true
    }

    fn posted(&self) -> (usize, &str) {
        (self.quote, &self.business)
    }
}

impl Posted for CodeForm {
    fn chooses_backup(&self) -> bool {
        false
    }

    fn posted(&self) -> (usize, &str) {
        (self.quote, &self.business)
    }
}

/// The backup choices' shown numbers (PICK-047).
pub(super) fn numbers(backups: &[(usize, usize)]) -> Vec<usize> {
    backups.iter().map(|&(n, _)| n).collect()
}

/// The list place of the backup posted as shown number `backup` among `backups`; `None` ("No
/// backup") for an empty, unreadable or unavailable one (PICK-047).
pub(super) fn backup_place(backup: &str, backups: &[(usize, usize)]) -> Option<usize> {
    let n = backup.trim().parse::<usize>().ok()?;
    backups
        .iter()
        .find(|&&(b, _)| b == n)
        .map(|&(_, place)| place)
}

/// Back to quote `quote`'s card on the quote page (a 303, so a reload never re-posts).
pub(super) fn back(raw: &str, quote: usize) -> Response {
    Redirect::to(&format!("/q/{raw}#quote-{quote}")).into_response()
}

/// A rendered page with PICK-010's `X-Robots-Tag: noindex, nofollow`.
pub(super) fn page(html: String) -> Response {
    let robots = HeaderValue::from_static("noindex, nofollow");
    let name = HeaderName::from_static("x-robots-tag");
    ([(name, robots)], Html(html)).into_response()
}

// --- Step 3: the code page and what it checks ---------------------------------------------------
// One field for the code, which accepts a paste, and the choice between a masked call and an email.
// A mistake comes back with the reason beside the field and everything typed kept.
