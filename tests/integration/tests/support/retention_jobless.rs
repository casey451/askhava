//! Cross-schema fixtures for request-only text expiry. Fake records only.
//! Requirements: PRIV-007, PRIV-008.

use sqlx::PgPool;
use sqlx::types::Uuid;

/// Both the legacy link and all newer links must be absent.
pub(super) async fn assert_jobless(pool: &PgPool, req: Uuid) {
    let jobless = sqlx::query_scalar!(
        r#"SELECT job_id IS NULL AND NOT EXISTS (SELECT 1 FROM intake.request_job r
         WHERE r.conversation_id = $1) AND NOT EXISTS (SELECT 1 FROM jobs.job) AS "jobless!"
         FROM intake.conversation WHERE id = $1"#,
        req
    )
    .fetch_one(pool)
    .await
    .expect("request still exists");
    assert!(jobless, "fixture must never have opened a job");
}

/// Count descriptions and structured answers.
pub(super) async fn retained(pool: &PgPool, req: Uuid) -> (i64, i64) {
    let row = sqlx::query!(r#"SELECT (SELECT count(*) FROM quotes.job_description WHERE request_id = $1 OR job_id = $1) AS "words!",
         (SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1) AS "answers!""#, req)
    .fetch_one(pool).await.expect("retained counts");
    (row.words, row.answers)
}

/// A short opener created both request-keyed words and a trade answer.
pub(super) async fn assert_fixture(pool: &PgPool, req: Uuid) -> (i64, i64) {
    assert_jobless(pool, req).await;
    let held = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM quotes.job_description WHERE request_id = $1 AND job_id = $1)
         AND EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
         AND question_id = 'trade_reading' AND choice = 'plumbing_repair') AS "held!""#,req)
        .fetch_one(pool).await.expect("held words and trade reading");
    assert!(held);
    let counts = retained(pool, req).await;
    assert!(counts.0 > 0 && counts.1 > 0);
    counts
}

/// Consent evidence stays intact.
pub(super) async fn consents(pool: &PgPool, req: Uuid) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM intake.consent_record WHERE conversation_id = $1"#,
        req
    )
    .fetch_one(pool)
    .await
    .expect("consent count")
}

/// No plaintext reads.
pub(super) async fn cleared(pool: &PgPool, contact: Uuid) -> (bool, bool) {
    let row = sqlx::query!(r#"SELECT name IS NULL AS "name!", email IS NULL AS "email!" FROM privacy.contact WHERE id = $1"#,contact)
        .fetch_one(pool).await.expect("contact row");
    (row.name, row.email)
}

/// Isolate pre-existing stream work in the fixture database.
pub(super) async fn isolate(pool: &PgPool) {
    sqlx::query!(
        "UPDATE core.task SET done_at = now() WHERE done_at IS NULL AND kind = 'ops.offdb_stream'"
    )
    .execute(pool)
    .await
    .expect("isolate initial audit stream");
}

/// Date the abandoned fixture from its start.
pub(super) async fn abandon(pool: &PgPool, req: Uuid) {
    let changed = sqlx::query!(
        "UPDATE intake.conversation SET closed_at = opened_at WHERE id = $1",
        req
    )
    .execute(pool)
    .await
    .expect("synthetic abandonment");
    assert_eq!(changed.rows_affected(), 1);
}
