//! Hourly and Arizona-day limits count real clock hours, so a test that fills one through the
//! served routes fails when it runs across the top of an hour: the count starts again part-way.
//! Such a test calls [`clear_of_the_hour`] first.

use jiff::{SignedDuration, Timestamp};

/// Longer than any of these tests takes on a slow runner with coverage on.
const MARGIN: SignedDuration = SignedDuration::from_secs(45);

/// Waits until the next hour has begun when less than [`MARGIN`] of this one is left. An Arizona
/// day starts on the hour too.
pub async fn clear_of_the_hour() {
    if let Some(wait) = wait_from(Timestamp::now()) {
        tokio::time::sleep(wait.unsigned_abs()).await;
    }
}

/// How long to wait from `now`; `None` with at least [`MARGIN`] of the hour left.
fn wait_from(now: Timestamp) -> Option<SignedDuration> {
    let left = SignedDuration::from_secs(3_600 - now.as_second().rem_euclid(3_600));
    (left < MARGIN).then_some(left)
}

#[test]
fn it_waits_only_at_the_end_of_an_hour() {
    let at = |s: &str| wait_from(s.parse().expect("instant"));
    assert_eq!(at("2026-12-22T12:59:15Z"), None);
    let last = SignedDuration::from_secs(5);
    assert_eq!(at("2026-12-22T12:59:55Z"), Some(last));
    assert_eq!(at("2026-12-22T13:00:00Z"), None);
}
