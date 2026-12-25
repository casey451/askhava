//! `web`'s start-up steps beside the liveness check (OPS-049, L-3413, D-7664).
//!
//! A database that never answers ends a start-up step after the liveness limit; a step holding the
//! pool's only connection is not read as an outage. No data is stored.

use std::io;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::liveness::{LivenessLimit, check_pool, round_trip, watched_start};

/// OPS-049, L-3413: with the database gone, a step that would wait for ever ends with the liveness
/// error, at the limit and not before (the clock is paused, so it runs ahead).
#[tokio::test(start_paused = true)]
async fn l3413_a_start_with_no_database_ends_at_the_limit() {
    let gone = PgPoolOptions::new()
        .connect_lazy("postgres://fake@127.0.0.1:1/fake")
        .expect("address");
    let began = tokio::time::Instant::now();
    let step = std::future::pending::<io::Result<()>>();
    let ended = watched_start(&gone, LivenessLimit::default(), step);
    let ended = tokio::time::timeout(Duration::from_secs(3_600), ended).await;
    let error = ended.expect("ends").expect_err("the liveness error");
    assert!(error.to_string().contains("liveness"), "{error}");
    assert!(began.elapsed() >= Duration::from_secs(180));
}

/// L-3413: the step's own answer comes back, and while a slow step holds a pool's only connection
/// the check still passes on its own, so the start is not ended by its own watch.
#[sqlx::test(migrations = false)]
async fn l3413_a_step_holding_the_only_connection_is_no_outage(pool: PgPool) {
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("pool of one");
    let held = one.acquire().await.expect("connection");
    assert!(!round_trip(&one).await, "the pool has none left");
    assert!(round_trip(&check_pool(&one)).await, "the check has its own");
    drop(held);
    let answered = watched_start(&one, LivenessLimit::default(), async { Ok(7) }).await;
    assert_eq!(answered.expect("the step's answer"), 7);
}
