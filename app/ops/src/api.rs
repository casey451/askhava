//! The public face of `laftly-ops`: everything other crates may call.
//!
//! The audit log, the events that copy it off the database, alerts, the owner's pause switches,
//! safe mode, the site's status banner, help requests and two scorecard inputs. An alert or an
//! audit row holds record IDs and code names only, never a contact detail.
//!
//! Requirements: JOB-005, OPS-001, OPS-003, OPS-010, OPS-011, OPS-039, PICK-057, PRIV-006,
//! PRIV-028, PRIV-029, TXT-024, WEB-007.

use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_core::api::{NewTask, enqueue};
use serde_json::{Map, Value, json};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

// `service::audit` writes the row without its off-database copy: inside `ops` call it only
// through [`audit`] below, never directly, or the row never reaches the stream (OPS-011).
use crate::service;

pub use crate::alerts::{
    AWAY_SET_ACTION, Audience, COVERAGE_ALERT, CoverageCount, CoverageScope, DAYTIME_KINDS,
    DELIVERY_ALERT, DaytimePush, DeliveryCounts, DeliveryOutcome, EMAIL_LIMIT_ALERT,
    FAILED_TEXT_CALL_BACK_ALERT, HEALTH_ALERT, HEALTH_PUSH_AFTER, LEDGER_ALERT,
    NUMBER_RESTORED_ALERT, NUMBER_SUSPENDED_ALERT, OWNER_RECOVERY_ALERT, OWNER_RESET_ALERT,
    PUSH_AT_ONCE, PushAlert, PushItem, REFUND_SHORTFALL_ALERT, VENDOR_ALERT, VENDOR_QUIET,
    VOLUME_HIGH_ALERT, acknowledge_cleared, add_push_item, alerts_to_push, away_until,
    daytime_push_due, lock_coverage, mark_push_item_done, push_slot, record_business_counts,
    record_daytime_push, record_delivery_counts, record_push, record_request_counts,
    set_away_until, vendor_quiet,
};
pub use crate::audit_attempts::audit_attempt;
pub use crate::audit_subjects::{AuditSubject, audit_count, audit_subjects, audited_ids};
pub use crate::contact_records::contact_has_help_or_alert;
pub use crate::delete_alert::DeleteAlert;
pub use crate::digest_rows::{
    DigestAlert, DigestRow, StatusChangeRow, TradeActive, digest_alerts, digest_opened,
    digest_reminded, digest_sent, latest_digest, system_moved_to, system_status_changes,
    trade_active_counts,
};
pub use crate::help_keyword_of::{contact_created_at, help_keyword_of};
pub use crate::help_request_keys::help_requests_of_homeowner;
pub use crate::help_requests::{
    Asker, HELP_ANSWERED_WITHIN, HELP_PUSH_ITEM, HelpLimits, HelpOpened, HelpRequest,
    add_owner_reply, help_keyword_recent, help_request, open_help_request, open_help_requests,
    record_help_keyword, set_help_closed,
};
pub use crate::latest_audit::{BACKUP_EXPORT_FAILED_ACTION, BACKUP_EXPORTED_ACTION, latest_audit};
pub use crate::models::{
    Actor, AuditEntry, AuditRow, Change, NewAlert, OpsError, Severity, Switch, is_code_name,
};
pub use crate::owner_alerts::{
    AlertSubject, OWNER_ACK_ACTION, PushedAlert, acknowledge_pushed_alert, alert_raised_at,
    alert_subject, promote_call_back, pushed_alerts,
};
pub use crate::owner_alerts::{WAITING_ALERTS_MAX, WaitingAlert, waiting_alerts};
pub use crate::safe_mode::{
    SAFE_MODE_AFTER, SAFE_MODE_EVERY, SAFE_MODE_KIND, SAFE_MODE_KINDS, SAFE_MODE_OFF_ACTION,
    SAFE_MODE_ON_ACTION, check_safe_mode, run_safe_mode_check, safe_mode_on, schedule_safe_mode,
};
pub use crate::scorecard_inputs::{
    NotAFit, NotAFitCount, NotAFitReason, WEEK_MINUTES_MAX, WeekMinutes, minutes_for_week,
    not_a_fit_counts, record_minutes, record_not_a_fit,
};
pub use crate::service::{
    EXPORT_PAGE_MAX, export_audit, is_paused, paused_trades, raise_alert, raise_alert_as,
    raise_kind_once,
};
pub use crate::status_banner::{BannerBy, banner_shown, clear_banner, show_banner};
pub use crate::volume_check::{VOLUME_LOW_ALERT, VolumeLevel, check_volume, volume_level};

/// The `core.task` kind of one off-database stream event; `server` registers its writer
/// (`app/server/src/offdb_stream.rs`), since `ops` calls no adapter (OPS-011).
pub const STREAM_KIND: &str = "ops.offdb_stream";

/// One event for the off-database stream (OPS-011). Every field is an ID, a code name, a route
/// template, a status code or a time, never a contact value or free text (PRIV-028, PRIV-029).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamEvent<'a> {
    /// An `ops.audit_log` row, by ID; the writer reads it and chains it to the row before.
    Audit(i64),
    /// One web request: its request ID (when it was a UUID), the matched route template (never
    /// the path, which can hold a token), the status code and when it ended. Never deduplicated:
    /// a client may send its own `x-request-id`, so every request keeps its own line.
    Request {
        /// The `x-request-id` the request carried, if it parsed as a UUID.
        request_id: Option<Uuid>,
        /// The route template, such as `/q/{token}`, or `unmatched`.
        route: &'a str,
        /// The HTTP status code returned.
        status: u16,
        /// When the response was produced.
        at: Timestamp,
    },
    /// One AI structured reading: its record ID and its enumerated fields, each a code name and
    /// a code value, so no AI-written text leaves through the stream (PRIV-029).
    AiReading {
        /// The `ai.reading` row's ID.
        reading_id: Uuid,
        /// The enumerated fields as `(name, value)`, both code names.
        fields: &'a [(&'static str, &'static str)],
    },
}

impl StreamEvent<'_> {
    /// The task payload and dedupe key for this event (OPS-011).
    fn task(&self) -> Result<(Value, Option<String>), OpsError> {
        Ok(match *self {
            Self::Audit(id) => (
                json!({"stream": "audit", "id": id}),
                Some(format!("offdb.audit.{id}")),
            ),
            Self::Request {
                request_id,
                route,
                status,
                at,
            } => (
                json!({"stream": "request", "request_id": request_id.map(|id| id.to_string()),
                    "route": route, "status": status, "at": at.to_string()}),
                None,
            ),
            Self::AiReading { reading_id, fields } => (
                json!({"stream": "ai_reading", "reading_id": reading_id.to_string(),
                    "fields": code_fields(fields)?}),
                Some(format!("offdb.ai_reading.{reading_id}")),
            ),
        })
    }
}

/// The enumerated AI fields as a JSON object, each name and value checked as a code name, so no
/// AI-written text can enter the stream (PRIV-029).
fn code_fields(fields: &[(&'static str, &'static str)]) -> Result<Map<String, Value>, OpsError> {
    if fields
        .iter()
        .any(|(n, v)| !is_code_name(n) || !is_code_name(v))
    {
        return Err(OpsError::NotACodeName("fields"));
    }
    Ok(fields
        .iter()
        .map(|(n, v)| ((*n).to_owned(), Value::from(*v)))
        .collect())
}

/// Enqueues `event` for the off-database stream on the caller's connection, so it commits with
/// the row it copies (OPS-011). An event already queued is not queued
/// twice (its dedupe key). It is due at once (the wall clock: a copy is not a business timer);
/// `server`'s handler writes it to storage.
///
/// # Errors
///
/// [`OpsError::NotACodeName`] for an AI field that is not a code name, before anything is
/// written, or [`OpsError::Database`].
pub async fn stream_event(db: &mut PgConnection, event: &StreamEvent<'_>) -> Result<(), OpsError> {
    let (payload, dedupe_key) = event.task()?;
    let mut task = NewTask::new(STREAM_KIND, payload, Timestamp::now());
    task.dedupe_key = dedupe_key;
    enqueue(db, &task).await.map_err(|_| OpsError::Database)?;
    Ok(())
}

/// Writes one audit row on the caller's connection and enqueues its off-database copy in the same
/// transaction, returning the row's ID (JOB-005, OPS-010, OPS-011). Call it inside the
/// transaction that makes the change. The row holds record IDs and code names only (PRIV-028).
///
/// # Errors
///
/// [`OpsError::NotACodeName`] before anything is written, or [`OpsError::Database`].
pub async fn audit(db: &mut PgConnection, entry: &AuditEntry) -> Result<i64, OpsError> {
    let id = service::audit(db, entry).await?;
    stream_event(db, &StreamEvent::Audit(id)).await?;
    Ok(id)
}

/// The audit action of a critical alert acknowledged automatically; the weekly digest lists these
/// rows (OPS-028).
pub const ALERT_ACKNOWLEDGED_ACTION: &str = "ops.alert_acknowledged";

/// Acknowledges the open critical alert `alert` at `at` when the safety voice call for it was
/// answered by a person (OPS-028, CALL-019): sets its `resolved_at` and writes one
/// [`ALERT_ACKNOWLEDGED_ACTION`] audit row by the system, in one transaction. Returns false,
/// writing nothing, for an alert already resolved, not critical, or unknown, so a repeat is safe.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn acknowledge_alert(
    db: &mut PgConnection,
    alert: Uuid,
    at: Timestamp,
) -> Result<bool, OpsError> {
    use jiff_sqlx::ToSqlx;
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let done = sqlx::query_scalar!(
        "UPDATE ops.alert SET resolved_at = $2 \
         WHERE id = $1 AND severity = 'critical' AND resolved_at IS NULL RETURNING id",
        alert,
        at.to_sqlx() as _,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    if done.is_none() {
        return Ok(false);
    }
    let entry = AuditEntry {
        actor: Actor::System,
        action: ALERT_ACKNOWLEDGED_ACTION,
        subject_kind: "ops.alert",
        subject_id: alert,
        change: Change::Action,
    };
    audit(&mut tx, &entry).await?;
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(true)
}

/// Writes `entry` (through [`audit`]) only when no audit row with its action and subject exists,
/// in one transaction under an advisory lock on the action and subject, so two runs at once write
/// one row; returns whether it was written now. A claim a handler commits before an outside effect
/// it must cause at most once (JOB-006, CALL-019: one safety call per emergency).
///
/// # Errors
///
/// [`OpsError::NotACodeName`] before anything is written, or [`OpsError::Database`].
pub async fn audit_once(db: &mut PgConnection, entry: &AuditEntry) -> Result<bool, OpsError> {
    entry.check()?;
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let key = format!(
        "{}:{}:{}",
        entry.action, entry.subject_kind, entry.subject_id
    );
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended($1::text, 21))) AS lock"#,
        key,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    let seen = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM ops.audit_log WHERE subject_kind = $1 AND subject_id = $2 AND action = $3) AS "seen!""#,
        entry.subject_kind,
        entry.subject_id,
        entry.action,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    if seen {
        return Ok(false);
    }
    audit(&mut tx, entry).await?;
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(true)
}

/// JOB-006: true when an audit row with `action` about `subject` exists,
/// the read side of a mark [`audit_once`] writes (the inbound retry's "handled" mark per inbox row).
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn audited(
    db: &mut PgConnection,
    action: &str,
    subject: (&str, Uuid),
) -> Result<bool, OpsError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM ops.audit_log WHERE subject_kind = $1 AND subject_id = $2 AND action = $3) AS "seen!""#,
        subject.0,
        subject.1,
        action,
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(OpsError::Database))
}

/// BIZ-009: true when the newest audit row about `subject` that is
/// either a status change or a change of `field` is the field change; false when it is a status
/// change or there is none. `businesses` reads with it whether a rule's pause replaced the owner's
/// own pause (`pause_reason` changed with no status row after it).
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn field_changed_last(
    db: &mut PgConnection,
    subject: (&str, Uuid),
    field: &str,
) -> Result<bool, OpsError> {
    let latest = sqlx::query_scalar!(
        "SELECT field FROM ops.audit_log WHERE subject_kind = $1 AND subject_id = $2 \
         AND (to_status IS NOT NULL OR field = $3) ORDER BY id DESC LIMIT 1",
        subject.0,
        subject.1,
        field,
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(OpsError::Database))?;
    Ok(latest.flatten().as_deref() == Some(field))
}

/// The ID of the newest audit row below `id`, the row the off-database chain links `id` to
/// (PRIV-029); none when `id` is the first. One indexed lookup, however far below it is.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn previous_audit_id(db: &mut PgConnection, id: i64) -> Result<Option<i64>, OpsError> {
    sqlx::query_scalar!("SELECT max(id) FROM ops.audit_log WHERE id < $1", id)
        .fetch_one(db)
        .await
        .map_err(database_failure(OpsError::Database))
}

/// Turns `switch` on or off, logging the change with its actor in `ops.switch_history` and
/// `ops.audit_log` (OPS-003, SEC-006), and enqueues the audit row's off-database copy in the same
/// transaction (OPS-011). Returns false, writing nothing, when it was already in that state.
/// The row is the switch's newest audit row: the flip holds the switch row's lock until commit,
/// so no other change of this switch can have a later one.
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn set_switch(
    db: &mut PgConnection,
    switch: Switch,
    paused: bool,
    actor: Actor,
) -> Result<bool, OpsError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    if !service::set_switch(&mut tx, switch, paused, actor).await? {
        return Ok(false);
    }
    let (name, scope_id) = switch.columns();
    let id = sqlx::query_scalar!(
        r#"SELECT max(a.id) AS "id!" FROM ops.audit_log a JOIN ops.pause_switch s
           ON a.subject_kind = 'ops.pause_switch' AND a.subject_id = s.id
           WHERE s.name = $1 AND s.scope_id IS NOT DISTINCT FROM $2"#,
        name,
        scope_id,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    stream_event(&mut tx, &StreamEvent::Audit(id)).await?;
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(true)
}

/// OPS-004: true while an alert of `kind` about `subject` is open (not resolved), so a
/// check that runs again raises nothing new for the same thing (the no-handler check).
///
/// # Errors
///
/// [`OpsError::Database`].
pub async fn alert_open(
    db: &mut PgConnection,
    kind: &str,
    subject: (&str, Uuid),
) -> Result<bool, OpsError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM ops.alert WHERE kind = $1 AND subject_kind = $2
           AND subject_id = $3 AND resolved_at IS NULL) AS "open!""#,
        kind,
        subject.0,
        subject.1,
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(OpsError::Database))
}

/// OPS-004: raises a `kind` alert about `subject` unless one is open,
/// checking and raising in one transaction under an advisory lock on the kind and subject (as
/// [`audit_once`] does), so two checks at once raise one alert; returns the new alert's ID, or
/// `None` when one was open. `ops.alert` has no unique index on an open alert, so the lock is what
/// keeps it to one (the no-handler check, which the worker may run several of at once).
///
/// # Errors
///
/// [`OpsError::NotACodeName`] (nothing is written), or [`OpsError::Database`].
pub async fn raise_alert_once(
    db: &mut PgConnection,
    kind: &'static str,
    severity: Severity,
    subject: (&'static str, Uuid),
) -> Result<Option<Uuid>, OpsError> {
    let alert = NewAlert {
        kind,
        severity,
        subject: Some(subject),
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let key = format!("ops.alert:{kind}:{}:{}", subject.0, subject.1);
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended($1::text, 21))) AS lock"#,
        key,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    if alert_open(&mut tx, kind, subject).await? {
        return Ok(None);
    }
    let id = raise_alert(&mut tx, &alert).await?;
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(Some(id))
}

/// LIC-008: raises a subject-less `kind` alert unless one of that kind was already raised
/// this Arizona day (UTC-7, by the database clock), checking and raising in one transaction under
/// an advisory lock on the kind, so two raises at once give one alert; returns the new alert's ID,
/// or `None` when today's was already raised.
///
/// # Errors
///
/// [`OpsError::NotACodeName`] (nothing is written), or [`OpsError::Database`].
pub async fn raise_alert_once_a_day(
    db: &mut PgConnection,
    kind: &'static str,
    severity: Severity,
) -> Result<Option<Uuid>, OpsError> {
    let alert = NewAlert {
        kind,
        severity,
        subject: None,
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OpsError::Database))?;
    let key = format!("ops.alert_day:{kind}");
    sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended($1::text, 21))) AS lock"#,
        key,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    let raised = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM ops.alert WHERE kind = $1 AND subject_kind IS NULL
           AND ((raised_at AT TIME ZONE 'UTC') - interval '7 hours')::date
             = ((now() AT TIME ZONE 'UTC') - interval '7 hours')::date) AS "raised!""#,
        kind,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OpsError::Database))?;
    if raised {
        return Ok(None);
    }
    let id = raise_alert(&mut tx, &alert).await?;
    tx.commit()
        .await
        .map_err(database_failure(OpsError::Database))?;
    Ok(Some(id))
}

/// Subjects with an open alert of `kind` and no `action` audit mark.
/// Read both facts in one snapshot so a retry can check its whole inbox batch
/// without sending message text or sender details to ops.
///
/// # Errors
///
/// [`OpsError::Database`] if the read fails.
pub async fn unmarked_open_alerts(
    db: &mut PgConnection,
    kind: &str,
    action: &str,
    subjects: (&str, &[Uuid]),
) -> Result<Vec<Uuid>, OpsError> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT a.subject_id AS "subject_id!" FROM ops.alert a
           WHERE a.kind = $1 AND a.resolved_at IS NULL
             AND a.subject_kind = $2 AND a.subject_id = ANY($3)
             AND NOT EXISTS (SELECT 1 FROM ops.audit_log m
                             WHERE m.subject_kind = a.subject_kind
                               AND m.subject_id = a.subject_id AND m.action = $4)"#,
        kind,
        subjects.0,
        subjects.1,
        action,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(OpsError::Database))
}
