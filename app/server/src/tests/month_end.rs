//! L-0038 (BIZ-015, BIZ-025): the home page's figures are all one month's. Fake values only.
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::action_links::real_time_tests::signed_in as owner_jar;
use super::*;

/// A clock that crosses Arizona's month end after its first reading, counting its readings.
#[derive(Default)]
struct MonthEnd(AtomicUsize);

impl Clock for MonthEnd {
    fn now(&self) -> Timestamp {
        let seen = self.0.fetch_add(1, Ordering::SeqCst);
        let at = ["2026-11-01T06:59:59Z", "2026-11-01T07:00:00Z"][seen.min(1)];
        at.parse().expect("time")
    }
}

/// The home page asks the clock once, so its fees and its counts cannot be two months'.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_home_page_built_across_month_end_reads_one_month(pool: PgPool) {
    let jar = owner_jar(&pool, Timestamp::now()).await;
    let mut db = pool.acquire().await.expect("db");
    let who = business_principal(&mut db, &jar, Timestamp::now()).await;
    let who = who.expect("read").expect("the owner");
    drop(db);
    let clock = Arc::new(MonthEnd::default());
    let portal = Portal {
        security: WebSecurity::new(pool.clone(), clock.clone()),
        pool,
        clock: clock.clone(),
        vault: PortalVault::None,
        numbers: Arc::from([]),
        business_number: None,
    };
    let html = home_html(&portal, &who, (false, None), "fake").await;
    assert!(html.is_some(), "the home page");
    assert_eq!(clock.0.load(Ordering::SeqCst), 1, "readings of the clock");
}
