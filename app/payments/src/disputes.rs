//! Records bank disputes, tells the owner, and sends the evidence before the due date.
//!
//! [`record_dispute`] writes each dispute once in the ledger: the amount plus Stripe's $15 fee. The
//! evidence pack holds IDs and times only, and goes 2 days before the due date ([`SUBMIT_BEFORE`]),
//! but only for a dispute marked by [`mark_auto_submit`]. `picks` decides that, because `payments`
//! can't read picks or calls. An unmarked dispute waits for the owner, and
//! [`record_pick_owner_submission`] records that they answered it in Stripe.
//!
//! A dispute row blocks every refund of its charge. A mark and its task are written together, as
//! are a submission and its fee, so neither can stand alone.
//!
//! Requirements: FEE-026, FEE-027, FEE-042, FEE-050, PRIV-027, SEC-006.

// How the evidence goes out. A new dispute queues two runs for `picks`, one at
// once and one at the due date less `SUBMIT_BEFORE`, so a call made after the
// dispute opened still counts. If either run marks the dispute, the submit task
// sends it.
// The owner's page shows only the disputes of the pick it is about
// (`disputes_of`). Their press locks the dispute's row and refuses one that
// belongs to another pick, because marking the wrong dispute would stop its own
// evidence for good.

use std::future::Future;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, EvidenceState, IdempotencyKey};
use laftly_core::api::{HandlerError, NewTask, enqueue};
use laftly_ops::api::{
    Actor, AuditEntry, Change, NewAlert, Severity, audit, raise_alert, raise_alert_once,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::ledger::{EntryKind, LedgerEntry, LedgerError, NewEntry, dispute_key, ledger_append};
use crate::models::{DisputeOpened, DisputeView, EvidencePack, MoneyEventError, OwnerSubmission};

/// FEE-027, FEE-050: Stripe's dispute fee, recorded with the disputed amount, and the countering
/// fee recorded when evidence is submitted.
pub const DISPUTE_FEE_CENTS: i64 = 1500;
/// FEE-027: auto-submitted evidence goes this long before Stripe's due date.
pub const SUBMIT_BEFORE: SignedDuration = SignedDuration::from_hours(48);
/// The `core.task` kind that submits a marked dispute's evidence (FEE-027).
pub const SUBMIT_KIND: &str = "payments.dispute_submit";
/// FEE-050: the `core.task` kind of `picks`' handler that judges a dispute's auto-submit
/// condition; payload `{"dispute": "dp_…", "pick": <uuid>}`.
pub const DISPUTE_OPENED_KIND: &str = "picks.dispute_opened";
/// The audit action and alert kind of a new dispute (FEE-027).
pub const DISPUTE_ACTION: &str = "payments.dispute_opened";
/// The idempotency action the evidence submission's Stripe key is derived under (SEC-018).
pub const EVIDENCE_ACTION: &str = "payments.dispute_evidence";
const DISPUTE_SUBJECT: &str = "payments.dispute";

/// Submitting a dispute's evidence to Stripe (`POST /v1/disputes/{id}` with `submit=true`).
pub trait DisputeStripe {
    /// Reads the submission count and response status for this dispute on this intent.
    fn read_evidence_state(
        &self,
        dispute: &str,
        intent: &str,
    ) -> impl Future<Output = Result<EvidenceState, AdapterError>> + Send;

    /// Sends `form` as the evidence of `dispute` (`dp_…`) and submits it.
    fn submit_evidence(
        &self,
        idempotency: &IdempotencyKey,
        dispute: &str,
        form: &[(&'static str, String)],
    ) -> impl Future<Output = Result<(), AdapterError>> + Send;
}

#[track_caller]
fn db<T>(result: Result<T, sqlx::Error>) -> Result<T, MoneyEventError> {
    result.map_err(laftly_core::api::database_failure(
        MoneyEventError::Database,
    ))
}

/// FEE-027: records a `charge.dispute.created` once. A new dispute writes one ledger `dispute`
/// entry of the amount plus [`DISPUTE_FEE_CENTS`], an audit row, a High alert to the owner and the
/// [`SUBMIT_KIND`] task at the due date less [`SUBMIT_BEFORE`], and two [`DISPUTE_OPENED_KIND`]
/// runs, now and at that same time (FEE-050). An existing dispute returns `false`, even when
/// gaining its first usable deadline. To block refunds (FEE-026), the insert holds
/// the pick's `pick_intent` row lock, as a refund claim does, so the two never interleave.
/// Both `dp_` and `du_` dispute IDs are accepted, as in the dispute table.
///
/// # Errors
/// [`MoneyEventError::UnknownCharge`] for a bad ID, nonpositive amount or unmatched intent.
/// [`MoneyEventError::NoEvidence`] for a pick without an evidence row.
/// [`MoneyEventError::Ledger`] for an invalid entry, including [`LedgerError::Amount`] when
/// the fee would overflow the ledger amount. This check precedes any write transaction.
/// [`MoneyEventError::Database`] for a failed database operation.
pub async fn record_dispute(
    pool: &PgPool,
    opened: &DisputeOpened<'_>,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    let fields = (opened.dispute, opened.payment_intent, opened.amount_cents);
    record_opening(pool, fields, Some(opened.due_at), now).await
}

/// A verified opening with or without a deadline. The refund block and ledger entry
/// never depend on a deadline. Only the reminder and evidence sender require one.
pub(crate) async fn record_opening(
    pool: &PgPool,
    (dispute, intent, amount): (&str, &str, i64),
    due_at: Option<Timestamp>,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    let amount_cents = dispute_ledger_amount(dispute, intent, amount)?;

    let mut tx = db(pool.begin().await)?;
    let (pick, business, job) = disputed_charge(&mut tx, intent).await?;
    db(laftly_core::api::lock_retention_source(&mut tx).await)?;
    let inserted = db(sqlx::query_scalar!(
        "INSERT INTO payments.dispute (stripe_dispute_id, pick_id, amount_cents, due_at, opened_at)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (stripe_dispute_id) DO NOTHING RETURNING id",
        dispute,
        pick,
        amount,
        due_at.map(|at| at.to_sqlx()) as _,
        now.to_sqlx() as _,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    let Some(id) = inserted else {
        attach_deadline(&mut tx, (dispute, pick, amount), due_at, now).await?;
        db(tx.commit().await)?;
        return Ok(false);
    };
    let key = dispute_key("dispute", dispute);
    let entry = LedgerEntry::new(NewEntry {
        kind: EntryKind::Dispute,
        business: Some(business),
        job: Some(job),
        amount_cents,
        stripe_id: Some(dispute),
        idempotency_key: &key,
    })?;
    ledger_append(&mut tx, &entry).await?;
    announce(&mut tx, id, due_at.is_none().then_some(pick)).await?;
    let judge = (id, dispute, pick);
    queue_opened(&mut tx, judge, now, "").await?;
    if let Some(due) = due_at {
        queue_deadline(&mut tx, judge, due).await?;
    }
    db(tx.commit().await)?;
    Ok(true)
}

/// Fill a missing evidence deadline once, without recording the dispute again.
async fn attach_deadline(
    conn: &mut PgConnection,
    (dispute, pick, amount): (&str, Uuid, i64),
    due_at: Option<Timestamp>,
    now: Timestamp,
) -> Result<(), MoneyEventError> {
    // An escalation can reach us before the event carrying the evidence date.
    let Some(due) = due_at.filter(|at| *at > now) else {
        return Ok(());
    };
    let updated = db(sqlx::query_scalar!(
        "UPDATE payments.dispute SET due_at = $4
              WHERE stripe_dispute_id = $1 AND pick_id = $2 AND amount_cents = $3
                AND due_at IS NULL AND submitted_at IS NULL RETURNING id",
        dispute,
        pick,
        amount,
        due.to_sqlx() as _,
    )
    .fetch_optional(&mut *conn)
    .await)?;
    if let Some(id) = updated {
        // The opening check may already have run while automatic submission was disabled.
        let judge = (id, dispute, pick);
        queue_opened(conn, judge, now, ".dated").await?;
        queue_deadline(conn, judge, due).await?;
    }
    Ok(())
}

fn vendor_id(id: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| {
        id.strip_prefix(p).is_some_and(|rest| {
            !rest.is_empty() && rest.len() <= 200 && rest.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    })
}

/// FEE-027: the High alert kind of a `charge.dispute.created` whose PaymentIntent a
/// pick holds before that pick's FEE-042 evidence row exists; one open per pick (subject
/// `payments.pick_intent`), raised while the route answers 500 so Stripe resends.
pub const DISPUTE_EARLY_ALERT: &str = "payments.dispute_before_evidence";

/// The pick, business and job of the charge made through `intent`, from its FEE-042 evidence row,
/// with the pick's `pick_intent` row locked `FOR UPDATE` (as a refund claim takes it, FEE-026); no
/// evidence row is [`not_recorded`]'s error.
///
/// A dispute on a PaymentIntent a pick holds whose FEE-042 evidence row is not stored yet (the
/// success booking never finished) records nothing and is [`MoneyEventError::NoEvidence`], so the
/// route alerts and Stripe resends, never dropped.
async fn disputed_charge(
    conn: &mut PgConnection,
    intent: &str,
) -> Result<(Uuid, Uuid, Uuid), MoneyEventError> {
    let charge = db(sqlx::query!(
        "SELECT e.pick_id, e.business_id, e.job_id
           FROM payments.charge_evidence e JOIN payments.pick_intent p ON p.pick_id = e.pick_id
          WHERE e.stripe_intent_id = $1 FOR UPDATE OF p",
        intent,
    )
    .fetch_optional(&mut *conn)
    .await)?;
    match charge {
        Some(c) => Ok((c.pick_id, c.business_id, c.job_id)),
        None => Err(not_recorded(conn, intent).await),
    }
}

/// Why a dispute on `intent` matched no evidence row: [`MoneyEventError::NoEvidence`] when a pick
/// holds the PaymentIntent (its evidence is not stored yet), else
/// [`MoneyEventError::UnknownCharge`]; a failed read is `Database`.
async fn not_recorded(conn: &mut PgConnection, intent: &str) -> MoneyEventError {
    let held = sqlx::query_scalar!(
        "SELECT pick_id FROM payments.pick_intent WHERE stripe_intent_id = $1",
        intent,
    )
    .fetch_optional(conn)
    .await;
    match held {
        Ok(Some(pick)) => MoneyEventError::NoEvidence(pick),
        Ok(None) => MoneyEventError::UnknownCharge,
        Err(_) => MoneyEventError::Database,
    }
}

/// PICK-022, PRIV-005, FEE-050: in the caller's transaction, share-locks pick
/// `pick`'s `pick_intent` row (`FOR SHARE`; [`record_dispute`] takes it `FOR UPDATE`), then
/// answers whether a dispute is recorded for the pick; a pick with no intent (a $0 fee decision)
/// has no charge to dispute and answers `false`. The release claim asks it under the pick's lock
/// (pick before `pick_intent`, as the fraud end and "Can't take it"), so a dispute that committed
/// first ends the claim and one that waits on the claim's lock commits after the release.
///
/// # Errors
/// [`MoneyEventError::Database`].
pub async fn charge_disputed(conn: &mut PgConnection, pick: Uuid) -> Result<bool, MoneyEventError> {
    db(sqlx::query_scalar!(
        "SELECT pick_id FROM payments.pick_intent WHERE pick_id = $1 FOR SHARE",
        pick
    )
    .fetch_optional(&mut *conn)
    .await)?;
    db(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM payments.dispute WHERE pick_id = $1) AS "disputed!""#,
        pick
    )
    .fetch_one(conn)
    .await)
}

/// Install the reminder and evidence tasks together when a deadline first becomes known.
async fn queue_deadline(
    conn: &mut PgConnection,
    judge: (Uuid, &str, Uuid),
    due: Timestamp,
) -> Result<(), MoneyEventError> {
    let at = due - SUBMIT_BEFORE;
    queue_opened(conn, judge, at, ".due").await?;
    queue_submit(conn, judge.0, at, "").await
}

/// Queues the [`SUBMIT_KIND`] task of dispute `id` at `at`, once per `suffix`.
async fn queue_submit(
    conn: &mut PgConnection,
    id: Uuid,
    at: Timestamp,
    suffix: &str,
) -> Result<(), MoneyEventError> {
    let mut task = NewTask::new(SUBMIT_KIND, json!({"dispute": id}), at);
    task.dedupe_key = Some(format!("{SUBMIT_KIND}.{id}{suffix}"));
    enqueue(conn, &task)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    Ok(())
}

/// Queues one [`DISPUTE_OPENED_KIND`] run of dispute `id` (`dp_…` `stripe`, of `pick`) at `at`,
/// once per `suffix` (FEE-050).
async fn queue_opened(
    conn: &mut PgConnection,
    (id, stripe, pick): (Uuid, &str, Uuid),
    at: Timestamp,
    suffix: &str,
) -> Result<(), MoneyEventError> {
    let payload = json!({"dispute": stripe, "pick": pick});
    let mut task = NewTask::new(DISPUTE_OPENED_KIND, payload, at);
    task.dedupe_key = Some(format!("{DISPUTE_OPENED_KIND}.{id}{suffix}"));
    enqueue(conn, &task)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    Ok(())
}

/// The audit row (the alert's evidence) and the owner's High alert of dispute `id`.
async fn announce(
    conn: &mut PgConnection,
    id: Uuid,
    undated: Option<Uuid>,
) -> Result<(), MoneyEventError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action: DISPUTE_ACTION,
        subject_kind: DISPUTE_SUBJECT,
        subject_id: id,
        change: Change::Action,
    };
    audit(conn, &entry)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    let (kind, subject) = match undated {
        Some(pick) => (
            "payments.dispute_evidence_date_missing",
            ("payments.pick_intent", pick),
        ),
        None => (DISPUTE_ACTION, (DISPUTE_SUBJECT, id)),
    };
    let alert = NewAlert {
        kind,
        severity: Severity::High,
        subject: Some(subject),
    };
    raise_alert(conn, &alert)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    Ok(())
}

/// Marks `dispute` (`dp_…`) for auto-submit; `picks` calls it once the charge has a recorded
/// release and a call attempt or a 3DS-authenticated payment. A new mark queues its own
/// [`SUBMIT_KIND`] task at the later of `now` and the due date less [`SUBMIT_BEFORE`] (none once
/// due), so a dispute marked after its first task ran, or opened under 2 days before its due date,
/// is still sent (FEE-027, FEE-050). `false` when it is unknown, already marked or already in. The
/// mark and its task commit together in one transaction on `conn` (a savepoint inside a caller's).
///
/// # Errors
/// [`MoneyEventError::Database`].
pub async fn mark_auto_submit(
    conn: &mut PgConnection,
    dispute: &str,
    now: Timestamp,
) -> Result<bool, MoneyEventError> {
    let mut tx = db(conn.begin().await)?;
    let marked = db(sqlx::query!(
        "UPDATE payments.dispute SET auto_submit = true
          WHERE stripe_dispute_id = $1 AND submitted_at IS NULL AND NOT auto_submit
           AND due_at IS NOT NULL
         RETURNING id, due_at",
        dispute,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    let Some(row) = marked else {
        return Ok(false);
    };
    let Some(due) = row.due_at.map(|at| at.to_jiff()) else {
        return Ok(false);
    };
    if now < due {
        queue_submit(&mut tx, row.id, now.max(due - SUBMIT_BEFORE), ".marked").await?;
    }
    db(tx.commit().await)?;
    Ok(true)
}

/// The owner sent `dispute`'s evidence to Stripe by hand; it is never sent automatically after, and
/// the countering fee is recorded once. `false` when already in or an automatic submission is in
/// progress. The submission and fee commit together on `conn` (a savepoint inside a caller's
/// transaction). Used only by tests, because it takes the dispute ID alone: the portal calls
/// [`record_pick_owner_submission`], which also checks that the dispute is that pick's own
/// (FEE-050).
///
/// # Errors
/// `Ledger` or `Database`.
pub async fn record_owner_submission(
    conn: &mut PgConnection,
    dispute: &str,
    at: Timestamp,
) -> Result<bool, MoneyEventError> {
    let mut tx = db(conn.begin().await)?;
    let recorded = submitted(&mut tx, dispute, "owner", at).await?;
    db(tx.commit().await)?;
    Ok(recorded)
}

/// FEE-050, SEC-006: the owner submitted the evidence of `dispute` (`dp_` or `du_`, as
/// stored, no prefix check) himself, recorded only when it is `pick`'s own dispute. In one
/// transaction on `conn` (a savepoint inside a caller's) the dispute row is locked first:
/// unknown or another pick's is `NotThisPick`, one already in is `AlreadyIn`, and a live
/// reservation is `InProgress`. Otherwise the owner submission and one countering fee are written
/// as [`record_owner_submission`] does, `Recorded`. A press racing [`run_dispute_submit`] books
/// one fee: `submitted` writes only while `submitted_at` is null, under the key `countering.{dp_}`.
///
/// # Errors
/// `Ledger` or `Database`.
pub async fn record_pick_owner_submission(
    conn: &mut PgConnection,
    pick: Uuid,
    dispute: &str,
    at: Timestamp,
) -> Result<OwnerSubmission, MoneyEventError> {
    let mut tx = db(conn.begin().await)?;
    let row = db(sqlx::query!(
        r#"SELECT pick_id, submitted_at, submit_until > clock_timestamp() AS "busy?"
             FROM payments.dispute WHERE stripe_dispute_id = $1 FOR UPDATE"#,
        dispute,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    let Some(row) = row.filter(|r| r.pick_id == pick) else {
        return Ok(OwnerSubmission::NotThisPick);
    };
    if row.submitted_at.is_some() {
        return Ok(OwnerSubmission::AlreadyIn);
    }
    if row.busy == Some(true) {
        return Ok(OwnerSubmission::InProgress);
    }
    let answer = if submitted(&mut tx, dispute, "owner", at).await? {
        OwnerSubmission::Recorded
    } else {
        OwnerSubmission::AlreadyIn
    };
    db(tx.commit().await)?;
    Ok(answer)
}

/// Marks the evidence in and appends the countering fee (FEE-050). A local owner record cannot
/// win after an automatic reservation. A positive Stripe count establishes submission, but
/// cannot identify the submitter, so reconciliation records `verified` at observation time.
async fn submitted(
    conn: &mut PgConnection,
    dispute: &str,
    by: &str,
    at: Timestamp,
) -> Result<bool, MoneyEventError> {
    let row = db(sqlx::query!(
        "UPDATE payments.dispute d SET submitted_by = $2, submitted_at = $3, submit_until = NULL
           FROM payments.charge_evidence e
          WHERE d.stripe_dispute_id = $1 AND d.submitted_at IS NULL AND e.pick_id = d.pick_id
            AND ($2 <> 'owner' OR d.submit_until IS NULL OR d.submit_until <= clock_timestamp())
         RETURNING e.business_id, e.job_id",
        dispute,
        by,
        at.to_sqlx() as _,
    )
    .fetch_optional(&mut *conn)
    .await)?;
    let Some(row) = row else {
        return Ok(false);
    };
    let key = dispute_key("countering", dispute);
    let entry = LedgerEntry::new(NewEntry {
        kind: EntryKind::CounteringFee,
        business: Some(row.business_id),
        job: Some(row.job_id),
        amount_cents: DISPUTE_FEE_CENTS,
        stripe_id: Some(dispute),
        idempotency_key: &key,
    })?;
    ledger_append(conn, &entry).await?;
    Ok(true)
}

/// FEE-042, PRIV-027: the evidence pack of the charge of `pick`, from its evidence record and its
/// refund, IDs and timestamps only.
///
/// # Errors
/// [`MoneyEventError::NothingCharged`] or `Database`.
pub async fn evidence_pack(
    conn: &mut PgConnection,
    pick: Uuid,
) -> Result<EvidencePack, MoneyEventError> {
    let row = db(sqlx::query!(
        "SELECT e.stripe_customer_id, e.stripe_intent_id, e.idempotency_label,
                e.authorization_version, e.amount_cents, e.pressed_at, e.charged_at,
                r.stripe_refund_id AS \"refund?\"
           FROM payments.charge_evidence e LEFT JOIN payments.refund r ON r.pick_id = e.pick_id
          WHERE e.pick_id = $1",
        pick,
    )
    .fetch_optional(conn)
    .await)?
    .ok_or(MoneyEventError::NothingCharged)?;
    Ok(EvidencePack {
        customer: row.stripe_customer_id,
        payment_intent: row.stripe_intent_id,
        attempt_label: row.idempotency_label,
        authorization_version: row.authorization_version,
        amount_cents: row.amount_cents,
        pressed_at: row.pressed_at.to_jiff(),
        charged_at: row.charged_at.to_jiff(),
        refund: row.refund,
    })
}

/// Never call Stripe after the deadline, even for an earlier task delivered late.
async fn before_deadline(
    db: &mut PgConnection,
    pick: Uuid,
    due: Option<jiff_sqlx::Timestamp>,
    now: Timestamp,
) -> Result<bool, HandlerError> {
    let Some(due) = due else {
        return Ok(false);
    };
    if now < due.to_jiff() {
        return Ok(true);
    }
    let subject = ("payments.pick_intent", pick);
    raise_alert_once(
        db,
        "payments.dispute_deadline_missed",
        Severity::High,
        subject,
    )
    .await
    .map_err(|_| HandlerError("dispute deadline alert failed"))?;
    Ok(false)
}

/// The [`SUBMIT_KIND`] handler (FEE-027, FEE-050, JOB-006): a dispute marked for auto-submit and
/// not yet in has its evidence pack sent, then is marked in with its countering fee; an unmarked
/// one waits for the owner and one already in is never sent again. Safe to run twice: the Stripe
/// key is derived from the dispute.
///
/// # Errors
/// A fixed sentence when the payload is malformed, Stripe fails (the task runs again) or the
/// database fails.
pub async fn run_dispute_submit(
    pool: &PgPool,
    stripe: &impl DisputeStripe,
    secret: &SecretString,
    payload: &Value,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let failed = HandlerError("dispute evidence could not be submitted");
    let id = payload["dispute"]
        .as_str()
        .and_then(|d| Uuid::parse_str(d).ok());
    let id = id.ok_or(HandlerError("dispute submit task is malformed"))?;
    let mut conn = pool.acquire().await.map_err(|_| failed)?;
    let row = sqlx::query!(
        "SELECT stripe_dispute_id, pick_id, submit_until, due_at FROM payments.dispute
          WHERE id = $1 AND auto_submit AND submitted_at IS NULL",
        id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| failed)?;
    let Some(row) = row else {
        return Ok(());
    };
    if !before_deadline(&mut conn, row.pick_id, row.due_at, now).await? {
        return Ok(());
    }
    let pack = evidence_pack(&mut conn, row.pick_id)
        .await
        .map_err(|_| failed)?;
    drop(conn);
    let dispute = &row.stripe_dispute_id;
    let state = stripe
        .read_evidence_state(dispute, &pack.payment_intent)
        .await
        .map_err(|_| failed)?;
    if state == EvidenceState::Closed || !reserve_submit(pool, id, row.submit_until).await? {
        return Ok(());
    }
    let by = if state == EvidenceState::Submitted {
        "verified"
    } else {
        let key = IdempotencyKey::derive(secret, EVIDENCE_ACTION, &[dispute]);
        stripe
            .submit_evidence(&key, dispute, &pack.form())
            .await
            .map_err(|_| failed)?;
        "auto"
    };
    let mut tx = pool.begin().await.map_err(|_| failed)?;
    submitted(&mut tx, dispute, by, now)
        .await
        .map_err(|_| failed)?;
    tx.commit().await.map_err(|_| failed)
}

/// Arbitrate with both owner APIs after the provider read, before sending. A single
/// committed update claims a minute of database wall time (the adapter timeout is 15 seconds).
/// Matching the prior lease also fences a stale provider read after another attempt. A lost
/// response leaves the lease for retry, which checks Stripe again before taking it over.
async fn reserve_submit(
    pool: &PgPool,
    id: Uuid,
    prior: Option<jiff_sqlx::Timestamp>,
) -> Result<bool, HandlerError> {
    let failed = HandlerError("dispute reservation failed");
    let claim = sqlx::query!(
        "UPDATE payments.dispute SET submit_until = clock_timestamp() + interval '1 minute'
          WHERE id = $1 AND auto_submit AND submitted_at IS NULL
            AND submit_until IS NOT DISTINCT FROM $2
            AND (submit_until IS NULL OR submit_until <= clock_timestamp())",
        id,
        prior as _,
    )
    .execute(pool)
    .await
    .map_err(|_| failed)?;
    if claim.rows_affected() == 1 {
        return Ok(true);
    }
    let pending = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM payments.dispute
           WHERE id = $1 AND auto_submit AND submitted_at IS NULL) AS "pending!""#,
        id,
    )
    .fetch_one(pool)
    .await
    .map_err(|_| failed)?;
    if pending {
        return Err(HandlerError("dispute submission in progress"));
    }
    Ok(false)
}

/// Used only by tests. Every dispute opened at or after `since`, and every earlier one still open
/// (evidence not in, due date not passed before `since`), oldest first, each with the countering
/// fee at stake (FEE-027, FEE-050).
///
/// # Errors
/// [`MoneyEventError::Database`].
pub async fn list_disputes(
    conn: &mut PgConnection,
    since: Timestamp,
) -> Result<Vec<DisputeView>, MoneyEventError> {
    let rows = db(sqlx::query!(
        "SELECT stripe_dispute_id, amount_cents, due_at, auto_submit, submitted_at
           FROM payments.dispute
          WHERE opened_at >= $1 OR (submitted_at IS NULL AND (due_at IS NULL OR due_at >= $1))
          ORDER BY opened_at, stripe_dispute_id",
        since.to_sqlx() as _,
    )
    .fetch_all(conn)
    .await)?;
    Ok(rows
        .into_iter()
        .map(|r| DisputeView {
            dispute: r.stripe_dispute_id,
            amount_cents: r.amount_cents,
            due_at: r.due_at.map(|at| at.to_jiff()),
            auto_submit: r.auto_submit,
            submitted_at: r.submitted_at.map(|t| t.to_jiff()),
            fee_at_stake_cents: DISPUTE_FEE_CENTS,
        })
        .collect())
}

/// FEE-027, FEE-050, SEC-006: every dispute of `pick` (evidence in or not), oldest first
/// by `opened_at` then dispute ID, as [`list_disputes`] shows it, for the owner portal's refund
/// review of that pick's charge; empty when it has none. IDs, amounts and times only (PRIV-027).
///
/// # Errors
/// [`MoneyEventError::Database`].
pub async fn disputes_of(
    conn: &mut PgConnection,
    pick: Uuid,
) -> Result<Vec<DisputeView>, MoneyEventError> {
    let rows = db(sqlx::query!(
        "SELECT stripe_dispute_id, amount_cents, due_at, auto_submit, submitted_at
           FROM payments.dispute
          WHERE pick_id = $1
          ORDER BY opened_at, stripe_dispute_id",
        pick,
    )
    .fetch_all(conn)
    .await)?;
    Ok(rows
        .into_iter()
        .map(|r| DisputeView {
            dispute: r.stripe_dispute_id,
            amount_cents: r.amount_cents,
            due_at: r.due_at.map(|at| at.to_jiff()),
            auto_submit: r.auto_submit,
            submitted_at: r.submitted_at.map(|t| t.to_jiff()),
            fee_at_stake_cents: DISPUTE_FEE_CENTS,
        })
        .collect())
}

/// FEE-027: validate the dispute fields and compute the exact fee-inclusive amount.
fn dispute_ledger_amount(dispute: &str, intent: &str, amount: i64) -> Result<i64, MoneyEventError> {
    let ids_ok = vendor_id(dispute, &["dp_", "du_"]) && vendor_id(intent, &["pi_"]);
    if !ids_ok || amount <= 0 {
        return Err(MoneyEventError::UnknownCharge);
    }
    amount
        .checked_add(DISPUTE_FEE_CENTS)
        .ok_or(MoneyEventError::Ledger(LedgerError::Amount))
}
