//! PICK-021, PICK-034, PICK-053, FEE-003, FEE-004, FEE-007, FEE-031: the served Confirm page says
//! how the fee was set, for every kind of quote, and says nothing about it when that is unknown.
//!
//! Each case stores a quote, picks it through `picks::api::page_pick` and loads the page from the
//! Confirm route as the business's owner. The fee is always the one stored at the pick. A tiers
//! quote's package is TD-FEE-70's (`tier_pick_pages.rs`). Fake IDs and wording only.

use jiff::Timestamp;
use laftly_core::api::Guarded;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{JobStart, Opened, TextIn, begin_job, receive_text};
use laftly_jobs::api::{JobStatus, move_to, record_job_facts};
use laftly_ops::api::Actor;
use laftly_payments::api::{FeeMode, switch_fee_mode};
use laftly_picks::api::{PagePick, page_pick};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

#[path = "support/confirm_page.rs"]
mod confirm_page;
use confirm_page::confirm_page_served;

const BUSINESS: Uuid = Uuid::from_u128(0xbfee_0001);
const ON_SITE: &str = "The price gets set on site";
const REPAIR: (&str, &str) = ("plumbing_repair", "leak repair");
const CLEANING: (&str, &str) = ("house_cleaning", "regular cleaning");

fn now() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("time")
}

/// A job of category and type `kind` in Quotes ready, with no quote yet.
async fn job_ready(db: &mut PgConnection, kind: (&str, &str)) -> Uuid {
    let words = "sample request words for a test job";
    let text = TextIn {
        inbox_id: Uuid::new_v4(),
        contact: Uuid::new_v4(),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: now(),
    };
    let secret = SecretString::from("test-only-id-secret-not-a-real-key-fee");
    let handled = receive_text(db, &secret, &text, Settings::default()).await;
    let start = JobStart {
        conversation: handled.expect("open").conversation.expect("request"),
        words,
        emergency: false,
        trade: "plumbing",
        at: now(),
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    record_job_facts(db, job, kind.0, &[kind.1.to_owned()])
        .await
        .expect("job facts");
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, now(), Actor::System).await;
        assert!(matches!(moved, Ok(Guarded::Applied(()))), "move");
    }
    job
}

/// A pick waiting for Confirm, of [`BUSINESS`]'s confirmed quote with `price` (its `format` and
/// price columns, then their values) on a job of category and type `kind`.
async fn picked(pool: &PgPool, kind: (&str, &str), price: (&str, &str)) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let job = job_ready(&mut db, kind).await;
    let sql = format!(
        "INSERT INTO quotes.quote (job_id, business_id, {}, confirm_on_site, notes, original, \
         ai_read, confirmed, received_at) \
         VALUES ('{job}', '{BUSINESS}', {}, false, '', 'Sample wording', false, true, now())",
        price.0, price.1
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .execute(&mut *db)
        .await
        .expect("quote");
    let made = page_pick(&mut db, (job, false), 1, Actor::System, now()).await;
    let PagePick::Picked(pick) = made.expect("pick") else {
        panic!("no pick");
    };
    pick
}

/// The text of the page's fee line.
fn fee_line(page: &str) -> &str {
    let line = page.split("<li id=\"fee-line\">").nth(1).expect("fee line");
    line.split("</li>").next().expect("its end")
}

/// The fee line the served page shows for a pick of a quote with `price`.
async fn shown(pool: &PgPool, kind: (&str, &str), price: (&str, &str)) -> String {
    let pick = picked(pool, kind, price).await;
    let page = confirm_page_served(pool, (BUSINESS, pick), now()).await;
    assert!(!page.contains("id=\"package-line\""), "no package chosen");
    fee_line(&page).to_owned()
}

/// PICK-021: a firm price is named as the reason for the fee, never as a price set on site.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_firm_price_is_the_reason_for_the_fee(pool: PgPool) {
    let line = shown(&pool, REPAIR, ("format, amount_cents", "'firm', 80000")).await;
    assert_eq!(
        line,
        "Introduction fee by job size: $75. Your $800.00 quote makes this a medium job."
    );
}

/// PICK-021, FEE-003: an estimate's fee comes from the midpoint of its range.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_estimate_shows_its_midpoint(pool: PgPool) {
    let range = ("format, low_cents, high_cents", "'range', 60000, 90000");
    assert_eq!(
        shown(&pool, REPAIR, range).await,
        "Introduction fee by job size: $75. The fee basis from your quote is $750.00. \
         That is from $500.00 to $1,500.00, so this is a medium job."
    );
}

/// PICK-021, FEE-004: a visit fee with the price set on site keeps the on-site sentence.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_on_site_price_names_the_usual_visit_fee(pool: PgPool) {
    let visit = ("format, amount_cents", "'diagnostic_visit', 9500");
    assert_eq!(
        shown(&pool, REPAIR, visit).await,
        "Introduction fee by job size: $25. The price gets set on site, so the fee goes by this \
         trade's usual visit fee: the small job."
    );
}

/// PICK-034, REC-002: a $125-a-month service shows the 4 months it counts as.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_monthly_price_shows_its_four_months(pool: PgPool) {
    let monthly = ("format, amount_cents, period", "'monthly', 12500, 'month'");
    assert_eq!(
        shown(&pool, CLEANING, monthly).await,
        "Introduction fee by job size: $75. Fee $75 (ongoing services count as 4 months: \
         $125 x 4 = $500)."
    );
}

/// PICK-034, FEE-039, REC-011: $160 a visit every week is over the cap, and the line says so.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_capped_weekly_visit_price_says_it_is_capped(pool: PgPool) {
    let weekly = (
        "format, amount_cents, period, visit_schedule",
        "'monthly', 16000, 'visit', 'weekly'",
    );
    assert_eq!(
        shown(&pool, CLEANING, weekly).await,
        "Introduction fee by job size: $75. Fee $75 (ongoing services count as 4 months, \
         capped at $75)."
    );
}

/// FEE-007: a flat fee is set by job type, not by the quote, so the page gives no reason.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_flat_fee_gives_no_reason(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    switch_fee_mode(&mut db, Uuid::new_v4(), FeeMode::Flat)
        .await
        .expect("flat fees");
    drop(db);
    let line = shown(&pool, REPAIR, ("format, amount_cents", "'firm', 80000")).await;
    assert_eq!(line, "Introduction fee by job size: $25.");
}

/// PICK-021, FEE-005: when the quote read back gives another fee than the one stored at the pick,
/// the stored fee shows with no guessed reason.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unknown_reason_is_left_out(pool: PgPool) {
    let pick = picked(&pool, REPAIR, ("format, amount_cents", "'firm', 80000")).await;
    sqlx::query("UPDATE quotes.quote SET amount_cents = 200000")
        .execute(&pool)
        .await
        .expect("another price");
    let page = confirm_page_served(&pool, (BUSINESS, pick), now()).await;
    assert_eq!(fee_line(&page), "Introduction fee by job size: $75.");
    assert!(page.contains("Confirm and pay $75"), "{page}");
    assert!(!page.contains(ON_SITE), "{page}");
}
