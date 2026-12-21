//! Repeated worker start-up scores a catalog version only when no stored run exists.
//! Requirements: OPS-040.
//!
//! Fake catalog versions and generated times only. The worker calls `run_golden` at start-up.

use jiff::Timestamp;
use sqlx::PgPool;

use crate::golden_run::{reset_score_calls, run_golden, run_golden_for, score_calls};

/// L-1686, OPS-040: a second start-up for the same version scores 0 times; a changed version scores.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn l_1686_repeated_startup_skips_scoring_when_the_version_is_stored(pool: PgPool) {
    reset_score_calls();
    let mut db = pool.acquire().await.expect("connection");
    let at: Timestamp = "2026-11-02T10:00:00-07:00".parse().expect("time");

    let first = run_golden(&mut db, at)
        .await
        .expect("first start-up")
        .expect("a new version runs");
    assert_eq!(score_calls(), 1, "the first start-up scores once");

    let before_repeat = score_calls();
    assert_eq!(
        run_golden(&mut db, at).await.expect("second start-up"),
        None,
        "once per version"
    );
    assert_eq!(
        score_calls() - before_repeat,
        0,
        "the second start-up scores 0 times"
    );
    assert_eq!(first.catalog_version, crate::golden_run::catalog_version());

    let later = at
        .checked_add(jiff::SignedDuration::from_hours(1))
        .expect("time");
    let before_changed = score_calls();
    let changed = run_golden_for(&mut db, "l1686-version-2", later)
        .await
        .expect("changed version");
    assert!(changed.is_some(), "a changed version runs and scores");
    assert_eq!(
        score_calls() - before_changed,
        1,
        "a changed version scores once"
    );
}
