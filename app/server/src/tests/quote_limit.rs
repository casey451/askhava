//! L-3435: a quote limit that could not be checked leaves a log line; a full one leaves none.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use laftly_core::api::{DbMetrics, log_subscriber};
use laftly_intake::api::REQUESTS_PER_IP;

use super::{Admission, LimitError, quote_admitted};

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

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

/// Whether `admitted` passes, and the log lines it leaves.
fn judged(admitted: &Result<Admission, LimitError>) -> (bool, String) {
    let lines = Lines::default();
    let writer = lines.clone();
    let metrics = Arc::new(DbMetrics::new());
    let subscriber = log_subscriber(tracing::Level::INFO, move || writer.clone(), &metrics);
    let passed = tracing::subscriber::with_default(subscriber, || quote_admitted(admitted));
    let bytes = lines.0.lock().unwrap_or_else(PoisonError::into_inner);
    (passed, String::from_utf8_lossy(&bytes).into_owned())
}

#[test]
fn only_an_unchecked_limit_is_logged() {
    assert_eq!(judged(&Ok(Admission::Admitted)), (true, String::new()));
    let full = Ok(Admission::Refused(REQUESTS_PER_IP));
    assert_eq!(judged(&full), (false, String::new()));
    let (passed, line) = judged(&Err(LimitError::Counter));
    assert!(!passed);
    assert_eq!(line.matches("quote limit not checked").count(), 1, "{line}");
}
