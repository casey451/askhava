//! T957, D-6333: TD-LIC-04, TD-LIC-19 and TD-LIC-28. Full subclass storage and narrow mapping.
//! Fake data only; the 128-character unknown class is a storage boundary, not a licence grant.

use askhava_integration::set_app_role;
use askhava_licensing::api::{ClassMap, import_roc_list, read_back};
use jiff::civil::date;
use sqlx::PgPool;
use sqlx::pool::PoolConnection;

const COOL: &str = "R-39R Air Conditioning and Refrigeration";
const HEAT: &str = "R-39R Warm Air Heating, Evaporative Cooling and Ventilating";

/// Connect with the same privileges as the importer.
async fn app(pool: &PgPool) -> PoolConnection<sqlx::Postgres> {
    let mut db = pool.acquire().await.expect("connection");
    set_app_role(&mut db).await.expect("app role");
    db
}

/// CSV fixture quotes the class, including embedded commas.
fn row(number: &str, class: &str) -> String {
    format!("{number},\"{class}\",Active,2009-04-01\n")
}

/// Real import and read-back retain each recognised class and its distinct scope.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_lic_19_recognised_full_classes_round_trip_and_stay_narrow(pool: PgPool) {
    let mut db = app(&pool).await;
    let text = format!(
        "license_number,class,status,issued_on\n{}{}",
        row("ROC900101", COOL),
        row("ROC900102", HEAT)
    );
    let done = import_roc_list(&mut db, date(2026, 11, 30), &text)
        .await
        .expect("import");
    assert_eq!((done.recorded, done.skipped), (2, 0));
    let map = ClassMap::shipped().expect("map");
    for (number, class, allowed, denied) in [
        ("ROC900101", COOL, "AC not cooling", "furnace repair"),
        ("ROC900102", HEAT, "furnace repair", "AC not cooling"),
    ] {
        let back = read_back(&mut db, number)
            .await
            .expect("read")
            .expect("listed");
        assert_eq!(back.classes, [class.to_ascii_uppercase()]);
        assert_eq!(back.since_year, Some(2009));
        let actual = &back.classes[0];
        assert!(map.class_covers(actual, "hvac_repair", allowed));
        assert!(!map.class_covers(actual, "hvac_repair", denied));
        assert!(!map.class_covers(actual, "plumbing_repair", "leak repair"));
    }
}

/// Exact length 128 survives; 129 and blank are skipped, not shortened to valid rows.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_lic_04_boundary_128_129_and_blank(pool: PgPool) {
    let mut db = app(&pool).await;
    let full = format!("R-39R {}", "X".repeat(122));
    let too_long = format!("{full}Y");
    assert_eq!(full.chars().count(), 128);
    let text = format!(
        "license_number,class,status,issued_on\n{}{}{}{}{}",
        row("ROC900110", &full),
        row("ROC900111", &too_long),
        row("ROC900112", " "),
        row("ROC900113", "R-11"),
        row("ROC900114", "R-39R")
    );
    let result = import_roc_list(&mut db, date(2026, 11, 30), &text)
        .await
        .expect("import");
    assert_eq!((result.recorded, result.skipped), (3, 2));
    let back = read_back(&mut db, "ROC900110")
        .await
        .expect("read")
        .expect("listed");
    assert_eq!(back.classes, [full]);
    for number in ["ROC900111", "ROC900112"] {
        assert_eq!(read_back(&mut db, number).await.expect("read"), None);
    }
    assert!(
        ClassMap::shipped()
            .expect("map")
            .job_types(&[back.classes[0].as_str()])
            .is_empty()
    );
}

/// Bare and unknown subclass rows can be read but grant no mapped work.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_lic_19_bare_and_unmapped_classes_fail_closed(pool: PgPool) {
    let mut db = app(&pool).await;
    let text = format!(
        "license_number,class,status,issued_on\n{}{}{}",
        row("ROC900120", "R-39R"),
        row("ROC900121", "R-39R UNKNOWN"),
        row("ROC900122", "R-11")
    );
    let result = import_roc_list(&mut db, date(2026, 11, 30), &text)
        .await
        .expect("import");
    assert_eq!((result.recorded, result.skipped), (3, 0));
    let map = ClassMap::shipped().expect("map");
    for number in ["ROC900120", "ROC900121"] {
        let back = read_back(&mut db, number)
            .await
            .expect("read")
            .expect("listed");
        assert_eq!(back.classes.len(), 1);
        assert!(map.job_types(&[back.classes[0].as_str()]).is_empty());
    }
    assert!(map.class_covers("R-11", "electrical", "outlet repair"));
}

/// Database constraints survive migration independently of parser validation.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_lic_04_database_preserves_checks_and_uniqueness(pool: PgPool) {
    let mut db = app(&pool).await;
    let text = format!(
        "license_number,class,status,issued_on\n{}",
        row("ROC900130", "R-11")
    );
    import_roc_list(&mut db, date(2026, 11, 30), &text)
        .await
        .expect("import");
    let full = "X".repeat(128);
    assert_eq!(sqlx::query!(r#"INSERT INTO licensing.agency_record (import_id,source,list_date,license_number,class_code,status) SELECT id,source,list_date,'ROC900130',$1,'active' FROM licensing.list_import"#, &full).execute(&mut *db).await.expect("128").rows_affected(), 1);
    for (class, code) in [
        (" ".to_owned(), "23514"),
        ("X".repeat(129), "23514"),
        (full, "23505"),
        ("R-11".to_owned(), "23505"),
    ] {
        let err = sqlx::query!(r#"INSERT INTO licensing.agency_record (import_id,source,list_date,license_number,class_code,status) SELECT id,source,list_date,'ROC900130',$1,'active' FROM licensing.list_import"#, class).execute(&mut *db).await.expect_err("constraint");
        assert_eq!(
            err.as_database_error().and_then(|e| e.code()).as_deref(),
            Some(code)
        );
    }
}

/// LIC-035: Unicode counts as characters, and malformed quoting cannot invent a known class.
#[test]
fn malformed_subclasses_and_unicode_boundary() {
    use askhava_licensing::api::parse_roc_list;

    let unicode = "é".repeat(128);
    let text = format!(
        "license_number,class,status,issued_on\n{}{}{}{}{}{}",
        row("ROC900140", &unicode),
        row("ROC900141", &format!("{unicode}é")),
        row("ROC900142", COOL),
        row("ROC900143", HEAT),
        "ROC900144,R-39R Air Condit\"ioning and Refrigeration\",Active,2009-04-01\n",
        row("ROC900145", "R-39R\0UNKNOWN"),
    );
    let parsed = parse_roc_list(&text).expect("three good and three bad");
    assert_eq!((parsed.rows.len(), parsed.skipped), (3, 3));
    assert_eq!(parsed.rows[0].class_code, unicode);
    assert_eq!(parsed.rows[1].class_code, COOL.to_ascii_uppercase());
    assert_eq!(parsed.rows[2].class_code, HEAT.to_ascii_uppercase());
    assert!(
        ClassMap::shipped()
            .expect("map")
            .job_types(&[&unicode])
            .is_empty()
    );
}
