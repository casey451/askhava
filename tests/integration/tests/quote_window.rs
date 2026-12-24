//! Quote intake in the database (TD-PICK-01: PICK-001; TD-PICK-02: PICK-002; TD-JOB-03's
//! every-window-ended cases: TXT-042, JOB-025). Fake IDs and made-up quotes only.
//!
//! Each business quotes inside its own card's 24 hours while the job takes quotes; a quote the
//! business has not confirmed never reaches the homeowner's page; once the last card's window ends
//! on a Quotes ready job `quotes` hands the counts to `jobs`, which queues the one all-quotes-in
//! text or closes a job with no choosable quote left.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::{Claimed, Guarded};
use laftly_jobs::api::rules::WindowsEnd;
use laftly_jobs::api::{JobStatus, create, current, move_to};
use laftly_licensing::api::LicenseKind;
use laftly_ops::api::Actor;
use laftly_quotes::api::{
    Format, Price, Quote, QuoteForm, QuoteRules, Submitted, WINDOWS_KIND, WindowsCheck,
    confirm_quote, confirm_quote_at, mark_unavailable, parse_quote, run_windows_end, shown_quotes,
    submit_quote, windows_ended,
};
use sqlx::PgPool;
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

fn at(text: &str) -> Timestamp {
    format!("2026-11-{text}-07:00").parse().expect("time")
}

fn quote(ai_read: bool) -> Quote {
    let form = QuoteForm {
        price: Price::Firm(32_500),
        notes: "Parts and labor included.".to_owned(),
        original: "325 parts and labor included".to_owned(),
        ai_read,
        earliest_visit: None,
    };
    let rules = QuoteRules {
        format: Format::Firm,
        construction_type: false,
        license: LicenseKind::None,
        handyman: false,
        certified: false,
    };
    parse_quote(form, &rules).expect("quote")
}

/// A job moved along `path` from Intake, each move at `when`.
async fn job_at(db: &mut Db, path: &[JobStatus], when: Timestamp) -> Uuid {
    let id = create(db, when, false, Actor::System).await.expect("job");
    let mut from = JobStatus::Intake;
    for to in path {
        let moved = move_to(db, id, (from, *to), when, Actor::System)
            .await
            .expect("move");
        assert_eq!(moved, Guarded::Applied(()));
        from = *to;
    }
    id
}

/// Records business `n`'s card for `job`, sent at `sent` (the fixture stands in for matching).
async fn card(db: &mut Db, job: Uuid, n: u128, sent: Timestamp) -> Uuid {
    let business = Uuid::from_u128(n);
    sqlx::query("INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) VALUES ($1, $2, false, $3)")
        .bind(job)
        .bind(business)
        .bind(sent.to_sqlx())
        .execute(&mut **db)
        .await
        .expect("card");
    business
}

async fn tasks(db: &mut Db, kind: &str, job: Uuid) -> Vec<serde_json::Value> {
    sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = $1 AND payload->>'job' = $2 ORDER BY id",
    )
    .bind(kind)
    .bind(job.to_string())
    .fetch_all(&mut **db)
    .await
    .expect("tasks")
}

/// TD-PICK-01: a card held overnight and sent at 08:00 takes a quote at 07:59:59 the next day and
/// refuses one at 08:00:00 and 08:00:01; quotes are taken in Awaiting confirm and refused once the
/// picked business has tapped Confirm (D-042, D-043).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_01_each_card_has_its_own_24_hours(mut db: Db) {
    let open = [JobStatus::Open];
    let id = job_at(&mut db, &open, at("02T21:00:00")).await;
    let sent = at("03T08:00:00");
    let (a, b, c) = (
        card(&mut db, id, 1, sent).await,
        card(&mut db, id, 2, sent).await,
        card(&mut db, id, 3, sent).await,
    );
    let q = quote(false);
    assert_eq!(
        submit_quote(&mut db, (id, a), &q, at("04T07:59:59")).await,
        Ok(Submitted::Saved)
    );
    assert_eq!(
        submit_quote(&mut db, (id, b), &q, at("04T08:00:00")).await,
        Ok(Submitted::WindowClosed)
    );
    assert_eq!(
        submit_quote(&mut db, (id, c), &q, at("04T08:00:01")).await,
        Ok(Submitted::WindowClosed)
    );
    let stranger = Uuid::from_u128(9);
    assert_eq!(
        submit_quote(&mut db, (id, stranger), &q, at("03T09:00:00")).await,
        Ok(Submitted::NoCard)
    );
    let picked = [
        JobStatus::Open,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
    ];
    let id = job_at(&mut db, &picked, at("02T21:00:00")).await;
    let (a, b) = (
        card(&mut db, id, 1, sent).await,
        card(&mut db, id, 2, sent).await,
    );
    assert_eq!(
        submit_quote(&mut db, (id, a), &q, at("03T12:00:00")).await,
        Ok(Submitted::Saved)
    );
    let confirm = (JobStatus::AwaitingConfirm, JobStatus::PaymentPending);
    let confirmed = move_to(&mut db, id, confirm, at("03T12:30:00"), Actor::System).await;
    assert_eq!(confirmed, Ok(Guarded::Applied(())));
    assert_eq!(
        submit_quote(&mut db, (id, b), &q, at("03T13:00:00")).await,
        Ok(Submitted::NotTaking)
    );
}

/// TD-PICK-02: an AI-read quote is not shown until the business confirms it, a form quote is,
/// an edit of an AI-read quote needs confirming again, and the table has no expiry field.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_02_only_confirmed_quotes_are_shown(mut db: Db) {
    let id = job_at(&mut db, &[JobStatus::Open], at("03T08:00:00")).await;
    let (a, b) = (
        card(&mut db, id, 1, at("03T08:00:00")).await,
        card(&mut db, id, 2, at("03T08:00:00")).await,
    );
    submit_quote(&mut db, (id, a), &quote(true), at("03T09:00:00"))
        .await
        .expect("read");
    submit_quote(&mut db, (id, b), &quote(false), at("03T09:00:00"))
        .await
        .expect("form");
    assert_eq!(shown_quotes(&mut db, id).await, Ok(vec![b]));
    assert_eq!(
        confirm_quote_at(&mut db, (id, a), at("03T09:30:00")).await,
        Ok(Guarded::Applied(()))
    );
    assert_eq!(shown_quotes(&mut db, id).await, Ok(vec![a, b]));
    submit_quote(&mut db, (id, a), &quote(true), at("03T10:00:00"))
        .await
        .expect("edit");
    assert_eq!(shown_quotes(&mut db, id).await, Ok(vec![b]));
    let nobody = Uuid::from_u128(9);
    assert_eq!(
        confirm_quote(&mut db, id, nobody).await,
        Ok(Guarded::MovedOn)
    );
    let expiry: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns WHERE table_schema = 'quotes' \
         AND table_name = 'quote' AND column_name LIKE '%expir%'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("columns");
    assert_eq!(expiry, 0);
}

/// TD-JOB-03 (TXT-042, JOB-025): the check waits for a later card's window, then queues exactly
/// one "All quotes are in" text with k of N, even when it runs twice; a job with no choosable
/// quote left closes; a job not in Quotes ready is left alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_03_all_quotes_in_once_every_window_ended(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ready = [JobStatus::Open, JobStatus::QuotesReady];
    let id = job_at(&mut db, &ready, at("03T08:00:00")).await;
    let a = card(&mut db, id, 1, at("03T08:00:00")).await;
    card(&mut db, id, 2, at("03T10:00:00")).await;
    submit_quote(&mut db, (id, a), &quote(false), at("03T09:00:00"))
        .await
        .expect("quote");
    let early = windows_ended(&mut db, id, at("04T08:00:00")).await;
    assert_eq!(early, Ok(WindowsCheck::Open(at("04T10:00:00"))));
    let scheduled = tasks(&mut db, WINDOWS_KIND, id).await;
    assert_eq!(scheduled.len(), 1, "one check per job and window end");
    for _ in 0..2 {
        let task = Claimed {
            id: 0,
            kind: WINDOWS_KIND.to_owned(),
            payload: scheduled[0].clone(),
            attempts: 1,
        };
        run_windows_end(pool.clone(), task).await.expect("handler");
    }
    let texts = tasks(&mut db, "jobs.homeowner_text", id).await;
    let all_in: Vec<_> = texts
        .iter()
        .filter(|t| t["template"] == "all_quotes_in")
        .collect();
    assert_eq!(all_in.len(), 1, "sent once per job");
    assert_eq!(
        (
            all_in[0]["values"]["quoted"].as_i64(),
            all_in[0]["values"]["count"].as_i64()
        ),
        (Some(1), Some(2))
    );
    let status = current(&mut db, id).await.expect("job").status;
    assert_eq!(status.code(), "quotes_ready");
    sqlx::query("UPDATE quotes.quote SET withdrawn_at = $2 WHERE job_id = $1")
        .bind(id)
        .bind(at("04T11:00:00").to_sqlx())
        .execute(&mut *db)
        .await
        .expect("withdraw");
    let closed = windows_ended(&mut db, id, at("04T12:00:00")).await;
    assert_eq!(
        closed,
        Ok(WindowsCheck::Ended(Guarded::Applied(WindowsEnd::Close)))
    );
    let status = current(&mut db, id).await.expect("job").status;
    assert_eq!(status.code(), "closed");
    let open = job_at(&mut db, &[JobStatus::Open], at("03T08:00:00")).await;
    card(&mut db, open, 1, at("03T08:00:00")).await;
    let left = windows_ended(&mut db, open, at("04T08:00:00")).await;
    assert_eq!(left, Ok(WindowsCheck::Ended(Guarded::MovedOn)));
    let none = job_at(&mut db, &[JobStatus::Open], at("03T08:00:00")).await;
    assert_eq!(
        windows_ended(&mut db, none, at("04T08:00:00")).await,
        Ok(WindowsCheck::NoCards)
    );
}

/// TD-PICK-02 (PICK-051, D-043): a quote is edited only before any pick: in Awaiting confirm, or
/// back in Quotes ready after a failed pick, an edit is refused while another business's first
/// quote is still taken; a resubmission after a withdrawal clears it; a Confirm on the read-back
/// is refused once the job takes no quotes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_02_no_edit_after_a_pick(mut db: Db) {
    let ready = [JobStatus::Open, JobStatus::QuotesReady];
    let id = job_at(&mut db, &ready, at("03T08:00:00")).await;
    let sent = at("03T08:00:00");
    let (a, b, c) = (
        card(&mut db, id, 1, sent).await,
        card(&mut db, id, 2, sent).await,
        card(&mut db, id, 3, sent).await,
    );
    let q = quote(false);
    for n in [a, b] {
        let saved = submit_quote(&mut db, (id, n), &q, at("03T09:00:00")).await;
        assert_eq!(saved, Ok(Submitted::Saved));
    }
    sqlx::query("UPDATE quotes.quote SET withdrawn_at = $2 WHERE job_id = $1 AND business_id = $3")
        .bind(id)
        .bind(at("03T09:30:00").to_sqlx())
        .bind(b)
        .execute(&mut *db)
        .await
        .expect("withdraw");
    let again = submit_quote(&mut db, (id, b), &q, at("03T09:45:00")).await;
    assert_eq!(again, Ok(Submitted::Saved));
    assert_eq!(shown_quotes(&mut db, id).await, Ok(vec![a, b]));
    let pick = (JobStatus::QuotesReady, JobStatus::AwaitingConfirm);
    let moved = move_to(&mut db, id, pick, at("03T10:00:00"), Actor::System).await;
    assert_eq!(moved, Ok(Guarded::Applied(())));
    let edit = submit_quote(&mut db, (id, b), &q, at("03T10:30:00")).await;
    assert_eq!(edit, Ok(Submitted::EditClosed));
    let back = (JobStatus::AwaitingConfirm, JobStatus::QuotesReady);
    let moved = move_to(&mut db, id, back, at("03T11:00:00"), Actor::System).await;
    assert_eq!(moved, Ok(Guarded::Applied(())));
    let failed = mark_unavailable(&mut db, (id, a), at("03T11:00:00")).await;
    assert_eq!(failed, Ok(Guarded::Applied(())));
    for n in [a, b] {
        let edit = submit_quote(&mut db, (id, n), &q, at("03T11:30:00")).await;
        assert_eq!(edit, Ok(Submitted::EditClosed));
    }
    let late = submit_quote(&mut db, (id, c), &quote(true), at("03T11:30:00")).await;
    assert_eq!(late, Ok(Submitted::Saved));
    let close = (JobStatus::QuotesReady, JobStatus::Cancelled);
    let moved = move_to(&mut db, id, close, at("03T12:00:00"), Actor::System).await;
    assert_eq!(moved, Ok(Guarded::Applied(())));
    assert_eq!(confirm_quote(&mut db, id, c).await, Ok(Guarded::MovedOn));
}

/// TD-JOB-03 (JOB-025): a failed pick's quote, marked unavailable, is not choosable, so once
/// every window has ended a job whose only quote it was closes; marking it twice changes nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_03_a_failed_picks_quote_is_not_choosable(mut db: Db) {
    let ready = [JobStatus::Open, JobStatus::QuotesReady];
    let id = job_at(&mut db, &ready, at("03T08:00:00")).await;
    let a = card(&mut db, id, 1, at("03T08:00:00")).await;
    submit_quote(&mut db, (id, a), &quote(false), at("03T09:00:00"))
        .await
        .expect("quote");
    let marked = mark_unavailable(&mut db, (id, a), at("03T12:00:00")).await;
    assert_eq!(marked, Ok(Guarded::Applied(())));
    let twice = mark_unavailable(&mut db, (id, a), at("03T13:00:00")).await;
    assert_eq!(twice, Ok(Guarded::MovedOn));
    let closed = windows_ended(&mut db, id, at("04T08:00:00")).await;
    assert_eq!(
        closed,
        Ok(WindowsCheck::Ended(Guarded::Applied(WindowsEnd::Close)))
    );
    let status = current(&mut db, id).await.expect("job").status;
    assert_eq!(status.code(), "closed");
}

/// L-2971, L-2969, PICK-001, TXT-042: a later card whose window ends within the same second as
/// the queued end still gets its own every-window-ended check.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2971_an_end_later_in_the_same_second_is_still_scheduled(mut db: Db) {
    let id = job_at(&mut db, &[JobStatus::Open], at("02T21:00:00")).await;
    let a = card(&mut db, id, 1, at("03T08:00:00.100000")).await;
    let saved = submit_quote(&mut db, (id, a), &quote(false), at("03T09:00:00")).await;
    assert_eq!(saved, Ok(Submitted::Saved));
    card(&mut db, id, 2, at("03T08:00:00.500000")).await;
    let later = at("04T08:00:00.500000");
    let early = windows_ended(&mut db, id, at("04T08:00:00.100000")).await;
    assert_eq!(early, Ok(WindowsCheck::Open(later)));
    let queued = tasks(&mut db, WINDOWS_KIND, id).await;
    assert_eq!(queued.len(), 2);
    assert_eq!(queued[1]["at"], later.to_string());
}

/// TD-JOB-03 (PICK-001, TXT-042, JOB-025, L-2974): a quote sent just inside the last window and
/// still being stored when the window ends is counted: the check waits for it, closes nothing and
/// tells her of both quotes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2974_a_quote_still_being_stored_at_the_end_is_counted(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let id = job_at(&mut db, &[JobStatus::Open], at("02T21:00:00")).await;
    let a = card(&mut db, id, 1, at("03T08:00:00")).await;
    let b = card(&mut db, id, 2, at("03T08:00:00")).await;
    let saved = submit_quote(&mut db, (id, a), &quote(false), at("03T09:00:00")).await;
    assert_eq!(saved, Ok(Submitted::Saved));
    sqlx::query("UPDATE quotes.quote SET withdrawn_at = now() WHERE job_id = $1")
        .bind(id)
        .execute(&mut *db)
        .await
        .expect("a's quote is withdrawn");
    let mut storing = pool.begin().await.expect("storing");
    let last = at("04T07:59:59.999");
    let late = submit_quote(&mut storing, (id, b), &quote(false), last).await;
    assert_eq!(late, Ok(Submitted::Saved));
    let task = Claimed {
        id: 2974,
        kind: WINDOWS_KIND.to_owned(),
        payload: serde_json::json!({"job": id, "at": at("04T08:00:00").to_string()}),
        attempts: 1,
    };
    let check = tokio::spawn(run_windows_end(pool.clone(), task));
    let waited = laftly_integration::wait_for_lock_waiters(&pool, 1).await;
    storing.commit().await.expect("stored");
    assert_eq!(check.await.expect("check"), Ok(()));
    assert!(waited, "the check waits for the quote");
    let status = current(&mut db, id).await.expect("status").status;
    assert_eq!(status.code(), "quotes_ready", "not closed as none left");
    let told = tasks(&mut db, "jobs.homeowner_text", id).await;
    let end = told.iter().find(|t| t["template"] == "all_quotes_in");
    assert_eq!(
        end.expect("the all-quotes-in text")["values"]["quoted"],
        2,
        "{told:?}"
    );
}
