//! FEE-029, FEE-030: reconcile only the change to Stripe's cumulative refund amount.
use super::{
    EntryKind, LedgerEntry, MoneyEventError, NewEntry, PgConnection, PgPool, PickFacts,
    ReconcileStripe, RefundState, RefundStripe, StripeCharge, Timestamp, ToSqlx, alert, db,
    ledger_append,
};
use crate::refunds::{refund_canceled, refund_failed};

/// An increase after the original refund belongs under its own cumulative key.
/// The initial booking keeps its per-pick or per-charge key.
pub(super) async fn book(
    conn: &mut PgConnection,
    charge: &StripeCharge,
    facts: PickFacts,
    net: i64,
    now: Timestamp,
) -> Result<(), MoneyEventError> {
    let total = charge.refunded_cents;
    if net > 0 && total > net {
        let key = format!("reconcile.refund.{}.{total}", charge.id);
        let entry = LedgerEntry::new(NewEntry {
            kind: EntryKind::Refund,
            business: Some(facts.business),
            job: Some(facts.job),
            amount_cents: total - net,
            stripe_id: Some(&charge.payment_intent),
            idempotency_key: &key,
        })?;
        ledger_append(conn, &entry).await?;
    }
    if (facts.ended || !facts.own_intent)
        && charge.dispute.is_none()
        && total > 0
        && total < charge.amount_cents
    {
        flag(conn, charge, facts, now).await?;
    }
    Ok(())
}

/// Alert once per charge only for refunds not initiated here. Both the marker
/// and the alert roll back with the ledger if any write fails.
async fn flag(
    conn: &mut PgConnection,
    charge: &StripeCharge,
    facts: PickFacts,
    now: Timestamp,
) -> Result<(), MoneyEventError> {
    let written = db(sqlx::query!(
        "INSERT INTO payments.reconcile_partial_alert (stripe_charge_id, pick_id, alerted_at)
         SELECT $1::text, $2::uuid, $3::timestamptz
          WHERE NOT EXISTS (SELECT 1 FROM payments.refund WHERE pick_id = $2 AND $4::boolean)
            AND NOT EXISTS (SELECT 1 FROM payments.reconcile_charge
                             WHERE stripe_charge_id = $1 AND refund_reason IS NOT NULL)
         ON CONFLICT DO NOTHING",
        charge.id,
        facts.pick,
        now.to_sqlx() as _,
        facts.own_intent,
    )
    .execute(&mut *conn)
    .await)?;
    if written.rows_affected() == 1 {
        alert(
            conn,
            laftly_ops::api::REFUND_SHORTFALL_ALERT,
            Some(facts.pick),
        )
        .await?;
    }
    Ok(())
}

/// A smaller total can mean a succeeded refund failed later. A failed read
/// leaves both the row and the discrepancy intact. Hold no connection while reading.
pub(super) async fn recheck(
    pool: &PgPool,
    stripe: &impl ReconcileStripe,
    charge: &StripeCharge,
    now: Timestamp,
) -> Result<(), MoneyEventError> {
    let id = db(sqlx::query_scalar!(
        r#"SELECT r.stripe_refund_id AS "refund!" FROM payments.refund r
             JOIN payments.pick_intent p ON p.pick_id = r.pick_id
            WHERE p.stripe_intent_id = $1 AND r.status = 'succeeded'
              AND r.stripe_refund_id IS NOT NULL"#,
        charge.payment_intent,
    )
    .fetch_optional(pool)
    .await)?;
    let Some(id) = id else {
        return Ok(());
    };
    let Ok(answer) = stripe.fetch_refund(&id).await else {
        return Ok(());
    };
    if answer.payment_intent != charge.payment_intent || answer.id != id {
        return Ok(());
    }
    match answer.state {
        RefundState::Failed => refund_failed(pool, &id, now).await.map(drop),
        RefundState::Canceled => refund_canceled(pool, &id, now).await.map(drop),
        _ => Ok(()),
    }
}
