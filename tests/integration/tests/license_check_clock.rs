//! A ROC check's `checked_at` follows the caller's clock (CARD-015, LIC-007, D-7021).
//!
//! Proves, as the app role, that a check recorded by `check_license_at` and a live lookup recorded
//! by `lookup_at_pick` at a clock 25 hours ahead of real time are fresh for `roc_check_allows_card`
//! at that clock; that a check at a clock behind real time keeps database time; and that a check
//! on database time (`check_license`) is not fresh 25 hours ahead (the 24-hour rule is unchanged).
//! All numbers are fake.

use std::sync::atomic::{AtomicUsize, Ordering};

use jiff::civil::date;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, LicenseSource};
use laftly_integration::set_app_role;
use laftly_licensing::api::{
    Freshness, LookupOutcome, check_license, check_license_at, import_roc_list, lookup_at_pick,
    roc_check_allows_card,
};
use sqlx::PgPool;
use sqlx::pool::PoolConnection;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;

const BUSINESS: Uuid = Uuid::from_u128(0x7e57_0709_0001);
const NUMBER: &str = "ROC970901";
const LIST: &str = "license_number,class,status,issued_on\nROC970901,R-37,Active,2015-06-30\n";
const ACTIVE: &str = "license_number,class,status,issued_on\n{number},R-37,Active,2015-06-30\n";

/// A fake license source answering every lookup Active.
struct Fake {
    calls: AtomicUsize,
}

impl LicenseSource for Fake {
    async fn fetch_daily_list(&self, _list: &str) -> Result<Vec<u8>, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn lookup_license(&self, number: &str) -> Result<Vec<u8>, AdapterError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(ACTIVE.replace("{number}", number).into_bytes())
    }
}

async fn app(pool: &PgPool) -> PoolConnection<sqlx::Postgres> {
    let mut conn = pool.acquire().await.expect("connection");
    set_app_role(&mut conn).await.expect("SET ROLE laftly_app");
    conn
}

/// Confirm's 24-hour freshness at `clock`; the list date is left out so only `checked_at` counts.
async fn fresh_at(conn: &mut sqlx::PgConnection, clock: Timestamp) -> bool {
    let fresh = Freshness {
        checked_since: clock - SignedDuration::from_hours(24),
        listed_since: date(2000, 1, 1),
    };
    roc_check_allows_card(conn, BUSINESS, NUMBER, fresh)
        .await
        .expect("card check")
}

async fn with_list(pool: &PgPool) -> PoolConnection<sqlx::Postgres> {
    let mut conn = app(pool).await;
    import_roc_list(&mut conn, date(2026, 12, 9), LIST)
        .await
        .expect("import");
    conn
}

fn ahead() -> Timestamp {
    Timestamp::now() + SignedDuration::from_hours(25)
}

/// A daily check on a clock 25 hours ahead is fresh at that clock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_check_at_an_app_clock_ahead_is_fresh_there(pool: PgPool) {
    let mut conn = with_list(&pool).await;
    let clock = ahead();
    check_license_at(&mut conn, BUSINESS, NUMBER, clock)
        .await
        .expect("check");
    assert!(
        fresh_at(&mut conn, clock).await,
        "checked_at follows the clock"
    );
}

/// A live lookup at a pick on a clock 25 hours ahead is fresh at that clock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_lookup_at_an_app_clock_ahead_is_fresh_there(pool: PgPool) {
    let mut conn = app(&pool).await;
    let fake = Fake {
        calls: AtomicUsize::new(0),
    };
    let clock = ahead();
    let got = lookup_at_pick(&mut conn, &fake, (BUSINESS, NUMBER), clock).await;
    assert_eq!(got, Ok(LookupOutcome::Active));
    assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
    assert!(
        fresh_at(&mut conn, clock).await,
        "checked_at follows the clock"
    );
}

/// A check on database time is not fresh 25 hours ahead: the rule is unchanged.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_check_at_real_time_is_stale_a_day_ahead(pool: PgPool) {
    let mut conn = with_list(&pool).await;
    check_license(&mut conn, BUSINESS, NUMBER)
        .await
        .expect("check");
    assert!(fresh_at(&mut conn, Timestamp::now()).await);
    assert!(!fresh_at(&mut conn, ahead()).await, "older than 24 hours");
}

/// A check at a clock behind real time keeps database time, so it is fresh now and not
/// back-dated past the 24-hour window.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_check_at_a_clock_behind_keeps_database_time(pool: PgPool) {
    let mut conn = with_list(&pool).await;
    let behind = Timestamp::now() - SignedDuration::from_hours(48);
    check_license_at(&mut conn, BUSINESS, NUMBER, behind)
        .await
        .expect("check");
    assert!(fresh_at(&mut conn, Timestamp::now()).await, "database time");
}

/// When the supplied clock leads database time, both stored fields follow that clock.
async fn checked_at(conn: &mut sqlx::PgConnection, business: Uuid) -> Timestamp {
    let (checked, listed): (jiff_sqlx::Timestamp, jiff_sqlx::Date) = sqlx::query_as(
        "SELECT checked_at, list_date FROM licensing.license_check WHERE business_id = $1",
    )
    .bind(business)
    .fetch_one(conn)
    .await
    .expect("live check");
    let checked = checked.to_jiff();
    assert_eq!(
        listed.to_jiff(),
        laftly_licensing::api::arizona_day(checked)
    );
    checked
}

/// L-1992. The throttle crosses midnight on the caller's clock during a list outage.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn spaced_live_checks_cross_arizona_midnight(pool: PgPool) {
    use laftly_licensing::api::{FailureLimits, arizona_day, lookup_while_list_fails};

    let mut conn = app(&pool).await;
    let fake = Fake {
        calls: AtomicUsize::new(0),
    };
    let second = Uuid::from_u128(0x7e57_0709_0002);
    let businesses = [(BUSINESS, NUMBER), (second, "ROC970902")];
    let start: Timestamp = "2090-12-10T06:59:59.950Z".parse().expect("time");
    let limits = FailureLimits {
        lookup_spacing: SignedDuration::from_millis(100),
        ..FailureLimits::default()
    };
    let app_role = PgPoolOptions::new()
        .after_connect(|conn, _| Box::pin(async move { set_app_role(conn).await }))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("app-role pool");
    let clocks = (start, limits, SignedDuration::from_mins(1));
    let answers = lookup_while_list_fails(&app_role, &fake, &businesses, clocks)
        .await
        .expect("fallback");
    assert_eq!(answers, [LookupOutcome::Active; 2]);
    assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
    let first = checked_at(&mut conn, BUSINESS).await;
    let later = checked_at(&mut conn, second).await;
    assert!(first >= start);
    assert_eq!(arizona_day(first), date(2090, 12, 9));
    assert_eq!(arizona_day(later), date(2090, 12, 10));
}

/// LIC-007, D-4310, L-1983: two callers checking one business against a new list at once record one
/// check. Both wait at the business's check lock, then go one after the other.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1983_two_callers_at_once_record_one_check(pool: PgPool) {
    use laftly_licensing::api::{lock_checks, recheck_paused};

    let mut conn = app(&pool).await;
    for day in [8, 9] {
        import_roc_list(&mut conn, date(2026, 12, day), LIST)
            .await
            .expect("import");
        if day == 8 {
            check_license(&mut conn, BUSINESS, NUMBER)
                .await
                .expect("the older list's check");
        }
    }
    let mut hold = pool.begin().await.expect("hold");
    lock_checks(&mut hold, BUSINESS).await.expect("held");
    let recheck = || {
        let pool = pool.clone();
        tokio::spawn(async move {
            let mut conn = app(&pool).await;
            recheck_paused(&mut conn, BUSINESS, Timestamp::now()).await
        })
    };
    let both = [recheck(), recheck()];
    let waiting = async {
        let sql = "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND NOT granted \
                   AND database = (SELECT oid FROM pg_database WHERE datname = current_database())";
        loop {
            let n: i64 = sqlx::query_scalar(sql)
                .fetch_one(&mut *conn)
                .await
                .expect("locks");
            if n >= 2 {
                break;
            }
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(30), waiting)
        .await
        .expect("both wait for the lock");
    hold.commit().await.expect("release");
    let mut recorded = 0;
    for done in both {
        recorded += i32::from(done.await.expect("task").expect("checked"));
    }
    assert_eq!(recorded, 1);
    let rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM licensing.license_check WHERE list_date = '2026-12-09'",
    )
    .fetch_one(&mut *conn)
    .await
    .expect("rows");
    assert_eq!(rows, 1);
}
