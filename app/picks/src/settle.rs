//! The settle and the masked-line retry (PICK-022, PRIV-005, BIZ-014, CALL-001; D-1564, D-1688,
//! D-1739).
//!
//! [`settle`] is the only code that moves a pick to `paid` or `free`. It takes `payments`'
//! cleared [`Releasable`] by reference, never a bare basis, so no crate can mark a pick paid or
//! free without `payments`' clearance (a verified succeeded charge or a recorded $0 decision);
//! the release then consumes the same `Releasable` through the minter. It moves only an
//! `awaiting_confirm` pick that has not ended, under the pick's row lock, with one audit row in
//! the caller's transaction, and leaves every other status alone ([`Settled`]); a pick already
//! `paid` or `free` for this basis answers [`Settled::Was`], so a restart between the settle's
//! commit and the release's claim releases on the retry (D-1739).
//!
//! [`retry_line`] is the [`LINE_RETRY_KIND`] handler `release` queues when a shown release's
//! masked line fails to open (D-1688). It opens the line from the release row's bound contact
//! (T253) only when this pick has none of its own (`calls::api::pick_has_line`: a line of the
//! release's job, business and contact given at or after the release; T667, D-4349), so a line
//! closed after 30 days is never reopened, a job connected again after a return gets its second
//! line, and an earlier connection's closed line is left closed; while that earlier line is still
//! open the retry opens nothing and fails, so it stays queued; only while the pick
//! is still `paid` or `free` (`status::release_shown_codes`, D-2017), and never for a job in a
//! final status (`jobs::api::current`, D-4338: a cancel's close may have run first); a failure is the task's
//! error, so the worker's retries and dead letter apply, and the release's High alert stays.
//!
//! The move is the Confirm (PICK-042, T388, D-3074): in the same transaction [`settle`] queues one
//! [`ACCEPTED_QUOTE_KIND`] task (pick, job and business IDs only, deduped per pick), whose
//! handler (`intake`'s) emails the homeowner a copy of the accepted quote; [`accepted_pick`] is the
//! read of a job's `paid` or `free` pick that handler and the quote page use. In the same
//! transaction it queues the loss notice to every other quoter (`aftermath::lost_notices`,
//! PICK-026, PICK-038, D-1575, D-4361).
//!
//! The settle also connects the job (D-2930, D-4349): in its transaction the job moves to
//! Connected before the pick moves (`connect::connect_on_settle`); a job not in Awaiting confirm
//! or Payment pending ends the pick through `connect::end_pending` and answers [`Settled::Left`].

use askhava_adapters::api::MaskedPool;
use askhava_calls::api::{
    CallsError, Connected, assign_number, hold_line_assignments, job_line, pick_has_line,
};
use askhava_core::api::{Claimed, HandlerError, NewTask, enqueue};
use askhava_jobs::api::lock_for_quote_change;
use askhava_ops::api::{Actor, AuditEntry, Change, audit};
use askhava_payments::api::Releasable;
use jiff::Timestamp;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::aftermath::{LossSettings, lost_notices};
use crate::connect::{PendingEnd, connect_on_settle, end_pending};
use crate::models::PicksError;
use crate::status::{release_shown_codes, release_status, settle_action, settle_step};

/// The masked-line retry task a failed line queues, one per pick (CALL-001, D-1688).
pub const LINE_RETRY_KIND: &str = "picks.line_retry";

/// The task a Confirm queues for the homeowner's accepted-quote email, one per pick (PICK-042).
pub const ACCEPTED_QUOTE_KIND: &str = "picks.accepted_quote";

const RETRY_FAILED: HandlerError = HandlerError("masked line retry failed");

/// What the settle does with a pick stored at `code` for a clearing of `basis` (PICK-022,
/// D-1564, D-1739): move it from awaiting confirm, note that an earlier call moved it, or leave
/// any other status alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettleStep {
    /// Awaiting confirm: move it to `release_status`.
    Move,
    /// Already at `release_status` for this basis.
    Was,
    /// Any other status, or an unknown code: nothing.
    Leave,
}

/// What [`settle`] did with the pick (PICK-022, D-1564).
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
/// $0 decision), in the caller's transaction (PICK-022, PRIV-005, BIZ-014, D-1564, D-1739).
/// Before it, in the same transaction, its job moves to Connected (`connect::connect_on_settle`:
/// from Payment pending, or both moves from Awaiting confirm, PICK-048), so the release's claim
/// sees Connected (D-2930, D-4349); a job in any other status is not settled: the pick ends as
/// `payment_failed` through `connect::end_pending` and the answer is [`Settled::Left`] (the sink
/// queues the FEE-021 refund and releases nothing, PRIV-005).
///
/// # Errors
/// [`PicksError::Database`], [`PicksError::Audit`], [`PicksError::Job`] or
/// [`PicksError::MovedOn`]; nothing is moved then.
pub async fn settle(tx: &mut PgConnection, cleared: &Releasable) -> Result<Settled, PicksError> {
    settle_at(tx, cleared, Timestamp::now()).await
}

/// [`settle`] at `at` (PICK-022, D-5836): the job's Connected instant, a `payment_failed` end and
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
    .map_err(|_| PicksError::Database)?;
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
    .map_err(|_| PicksError::Database)?;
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

/// PICK-042, PICK-026, PICK-038, D-1575, D-4361: in the settle's transaction, once the pick is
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

/// PICK-042, D-3074: queues the accepted-quote email's task for `pick` of `job` and `business` in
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

/// PICK-042, PICK-011, D-3074: `job`'s pick that is `paid` or `free` now and not ended (at most one:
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
    .map_err(|_| PicksError::Database)?;
    Ok(row.map(|r| AcceptedPick {
        pick: r.id,
        business: r.business_id,
    }))
}

/// TXT-027, D-4349: the current pick's release time for a delayed caller notice.
/// Lock the pick through enqueue so a no-show cannot transfer its notice to a
/// replacement. The request itself need not be open (D-6949).
///
/// # Errors
/// [`askhava_calls::api::CallsError::Database`] on a failed read.
pub async fn calling_release(
    db: &mut PgConnection,
    call: askhava_calls::api::WhosCalling,
) -> Result<Option<Timestamp>, askhava_calls::api::CallsError> {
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
    .map_err(|_| askhava_calls::api::CallsError::Database)?;
    Ok(released.map(|at| at.to_jiff()))
}

/// The [`LINE_RETRY_KIND`] handler: opens the released job's masked line from `masked` for the
/// release row's bound contact, only when this pick has no line of its own (one given at or after
/// its release, so a reconnected job gets its second line; D-4349) and the pick is still `paid` or
/// `free` (`status::shows_release`; a no-show or fraud-refunded pick gets nothing) and the job is
/// not final (a cancel, PROBLEM or NO that ran first leaves no line to open; D-4338) (CALL-001,
/// CALL-009, CALL-010, D-1688, D-2017). Safe to run twice: once its line exists it does nothing.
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

/// CALL-001, CALL-009, D-4349: opens the line of a pick that has none of its own, for the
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
    tx.commit().await.map_err(|_| PicksError::Database)?;
    outcome
}

/// CALL-009, CALL-010, D-4338, D-6194 V06 (T925): in the caller's transaction, takes `calls`'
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
    //! D-2017: `retry_line` opens a released pick's line only while the pick is paid or free.
    //! The pick and release rows are seeded in this crate's own schema; fake IDs and numbers.

    use askhava_adapters::api::{MaskedPool, TwilioConfig};
    use askhava_calls::api::job_had_line;
    use askhava_core::api::{Claimed, Settings};
    use askhava_ops::api::Actor;
    use jiff::Timestamp;
    use serde_json::json;
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::{LINE_RETRY_KIND, retry_line};
    use crate::status::PickStatus;

    /// A masked pool of one fake number.
    fn masked() -> MaskedPool {
        let pairs: Vec<(String, String)> = [
            ("ASKHAVA_APP_ENV", "dev"),
            ("ASKHAVA_DATABASE_URL", "postgres://fake@localhost/fake"),
            (
                "ASKHAVA_TWILIO_ACCOUNT_SID",
                "AC00000000000000000000000000000000",
            ),
            ("ASKHAVA_TWILIO_AUTH_TOKEN", "fake-auth-token"),
            (
                "ASKHAVA_TWILIO_VERIFY_SERVICE_SID",
                "VA00000000000000000000000000000001",
            ),
            ("ASKHAVA_MASKED_POOL_SIZE", "1"),
            ("ASKHAVA_MASKED_NUMBERS", "+15005550100"),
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
        let business = askhava_businesses::api::create(db, false, Timestamp::now())
            .await
            .expect("business");
        let job = askhava_jobs::api::create(db, Timestamp::now(), false, Actor::System)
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

    /// TD-PICK-50, D-2017 (CALL-001, PRIV-005): a released pick that is now a no-show or
    /// fraud-refunded gets no line from the retry; a paid one does.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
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
    /// TD-CALL-27, D-4338 (CALL-009, CALL-010): a paid pick's retry for a job cancelled before it
    /// ran opens no line.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn td_call_27_the_line_retry_opens_nothing_for_a_final_job(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let (pick, job) = released(&mut db, PickStatus::Paid).await;
        let status = askhava_jobs::api::current(&mut db, job)
            .await
            .expect("job")
            .status;
        let to = askhava_jobs::api::JobStatus::Cancelled;
        let moved =
            askhava_jobs::api::move_to(&mut db, job, (status, to), Timestamp::now(), Actor::System)
                .await
                .expect("moved");
        assert!(moved.applied().is_some(), "cancelled");
        retry_line(pool.clone(), masked(), task(pick), Timestamp::now())
            .await
            .expect("nothing");
        assert!(!job_had_line(&mut db, job).await.expect("line"));
    }
}
