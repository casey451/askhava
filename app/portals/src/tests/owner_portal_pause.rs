//! Checks trade ordering and missing or paused switches on the owner home page.
//! Requirements: OPS-003.

use jiff::Timestamp;
use laftly_catalog::api::{category, category_list, load_embedded};
use laftly_ops::api::{Actor, Switch, set_switch};
use sqlx::PgPool;

use super::owner_home_page;

/// Trade codes on the pause list, in page order.
fn pause_targets(page: &str) -> Vec<String> {
    let mut codes = Vec::new();
    let needle =
        "name=\"change\" value=\"pause_trade\"><input type=\"hidden\" name=\"target\" value=\"";
    let mut rest = page;
    while let Some(at) = rest.find(needle) {
        rest = &rest[at + needle.len()..];
        let end = rest.find('"').expect("target end");
        codes.push(rest[..end].to_owned());
        rest = &rest[end..];
    }
    codes
}

/// OPS-003: the home page lists enabled trades in code order, shows a never-set trade
/// switch as running, and shows a paused trade as paused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn owner_home_pause_rows_keep_enabled_order_and_switch_states(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let list = category_list(&mut db).await.expect("list");
    let enabled: Vec<_> = list.categories.into_iter().filter(|c| c.enabled).collect();
    let plumbing = category(&mut db, "plumbing_repair")
        .await
        .expect("plumbing")
        .expect("stored");
    set_switch(
        &mut db,
        Switch::Trade(plumbing.id),
        true,
        Actor::Owner(plumbing.id),
    )
    .await
    .expect("pause plumbing");
    let now: Timestamp = "2026-11-10T17:15:00Z".parse().expect("time");
    let page = owner_home_page(&mut db, "fake-csrf", 4, now)
        .await
        .expect("page");
    let want: Vec<String> = enabled.iter().map(|c| c.code.clone()).collect();
    assert_eq!(pause_targets(&page), want);
    assert!(page.contains("Plumbing repair is paused."));
    assert!(page.contains("Heating and cooling repair is running."));
    assert!(!page.contains("Junk removal is paused."));
    assert!(!page.contains("Junk removal is running."));
}
