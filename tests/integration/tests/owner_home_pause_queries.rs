//! The owner home reads every enabled trade pause in a fixed number of statements (OPS-003, L-0467).
//!
//! On PostgreSQL: `owner_home_page` lists switched-on trades in code order, treats a trade switch
//! never set as running, and shows a paused trade as paused. The statement count of that render
//! stays the same when many trades are on and when only two are on. Fake data only.

use std::io;
use std::sync::Arc;

use askhava_catalog::api::{
    CategoryListing, category, category_list, load_embedded, set_category_enabled,
};
use askhava_core::api::{DbMetrics, DbSnapshot, Settings, app_pool, log_subscriber};
use askhava_ops::api::{Actor, Switch, set_switch};
use askhava_portals::api::owner_home_page;
use jiff::Timestamp;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tracing::Level;
use tracing::subscriber::DefaultGuard;

/// A fixed instant for the home page.
fn at() -> Timestamp {
    "2026-11-10T17:15:00Z".parse().expect("timestamp")
}

/// Settings over this test's own database, with a pool of 1 so statement counts stay serial.
async fn own_settings(test_pool: &PgPool) -> Settings {
    let name: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(test_pool)
        .await
        .expect("current database");
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL is set for database tests");
    let (path, query) = base.split_once('?').unwrap_or((&base, ""));
    let (server, _) = path
        .rsplit_once('/')
        .expect("DATABASE_URL names a database");
    let sep = if query.is_empty() { "" } else { "?" };
    let url = format!("{server}/{name}{sep}{query}");
    let pairs = [
        ("ASKHAVA_APP_ENV", "dev"),
        ("ASKHAVA_DATABASE_URL", url.as_str()),
        ("ASKHAVA_DB_POOL_MAX", "1"),
    ];
    Settings::from_pairs(pairs.map(|(k, v)| (k.to_owned(), v.to_owned()))).expect("settings")
}

/// The app pool with the metrics layer installed for this thread.
async fn metered(settings: &Settings) -> (PgPool, Arc<DbMetrics>, DefaultGuard) {
    let pool = app_pool(settings).expect("app pool");
    let metrics = Arc::new(DbMetrics::new());
    let subscriber = log_subscriber(Level::INFO, io::sink, &metrics);
    let guard = tracing::subscriber::set_default(subscriber);
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .expect("warm-up");
    tracing::callsite::rebuild_interest_cache();
    (pool, metrics, guard)
}

/// Statements executed between two snapshots.
fn moved(before: &DbSnapshot, after: &DbSnapshot) -> u64 {
    after.statements - before.statements
}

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

/// The first letter upper case, matching the pause list.
fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Renders the owner home and returns the page plus the statements it ran.
async fn home_statements(db: &mut PgConnection, metrics: &DbMetrics) -> (String, u64) {
    let before = metrics.snapshot();
    let page = owner_home_page(db, "fake-csrf", 4, at())
        .await
        .expect("page");
    (page, moved(&before, &metrics.snapshot()))
}

/// Switches off every enabled trade except plumbing and heating repair.
async fn leave_two_trades(db: &mut PgConnection, enabled: &[CategoryListing], owner: Uuid) {
    for listing in enabled
        .iter()
        .filter(|c| c.code != "plumbing_repair" && c.code != "hvac_repair")
    {
        set_category_enabled(db, &listing.code, false, Actor::Owner(owner))
            .await
            .expect("switch off");
    }
}

/// Checks enabled-trade order, a paused trade and a trade switch never set.
fn assert_pause_page(page: &str, enabled: &[CategoryListing]) {
    let want: Vec<String> = enabled.iter().map(|c| c.code.clone()).collect();
    assert_eq!(
        pause_targets(page),
        want,
        "enabled trades stay in code order"
    );
    assert!(
        page.contains("Plumbing repair is paused."),
        "a paused trade reads paused"
    );
    let running = enabled
        .iter()
        .find(|c| c.code != "plumbing_repair")
        .expect("another enabled trade");
    let running_line = format!("{} is running.", capitalize(&running.name));
    assert!(
        page.contains(&running_line),
        "a trade switch never set reads running: {running_line}"
    );
}

/// OPS-003, L-0467: the home page keeps enabled-trade order, missing-switch false and paused
/// states, and its statement count does not grow with the number of enabled trades.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn owner_home_pause_rows_keep_order_and_a_stable_query_count(pool: PgPool) {
    let settings = own_settings(&pool).await;
    let (metered, metrics, _guard) = metered(&settings).await;
    let mut db = metered.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let list = category_list(&mut db).await.expect("list");
    let enabled: Vec<_> = list
        .categories
        .iter()
        .filter(|c| c.enabled)
        .cloned()
        .collect();
    assert!(
        enabled.len() > 2,
        "the compiled-in catalog switches on more than two trades"
    );
    let paused = category(&mut db, "plumbing_repair")
        .await
        .expect("plumbing")
        .expect("stored");
    set_switch(
        &mut db,
        Switch::Trade(paused.id),
        true,
        Actor::Owner(paused.id),
    )
    .await
    .expect("pause plumbing");
    let (page, many) = home_statements(&mut db, &metrics).await;
    assert_pause_page(&page, &enabled);
    leave_two_trades(&mut db, &enabled, paused.id).await;
    let (few_page, few) = home_statements(&mut db, &metrics).await;
    assert_eq!(
        pause_targets(&few_page),
        ["hvac_repair".to_owned(), "plumbing_repair".to_owned()],
        "two remaining trades stay in code order"
    );
    assert_eq!(
        many, few,
        "home-page statements stay constant as enabled trades change ({many} vs {few})"
    );
}
