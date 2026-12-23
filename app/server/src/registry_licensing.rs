//! The worker's licensing handlers: the daily state and city lists and what follows from them.
//!
//! Requirements: BIZ-042, BIZ-050, LIC-007, LIC-008, LIC-039.

use std::io;
use std::sync::Arc;

use laftly_adapters::api::{LicenseLists, twilio_clients};
use laftly_core::api::{Clock, Environment, Registry, Settings};
use secrecy::SecretString;
use sqlx::types::Uuid;

use super::registry::twilio_config;

/// Registers `businesses`' daily license-map re-apply (`businesses.license_reapply`, T372,
/// BIZ-050, D-2705) and daily deliverability re-test run (`businesses.deliverability_retests`,
/// T686, BIZ-042, D-4361) on the worker clock; `worker.rs`'s `schedule_start` seeds the first and
/// its `schedule_checks` the second.
pub(super) fn register_license_reapply(registry: &mut Registry, clock: Arc<dyn Clock>) {
    let retest_clock = Arc::clone(&clock);
    registry.register(laftly_businesses::api::REAPPLY_KIND, move |pool, _task| {
        let now = clock.now();
        async move { laftly_businesses::api::run_reapply(&pool, now).await }
    });
    registry.register(laftly_businesses::api::RETEST_KIND, move |pool, _task| {
        let now = retest_clock.now();
        async move { laftly_businesses::api::run_retests(&pool, now).await }
    });
}

/// `businesses`' active ROC businesses with their checked numbers, for the daily list run's
/// lookups (LIC-039, D-2704; licensing may not call `businesses`).
struct ActiveRoc;

impl laftly_licensing::api::ActiveLicenses for ActiveRoc {
    async fn active_after(
        &self,
        conn: &mut sqlx::PgConnection,
        after: Option<Uuid>,
        limit: u32,
    ) -> Result<Vec<(Uuid, String)>, laftly_licensing::api::ImportError> {
        laftly_businesses::api::active_license_numbers(conn, after, limit)
            .await
            .map_err(|_| laftly_licensing::api::ImportError::Database)
    }
}

/// Registers `licensing`'s daily ROC and city list run (`licensing.daily_lists`, T371, D-2704,
/// LIC-007, LIC-039) on the worker clock over `LAFTLY_LICENSE_BASE_URL` with the
/// `DailyListSettings` in `pairs`; `worker.rs`'s `schedule_start` seeds it. Without the base URL
/// a run does nothing and queues no next run in dev and CI; in test and live it is a start error
/// (D-2954). With the same settings and clock it registers `businesses`' unknown-license run
/// (`businesses.license_standing`, T655, LIC-008, D-4310), which reads the database only and so
/// runs with or without the base URL; `schedule_start` seeds it too.
pub(super) fn register_daily_lists(
    registry: &mut Registry,
    settings: &Settings,
    clock: Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let lists =
        laftly_licensing::api::DailyListSettings::from_pairs(pairs).map_err(io::Error::other)?;
    let source = match settings.license_base_url() {
        Some(url) => Some(LicenseLists::new(url).map_err(io::Error::other)?),
        None => match settings.environment() {
            Environment::Dev | Environment::Ci => None,
            Environment::Test | Environment::Live => {
                return Err(io::Error::other(
                    "the daily license lists need LAFTLY_LICENSE_BASE_URL",
                ));
            }
        },
    };
    let check_clock = Arc::clone(&clock);
    registry.register(
        laftly_licensing::api::ACTIVE_CHECK_KIND,
        move |pool, task| {
            let now = check_clock.now();
            async move { laftly_businesses::api::run_active_check(&pool, &task, now).await }
        },
    );
    let standing_clock = Arc::clone(&clock);
    registry.register(laftly_businesses::api::STANDING_KIND, move |pool, _task| {
        let now = standing_clock.now();
        async move { laftly_businesses::api::run_standing(&pool, now, lists).await }
    });
    let source = Arc::new(source);
    registry.register(
        laftly_licensing::api::DAILY_LISTS_KIND,
        move |pool, task| {
            let (source, now) = (Arc::clone(&source), clock.now());
            async move {
                let Some(source) = source.as_ref() else {
                    return Ok(());
                };
                let parts = (source, &ActiveRoc);
                laftly_licensing::api::run_daily_list(&pool, parts, &task, (now, lists))
                    .await
                    .map(|_| ())
            }
        },
    );
    Ok(())
}

/// Registers `businesses`' daily record resume run (`businesses.record_resume`) and its
/// per-sign-up lookup (`businesses.record_resume_one`, T690, BIZ-026, D-4361) on the worker clock
/// with the `DailyListSettings` and `LAFTLY_BIZ_RESUME_BATCH` in `pairs`; the lookup uses
/// `LAFTLY_LICENSE_BASE_URL`, the Twilio Verify client and the ID secret, and without the base
/// URL or Twilio (dev and CI) does nothing. `worker.rs`'s `schedule_licenses` seeds the run.
pub(super) fn register_record_resume(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_businesses::api::{RESUME_KIND, RESUME_ONE_KIND, run_record_resume, run_resume_one};
    let lists = laftly_licensing::api::DailyListSettings::from_pairs(pairs.clone())
        .map_err(io::Error::other)?;
    let batch = laftly_businesses::api::resume_batch(pairs.clone()).map_err(io::Error::other)?;
    let source = settings.license_base_url().map(LicenseLists::new);
    let source = source.transpose().map_err(io::Error::other)?;
    let verify = twilio_config(settings, pairs)?.map(|c| twilio_clients(&c).map(|(_, _, v)| v));
    let verify = verify.transpose().map_err(io::Error::other)?;
    let parts = Arc::new(source.zip(verify).map(|p| (p, id_secret.clone())));
    let run_clock = Arc::clone(clock);
    registry.register(RESUME_KIND, move |pool, task| {
        let now = run_clock.now();
        async move { run_record_resume(&pool, &task, now, (lists, batch)).await }
    });
    let clock = Arc::clone(clock);
    registry.register(RESUME_ONE_KIND, move |pool, task| {
        let (parts, clock) = (Arc::clone(&parts), Arc::clone(&clock));
        async move {
            let Some(((source, verify), secret)) = parts.as_ref() else {
                return Ok(());
            };
            run_resume_one(&pool, &task, (source, verify, secret), &*clock).await
        }
    });
    Ok(())
}
