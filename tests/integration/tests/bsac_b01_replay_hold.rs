//! OPS-017. Recovery never invents delivery or releases a held message on its own.
use laftly_messaging::api::{NewText, Relation, confirm_not_sent, enqueue, hold_for_recovery};
use secrecy::SecretString;
use sqlx::types::Uuid;

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn repeated_hold_is_durable_and_only_a_real_change_is_audited(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let text = NewText {
        template_id: "first_quote",
        recipient: Uuid::from_u128(1),
        relation: Relation::OpenRequest,
        body: "Fake recovery message",
        subject: &[Uuid::from_u128(3)],
    };
    let key = SecretString::from("fake-sender-key-for-recovery".to_owned());
    let row = enqueue(&mut db, &key, &text).await.expect("queued").0;
    hold_for_recovery(&mut db, row).await.expect("first hold");
    let mut conn = pool.acquire().await.expect("second connection");
    hold_for_recovery(&mut conn, row)
        .await
        .expect("repeated hold");
    let held: (bool, i32, String) = sqlx::query_as(
        "SELECT recovery_hold, attempts::int, status FROM messaging.outbox WHERE id = $1",
    )
    .bind(row)
    .fetch_one(&mut *conn)
    .await
    .expect("read hold");
    assert_eq!(held, (true, 0, "queued".to_owned()));
    confirm_not_sent(&mut conn, row, Uuid::from_u128(4))
        .await
        .expect("owner release");
    let events: Vec<String> = sqlx::query_scalar(
        "SELECT actor_kind FROM ops.audit_log WHERE subject_id = $1 AND subject_kind = 'messaging.recovery_hold' ORDER BY id"
    ).bind(row).fetch_all(&mut *conn).await.expect("audit");
    assert_eq!(events, ["system", "owner"]);
}
