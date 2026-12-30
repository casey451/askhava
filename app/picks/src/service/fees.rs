//! Reads pick prices and stores the applicable fee tier.
//! Requirements: CON-029, FEE-004, FEE-005, FEE-007, FEE-045, PICK-008, PICK-010, PICK-015, PICK-016, PICK-031, PICK-032, PICK-045, PICK-053, PRIV-005, REC-002, REC-010, SEC-037.

use super::*;

/// No Terms line was sent for the job: send it with "Reply <n> YES again to pick." and record
/// it; nothing is picked (PICK-016).
pub(super) async fn terms_first(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<Option<Uuid>, PicksError> {
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
    ];
    let subject = [job.job, out.input.inbox];
    let (outbox, version) = out.say(tx, TERMS_TEMPLATE, &subject, &values).await?;
    models::insert_terms_line(tx, (job.job, outbox), &version, out.input.at).await?;
    Ok(None)
}

/// Picks quote `quote` of `job` by text (PICK-015, PICK-031, PICK-032), `quote` its shown number
/// (PICK-008): a waiting pick of the business that number names (compared by business,
/// never by stored number) is the same quote; the same quote again only
/// repeats the reply; another quote is [`place`]d, but a tiers quote, whose package a text cannot
/// name, stores nothing and gets [`package_reply`] (PICK-053). A waiting pick that is no
/// longer waiting when it is ended (the business confirmed it meanwhile) is
/// [`PicksError::MovedOn`]: the caller rolls back and no second pick is made.
pub(super) async fn pick_quote(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<Option<Uuid>, PicksError> {
    let input = out.input;
    let Some(business) = shown_business(tx, job.job, quote).await? else {
        return no_quote(tx, out, job, quote).await;
    };
    let waiting = models::waiting_pick(tx, job.job).await?;
    let pick = match waiting {
        Some((id, _, b)) if b == business => id,
        _ if matches!(
            quote_price(tx, job.job, business).await?,
            Some(Price::Tiers(_))
        ) =>
        {
            package_reply(tx, out, job, quote).await?;
            return Ok(None);
        }
        _ => {
            let by = (input.actor, input.at);
            let chosen = (business, None);
            let placed = place(tx, (job, waiting), chosen, by, Some(input.inbox)).await?;
            let Some(pick) = placed else {
                return no_quote(tx, out, job, quote).await;
            };
            pick
        }
    };
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
    ];
    out.say(tx, DONE_TEMPLATE, &[pick], &values).await?;
    Ok(Some(pick))
}

/// PICK-008: the no-such-quote reply for a quote withdrawn or made unavailable while the
/// text pick waited on the job's lock; nothing was picked.
async fn no_quote(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<Option<Uuid>, PicksError> {
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
    ];
    out.say(tx, NO_QUOTE_TEMPLATE, &[job.job, out.input.inbox], &values)
        .await?;
    Ok(None)
}

/// PICK-053, PICK-010, SEC-037: queues [`PACKAGE_TEMPLATE`] with her quote-page
/// link `https://<domain>/q/<token>`. The token is `jobs`' live one for
/// the job, or a new one when it has none, with `IdSecret` version 1 over the `ID_SECRET`
/// the text pick has, as the composition keys every link token; it is never logged. The savepoint
/// is rolled back when the outbox row was already there (a reprocessed inbound).
async fn package_reply(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<(), PicksError> {
    let key = IdSecret::new(1, out.secret.clone()).map_err(|_| PicksError::Job)?;
    let mut point = tx.begin().await.map_err(dberr(PicksError::Database))?;
    let token = live_or_issue(&mut point, &key, job.job, out.input.at)
        .await
        .map_err(|_| PicksError::Job)?;
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
        (
            "link",
            format!("https://{}/q/{}", brand().domain(), token.as_str()),
        ),
    ];
    let subject = [job.job, out.input.inbox];
    let (_, _, created) = out
        .queue(&mut point, PACKAGE_TEMPLATE, &subject, &values)
        .await?;
    let ended = if created {
        point.commit().await
    } else {
        point.rollback().await
    };
    ended.map_err(dberr(PicksError::Database))
}

/// The stored price of `business`'s quote on `job`; none when it is withdrawn or its price does
/// not read back.
pub(super) async fn quote_price(
    tx: &mut PgConnection,
    job: Uuid,
    business: Uuid,
) -> Result<Option<Price>, PicksError> {
    let prices = quoted_prices(tx, job)
        .await
        .map_err(|_| PicksError::Quotes)?;
    Ok(prices
        .into_iter()
        .find(|q| q.business == business && !q.withdrawn)
        .and_then(|q| q.price))
}

/// The pick core both channels use (PICK-015, PICK-032, PICK-045): ends the `waiting`
/// pick of `job` as `replaced` with its business's withdrawal notice, moves the job from Quotes
/// ready to Awaiting confirm (a job already there stays, so the Confirm window does not restart),
/// and stores the new pick of `business`'s quote with its audit row and pick notice; `inbox` is the text
/// pick's inbound text, `None` on the page (channel `page`); `tier` is the package chosen on a
/// tiers quote. The fee is fixed with the pick (`new_pick`); no free win or
/// release here. All of it runs in a savepoint: when `new_pick` finds the quote withdrawn or
/// unavailable after the move it is rolled back and `None` is answered (PICK-008).
pub(super) async fn place(
    tx: &mut PgConnection,
    view: (&JobView, Option<(Uuid, i32, Uuid)>),
    quote: (Uuid, Option<&ChosenTier>),
    by: (Actor, Timestamp),
    inbox: Option<Uuid>,
) -> Result<Option<Uuid>, PicksError> {
    let mut point = tx.begin().await.map_err(dberr(PicksError::Database))?;
    let pick = moved_pick(&mut point, view, quote, by, inbox).await?;
    let ended = if pick.is_some() {
        point.commit().await
    } else {
        point.rollback().await
    };
    ended.map_err(dberr(PicksError::Database))?;
    Ok(pick)
}

/// [`place`]'s steps inside its savepoint: the waiting pick's end first (the pick row before
/// the job row, as `cant_take_job` and the `backup_choice` callers lock them, so the two orders
/// never deadlock), then the job's row lock (`jobs::api::lock_for_quote_change`, so a quote
/// withdrawal holding it commits before the pick's re-read, even with no move),
/// the job's move and the pick.
async fn moved_pick(
    tx: &mut PgConnection,
    (job, waiting): (&JobView, Option<(Uuid, i32, Uuid)>),
    quote: (Uuid, Option<&ChosenTier>),
    (actor, at): (Actor, Timestamp),
    inbox: Option<Uuid>,
) -> Result<Option<Uuid>, PicksError> {
    if let Some((old, _, business)) = waiting
        && !end(tx, (job.job, old, business), "replaced", (actor, at)).await?
    {
        return Err(PicksError::MovedOn);
    }
    lock_for_quote_change(tx, job.job)
        .await
        .map_err(|_| PicksError::Job)?;
    if let Some(arrow) = pick_move(job.stage) {
        let moved = move_to(tx, job.job, arrow, at, actor).await;
        if !matches!(moved, Ok(Guarded::Applied(()))) {
            return Err(moved.map_or(PicksError::Job, |_| PicksError::MovedOn));
        }
    }
    new_pick(tx, (job.job, quote, inbox), (actor, at)).await
}

/// Stores the pick with the fee fixed from its chosen quote (FEE-005) and, on a tiers quote,
/// its chosen package (PICK-053), its audit row and the pick-notice event. A quote whose fee
/// can't be fixed (a tiers quote with no or a stale package, a per-visit price with no
/// schedule), or a non-emergency job whose facts are unsettled, is [`PicksError::Quotes`] and
/// nothing is stored; the caller rolls its transaction back. An emergency pick on default
/// facts raises one [`FEE_FACTS_ALERT`]. PICK-008, PRIV-005: under the job's row lock
/// ([`moved_pick`] takes it) it re-reads the quote after the move, so a withdrawal committed
/// after the caller's check is seen; a quote now withdrawn or unavailable stores nothing and
/// is `None`. The pick is bound to `business`, never to a list place: it stores the page place
/// that business holds now as `quote_number`, and a business no longer on the page stores
/// nothing.
async fn new_pick(
    tx: &mut PgConnection,
    (job, (business, tier), inbox): (Uuid, (Uuid, Option<&ChosenTier>), Option<Uuid>),
    (actor, at): (Actor, Timestamp),
) -> Result<Option<Uuid>, PicksError> {
    let page = page_numbering(tx, job).await?;
    let Some(place) = page
        .iter()
        .position(|q| q.is_some_and(|(b, _)| b == business))
    else {
        return Ok(None);
    };
    if page[place] != Some((business, true)) {
        return Ok(None);
    }
    let number = i32::try_from(place + 1).map_err(|_| PicksError::Quotes)?;
    let (fee, unsettled) = picked_fee(tx, (job, business), tier).await?;
    let row = (job, business, number, inbox);
    let pick = models::insert_pick(tx, row, at).await?;
    if let Some(tier) = tier {
        store_tier(tx, pick, tier).await?;
    }
    fix_fee_at_pick(tx, pick, BusinessId(business), job, &fee, at)
        .await
        .map_err(|_| PicksError::Database)?;
    if unsettled {
        facts_alert(tx, pick).await?;
    }
    pick_audit(tx, actor, "picks.picked", pick).await?;
    let payload = serde_json::json!({ "pick": pick, "job": job, "business": business });
    event(tx, PICK_MADE_KIND, pick, payload, at).await?;
    Ok(Some(pick))
}

/// PICK-053: writes the chosen package's index, name and price on `pick`, in the pick's
/// transaction (migration 0179).
async fn store_tier(
    tx: &mut PgConnection,
    pick: Uuid,
    tier: &ChosenTier,
) -> Result<(), PicksError> {
    let index = i16::try_from(tier.index).map_err(|_| PicksError::Quotes)?;
    let cents = i64::try_from(tier.cents).map_err(|_| PicksError::Quotes)?;
    sqlx::query!(
        "UPDATE picks.pick SET tier_index = $2, tier_name = $3, tier_cents = $4 WHERE id = $1",
        pick,
        index,
        tier.name,
        cents,
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(dberr(PicksError::Database))
}

/// FEE-005, FEE-007, FEE-045, REC-010: the introduction
/// fee by job size of `business`'s chosen quote on `job` (its package `tier` on a tiers quote),
/// from its amounts, period and visit schedule and the job's facts under the fee terms in force,
/// through `quotes::api`, `jobs::api` and `payments::api` only; `true` with it when an emergency
/// job's unsettled facts were replaced by the defaults.
async fn picked_fee(
    tx: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    tier: Option<&ChosenTier>,
) -> Result<(PickedFee, bool), PicksError> {
    let prices = quoted_prices(tx, job)
        .await
        .map_err(|_| PicksError::Quotes)?;
    let price = prices
        .into_iter()
        .find(|q| q.business == business && !q.withdrawn)
        .and_then(|q| q.price)
        .ok_or(PicksError::Quotes)?;
    let schedule = visit_schedule_of(tx, (job, business))
        .await
        .map_err(|_| PicksError::Quotes)?;
    let (facts, unsettled) = job_fee_facts(tx, job).await?;
    let (chosen, period, facts) =
        fee_inputs(&price, (tier, schedule), facts).ok_or(PicksError::Quotes)?;
    let terms = fee_terms_in_force(tx)
        .await
        .map_err(|_| PicksError::Database)?;
    fee_at_pick(chosen, period, facts, terms.mode(), None)
        .map(|fee| (fee, unsettled))
        .map_err(|_| PicksError::Quotes)
}

/// FEE-004, FEE-045: `job`'s fee facts from its latest stored codes, resolved by
/// `payments`; `true` with them when they were unsettled (no row, an unknown code, candidates
/// outside the category) on an emergency job, which takes [`JobFeeFacts::EMERGENCY_DEFAULT`].
/// Unsettled facts on any other job are [`PicksError::Quotes`] (fail closed).
async fn job_fee_facts(
    tx: &mut PgConnection,
    job: Uuid,
) -> Result<(JobFeeFacts, bool), PicksError> {
    let row = job_facts(tx, job).await.map_err(|_| PicksError::Database)?;
    let codes = row.as_ref().map(|r| JobCodes {
        category: &r.category,
        job_types: &r.job_types,
    });
    let resolved = resolve_fee_facts(tx, codes)
        .await
        .map_err(|_| PicksError::Database)?;
    if let Some(facts) = resolved {
        return Ok((facts, false));
    }
    let emergency = current(tx, job)
        .await
        .map_err(|_| PicksError::Job)?
        .emergency;
    if emergency {
        Ok((JobFeeFacts::EMERGENCY_DEFAULT, true))
    } else {
        Err(PicksError::Quotes)
    }
}

/// FEE-005: raises the High [`FEE_FACTS_ALERT`] about `pick`, by ID only, so the owner can
/// check the fee stored on default facts before the business confirms.
async fn facts_alert(tx: &mut PgConnection, pick: Uuid) -> Result<(), PicksError> {
    let alert = NewAlert {
        kind: FEE_FACTS_ALERT,
        severity: Severity::High,
        subject: Some(("picks.pick", pick)),
    };
    raise_alert(tx, &alert)
        .await
        .map(|_| ())
        .map_err(|_| PicksError::Audit)
}

/// FEE-004, FEE-005: the fee inputs a stored price and the job's `facts`
/// give: the quote, its period and the job as the fee sees it (`JobFeeFacts::period_job`: one-time
/// when every candidate is, else a period quote is a recurring job type and any other one-time;
/// the $75 recurring cap, no flat-mode edit). A tiers quote is priced on the chosen package `tier`
/// and a per-visit price on its visit `schedule` (REC-010); with no package, a
/// stale one (another name in that place) or no schedule there is no fee: none.
pub(crate) fn fee_inputs(
    price: &Price,
    (tier, schedule): (Option<&ChosenTier>, Option<VisitSchedule>),
    facts: JobFeeFacts,
) -> Option<(FeeQuote, Option<FeePeriod>, PeriodJob)> {
    let (chosen, period) = match price {
        Price::Firm(cents) => (FeeQuote::Fixed(*cents), None),
        Price::Range { low, high, .. } => (
            FeeQuote::Range {
                low: *low,
                high: *high,
            },
            None,
        ),
        Price::Hourly { rate, hours } => (
            FeeQuote::Hourly {
                rate: *rate,
                hours: *hours,
            },
            None,
        ),
        Price::VisitFee(fee) => (FeeQuote::DiagnosticVisit { visit_fee: *fee }, None),
        Price::Monthly { cents, period, .. } => (
            FeeQuote::Fixed(*cents),
            Some(fee_period(*period, schedule)?),
        ),
        Price::Tiers(tiers) => (FeeQuote::Fixed(tier?.price_in(tiers)?), None),
    };
    let diagnostic_visit = matches!(
        chosen,
        FeeQuote::DiagnosticVisit { .. } | FeeQuote::Hourly { hours: None, .. }
    );
    Some((
        chosen,
        period,
        facts.period_job(diagnostic_visit, period.is_some()),
    ))
}

/// REC-002, REC-010: the fee period of a stored quote period; a per-visit price takes its
/// visit `schedule`'s (weekly visits are weekly, 52 / 12 a month), and has none without one.
#[must_use]
pub const fn fee_period(period: Period, schedule: Option<VisitSchedule>) -> Option<FeePeriod> {
    match (period, schedule) {
        (Period::Visit, Some(VisitSchedule::Weekly)) | (Period::Week, _) => Some(FeePeriod::Weekly),
        (Period::Visit, Some(VisitSchedule::EveryTwoWeeks)) => Some(FeePeriod::EveryTwoWeeks),
        (Period::Visit, Some(VisitSchedule::Monthly)) | (Period::Month, _) => {
            Some(FeePeriod::Monthly)
        }
        (Period::Visit, Some(VisitSchedule::Quarterly)) | (Period::Quarter, _) => {
            Some(FeePeriod::Quarterly)
        }
        (Period::Visit, Some(VisitSchedule::Yearly)) | (Period::Year, _) => Some(FeePeriod::Yearly),
        (Period::Visit, None) => None,
    }
}

/// The quote number of the pick on `job` waiting for Confirm, if any: the page checks it before
/// sending a code, so picking that quote again sends none (PICK-032). It is the page place
/// the waiting pick's business holds now, compared by business (PICK-008).
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn waiting_quote(db: &mut PgConnection, job: Uuid) -> Result<Option<usize>, PicksError> {
    let numbering = page_numbering(db, job).await?;
    Ok(models::waiting_pick(db, job)
        .await?
        .and_then(|(_, _, business)| {
            let at = numbering
                .iter()
                .position(|q| q.is_some_and(|(b, _)| b == business))?;
            Some(at + 1)
        }))
}

/// What [`page_pick`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagePick {
    /// The new pick, now waiting for Confirm (PICK-045).
    Picked(Uuid),
    /// That quote already is the waiting pick: nothing new was stored.
    Same(Uuid),
    /// No pick can be taken: the job no longer takes one (from Payment pending on, or before
    /// Quotes ready), the homeowner paused it (CON-029), or the quote is not on the page or no
    /// longer available.
    Taken,
}
