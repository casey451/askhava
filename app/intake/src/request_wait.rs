//! Reminds, then closes, a request that stopped before it had a job.
//!
//! The reminder goes after 24 hours and the close after 72. Once a job opens, the job's own
//! no-reply timer in `handlers` takes over.
//! Requirements: INT-019, INT-049.
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, Clock, HandlerError, NewTask, Registry, enqueue};
use laftly_messaging::api::{Language, SendWindow, render, send_window, spanish_switch};
use laftly_ops::api::{Actor, AuditEntry, Change, audit, audited};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection, PgPool, types::Uuid};

use crate::handlers::{queue_body, texting_window};
use crate::job_texts::JobTextKeys;
use crate::models::{self, ConversationRow, IntakeError};
use crate::rules::language_from_code;
use crate::safe_again::reminder_template;
use crate::service::may_text_request;

const KIND: &str = "intake.request_no_reply";
const ACTION: &str = "intake.request_closed_no_reply";
const SUBJECT: &str = "intake.conversation";
const REMIND: SignedDuration = SignedDuration::from_hours(24);
const CLOSE: SignedDuration = SignedDuration::from_hours(72);

#[derive(Clone, Copy)]
struct Wait {
    request: Uuid,
    from: Timestamp,
    step: &'static str,
}

impl Wait {
    fn due(self) -> Timestamp {
        if self.step == "remind" {
            texting_window(self.from + REMIND)
        } else {
            self.from + CLOSE
        }
    }
}

/// INT-019, INT-049: schedule from opening or the latest heard row, only before a job opens.
pub(crate) async fn schedule(db: &mut PgConnection, request: Uuid) -> Result<(), IntakeError> {
    let Some(row) = models::conversation(db, request).await? else {
        return Ok(());
    };
    if row.closed_at.is_some() || !models::request_jobs(db, request).await?.is_empty() {
        return Ok(());
    }
    let from = latest(db, &row).await?;
    pair(db, request, from).await
}

async fn latest(db: &mut PgConnection, row: &ConversationRow) -> Result<Timestamp, IntakeError> {
    Ok(models::latest_answer_time(db, row.id, "heard")
        .await?
        .map_or(row.opened_at, |at| at.max(row.opened_at)))
}

async fn pair(db: &mut PgConnection, request: Uuid, from: Timestamp) -> Result<(), IntakeError> {
    for step in ["remind", "close"] {
        let wait = Wait {
            request,
            from,
            step,
        };
        queue(db, wait, wait.due()).await?;
    }
    Ok(())
}

async fn queue(db: &mut PgConnection, wait: Wait, at: Timestamp) -> Result<(), IntakeError> {
    let from = wait.from.as_microsecond();
    let payload = json!({"request": wait.request, "from": from, "step": wait.step});
    let mut task = NewTask::new(KIND, payload, at);
    task.dedupe_key = Some(format!(
        "{KIND}.{}.{}.{from}.{}",
        wait.request,
        wait.step,
        at.as_microsecond()
    ));
    enqueue(db, &task)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(())
}

fn parse(value: &Value) -> Option<Wait> {
    let step = match value["step"].as_str()? {
        "remind" => "remind",
        "close" => "close",
        "tell" => "tell",
        _ => return None,
    };
    Some(Wait {
        request: Uuid::parse_str(value["request"].as_str()?).ok()?,
        from: Timestamp::from_microsecond(value["from"].as_i64()?).ok()?,
        step,
    })
}

/// INT-019, INT-049: register the request clock even when the dev sender has no vault keys.
pub fn register_request_wait(
    registry: &mut Registry,
    secret: &SecretString,
    keys: Option<Arc<JobTextKeys>>,
    clock: &Arc<dyn Clock>,
) {
    let (secret, clock) = (secret.clone(), Arc::clone(clock));
    registry.register(KIND, move |pool, task| {
        run(pool, secret.clone(), keys.clone(), task, clock.now())
    });
}

async fn run(
    pool: PgPool,
    secret: SecretString,
    keys: Option<Arc<JobTextKeys>>,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let wait = parse(&task.payload).ok_or(HandlerError("bad request wait payload"))?;
    let mut db = pool
        .acquire()
        .await
        .map_err(|_| HandlerError("request wait failed"))?;
    step(&mut db, &secret, keys.as_deref(), wait, now)
        .await
        .map_err(|_| HandlerError("request wait failed"))
}

/// QH-001, CON-021: the messaging send gate reads the vault outside any transaction.
/// The final transaction rechecks request consent; the sender rechecks suppression at delivery.
async fn window(
    db: &mut PgConnection,
    keys: Option<&JobTextKeys>,
    wait: Wait,
    now: Timestamp,
) -> Result<Option<SendWindow>, IntakeError> {
    if !may_text_request(db, wait.request).await? {
        return Ok(None);
    }
    let Some((contact, _)) = models::recipient(db, wait.request).await? else {
        return Ok(None);
    };
    let keys = keys.ok_or(IntakeError::Vault)?;
    send_window(db, &keys.vault, contact, now)
        .await
        .map(Some)
        .map_err(|_| IntakeError::Outbox)
}

/// JOB-005: a held Tell belongs only to this clock's audited close, not another closing path.
async fn owned_close(
    db: &mut PgConnection,
    row: &ConversationRow,
    wait: Wait,
) -> Result<bool, IntakeError> {
    if row.closed_at != Some(wait.from + CLOSE) {
        return Ok(false);
    }
    audited(db, ACTION, (SUBJECT, row.id))
        .await
        .map_err(|_| IntakeError::Audit)
}

async fn waiting(db: &mut PgConnection, row: &ConversationRow) -> Result<bool, IntakeError> {
    Ok(row.closed_at.is_none() && models::request_jobs(db, row.id).await?.is_empty())
}

/// INT-019, INT-049: re-read after locking; obsolete generations repair a missed walker turn.
async fn step(
    db: &mut PgConnection,
    secret: &SecretString,
    keys: Option<&JobTextKeys>,
    wait: Wait,
    now: Timestamp,
) -> Result<(), IntakeError> {
    if now < wait.due() {
        return Ok(());
    }
    let Some(row) = models::conversation(db, wait.request).await? else {
        return Ok(());
    };
    let candidate = if wait.step == "tell" {
        owned_close(db, &row, wait).await?
    } else {
        waiting(db, &row).await? && latest(db, &row).await? == wait.from
    };
    let gate = if candidate {
        window(db, keys, wait, now).await?
    } else {
        None
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    // Homeowner first, then conversation: the order every inbound intake path uses, so a reply
    // racing this step waits instead of deadlocking.
    models::lock_homeowner(&mut tx, row.homeowner_id).await?;
    models::lock_conversation(&mut tx, wait.request).await?;
    let Some(row) = models::conversation(&mut tx, wait.request).await? else {
        return Ok(());
    };
    apply(&mut tx, secret, &row, wait, gate).await?;
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))
}

async fn apply(
    db: &mut PgConnection,
    secret: &SecretString,
    row: &ConversationRow,
    wait: Wait,
    gate: Option<SendWindow>,
) -> Result<(), IntakeError> {
    if wait.step == "tell" {
        if owned_close(db, row, wait).await? {
            tell(db, secret, wait, gate).await?;
        }
        return Ok(());
    }
    if !waiting(db, row).await? {
        return Ok(());
    }
    let from = latest(db, row).await?;
    if from > wait.from {
        return pair(db, row.id, from).await;
    }
    if from != wait.from {
        return Ok(());
    }
    if wait.step == "close" {
        if !models::close_request(db, row.id, wait.from + CLOSE).await? {
            return Ok(());
        }
        let entry = AuditEntry {
            actor: Actor::System,
            action: ACTION,
            subject_kind: SUBJECT,
            subject_id: row.id,
            change: Change::Action,
        };
        audit(db, &entry).await.map_err(|_| IntakeError::Audit)?;
        return tell(
            db,
            secret,
            Wait {
                step: "tell",
                ..wait
            },
            gate,
        )
        .await;
    }
    tell(db, secret, wait, gate).await
}

/// CON-021, QH-001: no SMS consent means silent close; held sends check again on their run.
async fn tell(
    db: &mut PgConnection,
    secret: &SecretString,
    wait: Wait,
    gate: Option<SendWindow>,
) -> Result<(), IntakeError> {
    if !may_text_request(db, wait.request).await? {
        return Ok(());
    }
    match gate {
        Some(SendWindow::Hold { until }) => return queue(db, wait, until).await,
        Some(SendWindow::Now) => {}
        _ => return Ok(()),
    }
    let Some((contact, code)) = models::recipient(db, wait.request).await? else {
        return Ok(());
    };
    let (template, hold) = if wait.step == "remind" {
        reminder_template(db, wait.request, "request_reminder").await?
    } else {
        ("request_closed_no_reply", None)
    };
    let language = language_from_code(&code);
    let spanish = language == Language::Es
        && spanish_switch(db)
            .await
            .map_err(|_| IntakeError::Database)?
            .is_on();
    let body = render(template, language, spanish, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    let subject: Vec<Uuid> = [wait.request].into_iter().chain(hold).collect();
    queue_body(db, secret, (contact, template), &subject, &body).await?;
    Ok(())
}
