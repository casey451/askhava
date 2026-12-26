//! Checks that the sign-in form always answers after the same time, on a paused clock.
//!
//! It answers 300 ms after the request began, whatever the address lookup and the emails take, so
//! the time tells no one whether an address is on file. Every address is fake.
//! Requirements: SEC-004, SEC-026.

use std::time::Duration;

use axum::http::StatusCode;
use jiff::Timestamp;
use laftly_core::api::ManualClock;
use sqlx::postgres::PgPoolOptions;
use tokio::time::Instant;

use super::*;

/// An address book whose lookup takes 100 ms for `owner@x.example`, fails for `broken@x.example` and
/// takes no time for any other. It names no member, so only the lookup can move the reply.
struct SlowBook;

impl SignInMail for SlowBook {
    async fn addresses(
        &self,
        _: &mut PgConnection,
        address: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        if address == "owner@x.example" {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if address == "broken@x.example" {
            return Err(PortalsError::Database);
        }
        Ok(Vec::new())
    }

    async fn send_link(
        &self,
        _: &mut PgConnection,
        _: SignInAddress,
        _: &SecretString,
    ) -> Result<(), PortalsError> {
        Ok(())
    }
}

/// SEC-004, SEC-026: the reply comes at exactly 300 ms with no email, a fast one or a slow
/// one, also when part of the 300 ms was gone before the wait began.
#[tokio::test(start_paused = true)]
async fn sec_004_the_reply_comes_at_300_ms_whatever_the_emails_take() {
    let window = Duration::from_millis(300);
    for before in [Duration::ZERO, Duration::from_millis(100)] {
        for email in [None, Some(10), Some(600)] {
            let started = Instant::now();
            tokio::time::sleep(before).await;
            let send = |ms| tokio::spawn(tokio::time::sleep(Duration::from_millis(ms)));
            let deliveries = email.map(send).into_iter().collect();
            wait_for_reply(started, deliveries, REPLY_WINDOW).await;
            assert_eq!(
                started.elapsed(),
                window,
                "{before:?} gone, email {email:?}"
            );
        }
    }
}

/// SEC-004, D-7640: the 300 ms count from the start of the request, so a longer lookup for an
/// address on file does not show in the reply, nor does a lookup that fails at once.
#[sqlx::test(migrations = false)]
async fn sec_004_a_slow_lookup_does_not_move_the_reply(pool: PgPool) {
    for (email, status) in [
        ("owner@x.example", StatusCode::OK),
        ("nobody@x.example", StatusCode::OK),
        ("broken@x.example", StatusCode::INTERNAL_SERVER_ERROR),
    ] {
        // A pool of its own for each request: the connection it opens waits in the pool unpinged and
        // is handed out unpinged, so the request does no I/O while the clock is paused. Dropping it
        // starts a ping, which must run on the real clock and never before a second request.
        let ready = PgPoolOptions::new()
            .max_connections(1)
            .test_before_acquire(false)
            .connect_with((*pool.connect_options()).clone())
            .await
            .expect("pool");
        let clock = Arc::new(ManualClock::new(Timestamp::UNIX_EPOCH));
        let state = SignIn::new(ready.clone(), clock, Arc::new(SlowBook));
        let form = AddressForm {
            csrf: String::new(),
            email: email.to_owned(),
        };
        tokio::time::pause();
        let started = Instant::now();
        let reply = signin_request(State(state), CookieJar::new(), CsrfForm(form)).await;
        let took = started.elapsed();
        tokio::time::resume();
        ready.close().await;
        assert_eq!(reply.status(), status, "{email}");
        // A paused timer fires on the next whole millisecond.
        let window = REPLY_WINDOW..=REPLY_WINDOW + Duration::from_millis(1);
        assert!(window.contains(&took), "{email}: {took:?}");
    }
}
