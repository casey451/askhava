//! Times the Confirm reminders, extends the window, and ends a pick whose window ran out.
//!
//! No call is ever placed to a business: notices and reminders are emails, plus a text where the
//! business chose text. [`reminders`] lists one every [`WindowRules::reminder_minutes`] business
//! minutes, never at night; an emergency pick gets one. [`claim_reminder`] sends each once, and
//! [`extend_once`] stores each extension once per pick.
//! [`lapse`] ends a pick whose time ran out and moves it to the homeowner's backup; with none,
//! [`lapse_text`] is the homeowner's text. A pick whose business did press Confirm is never
//! recorded as expired: it ends as `payment_failed`.
//! Requirements: BIZ-033, BIZ-039, OPS-034, PICK-019, PICK-033, PICK-037, PICK-043, PICK-044 to
//! PICK-046, PICK-047.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::{Cents, add_business_minutes, arizona_time, dollars, is_business_hours};
use laftly_jobs::api::entered_payment_pending_since;
use laftly_messaging::api::{Language, short_name};
use laftly_ops::api::Actor;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::backup_choice::{Backup, backup_choice};
use crate::confirm::{EmergencyPlan, WindowRules};
use crate::connect::{PendingEnd, end_pending};
use crate::models::{self, PicksError};
use crate::press_end::close_intent;
use crate::service::terms_line;
use crate::status::PickStatus;

/// The most reminders one window lists, a bound on a misconfigured setting.
const MOST_REMINDERS: u32 = 64;

/// One reminder email of a pick waiting for Confirm (PICK-037).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reminder {
    /// When it goes; it is due from this second on, never before.
    pub at: Timestamp,
    /// Whether it is the "Last reminder".
    pub last: bool,
    /// The end a HOLD would give, for the Hold line; none once a HOLD was used or isn't allowed.
    pub hold_to: Option<Timestamp>,
}

impl Reminder {
    /// PICK-037: whether the reminder is due at `now` (11:00:00 is, 10:59:59 is not).
    #[must_use]
    pub fn due(&self, now: Timestamp) -> bool {
        now >= self.at
    }
}

/// PICK-019: whether a Confirm at `now` is inside a window ending at `due` (13:59:59 is, 14:00:00
/// is lapsed).
#[must_use]
pub fn window_open(now: Timestamp, due: Timestamp) -> bool {
    now < due
}

/// QH-001: `at`, or the next 8 a.m. when it falls outside 8 a.m. to 8 p.m. Arizona time.
fn quiet(at: Timestamp) -> Timestamp {
    match is_business_hours(at) {
        true => at,
        false => add_business_minutes(at, 0),
    }
}

/// PICK-037, PICK-043: the reminders of a non-emergency window that started at
/// `start` and now ends at `due` (after any HOLD or grace), every `reminder_minutes` business
/// minutes from `start`, strictly before `due`; the final one is last, unless the 64-reminder
/// bound cut the list short of `due`, when none is and a warning is logged. When `hold_offered`
/// ([`crate::confirm::hold_allowed`]), each carries the end a HOLD would give.
#[must_use]
pub fn reminders(
    start: Timestamp,
    due: Timestamp,
    hold_offered: bool,
    rules: WindowRules,
) -> Vec<Reminder> {
    let hold_to = hold_offered.then(|| add_business_minutes(due, rules.hold_minutes));
    let every = rules.reminder_minutes;
    let slot = |k: u32| quiet(add_business_minutes(start, k.saturating_mul(every)));
    let mut out: Vec<Reminder> = (1..=MOST_REMINDERS)
        .take_while(|_| every > 0)
        .map(&slot)
        .take_while(|at| *at < due)
        .map(|at| Reminder {
            at,
            last: false,
            hold_to,
        })
        .collect();
    let capped = u32::try_from(out.len()) == Ok(MOST_REMINDERS) && slot(MOST_REMINDERS + 1) < due;
    if capped {
        tracing::warn!(
            reminder_minutes = every,
            "confirm reminders hit the cap before the window's end; none is marked last"
        );
    } else if let Some(final_one) = out.last_mut() {
        final_one.last = true;
    }
    out
}

/// PICK-044: an emergency pick's one reminder (none when quiet hours push it past the end), with
/// no Hold line.
#[must_use]
pub fn emergency_reminders(plan: &EmergencyPlan) -> Vec<Reminder> {
    plan.reminder_at
        .map(|at| Reminder {
            at,
            last: true,
            hold_to: None,
        })
        .into_iter()
        .collect()
}

/// What extended a pick's Confirm window (PICK-019, PICK-043).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extension {
    /// A HOLD by the link or the HOLD reply.
    Hold,
    /// The all-bounced grace.
    Bounce,
}

/// PICK-019, PICK-043: stores `kind` for `pick` with its new end, once per pick and kind; false
/// when it was stored before, so a second HOLD or grace changes nothing.
///
/// # Errors
/// [`PicksError::Database`].
pub async fn extend_once(
    db: &mut PgConnection,
    (pick, kind): (Uuid, Extension),
    new_due: Timestamp,
    at: Timestamp,
) -> Result<bool, PicksError> {
    let kind = match kind {
        Extension::Hold => "hold",
        Extension::Bounce => "bounce",
    };
    let done = sqlx::query!(
        "INSERT INTO picks.window_extension (pick_id, kind, new_due, granted_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (pick_id, kind) DO NOTHING",
        pick,
        kind,
        new_due.to_sqlx() as _,
        at.to_sqlx() as _,
    )
    .execute(db)
    .await
    .map_err(|_| PicksError::Database)?;
    Ok(done.rows_affected() == 1)
}

/// PICK-037: claims `reminder` of `pick` for sending at `at`; false when it was claimed before,
/// so a rerun sends nothing twice.
///
/// # Errors
/// [`PicksError::Database`].
pub async fn claim_reminder(
    db: &mut PgConnection,
    pick: Uuid,
    reminder: Reminder,
    at: Timestamp,
) -> Result<bool, PicksError> {
    let done = sqlx::query!(
        "INSERT INTO picks.confirm_reminder (pick_id, remind_at, last, claimed_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (pick_id, remind_at) DO NOTHING",
        pick,
        reminder.at.to_sqlx() as _,
        reminder.last,
        at.to_sqlx() as _,
    )
    .execute(db)
    .await
    .map_err(|_| PicksError::Database)?;
    Ok(done.rows_affected() == 1)
}

/// "3 p.m." or "3:30 p.m.", Arizona time; its final period ends a sentence too.
fn clock(at: Timestamp) -> String {
    let t = arizona_time(at);
    let (h, m) = (t.hour(), t.minute());
    let half = if h < 12 { "a.m." } else { "p.m." };
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    match m {
        0 => format!("{h12} {half}"),
        _ => format!("{h12}:{m:02} {half}"),
    }
}

/// The business minutes from `from` to `to` (0 when `to` is not later), by halving.
fn business_minutes(from: Timestamp, to: Timestamp) -> u32 {
    let (mut low, mut high) = (0_u32, 5 * 12 * 60);
    while low < high {
        let mid = (low + high) / 2;
        if add_business_minutes(from, mid) < to {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low
}

/// "1 hour", "2 hours", "1 minute" or "30 minutes" (Spanish: "1 hora", "2 horas", "1 minuto",
/// "30 minutos").
fn time_left(minutes: u32, language: Language) -> String {
    let (hours, rest) = (minutes / 60, minutes % 60);
    match (rest, hours, language) {
        (0, 1, Language::En) => "1 hour".to_owned(),
        (0, 1, Language::Es) => "1 hora".to_owned(),
        (0, n, Language::En) if n > 0 => format!("{n} hours"),
        (0, n, Language::Es) if n > 0 => format!("{n} horas"),
        (1, 0, Language::En) => "1 minute".to_owned(),
        (1, 0, Language::Es) => "1 minuto".to_owned(),
        (_, _, Language::En) => format!("{minutes} minutes"),
        (_, _, Language::Es) => format!("{minutes} minutos"),
    }
}

/// "2 more hours" (Spanish "2 horas más"): the HOLD's length, `minutes` business minutes.
fn more_time(minutes: u32, language: Language) -> String {
    let length = time_left(minutes, language);
    match language {
        Language::En => match length.split_once(' ') {
            Some((n, unit)) => format!("{n} more {unit}"),
            None => length,
        },
        Language::Es => format!("{length} más"),
    }
}

/// PICK-037: the reminder's subject for job `job` ending at `due`, `left` business minutes
/// after it goes; then the Hold line while a HOLD is offered. The Hold line's length is the
/// business minutes from `due` to `r.hold_to`, which [`reminders`] sets to `due` plus
/// [`WindowRules::hold_minutes`], so the words follow the setting.
#[must_use]
pub fn reminder_lines(job: u32, due: Timestamp, r: Reminder, language: Language) -> Vec<String> {
    let (b, by) = (short_name(language), clock(due));
    let minutes = business_minutes(r.at, due);
    let left = time_left(minutes, language);
    let quedan = if minutes == 60 || minutes == 1 {
        "queda"
    } else {
        "quedan"
    };
    let subject = match (r.last, language) {
        (false, Language::En) => format!("{b}: Reminder: accept job {job} by {by}"),
        (false, Language::Es) => {
            format!("{b}: Recordatorio: acepte el trabajo {job} antes de las {by}")
        }
        (true, Language::En) => format!(
            "{b}: Last reminder: job {job} has {left} to accept. After {by} the homeowner can pick another quote."
        ),
        (true, Language::Es) => format!(
            "{b}: Último recordatorio: le {quedan} {left} para aceptar el trabajo {job}. Después de las {by}, el cliente puede elegir otra cotización."
        ),
    };
    let hold = r.hold_to.map(|to| {
        let (more, until) = (more_time(business_minutes(due, to), language), clock(to));
        match language {
            Language::En => format!("Need more time? Hold for {more}: confirm by {until}"),
            Language::Es => {
                format!("¿Necesita más tiempo? Pida {more}: confirme antes de las {until}")
            }
        }
    });
    std::iter::once(subject).chain(hold).collect()
}

/// The homeowner's text after a pick lapsed (PICK-046).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LapsePlan {
    /// When it goes: at once on an emergency job (QH-004), else under quiet hours.
    pub send_at: Timestamp,
    /// The quote numbers she can still pick; the lapsed business's own never (PICK-035).
    pub others: Vec<u32>,
}

/// PICK-046, PICK-035, QH-004: the lapse at `lapsed` of `business`'s pick, with `quotes`
/// the job's pickable quotes as (number, business).
#[must_use]
pub fn lapse_plan(
    (lapsed, emergency): (Timestamp, bool),
    business: Uuid,
    quotes: &[(u32, Uuid)],
) -> LapsePlan {
    LapsePlan {
        send_at: if emergency { lapsed } else { quiet(lapsed) },
        others: quotes
            .iter()
            .filter(|(_, b)| *b != business)
            .map(|(n, _)| *n)
            .collect(),
    }
}

/// PICK-019, PICK-046, PICK-047: the lapse of pick `pick` at `at`, inside the
/// caller's transaction: a pick still waiting expires, then it moves at once to the backup the
/// homeowner named if that quote is still pickable ([`Backup::Moved`]: its own pick notice and
/// window); [`Backup::NoBackup`] means the caller sends PICK-046's [`lapse_text`]. `paused` is
/// the job's homeowner pause (CON-029). Safe to run twice. OPS-034, FEE-021: a pick
/// whose job entered Payment pending since it was made is never `expired`: it ends through
/// `end_pending` as `payment_failed` (its business pressed Confirm, so it is no lapse). FEE-021:
/// an expired pick's open PaymentIntent, if one was left, ends with it.
///
/// # Errors
///
/// [`PicksError::Database`], [`PicksError::Job`], [`PicksError::MovedOn`] (roll back) or the
/// page pick's errors.
pub async fn lapse(
    tx: &mut PgConnection,
    pick: Uuid,
    paused: bool,
    (actor, at): (Actor, Timestamp),
) -> Result<Backup, PicksError> {
    if let Some(job) = pressed_job(tx, pick).await? {
        return end_pending(tx, (pick, job), PendingEnd::PaymentFailed, (actor, at)).await;
    }
    if models::expire_pick(tx, pick, at).await? {
        close_intent(tx, pick, at).await?;
    }
    backup_choice(tx, pick, paused, (actor, at)).await
}

/// OPS-034: the job of waiting pick `pick`, under the pick's row lock, when that job
/// entered Payment pending at or after the pick was made; `None` otherwise.
async fn pressed_job(tx: &mut PgConnection, pick: Uuid) -> Result<Option<Uuid>, PicksError> {
    let row = sqlx::query!(
        "SELECT job_id, picked_at FROM picks.pick WHERE id = $1 AND status = $2 FOR UPDATE",
        pick,
        PickStatus::AwaitingConfirm.code(),
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| PicksError::Database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let entered = entered_payment_pending_since(tx, row.job_id, row.picked_at.to_jiff()).await;
    Ok(entered.map_err(|_| PicksError::Job)?.then_some(row.job_id))
}

/// PICK-046, PICK-016: the lapse text naming `name`, with `lines` the TXT-031 lines of the
/// other quotes (none gives the "we'll text you" text) and `link` the quote page. A text listing
/// quotes ends with [`terms_line`] itself, one Terms line everywhere.
#[must_use]
pub fn lapse_text(name: &str, lines: &[String], link: &str, language: Language) -> String {
    let b = short_name(language);
    let list = lines.join("\n");
    match (lines.is_empty(), language) {
        (true, Language::En) => format!(
            "{b}: {name} couldn't take it this time. We'll text you when another quote comes in. If it can't wait, it's fine to call a company you know."
        ),
        (true, Language::Es) => format!(
            "{b}: {name} no pudo tomarlo esta vez. Le avisaremos por texto cuando llegue otra cotización. Si no puede esperar, puede llamar a una compañía que conozca."
        ),
        (false, Language::En) => format!(
            "{b}: {name} couldn't take it this time. You still have other quotes:\n{list}\nTo pick, reply the number and YES, for example 2 YES. Picking shares your first name and job address with that business once it accepts. Or see them at: {link}\n{}",
            terms_line(language)
        ),
        (false, Language::Es) => format!(
            "{b}: {name} no pudo tomarlo esta vez. Todavía tiene otras cotizaciones:\n{list}\nPara elegir, responda el número y SÍ, por ejemplo 2 SÍ. Al elegir, compartimos su nombre de pila y la dirección del trabajo con esa compañía cuando acepte. O véalas en: {link}\n{}",
            terms_line(language)
        ),
    }
}

/// BIZ-033: whether the owner gets the "confirmed by a member" email: only when
/// the person who confirmed is not the owner (both opaque person IDs from `businesses`). The
/// owner's own Confirm never tells the owner, whether or not the owner has a linked phone.
#[must_use]
pub fn owner_told(confirmed_by: Uuid, owner: Uuid) -> bool {
    confirmed_by != owner
}

/// Not connected yet: no email carries this line (see `docs/status.md`). The owner's email line
/// naming the job, the fee and the member who confirmed; a $0 fee says no fee was due instead of
/// "paid ... $0" (BIZ-033).
#[must_use]
pub fn member_confirmed_line(job: u32, fee_cents: i64, member: &str, language: Language) -> String {
    let (b, fee) = (
        short_name(language),
        dollars(fee_cents.unsigned_abs(), Cents::IfAny),
    );
    match (fee_cents > 0, language) {
        (true, Language::En) => format!(
            "{b}: {member} confirmed job {job} and paid the introduction fee by job size, {fee}. You can see the job in your portal."
        ),
        (true, Language::Es) => format!(
            "{b}: {member} confirmó el trabajo {job} y pagó la cuota de presentación según el tamaño del trabajo, {fee}. Puede ver el trabajo en su portal."
        ),
        (false, Language::En) => format!(
            "{b}: {member} confirmed job {job}. No introduction fee was due for this job. You can see the job in your portal."
        ),
        (false, Language::Es) => format!(
            "{b}: {member} confirmó el trabajo {job}. No se debía ninguna cuota de presentación por este trabajo. Puede ver el trabajo en su portal."
        ),
    }
}
