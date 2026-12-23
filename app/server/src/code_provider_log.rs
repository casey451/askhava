//! The log line a failed call to the code provider (Verify) leaves behind a homeowner page.
//!
//! She sees what a refused or wrong code shows, so nothing tells a stranger what happened (SEC-026).
//! Without a line here an outage looks like wrong codes to the operator too (R5, Hermes L-0306,
//! L-0367).
//! Requirements: SEC-008, SEC-026, PRIV-016, PRIV-031.

use axum::response::Response;
use laftly_portals::api::{HomeownerError, RequestError};

/// `page`, after logging once that the provider failed at `what`; no number, code or name is given.
pub(crate) fn provider_failed(what: &'static str, page: Response) -> Response {
    tracing::warn!(what, "the code provider failed");
    page
}

/// `page` for a sign-in that did not go through; only the provider's own failure is logged.
pub(crate) fn sign_in_page_after(error: HomeownerError, page: Response) -> Response {
    match error {
        HomeownerError::Verify => provider_failed("sign-in code check", page),
        HomeownerError::Refused | HomeownerError::Database => page,
    }
}

/// `page` for a data request's code that did not go through; only the provider's own failure is
/// logged.
pub(crate) fn data_code_page(error: RequestError, page: Response) -> Response {
    match error {
        RequestError::Verify => provider_failed("data code check", page),
        _ => page,
    }
}

#[cfg(test)]
mod tests {
    //! L-0306, L-0367: one line for the provider's failure, none for a wrong code, the same page.

    use std::io;
    use std::sync::{Arc, Mutex, PoisonError};

    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};
    use laftly_core::api::{DbMetrics, log_subscriber};
    use laftly_portals::api::{HomeownerError, RequestError};

    use super::{data_code_page, provider_failed, sign_in_page_after};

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

    /// The log lines `run` leaves; the page it gives back must be the one it was given.
    fn logged(run: impl FnOnce(Response) -> Response) -> String {
        let lines = Lines::default();
        let writer = lines.clone();
        let metrics = Arc::new(DbMetrics::new());
        let subscriber = log_subscriber(tracing::Level::INFO, move || writer.clone(), &metrics);
        let page = tracing::subscriber::with_default(subscriber, || {
            run(StatusCode::IM_A_TEAPOT.into_response())
        });
        assert_eq!(page.status(), StatusCode::IM_A_TEAPOT);
        let bytes = lines.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    #[test]
    fn only_the_providers_failure_is_logged() {
        let sent = logged(|page| provider_failed("data code send", page));
        let signed = logged(|page| sign_in_page_after(HomeownerError::Verify, page));
        let data = logged(|page| data_code_page(RequestError::Verify, page));
        for (text, what) in [
            (sent, "data code send"),
            (signed, "sign-in code check"),
            (data, "data code check"),
        ] {
            assert_eq!(
                text.matches("the code provider failed").count(),
                1,
                "{text}"
            );
            assert!(text.contains(what), "{text}");
        }
        let wrong = logged(|page| sign_in_page_after(HomeownerError::Refused, page));
        let dead = logged(|page| data_code_page(RequestError::WrongCode, page));
        assert_eq!(wrong + &dead, "");
    }
}
