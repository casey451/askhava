//! The served sign-in page replies after its fixed window and finishes a slower email in the
//! background (L-0201), so a test that reads the email right after the reply fails on a stalled
//! runner. Such a test reads it through [`settled`] (D-7608).

use std::time::{Duration, Instant};

/// The longest a read waits: far longer than any stall seen, so only a missing email uses it up.
const LONGEST: Duration = Duration::from_secs(30);

/// Reads until `ready` accepts the value or [`LONGEST`] has passed; returns the last value read, for
/// the caller to assert on. Not for an email that must not come: that wait always uses `LONGEST`.
pub async fn settled<T>(read: impl Fn() -> T, ready: impl Fn(&T) -> bool) -> T {
    let started = Instant::now();
    loop {
        let value = read();
        if ready(&value) || started.elapsed() >= LONGEST {
            return value;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
