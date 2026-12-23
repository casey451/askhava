//! Bank disputes: Casey is alerted, the ledger records each dispute once as its amount plus the
//! $15 Stripe fee, and the evidence pack, built from the charge's FEE-042 record with IDs and
//! timestamps only, is sent 2 days before the due date when T191 marked the dispute for auto-submit
//! (FEE-026, FEE-027, FEE-042, FEE-050, PRIV-027, D-1543, D-1544).
//!
//! `payments` cannot read picks or calls (D-491), so FEE-050's condition (a recorded release and a
//! call attempt, or a 3DS-authenticated payment) is T191's, which calls [`mark_auto_submit`]; an
//! unmarked dispute waits for Casey, who counters in Stripe and is recorded by
//! [`record_owner_submission`], so it is never sent again (D-229). A dispute row also blocks
//! every refund of its charge (`refunds`, FEE-026). [`list_disputes`] feeds the weekly digest and
//! the owner portal, with the countering fee at stake.
//!
//! T314 (D-2204): [`record_dispute`] queues two [`DISPUTE_OPENED_KIND`] runs in the dispute's
//! transaction, at once and at the due date less [`SUBMIT_BEFORE`], so `picks` judges FEE-050 then
//! and again before the submit task; [`mark_auto_submit`] and [`record_owner_submission`] each
//! write their two rows in one transaction (a savepoint inside a caller's), so a mark never
//! lands without its task, nor `submitted_at` without its countering fee.
//!
//! T722 (D-4506, SEC-006): the owner portal's refund review reads one pick's disputes through
//! [`disputes_of`] and records Casey's press through [`record_pick_owner_submission`], which locks
//! the dispute row and writes only for that pick's own dispute (else `NotThisPick`).

use std::future::Future;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, EvidenceState, IdempotencyKey};
use laftly_core::api::{HandlerError, NewTask, enqueue, sha256_hex};
use laftly_ops::api::{Actor, AuditEntry, Change, NewAlert, Severity, audit, raise_alert};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::ledger::{EntryKind, KEY_MAX, LedgerEntry, LedgerError, NewEntry, ledger_append};
use crate::models::{DisputeOpened, DisputeView, EvidencePack, MoneyEventError, OwnerSubmission};

/// FEE-027, FEE-050: Stripe's dispute fee, recorded with the disputed amount, and the countering
/// fee recorded when evidence is submitted.
pub const DISPUTE_FEE_CENTS: i64 = 1500;
/// FEE-027: auto-submitted evidence goes this long before Stripe's due date.
pub const SUBMIT_BEFORE: SignedDuration = SignedDuration::from_hours(48);
/// The `core.task` kind that submits a marked dispute's evidence (FEE-027).
pub const SUBMIT_KIND: &str = "payments.dispute_submit";
/// FEE-050, D-2204: the `core.task` kind of `picks`' handler that judges a dispute's auto-submit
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

fn db<T>(result: Result<T, sqlx::Error>) -> Result<T, MoneyEventError> {
    result.map_err(|_| MoneyEventError::Database)
}

/// The ledger key of `step` for `dispute`, the same on every resend (JOB-006, SEC-018). A dispute ID
/// too long for a ledger key beside its step gives its SHA-256 instead, so an ID the dispute table
/// takes always posts (FEE-027, Hermes L-0643); every shorter ID keeps the key it always had.
pub(crate) fn dispute_key(step: &str, dispute: &str) -> String {
    let key = format!("{step}.{dispute}");
    if key.len() <= KEY_MAX {
        key
    } else {
        format!("{step}.sha256.{}", sha256_hex(dispute))
    }
}

/// FEE-027: records a `charge.dispute.created` once. A new dispute writes one ledger `dispute`
/// entry of the amount plus [`DISPUTE_FEE_CENTS`], an audit row, a High alert to Casey and the
/// [`SUBMIT_KIND`] task at the due date less [`SUBMIT_BEFORE`], and two [`DISPUTE_OPENED_KIND`]
/// runs, now and at that same time (FEE-050, D-2204); a repeated event returns `false`
/// and writes nothing. From then on the charge's refunds are blocked (FEE-026): the insert holds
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
    let amount_cents = dispute_ledger_amount(opened)?;

    let mut tx = db(pool.begin().await)?;
    let (pick, business, job) = disputed_charge(&mut tx, opened.payment_intent).await?;
    let inserted = db(sqlx::query_scalar!(
        "INSERT INTO payments.dispute (stripe_dispute_id, pick_id, amount_cents, due_at, opened_at)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (stripe_dispute_id) DO NOTHING RETURNING id",
        opened.dispute,
        pick,
        opened.amount_cents,
        opened.due_at.to_sqlx() as _,
        now.to_sqlx() as _,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    let Some(id) = inserted else {
        return Ok(false);
    };
    let key = dispute_key("dispute", opened.dispute);
    let entry = LedgerEntry::new(NewEntry {
        kind: EntryKind::Dispute,
        business: Some(business),
        job: Some(job),
        amount_cents,
        stripe_id: Some(opened.dispute),
        idempotency_key: &key,
    })?;
    ledger_append(&mut tx, &entry).await?;
    announce(&mut tx, id).await?;
    let judge = (id, opened.dispute, pick);
    queue_opened(&mut tx, judge, now, "").await?;
    queue_opened(&mut tx, judge, opened.due_at - SUBMIT_BEFORE, ".due").await?;
    queue_submit(&mut tx, id, opened.due_at - SUBMIT_BEFORE, "").await?;
    db(tx.commit().await)?;
    Ok(true)
}

fn vendor_id(id: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| {
        id.strip_prefix(p).is_some_and(|rest| {
            !rest.is_empty() && rest.len() <= 200 && rest.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    })
}

/// FEE-027, D-2289, D-7410: the High alert kind of a `charge.dispute.created` whose PaymentIntent a
/// pick holds before that pick's FEE-042 evidence row exists; one open per pick (subject
/// `payments.pick_intent`), raised while the route answers 500 so Stripe resends.
pub const DISPUTE_EARLY_ALERT: &str = "payments.dispute_before_evidence";

/// The pick, business and job of the charge made through `intent`, from its FEE-042 evidence row,
/// with the pick's `pick_intent` row locked `FOR UPDATE` (as a refund claim takes it, FEE-026); no
/// evidence row is [`not_recorded`]'s error.
///
/// A dispute on a PaymentIntent a pick holds whose FEE-042 evidence row is not stored yet (the
/// success booking never finished) records nothing and is [`MoneyEventError::NoEvidence`], so the
/// route alerts and Stripe resends, never dropped (D-2289, D-7410, L-0755).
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
/// [`MoneyEventError::UnknownCharge`]; a failed read is `Database` (D-2289, D-7410).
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

/// PICK-022, PRIV-005, FEE-050, D-6194 V04 (T925): in the caller's transaction, share-locks pick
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
/// once per `suffix` (FEE-050, D-2204).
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

/// The audit row (the alert's evidence) and Casey's High alert of dispute `id`.
async fn announce(conn: &mut PgConnection, id: Uuid) -> Result<(), MoneyEventError> {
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
    let alert = NewAlert {
        kind: DISPUTE_ACTION,
        severity: Severity::High,
        subject: Some((DISPUTE_SUBJECT, id)),
    };
    raise_alert(conn, &alert)
        .await
        .map_err(|_| MoneyEventError::Database)?;
    Ok(())
}

/// FEE-050: T191 marks `dispute` (`dp_…`) for auto-submit once the charge has a recorded release
/// and a call attempt or a 3DS-authenticated payment. A new mark queues its own [`SUBMIT_KIND`]
/// task at the later of `now` and the due date less [`SUBMIT_BEFORE`] (none once due), so a
/// dispute marked after its first task ran, or opened under 2 days before its due date, is still
/// sent (FEE-027, D-1545). `false` when it is unknown, already marked or already in. The mark and
/// its task commit together in one transaction on `conn` (a savepoint inside a caller's, D-2204).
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
         RETURNING id, due_at",
        dispute,
    )
    .fetch_optional(&mut *tx)
    .await)?;
    let Some(row) = marked else {
        return Ok(false);
    };
    let due = row.due_at.to_jiff();
    if now < due {
        queue_submit(&mut tx, row.id, now.max(due - SUBMIT_BEFORE), ".marked").await?;
    }
    db(tx.commit().await)?;
    Ok(true)
}

/// D-229, FEE-050: Casey submitted `dispute`'s evidence himself; it is never auto-submitted after,
/// and the countering fee is recorded once. `false` when already in or an automatic submission
/// is in progress. The submission and fee commit together on `conn` (a savepoint inside a
/// caller's transaction, D-2204).
/// Takes the dispute ID only: a portal calls [`record_pick_owner_submission`], which also checks
/// the dispute is the reviewed pick's own (D-4506).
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

/// FEE-050, D-229, SEC-006, D-4506: Casey submitted the evidence of `dispute` (`dp_` or `du_`, as
/// stored, no prefix check) himself, recorded only when it is `pick`'s own dispute. In one
/// transaction on `conn` (a savepoint inside a caller's, D-2204) the dispute row is locked first:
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

/// The [`SUBMIT_KIND`] handler (FEE-027, FEE-050, JOB-006): a dispute marked for auto-submit and
/// not yet in has its evidence pack sent, then is marked in with its countering fee; an unmarked
/// one waits for Casey and one already in is never sent again. Safe to run twice: the Stripe key
/// is derived from the dispute.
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
        "SELECT stripe_dispute_id, pick_id, submit_until FROM payments.dispute
          WHERE id = $1 AND auto_submit AND submitted_at IS NULL",
        id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| failed)?;
    let Some(row) = row else {
        return Ok(());
    };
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

/// L-0644: arbitrate with both owner APIs after the provider read, before sending. A single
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

/// FEE-027, FEE-050: every dispute opened at or after `since`, and every earlier one still open
/// (evidence not in, due date not passed before `since`), oldest first, for the weekly digest and
/// the owner portal, each with the countering fee at stake (D-1545).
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
          WHERE opened_at >= $1 OR (submitted_at IS NULL AND due_at >= $1)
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
            due_at: r.due_at.to_jiff(),
            auto_submit: r.auto_submit,
            submitted_at: r.submitted_at.map(|t| t.to_jiff()),
            fee_at_stake_cents: DISPUTE_FEE_CENTS,
        })
        .collect())
}

/// FEE-027, FEE-050, SEC-006, D-4506: every dispute of `pick` (evidence in or not), oldest first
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
            due_at: r.due_at.to_jiff(),
            auto_submit: r.auto_submit,
            submitted_at: r.submitted_at.map(|t| t.to_jiff()),
            fee_at_stake_cents: DISPUTE_FEE_CENTS,
        })
        .collect())
}

/// FEE-027: validate the dispute fields and compute the exact fee-inclusive amount.
fn dispute_ledger_amount(opened: &DisputeOpened<'_>) -> Result<i64, MoneyEventError> {
    let ids_ok =
        vendor_id(opened.dispute, &["dp_", "du_"]) && vendor_id(opened.payment_intent, &["pi_"]);
    if !ids_ok || opened.amount_cents <= 0 {
        return Err(MoneyEventError::UnknownCharge);
    }
    opened
        .amount_cents
        .checked_add(DISPUTE_FEE_CENTS)
        .ok_or(MoneyEventError::Ledger(LedgerError::Amount))
}
