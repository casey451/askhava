//! TD-BIZ-32, L-1210. Database checks for the optional reason with synthetic data.

use askhava_businesses::api::create;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgPool;

/// BIZ-054, L-1210: the database enforces the optional choice even for
/// direct inserts that do not pass through ReasonAnswer::parse.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn leave_reason_words_require_an_explicit_other_choice(pool: PgPool) {
    let now = Timestamp::from_second(1_790_000_000).expect("time");
    let mut db = pool.acquire().await.expect("connection");
    let full = "x".repeat(500);
    let long = "x".repeat(501);
    for (choice, words, allowed) in [
        (None, Some("fake"), false),
        (Some("busy"), Some("fake"), false),
        (Some("other"), Some("   "), false),
        (Some("other"), Some(long.as_str()), false),
        (None, None, true),
        (Some("busy"), None, true),
        (Some("other"), None, true),
        (Some("other"), Some(full.as_str()), true),
    ] {
        let id = create(&mut db, false, now).await.expect("business");
        let result = sqlx::query(
            "INSERT INTO businesses.leave_reason \
             (business_id, asked_by, choice, other_words, answered_at) \
             VALUES ($1, 'left', $2, $3, $4)",
        )
        .bind(id)
        .bind(choice)
        .bind(words)
        .bind(now.to_sqlx())
        .execute(&mut *db)
        .await;
        if allowed {
            assert_eq!(result.expect("permitted answer").rows_affected(), 1);
        } else {
            let refused = result.expect_err("invalid answer");
            let code = refused.as_database_error().and_then(|e| e.code());
            assert_eq!(code.as_deref(), Some("23514"));
        }
    }
}
