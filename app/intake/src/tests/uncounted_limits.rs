//! SEC-014, R5, L-0016: a limit that can't be counted is logged by its scope, whichever page asked, so
//! an outage never reads as visitors trying too often. Fake addresses only.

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

use crate::limits::{Key, LimitError, REQUESTS_ALL, admit};

/// A failed count refuses as before and leaves one line naming the limit alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_uncounted_limit_is_logged_once_by_scope(pool: PgPool) {
    let now = Timestamp::now();
    let (lines, _guard) = listen();
    assert!(admit(&pool, &[(REQUESTS_ALL, Key::All)], now).await.is_ok());
    assert_eq!(lines.text(), "", "a counted request says nothing");
    pool.close().await;
    let refused = admit(&pool, &[(REQUESTS_ALL, Key::All)], now).await;
    assert_eq!(refused, Err(LimitError::Counter));
    let text = lines.text();
    assert_eq!(
        text.matches("a rate limit could not be kept").count(),
        1,
        "{text}"
    );
    assert!(text.contains(REQUESTS_ALL.scope), "{text}");
}
