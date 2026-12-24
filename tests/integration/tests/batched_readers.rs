//! The readers that take many IDs give what the one-ID reader gives, for none, some and a gap.
//! Requirements: JOB-001, JOB-024, JOB-016, LIC-026, LIC-034, BIZ-005, BIZ-029, PRIV-031, OPS-040.
//! Decisions: D-7660.
//!
//! The pages that use them, and how many statements each takes, are in `portal_queries.rs`. Every
//! ID and time is fake.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::{
    BusinessesError, ComplaintError, NewComplaint, business, businesses, casey_views,
    create as create_business, record_complaint,
};
use laftly_catalog::api::{category, category_names, load_embedded};
use laftly_intake::api::latest_golden_result;
use laftly_jobs::api::{
    JobsError, create, current, feedback, job_number, job_numbers, status_times,
};
use laftly_licensing::api::{CardFacts, card_facts, card_facts_of};
use laftly_ops::api::Actor;
use laftly_picks::api::settled_picks;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const NOBODY: Uuid = Uuid::from_u128(0x7660_dead);

fn at(hours: i64) -> Timestamp {
    let start: Timestamp = "2026-10-05T16:00:00Z".parse().expect("time");
    start + SignedDuration::from_hours(hours)
}

/// Five new jobs, an hour apart.
async fn jobs(db: &mut PgConnection) -> Vec<Uuid> {
    let mut made = Vec::new();
    for n in 0..5 {
        let job = create(db, at(n), false, Actor::System).await;
        made.push(job.expect("job"));
    }
    made
}

/// JOB-024, JOB-001: every asked job's number and entry time; one unknown job is the one-ID
/// reader's error, never a shorter answer, and no job asks for nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn job_numbers_and_times_match_the_one_job_readers(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let jobs = jobs(&mut db).await;
    let asked = [jobs[3], jobs[0], jobs[3], jobs[4]];
    let numbers = job_numbers(&mut db, &asked).await.expect("numbers");
    let times = status_times(&mut db, &asked).await.expect("times");
    assert_eq!((numbers.len(), times.len()), (3, 3));
    for job in asked {
        assert_eq!(job_number(&mut db, job).await, Ok(numbers[&job]));
        assert_eq!(
            current(&mut db, job).await.expect("job").status_at,
            times[&job]
        );
    }
    let gap = [jobs[0], NOBODY];
    assert_eq!(job_number(&mut db, NOBODY).await, Err(JobsError::NotFound));
    assert_eq!(job_numbers(&mut db, &gap).await, Err(JobsError::NotFound));
    assert_eq!(status_times(&mut db, &gap).await, Err(JobsError::NotFound));
    assert!(job_numbers(&mut db, &[]).await.expect("none").is_empty());
    assert!(status_times(&mut db, &[]).await.expect("none").is_empty());
    let given = feedback::of_jobs(&mut db, &gap).await.expect("feedback");
    assert!(given.is_empty(), "no feedback is no error");
}

/// BIZ-005, BIZ-029: every asked business and complaint; an unknown one is the same error as alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn businesses_and_complaints_match_the_one_id_readers(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let jobs = jobs(&mut db).await;
    let (mut firms, mut complaints) = (Vec::new(), Vec::new());
    for job in jobs.iter().take(3) {
        let firm = create_business(&mut db, false, at(0)).await.expect("firm");
        let new = NewComplaint {
            business: firm,
            job: *job,
            kind: "no_show",
            words: "nobody came on the day we agreed",
        };
        let made = record_complaint(&mut db, &new, at(9)).await;
        complaints.push(made.expect("complaint").id);
        firms.push(firm);
    }
    let read = businesses(&mut db, &firms).await.expect("firms");
    let views = casey_views(&mut db, &complaints).await.expect("views");
    assert_eq!((read.len(), views.len()), (3, 3));
    for (firm, complaint) in firms.iter().zip(&complaints) {
        assert_eq!(business(&mut db, *firm).await.as_ref(), Ok(&read[firm]));
        assert_eq!(views[complaint].business, *firm);
    }
    firms.push(NOBODY);
    complaints.push(NOBODY);
    let unknown = businesses(&mut db, &firms).await;
    assert_eq!(unknown, Err(BusinessesError::UnknownBusiness));
    let unknown = casey_views(&mut db, &complaints).await;
    assert_eq!(unknown, Err(ComplaintError::Unknown));
    assert!(businesses(&mut db, &[]).await.expect("none").is_empty());
    assert!(casey_views(&mut db, &[]).await.expect("none").is_empty());
}

/// JOB-016, D-7421: each question gets its own answer, in order: the newest settled pick by its
/// time, `None` before any, and the same job asked twice at two times gives two answers.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn settled_picks_answer_each_job_at_its_own_time(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let jobs = jobs(&mut db).await;
    let (first, second) = (Uuid::from_u128(1), Uuid::from_u128(2));
    for (job, firm, status, hour) in [
        (jobs[0], first, "no_show", 10),
        (jobs[0], second, "paid", 20),
        (jobs[1], second, "expired", 10),
        (jobs[2], first, "free", 10),
    ] {
        sqlx::query(
            "INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, \
             picked_at) VALUES ($1, $2, 1, 'page', $3, $4)",
        )
        .bind(job)
        .bind(firm)
        .bind(status)
        .bind(at(hour).to_sqlx())
        .execute(&mut *db)
        .await
        .expect("pick");
    }
    let asked = [
        (jobs[0], at(25)),
        (jobs[1], at(25)),
        (jobs[0], at(15)),
        (jobs[2], at(10)),
        (jobs[0], at(9)),
        (NOBODY, at(25)),
    ];
    let picks = settled_picks(&mut db, &asked).await.expect("picks");
    let firms: Vec<Option<Uuid>> = picks.iter().map(|p| p.map(|p| p.business)).collect();
    let wanted = [Some(second), None, Some(first), Some(first), None, None];
    assert_eq!(firms, wanted);
    assert!(settled_picks(&mut db, &[]).await.expect("none").is_empty());
}

/// OPS-040, L-0379, L-0373: the newest of several stored golden runs, none before the first; and
/// each category's name, an unknown code left out.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_report_reads_the_newest_run_and_each_name(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(latest_golden_result(&mut db).await, Ok(None));
    for (version, hour) in [("v-2", 5), ("v-3", 9), ("v-1", 1)] {
        sqlx::query(
            "INSERT INTO intake.golden_result (catalog_version, rows_total, rows_right, ran_at) \
             VALUES ($1, 100, 90, $2)",
        )
        .bind(version)
        .bind(at(hour).to_sqlx())
        .execute(&mut *db)
        .await
        .expect("run");
    }
    let latest = latest_golden_result(&mut db).await.expect("read");
    let latest = latest.expect("a run");
    assert_eq!(latest.catalog_version, "v-3");
    load_embedded(&mut db).await.expect("catalog");
    let codes = ["plumbing_repair", "fake_gone_trade", "hvac_repair"].map(str::to_owned);
    let names = category_names(&mut db, &codes).await.expect("names");
    assert_eq!(names.len(), 2);
    for code in ["plumbing_repair", "hvac_repair"] {
        let stored = category(&mut db, code).await.expect("read");
        assert_eq!(names[code], stored.expect("stored").name);
    }
    assert!(category_names(&mut db, &[]).await.expect("none").is_empty());
}

/// LIC-026, LIC-034, PICK-041: a licensed business asked for twice stays licensed, as alone, by an
/// ROC check and by an agency row; one with no license beside it is not, asked twice or once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn card_facts_of_a_business_asked_twice_stay_the_same(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let (licensed, plain) = (Uuid::from_u128(1), Uuid::from_u128(2));
    for sql in [
        "INSERT INTO licensing.license_check (business_id, source, license_number, list_date, \
         status, checked_at) VALUES ($1, 'roc', '399999', '2026-10-05', 'active', $2)",
        "INSERT INTO licensing.business_license (business_id, agency, license_number, \
         verification, recorded_at) VALUES ($1, 'home_inspector', 'HI-5512', 'agency_record', $2)",
    ] {
        let row = sqlx::query(sql).bind(licensed).bind(at(0).to_sqlx());
        row.execute(&mut *db).await.expect("license");
    }
    let asked = [licensed, plain, licensed, plain].map(|id| (id, None));
    for code in ["plumbing_repair", "home_inspection"] {
        let found = card_facts_of(&mut db, code, &asked).await.expect("read");
        let found = found.expect("a stored category");
        assert_eq!(found.len(), 2, "{code}");
        assert!(matches!(&found[&licensed], CardFacts::Licensed(l) if l.len() == 1));
        assert!(matches!(found[&plain], CardFacts::NoLicense { .. }));
        for id in [licensed, plain] {
            let alone = card_facts(&mut db, id, code, None).await.expect("alone");
            assert_eq!(alone.as_ref(), Some(&found[&id]), "{code}");
        }
    }
    let gone = card_facts_of(&mut db, "fake_gone_trade", &asked).await;
    assert_eq!(gone, Ok(None));
}
