//! Checks that the Confirm route reads its session by the real clock.
//!
//! The test clock runs 40 days ahead, as the test-control clock can. Fake values only.
//! Requirements: SEC-004.

use std::net::IpAddr;

use axum::http::StatusCode;
use axum_extra::extract::CookieJar;
use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{add_owner, create};
use laftly_core::api::Clock;
use sqlx::PgPool;
use sqlx::types::Uuid;

use super::access::mine;
use crate::business_auth::BUSINESS_SESSION_LIFE;
use crate::models::insert_business_session;
use crate::security::RequestSite as Site;
use crate::session::{Realm, current_session, start_session};

/// `real_now()` stopped at the given instant and `now()` 40 days ahead of it, as the
/// test-control offset clock (`ManualClock`'s `real_now()` equals its `now()`). Stopped, so no
/// hour ends while a test runs.
pub(crate) struct Ahead(pub(crate) Timestamp);

impl Clock for Ahead {
    fn now(&self) -> Timestamp {
        self.0
            .saturating_add(SignedDuration::from_hours(960))
            .unwrap_or(self.0)
    }

    fn real_now(&self) -> Timestamp {
        self.0
    }
}

/// SEC-004: a 30-day session started at real time still signs its owner in on a clock
/// whose `now()` is past its end, so an unknown pick is the signed-in not-found answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_session_issued_at_real_time_is_still_accepted(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let at = Timestamp::now();
    let business = create(&mut db, false, at).await.expect("business");
    let owner = add_owner(&mut db, business, Uuid::new_v4(), at).await;
    let login = (Realm::Business, owner.expect("owner"));
    let jar = start_session(&mut db, CookieJar::new(), login, BUSINESS_SESSION_LIFE, at).await;
    let jar = jar.expect("session");
    let session = current_session(&mut db, &jar, at).await.expect("read");
    let session = session.expect("live").id();
    insert_business_session(&mut db, session, business)
        .await
        .expect("named");
    drop(db);
    let site = Site {
        request_id: None,
        client: IpAddr::from([192, 0, 2, 8]),
    };
    let answer = mine(&pool, &jar, ("not-a-pick", site), &Ahead(at)).await;
    let status = answer.err().map(|r| r.status());
    assert_eq!(status, Some(StatusCode::NOT_FOUND));
}
