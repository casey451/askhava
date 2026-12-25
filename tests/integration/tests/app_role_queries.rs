//! TD-SEC-34 (OPS-010, CON-022, D-092, D-1520): the app role holds every privilege the app's own
//! statements need. CI's database user is a superuser, so a table made without its GRANT passes
//! every other test and fails only as `laftly_app` on a real server, as `portals.owner_session`
//! did. Every checked statement of `app/` is in `.sqlx/`; this file plans each one as `laftly_app`
//! after all migrations (`EXPLAIN` checks the privileges and runs nothing) and allows a refusal
//! only for a statement listed in [`REFUSED`] with its reason.

use std::collections::BTreeSet;
use std::path::Path;

use laftly_integration::set_app_role;
use sqlx::PgPool;

const TEST_ADD_ONLY: &str = "a test that this record can only be added to";
const TEST_NEVER: &str = "a test that the app never does this";
const SETUP: &str = "the one-time owner setup, run as the migration role (SEC-044)";
const NEW_CODES: &str = "the new-recovery-codes command, run as the migration role (D-7686)";
const ROTATION: &str = "the vault key rotation, run as the migration role (D-7663)";

/// The statements the app role is refused on purpose, whitespace joined, with why.
const REFUSED: [(&str, &str); 18] = [
    ("DELETE FROM intake.consent_record", TEST_ADD_ONLY),
    (
        "UPDATE intake.consent_record SET channel = 'web_chat'",
        TEST_ADD_ONLY,
    ),
    ("DELETE FROM jobs.status_history", TEST_ADD_ONLY),
    (
        "UPDATE jobs.status_history SET to_status = 'done'",
        TEST_ADD_ONLY,
    ),
    ("DELETE FROM payments.expense", TEST_ADD_ONLY),
    (
        "UPDATE payments.expense SET amount_cents = 1",
        TEST_ADD_ONLY,
    ),
    ("DELETE FROM payments.ledger_entry", TEST_ADD_ONLY),
    (
        "UPDATE payments.ledger_entry SET amount_cents = 1",
        TEST_ADD_ONLY,
    ),
    (
        "UPDATE recovery.replay_item SET subject = 'ch_other'",
        TEST_ADD_ONLY,
    ),
    ("DELETE FROM ai.call_stat", TEST_NEVER),
    ("DELETE FROM businesses.business", TEST_NEVER),
    ("DELETE FROM businesses.team_member", TEST_NEVER),
    ("DELETE FROM quotes.job_card", TEST_NEVER),
    ("UPDATE quotes.job_card SET handyman = true", TEST_NEVER),
    (
        "INSERT INTO portals.owner (password_hash, created_at) VALUES ($1, $2) ON CONFLICT (singleton) DO NOTHING RETURNING id",
        SETUP,
    ),
    (
        "INSERT INTO portals.owner_recovery_code (owner_id, code_sha256) VALUES ($1, $2)",
        SETUP,
    ),
    (
        "DELETE FROM portals.owner_recovery_code WHERE owner_id = $1",
        NEW_CODES,
    ),
    (
        "UPDATE portals.owner_factor SET totp_secret = $2 WHERE id = $1",
        ROTATION,
    ),
];

/// The statements in `.sqlx/` that can be planned, whitespace joined.
fn statements() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.sqlx");
    let files = std::fs::read_dir(dir).expect(".sqlx");
    let query = |file: std::io::Result<std::fs::DirEntry>| {
        let text = std::fs::read_to_string(file.expect("file").path()).expect("text");
        let json: serde_json::Value = serde_json::from_str(&text).expect("json");
        let query = json["query"].as_str().expect("query");
        query.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    files.map(query).filter(|q| plannable(q)).collect()
}

/// Whether `EXPLAIN` takes the statement: session, lock, grant and TRUNCATE statements are not.
fn plannable(query: &str) -> bool {
    let first = query.split(' ').next().unwrap_or_default();
    ["SELECT", "INSERT", "UPDATE", "DELETE", "WITH", "MERGE"]
        .iter()
        .any(|verb| first.eq_ignore_ascii_case(verb))
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_app_role_may_run_every_statement_of_the_app(pool: PgPool) {
    let mut conn = pool.acquire().await.expect("conn");
    set_app_role(&mut conn).await.expect("app role");
    let all = statements();
    assert!(all.len() > 1_000, "read {} statements", all.len());
    let mut refused = BTreeSet::new();
    for query in &all {
        let explain = format!("EXPLAIN (GENERIC_PLAN) {query}");
        let planned = sqlx::raw_sql(sqlx::AssertSqlSafe(explain));
        if let Err(error) = planned.execute(&mut *conn).await {
            let error = error.to_string();
            assert!(error.contains("permission denied"), "{query}: {error}");
            refused.insert(query.as_str());
        }
    }
    let expected: BTreeSet<&str> = REFUSED.iter().map(|(query, _)| *query).collect();
    let missing: Vec<_> = refused.difference(&expected).collect();
    assert!(
        missing.is_empty(),
        "laftly_app may not run these; add the GRANT to a migration: {missing:#?}"
    );
    let allowed: Vec<_> = expected.difference(&refused).collect();
    assert!(allowed.is_empty(), "laftly_app may run these: {allowed:#?}");
}
