//! Renders the pick review and starts verification.
//! Requirements: CON-013, CON-026, CON-029, PICK-002, PICK-013, PICK-016, PICK-029, PICK-047, PICK-049, PICK-053, PICK-055, SEC-014, TXT-034, TXT-039.

use super::*;

/// `POST /q/{token}/pick`: the final Pick, the code step (PICK-013). It re-checks the link
/// and the quote; an unticked share box shows the review again with its error, keys or not, and
/// sends and stores nothing (PICK-049); without keys it shows the review again under
/// "Nothing was picked"; with them [`start_code`] decides; from Payment pending on it shows the confirmed line.
pub(super) async fn final_pick<V>(
    State(flow): State<PickFlow<V>>,
    Path(raw): Path<String>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<PickForm>,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    let csrf = csrf_token(&jar).unwrap_or_default();
    let given = posted_tier(&jar, &raw, form.quote, &form.tier);
    let found = pickable(&flow, &raw, &form).await;
    if form.share != "yes"
        && let Ok(Pickable::Open {
            job,
            request,
            bound,
            backups,
            ..
        }) = &found
    {
        let place = (*job, *request, bound);
        let view = review_view(&flow, place, (form.quote, given), (raw, csrf)).await;
        return render(refused(view, &form, backups));
    }
    let Some(keys) = flow.keys.clone() else {
        return without_keys(&flow, found, (form.quote, given), (raw, csrf)).await;
    };
    let (job, request, bound, backups, quotes) = match found {
        Ok(Pickable::Open {
            job,
            request,
            bound,
            backups,
            quotes,
        }) => (job, request, bound, backups, quotes),
        Ok(Pickable::Confirmed { job, request }) => {
            let link = (code_language(&flow, job).await, raw);
            return render(CodeView::line_only(request, form.quote, link, CONFIRMED));
        }
        Ok(Pickable::No) => return back(&raw, form.quote),
        Err(status) => return status.into_response(),
    };
    let choices = (job, bound, backup_place(&form.backup, &backups));
    let tier = match prepare(&flow, (&csrf, ip), choices, (given, &quotes)).await {
        Ok(tier) => tier,
        Err(NoTier::Capped) => {
            let link = (code_language(&flow, job).await, raw);
            return render(CodeView::line_only(request, form.quote, link, TOO_MANY));
        }
        Err(no) => return no.answer(&raw, form.quote),
    };
    let mut view = CodeView::arrival(request, form.quote, raw, csrf);
    view.bound = bound.business.to_string();
    view.package = tier.as_ref().map(Package::from);
    view.language = code_language(&flow, job).await;
    started(&flow, (&keys, ip), (job, bound, tier.is_some()), view).await
}

/// The final Pick of quote `quote` without Verify keys: the review again, in the request's
/// language, under "Nothing was picked"; a quote that can't be
/// picked goes back to the quote page, a bad link is its bare status.
async fn without_keys<V>(
    flow: &PickFlow<V>,
    found: Result<Pickable, StatusCode>,
    (quote, tier): (usize, Option<ChosenTier>),
    link: (String, String),
) -> Response {
    match found {
        Ok(Pickable::Open {
            job,
            request,
            bound,
            ..
        }) => {
            let mut view = review_view(flow, (job, request, &bound), (quote, tier), link).await;
            view.not_open = true;
            render(view)
        }
        Ok(Pickable::Confirmed { .. } | Pickable::No) => back(&link.0, quote),
        Err(status) => status.into_response(),
    }
}

/// The final Pick's checks before a code: the package she chose, when the quote has packages
/// (PICK-053: none or a changed one is the card again), then her backup and share tick
/// ([`keep_backup`], `backup` the backup's list place). `quotes` are the page's quotes as
/// [`pickable`] read them. The package it answers is `None` for any
/// other quote.
async fn prepare<V>(
    flow: &PickFlow<V>,
    (csrf, ip): (&str, IpAddr),
    (job, bound, backup): (Uuid, Bound, Option<usize>),
    (given, quotes): (Option<ChosenTier>, &[Numbered]),
) -> Result<Option<ChosenTier>, NoTier> {
    let tier = tier_or_again(flow, (job, bound.number, quotes), given).await?;
    let kept = keep_backup(flow, (job, bound), backup, (&browser(csrf), ip)).await;
    match kept.map_err(NoTier::Failed)? {
        true => Ok(tier),
        false => Err(NoTier::Capped),
    }
}

/// PICK-053: the package `given` for quote `quote` of `job` when the quote has packages
/// and `given` is one of them now, at the same place, name and price; `None` for a quote without
/// packages. No package or a stale one is `Err`: the card again with its choices and an error,
/// nothing sent or stored. A failed read is a bare 500, logged once. `quotes` are the page's quotes
/// as [`pickable`] read them for the same press; the packages are read here.
pub(super) async fn tier_or_again<V>(
    flow: &PickFlow<V>,
    (job, quote, quotes): (Uuid, usize, &[Numbered]),
    given: Option<ChosenTier>,
) -> Result<Option<ChosenTier>, NoTier> {
    let busy = |step| NoTier::Failed(failed(step));
    let mut db = flow.pool.acquire().await.map_err(|_| busy("pool"))?;
    let packages = quote_packages(&mut db, job, quotes)
        .await
        .map_err(|_| busy("packages"))?;
    let Some((_, tiers)) = packages.into_iter().find(|(n, _)| *n == quote) else {
        return Ok(None);
    };
    match given {
        Some(t) if tiers.get(t.index) == Some(&(t.name.clone(), t.cents)) => Ok(Some(t)),
        _ => Err(NoTier::Again),
    }
}

/// Quote `quote`'s card again with its packages and the error saying to choose one (a 303).
pub(super) fn again(raw: &str, quote: usize) -> Response {
    Redirect::to(&format!("/q/{raw}?choose={quote}#quote-{quote}")).into_response()
}

/// Why the final Pick stops before a code: no package or a stale one (the card again), too many new
/// choices, or a failed step.
pub(super) enum NoTier {
    /// No package, or one the quote no longer has: [`again`].
    Again,
    /// This address stored too many new choices this hour: the `TOO_MANY` line, no form.
    Capped,
    /// A failed read or write: its bare status.
    Failed(StatusCode),
}

impl NoTier {
    /// The answer for quote `quote` behind link `raw`.
    pub(super) fn answer(self, raw: &str, quote: usize) -> Response {
        match self {
            Self::Again => again(raw, quote),
            Self::Capped => StatusCode::TOO_MANY_REQUESTS.into_response(),
            Self::Failed(status) => status.into_response(),
        }
    }
}

/// PICK-016, PICK-049, TXT-039, CON-026: the review step for quote `quote` of
/// job `job` (request number `request`) bound to `bound`, behind link and CSRF token `link`, in
/// the request's language (`intake::api::job_language`) and naming the business's public name in
/// the share box, with the quote's type and amount, the chosen package's alone (PICK-002); a failed
/// read keeps the English page with the generic wording, never an error.
pub(super) async fn review_view<V>(
    flow: &PickFlow<V>,
    (job, request, bound): (Uuid, i64, &Bound),
    (quote, tier): (usize, Option<ChosenTier>),
    link: (String, String),
) -> ReviewView {
    let mut view = ReviewView::review(request, quote, link.0, link.1);
    view.bound = bound.business.to_string();
    view.package = tier.as_ref().map(Package::from);
    let read = review_reads(flow, job, bound.business, tier).await;
    let Some(((language, name), price, texted)) = read else {
        return view;
    };
    view = view.in_language(PageLanguage::of(language));
    (view.price, view.texted) = (price, texted);
    match name {
        Some(name) => view.for_business(&name),
        None => view,
    }
}

/// The request's language and the business's public name, the price lines ([`review_price`]) and
/// whether she gets texts ([`will_text`]).
type ReviewReads = ((Language, Option<String>), Option<[String; 2]>, bool);

/// The review step's reads for job `job` and business `business`: the request's language, the
/// business's public name (`None` when it has none that passes the screen), the price of its quote
/// or of `tier`, and whether she gets texts; `None` when a read fails.
async fn review_reads<V>(
    flow: &PickFlow<V>,
    job: Uuid,
    business: Uuid,
    tier: Option<ChosenTier>,
) -> Option<ReviewReads> {
    let mut db = flow.pool.acquire().await.ok()?;
    let language = job_language(&mut db, job).await.ok()?;
    let names = public_names(&mut db, &[business]).await.ok()?;
    let package = tier.map(|t| (t.name, t.cents));
    let price = review_price(&mut db, (job, business), package, language == Language::Es).await;
    let name = names.into_iter().next().map(|(_, name)| name);
    let texted = will_text(flow, &mut db, job).await?;
    Some(((language, name), price, texted))
}

/// PICK-049, A11Y-011, A11Y-012: `view`, the review shown again after a final Pick with
/// the share box unticked: nothing sent or stored, the posted backup kept, the box unticked with
/// its error.
pub(super) fn refused(
    mut view: ReviewView,
    form: &PickForm,
    backups: &[(usize, usize)],
) -> ReviewView {
    let others = numbers(backups);
    view.backup = form
        .backup
        .trim()
        .parse()
        .ok()
        .filter(|n| others.contains(n));
    view.others = others;
    view.share_error = true;
    view
}

/// PICK-047, PICK-049: stores the backup posted with the final Pick of the
/// quote `bound` on `job` from `browser` (`None` is "No backup"; `ask_backup`
/// keeps only another available quote) and logs the ticked share box; both count only once bound
/// after her code, and both are stored or neither. The backup is named by list place, the
/// share tick by its business. A failed write is a bare 500, logged once with no value. SEC-014:
/// a press that repeats what this browser last chose stores nothing; a new choice counts
/// against `ip` first, committed before either is stored, and past `PICK_CHOICES_PER_IP` it is
/// `false`: nothing stored, and the caller sends no code, so an older choice is never bound in its
/// place.
async fn keep_backup<V>(
    flow: &PickFlow<V>,
    (job, bound): (Uuid, Bound),
    named: Option<usize>,
    (browser, ip): (&Browser, IpAddr),
) -> Result<bool, StatusCode> {
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let now = flow.clock.now();
    let asked = ask_backup(&mut db, (job, bound.place), (named, browser))
        .await
        .map_err(|_| failed("backup"))?;
    let new = asked.is_some_and(|(_, new)| new)
        || !share_ticked(&mut db, (job, bound.business), browser)
            .await
            .map_err(|_| failed("share"))?;
    if new {
        let admitted = admit_pick_choice_on(&mut db, ip, flow.clock.real_now()).await;
        if admitted.map_err(|_| failed("choice limit"))? != Admission::Admitted {
            return Ok(false);
        }
    }
    let mut tx = db.begin().await.map_err(|_| failed("pick choices"))?;
    if let Some((want, _)) = asked {
        store_backup(&mut tx, want, browser, now)
            .await
            .map_err(|_| failed("backup"))?;
    }
    tick_share(&mut tx, (job, bound.business), browser, now)
        .await
        .map_err(|_| failed("share"))?;
    tx.commit().await.map_err(|_| failed("pick choices"))?;
    Ok(true)
}

// --- Sending the code ---------------------------------------------------------------------------
// Every send first passes the per-address limit, and every try of a code another. Past a limit the
// page says so and Twilio is not asked. Picking again the quote that already waits, with the same
// backup, shows the result and sends nothing.

/// Starts the code for `quote` of `job` and renders what happened in `view`: the result page for
/// the quote already waiting, else the code step with its line, in the language `view` came with.
pub(super) async fn started<V>(
    flow: &PickFlow<V>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    (job, bound, tiered): (Uuid, Bound, bool),
    mut view: CodeView,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    let browser = browser(&view.csrf);
    match start_code(
        flow,
        (keys, ip),
        (job, bound.place, tiered),
        (&browser, view.call_tapped),
    )
    .await
    {
        Ok(Start::Same) => done(flow, job, (view.request, bound.number), view.token).await,
        Ok(Start::Delivery(line, form, channel)) => {
            view.line = Some(line);
            view.form = form;
            view.channel = channel;
            view.call_offer = !form && channel == Some(CodeChannel::Call);
            view.call_help = !form && line == CALL_UNAVAILABLE;
            render(view)
        }
        Ok(Start::Line(line, form)) => {
            view.line = Some(line);
            view.form = form;
            render(view)
        }
        Err(status) => status.into_response(),
    }
}

/// What the code step's start found.
pub(super) enum Start {
    /// The quote is already the waiting pick: no code (TD-PICK-47).
    Same,
    /// The line to show, and whether the form shows under it.
    Line(PageLine, bool),
    /// The delivery line, form state and channel used for the page copy.
    Delivery(PageLine, bool, Option<CodeChannel>),
}

/// Sends the page code for the quote at list place `quote` of `job`, unless that quote already waits with the backup
/// `browser` last asked for (no code; a different backup needs one; a package choice,
/// `tiered`, always needs one, as the waiting pick may hold another package), the
/// homeowner paused the job (CON-029) or her number can't be texted (`send_window`): then a
/// line saying nothing was picked and no form (PICK-013, PICK-055). Failures are a bare
/// 500, logged once with no value.
async fn start_code<V>(
    flow: &PickFlow<V>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    (job, quote, tiered): (Uuid, usize, bool),
    (browser, call_tapped): (&Browser, bool),
) -> Result<Start, StatusCode>
where
    V: VerifyAdapter + Send + Sync,
{
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let same = !tiered
        && waiting_quote(&mut db, job)
            .await
            .map_err(|_| failed("pick"))?
            == Some(quote);
    if same
        && !backup_changed(&mut db, (job, quote), browser)
            .await
            .map_err(|_| failed("backup"))?
    {
        return Ok(Start::Same);
    }
    let paused = paused_by_homeowner(&mut db, job)
        .await
        .map_err(|_| failed("pause"))?;
    let owner = job_homeowner(&mut db, job)
        .await
        .map_err(|_| failed("homeowner"))?;
    let now = flow.clock.now();
    let Some(owner) = owner.filter(|_| !paused) else {
        return Ok(Start::Line(refusal_line(keys, now), false));
    };
    let window = send_window(&mut db, &keys.vault, owner.contact, now)
        .await
        .map_err(|_| failed("window"))?;
    route_code(
        flow,
        db,
        (keys, ip),
        (job, owner.contact),
        (window, call_tapped),
    )
    .await
}

/// PICK-029, CON-029: the line for a pick that gets no code (a paused job, an opted-out number,
/// or before Gate C one that can't be texted):
/// `CANT_TEXT` before the launch date; after it `CODE_UNAVAILABLE`, which never says "text", so it
/// stays true while codes go by email or texting is suspended.
pub(super) fn refusal_line<V>(keys: &PickCodeKeys<V>, now: Timestamp) -> PageLine {
    if keys.texting.1.is_none_or(|launch| launch > now) {
        CANT_TEXT
    } else {
        CODE_UNAVAILABLE
    }
}

/// TXT-034: whether texts to homeowners go: before the launch date the send itself says why not,
/// and after it a homeowner texting number must be live.
async fn texting_on<V>(
    keys: &PickCodeKeys<V>,
    db: &mut PoolConnection<Postgres>,
    now: Timestamp,
) -> Result<bool, StatusCode> {
    if keys.texting.1.is_none_or(|launch| launch > now) {
        return Ok(true);
    }
    let number = homeowner_texting_number(db, keys.texting.clone(), now).await;
    Ok(number.map_err(|_| failed("texting mode"))?.is_some())
}

/// PICK-029: whether the review step may say that `job`'s homeowner gets a text: texting is on and
/// she has not opted out. Check current suppression without opening her phone number.
pub(super) async fn will_text<V>(
    flow: &PickFlow<V>,
    db: &mut PoolConnection<Postgres>,
    job: Uuid,
) -> Option<bool> {
    let (Some(keys), Some(owner)) = (&flow.keys, job_homeowner(db, job).await.ok()?) else {
        return Some(false);
    };
    let clear = contact_unlisted(db, owner.contact).await.ok()?;
    Some(clear && texting_on(keys, db, flow.clock.now()).await.ok()?)
}

/// PICK-029, TXT-034, CON-013: use the same Gate C and sender predicate as the home page. `db` is
/// given back before the send limit and the code send, which take their own connections, so no
/// pooled connection waits on a second or on Verify.
async fn route_code<V: VerifyAdapter>(
    flow: &PickFlow<V>,
    mut db: PoolConnection<Postgres>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    ids: (Uuid, Uuid),
    (window, tapped): (SendWindow, bool),
) -> Result<Start, StatusCode> {
    let now = flow.clock.now();
    let opted_out = matches!(window, SendWindow::OptedOut);
    let before_gate = keys.texting.1.is_none_or(|launch| launch > now);
    let when = (now, keys.threshold);
    let live = texting_on(keys, &mut db, now).await?;
    if !opted_out && live && !matches!(window, SendWindow::NotTextable) {
        drop(db);
        if tapped {
            return Ok(Start::Line(CODE_UNAVAILABLE, false));
        }
        if !send_admitted(flow, keys, ip).await? {
            return Ok(Start::Line(CAPPED, true));
        }
        let sent = send_page_code(&flow.pool, &keys.code_keys(), ids, PAGE_ASK, when).await;
        return Ok(delivery(sent, CodeChannel::Sms));
    }
    let refused = refusal_line(keys, now);
    if !opted_out && before_gate {
        return Ok(Start::Line(refused, false));
    }
    route_off_text(
        flow,
        db,
        (keys, ip),
        ids,
        (opted_out.then_some(refused), tapped),
    )
    .await
}
