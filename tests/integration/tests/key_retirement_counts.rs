//! The counts that hold `server retire-index-version` back (PRIV-024, L-1560, D-7664): text lines,
//! linked or held, and live pending `LINK` requests whose phone has a digest only under an older
//! index version. Read as the app role; the digests are made up.

use laftly_calls::api::link_request_backlog;
use laftly_messaging::api::sender_line_backlog;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};

/// The app role's counts under a vault whose newest index version is 2: `(text lines, LINKs)`.
async fn counts(pool: &PgPool) -> (u64, u64) {
    let key = |byte: u8| {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode([byte; 32])
    };
    let secret = |s: String| SecretString::from(s);
    let vault = Vault::new(
        &secret(format!("2:{},1:{}", key(2), key(1))),
        &secret(format!("2:{},1:{}", key(4), key(3))),
        &secret("postgres://laftly_app@db.invalid:5432/laftly".to_owned()),
    )
    .expect("keys");
    let mut db = pool.acquire().await.expect("connection").detach();
    let role = sqlx::query("SET ROLE laftly_app").execute(&mut db).await;
    role.expect("role");
    let lines = sender_line_backlog(&mut db, &vault).await.expect("lines");
    let links = link_request_backlog(&mut db, vault.index_version()).await;
    (lines, links.expect("links"))
}

/// Runs `sql` with `id` and a made-up digest of index version `version`.
async fn file(db: &mut PgConnection, sql: &str, id: Uuid, version: i16) {
    let digest = vec![u8::try_from(version).expect("version") + id.as_bytes()[0] / 2; 32];
    let query = sqlx::query(AssertSqlSafe(sql.to_owned())).bind(id);
    let done = query.bind(version).bind(digest).execute(db).await;
    done.expect("digest");
}

/// A held or linked line counts until it has a digest under the newest version, once however many
/// older digests it has.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1560_a_text_line_counts_until_it_is_under_the_newest_version(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    assert_eq!(counts(&pool).await, (0, 0));
    for (n, table) in ["sender_directory", "sender_held"].into_iter().enumerate() {
        let sql = format!(
            "INSERT INTO messaging.{table} (line_id, business_id, index_version, digest) \
             VALUES ($1, $1, $2, $3)"
        );
        let line = Uuid::from_u128(u128::try_from(n + 1).expect("line"));
        file(&mut db, &sql, line, 1).await;
        assert_eq!(counts(&pool).await, (1, 0), "{table}");
        file(&mut db, &sql, line, 2).await;
        assert_eq!(counts(&pool).await, (0, 0), "{table}");
    }
}

/// A pending `LINK` counts while it is live and unused; a used one or one past its 24 hours never
/// needs its digest again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1560_only_a_live_pending_link_counts(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let link: Uuid = sqlx::query_scalar(
        "WITH n AS (INSERT INTO calls.number_pool (job_id, homeowner_id, business_id, pool_number, \
           shared, assigned_at) VALUES (gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), \
           '+15005550101', false, now()) RETURNING id, business_id) \
         INSERT INTO calls.link_request (line_id, business_id, requested_at, expires_at) \
         SELECT id, business_id, t, t + interval '24 hours' FROM n, (SELECT now() AS t) AS at \
         RETURNING id",
    )
    .fetch_one(&mut *db)
    .await
    .expect("pending link");
    let sql = "INSERT INTO calls.link_request_digest (request_id, index_version, digest) \
               VALUES ($1, $2, $3)";
    file(&mut db, sql, link, 1).await;
    assert_eq!(counts(&pool).await, (0, 1));
    for (change, left) in [
        ("SET used_at = requested_at", 0),
        ("SET used_at = NULL", 1),
        (
            "SET requested_at = requested_at - interval '25 hours', \
             expires_at = expires_at - interval '25 hours'",
            0,
        ),
        (
            "SET requested_at = requested_at + interval '25 hours', \
             expires_at = expires_at + interval '25 hours'",
            1,
        ),
    ] {
        let sql = format!("UPDATE calls.link_request {change}");
        let done = sqlx::query(AssertSqlSafe(sql)).execute(&mut *db).await;
        done.expect("change");
        assert_eq!(counts(&pool).await, (0, left), "{change}");
    }
    file(&mut db, sql, link, 2).await;
    assert_eq!(counts(&pool).await, (0, 0), "under the newest version");
}
