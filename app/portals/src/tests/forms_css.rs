//! Checks that the shared form stylesheet is served without a session.
//!
//! It must answer 200 as `text/css` and hold the rules that keep checkboxes and radios visible.
//! Requirements: A11Y-007, A11Y-009.

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use laftly_core::api::SystemClock;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use crate::feedback::{FORMS_CSS_ROUTE, feedback_routes};

/// A11Y-007, A11Y-009: no cookie, a pool that never connects, and the stylesheet still answers.
#[tokio::test]
async fn forms_css_is_served_without_a_session() {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://fake@127.0.0.1:1/none")
        .expect("a lazy pool");
    let app = feedback_routes(pool, Arc::new(SystemClock));
    let request = Request::get(FORMS_CSS_ROUTE)
        .body(Body::empty())
        .expect("request");
    let response = app.oneshot(request).await.expect("infallible");
    assert_eq!(response.status(), StatusCode::OK);
    let kind = response.headers()[header::CONTENT_TYPE]
        .to_str()
        .expect("ascii");
    assert!(kind.starts_with("text/css"), "content type {kind}");
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let css = String::from_utf8(body.to_vec()).expect("utf-8");
    assert!(css.contains("appearance:none"), "{css}");
    assert!(css.contains("#6e8077"), "{css}");
}
