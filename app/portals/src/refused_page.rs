//! The status a form page is shown again with after a refused send.
//!
//! A refused form is not a success, so it never answers 200.
//! Requirements: A11Y-018.

use axum::http::StatusCode;
use axum::response::Response;

/// The drawn page of a refused send: a 422, or still the error it is when the page could not be
/// drawn, which must not read as the sender's mistake.
pub(crate) fn refused(mut page: Response) -> Response {
    if page.status().is_success() {
        *page.status_mut() = StatusCode::UNPROCESSABLE_ENTITY;
    }
    page
}

#[cfg(test)]
mod tests {
    //! A refusal is a 422, and a page that failed to draw keeps its 500.

    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    use super::refused;

    #[test]
    fn a_refused_send_is_422_and_a_failed_page_stays_500() {
        let shown = refused("page".into_response());
        assert_eq!(shown.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let failed = refused(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
