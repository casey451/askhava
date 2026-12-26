//! Serves the page behind the emailed check-in's buttons: "is the job done?"
//!
//! Opening the page shows the answer and changes nothing, since mail scanners open links; only the
//! button's `POST` records it, once. The page itself is in `portals`, because a test crate may not
//! depend on `server`; this file only gives it the router's clock.
//! Requirements: SEC-026, TXT-034.

use std::sync::Arc;

use axum::Router;
use laftly_core::api::Clock;
use laftly_portals::api::checkin_routes;
use sqlx::PgPool;

/// The check-in answer page's routes over `pool`, timed by `clock` (TXT-034, SEC-026).
pub fn routes(pool: PgPool, clock: Arc<dyn Clock>) -> Router {
    checkin_routes(pool, clock)
}
