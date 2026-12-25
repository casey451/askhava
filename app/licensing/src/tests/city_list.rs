//! The city list search (LIC-010, LIC-011, LIC-038; Hermes L-1948): PostgreSQL gives back every row
//! LIC-011's comparison accepts, so a business's standing is the one the whole list gives, and only
//! a few rows of a long list, through migration 0273's indexes. Every name is fake.

use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use unicode_normalization::char::is_combining_mark;

use crate::api::{CityListStanding, CityRecord, city_list_standing, city_standing};
use crate::city_list::candidates;

/// How many names one search asks for.
const ASKED: usize = 400;

/// Records a city list of `names`, each the business name of one row.
async fn list(conn: &mut PgConnection, names: &[String]) {
    let id = sqlx::query_scalar!(
        "INSERT INTO licensing.list_import (source, list_date, rows_recorded, rows_skipped) \
         VALUES ('city', '2026-12-24', $1, 0) RETURNING id",
        i32::try_from(names.len()).expect("small"),
    )
    .fetch_one(&mut *conn)
    .await
    .expect("list");
    add(conn, id, names).await;
}

async fn add(conn: &mut PgConnection, id: Uuid, names: &[String]) {
    sqlx::query!(
        "INSERT INTO licensing.city_license_entry (import_id, source, list_date, business_name) \
         SELECT $1, 'city', '2026-12-24', n FROM unnest($2::text[]) AS n",
        id,
        names,
    )
    .execute(conn)
    .await
    .expect("rows");
}

/// Asserts that a search for `names`, listed as they are, gives back a row for each.
async fn each_is_found(conn: &mut PgConnection, names: &[String]) {
    list(conn, names).await;
    for asked in names.chunks(ASKED) {
        let found = candidates(conn, asked.iter().map(String::as_str))
            .await
            .expect("search");
        let mut found: Vec<String> = (found.into_iter())
            .map(|entry| entry.record.business_name)
            .collect();
        let mut wanted = asked.to_vec();
        found.sort_unstable();
        wanted.sort_unstable();
        assert!(found == wanted, "{} of {} rows", found.len(), wanted.len());
    }
}

/// LIC-011: PostgreSQL and Rust cut every character there is down alike. Each row holds 100 of them
/// and its own number, so a character they read apart would lose its row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1948_no_character_hides_a_row(pool: PgPool) {
    let mut conn = pool.acquire().await.expect("connection");
    let all: Vec<char> = ('\u{1}'..=char::MAX).collect();
    let rows = all.chunks(100).enumerate();
    let names: Vec<String> = rows
        .map(|(n, part)| format!("{} row {n}", part.iter().collect::<String>()))
        .collect();
    assert!(names.len() > 11_000);
    each_is_found(&mut conn, &names).await;
}

/// LIC-011, L-2016: nor does an accent written as its own character after any ASCII letter, which
/// NFC may join to the letter.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1948_no_separate_accent_hides_a_row(pool: PgPool) {
    let mut conn = pool.acquire().await.expect("connection");
    let letters = || ('a'..='z').chain('A'..='Z');
    let marks = ('\u{80}'..=char::MAX).filter(|c| is_combining_mark(*c));
    let names: Vec<String> = marks
        .enumerate()
        .map(|(n, mark)| {
            let marked: String = letters().flat_map(|l| [l, mark]).collect();
            format!("{marked} row {n}")
        })
        .collect();
    assert!(names.len() > 2_000);
    each_is_found(&mut conn, &names).await;
}

/// Ways to write a name: LIC-011 calls some of them equal and others not.
const SHAPES: [&str; 34] = [
    "Sample Vent Works, LLC",
    "SAMPLE VENT WORKS LLC",
    "sample  vent\tworks llc.",
    "Sample Vent Works L.L.C.",
    "Sample Vent Works L L C",
    "Sample VentWorks LLC",
    "SampleVentWorksLLC",
    "Sample-Vent_Works (LLC)",
    "Sample Vent Works, Inc.",
    "Sample Vent Works",
    "Sample Vent",
    "Lake & Sons Testing",
    "Lake and Sons Testing",
    "Lake Sons Testing",
    "Lake &amp; Sons Testing",
    "Jos\u{e9}'s Fake Tile",
    "Jose\u{301}'s Fake Tile",
    "JOS\u{c9}\u{2019}S FAKE TILE",
    "Jose's Fake Tile",
    "Joses Fake Tile",
    "Nu\u{f1}ez Test Co",
    "NUN\u{303}EZ TEST CO",
    "Nunez Test Co",
    "\u{130}stanbul Test Rugs",
    "I\u{307}stanbul Test Rugs",
    "istanbul test rugs",
    "\u{212a}elvin Test Air",
    "Kelvin Test Air",
    "A B C Fake 24/7",
    "ABC Fake 247",
    "\u{443}\u{447}\u{435}\u{431}\u{43d}\u{430}\u{44f} \u{444}\u{438}\u{440}\u{43c}\u{430}",
    "\u{423}\u{427}\u{415}\u{411}\u{41d}\u{410}\u{42f} \u{424}\u{418}\u{420}\u{41c}\u{410}",
    "\u{6d4b}\u{8bd5}\u{516c}\u{53f8}",
    "***",
];

/// LIC-010, LIC-011: every shape as a business's name, trade name or owner name, against every
/// shape as each of a row's, stands as it does when the whole list is compared.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1948_a_standing_is_the_one_the_whole_list_gives(pool: PgPool) {
    let mut conn = pool.acquire().await.expect("connection");
    let as_row = |field: usize, name: &str| {
        let at = |wanted| (field == wanted).then(|| name.to_owned());
        CityRecord {
            business_name: at(0).unwrap_or_else(|| "Unlike Any Other".to_owned()),
            trade_name: at(1),
            owner_name: at(2),
            license_number: None,
        }
    };
    let (mut matched, mut day) = (0, 0);
    for field in 0..3 {
        for listed in SHAPES {
            day += 1;
            let row = as_row(field, listed);
            sqlx::query!(
                "WITH l AS (INSERT INTO licensing.list_import (source, list_date, rows_recorded, \
                 rows_skipped) VALUES ('city', '2026-01-01'::date + $1::int, 1, 0) \
                 RETURNING id, list_date) \
                 INSERT INTO licensing.city_license_entry (import_id, source, list_date, \
                 business_name, trade_name, owner_name) SELECT id, 'city', list_date, $2, $3, $4 FROM l",
                day,
                row.business_name,
                row.trade_name,
                row.owner_name,
            )
            .execute(&mut *conn)
            .await
            .expect("row");
            for (n, own) in SHAPES.iter().enumerate() {
                let mut us = as_row(n % 3, own);
                us.business_name = us.business_name.replace("Unlike Any Other", "Only Us");
                let whole = city_list_standing(&us, std::slice::from_ref(&row));
                let read = city_standing(&mut conn, &us).await;
                assert_eq!(read, Ok(whole), "{own:?} against {listed:?}");
                matched += usize::from(whole == CityListStanding::Matched);
            }
        }
    }
    assert!(matched > 3 * SHAPES.len(), "{matched}");
}

/// L-1948: of a list of 3,000 only the rows that may match are read, and migration 0273's indexes
/// find them; a name that can match nothing reads none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1948_a_long_list_is_not_read_whole(pool: PgPool) {
    let mut conn = pool.acquire().await.expect("connection");
    let names: Vec<String> = (0..3_000)
        .map(|n| format!("Fake Firm No. {n}, LLC"))
        .collect();
    list(&mut conn, &names).await;
    sqlx::query!("ANALYZE licensing.city_license_entry")
        .execute(&mut *conn)
        .await
        .expect("analyze");
    let asked = [
        "FAKE FIRM NO 7 LLC",
        "Fake Firm No. 2999, LLC",
        "Nobody Listed",
    ];
    let found = candidates(&mut conn, asked).await.expect("search");
    let mut found: Vec<String> = (found.into_iter())
        .map(|entry| entry.record.business_name)
        .collect();
    found.sort_unstable();
    assert_eq!(found, ["Fake Firm No. 2999, LLC", "Fake Firm No. 7, LLC"]);
    let none = candidates(&mut conn, ["***", ""]).await.expect("search");
    assert!(none.is_empty());
    sqlx::query!("SELECT pg_stat_force_next_flush()::text AS done")
        .fetch_one(&mut *conn)
        .await
        .expect("flush");
    let used = sqlx::query_scalar!(
        r#"SELECT indexrelname::text AS "name!" FROM pg_stat_user_indexes
           WHERE indexrelname LIKE 'city_license_entry_%_key_idx' AND idx_scan > 0 ORDER BY 1"#
    )
    .fetch_all(&mut *conn)
    .await
    .expect("statistics");
    let each = ["business", "owner", "trade"];
    assert_eq!(
        used,
        each.map(|n| format!("city_license_entry_{n}_key_idx"))
    );
}
