//! Registers the worker's payment tasks that talk to Stripe.
//!
//! They are the charge check, the payment timer, the refund retry and check, the late-payment
//! refund, the dispute evidence and the nightly reconcile. All share one Stripe client. With no
//! Stripe settings, which only dev and CI allow, a run does nothing. The first reconcile is queued
//! under the same key as the run's own next one, so two starts never queue two.
//! Requirements: FEE-019, FEE-020, FEE-021, FEE-026, FEE-027, FEE-029.

use std::sync::Arc;

use jiff::Timestamp;
use laftly_adapters::api::StripePayments;
use laftly_core::api::{Claimed, Clock, HandlerError, Registry, TaskError, enqueue};
use laftly_payments::api::{
    CANCEL_UNCONFIRMED_KIND, CHECK_KIND, LATE_KIND, RECONCILE_KIND, REFUND_CHECK_KIND, RETRY_KIND,
    SUBMIT_KIND, TIMER_KIND, next_reconcile_task, run_charge_check, run_dispute_submit,
    run_late_refund, run_pay_timer, run_reconcile, run_refund_check, run_refund_retry,
};
use secrecy::SecretString;
use sqlx::{PgConnection, PgPool};

/// The `payments` task kinds this module registers.
pub const KINDS: [&str; 8] = [
    CANCEL_UNCONFIRMED_KIND,
    CHECK_KIND,
    TIMER_KIND,
    RETRY_KIND,
    REFUND_CHECK_KIND,
    LATE_KIND,
    SUBMIT_KIND,
    RECONCILE_KIND,
];

/// The UTC hour the nightly reconcile runs: 10:00 UTC is 3:00 a.m. in Arizona (FEE-029).
/// This public name follows the payments schedule. A late handler must
/// produce the same time and key as a worker starting after it, regardless
/// of the delay between claiming and running the original task.
pub const RECONCILE_HOUR_UTC: i64 = laftly_payments::api::RECONCILE_HOUR_UTC;

/// What every registered run shares: the Stripe client, `ID_SECRET` (idempotency keys) and the
/// worker clock.
struct Parts {
    stripe: StripePayments,
    secret: SecretString,
    clock: Arc<dyn Clock>,
}

/// Registers every kind of [`KINDS`] (FEE-019, FEE-020, FEE-021, FEE-026, FEE-027, FEE-029): with
/// `stripe`, each through its `payments` `run_*` function at the clock's now; with none (dev and
/// CI), a run that does nothing and ends done.
pub fn register(
    registry: &mut Registry,
    stripe: Option<StripePayments>,
    secret: SecretString,
    clock: Arc<dyn Clock>,
) {
    let Some(stripe) = stripe else {
        for kind in KINDS {
            registry.register(kind, |_pool, _task| async { Ok(()) });
        }
        return;
    };
    let parts = Arc::new(Parts {
        stripe,
        secret,
        clock,
    });
    for kind in KINDS {
        let parts = Arc::clone(&parts);
        registry.register(kind, move |pool, task| run(Arc::clone(&parts), pool, task));
    }
}

/// Runs one claimed `payments` task through its `run_*` function (JOB-006: each is safe to run
/// twice).
async fn run(parts: Arc<Parts>, pool: PgPool, task: Claimed) -> Result<(), HandlerError> {
    let (stripe, secret) = (&parts.stripe, &parts.secret);
    let (payload, now) = (&task.payload, parts.clock.now());
    match task.kind.as_str() {
        CANCEL_UNCONFIRMED_KIND => {
            laftly_picks::api::run_ended_open(&pool, stripe, secret, payload).await
        }
        CHECK_KIND => run_charge_check(&pool, stripe, payload, now).await,
        TIMER_KIND => run_pay_timer(&pool, stripe, payload, now).await,
        RETRY_KIND => run_refund_retry(&pool, stripe, secret, payload, now).await,
        REFUND_CHECK_KIND => run_refund_check(&pool, stripe, payload, now).await,
        LATE_KIND => run_late_refund(&pool, stripe, secret, payload, now).await,
        SUBMIT_KIND => run_dispute_submit(&pool, stripe, secret, payload, now).await,
        RECONCILE_KIND => run_reconcile(&pool, stripe, secret, payload, now).await,
        _ => Err(HandlerError("not a payments job")),
    }
}

/// The first nightly reconcile after `now`: the next [`RECONCILE_HOUR_UTC`], under
/// `payments.reconcile.<day>`, the key `run_reconcile` queues its next night with, so a restart,
/// or a start after a run already queued that night, queues nothing more (FEE-029, JOB-006).
///
/// # Errors
/// [`TaskError`] if the next task cannot be dated or inserted.
pub async fn schedule_reconcile(conn: &mut PgConnection, now: Timestamp) -> Result<(), TaskError> {
    let task = next_reconcile_task(now)?;
    enqueue(conn, &task).await.map(|_| ())
}
