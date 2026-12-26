//! T927 / M02; TD-PICK-63, PICK-051, PICK-001, FEE-005; D-6225, D-2900, D-2912.
//! Real quote-link writer and page pick, separate PostgreSQL transactions; fake data only.

use askhava_core::api::Guarded;
use askhava_jobs::api::{JobStatus, create, lock_for_quote_change, move_to, record_job_facts};
use askhava_licensing::api::LicenseKind;
use askhava_ops::api::Actor;
use askhava_picks::api::{PagePick, page_pick};
use askhava_quotes::api::{
    DayPart, Format, Parts, Permit, Price, Quote, QuoteFacts, QuoteForm, QuoteRules, Spanish,
    Submitted, TripFee, parse_quote, stored_facts, submit_quote_with_facts,
};
use jiff::Timestamp;
use jiff::civil::date;
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, PgPool, types::Uuid};
use tokio::task::JoinHandle;

const A: Uuid = Uuid::from_u128(0xb9270001);
const B: Uuid = Uuid::from_u128(0xb9270002);

/// Fixed Arizona time inside the card window.
fn at() -> Timestamp {
    "2026-11-03T09:00:00-07:00".parse().expect("time")
}

/// A valid quote with a visit for the quote facts reader.
fn quote(cents: u64, ai_read: bool) -> Quote {
    parse_quote(
        QuoteForm {
            price: Price::Firm(cents),
            notes: "Parts and labor included.".to_owned(),
            original: "Fake quote".to_owned(),
            ai_read,
            earliest_visit: Some((date(2026, 11, 6), DayPart::Morning)),
        },
        &QuoteRules {
            format: Format::Firm,
            construction_type: false,
            license: LicenseKind::None,
            handyman: false,
            certified: false,
        },
    )
    .expect("quote")
}

/// Different answers distinguish a stale edit from the original.
fn facts(edit: bool) -> QuoteFacts {
    QuoteFacts {
        trip_fee: TripFee::None,
        parts: Parts::Extra,
        permit: Permit::NotNeeded,
        may_change: edit,
        earliest_visit: (date(2026, 11, 6), DayPart::Morning),
        spanish: if edit { Spanish::Both } else { Spanish::No },
    }
}

/// The real shared writer, including the live form's facts transaction.
async fn write(
    db: &mut PgConnection,
    job: Uuid,
    business: Uuid,
    cents: u64,
    ai: bool,
) -> Submitted {
    submit_quote_with_facts(
        db,
        (job, business),
        &quote(cents, ai),
        &facts(cents != 40_000),
        at(),
    )
    .await
    .expect("submission")
}

/// Open a job with two carded businesses and A's $400 quote, with real catalog fee facts.
async fn seeded(pool: &PgPool) -> Uuid {
    let mut db = pool.acquire().await.expect("db");
    let job = create(&mut db, at(), false, Actor::System)
        .await
        .expect("job");
    askhava_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    record_job_facts(&mut db, job, "plumbing_repair", &["leak repair".to_owned()])
        .await
        .expect("facts");
    assert_eq!(
        move_to(
            &mut db,
            job,
            (JobStatus::Intake, JobStatus::Open),
            at(),
            Actor::System
        )
        .await,
        Ok(Guarded::Applied(()))
    );
    for business in [A, B] {
        sqlx::query("INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) VALUES ($1, $2, false, $3)")
            .bind(job).bind(business).bind(at().to_sqlx()).execute(&mut *db).await.expect("card");
    }
    assert_eq!(
        write(&mut db, job, A, 40_000, false).await,
        Submitted::Saved
    );
    job
}

/// Read amount and confirmation flag without exposing data in failures.
async fn stored(pool: &PgPool, job: Uuid, business: Uuid) -> Option<(i64, bool)> {
    sqlx::query_as(
        "SELECT amount_cents, confirmed FROM quotes.quote WHERE job_id = $1 AND business_id = $2",
    )
    .bind(job)
    .bind(business)
    .fetch_optional(pool)
    .await
    .expect("quote row")
}

/// Pick the shown quote in the caller's transaction.
async fn pick(db: &mut PgConnection, job: Uuid) -> Uuid {
    let PagePick::Picked(id) = page_pick(db, (job, false), 1, Actor::System, at())
        .await
        .expect("pick")
    else {
        panic!("expected pick");
    };
    id
}

/// Fixed fee from the durable pick row.
async fn fee(pool: &PgPool, pick: Uuid) -> i64 {
    sqlx::query_scalar("SELECT amount_cents FROM payments.pick_fee WHERE pick_id = $1")
        .bind(pick)
        .fetch_one(pool)
        .await
        .expect("fee")
}

/// Wait only for the named session to be blocked by A (or to finish on broken main).
async fn blocked<T>(pool: &PgPool, pid: i32, blocker: i32, racer: &JoinHandle<T>) -> bool {
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT $2 = ANY(pg_blocking_pids($1))")
                .bind(pid)
                .bind(blocker)
                .fetch_one(pool)
                .await
                .expect("lock observation");
            if waiting {
                return true;
            }
            if racer.is_finished() {
                return false;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("bounded lock observation")
}

/// Read a connection's backend ID before launching its transaction.
async fn pid(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(db)
        .await
        .expect("pid")
}

/// Pick wins the lock; a late edit (including AI-read) cannot change the quote or facts.
async fn edit_loses(pool: PgPool, ai: bool) {
    let job = seeded(&pool).await;
    let mut a = pool.begin().await.expect("A");
    let a_pid = pid(&mut a).await;
    lock_for_quote_change(&mut a, job).await.expect("job lock");
    let mut b = pool.acquire().await.expect("B");
    let b_pid = pid(&mut b).await;
    let racer = tokio::spawn(async move { write(&mut b, job, A, 160_000, ai).await });
    let waited = blocked(&pool, b_pid, a_pid, &racer).await;
    let chosen = pick(&mut a, job).await;
    a.commit().await.expect("pick commits");
    let answer = racer.await.expect("edit task");
    assert_eq!(fee(&pool, chosen).await, 2500);
    assert!(waited, "writer must wait at job lock");
    assert_eq!(answer, Submitted::EditClosed);
    assert_eq!(stored(&pool, job, A).await, Some((40_000, true)));
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(stored_facts(&mut db, job, A).await, Ok(Some(facts(false))));
}

/// M02: a normal quote edit cannot overwrite a chosen quote after fee fixation.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_pick_first_refuses_edit(pool: PgPool) {
    edit_loses(pool, false).await;
}

/// M02: the AI-read branch must acquire the same lock before edit eligibility.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_pick_first_refuses_ai_edit(pool: PgPool) {
    edit_loses(pool, true).await;
}

/// M02: Confirm closes the window to first submissions, not just edits.
async fn confirm_wins(pool: PgPool, ai: bool) {
    let job = seeded(&pool).await;
    let mut a = pool.begin().await.expect("A");
    pick(&mut a, job).await;
    a.commit().await.expect("pick commits");
    let mut a = pool.begin().await.expect("A");
    let a_pid = pid(&mut a).await;
    lock_for_quote_change(&mut a, job).await.expect("lock");
    let mut b = pool.acquire().await.expect("B");
    let b_pid = pid(&mut b).await;
    let racer = tokio::spawn(async move { write(&mut b, job, B, 160_000, ai).await });
    let waited = blocked(&pool, b_pid, a_pid, &racer).await;
    assert_eq!(
        move_to(
            &mut a,
            job,
            (JobStatus::AwaitingConfirm, JobStatus::PaymentPending),
            at(),
            Actor::System
        )
        .await,
        Ok(Guarded::Applied(()))
    );
    a.commit().await.expect("confirm commits");
    let answer = racer.await.expect("submission task");
    assert!(waited, "writer must wait at job lock");
    assert_eq!(answer, Submitted::NotTaking);
    assert_eq!(stored(&pool, job, B).await, None);
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(stored_facts(&mut db, job, B).await, Ok(None));
}

/// M02: a first quote is refused after the competing Confirm.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_confirm_first_refuses_new_quote(pool: PgPool) {
    confirm_wins(pool, false).await;
}

/// M02: first AI-read quote is also refused after Confirm.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_confirm_first_refuses_new_ai_quote(pool: PgPool) {
    confirm_wins(pool, true).await;
}

/// Reverse order: edit commits before waiting pick; the pick fixes the new $199 fee.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_edit_first_pick_uses_new_price(pool: PgPool) {
    let job = seeded(&pool).await;
    let mut a = pool.begin().await.expect("A");
    let a_pid = pid(&mut a).await;
    assert_eq!(
        write(&mut a, job, A, 160_000, false).await,
        Submitted::Saved
    );
    let mut b = pool.begin().await.expect("B");
    let b_pid = pid(&mut b).await;
    let racer = tokio::spawn(async move {
        let chosen = pick(&mut b, job).await;
        b.commit().await.expect("pick commits");
        chosen
    });
    let waited = blocked(&pool, b_pid, a_pid, &racer).await;
    a.commit().await.expect("edit commits");
    let chosen = racer.await.expect("pick task");
    assert!(waited, "pick waits for the edit");
    assert_eq!(fee(&pool, chosen).await, 19_900);
    assert_eq!(stored(&pool, job, A).await, Some((160_000, true)));
}

/// Uncontended edit remains allowed and replaces the facts.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_uncontended_edit_saves(pool: PgPool) {
    let job = seeded(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(
        write(&mut db, job, A, 160_000, false).await,
        Submitted::Saved
    );
    assert_eq!(stored(&pool, job, A).await, Some((160_000, true)));
    assert_eq!(stored_facts(&mut db, job, A).await, Ok(Some(facts(true))));
}

/// Reverse order: a first quote holds the job lock, then Confirm moves the job.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_new_quote_first_then_confirm(pool: PgPool) {
    let job = seeded(&pool).await;
    let mut initial = pool.begin().await.expect("initial");
    pick(&mut initial, job).await;
    initial.commit().await.expect("pick commits");
    let mut a = pool.begin().await.expect("A");
    let a_pid = pid(&mut a).await;
    assert_eq!(
        write(&mut a, job, B, 160_000, false).await,
        Submitted::Saved
    );
    let mut b = pool.begin().await.expect("B");
    let b_pid = pid(&mut b).await;
    let racer = tokio::spawn(async move {
        let moved = move_to(
            &mut b,
            job,
            (JobStatus::AwaitingConfirm, JobStatus::PaymentPending),
            at(),
            Actor::System,
        )
        .await;
        b.commit().await.expect("confirm commits");
        moved
    });
    let waited = blocked(&pool, b_pid, a_pid, &racer).await;
    a.commit().await.expect("quote commits");
    assert_eq!(racer.await.expect("confirm task"), Ok(Guarded::Applied(())));
    assert!(waited, "Confirm waits for earlier quote");
    assert_eq!(stored(&pool, job, B).await, Some((160_000, true)));
}

/// A final status committed under the job lock also refuses a first quote.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_pick_63_close_first_refuses_new_quote(pool: PgPool) {
    let job = seeded(&pool).await;
    let mut a = pool.begin().await.expect("A");
    let a_pid = pid(&mut a).await;
    lock_for_quote_change(&mut a, job).await.expect("lock");
    let mut b = pool.acquire().await.expect("B");
    let b_pid = pid(&mut b).await;
    let racer = tokio::spawn(async move { write(&mut b, job, B, 160_000, false).await });
    let waited = blocked(&pool, b_pid, a_pid, &racer).await;
    assert_eq!(
        move_to(
            &mut a,
            job,
            (JobStatus::QuotesReady, JobStatus::Closed),
            at(),
            Actor::System
        )
        .await,
        Ok(Guarded::Applied(()))
    );
    a.commit().await.expect("close commits");
    assert_eq!(racer.await.expect("submission task"), Submitted::NotTaking);
    assert!(waited, "writer waits for the close");
    assert_eq!(stored(&pool, job, B).await, None);
}
