//! The least time a homeowner's sign-in code check takes to answer when it signs no one in.
//!
//! A number on file costs database writes and a Verify call that an unknown one does not, so without
//! a floor the time of the answer would tell a stranger which it was (Hermes L-0106, D-7648).
//! Requirements: SEC-008, SEC-014.

use std::time::Duration;

use axum::http::StatusCode;
use axum::response::Response;
use tokio::time::{Instant, sleep_until};

/// The floor: longer than the writes and the Verify call a number on file normally needs.
const CODE_REPLY_WINDOW: Duration = Duration::from_secs(1);

/// `answer` to a code check asked for at `started`: at once when it signs her in (a 303), else no
/// sooner than [`CODE_REPLY_WINDOW`] after the request.
pub(crate) async fn hold_back(started: Instant, answer: Response) -> Response {
    if answer.status() != StatusCode::SEE_OTHER {
        sleep_until(started + CODE_REPLY_WINDOW).await;
    }
    answer
}
