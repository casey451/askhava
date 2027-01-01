//! Three reads of `quotes` make the same statements however many rows they cover (L-2925, L-3010,
//! L-3063): the sent count, a business's open cards and a late card. Counted with `DbMetrics`, as
//! `home_numbers_queries.rs` does. Fake IDs, codes and words only.

use std::io;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_catalog::api::load_embedded;
use laftly_core::api::{DbMetrics, Settings, app_pool, log_subscriber};
use laftly_quotes::api::{OpenCardFacts, late_cards, open_cards, sent_count};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tracing::Level;
use tracing::subscriber::DefaultGuard;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// The set clock, plus `mins`.
fn at(mins: i64) -> Timestamp {
    let noon: Timestamp = "2026-11-02T19:00:00Z".parse().expect("time");
    noon + SignedDuration::from_mins(mins)
}

/// A pool of one on this test's own database, its statements counted.
async fn metered(test_pool: &PgPool) -> (PgPool, Arc<DbMetrics>, DefaultGuard) {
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
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", url.as_str()),
        ("LAFTLY_DB_POOL_MAX", "1"),
    ];
    let pairs = pairs.map(|(k, v)| (k.to_owned(), v.to_owned()));
    let pool = app_pool(&Settings::from_pairs(pairs).expect("settings")).expect("app pool");
    let metrics = Arc::new(DbMetrics::new());
    let guard = tracing::subscriber::set_default(log_subscriber(Level::INFO, io::sink, &metrics));
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .expect("warm-up");
    tracing::callsite::rebuild_interest_cache();
    (pool, metrics, guard)
}

/// Job `n` in `status` with its card of `trade` in `town`, sent at `sent`.
async fn job(db: &mut PgConnection, n: u128, (status, trade): (&str, &str), sent: Timestamp) {
    sqlx::query(
        "INSERT INTO jobs.job (id, status, created_at, status_at, timer_from) \
         VALUES ($1, $2, $3, $3, $3)",
    )
    .bind(id(n))
    .bind(status)
    .bind(sent.to_sqlx())
    .execute(&mut *db)
    .await
    .expect("job");
    sqlx::query(
        "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place, \
         photo_ids, category, candidates, emergency, recorded_at, sent_at) VALUES ($1, $1, \
         left(encode(sha256('Fake card.'), 'hex'), 32), 'Fake card.', 'Lake Havasu City', 'house', \
         '{}', $2, '{regular cleaning}', false, $3, $3)",
    )
    .bind(id(n))
    .bind(trade)
    .bind(sent.to_sqlx())
    .execute(&mut *db)
    .await
    .expect("shown card");
}

async fn card(db: &mut PgConnection, job: u128, business: u128, sent: Timestamp) {
    sqlx::query(
        "INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) \
         VALUES ($1, $2, false, $3)",
    )
    .bind(id(job))
    .bind(id(business))
    .bind(sent.to_sqlx())
    .execute(db)
    .await
    .expect("card");
}

/// CARD-019, L-2925: `sent_count` makes 2 statements for 1 holder and for 40.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2925_sent_count_makes_two_statements(test_pool: PgPool) {
    let mut db = test_pool.acquire().await.expect("db");
    let (pool, metrics, _guard) = metered(&test_pool).await;
    let mut counted = pool.acquire().await.expect("counted");
    for holders in [1_u128, 40] {
        for n in 1..=holders {
            card(&mut db, holders, n, at(0)).await;
        }
        let before = metrics.snapshot().statements;
        assert_eq!(sent_count(&mut counted, id(holders)).await, Ok(0));
        assert_eq!(metrics.snapshot().statements - before, 2, "{holders}");
    }
}

/// CARD-022, PICK-001, L-3010, L-3011, L-3016: 24 cards in two trades, some quoted, some over, some on
/// closed jobs and some another business's: `open_cards` lists the open ones, oldest first, and
/// makes no more statements than for 2 cards in the same trades.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3010_open_cards_make_the_same_statements_for_any_number(test_pool: PgPool) {
    let mut db = test_pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let trades = [
        ("house_cleaning", "House cleaning"),
        ("pest_control", "Pest control"),
    ];
    let mut want = Vec::new();
    for n in 1..=24_u32 {
        let (code, name) = trades[(n % 2) as usize];
        let (status, sent) = match n % 6 {
            1 => ("cancelled", at(-60)),
            2 => ("open", at(-24 * 60)),
            _ => ("open", at(-i64::from(n))),
        };
        job(&mut db, n.into(), (status, code), sent).await;
        card(&mut db, n.into(), if n % 6 == 3 { 2 } else { 1 }, sent).await;
        if n % 6 == 4 {
            sqlx::query(
                "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, \
                 confirm_on_site, notes, original, ai_read, confirmed, received_at) \
                 VALUES ($1, $2, 'firm', 100, false, '', '', false, true, now())",
            )
            .bind(id(n.into()))
            .bind(id(1))
            .execute(&mut *db)
            .await
            .expect("quote");
        }
        if matches!(n % 6, 0 | 5) {
            want.push(OpenCardFacts {
                job: id(n.into()),
                trade: name.to_owned(),
                town: "Lake Havasu City".to_owned(),
                ends: sent + SignedDuration::from_hours(24),
            });
        }
    }
    for (n, trade) in [(101, trades[0]), (102, trades[1])] {
        job(&mut db, n, ("open", trade.0), at(0)).await;
        card(&mut db, n, 3, at(0)).await;
    }
    want.sort_by_key(|c| c.ends);
    assert_eq!(want.len(), 8);
    let (pool, metrics, _guard) = metered(&test_pool).await;
    let mut counted = pool.acquire().await.expect("counted");
    let start = metrics.snapshot().statements;
    assert_eq!(open_cards(&mut counted, id(1), at(0)).await, Ok(want));
    let many = metrics.snapshot().statements - start;
    let two = open_cards(&mut counted, id(3), at(0)).await.expect("two");
    assert_eq!(two.len(), 2);
    let few = metrics.snapshot().statements - start - many;
    assert_eq!(many, few, "8 open cards of 20 and 2 of 2");
    assert_eq!(open_cards(&mut counted, id(9), at(0)).await, Ok(vec![]));
}

/// `n` active businesses from ID `from`, welcomed, serving the town and ticking regular cleaning.
async fn neighbours(db: &mut PgConnection, from: u128, n: u128) {
    for b in from..from + n {
        for sql in [
            "INSERT INTO businesses.business (id, status, created_at, status_changed_at) \
             VALUES ($1, 'active', now(), now())",
            "INSERT INTO businesses.town (business_id, town) VALUES ($1, 'lake_havasu_city')",
            "INSERT INTO businesses.job_type_choice (business_id, category, job_type) \
             VALUES ($1, 'house_cleaning', 'regular cleaning')",
            "INSERT INTO businesses.welcome (business_id, requested_at, sent_at) \
             VALUES ($1, now(), now())",
        ] {
            sqlx::query(sql)
                .bind(id(b))
                .execute(&mut *db)
                .await
                .expect(sql);
        }
    }
}

/// CARD-018, L-3063: a late-card run for one business makes the same statements whether 1 or 25
/// other businesses serve the town.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3063_a_late_card_reads_no_other_business(test_pool: PgPool) {
    let mut db = test_pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    job(&mut db, 1, ("open", "house_cleaning"), at(0)).await;
    neighbours(&mut db, 500, 2).await;
    let (pool, metrics, _guard) = metered(&test_pool).await;
    let mut counted = pool.acquire().await.expect("counted");
    let mut made = Vec::new();
    for more in [24, 0] {
        let before = metrics.snapshot().statements;
        // No license record or city-list name: the run reads everything and sends nothing.
        assert_eq!(late_cards(&mut counted, id(500), at(0)).await, Ok(vec![]));
        made.push(metrics.snapshot().statements - before);
        neighbours(&mut db, 600, more).await;
    }
    assert!(made[0] > 10, "the run reads the business: {made:?}");
    assert_eq!(made[0], made[1], "1 other business, then 25");
}
