//! T963, D-6333: A11Y-018, WEB-007, J4 step 2. Served site suspension banner; fake data only.

use askhava_catalog::api::load_embedded;
use askhava_ops::api::{BannerBy, clear_banner, show_banner};
use askhava_site::api::{SitePages, page_routes};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

const WORDS: &str = "Texting is temporarily unavailable. You can still use the chat on this site and your quote page.";
const OWNER: Uuid = Uuid::from_u128(0x963);

/// Read the real public route through the site's router.
async fn page(pool: &PgPool) -> String {
    let request = Request::get("/business")
        .body(Body::empty())
        .expect("request");
    let response = page_routes(pool.clone(), SitePages::default())
        .oneshot(request)
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 1 << 21).await.expect("body");
    String::from_utf8(body.to_vec()).expect("utf8")
}

/// Assert the status role and unchanged label and copy on the banner itself.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a11y_018_served_banner_has_status_role_and_unchanged_copy(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let now = "2026-11-30T19:00:00Z".parse().expect("time");
    assert!(
        show_banner(&mut db, BannerBy::Owner(OWNER), now)
            .await
            .expect("show")
    );
    let html = page(&pool).await;
    let (opening, rest) = html
        .split_once("<section class=\"site-banner\"")
        .expect("banner")
        .1
        .split_once('>')
        .expect("tag");
    assert!(
        opening.split_whitespace().any(|a| a == "role=\"status\""),
        "role on banner"
    );
    assert!(opening.contains("aria-label=\"Site status\""));
    let contents = rest.split_once("</section>").expect("closing tag").0;
    assert_eq!(contents.trim(), format!("<p>{WORDS}</p>"));
    assert_eq!(html.matches("class=\"site-banner\"").count(), 1);
}

/// Default and cleared state serve the same page with no banner or banner copy.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a11y_018_banner_absent_before_show_and_after_clear(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let now = "2026-11-30T19:00:00Z".parse().expect("time");
    let later = "2026-11-30T19:01:00Z".parse().expect("time");
    let before = page(&pool).await;
    assert!(!before.contains("class=\"site-banner\""));
    assert!(!before.contains(WORDS));
    assert!(
        show_banner(&mut db, BannerBy::Owner(OWNER), now)
            .await
            .expect("show")
    );
    assert!(page(&pool).await.contains(WORDS));
    assert!(clear_banner(&mut db, OWNER, later).await.expect("clear"));
    let after = page(&pool).await;
    assert!(!after.contains("class=\"site-banner\""));
    assert!(!after.contains(WORDS));
}
