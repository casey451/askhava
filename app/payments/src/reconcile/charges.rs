//! Matches charges to ledger rows and retries incomplete reconciliation.
//! Requirements: FEE-026, FEE-028, FEE-029, FEE-030.

use super::*;

/// Runs [`one_charge`] and says why the charge is still open, if it is: a failed write is counted,
/// alerted with [`CHARGE_FAILED_ALERT`] and open as [`OpenWhy::WriteFailed`]. A
/// `retry` of a stored row raises no per-charge alert: [`OPEN_CHARGE_ALERT`] is its one alert.
/// A charge on a known pick joins `known` for the FEE-030 match.
pub(super) async fn settle(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    attempt: (&StripeCharge, Timestamp, bool),
    report: &mut ReconcileReport,
    known: &mut Vec<StripeCharge>,
) -> Result<Option<OpenWhy>, MoneyEventError> {
    match one_charge(pool, stripe, id_secret, attempt, report).await {
        Ok((held, open)) => {
            known.extend(held);
            Ok(open)
        }
        Err(_) => {
            report.failed += 1;
            if !attempt.2 {
                alert(&mut *db(pool.acquire().await)?, CHARGE_FAILED_ALERT, None).await?;
            }
            Ok(Some(OpenWhy::WriteFailed))
        }
    }
}

/// Plans and appends one charge, then sends its refund after the commit. When the charge names a
/// known pick, returns it as Stripe now holds it (refunded if this run refunded it), for the
/// FEE-030 match, with why it is still open, if it is: a refund not taken, else its own ledger
/// charge and refund differing from Stripe's.
async fn one_charge(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    (charge, now, retry): (&StripeCharge, Timestamp, bool),
    report: &mut ReconcileReport,
) -> Result<(Option<StripeCharge>, Option<OpenWhy>), MoneyEventError> {
    let mut tx = db(pool.begin().await)?;
    let pick = pick_facts(&mut tx, charge).await?;
    let (has_charge, net) = ledger_facts(&mut tx, charge).await?;
    let plan = plan_charge(charge, pick, (has_charge, net > 0));
    if let Some(facts) = pick {
        for (kind, cents) in &plan.lines {
            append(&mut tx, charge, facts, (*kind, *cents)).await?;
        }
        dashboard::book(&mut tx, charge, facts, net, now).await?;
        report.auto_matched += usize::from(plan.unknown);
    }
    if plan.unknown && first_seen(&mut tx, charge, pick, plan.refund, now).await? {
        alert(&mut tx, UNKNOWN_CHARGE_ALERT, pick.map(|p| p.pick)).await?;
    }
    db(tx.commit().await)?;
    let mut held = charge.clone();
    if net > charge.refunded_cents && pick.is_some_and(|p| p.own_intent) {
        dashboard::recheck(pool, stripe, charge, now).await?;
    }
    let sent = match plan.refund.filter(|_| net == 0) {
        Some(why) => {
            let attempt = (charge, now, retry);
            refund(pool, stripe, id_secret, attempt, (pick, why), report).await?
        }
        None => Sent::Nothing,
    };
    let open = match sent {
        Sent::Open(why) => Some(why),
        Sent::Refunded(cents) => {
            held.refunded_cents = cents;
            None
        }
        Sent::Nothing => None,
    };
    let Some(_) = pick else {
        return Ok((None, open));
    };
    if open.is_none() && !ledger_agrees(pool, &held).await? {
        return Ok((Some(held), Some(OpenWhy::Mismatch)));
    }
    Ok((Some(held), open))
}

/// The ledger's gross charge and refund for one charge equal Stripe's; disputes are the webhook's
/// (`record_dispute`) and stay in the run-wide FEE-030 match only.
async fn ledger_agrees(pool: &PgPool, held: &StripeCharge) -> Result<bool, MoneyEventError> {
    let (ledger, _) = ledger_totals(pool, std::slice::from_ref(held)).await?;
    let stripe = MoneyTotals::of_stripe([held])?;
    Ok(ledger.charged == stripe.charged && ledger.refunded == stripe.refunded)
}

/// The pick the charge's PaymentIntent belongs to, else the one its metadata names.
async fn pick_facts(
    conn: &mut PgConnection,
    charge: &StripeCharge,
) -> Result<Option<PickFacts>, MoneyEventError> {
    let row = db(sqlx::query!(
        "SELECT pick_id, business_id, job_id, stripe_intent_id, ended_at IS NOT NULL AS \"ended!\"
           FROM payments.pick_intent
          WHERE stripe_intent_id = $1 OR pick_id = $2
          ORDER BY (stripe_intent_id = $1) DESC LIMIT 1 FOR UPDATE",
        charge.payment_intent,
        charge.pick,
    )
    .fetch_optional(&mut *conn)
    .await)?;
    Ok(row.map(|r| PickFacts {
        pick: r.pick_id,
        business: r.business_id,
        job: r.job_id,
        own_intent: r.stripe_intent_id == charge.payment_intent,
        ended: r.ended,
    }))
}

/// Whether the ledger holds this charge, and its net refund in cents.
async fn ledger_facts(
    conn: &mut PgConnection,
    charge: &StripeCharge,
) -> Result<(bool, i64), MoneyEventError> {
    let row = db(sqlx::query!(
        "SELECT bool_or(kind = 'charge' AND stripe_id = $1) AS has_charge,
                sum(CASE WHEN kind = 'refund' AND stripe_id = $2 THEN amount_cents
                         WHEN kind = 'refund-reversal' AND stripe_id = $2 THEN -amount_cents
                         ELSE 0 END)::bigint AS net
           FROM payments.ledger_entry WHERE stripe_id IN ($1, $2)",
        charge.id,
        charge.payment_intent,
    )
    .fetch_one(&mut *conn)
    .await)?;
    Ok((row.has_charge.unwrap_or(false), row.net.unwrap_or(0)))
}

/// The ledger key and Stripe ID of a planned line. A charge or refund on the pick's own intent uses
/// the per-pick key the success path ([`charge_key`]) or `request_refund` uses, so neither can
/// double it, and a second paid pick of the same business on the same job keeps its own (FEE-028,
/// FEE-030).
fn key_and_id(charge: &StripeCharge, facts: PickFacts, kind: EntryKind) -> (String, String) {
    match (kind, facts.own_intent) {
        (EntryKind::Charge, true) => (charge_key(facts.pick), charge.id.clone()),
        (EntryKind::Charge, false) => {
            (format!("reconcile.charge.{}", charge.id), charge.id.clone())
        }
        (EntryKind::Refund, true) => (
            format!("refund.{}", facts.pick),
            charge.payment_intent.clone(),
        ),
        (EntryKind::Refund, false) => (
            format!("reconcile.refund.{}", charge.id),
            charge.payment_intent.clone(),
        ),
        _ => (
            format!("reconcile.fee.{}", charge.balance_transaction),
            charge.balance_transaction.clone(),
        ),
    }
}

async fn append(
    conn: &mut PgConnection,
    charge: &StripeCharge,
    facts: PickFacts,
    (kind, cents): (EntryKind, i64),
) -> Result<(), MoneyEventError> {
    let (mut key, stripe_id) = key_and_id(charge, facts, kind);
    if kind == EntryKind::Refund && facts.own_intent {
        // A replacement after a reversal has a new ledger entry even if its cents match.
        // The pick lock protects this count, and the per-pick prefix lets a retry see it.
        let (refunds, reversals) = crate::refunds::held(conn, facts.pick).await?;
        if reversals > 0 && refunds == reversals {
            key = format!("{key}.replacement.{reversals}");
        }
    }
    let entry = LedgerEntry::new(NewEntry {
        kind,
        business: Some(facts.business),
        job: Some(facts.job),
        amount_cents: cents,
        stripe_id: Some(&stripe_id),
        idempotency_key: &key,
    })?;
    ledger_append(conn, &entry).await?;
    Ok(())
}

/// Records an unknown charge once; true when this run wrote the row (so its alert is new).
pub(super) async fn first_seen(
    conn: &mut PgConnection,
    charge: &StripeCharge,
    pick: Option<PickFacts>,
    why: Option<RefundWhy>,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    let done = db(sqlx::query!(
        "INSERT INTO payments.reconcile_charge
           (stripe_charge_id, stripe_intent_id, pick_id, refund_reason, seen_at)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (stripe_charge_id) DO NOTHING",
        charge.id,
        charge.payment_intent,
        pick.map(|p| p.pick),
        why.map(RefundWhy::code),
        now.to_sqlx() as _,
    )
    .execute(&mut *conn)
    .await)?;
    Ok(done.rows_affected() == 1)
}

/// FEE-029, FEE-026: refunds the charge in full once. A charge on the pick's own intent
/// goes through `request_refund` (its refund row under the pick's lock, so the
/// late-success refund and this one are one refund, with the try keys, hourly retry and
/// alert) when the pick has an evidence record; otherwise [`own_refund`] sends it.
/// `Unchanged` (a try in flight) is [`OpenWhy::RefundPending`], as is a `Failed` answer
/// whose refund row Stripe holds `pending` ([`refund_state`] `InFlight`), and `Blocked`
/// (disputed) owes nothing more. `Refunded` is held at the amount that was booked (the
/// latest refund entry, via [`last_refund`]), which is Stripe's own `usd` amount and not
/// the charge.
pub(super) async fn refund(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    attempt: (&StripeCharge, Timestamp, bool),
    (pick, why): (Option<PickFacts>, RefundWhy),
    report: &mut ReconcileReport,
) -> Result<Sent, MoneyEventError> {
    let now = attempt.1;
    if let Some(facts) = pick.filter(|f| f.own_intent) {
        match request_refund(pool, stripe, id_secret, (facts.pick, LATE_TRIGGER), now).await {
            Err(MoneyEventError::NothingCharged) => {}
            Ok(RefundOutcome::Refunded(_)) => {
                report.refunded += 1;
                let mut conn = db(pool.acquire().await)?;
                let booked = last_refund(&mut conn, facts.pick).await?;
                return Ok(Sent::Refunded(booked.unwrap_or(attempt.0.amount_cents)));
            }
            Ok(RefundOutcome::Failed) => {
                report.refund_failed += 1;
                return failed_why(pool, facts.pick).await;
            }
            Ok(RefundOutcome::Unchanged) => return Ok(Sent::Open(OpenWhy::RefundPending)),
            Ok(RefundOutcome::Blocked) => return Ok(Sent::Nothing),
            Err(e) => return Err(e),
        }
    }
    own_refund(pool, stripe, id_secret, attempt, (pick, why), report).await
}

/// `request_refund` answers `Failed` both for a refused refund and for one Stripe holds `pending`;
/// the pick's refund row tells them apart.
async fn failed_why(pool: &PgPool, pick: Uuid) -> Result<Sent, MoneyEventError> {
    let state = refund_state(&mut *db(pool.acquire().await)?, pick).await?;
    Ok(Sent::Open(if state == PickRefundState::InFlight {
        OpenWhy::RefundPending
    } else {
        OpenWhy::RefundRefused
    }))
}

/// The reconcile's own refund of a charge with no evidence record. The Stripe key names the charge,
/// the reason and the night, so a rerun the same night gets Stripe's first answer and a refused
/// refund (which Stripe would replay for the same key) is a new try the next night; a refund made
/// on a lost answer shows as refunded in the next list and is not sent again. A failure raises
/// [`REFUND_FAILED_ALERT`], except on a `retry` of a stored row, whose one alert is
/// [`OPEN_CHARGE_ALERT`]; the ledger `refund` entry follows Stripe's `succeeded` only, and a
/// `pending` answer appends nothing and counts neither way. A `succeeded` refund is booked by
/// [`own_booked`].
async fn own_refund(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    (charge, now, retry): (&StripeCharge, Timestamp, bool),
    (pick, why): (Option<PickFacts>, RefundWhy),
    report: &mut ReconcileReport,
) -> Result<Sent, MoneyEventError> {
    let night = now.as_second().div_euclid(86_400).to_string();
    let key = IdempotencyKey::derive(
        id_secret,
        RECONCILE_ACTION,
        &[&charge.id, why.code(), &night],
    );
    let intent = &charge.payment_intent;
    let reply = if let Some(facts) = pick {
        let id = facts.pick.to_string();
        stripe
            .send_pick_refund(&key, intent, (&id, charge.amount_cents))
            .await
            .and_then(|raw| Refund::checked(raw, Some(intent)))
    } else {
        stripe.refund(&key, intent).await
    };
    let refund = match reply {
        Ok(r) if r.state == RefundState::Succeeded => r,
        Ok(r) if matches!(r.state, RefundState::Pending | RefundState::RequiresAction) => {
            return Ok(Sent::Open(OpenWhy::RefundPending));
        }
        _ => {
            report.refund_failed += 1;
            if !retry {
                let mut conn = db(pool.acquire().await)?;
                alert(&mut conn, REFUND_FAILED_ALERT, pick.map(|p| p.pick)).await?;
            }
            return Ok(Sent::Open(OpenWhy::RefundRefused));
        }
    };
    report.refunded += 1;
    let (cents, flagged) = own_booked(&refund, charge.amount_cents);
    let mut tx = db(pool.begin().await)?;
    if let Some(facts) = pick {
        append(&mut tx, charge, facts, (EntryKind::Refund, cents)).await?;
    }
    if let Some(kind) = flagged {
        flag_refund(&mut tx, kind, pick).await?;
    }
    db(tx.commit().await)?;
    Ok(Sent::Refunded(cents))
}

/// FEE-026, FEE-028: the cents the reconcile books for its own succeeded refund
/// and the alert it raises, by [`Refund::amount_against`]: another `usd` amount at Stripe's
/// amount with [`REFUND_MISMATCH_ALERT`]; another currency at the charge, never the foreign
/// figure, with [`REFUND_UNCONFIRMED_ALERT`]; the charge with none when full or not reported (the
/// next night's list or retry compares the ledger's refund with Stripe's refunded amount).
fn own_booked(refund: &Refund, charged: i64) -> (i64, Option<&'static str>) {
    match refund.amount_against(charged) {
        RefundAmount::Full | RefundAmount::Missing => (charged, None),
        RefundAmount::Differs(cents) => (cents, Some(REFUND_MISMATCH_ALERT)),
        RefundAmount::Foreign => (charged, Some(REFUND_UNCONFIRMED_ALERT)),
    }
}

/// One High refund-amount alert: on a known pick only while none is open for it (as `refunds`
/// does), else with no subject.
async fn flag_refund(
    conn: &mut PgConnection,
    kind: &'static str,
    pick: Option<PickFacts>,
) -> Result<(), MoneyEventError> {
    let Some(facts) = pick else {
        return alert(conn, kind, None).await;
    };
    raise_alert_once(conn, kind, Severity::High, (PICK_SUBJECT, facts.pick))
        .await
        .map(drop)
        .map_err(|_| MoneyEventError::Database)
}

/// Keep slow retrievals and refunds in smaller batches than Stripe list reads.
/// The worker also checks the time budget between charges.
const RETRY_PAGE: i64 = 8;

/// A bounded page of stored charges not yet tried on this pass.
/// The original start time stays fixed across continuations. A committed attempt
/// sets last_tried to this time, even when the charge remains unsettled.
pub(super) async fn open_rows(
    pool: &PgPool,
    now: Timestamp,
) -> Result<Vec<StripeCharge>, MoneyEventError> {
    let rows = db(sqlx::query!(
        "SELECT stripe_charge_id, stripe_intent_id, pick_id, amount_cents, refunded_cents,
                fee_cents, balance_transaction
           FROM payments.reconcile_open WHERE settled_at IS NULL AND last_tried < $1
          ORDER BY last_tried, id LIMIT $2",
        now.to_sqlx() as _,
        RETRY_PAGE,
    )
    .fetch_all(pool)
    .await)?;
    Ok(rows
        .into_iter()
        .map(|r| StripeCharge {
            id: r.stripe_charge_id,
            payment_intent: r.stripe_intent_id,
            pick: r.pick_id,
            amount_cents: r.amount_cents,
            refunded_cents: r.refunded_cents,
            dispute: None,
            balance_transaction: r.balance_transaction,
            fee_cents: r.fee_cents,
        })
        .collect())
}

/// FEE-029: reuse stored facts with the current refund and dispute.
/// A missing or unreadable charge remains open for a later night. The caller records
/// the result with the page's running totals, after all Stripe calls have returned.
pub(super) async fn retry_charge(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    id_secret: &SecretString,
    (charge, now): (&StripeCharge, Timestamp),
    report: &mut ReconcileReport,
    known: &mut Vec<StripeCharge>,
) -> Result<Option<OpenWhy>, MoneyEventError> {
    report.retried += 1;
    let current = match stripe.fetch_charge(&charge.id).await {
        Err(_) => return Ok(Some(OpenWhy::StripeUnreadable)),
        Ok(None) => return Ok(Some(OpenWhy::NotFound)),
        Ok(Some(current)) => current,
    };
    let fresh = StripeCharge {
        refunded_cents: current.refunded_cents,
        dispute: current.dispute,
        ..charge.clone()
    };
    if !fresh.is_well_formed() {
        return Ok(Some(OpenWhy::StripeUnreadable));
    }
    settle(pool, stripe, id_secret, (&fresh, now, true), report, known).await
}

/// Stores a charge left open (a new row, or the next try of its row, reopened if it had
/// settled), or marks its unsettled row settled. A settled charge with no row writes nothing.
pub(super) async fn record(
    conn: &mut PgConnection,
    charge: &StripeCharge,
    open: Option<OpenWhy>,
    now: Timestamp,
) -> Result<(), MoneyEventError> {
    let Some(why) = open else {
        db(sqlx::query!(
            "UPDATE payments.reconcile_open
                SET settled_at = $2, last_tried = $2, tries = tries + 1
              WHERE stripe_charge_id = $1 AND settled_at IS NULL",
            charge.id,
            now.to_sqlx() as _,
        )
        .execute(conn)
        .await)?;
        return Ok(());
    };
    db(sqlx::query!(
        "INSERT INTO payments.reconcile_open (stripe_charge_id, stripe_intent_id, pick_id,
           amount_cents, refunded_cents, fee_cents, balance_transaction, first_seen, last_tried,
           tries, last_code)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8, 1, $9)
         ON CONFLICT (stripe_charge_id) DO UPDATE
            SET last_tried = EXCLUDED.last_tried, tries = reconcile_open.tries + 1,
                last_code = EXCLUDED.last_code, settled_at = NULL",
        charge.id,
        charge.payment_intent,
        charge.pick,
        charge.amount_cents,
        charge.refunded_cents,
        charge.fee_cents,
        charge.balance_transaction,
        now.to_sqlx() as _,
        why.code(),
    )
    .execute(conn)
    .await)?;
    Ok(())
}
