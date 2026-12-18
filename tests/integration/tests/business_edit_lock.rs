//! OPS-006, BIZ-010, BIZ-004 (Hermes L-2882): two edits of one business's towns read its coverage
//! keys one after the other, so `ops`' recorded count for a town one edit added and the next
//! removed ends at what the database holds. Every ID is fake.

use askhava_businesses::api::{Checks, Event, add_owner, apply, create, set_towns};
use askhava_integration::wait_for_lock_waiters;
use askhava_ops::api::Actor;
use jiff::Timestamp;
use sqlx::PgPool;
use sqlx::types::Uuid;

const HOME: &str = "lake_havasu_city";
const ADDED: &str = "desert_hills";

async fn active_business(pool: &PgPool) -> Uuid {
    let mut db = pool.acquire().await.expect("conn");
    let t: Timestamp = "2026-11-02T09:00:00-07:00".parse().expect("time");
    let b = create(&mut db, false, t).await.expect("business");
    add_owner(&mut db, b, Uuid::from_u128(0x2882), t)
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(&mut db, b, Event::Checked(ok), Actor::System, t)
        .await
        .expect("active");
    set_towns(&mut db, b, &[HOME], Actor::Business(b))
        .await
        .expect("home town");
    b
}

async fn recorded(pool: &PgPool, town: &str) -> Option<i32> {
    sqlx::query_scalar("SELECT active FROM ops.coverage WHERE scope = 'town' AND code = $1")
        .bind(town)
        .fetch_optional(pool)
        .await
        .expect("coverage")
}

/// Starts `set_towns(towns)` on its own connection.
fn save(pool: &PgPool, b: Uuid, towns: &'static [&'static str]) -> tokio::task::JoinHandle<()> {
    let p = pool.clone();
    tokio::spawn(async move {
        let mut c = p.acquire().await.expect("conn");
        let done = set_towns(&mut c, b, towns, Actor::Business(b)).await;
        done.expect("towns saved");
    })
}

/// OPS-006 (Hermes L-2882): with the business row held, one save adds a town and a second save
/// drops it again; once released both apply in turn and the added town's recorded count is 0.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn ops_006_concurrent_town_edits_leave_a_true_count(pool: PgPool) {
    let b = active_business(&pool).await;
    let mut hold = pool.begin().await.expect("holder");
    let lock = sqlx::query("SELECT id FROM businesses.business WHERE id = $1 FOR UPDATE");
    lock.bind(b)
        .execute(&mut *hold)
        .await
        .expect("hold the row");
    let add = save(&pool, b, &[HOME, ADDED]);
    assert!(
        wait_for_lock_waiters(&pool, 1).await,
        "the first save waits"
    );
    let drop = save(&pool, b, &[HOME]);
    assert!(
        wait_for_lock_waiters(&pool, 2).await,
        "the second save waits"
    );
    hold.commit().await.expect("release");
    add.await.expect("first save");
    drop.await.expect("second save");
    let serving: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM businesses.town WHERE town = $1 AND business_id = $2",
    )
    .bind(ADDED)
    .bind(b)
    .fetch_one(&pool)
    .await
    .expect("towns");
    assert_eq!(serving, 0, "the later save dropped the town");
    assert_eq!(recorded(&pool, ADDED).await, Some(0), "ops' count follows");
    assert_eq!(recorded(&pool, HOME).await, Some(1));
}
