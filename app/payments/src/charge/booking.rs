//! Books a successful charge, its evidence and its receipt in one transaction.
//! Requirements: FEE-013, FEE-014, FEE-015, FEE-028, FEE-030, FEE-031, FEE-042, PRIV-027.

use super::*;

/// Books pick `pick`'s success with Stripe charge `charge` on attempt `try_no`, on the caller's
/// transaction (FEE-013, FEE-028, FEE-030, FEE-031, FEE-042): the evidence record
/// with the charge ID; then, only when that record is new, one `charge` ledger entry under
/// [`charge_key`] at the checked intent amount (`pick_intent.amount_cents`, the money Stripe took),
/// one High [`CHARGE_FEE_MISMATCH_ALERT`] naming the pick when a stored `pick_fee` differs from it
/// (a success with no stored fee writes no alert), and the receipt task. A replay writes nothing.
///
/// # Errors
/// [`ChargeError::Database`], also when the ledger refuses the entry.
pub(crate) async fn book_success(
    tx: &mut PgConnection,
    (pick, try_no): (Uuid, i32),
    charge: &str,
    at: Timestamp,
) -> Result<(), ChargeError> {
    if !write_evidence(tx, (pick, try_no), charge, at).await? {
        return Ok(());
    }
    let row = db(sqlx::query!(
        r#"SELECT i.business_id, i.job_id, i.amount_cents, f.amount_cents AS "fee?"
             FROM payments.pick_intent i LEFT JOIN payments.pick_fee f ON f.pick_id = i.pick_id
            WHERE i.pick_id = $1"#,
        pick
    )
    .fetch_one(&mut *tx)
    .await)?;
    let key = charge_key(pick);
    let entry = LedgerEntry::new(NewEntry {
        kind: EntryKind::Charge,
        business: Some(row.business_id),
        job: Some(row.job_id),
        amount_cents: row.amount_cents,
        stripe_id: Some(charge),
        idempotency_key: &key,
    })
    .map_err(|_| ChargeError::Database)?;
    ledger_append(tx, &entry)
        .await
        .map_err(|_| ChargeError::Database)?;
    if row.fee.is_some_and(|fee| fee != row.amount_cents) {
        let alert = NewAlert {
            kind: CHARGE_FEE_MISMATCH_ALERT,
            severity: Severity::High,
            subject: Some((INTENT_SUBJECT, pick)),
        };
        raise_alert(tx, &alert)
            .await
            .map_err(|_| ChargeError::Database)?;
    }
    queue_receipt(tx, pick, at)
        .await
        .map_err(|_| ChargeError::Database)?;
    Ok(())
}

/// Writes the pick's one FEE-042 evidence record for its succeeded attempt `try_no`, on the
/// caller's transaction, so it commits with the success (FEE-042, FEE-015):
/// IDs and timestamps only (the press, the attempt's key label `pick-<id>-try<n>`, the
/// Stripe customer, PaymentIntent and charge (`charge`), the version of the business's latest FEE-015 acceptance at
/// or before the press, or none when none is recorded, the press and success times), never card
/// data (FEE-014) or a homeowner field (PRIV-027). A second success for the same pick writes
/// nothing; the table is append-only for the app role. Answers whether the record is new.
///
/// # Errors
/// [`ChargeError::Database`], also when the pick, the attempt or the customer is missing and no
/// record exists, so a success never goes unrecorded silently.
async fn write_evidence(
    tx: &mut PgConnection,
    (pick, try_no): (Uuid, i32),
    charge: &str,
    at: Timestamp,
) -> Result<bool, ChargeError> {
    let written = db(sqlx::query!(
        "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, try_no,
           idempotency_label, stripe_customer_id, stripe_intent_id, authorization_version,
           amount_cents, pressed_at, charged_at, stripe_charge_id)
         SELECT i.pick_id, i.business_id, i.job_id, a.press_id, a.try_no, $3, c.stripe_customer_id,
           i.stripe_intent_id,
           (SELECT z.version FROM payments.card_authorization z
             WHERE z.business_id = i.business_id AND z.accepted_at <= a.started_at
             ORDER BY z.accepted_at DESC, z.version DESC LIMIT 1),
           i.amount_cents, a.started_at, $4, $5
         FROM payments.pick_intent i
         JOIN payments.charge_attempt a ON a.pick_id = i.pick_id AND a.try_no = $2
         JOIN payments.customer c ON c.business_id = i.business_id
         WHERE i.pick_id = $1
         ON CONFLICT (pick_id) DO NOTHING",
        pick,
        try_no,
        attempt_label(pick, try_no),
        at.to_sqlx() as _,
        charge,
    )
    .execute(&mut *tx)
    .await)?;
    if written.rows_affected() == 1 {
        return Ok(true);
    }
    let kept = db(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM payments.charge_evidence WHERE pick_id = $1) AS "kept!""#,
        pick
    )
    .fetch_one(&mut *tx)
    .await)?;
    if kept {
        Ok(false)
    } else {
        Err(ChargeError::Database)
    }
}
