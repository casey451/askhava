//! Marks a pick paid or free, and opens the masked line again when it failed.
//!
//! [`settle`] is the only code that makes a pick `paid` or `free`. It needs a [`Releasable`], which
//! only `payments` makes, and moves only a pick still waiting, under its row lock. The same
//! transaction connects the job, queues the homeowner's copy of the accepted quote and tells the
//! other businesses. If the job can't connect, the pick ends instead ([`Settled::Left`]).
//! A pick already settled for the same payment answers [`Settled::Was`], so a restart between the
//! settle and the release still releases.
//! [`retry_line`] opens a line only for a pick that has none, is still paid or free, and whose job
//! is not final. Its failure goes back to the worker, which retries.
//!
//! Requirements: BIZ-014, CALL-001, PICK-022, PICK-026, PICK-038, PICK-042, PRIV-005.

use jiff::Timestamp;
use laftly_adapters::api::MaskedPool;
use laftly_calls::api::{
    CallsError, Connected, assign_number, hold_line_assignments, job_line, pick_has_line,
};
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, HandlerError, NewTask, enqueue};
use laftly_jobs::api::lock_for_quote_change;
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use laftly_payments::api::Releasable;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::aftermath::{LossSettings, lost_notices};
use crate::connect::{PendingEnd, connect_on_settle, end_pending};
use crate::models::PicksError;
use crate::status::{release_shown_codes, release_status, settle_action, settle_step};

/// The masked-line retry task a failed line queues, one per pick (CALL-001).
///
/// The line opens for the contact the release row names, and only when this pick has none: a line
/// counts if it was given for the same job, business and contact at or after the release. So a line
/// closed after 30 days is never opened again, and a job connected a second time gets its second
/// line. If the earlier line is still open, nothing opens and the task stays queued.
///
/// A pick that was refunded or marked a no-show since, or a job that has become final, gets no
/// line. The job's status is read here again because a cancel may have closed the lines before this
/// runs. The High alert the release raised stays open until the owner has seen it.
pub const LINE_RETRY_KIND: &str = "picks.line_retry";

/// The task a Confirm queues for the homeowner's accepted-quote email, one per pick (PICK-042).
///
/// It holds the pick, job and business IDs only, and is keyed by the pick, so the homeowner gets
/// one copy. `intake` handles it.
pub const ACCEPTED_QUOTE_KIND: &str = "picks.accepted_quote";

const RETRY_FAILED: HandlerError = HandlerError("masked line retry failed");

/// What the settle does with a pick stored at `code` for a clearing of `basis` (PICK-022):
/// move it from awaiting confirm, note that an earlier call moved it, or leave
/// any other status alone.
///
/// The settle takes `payments`' cleared [`Releasable`] by reference, and the release then uses the
/// same one up. So no crate can mark a pick paid without `payments`.
///
/// The job moves to Connected before the pick moves. A job in neither Awaiting confirm nor Payment
/// pending can't connect, so its pick ends through `connect::end_pending`.
///
/// Only a pick still waiting for its business is moved, under its row lock, and its audit row is
/// written in the same transaction. A pick in any other status is left as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettleStep {
    /// Awaiting confirm: move it to `release_status`.
    Move,
    /// Already at `release_status` for this basis.
    Was,
    /// Any other status, or an unknown code: nothing.
    Leave,
}

/// What [`settle`] did with the pick (PICK-022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// Moved from awaiting confirm to `paid` or `free` now; the pick's job.
    Moved(Uuid),
    /// Already `paid` or `free` for the clearing's basis (an earlier call moved it); the job.
    Was(Uuid),
    /// Unknown, ended, or in any other status: left alone, and nothing is to be released.
    Left,
}

/// Moves the pick `cleared` names from `awaiting_confirm` to `paid` (a paid charge) or `free` (a
/// $0 decision), in the caller's transaction (PICK-022, PRIV-005, BIZ-014).
/// Before it, in the same transaction, its job moves to Connected (`connect::connect_on_settle`:
/// from Payment pending, or both moves from Awaiting confirm, PICK-048), so the release's claim
/// sees Connected; a job in any other status is not settled: the pick ends as
/// `payment_failed` through `connect::end_pending` and the answer is [`Settled::Left`] (the sink
/// queues the FEE-021 refund and releases nothing, PRIV-005).
///
/// # Errors
/// [`PicksError::Database`], [`PicksError::Audit`], [`PicksError::Job`] or
/// [`PicksError::MovedOn`]; nothing is moved then.
pub async fn settle(tx: &mut PgConnection, cleared: &Releasable) -> Result<Settled, PicksError> {
    settle_at(tx, cleared, Timestamp::now()).await
}

/// [`settle`] at `at` (PICK-022): the job's Connected instant, a `payment_failed` end and
/// the accepted-quote task's `run_at` all read `at`, the release instant the caller's clock gave,
/// so a test-control advance reaches day 3's check-in through Connected's `status_at`.
///
/// # Errors
/// As [`settle`].
pub async fn settle_at(
    tx: &mut PgConnection,
    cleared: &Releasable,
    at: Timestamp,
) -> Result<Settled, PicksError> {
    let (pick, want) = (cleared.pick(), release_status(cleared.basis()));
    let row = sqlx::query!(
        r#"SELECT job_id, business_id, status, ended_at IS NOT NULL AS "ended!", tier_index
           FROM picks.pick WHERE id = $1 FOR UPDATE"#,
        pick
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(PicksError::Database))?;
    let Some(row) = row else {
        return Ok(Settled::Left);
    };
    if row.ended {
        return Ok(Settled::Left);
    }
    match settle_step(&row.status, cleared.basis()) {
        SettleStep::Move => {}
        SettleStep::Was => return Ok(Settled::Was(row.job_id)),
        SettleStep::Leave => return Ok(Settled::Left),
    }
    if !connect_on_settle(tx, row.job_id, at).await? {
        let by = (Actor::System, at);
        end_pending(tx, (pick, row.job_id), PendingEnd::PaymentFailed, by).await?;
        return Ok(Settled::Left);
    }
    sqlx::query!(
        "UPDATE picks.pick SET status = $2 WHERE id = $1",
        pick,
        want.code()
    )
    .execute(&mut *tx)
    .await
    .map_err(database_failure(PicksError::Database))?;
    let entry = AuditEntry {
        actor: Actor::System,
        action: settle_action(cleared.basis()),
        subject_kind: "picks.pick",
        subject_id: pick,
        change: Change::Action,
    };
    audit(tx, &entry).await.map_err(|_| PicksError::Audit)?;
    let parties = (row.job_id, row.business_id);
    after_move(tx, pick, (parties, at), row.tier_index).await?;
    Ok(Settled::Moved(row.job_id))
}

/// PICK-042, PICK-026, PICK-038: in the settle's transaction, once the pick is
/// `paid` or `free`, queues the accepted-quote email and the loss notice to every other quoter
/// (`aftermath::lost_notices`, on the homeowner's `tier` of a tiers quote, default settings).
async fn after_move(
    tx: &mut PgConnection,
    pick: Uuid,
    ((job, business), at): ((Uuid, Uuid), Timestamp),
    tier: Option<i16>,
) -> Result<(), PicksError> {
    queue_accepted_quote(tx, pick, (job, business), at).await?;
    let tier = tier.map(usize::try_from).and_then(Result::ok);
    lost_notices(tx, pick, tier, LossSettings::default())
        .await
        .map(drop)
}

/// PICK-042: queues the accepted-quote email's task for `pick` of `job` and `business` in
/// the settle's transaction, IDs only (PRIV-002), once per pick, due at `at`.
async fn queue_accepted_quote(
    tx: &mut PgConnection,
    pick: Uuid,
    (job, business): (Uuid, Uuid),
    at: Timestamp,
) -> Result<(), PicksError> {
    let payload = json!({"pick": pick, "job": job, "business": business});
    let mut task = NewTask::new(ACCEPTED_QUOTE_KIND, payload, at);
    task.dedupe_key = Some(format!("{ACCEPTED_QUOTE_KIND}.{pick}"));
    enqueue(tx, &task)
        .await
        .map(|_| ())
        .map_err(|_| PicksError::Database)
}

/// A job's accepted pick: the pick and the business whose quote the homeowner accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcceptedPick {
    /// The pick, `paid` or `free`.
    pub pick: Uuid,
    /// The business whose quote it is.
    pub business: Uuid,
}

/// PICK-042, PICK-011: `job`'s pick that is `paid` or `free` now and not ended (at most one:
/// a job's pick settles once), or none; the quote page shows its quote and the accepted-quote
/// email goes only while this answers that pick.
///
/// # Errors
/// [`PicksError::Database`].
pub async fn accepted_pick(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Option<AcceptedPick>, PicksError> {
    let row = sqlx::query!(
        "SELECT id, business_id FROM picks.pick
         WHERE job_id = $1 AND status = ANY($2) AND ended_at IS NULL
         ORDER BY picked_at DESC LIMIT 1",
        job,
        &release_shown_codes()
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(PicksError::Database))?;
    Ok(row.map(|r| AcceptedPick {
        pick: r.id,
        business: r.business_id,
    }))
}

/// The caller notice for the verified web request. Use the release's contact
/// choice and ask for the same locked release and live line as the text worker.
///
/// # Errors
/// A failed read or render in the caller's transaction.
pub async fn web_call_notice(
    db: &mut PgConnection,
    (job, homeowner): (Uuid, Uuid),
    language: (laftly_messaging::api::Language, bool),
    now: Timestamp,
) -> Result<Option<String>, PicksError> {
    let Some(pick) = accepted_pick(db, job).await? else {
        return Ok(None);
    };
    let bound = crate::models::release_binding(db, pick.pick, &release_shown_codes()).await?;
    let Some(bound) = bound.filter(|b| b.contact == homeowner && b.business == pick.business)
    else {
        return Ok(None);
    };
    let row = laftly_jobs::api::current(db, job)
        .await
        .map_err(|_| PicksError::Job)?;
    if !crate::status::connected(row.status) {
        return Ok(None);
    }
    let call = laftly_calls::api::WhosCalling {
        pick: pick.pick,
        job,
        job_number: laftly_jobs::api::job_number(db, job)
            .await
            .map_err(|_| PicksError::Job)?,
        business: pick.business,
        homeowner,
        email_contact: bound.email_chosen,
        emergency: row.emergency,
    };
    let release: laftly_calls::api::CallRelease = |db, call| Box::pin(calling_release(db, call));
    laftly_calls::api::page_call_notice(db, &call, release, language, now)
        .await
        .map_err(|_| PicksError::Database)
}

/// TXT-027: the current pick's release time for a delayed caller notice.
/// Lock the pick through enqueue so a no-show cannot transfer its notice to a
/// replacement. The request itself need not be open.
///
/// # Errors
/// [`laftly_calls::api::CallsError::Database`] on a failed read.
pub async fn calling_release(
    db: &mut PgConnection,
    call: laftly_calls::api::WhosCalling,
) -> Result<Option<Timestamp>, laftly_calls::api::CallsError> {
    let released = sqlx::query_scalar!(
        "SELECT r.released_at FROM picks.release r JOIN picks.pick p ON p.id = r.pick_id
         WHERE r.pick_id = $1 AND r.job_id = $2 AND r.business_id = $3 AND r.contact_id = $4
           AND p.status = ANY($5) AND p.ended_at IS NULL FOR SHARE OF p",
        call.pick,
        call.job,
        call.business,
        call.homeowner,
        &release_shown_codes()
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(laftly_calls::api::CallsError::Database))?;
    Ok(released.map(|at| at.to_jiff()))
}

/// The [`LINE_RETRY_KIND`] handler: opens the released job's masked line from `masked` for the
/// release row's bound contact, only when this pick has no line of its own (one given at or after
/// its release, so a reconnected job gets its second line) and the pick is still `paid` or
/// `free` (`status::shows_release`; a no-show or fraud-refunded pick gets nothing) and the job is
/// not final (a cancel, PROBLEM or NO that ran first leaves no line to open) (CALL-001,
/// CALL-009, CALL-010). Safe to run twice: once its line exists it does nothing.
///
/// # Errors
/// A [`HandlerError`] when the payload has no pick or the line still fails to open; the worker
/// retries it and dead-letters it after its attempts.
pub async fn retry_line(
    pool: PgPool,
    masked: MaskedPool,
    task: Claimed,
    at: Timestamp,
) -> Result<(), HandlerError> {
    let pick = task.payload["pick"]
        .as_str()
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(HandlerError("line retry is missing a pick"))?;
    let mut conn = pool.acquire().await.map_err(|_| RETRY_FAILED)?;
    let bound = sqlx::query!(
        r#"SELECT r.job_id, r.business_id, r.contact_id, r.released_at,
             p.status = ANY($2) AS "shown!"
           FROM picks.release r JOIN picks.pick p ON p.id = r.pick_id WHERE r.pick_id = $1"#,
        pick,
        &release_shown_codes()
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| RETRY_FAILED)?;
    let Some(bound) = bound.filter(|b| b.shown) else {
        return Ok(());
    };
    let own = (bound.job_id, bound.business_id, bound.contact_id);
    let mut tx = conn.begin().await.map_err(|_| RETRY_FAILED)?;
    let ended = line_job_final(&mut tx, bound.job_id).await;
    if ended.map_err(|_| RETRY_FAILED)?
        || pick_has_line(&mut tx, own, bound.released_at.to_jiff())
            .await
            .map_err(|_| RETRY_FAILED)?
    {
        return Ok(());
    }
    open_own_line(tx, &masked, own, at).await
}

/// CALL-001, CALL-009: opens the line of a pick that has none of its own, for the
/// release's `(job, business, contact)`. `assign_number` answers a job's open line again, so
/// when it answers the newest earlier line of the same three (`calls::api::job_line`), that
/// earlier connection's line is still open and nothing was opened: the retry fails and stays
/// queued until the line is closed. Another business's open line fails in `assign_number`.
async fn open_own_line(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    masked: &MaskedPool,
    (job, business, homeowner): (Uuid, Uuid, Uuid),
    at: Timestamp,
) -> Result<(), HandlerError> {
    let earlier = job_line(&mut tx, (job, business, homeowner))
        .await
        .map_err(|_| RETRY_FAILED)?
        .map(|(id, _)| id);
    let connected = Connected {
        job,
        homeowner,
        business,
    };
    assign_pick_line(tx, masked, connected, at, earlier)
        .await
        .map_err(|_| RETRY_FAILED)
}

/// CALL-017, OPS-004: both callers have only locked and read the job and pool.
/// On NoFreePin the assignment savepoint contains just the deduplicated pool
/// alert. Commit it under the existing locks, then report failure for retry.
/// Any other error or a retry finding the previous line rolls back.
pub(crate) async fn assign_pick_line(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    masked: &MaskedPool,
    job: Connected,
    at: Timestamp,
    earlier: Option<Uuid>,
) -> Result<(), PicksError> {
    let outcome = match assign_number(&mut tx, masked, job, at).await {
        Ok(line) if Some(line.id()) != earlier => Ok(()),
        Err(CallsError::NoFreePin) => Err(PicksError::Database),
        _ => return Err(PicksError::Database),
    };
    tx.commit()
        .await
        .map_err(database_failure(PicksError::Database))?;
    outcome
}

/// CALL-009, CALL-010: in the caller's transaction, takes `calls`'
/// line-assignment lock, then job `job`'s row lock (`jobs::api::lock_for_quote_change`), and
/// answers whether the job is final (cancelled, closed, done, closed early or not covered). Both
/// locks hold to the transaction's end, so a line the caller then opens in it with
/// `assign_number` never follows a cancel or close that committed first, and a cancel or close
/// waiting on the job's lock runs after the line is stored and closes it. Lock order: the
/// line-assignment lock, then the job; the release claim takes pick, payment, job and never it.
///
/// # Errors
/// [`PicksError::Database`] or [`PicksError::Job`].
pub(crate) async fn line_job_final(tx: &mut PgConnection, job: Uuid) -> Result<bool, PicksError> {
    hold_line_assignments(tx)
        .await
        .map_err(|_| PicksError::Database)?;
    lock_for_quote_change(tx, job)
        .await
        .map(|status| status.is_final())
        .map_err(|_| PicksError::Job)
}

#[cfg(test)]
mod tests {
    //! `retry_line` opens a released pick's line only while the pick is paid or free.
    //! The pick and release rows are seeded in this crate's own schema; fake IDs and numbers.

    use jiff::Timestamp;
    use laftly_adapters::api::{MaskedPool, TwilioConfig};
    use laftly_calls::api::job_had_line;
    use laftly_core::api::{Claimed, Settings};
    use laftly_ops::api::Actor;
    use serde_json::json;
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::{LINE_RETRY_KIND, retry_line};
    use crate::status::PickStatus;

    /// A masked pool of one fake number.
    fn masked() -> MaskedPool {
        let pairs: Vec<(String, String)> = [
            ("LAFTLY_APP_ENV", "dev"),
            ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
            (
                "LAFTLY_TWILIO_ACCOUNT_SID",
                "AC00000000000000000000000000000000",
            ),
            ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
            (
                "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
                "VA00000000000000000000000000000001",
            ),
            ("LAFTLY_MASKED_POOL_SIZE", "1"),
            ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let settings = Settings::from_pairs(pairs.clone()).expect("settings");
        TwilioConfig::from_settings(&settings, pairs)
            .expect("pool")
            .pool()
            .clone()
    }

    /// A released pick at `status`, its release row bound to a fake contact: `(pick, job)`.
    async fn released(db: &mut PgConnection, status: PickStatus) -> (Uuid, Uuid) {
        let business = laftly_businesses::api::create(db, false, Timestamp::now())
            .await
            .expect("business");
        let job = laftly_jobs::api::create(db, Timestamp::now(), false, Actor::System)
            .await
            .expect("job");
        let pick = sqlx::query_scalar!(
            "INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, picked_at) \
             VALUES ($1, $2, 1, 'page', $3, now()) RETURNING id",
            job,
            business,
            status.code(),
        )
        .fetch_one(&mut *db)
        .await
        .expect("pick");
        sqlx::query!(
            "INSERT INTO picks.release (pick_id, job_id, business_id, basis, released_at, \
             contact_id, mail_chosen) VALUES ($1, $2, $3, 'paid', now(), $4, false)",
            pick,
            job,
            business,
            Uuid::from_u128(0x0254_0b01),
        )
        .execute(&mut *db)
        .await
        .expect("release");
        (pick, job)
    }

    fn task(pick: Uuid) -> Claimed {
        Claimed {
            id: 1,
            kind: LINE_RETRY_KIND.to_owned(),
            payload: json!({"pick": pick}),
            attempts: 1,
        }
    }

    /// TD-PICK-50 (CALL-001, PRIV-005): a released pick that is now a no-show or
    /// fraud-refunded gets no line from the retry; a paid one does.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_pick_50_the_line_retry_opens_only_for_a_paid_or_free_pick(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        for status in [PickStatus::NoShow, PickStatus::FraudRefunded] {
            let (pick, job) = released(&mut db, status).await;
            retry_line(pool.clone(), masked(), task(pick), Timestamp::now())
                .await
                .expect("nothing");
            let had = job_had_line(&mut db, job).await.expect("line");
            assert!(!had, "{status:?}");
        }
        let (pick, job) = released(&mut db, PickStatus::Paid).await;
        retry_line(pool.clone(), masked(), task(pick), Timestamp::now())
            .await
            .expect("opened");
        assert!(job_had_line(&mut db, job).await.expect("line"));
    }
    /// TD-CALL-27 (CALL-009, CALL-010): a paid pick's retry for a job cancelled before it
    /// ran opens no line.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_call_27_the_line_retry_opens_nothing_for_a_final_job(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let (pick, job) = released(&mut db, PickStatus::Paid).await;
        let status = laftly_jobs::api::current(&mut db, job)
            .await
            .expect("job")
            .status;
        let to = laftly_jobs::api::JobStatus::Cancelled;
        let moved =
            laftly_jobs::api::move_to(&mut db, job, (status, to), Timestamp::now(), Actor::System)
                .await
                .expect("moved");
        assert!(moved.applied().is_some(), "cancelled");
        retry_line(pool.clone(), masked(), task(pick), Timestamp::now())
            .await
            .expect("nothing");
        assert!(!job_had_line(&mut db, job).await.expect("line"));
    }
}
