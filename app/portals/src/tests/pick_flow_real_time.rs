//! Checks that pick code limits use real time even with an advanced test clock.
//! Requirements: SEC-014.

use std::net::IpAddr;
use std::sync::Arc;

use jiff::Timestamp;
use laftly_core::api::Clock;
use sqlx::PgPool;

use super::{PickFlow, try_admitted};
use crate::confirm_pay::real_time_tests::Ahead;
use crate::limits::{CODE_TRIES_PER_IP, admit_code_try};
use crate::security::WebSecurity;

/// SEC-020, SEC-014: a try from an IP whose real-time hour is full is refused, though the
/// route's `now()` is 40 days ahead in an empty window.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_try_is_counted_at_real_time(pool: PgPool) {
    let ip = IpAddr::from([192, 0, 2, 7]);
    let at: Timestamp = "2026-11-02T17:00:00Z".parse().expect("time");
    for _ in 0..CODE_TRIES_PER_IP.max {
        admit_code_try(&pool, (ip, None), at).await.expect("count");
    }
    let clock: Arc<dyn Clock> = Arc::new(Ahead(at));
    let flow = PickFlow::<()> {
        security: WebSecurity::new(pool.clone(), Arc::clone(&clock)),
        pool,
        clock,
        keys: None,
    };
    assert_eq!(try_admitted(&flow, ip).await, Ok(false));
}
