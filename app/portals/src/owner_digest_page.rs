//! The owner's digest page: the last week in counts, flags and requests due soon.
//!
//! It is a rolling view, not a copy of the weekly email. Opening it marks the newest digest as
//! read, so the reminder stops; only a successful visit from the site itself does that.
//! Never break: the words of a problem report are read only under the owner's session, and no
//! contact detail is shown. Anyone else gets the owner door's 401 and nothing more.
//! Requirements: OPS-030, OPS-033, PRIV-006, PRIV-028, SEC-005.

use std::sync::Arc;

use askama::Template;
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::from_fn;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum_extra::extract::CookieJar;
use jiff::Timestamp;
use laftly_core::api::{Clock, arizona_time};
use laftly_ops::api::{digest_opened, latest_digest};
use laftly_privacy::api::{OwnerSessionProof, SessionMint};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::digest_flags::{
    DigestInputs, DigestLine, OWNER_DIGEST_ROUTE, OwnerDigestView, OwnerFlags, owner_digest_view,
};
use crate::owner_auth::owner_principal;
use crate::owner_step_up_page::owner_signed_out;
use crate::security::no_store;
use crate::session::current_session;

/// The page's state: the pool, the clock, the session mint and the digest's settings.
#[derive(Clone)]
struct DigestRoute {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    mint: Option<&'static SessionMint>,
    inputs: DigestInputs<'static>,
}

/// One digest item as shown: its label, its count (or "not tracked yet") and its references.
struct ShownLine {
    item: &'static str,
    count: String,
    refs: String,
}

#[derive(Template)]
#[template(path = "owner_digest.html")]
struct DigestPage {
    week: String,
    lines: Vec<ShownLine>,
    flags: Vec<String>,
    due_soon: Vec<String>,
    problems: Vec<(i64, String)>,
}

/// OPS-030, OPS-033, SEC-005: the digest page's route behind the owner session and `no-store`;
/// `mint` is the process's session mint, without which no PROBLEM words are read or shown;
/// `inputs` are the flag settings and the test restore's audit actions.
pub fn owner_digest_routes(
    pool: PgPool,
    clock: Arc<dyn Clock>,
    mint: Option<&'static SessionMint>,
    inputs: DigestInputs<'static>,
) -> Router {
    let state = DigestRoute {
        pool,
        clock,
        mint,
        inputs,
    };
    Router::new()
        .route(OWNER_DIGEST_ROUTE, get(show))
        .with_state(state)
        .layer(from_fn(no_store))
}

fn failed() -> Response {
    tracing::warn!("owner digest failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// SEC-005, SEC-006, PRIV-006: `Ok(Some(proof))` for the live owner (`Ok(None)` without a mint),
/// `Err` with the owner door's 401 for anyone else.
async fn owner_proof(
    route: &DigestRoute,
    db: &mut PgConnection,
    jar: &CookieJar,
    now: Timestamp,
) -> Result<Option<OwnerSessionProof>, Box<Response>> {
    match owner_principal(db, jar, now).await {
        Ok(Some(_)) => {}
        Ok(None) => return Err(Box::new(owner_signed_out())),
        Err(_) => return Err(Box::new(failed())),
    }
    let Some(mint) = route.mint else {
        return Ok(None);
    };
    let session = current_session(db, jar, now)
        .await
        .map_err(|_| Box::new(failed()))?;
    match session.and_then(|s| s.owner_proof(mint)) {
        Some(proof) => Ok(Some(proof)),
        None => Err(Box::new(owner_signed_out())),
    }
}

/// OPS-033: only positive same-origin GET metadata with no speculative intent.
fn may_acknowledge(method: &Method, headers: &HeaderMap) -> bool {
    let mut sites = headers.get_all("sec-fetch-site").iter();
    *method == Method::GET
        && sites.next().is_some_and(|site| site == "same-origin")
        && sites.next().is_none()
        && !["sec-purpose", "purpose", "x-purpose", "x-moz"]
            .iter()
            .any(|name| headers.contains_key(*name))
}

/// `GET` [`OWNER_DIGEST_ROUTE`] (OPS-030, OPS-033): the rolling owner view.
async fn show(
    State(route): State<DigestRoute>,
    jar: CookieJar,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let now = route.clock.now();
    let Ok(mut db) = route.pool.acquire().await else {
        return failed();
    };
    let proof = match owner_proof(&route, &mut db, &jar, now).await {
        Ok(proof) => proof,
        Err(refused) => return *refused,
    };
    let captured = if may_acknowledge(&method, &headers) {
        let Ok(latest) = latest_digest(&mut db).await else {
            return failed();
        };
        latest.map(|row| row.id)
    } else {
        None
    };
    let Ok(view) = owner_digest_view(&mut db, proof.as_ref(), now, &route.inputs).await else {
        return failed();
    };
    finish_render(&mut db, captured, now, page(view).render()).await
}

/// OPS-030, OPS-033: acknowledge only the captured ID, and only after rendering succeeds.
async fn finish_render(
    db: &mut PgConnection,
    captured: Option<Uuid>,
    now: Timestamp,
    rendered: Result<String, askama::Error>,
) -> Response {
    let Ok(html) = rendered else {
        return failed();
    };
    if let Some(id) = captured
        && digest_opened(db, id, now).await.is_err()
    {
        return failed();
    }
    Html(html).into_response()
}

/// OPS-030: the view as the page's lines; counts, job numbers and code names only.
fn page(view: OwnerDigestView) -> DigestPage {
    let day = |t: Timestamp| arizona_time(t).date().to_string();
    DigestPage {
        week: format!("{} to {}", day(view.digest.from), day(view.digest.to)),
        lines: view.digest.lines.into_iter().map(shown).collect(),
        flags: flag_lines(view.flags),
        due_soon: view.due_soon,
        problems: view
            .problem_words
            .into_iter()
            .map(|p| (p.number, p.words))
            .collect(),
    }
}

fn shown(line: DigestLine) -> ShownLine {
    ShownLine {
        item: line.item,
        count: line
            .count
            .map_or_else(|| "not tracked yet".to_owned(), |n| n.to_string()),
        refs: line.refs.join(", "),
    }
}

/// A count in tenths, as `4.5`.
fn tenths(n: i64) -> String {
    format!("{}.{}", n / 10, n % 10)
}

/// OPS-027, OPS-031, OPS-034: one plain line per flag; none acts on anything.
fn flag_lines(flags: OwnerFlags) -> Vec<String> {
    let mut out = Vec::new();
    for c in flags.crowded {
        let per_win = c.quotes_per_win_tenths.map_or_else(
            || "no jobs won yet".to_owned(),
            |q| format!("{} quotes for each job won", tenths(q)),
        );
        let median = tenths(i64::from(c.median_tenths));
        out.push(format!(
            "{} looks crowded: {} active businesses, {median} quotes per job and {per_win}",
            c.trade, c.active
        ));
    }
    for trade in flags.no_or_other {
        out.push(format!("Many {trade} jobs end with NO or OTHER."));
    }
    for (business, picks) in flags.lapsed {
        out.push(format!("Business {business} let {picks} picks lapse."));
    }
    for review in flags.edges {
        out.push(format!(
            "Business {} priced {} quotes just below a fee step. We could check {} of its last {} quotes.",
            review.business, review.near, review.known, review.total
        ));
    }
    for n in flags.repeat_requests {
        out.push(format!("A homeowner made {n} requests with no pick."));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{finish_render, flag_lines, tenths};
    use crate::digest_flags::{CrowdedTrade, OwnerFlags};
    use axum::http::StatusCode;
    use jiff::{SignedDuration, Timestamp};
    use laftly_ops::api::{digest_sent, latest_digest};
    use sqlx::PgPool;

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn render_failure_and_new_digest_during_render(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let now = Timestamp::now();
        let first = digest_sent(&mut db, now - SignedDuration::from_hours(1))
            .await
            .expect("first");
        let captured = latest_digest(&mut db)
            .await
            .expect("read")
            .map(|row| row.id);
        assert_eq!(captured, Some(first));
        let failure = askama::Error::Custom(Box::new(std::io::Error::other("fake render failure")));
        assert_eq!(
            finish_render(&mut db, captured, now, Err(failure))
                .await
                .status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            latest_digest(&mut db)
                .await
                .expect("read")
                .expect("row")
                .opened_at,
            None
        );
        let newer = digest_sent(&mut db, now).await.expect("newer");
        assert_eq!(
            finish_render(&mut db, captured, now, Ok("fake rendered page".to_owned()))
                .await
                .status(),
            StatusCode::OK
        );
        let row = latest_digest(&mut db).await.expect("read").expect("row");
        assert_eq!((row.id, row.opened_at), (newer, None));
        assert!(
            !laftly_ops::api::digest_opened(&mut db, first, now)
                .await
                .expect("first already opened")
        );
    }

    /// OPS-033: overdue and upcoming help share the same section.
    /// The existing four-day cutoff is exclusive, down to the minute shown.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn overdue_help_is_named_in_the_rendered_digest(pool: PgPool) {
        use super::{DigestInputs, owner_digest_view, page};
        use askama::Template;
        use laftly_core::api::OwnerFlagLimits;
        use laftly_ops::api::{Asker, HelpLimits, open_help_request};
        use sqlx::types::Uuid;

        let mut db = pool.acquire().await.expect("db");
        let now: Timestamp = "2026-11-02T19:00:00Z".parse().expect("Arizona noon");
        let day = SignedDuration::from_hours(24);
        let limit = now + SignedDuration::from_hours(96);
        let minute = SignedDuration::from_mins(1);
        for due in [now - day, now, limit - minute, limit, limit + minute] {
            let help = (Uuid::new_v4(), now - day - day, due);
            open_help_request(&mut db, Asker::Email, help, HelpLimits::default())
                .await
                .expect("open help request");
        }
        let inputs = DigestInputs {
            limits: OwnerFlagLimits::default(),
            restore_actions: ["fake.passed", "fake.failed"],
        };
        let view = owner_digest_view(&mut db, None, now, &inputs)
            .await
            .expect("digest");
        let html = page(view).render().expect("page");
        let (_, section) = html.split_once(r#"<ul id="due-soon">"#).expect("help");
        let (items, _) = section.split_once("</ul>").expect("end of help");
        assert_eq!(items.matches("<li>").count(), 3);
        for due in [
            "Sun Nov 1, 12:00 PM",
            "Mon Nov 2, 12:00 PM",
            "Fri Nov 6, 11:59 AM",
        ] {
            assert!(items.contains(due), "{items}");
        }
        assert!(html.contains("<h2>Overdue or due in the next 4 days</h2>"));
    }

    #[test]
    fn flags_read_as_plain_lines() {
        let flags = OwnerFlags {
            crowded: vec![CrowdedTrade {
                trade: "sample-trade".to_owned(),
                active: 6,
                median_tenths: 45,
                quotes_per_win_tenths: None,
            }],
            no_or_other: vec!["other-trade".to_owned()],
            edges: vec![laftly_picks::api::EdgeReview {
                business: sqlx::types::Uuid::nil(),
                near: 3,
                known: 8,
                total: 10,
            }],
            lapsed: Vec::new(),
            repeat_requests: vec![3],
        };
        let lines = flag_lines(flags);
        assert_eq!(lines.len(), 4);
        assert!(
            lines[2].contains("3 quotes just below a fee step. We could check 8 of its last 10")
        );
        assert!(lines[0].contains("4.5 quotes per job and no jobs won yet"));
        assert_eq!(lines[1], "Many other-trade jobs end with NO or OTHER.");
        assert_eq!(tenths(12), "1.2");
    }
}
