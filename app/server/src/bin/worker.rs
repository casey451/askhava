//! The `worker` process: starts the claim loop over `core.task` (`docs/architecture.md` sections 2
//! and 5; JOB-006, SEC-029, D-491, D-710).
//!
//! Same TLS provider, settings checks and JSON log as the web process (SEC-002, PRIV-016) and one
//! Tokio runtime. It builds a `laftly_core::api::Worker` from the registry `register_handlers()`
//! returns and runs it until SIGINT or SIGTERM, on `TestControl`'s clock (the system clock in the
//! release build, the advanced test clock in a `test-control` build, SEC-035); the loop itself (claims with `FOR UPDATE SKIP
//! LOCKED`, the drain, `release_leases`) lives in `app/core/src/tasks.rs`, so the integration
//! tests drive the same code (rust brain R14). It also builds the off-database stream writer from
//! `LAFTLY_STORAGE_BASE_URL` and `LAFTLY_ID_SECRET` and queues the nightly chain check (OPS-011,
//! PRIV-029, D-734), the daily retention purge sweep (PRIV-007, D-491) and the daily message body
//! cut (TXT-020, D-1854). At start-up it runs the intake golden set once for the compiled-in catalog
//! version (OPS-040, D-493). With `VAULT_KEY` and `VAULT_INDEX_KEY` set (required in the test and
//! live projects) it registers `intake`'s homeowner job-text sender (D-1302). With the Twilio
//! settings (required in the test and live projects) it registers `picks`' masked-line retry,
//! `picks.line_retry`, over the masked pool (CALL-001, D-1688, T254), and `messaging`'s day-31
//! body delete at Twilio (PRIV-027, D-1841, T276), and with the vault keys too `messaging`'s outbox
//! sender, `messaging.send_due`, whose first run `schedule_start` queues (D-2628, T356). It registers `privacy`'s sealed photo object
//! delete and queues its daily orphan sweep over the same store (PRIV-009, D-1841, T276), and
//! `messaging`'s paused-emergency follow-up with no email keys, so each homeowner goes on Casey's
//! call list until a footer postal setting exists (TXT-023, D-2186, T279). All of these
//! registrations live in `laftly_server::worker_registry`, which the task-kind registry test
//! builds too (TD-OPS-36), with the hourly no-handler check (OPS-004, D-2285, T327), whose first
//! run `schedule_start` queues. It exits non-zero once its database round trip or claim-loop
//! tick has failed for `LAFTLY_LIVENESS_LIMIT_SECS` (`liveness`, OPS-049, T106).

use std::io;
use std::sync::Arc;
use std::time::Duration;

use laftly_core::api::{ClaimTick, TestControl, Worker, WorkerId, app_pool};
use laftly_server::liveness::{LivenessLimit, run_worker_watched, watch_worker};
use laftly_server::offdb_stream::{OffDbStream, schedule_verify};

/// How long running handlers get to finish after SIGTERM, inside the host's grace period.
const DRAIN: Duration = Duration::from_secs(20);
/// Hard deadline for cleanup after a liveness failure: the drain plus one database acquire timeout.
const CLEANUP: Duration = Duration::from_secs(25);

#[tokio::main]
async fn main() -> io::Result<()> {
    laftly_server::install_crypto_provider()?;
    let (settings, _log_guard) = laftly_server::start_up()?;
    let shutdown = laftly_server::shutdown_signal()?;
    let pool = app_pool(&settings).map_err(io::Error::other)?;
    // No task runs under a key set missing a held index version (D-4418, D-4473).
    let vault = laftly_server::business_portal::vault_from_settings(&settings, std::env::vars())?;
    laftly_server::check_index_keys(&pool, vault.as_ref()).await?;
    laftly_server::set_update_footer_from(&settings, std::env::vars())?;
    let owner = WorkerId::new(&pool).await.map_err(io::Error::other)?;
    let control =
        TestControl::from_settings(&settings, std::env::vars()).map_err(io::Error::other)?;
    let clock = control.clock();
    let stream = OffDbStream::from_settings(&settings, std::env::vars(), Arc::clone(&clock))
        .map_err(io::Error::other)?;
    let texts =
        laftly_server::job_text_keys(&settings, &stream.id_secret, std::env::vars())?.map(Arc::new);
    let confirm = laftly_picks::api::ConfirmSettings::from_pairs(std::env::vars())
        .map_err(io::Error::other)?;
    let lists = laftly_licensing::api::DailyListSettings::from_pairs(std::env::vars())
        .map_err(io::Error::other)?;
    let email = laftly_server::email_drain_ready(&settings, std::env::vars())?;
    let parts = (texts, confirm);
    let registry = laftly_server::worker_registry(&settings, stream, parts, std::env::vars())?;
    let sms = registry.handles(laftly_messaging::api::SEND_DUE_KIND);
    schedule_start(&pool, clock.now(), (lists, email, sms)).await?;
    let worker = Worker {
        pool,
        registry: Arc::new(registry),
        clock,
        owner,
    };
    let tick = Arc::new(ClaimTick::default());
    let limit = LivenessLimit::from_pairs(std::env::vars())?;
    let watch = watch_worker(worker.pool.clone(), Arc::clone(&tick), limit);
    let (minute, hour) = (Duration::from_secs(60), Duration::from_secs(3600));
    tokio::select! {
        ran = run_worker_watched(&worker, shutdown, watch, DRAIN, CLEANUP, &tick) => ran,
        // Alert scheduling is independent of email provider availability.
        never = watch_alert_schedules(&worker, minute) => match never {},
        never = watch_schedule(&worker, minute, laftly_server::watch_checks::READ_CHECK_KIND,
            laftly_server::watch_checks::ensure_read_check) => match never {},
        never = watch_schedule(&worker, hour, laftly_server::watch_checks::READ_CHECK_KIND,
            laftly_server::watch_checks::schedule_read_check) => match never {},
        never = watch_schedule(&worker, minute, laftly_messaging::api::SEND_DUE_KIND,
            laftly_messaging::api::ensure_send_due), if sms => match never {},
        never = watch_schedule(&worker, minute, laftly_messaging::api::EMAIL_DUE_KIND,
            laftly_messaging::api::ensure_email_due), if email => match never {},
    }
}

/// L-1500, L-1574, L-2132, L-2228: check each schedule independently until worker exit.
async fn watch_schedule(
    worker: &Worker,
    interval: Duration,
    kind: &'static str,
    ensure: impl AsyncFn(
        &mut sqlx::PgConnection,
        jiff::Timestamp,
    ) -> Result<(), laftly_core::api::TaskError>,
) -> std::convert::Infallible {
    loop {
        tokio::time::sleep(interval).await;
        let seeded = match worker.pool.acquire().await {
            Ok(mut conn) => ensure(&mut conn, worker.clock.now()).await.is_ok(),
            Err(_) => false,
        };
        if !seeded {
            tracing::warn!(kind, "could not check the task schedule, will retry");
        }
    }
}

/// `messaging`'s daily tasks at start: the body cut, the day-31 body scan, OPS-046's
/// deferral check (T531, D-3883), the alert push and hourly checks (T204), and the
/// weekly opt-out rate check.
async fn schedule_messaging(conn: &mut sqlx::PgConnection, now: jiff::Timestamp) -> io::Result<()> {
    laftly_messaging::api::schedule_cut(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_messaging::api::schedule_body_scan(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_messaging::api::schedule_deferral_check(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_messaging::api::ensure_alert_push(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_messaging::api::ensure_hourly_checks(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_messaging::api::schedule_optout_rate_check(conn, now)
        .await
        .map_err(io::Error::other)
}

/// The three alert checks' first runs: this hour's dead-letter check (T327), this 5-minute
/// slot's health check (T624, D-4280) and its Stripe-or-webhook-errors check (T518, D-3877), each
/// under its own slot's dedupe key.
async fn schedule_alert_checks(
    conn: &mut sqlx::PgConnection,
    now: jiff::Timestamp,
) -> io::Result<()> {
    laftly_server::no_handler_alert::seed(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_server::health_watch::schedule(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_server::vendor_alerts::schedule(conn, now)
        .await
        .map_err(io::Error::other)
}

/// The first nightly Stripe reconcile (T433), then the first runs of `watch_checks`' hourly
/// vault-read check and daily volume check (T525, SEC-047, OPS-052), the nightly encrypted export
/// (T109, OPS-013), the first monthly test restore (T648, OPS-013), `businesses`' daily
/// deliverability re-test run (T686, BIZ-042), `picks`' hourly open-cards email run (T684,
/// CARD-022), consent sweep (T563, CON-022) and the enabled drains for SMS (T356)
/// and email (T470, D-3750) plus its digest check (T524, OPS-030).
async fn schedule_checks(
    conn: &mut sqlx::PgConnection,
    now: jiff::Timestamp,
    (email, sms): (bool, bool),
) -> io::Result<()> {
    if sms {
        laftly_messaging::api::ensure_send_due(conn, now)
            .await
            .map_err(io::Error::other)?;
    }
    if email {
        laftly_messaging::api::ensure_email_due(conn, now)
            .await
            .map_err(io::Error::other)?;
        laftly_server::digest_email::schedule_digest(conn, now)
            .await
            .map_err(io::Error::other)?;
    }
    laftly_server::payment_jobs::schedule_reconcile(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_server::watch_checks::schedule_read_check(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_server::watch_checks::schedule_volume_check(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_recovery::api::schedule_export(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_recovery::api::schedule_restore(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_businesses::api::schedule_retests(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_picks::api::schedule_missed_cards(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_picks::api::schedule_open_cards(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_intake::api::schedule_consent_sweep(conn, now)
        .await
        .map_err(io::Error::other)
}

/// The first runs of the license chains: the license-map re-apply (T372), the record resume run
/// (T690, BIZ-026), the unknown-license run
/// (T655, LIC-008) and each daily license list (T371), on the list run's settings.
async fn schedule_licenses(
    conn: &mut sqlx::PgConnection,
    now: jiff::Timestamp,
    lists: laftly_licensing::api::DailyListSettings,
) -> io::Result<()> {
    laftly_businesses::api::schedule_reapply(conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_businesses::api::schedule_record_resume(conn, now, lists)
        .await
        .map_err(io::Error::other)?;
    laftly_businesses::api::schedule_standing(conn, now, lists)
        .await
        .map_err(io::Error::other)?;
    laftly_licensing::api::schedule_daily_lists(conn, now, lists)
        .await
        .map_err(io::Error::other)
}

/// Queues the daily tasks at start (the chain check, the masked-line expiry sweep (T662), the retention sweep, the body cut, the
/// photo orphan sweep, the day-31 body scan, this hour's dead-letter and health checks ([`schedule_alert_checks`]), the job timer
/// backstop, the hourly request count (T105), the safe-mode check (T487), the session sweep and rate-limit prune (T436), the purge of short-lived rows (D-7658), the license-map re-apply, each daily license list (T371), the outbox sender's
/// first run, the deferral check, the weekly opt-out rate check ([`schedule_messaging`]) and the first nightly Stripe reconcile
/// (T433) with the hourly vault-read and daily volume checks and the daily consent sweep ([`schedule_checks`], T525, T563)) and runs the intake golden set once.
async fn schedule_start(
    pool: &sqlx::PgPool,
    now: jiff::Timestamp,
    (lists, email, sms): (laftly_licensing::api::DailyListSettings, bool, bool),
) -> io::Result<()> {
    let mut conn = pool.acquire().await.map_err(io::Error::other)?;
    schedule_verify(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    schedule_messaging(&mut conn, now).await?;
    laftly_calls::api::schedule_close_expired(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_jobs::api::schedule_sweep(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_privacy::api::schedule_orphan_sweep(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_privacy::api::schedule_words_cut(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    schedule_alert_checks(&mut conn, now).await?;
    laftly_jobs::api::schedule_backstop(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_jobs::api::schedule_request_counts(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_ops::api::schedule_safe_mode(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_portals::api::schedule_session_sweep(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_core::api::schedule_rate_limit_prune(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    laftly_server::short_lived_purge::schedule(&mut conn, now)
        .await
        .map_err(io::Error::other)?;
    schedule_licenses(&mut conn, now, lists).await?;
    schedule_checks(&mut conn, now, (email, sms)).await?;
    laftly_intake::api::run_golden(&mut conn, now)
        .await
        .map(|_| ())
        .map_err(io::Error::other)
}

/// L-2068: a failed seed or stalled query on one chain must not prevent
/// another watcher from polling. Both alert handlers run even without email.
async fn watch_alert_schedules(worker: &Worker, minute: Duration) -> std::convert::Infallible {
    use laftly_messaging::api::{
        ALERT_PUSH_KIND, HOURLY_CHECKS_KIND, ensure_alert_push, ensure_hourly_checks,
    };
    use laftly_server::no_handler_alert::{CHECK_KIND, ensure_schedule};
    tokio::select! {
        never = watch_schedule(worker, minute, CHECK_KIND, ensure_schedule) => never,
        never = watch_schedule(worker, minute, ALERT_PUSH_KIND, ensure_alert_push) => never,
        never = watch_schedule(worker, minute, HOURLY_CHECKS_KIND, ensure_hourly_checks) => never,
    }
}
