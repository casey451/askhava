//! A database whose next `kind` event is the hour's 50th, so it raises the burst alert, and where
//! no alert can be written (SEC-048, D-7661).

use jiff::Timestamp;
use laftly_portals::api::{EVENTS_PER_HOUR_ALERT, SecurityEventKind};
use sqlx::PgConnection;

/// Stores 49 `kind` events at `at`.
pub async fn earlier_events(db: &mut PgConnection, kind: SecurityEventKind, at: Timestamp) {
    sqlx::query(
        "INSERT INTO portals.security_event (kind, route, at, raised_alert) \
         SELECT $1, '/earlier', $2::timestamptz, false FROM generate_series(1, $3)",
    )
    .bind(kind.as_str())
    .bind(at.to_string())
    .bind(EVENTS_PER_HOUR_ALERT - 1)
    .execute(&mut *db)
    .await
    .expect("earlier events");
}

/// [`earlier_events`], and every alert insert fails from here on.
pub async fn alert_will_fail(db: &mut PgConnection, kind: SecurityEventKind, at: Timestamp) {
    earlier_events(db, kind, at).await;
    sqlx::query("ALTER TABLE ops.alert ADD CONSTRAINT no_alert CHECK (false) NOT VALID")
        .execute(&mut *db)
        .await
        .expect("no alert can be written");
}

/// The stored `kind` events and the alerts: the 50th event is kept, its alert was not raised.
pub async fn kept(db: &mut PgConnection, kind: SecurityEventKind) -> (i64, i64) {
    let sql = "SELECT (SELECT count(*) FROM portals.security_event WHERE kind = $1), \
               (SELECT count(*) FROM ops.alert)";
    let row = sqlx::query_as(sql).bind(kind.as_str()).fetch_one(db);
    row.await.expect("counts")
}
