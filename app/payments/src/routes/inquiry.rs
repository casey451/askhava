//! A cardholder inquiry moves no money and does not block refunds (FEE-027).
use super::{
    Actor, AuditEntry, Change, Found, OpsOrDb, PICK_SUBJECT, PgConnection, Severity, audit_once,
    raise_alert_once,
};

/// Record the inquiry on the pick. Only an escalation opens a chargeback.
pub(super) async fn record(
    conn: &mut PgConnection,
    intent: &str,
    closed: bool,
) -> Result<Found, OpsOrDb> {
    let pick = sqlx::query_scalar!(
        "SELECT pick_id FROM payments.pick_intent WHERE stripe_intent_id = $1",
        intent,
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(pick) = pick else {
        return Ok(Found::Unknown);
    };
    let action = if closed {
        "payments.card_inquiry_closed"
    } else {
        "payments.card_inquiry"
    };
    let entry = AuditEntry {
        actor: Actor::System,
        action,
        subject_kind: PICK_SUBJECT,
        subject_id: pick,
        change: Change::Action,
    };
    if audit_once(conn, &entry).await? && !closed {
        raise_alert_once(conn, action, Severity::High, (PICK_SUBJECT, pick)).await?;
    }
    Ok(Found::Yes)
}
