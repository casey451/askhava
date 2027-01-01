//! The daily ROC and city list imports and the daily license check on a fresh database (CARD-015,
//! LIC-006, LIC-007, LIC-010, LIC-027).
//!
//! Proves, as the app role, that the daily import reads a fixture list and records each row with
//! its source and list date; that planted malformed rows (a short row, an unknown status, a bad
//! date, an unclosed quote, a blank number) are skipped and counted without stopping the import;
//! that a changed header records nothing; that a second run for the same day records nothing new;
//! that an empty, mostly malformed or less than half-size list is refused and the previous list
//! stays the latest; that
//! conflicting repeated rows keep the stricter status and license numbers are normalised; that the
//! class and issue year read back from the state record; that an ROC-licensed card goes only when
//! the latest daily check of its covering license was Active and fresh; that the city list matches
//! a business's own names and drops every contact column; and that imported rows cannot be
//! rewritten. All names and numbers are fake.

use jiff::civil::{Date, date};
use jiff::{SignedDuration, Timestamp};
use laftly_integration::set_app_role;
use laftly_licensing::api::{
    CityListStanding, CityRecord, DailyCheck, Freshness, ImportError, ImportSummary, check_license,
    city_standing, import_city_list, import_roc_list, parse_roc_list, read_back,
    roc_check_allows_card,
};
use sqlx::PgPool;
use sqlx::pool::PoolConnection;
use sqlx::types::Uuid;

const ROC_DAY_1: &str = "license_number,class,status,issued_on\n\
ROC900001,cr-37,Active,2009-04-01\n\
ROC900001,R-39,Active,2015-06-30\n\
ROC900002,R-11,Suspended,2020-01-15\n\
ROC900003,R-37,Active,\n\
ROC900003,R-37,Active,\n\
ROC900004,R-37\n\
ROC900005,R-37,Pending,2020-01-01\n\
ROC900006,R-37,Active,2020-13-40\n\
\"ROC900007,R-37,Active,\n\
,R-37,Active,2020-01-01\n";

const ROC_DAY_2: &str = "license_number,class,status,issued_on\n\
ROC900001,CR-37,Expired,2009-04-01\n\
ROC900002,R-11,Suspended,2020-01-15\n\
ROC900003,R-37,Active,\n";

const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-1001,\"Example Pools, LLC\",Sample Pool Care,Pat Placeholder,2018-02-03\n\
,Fake Window Washers,,,\n\
CL-1003,,No Business Name,,\n";

const BUSINESS: Uuid = Uuid::from_u128(0x0000_7e57_0000_0000_0000_0000_0036_0001);

fn since(checked_since: Timestamp, listed_since: Date) -> Freshness {
    Freshness {
        checked_since,
        listed_since,
    }
}

fn any_age() -> Freshness {
    since(Timestamp::UNIX_EPOCH, date(2000, 1, 1))
}

async fn app(pool: &PgPool) -> PoolConnection<sqlx::Postgres> {
    let mut conn = pool.acquire().await.expect("connection");
    set_app_role(&mut conn).await.expect("SET ROLE laftly_app");
    conn
}

/// The import records good rows with source and date, and skips and counts every malformed row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn daily_roc_import_records_rows_and_counts_malformed_ones(pool: PgPool) {
    let mut conn = app(&pool).await;
    let day = date(2026, 10, 30);
    let done = import_roc_list(&mut conn, day, ROC_DAY_1)
        .await
        .expect("import");
    let want = ImportSummary {
        recorded: 4,
        skipped: 6,
        already_imported: false,
    };
    assert_eq!(done, want, "one repeat and five malformed rows skipped");
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT source, list_date::text, class_code FROM licensing.agency_record ORDER BY class_code",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("rows");
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|(s, d, _)| s == "roc" && d == "2026-10-30"));
    let again = import_roc_list(&mut conn, day, ROC_DAY_1)
        .await
        .expect("again");
    assert_eq!(
        again,
        ImportSummary {
            already_imported: true,
            ..want
        },
        "nothing new the same day"
    );
    let bad = import_roc_list(&mut conn, date(2026, 10, 31), "number,class\nROC1,R-37\n").await;
    assert_eq!(
        bad.err(),
        Some(ImportError::BadHeader),
        "a changed layout records nothing"
    );
    let parsed = parse_roc_list(ROC_DAY_1).expect("parse");
    assert_eq!((parsed.rows.len(), parsed.skipped), (5, 5));
}

/// The class and issue year come from the state record, never typed (LIC-006, LIC-027).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn read_back_gives_classes_and_since_year_from_the_record(pool: PgPool) {
    let mut conn = app(&pool).await;
    assert_eq!(
        read_back(&mut conn, "ROC900001").await,
        Err(ImportError::NoList)
    );
    import_roc_list(&mut conn, date(2026, 10, 30), ROC_DAY_1)
        .await
        .expect("import");
    let back = read_back(&mut conn, " ROC900001 ")
        .await
        .expect("read")
        .expect("listed");
    assert_eq!(back.classes, ["CR-37", "R-39"]);
    assert_eq!(back.since_year, Some(2009));
    let undated = read_back(&mut conn, "ROC900003")
        .await
        .expect("read")
        .expect("listed");
    assert_eq!(undated.since_year, None);
    assert_eq!(read_back(&mut conn, "ROC999999").await, Ok(None));
}

/// An ROC-licensed card goes only after an Active, fresh latest check of its covering license
/// (CARD-015, LIC-007).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn card_needs_latest_daily_check_active(pool: PgPool) {
    let mut conn = app(&pool).await;
    let check = check_license(&mut conn, BUSINESS, "ROC900001").await;
    assert_eq!(
        check,
        Err(ImportError::NoList),
        "no list, no check recorded"
    );
    let allows = roc_check_allows_card(&mut conn, BUSINESS, "ROC900001", any_age()).await;
    assert_eq!(allows, Ok(false), "no check, no card");
    import_roc_list(&mut conn, date(2026, 10, 29), ROC_DAY_1)
        .await
        .expect("day 1");
    let first = check_license(&mut conn, BUSINESS, "ROC900001").await;
    assert_eq!(first, Ok(DailyCheck::Active));
    let allows = roc_check_allows_card(&mut conn, BUSINESS, "roc 900001", any_age()).await;
    assert_eq!(allows, Ok(true));
    let uncovered = roc_check_allows_card(&mut conn, BUSINESS, "ROC900003", any_age()).await;
    assert_eq!(
        uncovered,
        Ok(false),
        "only the covering license's check counts"
    );
    let later = Timestamp::now() + SignedDuration::from_hours(1);
    let stale_check = since(later, date(2000, 1, 1));
    let stale = roc_check_allows_card(&mut conn, BUSINESS, "ROC900001", stale_check).await;
    assert_eq!(
        stale,
        Ok(false),
        "a check older than the limit sends no card"
    );
    let stale_list = since(Timestamp::UNIX_EPOCH, date(2026, 10, 30));
    let stale = roc_check_allows_card(&mut conn, BUSINESS, "ROC900001", stale_list).await;
    assert_eq!(stale, Ok(false), "a check of an old list sends no card");
    let other = Uuid::from_u128(BUSINESS.as_u128() + 1);
    let inactive = check_license(&mut conn, other, "ROC900002").await;
    assert_eq!(inactive, Ok(DailyCheck::Inactive));
    let allows = roc_check_allows_card(&mut conn, other, "ROC900002", any_age()).await;
    assert_eq!(allows, Ok(false));
    let absent = check_license(&mut conn, other, "ROC999999").await;
    assert_eq!(absent, Ok(DailyCheck::NotListed));
    import_roc_list(&mut conn, date(2026, 10, 30), ROC_DAY_2)
        .await
        .expect("day 2");
    let expired = check_license(&mut conn, BUSINESS, "ROC900001").await;
    assert_eq!(expired, Ok(DailyCheck::Inactive));
    let allows = roc_check_allows_card(&mut conn, BUSINESS, "ROC900001", any_age()).await;
    assert_eq!(allows, Ok(false));
    let dates: Vec<String> = sqlx::query_scalar(
        "SELECT list_date::text FROM licensing.license_check WHERE business_id = $1 ORDER BY checked_at",
    )
    .bind(BUSINESS)
    .fetch_all(&mut *conn)
    .await
    .expect("checks");
    assert_eq!(dates, ["2026-10-29", "2026-10-30"]);
}

/// An empty or mostly malformed list is refused and the previous list stays the latest (LIC-008);
/// a repeated number and class with conflicting statuses keeps the stricter one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn truncated_lists_are_refused_and_conflicts_keep_the_stricter_status(pool: PgPool) {
    let mut conn = app(&pool).await;
    import_roc_list(&mut conn, date(2026, 10, 29), ROC_DAY_1)
        .await
        .expect("day 1");
    let header_only = format!("{}\n", laftly_licensing::api::ROC_HEADER);
    for (day, text) in [
        (30, header_only.as_str()),
        (
            31,
            "license_number,class,status,issued_on\nROC900001,R-37,Active,\nX\nY\n",
        ),
    ] {
        let refused = import_roc_list(&mut conn, date(2026, 10, day), text).await;
        assert_eq!(refused, Err(ImportError::TooFewRows), "day {day}");
    }
    let city = import_city_list(
        &mut conn,
        date(2026, 10, 30),
        CITY.lines().next().expect("h"),
    )
    .await;
    assert_eq!(city.err(), Some(ImportError::TooFewRows));
    let imports: i64 = sqlx::query_scalar("SELECT count(*) FROM licensing.list_import")
        .fetch_one(&mut *conn)
        .await
        .expect("count");
    assert_eq!(imports, 1, "a refused list records nothing");
    let kept = check_license(&mut conn, BUSINESS, "ROC900001").await;
    assert_eq!(
        kept,
        Ok(DailyCheck::Active),
        "the previous list stays the latest"
    );
    let conflict = "license_number,class,status,issued_on\n\
        ROC900010,R-37,Active,\nroc 900010,r-37,Suspended,\nROC900011,R-37,Active,\n";
    let done = import_roc_list(&mut conn, date(2026, 11, 1), conflict)
        .await
        .expect("day 3");
    assert_eq!((done.recorded, done.skipped), (2, 1));
    let strict = check_license(&mut conn, BUSINESS, " Roc900010 ").await;
    assert_eq!(strict, Ok(DailyCheck::Inactive), "the stricter status wins");
}

/// A clean list under half the previous list's rows is refused, so a truncated download never
/// turns every missing business `not_listed`; exactly half is kept (LIC-008, D-905).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_list_under_half_the_previous_one_is_refused(pool: PgPool) {
    let mut conn = app(&pool).await;
    import_roc_list(&mut conn, date(2026, 10, 29), ROC_DAY_1)
        .await
        .expect("day 1, four rows");
    let one_row = "license_number,class,status,issued_on\nROC900003,R-37,Active,\n";
    let cut = import_roc_list(&mut conn, date(2026, 10, 30), one_row).await;
    assert_eq!(cut, Err(ImportError::TooFewRows), "one of four rows");
    let kept = check_license(&mut conn, BUSINESS, "ROC900001").await;
    assert_eq!(
        kept,
        Ok(DailyCheck::Active),
        "the previous list stays the latest"
    );
    let half = "license_number,class,status,issued_on\n\
        ROC900001,CR-37,Active,\nROC900003,R-37,Active,\n";
    let done = import_roc_list(&mut conn, date(2026, 10, 31), half)
        .await
        .expect("two of four rows is kept");
    assert_eq!(done.recorded, 2);
    let city_cut =
        "license_number,business_name,trade_name,owner_name,issued_on\n,Only One Co,,,\n";
    import_city_list(&mut conn, date(2026, 10, 29), CITY)
        .await
        .expect("city day 1");
    let half_city = import_city_list(&mut conn, date(2026, 10, 30), city_cut).await;
    assert_eq!(
        half_city,
        Ok(ImportSummary {
            recorded: 1,
            skipped: 0,
            already_imported: false
        })
    );
}

/// The city list keeps names for matching, skips a row without a business name (LIC-010, LIC-011).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn city_list_matches_own_names_for_verification(pool: PgPool) {
    let mut conn = app(&pool).await;
    let us = CityRecord {
        business_name: "Sample Pool Care".to_owned(),
        ..CityRecord::default()
    };
    assert_eq!(
        city_standing(&mut conn, &us).await,
        Ok(CityListStanding::Pending)
    );
    let done = import_city_list(&mut conn, date(2026, 10, 30), CITY)
        .await
        .expect("import");
    assert_eq!((done.recorded, done.skipped), (2, 1));
    assert_eq!(
        city_standing(&mut conn, &us).await,
        Ok(CityListStanding::Matched)
    );
    let stranger = CityRecord {
        business_name: "Unlisted Test Co".to_owned(),
        ..us.clone()
    };
    assert_eq!(
        city_standing(&mut conn, &stranger).await,
        Ok(CityListStanding::Pending)
    );
    let bad = import_city_list(&mut conn, date(2026, 10, 31), "name\nX\n").await;
    assert_eq!(bad.err(), Some(ImportError::BadHeader));
    let cols: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns WHERE table_schema = 'licensing' \
         AND column_name ~ '(phone|email|address)'",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("columns");
    assert!(cols.is_empty(), "no contact column is stored: {cols:?}");
}

/// Imported rows and checks are append-only for the app role.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn imported_rows_cannot_be_rewritten(pool: PgPool) {
    let mut conn = app(&pool).await;
    import_roc_list(&mut conn, date(2026, 10, 30), ROC_DAY_1)
        .await
        .expect("import");
    import_city_list(&mut conn, date(2026, 10, 30), CITY)
        .await
        .expect("city");
    check_license(&mut conn, BUSINESS, "ROC900001")
        .await
        .expect("check");
    for sql in [
        "UPDATE licensing.agency_record SET status = 'active'",
        "UPDATE licensing.city_license_entry SET business_name = 'Other Test Co'",
        "DELETE FROM licensing.city_license_entry",
        "UPDATE licensing.license_check SET status = 'active'",
        "DELETE FROM licensing.list_import",
        "DELETE FROM licensing.license_check",
    ] {
        assert!(sqlx::query(sql).execute(&mut *conn).await.is_err(), "{sql}");
    }
}

/// LIC-007, L-0928: a padded Suspended row beside an Active one keeps the stricter status.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_padded_suspended_row_is_recorded_inactive(pool: PgPool) {
    let mut conn = app(&pool).await;
    let list = "license_number,class,status,issued_on\n\
        ROC900020,R-37,Active,\nROC900020,R-37, Suspended ,\n";
    let done = import_roc_list(&mut conn, date(2026, 10, 30), list).await;
    assert_eq!(done.map(|d| (d.recorded, d.skipped)), Ok((1, 1)));
    let check = check_license(&mut conn, BUSINESS, "ROC900020").await;
    assert_eq!(check, Ok(DailyCheck::Inactive));
}

/// LIC-010, L-0927: a NUL byte in any name or number of a city row skips and counts that row alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_city_row_with_a_nul_byte_never_stops_the_import(pool: PgPool) {
    let mut conn = app(&pool).await;
    let bad = "CL-1,Fake\0Pools,,,\nCL-2,Fake Vents,\0,,\nCL-3,Fake Doors,,Pat\0Example,\n\
               CL\0-4,Fake Fences,,,\n";
    let good = "CL-5,Fake One,,,\nCL-6,Fake Two,,,\nCL-7,Fake Three,,,\nCL-8,Fake Four,,,\n";
    let list = format!("{}\n{bad}{good}", laftly_licensing::api::CITY_HEADER);
    let done = import_city_list(&mut conn, date(2026, 10, 30), &list).await;
    assert_eq!(done.map(|d| (d.recorded, d.skipped)), Ok((4, 4)));
}

/// L-2026: how often this connection ran an insert into `table`.
async fn inserts(conn: &mut sqlx::PgConnection, table: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COALESCE(sum(generic_plans + custom_plans), 0)::bigint \
         FROM pg_prepared_statements WHERE statement LIKE 'INSERT INTO licensing.' || $1 || '%'",
    )
    .bind(table)
    .fetch_one(conn)
    .await
    .expect("statements")
}

/// LIC-006, LIC-007, L-2026: a long ROC list goes in a thousand rows a statement and is stored row
/// for row as written: number, class, stricter status, date or none; repeats and bad rows counted.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_long_roc_list_is_stored_exactly_in_few_statements(pool: PgPool) {
    let mut conn = app(&pool).await;
    let mut text = format!("{}\nROC1,R-37\n", laftly_licensing::api::ROC_HEADER);
    let mut want = Vec::new();
    for n in 0..2_001 {
        let number = format!("ROC{:06}", 910_000 + n);
        let (said, status) = [("Active", "active"), ("Expired", "inactive")][n % 2];
        let issued = (n % 3 == 0).then(|| format!("2015-06-{:02}", 1 + n % 30));
        let date = issued.clone().unwrap_or_default();
        text.push_str(&format!("{number},\"R-39R Fake, {n}\",{said},{date}\n"));
        if n == 1_000 {
            text.push_str(&format!(
                "{number},\"R-39R Fake, {n}\",Revoked,2001-01-01\n"
            ));
            want.push((
                number,
                format!("R-39R FAKE, {n}"),
                "inactive".to_owned(),
                Some("2001-01-01".to_owned()),
            ));
        } else {
            want.push((
                number,
                format!("R-39R FAKE, {n}"),
                status.to_owned(),
                issued,
            ));
        }
    }
    let day = date(2026, 10, 30);
    let done = import_roc_list(&mut conn, day, &text)
        .await
        .expect("import");
    assert_eq!((done.recorded, done.skipped), (2_001, 2));
    let got: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT license_number, class_code, status, issued_on::text FROM licensing.agency_record \
         WHERE source = 'roc' AND list_date = '2026-10-30' ORDER BY license_number",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("rows");
    assert!(got == want, "every row as written");
    assert_eq!(inserts(&mut conn, "agency_record").await, 3);
}

/// LIC-010, LIC-011, L-2026: the same for the city list, whose repeated rows are all kept and whose
/// missing fields stay missing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_long_city_list_is_stored_exactly_in_few_statements(pool: PgPool) {
    type Row = (
        Option<String>,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let mut conn = app(&pool).await;
    let mut text = format!("{}\nCL-1,,,,\n", laftly_licensing::api::CITY_HEADER);
    let mut want: Vec<Row> = Vec::new();
    for n in 0..1_001 {
        let given = |every: usize, text: String| (n % every == 0).then_some(text);
        let row = (
            given(2, format!("CL-{n}")),
            format!("Fake Co {:04}", n / 2),
            given(3, format!("Sample {n}")),
            given(5, "Pat Example".to_owned()),
            given(7, "2019-06-01".to_owned()),
        );
        let cell = |cell: &Option<String>| cell.clone().unwrap_or_default();
        let (number, name, trade, owner, issued) = &row;
        let cells = [
            &cell(number),
            name,
            &cell(trade),
            &cell(owner),
            &cell(issued),
        ];
        text.push_str(&format!("{}\n", cells.map(String::as_str).join(",")));
        want.push(row);
    }
    let day = date(2026, 10, 30);
    let done = import_city_list(&mut conn, day, &text)
        .await
        .expect("import");
    assert_eq!((done.recorded, done.skipped), (1_001, 1));
    let mut got: Vec<Row> = sqlx::query_as(
        "SELECT license_number, business_name, trade_name, owner_name, issued_on::text \
         FROM licensing.city_license_entry WHERE source = 'city' AND list_date = '2026-10-30'",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("rows");
    got.sort();
    want.sort();
    assert!(got == want, "every row as written");
    assert_eq!(inserts(&mut conn, "city_license_entry").await, 2);
}
