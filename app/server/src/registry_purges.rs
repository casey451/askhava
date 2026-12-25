//! The worker's retention handlers: the daily purges and sweeps, and the stage tasks after a job.
//!
//! Requirements: PRIV-007, PRIV-008, PRIV-009, PRIV-010, TXT-020.

use std::sync::Arc;

use laftly_core::api::{Clock, Registry};
use sqlx::PgPool;
use sqlx::types::Uuid;

use super::business_contacts;

/// The retention purge (PRIV-007 to PRIV-009, D-491), every handler at `clock`'s now (the worker's
/// clock, SEC-035, D-2641): `messaging`'s daily body cut (TXT-020, D-1854); `jobs`' daily sweep and
/// stage tasks, with `intake`'s sweep of requests that never got a job on the same daily task (the
/// sweep and the cut queue the next day's run first); on a stage task or `privacy`'s re-check,
/// `businesses` queues its complaint hold events and `payments` places its dispute holds before
/// `privacy` decides (a re-check that queued new events waits for them, D-1799); `privacy` applies
/// the complaint events and hands the contact and text stages to `intake`, `quotes` and, on the
/// text stage, the feedback words' step ([`feedback_step`], T315). Each purge task's last failed
/// attempt, the daily sweep's and cut's too, raises an alert ([`alert_if_last`]).
pub(super) fn register_purge_handlers(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    register_daily_purges(registry, clock);
    register_purge_stages(registry, clock);
    register_daily_sweeps(registry, clock);
    let at = Arc::clone(clock);
    registry.register(
        laftly_businesses::api::COMPLAINT_HOLD_KIND,
        move |pool, task| {
            let now = at.now();
            async move {
                let outcome =
                    laftly_privacy::api::run_complaint_hold_at(pool.clone(), task.clone(), now);
                alert_if_last(&pool, &task, outcome.await).await
            }
        },
    );
    let at = Arc::clone(clock);
    registry.register(laftly_privacy::api::PURGE_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = purge_step(&pool, &task, now).await;
            alert_if_last(&pool, &task, outcome).await
        }
    });
    register_feedback_purge(registry, clock);
    let at = Arc::clone(clock);
    registry.register(laftly_intake::api::REQUEST_PURGE_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = laftly_intake::api::run_request_purge_at(pool.clone(), task.clone(), now);
            alert_if_last(&pool, &task, outcome.await).await
        }
    });
}

/// PRIV-007 to PRIV-009, TXT-020, D-2641, D-1840: the daily body cut, the daily cut of kept
/// problem words and the daily purge sweep (with `intake`'s request sweep, then the business contact
/// sweep, T415) at `clock`'s now; a run's last failed attempt raises one
/// `privacy.purge_failed` alert, and the next day's run is already queued.
fn register_daily_purges(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(laftly_messaging::api::CUT_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = laftly_messaging::api::run_cut_at(pool.clone(), task.clone(), now);
            alert_if_last(&pool, &task, outcome.await).await
        }
    });
    let at = Arc::clone(clock);
    registry.register(laftly_privacy::api::CUT_WORDS_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = laftly_privacy::api::run_words_cut_at(pool.clone(), task.clone(), now);
            alert_if_last(&pool, &task, outcome.await).await
        }
    });
    let at = Arc::clone(clock);
    registry.register(laftly_jobs::api::SWEEP_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let outcome = async {
                laftly_jobs::api::run_sweep_at(pool.clone(), task.clone(), now).await?;
                laftly_intake::api::run_request_sweep_at(pool.clone(), task.clone(), now).await?;
                business_contacts::sweep_business_contacts(&pool, now)
                    .await
                    .map(|_| ())
            };
            alert_if_last(&pool, &task, outcome.await).await
        }
    });
}

/// SEC-004, SEC-014, SEC-040, D-2207, D-2306 (T436): `portals`' daily sweep of sessions expired
/// more than a day earlier and `core`'s daily prune of rate-limit windows older than the longest
/// window plus a day, both scheduled at `clock`'s now with their cutoff at its `real_now()`
/// (D-5836); each queues the next day's run first, and
/// `schedule_start` in `worker.rs` seeds both. OPS-046, D-3883 (T531): `messaging`'s daily
/// deferral check the same way; CON-024, D-3881 (T107): its weekly opt-out rate check. PRIV-010,
/// D-7658: the daily purge of short-lived rows, `short_lived_purge`.
fn register_daily_sweeps(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(laftly_calls::api::CLOSE_EXPIRED_KIND, move |pool, task| {
        laftly_calls::api::run_close_expired_at(pool, task, at.now())
    });
    let at = Arc::clone(clock);
    registry.register(laftly_jobs::api::LINE_CLOSE_KIND, move |pool, task| {
        laftly_calls::api::run_close_line(pool, task, at.now())
    });
    super::short_lived_purge::register(registry, clock);
    laftly_messaging::api::register_deferral_check(registry, Arc::clone(clock));
    laftly_messaging::api::register_optout_rate_check(registry, Arc::clone(clock));
    let at = Arc::clone(clock);
    registry.register(
        laftly_portals::api::SESSION_SWEEP_KIND,
        move |pool, task| {
            laftly_portals::api::run_session_sweep_on(pool, task, (at.now(), at.real_now()))
        },
    );
    let at = Arc::clone(clock);
    registry.register(
        laftly_core::api::RATE_LIMIT_PRUNE_KIND,
        move |pool, task| {
            laftly_core::api::run_rate_limit_prune_on(pool, task, (at.now(), at.real_now()))
        },
    );
}

/// PRIV-007 to PRIV-009, D-1799, D-2641: `jobs`' stage tasks and `privacy`'s re-check at `clock`'s
/// now: the complaint and dispute hold steps, then `privacy`'s decision.
fn register_purge_stages(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    for kind in [
        laftly_jobs::api::PURGE_DUE_KIND,
        laftly_privacy::api::RECHECK_KIND,
    ] {
        let at = Arc::clone(clock);
        registry.register(kind, move |pool, task| {
            let now = at.now();
            async move {
                let outcome = stage_step(&pool, &task, now).await;
                alert_if_last(&pool, &task, outcome).await
            }
        });
    }
}

/// PRIV-007 to PRIV-009, D-1799: one stage task or re-check at `now`: `businesses`' complaint hold
/// events, `payments`' dispute holds, then `privacy`'s decision.
async fn stage_step(
    pool: &PgPool,
    task: &laftly_core::api::Claimed,
    now: jiff::Timestamp,
) -> Result<(), laftly_core::api::HandlerError> {
    let queued =
        laftly_businesses::api::run_complaint_holds_at(pool.clone(), task.clone(), now).await?;
    laftly_payments::api::run_dispute_holds_at(pool.clone(), task.clone(), now).await?;
    laftly_privacy::api::run_purge_due_after_at(pool.clone(), task.clone(), (queued, now)).await
}

/// PRIV-007, PRIV-008, D-491, D-1840: one `privacy.purge` task at `now`: `intake`'s rows,
/// `quotes`' text, `privacy`'s kept problem words and, on the text stage, the feedback words' step.
async fn purge_step(
    pool: &PgPool,
    task: &laftly_core::api::Claimed,
    now: jiff::Timestamp,
) -> Result<(), laftly_core::api::HandlerError> {
    laftly_intake::api::run_purge_at(pool.clone(), task.clone(), now).await?;
    laftly_quotes::api::run_text_purge(pool.clone(), task.clone()).await?;
    laftly_privacy::api::run_words_purge(pool.clone(), task.clone()).await?;
    match laftly_privacy::api::purge_target(task)? {
        (job, laftly_privacy::api::PurgeStage::Text) => feedback_step(pool, job, now).await,
        _ => Ok(()),
    }
}

/// PRIV-009, D-3264: the held feedback's daily ask-again task runs [`feedback_step`].
fn register_feedback_purge(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(laftly_jobs::api::FEEDBACK_PURGE_KIND, move |pool, task| {
        let now = at.now();
        async move {
            let job = task.payload["job"]
                .as_str()
                .and_then(|s| Uuid::parse_str(s).ok())
                .ok_or(laftly_core::api::HandlerError(
                    "feedback purge payload is not a job",
                ));
            let outcome = match job {
                Ok(job) => feedback_step(&pool, job, now).await,
                Err(e) => Err(e),
            };
            alert_if_last(&pool, &task, outcome).await
        }
    });
}

/// PRIV-009, PRIV-007, JOB-017 (T315, D-2205, D-3264): the text stage's feedback step: `privacy`
/// says whether job `job` is held (an open dispute or complaint), and `jobs` blanks its feedback
/// words when not, or keeps them and asks again in a day, at `now` (the worker's clock, D-2641).
async fn feedback_step(
    pool: &PgPool,
    job: Uuid,
    now: jiff::Timestamp,
) -> Result<(), laftly_core::api::HandlerError> {
    let failed = laftly_core::api::HandlerError("feedback purge database call failed");
    let mut conn = pool.acquire().await.map_err(|_| failed)?;
    let held = laftly_privacy::api::is_held(&mut conn, job)
        .await
        .map_err(|_| failed)?;
    laftly_jobs::api::feedback_text_stage(&mut conn, (job, held), now)
        .await
        .map(|_| ())
        .map_err(|_| failed)
}

/// PRIV-007, OPS-001, D-1799: a purge task that failed on its last attempt is dead-lettered and
/// never queued again (its dedupe key stays), so it also raises one High `privacy.purge_failed`
/// alert naming the job or request by ID; `outcome` is returned unchanged.
///
/// # Errors
/// `outcome`'s own error, unchanged; a failure to store the alert is logged, never returned.
pub async fn alert_if_last(
    pool: &PgPool,
    task: &laftly_core::api::Claimed,
    outcome: Result<(), laftly_core::api::HandlerError>,
) -> Result<(), laftly_core::api::HandlerError> {
    if outcome.is_ok() || task.attempts < laftly_core::api::DEFAULT_MAX_ATTEMPTS {
        return outcome;
    }
    let id = |key: &str| {
        task.payload[key]
            .as_str()
            .and_then(|s| sqlx::types::Uuid::parse_str(s).ok())
    };
    let subject = id("job")
        .map(|job| ("jobs.job", job))
        .or_else(|| id("conversation").map(|c| ("intake.conversation", c)));
    let alert = laftly_ops::api::NewAlert {
        kind: "privacy.purge_failed",
        severity: laftly_ops::api::Severity::High,
        subject,
    };
    let raised = match pool.acquire().await {
        Ok(mut conn) => laftly_ops::api::raise_alert(&mut conn, &alert)
            .await
            .is_ok(),
        Err(_) => false,
    };
    if !raised {
        tracing::error!("purge failure alert could not be stored");
    }
    outcome
}
