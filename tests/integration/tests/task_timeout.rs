//! JOB-006, L-2661: a pending lease renewal consumes the handler's time budget.

use std::time::Duration;

use askhava_core::api::{
    Lease, ManualClock, NewTask, Outcome, Registry, TIMED_OUT, WorkerId, claim, enqueue,
};
use jiff::{SignedDuration, Timestamp};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tokio::sync::{mpsc, oneshot};

/// Hold the only connection through the deadline. The handler must be dropped
/// while renewal is blocked, even though recording the failure also needs SQL.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn renewal_cannot_delay_handler_timeout(opts: PgPoolOptions, conn: PgConnectOptions) {
    let pool = opts
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(60))
        .connect_with(conn)
        .await
        .expect("pool");
    let now = Timestamp::now();
    let clock = ManualClock::new(now);
    let lease = Lease {
        length: SignedDuration::from_secs(20),
        timeout: Duration::from_secs(15),
    };
    let owner = WorkerId::new(&pool).await.expect("worker");
    let kind = "probe.timeout";
    let mut task = NewTask::new(kind, serde_json::json!({}), now);
    task.max_attempts = 1;
    enqueue(&mut pool.acquire().await.expect("connection"), &task)
        .await
        .expect("enqueue");
    let claimed = claim(&pool, owner, now, lease.length, 1)
        .await
        .expect("claim")
        .pop()
        .expect("task");

    let (started, mut running) = mpsc::channel(1);
    let mut registry = Registry::new();
    registry.register(kind, move |pool, _| {
        let started = started.clone();
        async move {
            let held = pool.acquire().await.expect("only connection");
            let (done, dropped) = oneshot::channel();
            started.send((held, dropped)).await.expect("started");
            tokio::time::sleep(Duration::from_secs(25)).await;
            done.send(()).expect("handler completed");
            Ok(())
        }
    });
    let began = tokio::time::Instant::now();
    let mut run = std::pin::pin!(registry.run(&pool, &clock, owner, claimed, lease));
    let (held, dropped) = tokio::select! {
        signal = running.recv() => signal.expect("running"),
        result = &mut run => panic!("ended before handler started: {result:?}"),
    };
    // At 10s renewal needs the connection. The deadline is 15s, before the
    // lease expires at 20s. No database round trip is needed for cancellation.
    tokio::time::pause();
    tokio::select! {
        result = &mut run => panic!("cleanup could not have completed: {result:?}"),
        result = dropped => assert!(result.is_err(), "handler continued past timeout"),
        () = tokio::time::sleep(Duration::from_secs(18)) => panic!("handler still running"),
    }
    assert!(began.elapsed() >= lease.timeout, "handler stopped early");
    tokio::time::resume();
    drop(held);
    assert_eq!(run.await, Ok(Outcome::Dead));
    let error: String = sqlx::query_scalar("SELECT last_error FROM core.task WHERE kind = $1")
        .bind(kind)
        .fetch_one(&pool)
        .await
        .expect("recorded failure");
    assert_eq!(error, TIMED_OUT);
}
