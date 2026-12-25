//! L-3107 (BIZ-025, D-250, D-7665): how much history the "Your numbers" panel reads.

use jiff::Timestamp;
use laftly_core::api::Guarded;
use laftly_ops::api::Actor;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::api::{JobStatus, create, move_to};
use crate::business_numbers::connected_moves;

fn at(text: &str) -> Timestamp {
    text.parse().expect("instant")
}

/// A job connected at `connected` and done at `out`.
async fn finished_job(db: &mut PgConnection, connected: Timestamp, out: Timestamp) -> Uuid {
    let job = create(db, connected, false, Actor::System)
        .await
        .expect("job");
    let steps = [
        (JobStatus::Intake, JobStatus::Open, connected),
        (JobStatus::Open, JobStatus::QuotesReady, connected),
        (
            JobStatus::QuotesReady,
            JobStatus::AwaitingConfirm,
            connected,
        ),
        (
            JobStatus::AwaitingConfirm,
            JobStatus::PaymentPending,
            connected,
        ),
        (JobStatus::PaymentPending, JobStatus::Connected, connected),
        (JobStatus::Connected, JobStatus::Done, out),
    ];
    for (from, to, when) in steps {
        let moved = move_to(db, job, (from, to), when, Actor::System).await;
        assert!(matches!(moved, Ok(Guarded::Applied(()))), "{moved:?}");
    }
    job
}

/// L-3107: of a business's jobs, only those that left Connected in the month have their history
/// read, however many finished in other months; an old connection finished this month is one of
/// them, with its move into Connected.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3107_only_the_months_own_finishes_have_their_history_read(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let connected = at("2026-10-20T18:00:00Z");
    let month = (at("2026-11-01T07:00:00Z"), at("2026-12-01T07:00:00Z"));
    let mut pairs = Vec::new();
    for out in ["2026-10-30T18:00:00Z"; 5]
        .into_iter()
        .chain(["2026-12-01T07:00:00Z", "2026-11-09T18:00:00Z"])
    {
        let job = finished_job(&mut db, connected, at(out)).await;
        pairs.push((job, connected));
    }
    let mine = pairs.last().expect("the last one").0;
    let read = connected_moves(&mut db, &pairs, month).await.expect("read");
    let read: Vec<_> = read.iter().map(|m| (m.job, m.at)).collect();
    let out = at("2026-11-09T18:00:00Z");
    assert_eq!(read, [(mine, connected), (mine, out)], "its two moves only");
}
