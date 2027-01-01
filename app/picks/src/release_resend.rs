//! Sends the business its release notice again when the owner asks.
//!
//! [`resend_release`] never makes a release. It takes the job's newest `picks.release` row, locks
//! its pick, and sends again only while the pick is still paid or free ([`release_shown_codes`]);
//! otherwise it answers [`Resent::NotReleased`] and writes nothing.
//! One press queues one notice and one audit row ([`resend_key`]), so a repeated submit adds
//! nothing. The payload holds IDs and the job number, never a homeowner detail.
//! Requirements: PICK-022, PICK-023, PICK-024, PRIV-005, SEC-006, TD-PICK-41, TD-PICK-74.

use jiff::Timestamp;
use laftly_businesses::api::{NoticePurpose, notice_addresses};
use laftly_core::api::database_failure as dberr;
use laftly_core::api::{NewTask, enqueue};
use laftly_jobs::api::job_number;
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models::PicksError;
use crate::money_notices::BUSINESS_NOTICE_KIND;
use crate::release::release_notice;
use crate::status::release_shown_codes;

/// The audit action of one queued re-send, subject the released pick (SEC-006).
pub const RELEASE_RESEND_ACTION: &str = "picks.release_resend";

/// One press of the owner's re-send button: the form's one-time press ID and the owner pressing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResendPress {
    /// The press ID the page minted on its `GET`.
    pub press: Uuid,
    /// The owner record ID, the audit row's actor.
    pub owner: Uuid,
}

/// What one press came to (PICK-022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resent {
    /// One release notice queued for this press.
    Queued,
    /// This press was already queued; nothing more.
    Repeat,
    /// The job has no release, or its newest release's pick no longer shows it; nothing
    /// queued.
    NotReleased,
    /// The business has no pick-and-release address; nothing queued.
    NoRecipient,
}

/// The dedupe key of `press`'s re-send of `pick`'s release: one notice per press.
#[must_use]
pub fn resend_key(pick: Uuid, press: Uuid) -> String {
    format!("{BUSINESS_NOTICE_KIND}.release_resend.{pick}.{press}")
}

/// PICK-022, PICK-023, PICK-024, SEC-006, PRIV-005: re-sends job `job`'s newest
/// standing release notice for `press`, at `now`, only while its pick is still paid or free; see
/// the module docs. Creates no release.
///
/// # Errors
///
/// [`PicksError::Database`], [`PicksError::Job`] (the job number) or [`PicksError::Audit`].
pub async fn resend_release(
    conn: &mut PgConnection,
    job: Uuid,
    press: ResendPress,
    now: Timestamp,
) -> Result<Resent, PicksError> {
    let mut tx = conn.begin().await.map_err(dberr(PicksError::Database))?;
    let newest = sqlx::query!(
        "SELECT r.pick_id, r.business_id, (p.status = ANY($2)) AS \"shown!\" \
         FROM picks.release r JOIN picks.pick p ON p.id = r.pick_id WHERE r.job_id = $1 \
         ORDER BY r.released_at DESC, r.pick_id DESC LIMIT 1 FOR UPDATE OF p",
        job,
        &release_shown_codes()
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(dberr(PicksError::Database))?;
    let Some(row) = newest.filter(|row| row.shown) else {
        return Ok(Resent::NotReleased);
    };
    let (pick, business) = (row.pick_id, row.business_id);
    let to = notice_addresses(&mut tx, business, NoticePurpose::PicksAndRelease)
        .await
        .map_err(|_| PicksError::Database)?;
    if to.is_empty() {
        return Ok(Resent::NoRecipient);
    }
    let number = job_number(&mut tx, job)
        .await
        .map_err(|_| PicksError::Job)?;
    let payload = release_notice(business, pick, &to, number);
    let mut notice = NewTask::new(BUSINESS_NOTICE_KIND, payload, now);
    notice.dedupe_key = Some(resend_key(pick, press.press));
    let queued = enqueue(&mut tx, &notice)
        .await
        .map_err(|_| PicksError::Database)?;
    if queued.is_none() {
        return Ok(Resent::Repeat);
    }
    let entry = AuditEntry {
        actor: Actor::Owner(press.owner),
        action: RELEASE_RESEND_ACTION,
        subject_kind: "picks.pick",
        subject_id: pick,
        change: Change::Action,
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| PicksError::Audit)?;
    tx.commit().await.map_err(dberr(PicksError::Database))?;
    Ok(Resent::Queued)
}
