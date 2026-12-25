//! "That number is old" resumes when the record shows a new contact (T690, D-4361; BIZ-026,
//! BIZ-002, QH-001, LIC-008; D-178, D-254, D-1699, D-1712, D-2954).
//!
//! [`run_record_resume`] is the daily [`RESUME_KIND`] run chain, due [`RESUME_LAG`] after the ROC
//! list's run hour. Its payload carries the last ROC list it acted on and the last sign-up it
//! queued (IDs only). When the latest recorded ROC list is newer, it queues one
//! [`RESUME_ONE_KIND`] task per sign-up with `waiting_on_record_since` set, at most the batch
//! ([`RESUME_BATCH_KEY`], default [`RESUME_BATCH`]) per list, in business ID order from the one
//! after the last queued round to the start, so every waiting sign-up is reached in turn and those
//! not reached on one list come first on the next; the dedupe key `<kind>.<business>.<list date>`
//! gives one lookup per list. No column is added and no SQL here names `core` (TD-SEC-10; D-5217):
//! the start-up seed asks `core::api::due_or_running` whether a run is live and keys by due time.
//!
//! [`run_resume_one`] holds itself to 8 a.m. Arizona before any lookup outside 8 a.m. to 8 p.m.
//! Arizona. It releases its checkout for the license lookup and rechecks the binding
//! afterwards (a failed, misread or missing record does nothing and
//! waits for the next list), then calls [`crate::signup::resume_wait`] and the identity chain with
//! the record held in memory, so the code goes only to the new record contact (D-1712). A text step
//! whose record phone's area-code time is still outside 8 a.m. to 8 p.m. rolls back and re-queues
//! under `<kind>.held.<business>.<list date>.<until>` (QH-001); an email or letter step is not held.
//!
//! The send is in three parts (D-7683, L-2862; SEC-018): the resume commits with a task that says
//! the send began, Verify is called with no connection held, and the step is recorded. A run that
//! ends in between sends nothing again, since Twilio does not honour our key: the retry finds no
//! wait, and the task records the step [`SETTLE_AFTER`] later, so the person's page shows the code
//! screen with the next way to get a code. On the record's last step there is no such task; the
//! page then still offers the code, and a press sends it under the same key.
//! Nothing from the record is stored or logged (PRIV-001, D-1699).

use jiff::tz::{TimeZone, offset};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{LicenseRecords, VerifyAdapter};
use laftly_core::api::{
    Claimed, Clock, HandlerError, NewTask, SettingsError, due_or_running, enqueue,
};
use laftly_licensing::api::{DailyListSettings, latest_roc_list, next_slot};
use laftly_messaging::api::{AreaCodes, SendWindow, window};
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;
use sqlx::pool::PoolConnection;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool, Postgres};

use crate::identity::{ChainSend, NextSend, RecordContacts, Step, next_send, next_step};
use crate::models::{self, BusinessesError, db};
use crate::signup::{RecordWait, SignupError, record_wait, resume_wait, wait_again};
use crate::signup_record::{RecordFound, SignupRecord, record_target};

/// The `core.task` kind of the daily resume run (BIZ-026).
pub const RESUME_KIND: &str = "businesses.record_resume";
/// The `core.task` kind of one sign-up's record lookup (BIZ-026); payload `{"business": <id>}`.
pub const RESUME_ONE_KIND: &str = "businesses.record_resume_one";
/// The setting for the sign-ups looked up per ROC list (BIZ-026).
pub const RESUME_BATCH_KEY: &str = "LAFTLY_BIZ_RESUME_BATCH";
/// The default of [`RESUME_BATCH_KEY`].
pub const RESUME_BATCH: u32 = 25;
/// How long after the ROC list's run hour the resume run is due.
pub const RESUME_LAG: SignedDuration = SignedDuration::from_mins(30);
/// How long after a send began its step is recorded if the run never did: past Verify's timeout, as
/// the sign-in code's reservation (`portals.code_send`, D-2349).
const SETTLE_AFTER: SignedDuration = SignedDuration::from_secs(75);
const DAY: SignedDuration = SignedDuration::from_hours(24);
const FAILED: HandlerError = HandlerError("the record resume database call failed");
const NOT_SENT: HandlerError = HandlerError("the record resume code was not sent");
const BAD_PAYLOAD: HandlerError = HandlerError("the record resume payload is not a business");

/// BIZ-026: reads [`RESUME_BATCH_KEY`]; absent or empty keeps [`RESUME_BATCH`].
///
/// # Errors
/// [`SettingsError::Invalid`] naming the key when the value is not a whole number from 1 to 1000.
pub fn resume_batch<I>(pairs: I) -> Result<u32, SettingsError>
where
    I: IntoIterator<Item = (String, String)>,
{
    let value = pairs.into_iter().find(|(k, _)| k == RESUME_BATCH_KEY);
    match value.map(|(_, v)| v.trim().to_owned()) {
        Some(v) if !v.is_empty() => v
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=1000).contains(n))
            .ok_or(SettingsError::Invalid(RESUME_BATCH_KEY)),
        _ => Ok(RESUME_BATCH),
    }
}

/// Queues the next run due after `now`, [`RESUME_LAG`] after a daily list run hour, carrying
/// `payload`, once per day (dedupe key by the slot). A call between the list hour and its run takes
/// today's run, not tomorrow's (Hermes L-2859). Returns whether it was queued now.
async fn queue_run(
    conn: &mut PgConnection,
    now: Timestamp,
    lists: DailyListSettings,
    payload: serde_json::Value,
) -> Result<bool, BusinessesError> {
    let since = now.checked_sub(RESUME_LAG);
    let since = since.map_err(|_| BusinessesError::Database)?;
    let slot = next_slot(since, lists.run_hour, DAY).ok_or(BusinessesError::Database)?;
    let due = slot.checked_add(RESUME_LAG);
    let due = due.map_err(|_| BusinessesError::Database)?;
    let mut task = NewTask::new(RESUME_KIND, payload, due);
    task.dedupe_key = Some(format!("{RESUME_KIND}.{}", slot.as_second()));
    let queued = enqueue(conn, &task).await;
    Ok(queued.map_err(|_| BusinessesError::Database)?.is_some())
}

/// BIZ-026, JOB-006: seeds the run chain with no list acted on yet; a no-op while any run of the
/// chain is due or running (`core::api::due_or_running`), so a start-up never takes the key the
/// live chain's next run needs, even with an overdue run not yet claimed. Otherwise it queues the
/// next run (`queue_run`). A chain lost to a dead letter is seeded again. The check and the queue
/// hold one lock, so of two workers starting at once the second sees the first one's run (Hermes
/// L-2857); a running chain needs no lock, since its task stays live until its next run is queued.
///
/// # Errors
/// [`BusinessesError::Database`].
pub async fn schedule_record_resume(
    conn: &mut PgConnection,
    now: Timestamp,
    lists: DailyListSettings,
) -> Result<(), BusinessesError> {
    let mut tx = db(conn.begin().await)?;
    let lock = sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 690))",
        RESUME_KIND
    );
    db(lock.execute(&mut *tx).await)?;
    let prefix = format!("{RESUME_KIND}.");
    let live = due_or_running(&mut tx, RESUME_KIND, &prefix).await;
    if live.map_err(|_| BusinessesError::Database)? {
        return Ok(());
    }
    queue_run(&mut tx, now, lists, json!({})).await?;
    db(tx.commit().await)
}

/// The [`RESUME_KIND`] handler (BIZ-026, JOB-006): when the latest ROC list is not the one its
/// payload says it acted on, [`queue_resumes`]; otherwise it only queues the next run with the
/// same payload.
///
/// # Errors
/// A fixed [`HandlerError`]; a retry queues nothing twice.
pub async fn run_record_resume(
    pool: &PgPool,
    task: &Claimed,
    now: Timestamp,
    (lists, batch): (DailyListSettings, u32),
) -> Result<(), HandlerError> {
    let acted = task.payload.get("list").and_then(|v| v.as_str());
    let after = task.payload.get("after").and_then(|v| v.as_str());
    let after = after.and_then(|v| v.parse::<Uuid>().ok());
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    let latest = latest_list(&mut conn).await.map_err(|_| FAILED)?;
    let done = match latest {
        Some(list) if acted != Some(list.as_str()) => {
            let state = (list, after);
            let queued = queue_resumes(&mut conn, (now, lists, batch), state).await;
            queued.map(|_| ())
        }
        _ => {
            let same = task.payload.clone();
            queue_run(&mut conn, now, lists, same).await.map(|_| ())
        }
    };
    done.map_err(|_| FAILED)
}

/// The latest recorded ROC list's date, as `YYYY-MM-DD`.
async fn latest_list(conn: &mut PgConnection) -> Result<Option<String>, BusinessesError> {
    let latest = latest_roc_list(conn).await;
    let latest = latest.map_err(|_| BusinessesError::Database)?;
    Ok(latest.map(|day| day.to_string()))
}

/// BIZ-026: for ROC list `list`, queues one [`RESUME_ONE_KIND`] task per waiting sign-up, at most
/// `batch`, in business ID order from the one after `after` round to the start, and the next run
/// carrying the list and the last one queued, all in one transaction. When that next run was
/// already queued (an earlier attempt committed) it queues nothing. Returns how many it queued.
///
/// # Errors
/// [`BusinessesError::Database`].
pub async fn queue_resumes(
    conn: &mut PgConnection,
    (now, lists, batch): (Timestamp, DailyListSettings, u32),
    (list, after): (String, Option<Uuid>),
) -> Result<usize, BusinessesError> {
    let q = sqlx::query_scalar!(
        "SELECT business_id FROM businesses.signup WHERE waiting_on_record_since IS NOT NULL \
         ORDER BY (business_id <= $1) IS TRUE, business_id LIMIT $2",
        after,
        i64::from(batch)
    );
    let ids = db(q.fetch_all(&mut *conn).await)?;
    let mut tx = db(conn.begin().await)?;
    let last = ids.last().copied().or(after);
    let next = json!({ "list": list, "after": last });
    if !queue_run(&mut tx, now, lists, next).await? {
        return Ok(0);
    }
    for id in &ids {
        let mut task = NewTask::new(RESUME_ONE_KIND, json!({ "business": id }), now);
        task.dedupe_key = Some(format!("{RESUME_ONE_KIND}.{id}.{list}"));
        let queued = enqueue(&mut tx, &task).await;
        queued.map_err(|_| BusinessesError::Database)?;
    }
    db(tx.commit().await)?;
    Ok(ids.len())
}

/// The parts one lookup needs: the license-record source, Verify and the ID secret.
pub type ResumeParts<'a, S, V> = (&'a S, &'a V, &'a SecretString);

/// The [`RESUME_ONE_KIND`] handler (BIZ-026, BIZ-002, QH-001, LIC-008): outside 8 a.m. to 8 p.m.
/// Arizona it re-queues itself for 8 a.m. with no lookup; otherwise one lookup and, on a changed
/// record contact, the resume and the next code (the module doc). The time is read from `clock`
/// again after the lookup, so a lookup that runs past 8 p.m. holds the code too (Hermes L-2861).
/// A task that carries a begun send ([`begun_task`]) only settles it, at any hour.
///
/// # Errors
/// A fixed [`HandlerError`]: the task retries; a refused code keeps the sign-up waiting.
pub async fn run_resume_one<S: LicenseRecords, V: VerifyAdapter>(
    pool: &PgPool,
    task: &Claimed,
    parts: ResumeParts<'_, S, V>,
    clock: &(impl Clock + ?Sized),
) -> Result<(), HandlerError> {
    let business = task.payload.get("business").and_then(|v| v.as_str());
    let business = business.and_then(|v| v.parse::<Uuid>().ok());
    let business = business.ok_or(BAD_PAYLOAD)?;
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    if let Some(begun) = task.payload.get("begun") {
        let begun = Begun::read(begun).ok_or(BAD_PAYLOAD)?;
        return record_step(&mut conn, business, begun).await;
    }
    if let Some(until) = arizona_hold(clock.now()) {
        return hold(&mut conn, business, until).await;
    }
    let wait = record_wait(&mut conn, business).await.map_err(|_| FAILED)?;
    let Some(wait) = wait else {
        return Ok(());
    };
    let Some((mut conn, found)) = look_up(pool, conn, business, parts.0).await? else {
        return Ok(());
    };
    let now = clock.now();
    if let Some(until) = arizona_hold(now) {
        return hold(&mut conn, business, until).await;
    }
    resume_and_send((pool, conn), &wait, (&found, (parts.1, parts.2)), now).await
}

/// BIZ-026, LIC-008: `business`'s one record lookup, with `conn` given back while the outside
/// source is read, and a connection after it; `None` for a failed or missing record or when the
/// business bound another license meanwhile (L-2865).
async fn look_up(
    pool: &PgPool,
    mut conn: PoolConnection<Postgres>,
    business: Uuid,
    records: &impl LicenseRecords,
) -> Result<Option<(PoolConnection<Postgres>, RecordFound)>, HandlerError> {
    let target = record_target(&mut conn, business).await;
    let target = target.map_err(|_| FAILED)?;
    drop(conn);
    let Some(record) = target.lookup(pool, records).await.map_err(|_| FAILED)? else {
        return Ok(None);
    };
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    let still = record_target(&mut conn, business).await;
    if target != still.map_err(|_| FAILED)? {
        return Ok(None);
    }
    let read = target.complete(&mut conn, &record).await;
    Ok(match read.map_err(|_| FAILED)? {
        SignupRecord::Read(found) => Some((conn, found)),
        _ => None,
    })
}

/// D-7683 (L-2862): the resume on `found`'s new contact committed with its begun send, then
/// Verify's send with no connection or lock held, then the step recorded. A code Verify refused
/// (`AdapterError::refused`) puts the wait back and the retry sends it under the same key. One
/// whose outcome is unknown, a 5xx answer included, is never sent again by itself: it is recorded as sent, or, on the record's last step, left for
/// the person's own press.
async fn resume_and_send<V: VerifyAdapter>(
    (pool, mut conn): (&PgPool, PoolConnection<Postgres>),
    wait: &RecordWait,
    (found, (verify, secret)): (&RecordFound, (&V, &SecretString)),
    now: Timestamp,
) -> Result<(), HandlerError> {
    let business = wait.business;
    let send = match begin_send(&mut conn, (wait, secret), found, now).await? {
        Resumed::Nothing => return Ok(()),
        Resumed::Hold(until) => return hold(&mut conn, business, until).await,
        Resumed::Send(send) => send,
    };
    drop(conn);
    let sent = send.send(verify).await;
    let mut conn = pool.acquire().await.map_err(|_| FAILED)?;
    match sent {
        Ok(()) => record_step(&mut conn, business, Begun::of(&send)).await,
        Err(e) if e.refused() => {
            let again = wait_again(&mut conn, wait, (send.tried, send.attempt)).await;
            if again.map_err(|_| FAILED)? {
                return Err(NOT_SENT);
            }
            Ok(())
        }
        Err(_) => {
            if next_step(found.contacts(), Some(send.step)).is_none() {
                return Ok(());
            }
            record_step(&mut conn, business, Begun::of(&send)).await
        }
    }
}

/// What [`begin_send`] committed or found.
enum Resumed<'a> {
    /// No code for Verify to send: no resume, or a letter step, which is only recorded.
    Nothing,
    /// The step's text is outside its window until then; nothing was stored.
    Hold(Timestamp),
    /// The sign-up resumed and this code is to be sent now.
    Send(ChainSend<'a>),
}

/// The resume and what the send needs in one short transaction (D-7683): the wait ended, the
/// step's episode and, with a later step left on the record, the [`begun_task`] that records the
/// step if this run never does. Held when the step's text is outside the record phone's window at
/// `now` (QH-001).
async fn begin_send<'a>(
    conn: &mut PgConnection,
    (wait, secret): (&RecordWait, &SecretString),
    found: &'a RecordFound,
    now: Timestamp,
) -> Result<Resumed<'a>, HandlerError> {
    let mut tx = conn.begin().await.map_err(|_| FAILED)?;
    let business = wait.business;
    let resumed = resume_wait(&mut tx, secret, wait, found.seen()).await;
    if !resumed.map_err(|_| FAILED)? {
        return Ok(Resumed::Nothing);
    }
    match text_window(&mut tx, business, found.contacts(), now).await? {
        Gate::Send => {}
        Gate::Wait => return Ok(Resumed::Nothing),
        Gate::Hold(until) => return Ok(Resumed::Hold(until)),
    }
    let send = match next_send(&mut tx, secret, business, found.seen(), now).await {
        Ok(NextSend::Send(send)) => Some(send),
        Ok(NextSend::Nothing) => None,
        Err(SignupError::Businesses(BusinessesError::Refused)) => return Ok(Resumed::Nothing),
        Err(_) => return Err(FAILED),
    };
    let by_verify = send.as_ref().is_some_and(ChainSend::by_verify);
    if let Some(send) = &send {
        if !by_verify {
            record_step(&mut tx, business, Begun::of(send)).await?;
        } else if next_step(found.contacts(), Some(send.step)).is_some() {
            let task = begun_task(business, Begun::of(send), now)?;
            enqueue(&mut tx, &task).await.map_err(|_| FAILED)?;
        }
    }
    tx.commit().await.map_err(|_| FAILED)?;
    Ok(match send.filter(|_| by_verify) {
        Some(send) => Resumed::Send(send),
        None => Resumed::Nothing,
    })
}

/// A send that began: the step it is for, the step before it and its episode. IDs and codes only.
#[derive(Debug, Clone, Copy)]
struct Begun {
    step: Step,
    tried: Option<Step>,
    attempt: i32,
}

impl Begun {
    const fn of(send: &ChainSend<'_>) -> Self {
        Self {
            step: send.step,
            tried: send.tried,
            attempt: send.attempt,
        }
    }

    /// The payload [`begun_task`] wrote.
    fn read(value: &serde_json::Value) -> Option<Self> {
        let step = |field: &str| value[field].as_str().and_then(Step::from_code);
        let attempt = value["attempt"].as_i64()?;
        Some(Self {
            step: step("step")?,
            tried: step("tried"),
            attempt: i32::try_from(attempt).ok()?,
        })
    }
}

/// D-7683: the task, committed with the resume, that records `begun`'s step [`SETTLE_AFTER`] later
/// when the run that sends its code never came back to do so. It sends nothing. The task of a
/// refused try can also record the step of a later try under the same episode, a little early.
fn begun_task(business: Uuid, begun: Begun, now: Timestamp) -> Result<NewTask, HandlerError> {
    let Begun {
        step,
        tried,
        attempt,
    } = begun;
    let begun = json!({ "step": step.code(), "tried": tried.map(Step::code), "attempt": attempt });
    let payload = json!({ "business": business, "begun": begun });
    let due = now.checked_add(SETTLE_AFTER).map_err(|_| FAILED)?;
    let mut task = NewTask::new(RESUME_ONE_KIND, payload, due);
    let at = now.as_second();
    task.dedupe_key = Some(format!("{RESUME_ONE_KIND}.begun.{business}.{attempt}.{at}"));
    Ok(task)
}

/// D-7683: records `begun`'s step while the sign-up is still as its resume left it; a wait put
/// back, a press of the person's own or a step already recorded changes nothing.
async fn record_step(
    conn: &mut PgConnection,
    business: Uuid,
    begun: Begun,
) -> Result<(), HandlerError> {
    let q = sqlx::query!(
        "UPDATE businesses.signup SET identity_step = $3 WHERE business_id = $1 \
         AND identity_step IS NOT DISTINCT FROM $2 AND identity_attempt = $4 \
         AND waiting_on_record_since IS NULL AND NOT code_done",
        business,
        begun.tried.map(Step::code),
        begun.step.code(),
        begun.attempt
    );
    q.execute(conn).await.map(drop).map_err(|_| FAILED)
}

/// What the resumed step's text may do now (QH-001).
enum Gate {
    /// Not a text step, or inside the window in both zones.
    Send,
    /// A text step outside the area-code window: re-queue for `until`.
    Hold(Timestamp),
    /// A record phone the area-code table cannot place: never texted, keep waiting (QH-003).
    Wait,
}

/// QH-001: the gate of the step the resumed sign-up sends next, read inside the resume's
/// transaction; only a text step is held, to the next instant both zones are open.
async fn text_window(
    tx: &mut PgConnection,
    business: Uuid,
    contacts: &RecordContacts,
    now: Timestamp,
) -> Result<Gate, HandlerError> {
    let stored = models::signup_state(tx, business)
        .await
        .map_err(|_| FAILED)?;
    let steps = [Step::Text, Step::Email, Step::Letter];
    let tried = steps
        .into_iter()
        .find(|s| stored.step.as_deref() == Some(s.code()));
    let phone = contacts.texting_phone.as_ref();
    let Some(phone) = phone.filter(|_| next_step(contacts, tried) == Some(Step::Text)) else {
        return Ok(Gate::Send);
    };
    let table = AreaCodes::embedded().map_err(|_| FAILED)?;
    match window(&table, &e164(phone), now).map_err(|_| FAILED)? {
        SendWindow::Now => Ok(Gate::Send),
        SendWindow::Hold { until } => Ok(Gate::Hold(until)),
        SendWindow::OptedOut | SendWindow::NotTextable => Ok(Gate::Wait),
    }
}

/// A record phone as `+1` and ten digits for the area-code table; anything else is left as it
/// is, which the table refuses.
fn e164(phone: &SecretString) -> String {
    let raw = phone.expose_secret();
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    match digits.len() {
        10 => format!("+1{digits}"),
        11 if digits.starts_with('1') => format!("+{digits}"),
        _ => raw.to_owned(),
    }
}

/// QH-001: the next 8 a.m. Arizona when `now` is outside 8 a.m. to 8 p.m. Arizona, else `None`.
#[must_use]
pub fn arizona_hold(now: Timestamp) -> Option<Timestamp> {
    let zone = TimeZone::fixed(offset(-7));
    let local = now.to_zoned(zone.clone());
    if (8..20).contains(&local.hour()) {
        return None;
    }
    let day = if local.hour() < 8 {
        local.date()
    } else {
        local.date().tomorrow().ok()?
    };
    let at = day.at(8, 0, 0, 0).to_zoned(zone).ok()?;
    Some(at.timestamp())
}

/// QH-001: re-queues the sign-up's lookup for `until` under its own held key (the target time in
/// it, so a second hold is never dropped); the payload carries no contact.
async fn hold(
    conn: &mut PgConnection,
    business: Uuid,
    until: Timestamp,
) -> Result<(), HandlerError> {
    let list = latest_list(conn).await.map_err(|_| FAILED)?;
    let list = list.unwrap_or_default();
    let mut task = NewTask::new(RESUME_ONE_KIND, json!({ "business": business }), until);
    let at = until.as_second();
    task.dedupe_key = Some(format!("{RESUME_ONE_KIND}.held.{business}.{list}.{at}"));
    enqueue(conn, &task).await.map(|_| ()).map_err(|_| FAILED)
}
