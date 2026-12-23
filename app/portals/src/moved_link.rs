//! Sends her own browser on from a quote-page link that her address correction replaced.
//! Requirements: SEC-037, SEC-042, TXT-018. Decisions: D-7605.
//!
//! Correcting an address her links went to replaces them (`intake::api::replace_quote_links`), and
//! the page she is on has the dead one in its URL. [`follow_moved`] wraps the quote page's and the
//! pick flow's routes: when one answers 404, it asks `jobs::api::quote_token::moved_to` whether the
//! live link was made for this browser and, if so, answers a redirect to it. So the correction
//! itself, a second press, the back button and another open tab all land on her page, while the
//! stranger's browser keeps the bare 404. The token is never logged.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use laftly_core::api::{IdSecret, LinkToken};
use laftly_jobs::api::quote_token::{Browser, moved_to};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::session::csrf_token;

/// What [`follow_moved`] reads with; no secret (dev and `Ci`'s keyless routers), no redirect.
#[derive(Clone)]
pub(crate) struct MovedLinks {
    pub(crate) pool: PgPool,
    pub(crate) secret: Option<Arc<IdSecret>>,
}

/// The browser a page's forms came from: the SHA256 of its CSRF token (SEC-042, D-2661).
pub(crate) fn browser(csrf: &str) -> Browser {
    Sha256::digest(csrf.as_bytes()).into()
}

/// D-7605: turns the 404 of a replaced link into a redirect to the live one, for the browser it
/// was replaced in only. Any other answer passes through, and costs no read.
pub(crate) async fn follow_moved(
    State(links): State<MovedLinks>,
    jar: CookieJar,
    request: Request,
    next: Next,
) -> Response {
    let old = dead_token(request.uri().path());
    let response = next.run(request).await;
    if response.status() != StatusCode::NOT_FOUND {
        return response;
    }
    match live_link(&links, old, &jar).await {
        Ok(Some(token)) => Redirect::to(&format!("/q/{}", token.as_str())).into_response(),
        Ok(None) => response,
        Err(status) => status.into_response(),
    }
}

/// The token in `/q/{token}` and its sub-routes.
fn dead_token(path: &str) -> Option<LinkToken> {
    let raw = path.strip_prefix("/q/")?.split('/').next()?;
    LinkToken::parse(raw).ok()
}

/// The live link made for the browser of `jar`. A failed read is not "no link": it is logged and
/// answered as the quote page answers one of its own, so she can try again (D-7412).
async fn live_link(
    links: &MovedLinks,
    old: Option<LinkToken>,
    jar: &CookieJar,
) -> Result<Option<LinkToken>, StatusCode> {
    let (Some(secret), Some(old), Some(csrf)) = (links.secret.as_ref(), old, csrf_token(jar))
    else {
        return Ok(None);
    };
    let failed = |err: &dyn std::fmt::Display| {
        tracing::warn!(error = %err, "replaced quote link not followed");
        StatusCode::INTERNAL_SERVER_ERROR
    };
    let mut db = links.pool.acquire().await.map_err(|err| failed(&err))?;
    moved_to(&mut db, secret, &old, &browser(&csrf))
        .await
        .map_err(|err| failed(&err))
}
