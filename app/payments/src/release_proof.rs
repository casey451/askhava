//! The release minter: the only code that turns a payment into a [`ReleaseProof`] (PICK-022,
//! SEC-030, SEC-039, SEC-049, D-488, D-1475).
//!
//! `server` takes `privacy`'s once-per-process mint in `register_handlers()` and hands it to
//! [`Minter::new`]; nothing else in the app holds one. [`Minter::mint`] turns only a
//! [`Releasable`] into a proof, and [`paid_release`] makes one only from a [`VerifiedStripeEvent`], which only a webhook `adapters` signature-checked can become,
//! of type `payment_intent.succeeded`, whose livemode matches the configured mode, whose account
//! (when the event names one) is the configured one, for the pick's own PaymentIntent; the
//! intent is then re-fetched from Stripe and must say succeeded, in the same mode, for exactly
//! the fee the server fixed, with metadata naming this pick (SEC-049), and name its `ch_`
//! `latest_charge` (else `ReleaseError::Stripe`, so Stripe resends, D-2623). The success is stored
//! on the latest attempt (with its FEE-042 evidence record, `charge` ledger entry and receipt,
//! T359) before the proof is made, and a pick that
//! has ended, before or while the intent was fetched, is never cleared (D-1478): its verified
//! success and evidence are still stored, and its one late-success refund is queued in that
//! transaction, so it answers `PickEnded` with the money on its way back (FEE-021, D-2290); nor is
//! a pick refunded or disputed after its success was stored, which ends nothing in
//! `payments.pick_intent` (FEE-026, L-0752). A
//! redirect to a success page carries no verified event, so it can never make one (SEC-030).
//! [`no_fee_release`] makes one from a recorded $0 decision only: a free first win, a
//! repeat customer or a fee-free job type in the ledger (FEE-010, FEE-013, FEE-045), for the
//! pick's own business and job as its `payments.pick_fee` row stores them (D-2302), never for a
//! pick with a PaymentIntent (D-1478). [`held_release`] re-clears a pick held while safe mode
//! was on by the same re-fetch, or the same $0 ledger check, and never clears a pick ended,
//! refunded or disputed while held (OPS-024, FEE-026, D-4419). Releasing
//! once however often a proof arrives is the release's own record (PICK-022).

use askhava_adapters::api::{PaymentIntent, PaymentsAdapter, VerifiedWebhook, WebhookVendor};
use askhava_privacy::api::{ReleaseBasis, ReleaseMint, ReleaseProof};
use jiff::Timestamp;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::charge::{is_charge_id, latest};
use crate::handlers::record;
use crate::late::late_success;
use crate::models::PickNow;
use crate::pick_fee::pick_fee;
use crate::status::AttemptStatus;

/// The one Stripe event type a paid release is built from (PICK-022).
pub const SUCCEEDED_EVENT: &str = "payment_intent.succeeded";

/// Why no proof was made. No variant carries a Stripe or database message (R5).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReleaseError {
    /// The webhook was not Stripe's, or its body is not a Stripe event.
    #[error("not a Stripe event")]
    NotStripeEvent,
    /// The event is not `payment_intent.succeeded`.
    #[error("the event is not a payment success")]
    NotSuccess,
    /// The event or the fetched intent is from the other mode, or does not say (SEC-039).
    #[error("the event is from the wrong mode")]
    WrongMode,
    /// The event names another Stripe account (SEC-039).
    #[error("the event is from another account")]
    WrongAccount,
    /// The event is for another PaymentIntent, or the pick has none.
    #[error("the event is not for this pick's PaymentIntent")]
    WrongIntent,
    /// The re-fetched intent has not succeeded (SEC-049).
    #[error("the payment has not succeeded")]
    NotPaid,
    /// The amount or currency is not the server's fee (SEC-039).
    #[error("the amount is not the server fee")]
    WrongAmount,
    /// The intent's metadata names another pick (SEC-039).
    #[error("the payment is for another pick")]
    WrongPick,
    /// Stripe could not be asked; the event is tried again later (SEC-049).
    #[error("Stripe could not be reached")]
    Stripe,
    /// No $0 decision is recorded for this business and job, or the pick has a fee to pay
    /// (FEE-036).
    #[error("no fee-free decision is recorded")]
    NoFeeDecision,
    /// The pick has ended (the 4-hour release, the card-fix window, the monthly fee limit or a
    /// refund), so a later success clears nothing (FEE-018, FEE-020, FEE-041, D-1478).
    #[error("the pick has ended")]
    PickEnded,
    /// The database refused or dropped the statement.
    #[error("the payments database statement failed")]
    Database,
}

/// A Stripe event from a webhook whose signature `adapters` checked: only
/// [`VerifiedStripeEvent::from_webhook`] makes one, from a [`VerifiedWebhook`], which only
/// `adapters::verify_webhook` makes (SEC-016, SEC-030, SEC-039).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedStripeEvent {
    kind: String,
    livemode: bool,
    account: Option<String>,
    intent: String,
}

#[derive(serde::Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    livemode: bool,
    #[serde(default)]
    account: Option<String>,
    data: EventData,
}

#[derive(serde::Deserialize)]
struct EventData {
    object: EventObject,
}

#[derive(serde::Deserialize)]
struct EventObject {
    id: String,
}

impl VerifiedStripeEvent {
    /// Reads the event in a checked Stripe webhook (SEC-039).
    ///
    /// # Errors
    /// [`ReleaseError::NotStripeEvent`] for another vendor's webhook or a body without the event
    /// type, livemode and object ID.
    pub fn from_webhook(hook: &VerifiedWebhook) -> Result<Self, ReleaseError> {
        if hook.vendor() != WebhookVendor::Stripe {
            return Err(ReleaseError::NotStripeEvent);
        }
        let event: Event =
            serde_json::from_slice(hook.body()).map_err(|_| ReleaseError::NotStripeEvent)?;
        Ok(Self {
            kind: event.kind,
            livemode: event.livemode,
            account: event.account,
            intent: event.data.object.id,
        })
    }

    /// The event type, such as `payment_intent.succeeded`.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }
}

/// The Stripe mode and account this process is configured for (`APP_ENV` live or not, and the
/// pinned `acct_…`, SEC-036, SEC-039).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripeAccount {
    /// True only in the live environment.
    pub live: bool,
    /// The configured `acct_…`.
    pub account: String,
}

/// A pick cleared for release, and why, with private fields and no `Clone` (PICK-022, SEC-030,
/// D-3358): release only through [`paid_release`], [`no_fee_release`], [`held_release`] or
/// `reclear_release` and then [`Minter::mint`]; `Releasable`'s one crate-private constructor is
/// [`Releasable::from_stored_success`], which reads only the named pick's own stored, unended,
/// unrefunded, undisputed success; `reclear_release` is called only by `server`'s
/// `intake.address_in` handler after `picks::api::awaiting_address` found the wait row; never a
/// public constructor, `Default` or `Clone`.
#[derive(Debug, PartialEq, Eq)]
pub struct Releasable {
    pick: Uuid,
    basis: ReleaseBasis,
}

impl Releasable {
    /// The pick cleared.
    #[must_use]
    pub fn pick(&self) -> Uuid {
        self.pick
    }

    /// Why: a paid charge or no fee due.
    #[must_use]
    pub fn basis(&self) -> ReleaseBasis {
        self.basis
    }
}

/// Holds `privacy`'s release mint; the only maker of [`ReleaseProof`]s (SEC-030, D-488).
#[derive(Debug)]
pub struct Minter {
    mint: ReleaseMint,
}

impl Minter {
    /// Wraps the mint `server` took once in `register_handlers()` (D-488).
    #[must_use]
    pub fn new(mint: ReleaseMint) -> Self {
        Self { mint }
    }

    /// The proof for a cleared pick and its homeowner's contact `contact`, which `picks` names
    /// (SEC-030, D-753); consuming `cleared` so one clearing makes one proof.
    #[must_use]
    pub fn mint(&self, cleared: Releasable, contact: Uuid) -> ReleaseProof {
        self.mint.mint(cleared.pick, contact, cleared.basis)
    }
}

/// Clears pick `pick` for a paid release from a verified success event, after re-fetching the
/// intent and storing the success (PICK-022, SEC-030, SEC-039, SEC-049); see the module docs. No
/// connection is held across the fetch. A pick that has ended gets its success stored and its
/// late-success refund queued, then `PickEnded` (FEE-021, D-2290); a pick refunded or disputed
/// after its success was stored (a resend after the release sink failed) gets `PickEnded` and
/// no refund (FEE-026, L-0752), through the same last gate as `held_release`.
///
/// # Errors
/// The [`ReleaseError`] of the first check that fails; nothing is cleared.
pub async fn paid_release(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    account: &StripeAccount,
    event: &VerifiedStripeEvent,
    pick: Uuid,
    at: Timestamp,
) -> Result<Releasable, ReleaseError> {
    check_event(event, account)?;
    let ((stored, cents, _), attempt) = pick_attempt(pool, pick).await?;
    if stored != event.intent {
        return Err(ReleaseError::WrongIntent);
    }
    let fetched = stripe
        .fetch_payment_intent(&stored)
        .await
        .map_err(|_| ReleaseError::Stripe)?;
    let charge = check_intent(&fetched, account, cents, pick)?;
    store_success(pool, (pick, charge), attempt, at).await?;
    cleared_paid(pool, pick, at).await
}

/// Re-clears pick `pick`, held while safe mode was on, for T408's `run_held_release` only: a
/// paused release goes ahead only after the FEE-017 check (OPS-024, PICK-022, SEC-030, D-4419).
/// A stored attempt status cannot tell a verified success from a press's, so a paid pick's intent
/// is re-fetched from Stripe and must pass `check_intent`, with no connection held across the
/// fetch; a pick with no PaymentIntent clears only through `no_fee_release`'s ledger check for its
/// own `payments.pick_fee` pair. A pick ended in `payments` has its success stored and its one
/// late-success refund queued (FEE-021, D-2290); a pick refunded or disputed while held clears
/// nothing and queues no refund (FEE-026). Never mints a proof nor calls `from_stored_success`.
/// A pick whose intent has ended is first tried through `held_no_fee`, so a $0 Confirm after an
/// intent was opened is released and not dropped as unpaid; when that finds no $0 decision (or a
/// live or succeeded attempt) the paid path runs as before (FEE-016, D-4763).
///
/// # Errors
/// The [`ReleaseError`] of the first check that fails; [`ReleaseError::PickEnded`] for an ended,
/// refunded or disputed pick; nothing is cleared.
pub async fn held_release(
    pool: &PgPool,
    stripe: &impl PaymentsAdapter,
    account: &StripeAccount,
    pick: Uuid,
    at: Timestamp,
) -> Result<Releasable, ReleaseError> {
    let ((stored, cents, ended), attempt) = match pick_attempt(pool, pick).await {
        Err(ReleaseError::WrongIntent) => return held_no_fee(pool, pick).await,
        found => found?,
    };
    if ended {
        match held_no_fee(pool, pick).await {
            Err(ReleaseError::NoFeeDecision) => {}
            waived => return waived,
        }
    }
    let fetched = stripe
        .fetch_payment_intent(&stored)
        .await
        .map_err(|_| ReleaseError::Stripe)?;
    let charge = check_intent(&fetched, account, cents, pick)?;
    store_success(pool, (pick, charge), attempt, at).await?;
    cleared_paid(pool, pick, at).await
}

/// Clears pick `pick` with no fee due, only when the ledger holds the $0 decision for the pick's
/// own business and job: a free first win, a repeat customer or a fee-free job type (FEE-010,
/// FEE-012, FEE-013, FEE-036, FEE-045, PICK-022). The pick's own pair is its `payments.pick_fee`
/// row, fixed at the pick (D-1871): a pick with no row, or a caller pair other than the row's, is
/// refused before the ledger is read, so a waiver for one job of a business never clears a pick
/// of another job (D-2302, D-2713). A pick with a PaymentIntent not yet ended has a fee to pay
/// and is never cleared here (D-1478); one whose intents have all ended with no live or succeeded
/// attempt (`sent`, `processing`, `succeeded`, `needs_action` or `unreachable`, the set
/// `end_intent_unless_charging` reads) is cleared, because the press that decided $0 ended the
/// intent the page read had opened, so no pick is both charged and free (FEE-016, D-4763, D-5158).
///
/// # Errors
/// [`ReleaseError::NoFeeDecision`]; [`ReleaseError::Database`].
pub async fn no_fee_release(
    conn: &mut PgConnection,
    pick: Uuid,
    (business, job): (Uuid, Uuid),
) -> Result<Releasable, ReleaseError> {
    let stored = pick_fee(conn, pick)
        .await
        .map_err(|_| ReleaseError::Database)?
        .ok_or(ReleaseError::NoFeeDecision)?;
    if (stored.business.0, stored.job) != (business, job) {
        return Err(ReleaseError::NoFeeDecision);
    }
    let decided = sqlx::query_scalar!(
        r#"SELECT NOT EXISTS (SELECT 1 FROM payments.pick_intent i WHERE i.pick_id = $3
             AND (i.ended_at IS NULL OR EXISTS (SELECT 1 FROM payments.charge_attempt a
               WHERE a.pick_id = i.pick_id AND a.status IN
                 ('sent', 'processing', 'succeeded', 'needs_action', 'unreachable'))))
             AND EXISTS (SELECT 1 FROM payments.ledger_entry WHERE business_id = $1
             AND job_id = $2 AND amount_cents = 0
             AND kind IN ('free-first-win', 'repeat-customer', 'fee-free-job-type')) AS "found!""#,
        stored.business.0,
        stored.job,
        pick
    )
    .fetch_one(conn)
    .await
    .map_err(|_| ReleaseError::Database)?;
    if !decided {
        return Err(ReleaseError::NoFeeDecision);
    }
    let basis = ReleaseBasis::NoFeeDue;
    Ok(Releasable { pick, basis })
}

impl Releasable {
    /// Re-clears pick `pick` from its own stored, unended, unrefunded, undisputed success, for
    /// `reclear_release` only (INT-029, PICK-022, SEC-030, FEE-021, FEE-026, FEE-027, FEE-042,
    /// D-3358): one statement takes `FOR SHARE OF` the pick's `payments.pick_intent` row (so
    /// `request_refund`'s `FOR UPDATE` waits for the caller's transaction) and reads that pick's
    /// own rows: the intent with `ended_at` null, no `payments.refund` row of any status and no
    /// `payments.dispute` row, a latest `payments.charge_attempt` that `succeeded`, and its
    /// `payments.charge_evidence` row naming the intent's own `pi_…` and amount. It takes nothing
    /// but the pick, so no redirect, message, event or caller value can clear a pick. A pick
    /// whose intent has ended with no refund and no dispute answers `no_fee_release`'s result for
    /// its own `payments.pick_fee` pair when that clears (a $0 Confirm after an intent was opened,
    /// FEE-010, FEE-013, D-4763), else `PickEnded`.
    ///
    /// # Errors
    /// The first failing check in this order: no intent row [`ReleaseError::WrongIntent`]; ended
    /// (with no $0 decision that clears), refunded or disputed [`ReleaseError::PickEnded`]; no
    /// attempt, a latest attempt not succeeded or no matching evidence row
    /// [`ReleaseError::NotPaid`]; a failed statement [`ReleaseError::Database`].
    pub(crate) async fn from_stored_success(
        conn: &mut PgConnection,
        pick: Uuid,
    ) -> Result<Releasable, ReleaseError> {
        let row = sqlx::query!(
            r#"SELECT (i.ended_at IS NOT NULL
                 OR EXISTS (SELECT 1 FROM payments.refund r WHERE r.pick_id = i.pick_id)
                 OR EXISTS (SELECT 1 FROM payments.dispute d WHERE d.pick_id = i.pick_id))
                 AS "ended!",
               (i.ended_at IS NOT NULL
                 AND NOT EXISTS (SELECT 1 FROM payments.refund r WHERE r.pick_id = i.pick_id)
                 AND NOT EXISTS (SELECT 1 FROM payments.dispute d WHERE d.pick_id = i.pick_id))
                 AS "waivable!",
               COALESCE((SELECT a.status = 'succeeded' FROM payments.charge_attempt a
                 WHERE a.pick_id = i.pick_id ORDER BY a.try_no DESC LIMIT 1), false)
               AND EXISTS (SELECT 1 FROM payments.charge_evidence e WHERE e.pick_id = i.pick_id
                 AND e.stripe_intent_id = i.stripe_intent_id
                 AND e.amount_cents = i.amount_cents) AS "paid!"
               FROM payments.pick_intent i WHERE i.pick_id = $1 FOR SHARE OF i"#,
            pick
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|_| ReleaseError::Database)?
        .ok_or(ReleaseError::WrongIntent)?;
        if row.waivable {
            return match own_no_fee(conn, pick).await {
                Err(ReleaseError::NoFeeDecision) => Err(ReleaseError::PickEnded),
                waived => waived,
            };
        }
        if row.ended {
            return Err(ReleaseError::PickEnded);
        }
        if !row.paid {
            return Err(ReleaseError::NotPaid);
        }
        let basis = ReleaseBasis::PaidCharge;
        Ok(Releasable { pick, basis })
    }
}

/// The event's own checks: type, mode and account (SEC-039). Stripe names `account` only on
/// events of another account; an event without one came over this account's signed endpoint and
/// is re-fetched with this account's key (D-1475).
fn check_event(event: &VerifiedStripeEvent, account: &StripeAccount) -> Result<(), ReleaseError> {
    if event.kind != SUCCEEDED_EVENT {
        return Err(ReleaseError::NotSuccess);
    }
    if event.livemode != account.live {
        return Err(ReleaseError::WrongMode);
    }
    if event
        .account
        .as_ref()
        .is_some_and(|a| *a != account.account)
    {
        return Err(ReleaseError::WrongAccount);
    }
    Ok(())
}

/// The re-fetched intent's checks: succeeded, mode (a missing livemode never matches), the
/// server's fee in dollars, and this pick (SEC-039, SEC-049); answers its `ch_` `latest_charge`.
/// A succeeded intent with no `ch_` ID is refused as an unreadable field is,
/// [`ReleaseError::Stripe`], so Stripe sends the event again (FEE-042, D-2623, D-3134).
fn check_intent<'a>(
    found: &'a PaymentIntent,
    account: &StripeAccount,
    cents: i64,
    pick: Uuid,
) -> Result<&'a str, ReleaseError> {
    if !AttemptStatus::from_intent(&found.status).paid() {
        return Err(ReleaseError::NotPaid);
    }
    let charge = found
        .latest_charge
        .as_deref()
        .filter(|id| is_charge_id(id))
        .ok_or(ReleaseError::Stripe)?;
    if found.livemode != Some(account.live) {
        return Err(ReleaseError::WrongMode);
    }
    if found.amount != cents || found.currency != "usd" {
        return Err(ReleaseError::WrongAmount);
    }
    if found.metadata.pick_id != pick.to_string() {
        return Err(ReleaseError::WrongPick);
    }
    Ok(charge)
}

/// The pick's stored PaymentIntent, the fee it was made for and whether the pick has ended
/// (FEE-018, FEE-020, FEE-041, D-1478).
async fn pick_intent(pool: &PgPool, pick: Uuid) -> Result<(String, i64, bool), ReleaseError> {
    let row = sqlx::query!(
        "SELECT stripe_intent_id, amount_cents, ended_at IS NOT NULL AS \"ended!\"
         FROM payments.pick_intent WHERE pick_id = $1",
        pick
    )
    .fetch_optional(pool)
    .await
    .map_err(|_| ReleaseError::Database)?
    .ok_or(ReleaseError::WrongIntent)?;
    Ok((row.stripe_intent_id, row.amount_cents, row.ended))
}

/// Whether `event` names pick `pick`'s own stored PaymentIntent, for the webhook route's High
/// alert on a refused success (SEC-049, D-5171): a success naming another intent, or a pick with
/// no intent row, is `false`.
///
/// # Errors
/// [`ReleaseError::Database`].
pub(crate) async fn names_own_intent(
    pool: &PgPool,
    event: &VerifiedStripeEvent,
    pick: Uuid,
) -> Result<bool, ReleaseError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM payments.pick_intent WHERE pick_id = $1
             AND stripe_intent_id = $2) AS "own!""#,
        pick,
        event.intent
    )
    .fetch_one(pool)
    .await
    .map_err(|_| ReleaseError::Database)
}

/// A held pick with no PaymentIntent, or an ended one: [`own_no_fee`] on a pool connection
/// (FEE-036, OPS-024, D-4419).
async fn held_no_fee(pool: &PgPool, pick: Uuid) -> Result<Releasable, ReleaseError> {
    let mut conn = pool.acquire().await.map_err(|_| ReleaseError::Database)?;
    own_no_fee(&mut conn, pick).await
}

/// `no_fee_release` for the pick's own `payments.pick_fee` pair; no fee row is
/// [`ReleaseError::NoFeeDecision`] (FEE-036, PICK-022, D-2713).
async fn own_no_fee(conn: &mut PgConnection, pick: Uuid) -> Result<Releasable, ReleaseError> {
    let stored = pick_fee(conn, pick)
        .await
        .map_err(|_| ReleaseError::Database)?
        .ok_or(ReleaseError::NoFeeDecision)?;
    no_fee_release(conn, pick, (stored.business.0, stored.job)).await
}

/// The last gate of every paid clearing by a re-fetched success, `paid_release` and
/// `held_release` alike, run after the success is stored (FEE-021, FEE-026, PICK-022, D-4419,
/// L-0752): a pick ended in `payments` queues its one late-success refund and clears nothing
/// (D-2290); a pick refunded or disputed since, which sets no `ended_at` while Stripe still says
/// succeeded, clears nothing and queues no refund, the money being back or held by the bank. Only
/// then is the [`Releasable`] made. `Releasable::from_stored_success` reads the same three in one
/// statement.
async fn cleared_paid(
    pool: &PgPool,
    pick: Uuid,
    at: Timestamp,
) -> Result<Releasable, ReleaseError> {
    if pick_intent(pool, pick).await?.2 {
        ended_late(pool, pick, at).await?;
        return Err(ReleaseError::PickEnded);
    }
    if refunded_or_disputed(pool, pick).await? {
        return Err(ReleaseError::PickEnded);
    }
    let basis = ReleaseBasis::PaidCharge;
    Ok(Releasable { pick, basis })
}

/// Whether the pick has a `payments.refund` or `payments.dispute` row, read under `FOR SHARE OF`
/// its `payments.pick_intent` row in a transaction that writes nothing, so no `FOR SHARE` lock is
/// ever upgraded (FEE-026, D-4419): neither sets `ended_at`, and Stripe still says succeeded.
async fn refunded_or_disputed(pool: &PgPool, pick: Uuid) -> Result<bool, ReleaseError> {
    let mut tx = pool.begin().await.map_err(|_| ReleaseError::Database)?;
    let found = sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM payments.refund r WHERE r.pick_id = i.pick_id)
             OR EXISTS (SELECT 1 FROM payments.dispute d WHERE d.pick_id = i.pick_id)) AS "found!"
           FROM payments.pick_intent i WHERE i.pick_id = $1 FOR SHARE OF i"#,
        pick
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ReleaseError::Database)?
    .ok_or(ReleaseError::WrongIntent)?;
    tx.commit().await.map_err(|_| ReleaseError::Database)?;
    Ok(found)
}

/// A verified success stored on a pick that has ended clears nothing; its one late-success refund
/// and alert are queued (FEE-021, FEE-026, D-2290). `record` already did so in the transaction
/// that stored the success when the pick had ended by then; this repeat, which writes nothing
/// then, covers a pick that ended after that transaction read it.
async fn ended_late(pool: &PgPool, pick: Uuid, at: Timestamp) -> Result<(), ReleaseError> {
    let mut tx = pool.begin().await.map_err(|_| ReleaseError::Database)?;
    late_success(&mut tx, pick, PickNow::Payable, at)
        .await
        .map_err(|_| ReleaseError::Database)?;
    tx.commit().await.map_err(|_| ReleaseError::Database)
}

/// Snapshot the attempt before fetching the shared intent. No checkout crosses the call.
async fn pick_attempt(
    pool: &PgPool,
    pick: Uuid,
) -> Result<((String, i64, bool), Option<i32>), ReleaseError> {
    let intent = pick_intent(pool, pick).await?;
    let mut conn = pool.acquire().await.map_err(|_| ReleaseError::Database)?;
    let last = latest(&mut conn, pick)
        .await
        .map_err(|_| ReleaseError::Database)?;
    Ok((intent, last.map(|row| row.try_no)))
}

/// FEE-037, FEE-042, L-1089: a superseded observation cannot clear a pick. Return
/// the retryable error so both the webhook and held release can fetch fresh proof.
async fn store_success(
    pool: &PgPool,
    (pick, charge): (Uuid, &str),
    attempt: Option<i32>,
    at: Timestamp,
) -> Result<(), ReleaseError> {
    let stored = record(
        pool,
        pick,
        attempt.ok_or(ReleaseError::WrongIntent)?,
        (AttemptStatus::Succeeded, Some(charge)),
        at,
    )
    .await
    .map_err(|_| ReleaseError::Database)?;
    stored.paid().then_some(()).ok_or(ReleaseError::Database)
}

#[cfg(test)]
mod tests {
    use askhava_privacy::api::{ReleaseBasis, release_mint};
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::{Minter, Releasable, ReleaseError};

    /// L-1089: a shared intent changed hands between snapshot and verified success.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn superseded_success_requires_fresh_release_proof(pool: PgPool) {
        let pick = Uuid::from_u128(0x1089);
        sqlx::query!(
            "INSERT INTO payments.customer (business_id, stripe_customer_id)
             VALUES ($1, 'cus_Fake1089')",
            pick
        )
        .execute(&pool)
        .await
        .expect("customer");
        sqlx::query!(
            "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents,
               stripe_intent_id, emergency, created_at)
             VALUES ($1, $1, $1, 2500, 'pi_Fake1089', false, now())",
            pick
        )
        .execute(&pool)
        .await
        .expect("open intent");
        sqlx::query!(
            "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at)
             VALUES ($1, 1, $1, 'declined', now())",
            pick
        )
        .execute(&pool)
        .await
        .expect("first attempt");
        let (_, attempt) = super::pick_attempt(&pool, pick).await.expect("snapshot");
        assert_eq!(attempt, Some(1));
        sqlx::query!(
            "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at)
             VALUES ($1, 2, $2, 'sent', now())",
            pick,
            Uuid::from_u128(0x1090)
        )
        .execute(&pool)
        .await
        .expect("new attempt");
        let charge = (pick, "ch_Fake1089");
        let at = jiff::Timestamp::UNIX_EPOCH;
        let result = super::store_success(&pool, charge, attempt, at).await;
        assert_eq!(result, Err(ReleaseError::Database));
        let (_, fresh) = super::pick_attempt(&pool, pick).await.expect("retry");
        assert_eq!(super::store_success(&pool, charge, fresh, at).await, Ok(()));
    }

    /// FEE-010, FEE-013, FEE-016, PICK-022, D-4763: a $0 Confirm after an intent was opened, on a
    /// release that waited for an address: the ended intent with no live or succeeded attempt and
    /// the pick's $0 ledger row clear with the no-fee basis; a live attempt, a refund or a dispute
    /// answers `PickEnded` (fake data only).
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn a_zero_fee_pick_with_an_ended_intent_clears_unless_refunded_or_disputed(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let picks = [0x754, 0x755, 0x756, 0x757].map(Uuid::from_u128);
        seed(&mut db, picks[0], "declined").await;
        let cleared = Releasable::from_stored_success(&mut db, picks[0]).await;
        let cleared = cleared.expect("the $0 decision clears");
        assert_eq!(cleared.pick(), picks[0]);
        assert_eq!(cleared.basis(), ReleaseBasis::NoFeeDue);
        seed(&mut db, picks[1], "sent").await;
        evidence(&mut db, picks[2]).await;
        sqlx::query!(
            "INSERT INTO payments.refund (pick_id, trigger, status, tries, requested_at) \
             VALUES ($1, 'unreachable', 'pending', 1, now())",
            picks[2]
        )
        .execute(&mut *db)
        .await
        .expect("refund");
        evidence(&mut db, picks[3]).await;
        sqlx::query!(
            "INSERT INTO payments.dispute (stripe_dispute_id, pick_id, amount_cents, due_at, \
             opened_at) VALUES ('dp_fake754', $1, 2500, now(), now())",
            picks[3]
        )
        .execute(&mut *db)
        .await
        .expect("dispute");
        for pick in &picks[1..] {
            let cleared = Releasable::from_stored_success(&mut db, *pick).await;
            assert_eq!(cleared.err(), Some(ReleaseError::PickEnded), "{pick}");
        }
    }

    /// Pick `pick` (its own business and job, fake data): an ended $25 intent, its fee row, a $0
    /// free-first-win entry and one attempt in `outcome`.
    async fn seed(db: &mut PgConnection, pick: Uuid, outcome: &str) {
        let tag = pick.simple().to_string();
        sqlx::query!(
            "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents, \
             stripe_intent_id, emergency, created_at, ended_at) \
             VALUES ($1, $1, $1, 2500, 'pi_fake' || $2::text, true, now(), now())",
            pick,
            tag
        )
        .execute(&mut *db)
        .await
        .expect("intent");
        sqlx::query!(
            "INSERT INTO payments.pick_fee (pick_id, business_id, job_id, mode, kind, \
             amount_cents, terms_version, fixed_at) \
             VALUES ($1, $1, $1, 'tiers', 'charged', 2500, 1, now())",
            pick
        )
        .execute(&mut *db)
        .await
        .expect("pick fee");
        sqlx::query!(
            "INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, \
             idempotency_key) VALUES ('free-first-win', $1, $1, 0, 'fake.t754.' || $2::text)",
            pick,
            tag
        )
        .execute(&mut *db)
        .await
        .expect("ledger");
        sqlx::query!(
            "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at) \
             VALUES ($1, 1, $1, $2, now())",
            pick,
            outcome
        )
        .execute(&mut *db)
        .await
        .expect("attempt");
    }

    /// [`seed`] with a declined attempt and the evidence row a refund or dispute row refers to.
    async fn evidence(db: &mut PgConnection, pick: Uuid) {
        seed(db, pick, "declined").await;
        sqlx::query!(
            "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, \
             try_no, idempotency_label, stripe_customer_id, stripe_intent_id, \
             authorization_version, amount_cents, pressed_at, charged_at) \
             VALUES ($1, $1, $1, $1, 1, $3, 'cus_fake754', \
             'pi_fake' || $2::text, 1, 2500, now(), now())",
            pick,
            pick.simple().to_string(),
            format!("pick-{pick}-try1")
        )
        .execute(&mut *db)
        .await
        .expect("evidence");
    }

    /// SEC-030, D-488: this test binary's one mint; a cleared pick becomes a proof naming that
    /// pick, the contact `picks` gave and the basis of the clearing (TD-SEC-11 no-fee case).
    #[test]
    fn a_cleared_pick_mints_one_proof_for_its_contact() {
        let minter = Minter::new(release_mint());
        let (pick, contact) = (Uuid::from_u128(0x189a), Uuid::from_u128(0x189c));
        for basis in [ReleaseBasis::PaidCharge, ReleaseBasis::NoFeeDue] {
            let proof = minter.mint(Releasable { pick, basis }, contact);
            assert_eq!(proof.pick_id(), pick);
            assert_eq!(proof.contact_id(), contact);
            assert_eq!(proof.basis(), basis);
        }
    }
}
