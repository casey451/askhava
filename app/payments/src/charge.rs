//! The Confirm-and-pay charge: one PaymentIntent per pick, one attempt per press (FEE-016,
//! FEE-017, FEE-037, FEE-041, FEE-047, D-153, D-204, D-365, D-490, D-491).
//!
//! [`open_intent`] creates the pick's one PaymentIntent on the first Confirm-page load under the
//! key derived from `pick-<id>-intent`, and stores it (FEE-047). [`confirm_and_pay`] is the only
//! code that charges: it runs for the business's press alone, never on its own (FEE-016), and in
//! this order: a repeated press answers from its own attempt; the FEE-017 check (the caller's
//! [`PickNow`] and `payments`' own record of the pick: another business's, paid or ended); the
//! charging pause (OPS-024, FEE-038); an undecided earlier attempt is settled by asking Stripe
//! first, and blocks a new try until Stripe says it failed (FEE-037); the monthly fee limit
//! (FEE-041), which ends the pick at once; only then is the PaymentIntent made, if the page has
//! not made it, and a new attempt `pick-<id>-try<n>` started under the pick's row lock (so two
//! presses never make two undecided tries) and the business's fee-limit row lock, where the limit
//! is checked again with every undecided attempt of its other picks reserved (a hard cap,
//! D-1758), confirms it with its own key. A confirm Stripe
//! refuses with a 4xx (other than 401, 402, 403 and 429) charged nothing, so the intent is read
//! again; a 401 or 403 (our key refused), or a 401, 403 or 404 on that read of our own stored
//! `pi_`, is Stripe down, never the business's card (FEE-018, D-4196, T623). No
//! transaction or pooled connection is held across a Stripe call (R11). The timers and events
//! each answer starts are `handlers.rs`'s; a success is booked by [`book_success`] in the
//! transaction that stores it (D-1474): the pick's one FEE-042 evidence record with its `ch_` ID,
//! its one `charge` ledger entry under [`charge_key`] and its receipt task (T359, D-2623). T287 (D-1871): both
//! entry points first hold the press to the fee `payments` stored at the pick (`fee_matches`):
//! any other amount, business or job, or a $0 fee, is `ChargeError::FeeMismatch` before Stripe.

use std::future::Future;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, IdempotencyKey, PaymentIntent, PaymentsAdapter};
use laftly_core::api::arizona;
use laftly_ops::api::{Actor, AuditEntry, NewAlert, Severity, audit, raise_alert};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::handlers::{
    CHECK_AFTER, EndReason, announce_end, answered, charges_paused, end_pick, queue_check, record,
};
use crate::ledger::{EntryKind, LedgerEntry, NewEntry, ledger_append};
use crate::models::{
    BusinessId, ChargeError, ChargeOutcome, PickNow, Press, attempt_label, intent_label,
};
use crate::pick_fee::pick_fee;
use crate::receipts::queue_receipt;
use crate::service::customer_of;
use crate::status::AttemptStatus;

/// The High alert of a success whose charged intent amount differs from the pick's stored fee; the
/// `charge` entry still records the intent amount, the money Stripe took (FEE-042, D-3658).
pub const CHARGE_FEE_MISMATCH_ALERT: &str = "payments.charge_fee_mismatch";
/// The alert subject of a pick's charge: its `payments.pick_intent` row (FEE-042).
const INTENT_SUBJECT: &str = "payments.pick_intent";
/// The idempotency action of a pick's PaymentIntent create (FEE-047, SEC-018).
pub const INTENT_ACTION: &str = "payments.pick_intent";
/// The idempotency action of one charge attempt's confirm (FEE-016, SEC-018).
pub const ATTEMPT_ACTION: &str = "payments.charge_attempt";
/// The audit subject kind of a pick's charge attempts (JOB-005).
pub const ATTEMPT_SUBJECT: &str = "payments.charge_attempt";
/// How long after a confirm starts it may still be on its way to Stripe (the HTTP client gives
/// up at 15 seconds): an intent that still wants a card in that time is not a decline (FEE-037).
pub const IN_FLIGHT: SignedDuration = SignedDuration::from_secs(60);

/// The two Stripe calls a pick's one PaymentIntent needs beyond [`PaymentsAdapter`]: create it
/// unconfirmed, and confirm it with one attempt's key (FEE-047). The adapter methods that post
/// them are T132's (`app/adapters/src/payments.rs`, D-1424).
pub trait IntentStripe: PaymentsAdapter {
    /// Creates the PaymentIntent for `amount_cents` on `customer` with `metadata[pick_id]`,
    /// unconfirmed; returns `pi_…`.
    fn create_intent(
        &self,
        idempotency: &IdempotencyKey,
        customer: &str,
        amount_cents: u32,
        pick_id: &str,
    ) -> impl Future<Output = Result<String, AdapterError>> + Send;

    /// Confirms `intent` on-session with `payment_method` under one attempt's key.
    fn confirm_intent(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> impl Future<Output = Result<PaymentIntent, AdapterError>> + Send;
}

fn db<T>(result: Result<T, sqlx::Error>) -> Result<T, ChargeError> {
    result.map_err(|_| ChargeError::Database)
}

async fn intent_of(conn: &mut PgConnection, pick: Uuid) -> Result<Option<String>, ChargeError> {
    db(sqlx::query_scalar!(
        "SELECT stripe_intent_id FROM payments.pick_intent WHERE pick_id = $1",
        pick
    )
    .fetch_optional(conn)
    .await)
}

/// FEE-005, FEE-016, FEE-047, D-1871, D-2211: the press matches the fee fixed at its pick: a
/// stored charged fee of exactly `press.amount_cents` for the press's business and job, and no
/// PaymentIntent of another amount. Read before anything else, so a mismatch calls no Stripe. A
/// press from another business on a pick whose PaymentIntent is already open is `MovedOn` (T062's
/// FEE-017 answer, kept); [`open_intent`] reads that as a mismatch too.
async fn fee_matches(
    conn: &mut PgConnection,
    press: &Press<'_>,
) -> Result<Option<ChargeOutcome>, ChargeError> {
    let opened = db(sqlx::query!(
        "SELECT business_id, amount_cents FROM payments.pick_intent WHERE pick_id = $1",
        press.pick
    )
    .fetch_optional(&mut *conn)
    .await)?;
    if opened
        .as_ref()
        .is_some_and(|o| o.business_id != press.business.0)
    {
        return Ok(Some(ChargeOutcome::MovedOn));
    }
    let stored = pick_fee(conn, press.pick)
        .await
        .map_err(|_| ChargeError::Database)?
        .ok_or(ChargeError::FeeMismatch)?;
    let pressed = (press.business, press.job, u64::from(press.amount_cents));
    let intent_differs = opened.is_some_and(|o| o.amount_cents != i64::from(press.amount_cents));
    if !stored.charged || (stored.business, stored.job, stored.cents) != pressed || intent_differs {
        return Err(ChargeError::FeeMismatch);
    }
    Ok(None)
}

/// The pick's one PaymentIntent, created on the first call under the key derived from
/// `pick-<id>-intent`, so two tabs, a reload or a retry reach the same one (FEE-047, D-490).
///
/// # Errors
/// [`ChargeError::BadField`] for a $0 fee or an answer that is not `pi_…`;
/// [`ChargeError::FeeMismatch`] when the press does not match the fee fixed at the pick (no
/// Stripe call, D-1871); [`ChargeError::NoCustomer`]; [`ChargeError::Stripe`] (nothing stored);
/// `Database`.
pub async fn open_intent(
    pool: &PgPool,
    stripe: &impl IntentStripe,
    secret: &SecretString,
    press: &Press<'_>,
    at: Timestamp,
) -> Result<String, ChargeError> {
    if press.amount_cents == 0 {
        return Err(ChargeError::BadField);
    }
    let mut conn = db(pool.acquire().await)?;
    if fee_matches(&mut conn, press).await?.is_some() {
        return Err(ChargeError::FeeMismatch);
    }
    if let Some(found) = intent_of(&mut conn, press.pick).await? {
        return Ok(found);
    }
    let customer = customer_of(&mut conn, press.business)
        .await
        .map_err(|_| ChargeError::Database)?
        .ok_or(ChargeError::NoCustomer)?;
    drop(conn);
    let key = IdempotencyKey::derive(secret, INTENT_ACTION, &[&intent_label(press.pick)]);
    let pick = press.pick.to_string();
    let created = stripe
        .create_intent(&key, customer.as_str(), press.amount_cents, &pick)
        .await
        .map_err(|_| ChargeError::Stripe)?;
    if !created.starts_with("pi_") {
        return Err(ChargeError::BadField);
    }
    let mut conn = db(pool.acquire().await)?;
    db(sqlx::query!(
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents,
           stripe_intent_id, emergency, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (pick_id) DO NOTHING",
        press.pick,
        press.business.0,
        press.job,
        i64::from(press.amount_cents),
        created,
        press.emergency,
        at.to_sqlx() as _,
    )
    .execute(&mut *conn)
    .await)?;
    intent_of(&mut conn, press.pick)
        .await?
        .ok_or(ChargeError::Database)
}

/// One "Confirm and pay" press (FEE-016, FEE-017, FEE-037, FEE-041, FEE-047): see the module
/// docs for the order of checks. Every attempt confirms the pick's one PaymentIntent with the key
/// derived from `pick-<id>-try<n>`; nothing here retries a charge.
///
/// # Errors
/// [`ChargeError::BadField`] for a $0 fee or a card ID that is not `pm_…`;
/// [`ChargeError::FeeMismatch`], checked before anything else is read or sent (D-1871); the
/// errors of [`open_intent`]; [`ChargeError::Database`].
pub async fn confirm_and_pay(
    pool: &PgPool,
    stripe: &impl IntentStripe,
    secret: &SecretString,
    press: &Press<'_>,
    at: Timestamp,
) -> Result<ChargeOutcome, ChargeError> {
    if !press.payment_method.starts_with("pm_") || press.amount_cents == 0 {
        return Err(ChargeError::BadField);
    }
    let mut conn = db(pool.acquire().await)?;
    if let Some(stop) = fee_matches(&mut conn, press).await? {
        return Ok(stop);
    }
    let repeated = press_status(&mut conn, press).await?;
    drop(conn);
    if let Some(status) = repeated {
        return repeat_press(pool, stripe, press.pick, status, at).await;
    }
    if let Some(stop) = before_attempt(pool, stripe, press, at).await? {
        return Ok(stop);
    }
    let intent = open_intent(pool, stripe, secret, press, at).await?;
    let mut conn = db(pool.acquire().await)?;
    let try_no = match begin_attempt(&mut conn, press, at).await? {
        Begun::Started(try_no) => try_no,
        Begun::Held => {
            let stop = pick_record(&mut conn, press).await?;
            return Ok(stop.unwrap_or(ChargeOutcome::Pending));
        }
        stop => return Ok(stop.outcome()),
    };
    drop(conn);
    let label = attempt_label(press.pick, try_no);
    let key = IdempotencyKey::derive(secret, ATTEMPT_ACTION, &[&label]);
    let answer = stripe
        .confirm_intent(&key, &intent, press.payment_method)
        .await;
    let (status, charge) = confirm_answer(stripe, &intent, answer).await;
    let status = record(pool, press.pick, try_no, (status, charge.as_deref()), at).await?;
    report(pool, press.pick, status, &intent).await
}

/// The status a confirm's answer means and the intent's `latest_charge`, which a success needs to
/// be recorded (FEE-016, FEE-037, FEE-042, D-3134): a 4xx refusal reads the intent again. That
/// read is a GET on our own stored `pi_`, so a 401, 403 or 404 there is our key or account, not
/// the card: `Unreachable`, FEE-018's Stripe-down path, never a decline (FEE-020, D-4196).
async fn confirm_answer(
    stripe: &impl PaymentsAdapter,
    intent: &str,
    answer: Result<PaymentIntent, AdapterError>,
) -> (AttemptStatus, Option<String>) {
    if let Some(status) = answer_status(&answer) {
        return (status, answer.ok().and_then(|found| found.latest_charge));
    }
    let found = match stripe.fetch_payment_intent(intent).await {
        Ok(found) => Some(found),
        Err(AdapterError::Vendor {
            status: 401 | 403 | 404,
            ..
        }) => return (AttemptStatus::Unreachable, None),
        Err(_) => None,
    };
    let status = AttemptStatus::after_refusal(found.as_ref().map(|f| f.status.as_str()));
    (status, found.and_then(|f| f.latest_charge))
}

/// A repeated press, reload or duplicate callback answers from its own attempt, asking Stripe
/// first while it is undecided, and never sends again (FEE-016).
async fn repeat_press(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    pick: Uuid,
    status: AttemptStatus,
    at: Timestamp,
) -> Result<ChargeOutcome, ChargeError> {
    let status = if status.undecided() {
        ask_stripe(pool, stripe, pick, at).await?.unwrap_or(status)
    } else {
        status
    };
    let mut conn = db(pool.acquire().await)?;
    let intent = intent_of(&mut conn, pick)
        .await?
        .ok_or(ChargeError::Database)?;
    drop(conn);
    report(pool, pick, status, &intent).await
}

/// The attempt status a confirm call's answer means, or `None` for a 4xx refusal other than 401,
/// 402, 403 and 429, which Stripe answered without charging (the caller reads the intent again,
/// so a confirm 404, which may be the business's missing card, is decided by that read): a 402 is
/// a decline; a request that never left, a 429, or a 401 or 403 (a bad, revoked or
/// under-permissioned key, D-4196) is unreachable; a timeout or a 5xx stays `Sent` until Stripe
/// is asked (FEE-018, FEE-020, FEE-037).
fn answer_status(answer: &Result<PaymentIntent, AdapterError>) -> Option<AttemptStatus> {
    match answer {
        Ok(intent) => Some(AttemptStatus::from_intent(&intent.status)),
        Err(AdapterError::Vendor { status: 402, .. }) => Some(AttemptStatus::Declined),
        Err(
            AdapterError::Vendor {
                status: 401 | 403 | 429,
                ..
            }
            | AdapterError::NotSent
            | AdapterError::BadConfig
            | AdapterError::InvalidId,
        ) => Some(AttemptStatus::Unreachable),
        Err(AdapterError::Vendor {
            status: 400..=499, ..
        }) => None,
        Err(
            AdapterError::OutcomeUnknown
            | AdapterError::Vendor { .. }
            | AdapterError::Decode
            | AdapterError::ObjectExists,
        ) => Some(AttemptStatus::Sent),
    }
}

/// The page's outcome for `status`, with the card-fix deadline when one runs (FEE-020).
async fn report(
    pool: &PgPool,
    pick: Uuid,
    status: AttemptStatus,
    intent: &str,
) -> Result<ChargeOutcome, ChargeError> {
    let mut conn = db(pool.acquire().await)?;
    let fix_by = db(sqlx::query_scalar!(
        "SELECT due_at FROM payments.pay_timer
         WHERE pick_id = $1 AND kind = 'card-fix' AND ended_at IS NULL",
        pick
    )
    .fetch_optional(&mut *conn)
    .await)?
    .flatten()
    .map(|due| due.to_jiff());
    Ok(status.outcome(fix_by, intent))
}

/// The status of this press's own attempt, if it made one (a repeated press, FEE-016).
async fn press_status(
    conn: &mut PgConnection,
    press: &Press<'_>,
) -> Result<Option<AttemptStatus>, ChargeError> {
    let code = db(sqlx::query_scalar!(
        "SELECT status FROM payments.charge_attempt WHERE pick_id = $1 AND press_id = $2",
        press.pick,
        press.press
    )
    .fetch_optional(conn)
    .await)?;
    Ok(code.as_deref().and_then(AttemptStatus::from_code))
}

/// A pick's latest attempt: its number, status and start.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Latest {
    /// The attempt number.
    pub(crate) try_no: i32,
    /// Its stored status.
    pub(crate) status: AttemptStatus,
    /// When its confirm call started.
    pub(crate) started: Timestamp,
}

/// The pick's latest attempt.
pub(crate) async fn latest(
    conn: &mut PgConnection,
    pick: Uuid,
) -> Result<Option<Latest>, ChargeError> {
    let row = db(sqlx::query!(
        "SELECT try_no, status, started_at FROM payments.charge_attempt WHERE pick_id = $1
         ORDER BY try_no DESC LIMIT 1",
        pick
    )
    .fetch_optional(conn)
    .await)?;
    Ok(row.and_then(|r| {
        AttemptStatus::from_code(&r.status).map(|status| Latest {
            try_no: r.try_no,
            status,
            started: r.started_at.to_jiff(),
        })
    }))
}

/// The checks before a new attempt, in order (FEE-017, OPS-024, FEE-038, FEE-037, FEE-041); `Some`
/// stops the press, and none of them calls Stripe but the FEE-037 question about an earlier try.
async fn before_attempt(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    press: &Press<'_>,
    at: Timestamp,
) -> Result<Option<ChargeOutcome>, ChargeError> {
    match press.now {
        PickNow::MovedOn => return Ok(Some(ChargeOutcome::MovedOn)),
        PickNow::Payable => {}
    }
    let mut conn = db(pool.acquire().await)?;
    if let Some(stop) = pick_record(&mut conn, press).await? {
        return Ok(Some(stop));
    }
    if charges_paused(&mut conn).await? {
        return Ok(Some(ChargeOutcome::Paused));
    }
    drop(conn);
    if let Some(stop) = settle_earlier(pool, stripe, press.pick, at).await? {
        return Ok(Some(stop));
    }
    let mut conn = db(pool.acquire().await)?;
    if over_limit(&mut conn, press, at, false).await? {
        let mut tx = db(sqlx::Connection::begin(&mut *conn).await)?;
        let stop = end_over_limit(&mut tx, press, at).await?;
        db(tx.commit().await)?;
        return Ok(Some(stop));
    }
    Ok(None)
}

/// Ends the pick of a press over the monthly fee limit at once, with its one ended event, also
/// when no PaymentIntent was made yet (FEE-041, D-1427). The press read the pick before it asked
/// Stripe and summed the month, so all is read again under the pick's row lock, as
/// [`begin_attempt`] does: a pick paid or ended since answers from [`pick_record`], one with a try
/// in flight waits, and neither is ended or refunded (FEE-017, FEE-037, D-7656).
async fn end_over_limit(
    tx: &mut PgConnection,
    press: &Press<'_>,
    at: Timestamp,
) -> Result<ChargeOutcome, ChargeError> {
    let made = db(sqlx::query_scalar!(
        "SELECT pick_id FROM payments.pick_intent WHERE pick_id = $1 FOR UPDATE",
        press.pick
    )
    .fetch_optional(&mut *tx)
    .await)?;
    if made.is_none() {
        let parties = (press.business.0, press.job);
        announce_end(tx, press.pick, parties, EndReason::FeeLimit, at).await?;
        return Ok(ChargeOutcome::OverLimit);
    }
    // A lock wait can outlive the statement snapshot, so these are fresh statements.
    if let Some(stop) = pick_record(tx, press).await? {
        return Ok(stop);
    }
    if !no_active_attempt(tx, press.pick).await? {
        return Ok(ChargeOutcome::Pending);
    }
    end_pick(tx, press.pick, EndReason::FeeLimit, at).await?;
    Ok(ChargeOutcome::OverLimit)
}

/// `payments`' own record of the pick (FEE-017): another business's pick, a paid one or an
/// ended one stops the press; no record yet (no intent made) stops nothing.
async fn pick_record(
    conn: &mut PgConnection,
    press: &Press<'_>,
) -> Result<Option<ChargeOutcome>, ChargeError> {
    let row = db(sqlx::query!(
        r#"SELECT business_id, ended_at IS NOT NULL AS "ended!", EXISTS (SELECT 1
             FROM payments.charge_attempt a
             WHERE a.pick_id = i.pick_id AND a.status = 'succeeded') AS "paid!"
           FROM payments.pick_intent i WHERE pick_id = $1"#,
        press.pick
    )
    .fetch_optional(&mut *conn)
    .await)?;
    let Some(row) = row else {
        return Ok(None);
    };
    if row.business_id != press.business.0 || (row.ended && !row.paid) {
        return Ok(Some(ChargeOutcome::MovedOn));
    }
    Ok(row.paid.then_some(ChargeOutcome::AlreadyPaid))
}

/// An undecided latest attempt is settled by asking Stripe first; it blocks a new try until
/// Stripe says it failed, and never while Stripe is unreachable (FEE-037, D-153).
async fn settle_earlier(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    pick: Uuid,
    at: Timestamp,
) -> Result<Option<ChargeOutcome>, ChargeError> {
    let mut conn = db(pool.acquire().await)?;
    let open = latest(&mut conn, pick).await?;
    drop(conn);
    if !open.is_some_and(|l| l.status.undecided()) {
        return Ok(None);
    }
    let asked = ask_stripe(pool, stripe, pick, at).await?;
    Ok(asked.map_or(Some(ChargeOutcome::Pending), AttemptStatus::blocks_new_try))
}

/// Sets, or with `None` removes, the business's monthly fee limit (FEE-041, D-204, D-1758) in
/// one statement, so a change cut off part way never leaves the business without its limit; the
/// portal and card-authorization field that calls it is T224's.
///
/// # Errors
/// [`ChargeError::BadField`] for a limit of 0; [`ChargeError::Database`].
pub async fn set_fee_limit(
    conn: &mut PgConnection,
    business: BusinessId,
    limit_cents: Option<u32>,
) -> Result<(), ChargeError> {
    let query = match limit_cents {
        Some(0) => return Err(ChargeError::BadField),
        Some(cents) => sqlx::query!(
            "INSERT INTO payments.fee_limit (business_id, limit_cents) VALUES ($1, $2)
             ON CONFLICT (business_id) DO UPDATE SET limit_cents = EXCLUDED.limit_cents",
            business.0,
            i64::from(cents)
        ),
        None => sqlx::query!(
            "DELETE FROM payments.fee_limit WHERE business_id = $1",
            business.0
        ),
    };
    db(query.execute(&mut *conn).await)?;
    Ok(())
}

/// The business's monthly fee limit, if it set one; `locked` takes the row's lock for the rest
/// of the caller's transaction (FEE-041, D-1758). No row, no limit and nothing to lock.
async fn limit_of(
    conn: &mut PgConnection,
    business: BusinessId,
    locked: bool,
) -> Result<Option<i64>, ChargeError> {
    let query = if locked {
        sqlx::query_scalar!(
            "SELECT limit_cents FROM payments.fee_limit WHERE business_id = $1 FOR UPDATE",
            business.0
        )
    } else {
        sqlx::query_scalar!(
            "SELECT limit_cents FROM payments.fee_limit WHERE business_id = $1",
            business.0
        )
    };
    db(query.fetch_optional(&mut *conn).await)
}

/// True when `press`'s fee would take the business's Arizona calendar month over its limit
/// (FEE-041, D-1427, D-1758, D-2083): the month of `at` counts each pick once for a success or an
/// undecided (`sent`, `processing`) attempt of the business's other picks, each in the month its
/// press started, so an undecided attempt reserves its fee until it is decided and a failed one
/// frees it; a bank-approval (`needs_action`) attempt that is its open pick's latest try also
/// reserves its fee while the card-fix window runs, since the bank's approval can still make it
/// a success; exactly at the limit is still charged. `locked` is [`begin_attempt`]'s authoritative
/// check under the limit row's lock; unlocked, it is the early check before any Stripe call.
async fn over_limit(
    conn: &mut PgConnection,
    press: &Press<'_>,
    at: Timestamp,
    locked: bool,
) -> Result<bool, ChargeError> {
    let Some(limit) = limit_of(conn, press.business, locked).await? else {
        return Ok(false);
    };
    let first = at
        .to_zoned(arizona())
        .first_of_month()
        .and_then(|day| day.start_of_day())
        .map_err(|_| ChargeError::BadField)?;
    let next = first
        .checked_add(jiff::Span::new().months(1))
        .map_err(|_| ChargeError::BadField)?;
    let counted = db(sqlx::query_scalar!(
        r#"SELECT coalesce(sum(i.amount_cents), 0)::bigint AS "sum!" FROM payments.pick_intent i
           WHERE i.business_id = $1 AND i.pick_id <> $4
           AND EXISTS (SELECT 1 FROM payments.charge_attempt a
             WHERE a.pick_id = i.pick_id AND a.started_at >= $2 AND a.started_at < $3
             AND (a.status IN ('succeeded', 'sent', 'processing')
                  OR (a.status = 'needs_action' AND i.ended_at IS NULL
                      AND NOT EXISTS (SELECT 1 FROM payments.charge_attempt b
                        WHERE b.pick_id = a.pick_id AND b.try_no > a.try_no)
                      AND EXISTS (SELECT 1 FROM payments.pay_timer t
                        WHERE t.pick_id = a.pick_id AND t.kind = 'card-fix'
                          AND t.ended_at IS NULL))))"#,
        press.business.0,
        first.timestamp().to_sqlx() as _,
        next.timestamp().to_sqlx() as _,
        press.pick,
    )
    .fetch_one(&mut *conn)
    .await)?;
    Ok(counted + i64::from(press.amount_cents) > limit)
}

/// What [`begin_attempt`] did: `Started(n)` inserted try `n`, undecided, its fee reserved under the
/// limit; `Held`: another press holds the pick, or it is paid or ended ([`pick_record`] says so);
/// `OverLimit`: over the month's limit, the pick ended; `CardChanged`: see [`stop_before`].
enum Begun {
    Started(i32),
    Held,
    OverLimit,
    CardChanged,
}

/// Starts the next attempt, try `n`, for this press, with its 30-minute check (FEE-019), in one
/// transaction that commits before Stripe is called (FEE-016, FEE-017, FEE-037, FEE-041,
/// D-1758): under the pick's row lock, only while no earlier attempt is undecided or paid and the
/// pick has not ended (else [`Begun::Held`]); then under the business's `payments.fee_limit` row
/// lock (always taken after the pick's, so two presses never deadlock), only while the fee fits
/// the month, so two presses on two picks never both pass the limit (else the pick ends,
/// [`Begun::OverLimit`]). The inserted `sent` attempt is the reservation.
async fn begin_attempt(
    conn: &mut PgConnection,
    press: &Press<'_>,
    at: Timestamp,
) -> Result<Begun, ChargeError> {
    let mut tx = db(sqlx::Connection::begin(&mut *conn).await)?;
    let open = db(sqlx::query_scalar!(
        r#"SELECT ended_at IS NULL AS "open!" FROM payments.pick_intent
           WHERE pick_id = $1 FOR UPDATE"#,
        press.pick
    )
    .fetch_one(&mut *tx)
    .await)?;
    // A lock wait can outlive the statement snapshot. Read attempts only after acquiring it.
    let free = open && no_active_attempt(&mut tx, press.pick).await?;
    let begun = if let Some(stop) = stop_before(&mut tx, press, free).await? {
        stop
    } else if over_limit(&mut tx, press, at, true).await? {
        // Open under the row lock taken above, so this is its one end.
        end_pick(&mut tx, press.pick, EndReason::FeeLimit, at).await?;
        Begun::OverLimit
    } else {
        insert_attempt(&mut tx, press, at)
            .await?
            .map_or(Begun::Held, Begun::Started)
    };
    db(tx.commit().await)?;
    Ok(begun)
}

/// Inserts try `n` as `sent`, with its audit row and its 30-minute check, on the caller's
/// transaction (FEE-016, FEE-019); `None` when this press already made it.
async fn insert_attempt(
    tx: &mut PgConnection,
    press: &Press<'_>,
    at: Timestamp,
) -> Result<Option<i32>, ChargeError> {
    let try_no = db(sqlx::query_scalar!(
        r#"INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at)
           SELECT $1, coalesce(max(a.try_no), 0) + 1, $2, 'sent', $3
           FROM payments.charge_attempt a WHERE a.pick_id = $1
           ON CONFLICT DO NOTHING RETURNING try_no"#,
        press.pick,
        press.press,
        at.to_sqlx() as _,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    let Some(try_no) = try_no else {
        return Ok(None);
    };
    let actor = Actor::Business(press.business.0);
    let entry = AuditEntry::status_change(actor, (ATTEMPT_SUBJECT, press.pick), "new", "sent");
    audit(tx, &entry).await.map_err(|_| ChargeError::Database)?;
    let check_at = at.saturating_add(CHECK_AFTER).unwrap_or(at);
    queue_check(tx, press.pick, try_no, 0, check_at).await?;
    Ok(Some(try_no))
}

/// Asks Stripe for the pick's PaymentIntent and records what it says on the latest attempt
/// (FEE-019, FEE-037); `None` when Stripe could not be reached. Asking never charges.
///
/// # Errors
/// [`ChargeError::Database`].
pub(crate) async fn ask_stripe(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    pick: Uuid,
    at: Timestamp,
) -> Result<Option<AttemptStatus>, ChargeError> {
    let mut conn = db(pool.acquire().await)?;
    let (Some(intent), Some(last)) = (
        intent_of(&mut conn, pick).await?,
        latest(&mut conn, pick).await?,
    ) else {
        return Ok(None);
    };
    drop(conn);
    // Recheck a superseded attempt outside both locks before acting on the timer.
    let mut observed = last;
    for _ in 0..2 {
        let reached = read_attempt(pool, stripe, pick, &intent, observed, at).await?;
        let mut conn = db(pool.acquire().await)?;
        let current = latest(&mut conn, pick)
            .await?
            .ok_or(ChargeError::Database)?;
        if current.status.paid() || current.try_no == observed.try_no {
            return Ok((reached || current.status.paid()).then_some(current.status));
        }
        observed = current;
    }
    Ok(Some(AttemptStatus::Sent))
}

/// The ledger key of pick `pick`'s `charge` entry, one per pick, never per (job, business), so a
/// second paid pick of the same business on the same job after a refund keeps its own entry; the
/// success path and the reconcile both use it, so they converge (FEE-028, FEE-030, D-2623).
pub(crate) fn charge_key(pick: Uuid) -> String {
    format!("charge.{pick}")
}

/// True for a Stripe charge ID, `ch_` and 1 to 200 letters or digits (FEE-042, D-3134).
pub(crate) fn is_charge_id(id: &str) -> bool {
    id.strip_prefix("ch_").is_some_and(|rest| {
        (1..=200).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// Books pick `pick`'s success with Stripe charge `charge` on attempt `try_no`, on the caller's
/// transaction (FEE-013, FEE-028, FEE-030, FEE-031, FEE-042, D-2623, D-3658): the evidence record
/// with the charge ID; then, only when that record is new, one `charge` ledger entry under
/// [`charge_key`] at the checked intent amount (`pick_intent.amount_cents`, the money Stripe took),
/// one High [`CHARGE_FEE_MISMATCH_ALERT`] naming the pick when a stored `pick_fee` differs from it
/// (a success with no stored fee writes no alert), and the receipt task. A replay writes nothing.
///
/// # Errors
/// [`ChargeError::Database`], also when the ledger refuses the entry.
pub(crate) async fn book_success(
    tx: &mut PgConnection,
    (pick, try_no): (Uuid, i32),
    charge: &str,
    at: Timestamp,
) -> Result<(), ChargeError> {
    if !write_evidence(tx, (pick, try_no), charge, at).await? {
        return Ok(());
    }
    let row = db(sqlx::query!(
        r#"SELECT i.business_id, i.job_id, i.amount_cents, f.amount_cents AS "fee?"
             FROM payments.pick_intent i LEFT JOIN payments.pick_fee f ON f.pick_id = i.pick_id
            WHERE i.pick_id = $1"#,
        pick
    )
    .fetch_one(&mut *tx)
    .await)?;
    let key = charge_key(pick);
    let entry = LedgerEntry::new(NewEntry {
        kind: EntryKind::Charge,
        business: Some(row.business_id),
        job: Some(row.job_id),
        amount_cents: row.amount_cents,
        stripe_id: Some(charge),
        idempotency_key: &key,
    })
    .map_err(|_| ChargeError::Database)?;
    ledger_append(tx, &entry)
        .await
        .map_err(|_| ChargeError::Database)?;
    if row.fee.is_some_and(|fee| fee != row.amount_cents) {
        let alert = NewAlert {
            kind: CHARGE_FEE_MISMATCH_ALERT,
            severity: Severity::High,
            subject: Some((INTENT_SUBJECT, pick)),
        };
        raise_alert(tx, &alert)
            .await
            .map_err(|_| ChargeError::Database)?;
    }
    queue_receipt(tx, pick, at)
        .await
        .map_err(|_| ChargeError::Database)?;
    Ok(())
}

/// Writes the pick's one FEE-042 evidence record for its succeeded attempt `try_no`, on the
/// caller's transaction, so it commits with the success (FEE-042, FEE-015, D-365, D-1474,
/// D-1478): IDs and timestamps only (the press, the attempt's key label `pick-<id>-try<n>`, the
/// Stripe customer, PaymentIntent and charge (`charge`, D-2623), the version of the business's latest FEE-015 acceptance at
/// or before the press, or none when none is recorded, the press and success times), never card
/// data (FEE-014) or a homeowner field (PRIV-027). A second success for the same pick writes
/// nothing; the table is append-only for the app role. Answers whether the record is new.
///
/// # Errors
/// [`ChargeError::Database`], also when the pick, the attempt or the customer is missing and no
/// record exists, so a success never goes unrecorded silently.
async fn write_evidence(
    tx: &mut PgConnection,
    (pick, try_no): (Uuid, i32),
    charge: &str,
    at: Timestamp,
) -> Result<bool, ChargeError> {
    let written = db(sqlx::query!(
        "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, try_no,
           idempotency_label, stripe_customer_id, stripe_intent_id, authorization_version,
           amount_cents, pressed_at, charged_at, stripe_charge_id)
         SELECT i.pick_id, i.business_id, i.job_id, a.press_id, a.try_no, $3, c.stripe_customer_id,
           i.stripe_intent_id,
           (SELECT z.version FROM payments.card_authorization z
             WHERE z.business_id = i.business_id AND z.accepted_at <= a.started_at
             ORDER BY z.accepted_at DESC, z.version DESC LIMIT 1),
           i.amount_cents, a.started_at, $4, $5
         FROM payments.pick_intent i
         JOIN payments.charge_attempt a ON a.pick_id = i.pick_id AND a.try_no = $2
         JOIN payments.customer c ON c.business_id = i.business_id
         WHERE i.pick_id = $1
         ON CONFLICT (pick_id) DO NOTHING",
        pick,
        try_no,
        attempt_label(pick, try_no),
        at.to_sqlx() as _,
        charge,
    )
    .execute(&mut *tx)
    .await)?;
    if written.rows_affected() == 1 {
        return Ok(true);
    }
    let kept = db(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM payments.charge_evidence WHERE pick_id = $1) AS "kept!""#,
        pick
    )
    .fetch_one(&mut *tx)
    .await)?;
    if kept {
        Ok(false)
    } else {
        Err(ChargeError::Database)
    }
}

/// Why [`begin_attempt`] stops before the fee limit: [`Begun::Held`] when the pick is not `free`;
/// for the off-session attempt (press ID = pick ID), [`Begun::CardChanged`] when its card is no
/// longer the business's saved card, read again here in the attempt's transaction, after Stripe's
/// intent was opened, so a change in that time charges nothing (PICK-056, Hermes L-0678).
async fn stop_before(
    tx: &mut PgConnection,
    press: &Press<'_>,
    free: bool,
) -> Result<Option<Begun>, ChargeError> {
    if !free {
        return Ok(Some(Begun::Held));
    }
    if press.press != press.pick {
        return Ok(None);
    }
    let saved = crate::off_session::saved_card_of(tx, press.business).await?;
    let changed = saved.as_deref() != Some(press.payment_method);
    Ok(changed.then_some(Begun::CardChanged))
}

impl Begun {
    /// The press's answer when no attempt was started: a changed off-session card is
    /// [`ChargeOutcome::MovedOn`], nothing charged, which the off-session caller reads again.
    fn outcome(self) -> ChargeOutcome {
        match self {
            Self::OverLimit => ChargeOutcome::OverLimit,
            Self::CardChanged => ChargeOutcome::MovedOn,
            Self::Started(_) | Self::Held => ChargeOutcome::Pending,
        }
    }
}

/// Read after the intent lock (D-6040). A success holds that lock through commit.
async fn no_active_attempt(tx: &mut PgConnection, pick: Uuid) -> Result<bool, ChargeError> {
    db(sqlx::query_scalar!(
        r#"SELECT NOT EXISTS (SELECT 1 FROM payments.charge_attempt WHERE pick_id = $1
           AND status IN ('sent', 'processing', 'succeeded')) AS "free!""#,
        pick
    )
    .fetch_one(tx)
    .await)
}

/// Ask about the shared intent. Only record a change if the attempt still owns it (L-1089).
async fn read_attempt(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    pick: Uuid,
    intent: &str,
    last: Latest,
    at: Timestamp,
) -> Result<bool, ChargeError> {
    let Ok(found) = stripe.fetch_payment_intent(intent).await else {
        return Ok(false);
    };
    let in_flight = at
        < last
            .started
            .saturating_add(IN_FLIGHT)
            .unwrap_or(last.started);
    let asked = AttemptStatus::asked(last.status, &found.status, in_flight);
    let status = answered(asked, found.latest_charge.as_deref());
    if status.settles(last.status) {
        let answer = (status, found.latest_charge.as_deref());
        record(pool, pick, last.try_no, answer, at).await?;
    }
    Ok(true)
}
