//! Shows just the refused form when the business dashboard cannot load.
//!
//! Requirements: CARD-022, BIZ-052, A11Y-030, SEC-009.

use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use laftly_businesses::api::OpenCardsTimes;
use laftly_portals::api::{HomeExtras, InboxSwitch, YourNumbers, business_home_page_with};

use super::{Refused, failed};

/// Keep the submitted values and the reason for refusal. The template hides
/// unrelated forms and all dashboard data, so no placeholder is shown as fact.
pub(super) fn render(times: &[String], refused: Refused<'_>, csrf: &str) -> Response {
    tracing::warn!("business dashboard unavailable after form refusal");
    let extras = HomeExtras {
        retry_only: Some(times),
        google: refused.map(|(f, _)| f.google.as_str()),
        yelp: refused.map(|(f, _)| f.yelp.as_str()),
        refused: refused.map(|(_, r)| r),
        ..HomeExtras::default()
    };
    let page = business_home_page_with(
        &YourNumbers::default(),
        (OpenCardsTimes::DEFAULT, refused.is_none()),
        (&[], &InboxSwitch::default()),
        &extras,
        csrf,
    );
    match page {
        Ok(html) => (StatusCode::UNPROCESSABLE_ENTITY, Html(html)).into_response(),
        Err(_) => failed("correction form"),
    }
}
