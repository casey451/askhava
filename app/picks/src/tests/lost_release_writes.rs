//! Checks that a write lost after a release is logged by the pick's ID.
//!
//! With the database down, no alert could say it. Fake IDs only.
//! Requirements: CALL-001, PICK-022.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use laftly_core::api::{DbMetrics, log_subscriber};

/// What was logged, as text.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Lines {
    fn text(&self) -> String {
        let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

impl io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        lines.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Catches this thread's log lines until the guard goes.
fn listen() -> (Lines, tracing::subscriber::DefaultGuard) {
    let lines = Lines::default();
    let writer = lines.clone();
    let metrics = Arc::new(DbMetrics::new());
    let subscriber = log_subscriber(tracing::Level::INFO, move || writer.clone(), &metrics);
    (lines, tracing::subscriber::set_default(subscriber))
}

use jiff::Timestamp;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::release::line_later;

/// With no connection to be had the retry is lost, and exactly one line names the pick.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_lost_line_retry_is_logged_with_its_pick(pool: PgPool) {
    let pick = Uuid::from_u128(0x7e57);
    pool.close().await;
    let (lines, _guard) = listen();
    line_later(&pool, pick, Timestamp::now(), true).await;
    let text = lines.text();
    let said = "a write after the release failed";
    assert_eq!(text.matches(said).count(), 1, "{text}");
    assert!(text.contains(&pick.to_string()), "{text}");
}

/// A pick that was never released queues nothing, which is no failure and logs nothing (D-2017).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unclaimed_pick_logs_nothing(pool: PgPool) {
    let (lines, _guard) = listen();
    line_later(&pool, Uuid::from_u128(1), Timestamp::now(), false).await;
    assert_eq!(lines.text(), "");
}
