//! Shows a released homeowner's details again to the business that paid for them.
//!
//! [`released_view`] takes a [`BusinessSessionProof`] and checks, before any vault read, that the
//! pick was released, is still paid or free, and belongs to that business, and that the person is
//! its owner or a "Confirm and billing" member right now. [`may_view`] is the pure rule. Every
//! refusal is the same [`ViewAnswer::NotFound`], so it gives nothing away.
//! It opens the contact the release was bound to, never one looked up again, with the email only if
//! the homeowner chose email. Never the phone. Viewing writes nothing and may repeat. After a
//! deletion the answer is [`ViewAnswer::Removed`].
//!
//! Requirements: BIZ-037, BIZ-043, PICK-018, PICK-022, PICK-023, PICK-024, PRIV-002, PRIV-003,
//! PRIV-005, PRIV-007, SEC-046.

use std::time::Duration;

use laftly_businesses::api::{TeamMember, lock_member_seat, members};
use laftly_core::api::database_failure;
use laftly_privacy::api::{BusinessSessionProof, Field, Vault, VaultError, read_released};
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection, PgPool};

use crate::models::{self, PicksError, ReleaseBinding};
use crate::release::{EMAIL_CHOSEN_FIELDS, RELEASE_FIELDS, ReleaseView};
use crate::status::release_shown_codes;

/// The signed-in person's seat in the pick's business, read at each view (BIZ-023, BIZ-037).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    /// Not a current member of the pick's business (removed, or never on its team).
    Absent,
    /// The business's owner, who holds every role.
    Owner,
    /// A current member; `confirm_and_billing` is whether they hold that role.
    Member {
        /// The "Confirm and billing" role (BIZ-043).
        confirm_and_billing: bool,
    },
}

/// What [`may_view`] decides on; nothing here is read from the vault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewFacts {
    /// The proof's business is the pick's business (SEC-019).
    pub same_business: bool,
    /// The pick has its `picks.release` row (PICK-022).
    pub released: bool,
    /// The pick's status is paid or free now ([`crate::status::shows_release`], PRIV-005).
    pub shown_status: bool,
    /// The person's seat in the pick's business now.
    pub seat: Seat,
}

/// The released-view rule (PICK-022, PICK-024, PRIV-005, BIZ-037, BIZ-043): released,
/// paid or free, the same business, and the owner or a "Confirm and billing" member; anything
/// else is the one not-found answer.
#[must_use]
pub const fn may_view(facts: ViewFacts) -> bool {
    let seated = match facts.seat {
        Seat::Owner => true,
        Seat::Member {
            confirm_and_billing,
        } => confirm_and_billing,
        Seat::Absent => false,
    };
    facts.same_business && facts.released && facts.shown_status && seated
}

/// What [`released_view`] answers.
///
/// A member who was removed or lost the role after the release is
/// refused, because the role is read again at every view. The vault is
/// asked only after that rule says yes, and each read leaves the
/// vault's own audit row. A view makes no notice, no charge and no
/// masked line.
#[derive(Debug)]
pub enum ViewAnswer {
    /// The details, read now from the vault and stored nowhere (PRIV-002).
    Shown(ReleaseView),
    /// The purge or "Delete my data" cleared them; nothing was opened (PRIV-007, PRIV-011).
    Removed,
    /// Every refusal: no such released pick for this person; nothing was read.
    NotFound,
}

/// How long [`released_view`] waits for its second, authorizing connection and, inside it, for
/// any row lock (`SET LOCAL lock_timeout`) before failing closed.
const AUTHORIZE_WAIT: Duration = Duration::from_secs(2);

/// Shows released pick `pick` again to the business person `proof` names (PICK-022 to PICK-024,
/// PRIV-003, PRIV-005, BIZ-037, BIZ-043, SEC-046); see the module docs. The vault is read
/// on a bare pooled connection, outside any transaction, and nothing is written but the
/// vault's own audited read rows. After the pre-check on that bare
/// connection, a second connection (waited for at most [`AUTHORIZE_WAIT`], holding no lock while
/// it waits) locks the pick row, then the member row, `FOR SHARE` and re-runs the rule on what it
/// locked ([`authorize`]); the vault is read while those locks hold and they are released at the
/// commit, so a demotion, removal or refused status that committed first gives `NotFound` with no
/// vault read, and one that waits commits after the view.
///
/// # Errors
///
/// [`PicksError::Database`] for a failed statement, a failed team read, a failed vault read
/// (which `privacy` has already audited or alerted), a second connection not had within
/// [`AUTHORIZE_WAIT`], a lock wait past it, or a failed commit (the read's audit row stands; no
/// details are returned).
pub async fn released_view(
    pool: &PgPool,
    vault: &Vault,
    proof: &BusinessSessionProof,
    pick: Uuid,
) -> Result<ViewAnswer, PicksError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(database_failure(PicksError::Database))?;
    let who = (proof.person(), proof.business());
    if viewable(&mut conn, who, pick).await?.is_none() {
        return Ok(ViewAnswer::NotFound);
    }
    let mut second = tokio::time::timeout(AUTHORIZE_WAIT, pool.acquire())
        .await
        .map_err(|_| PicksError::Database)?
        .map_err(database_failure(PicksError::Database))?;
    let mut tx = second
        .begin()
        .await
        .map_err(database_failure(PicksError::Database))?;
    let Some(bound) = authorize(&mut tx, who, pick).await? else {
        return Ok(ViewAnswer::NotFound);
    };
    let answer = open(&mut conn, vault, proof, (pick, &bound)).await?;
    tx.commit()
        .await
        .map_err(database_failure(PicksError::Database))?;
    Ok(answer)
}

/// PICK-024, BIZ-043, PRIV-005: in transaction `tx`, bounds every lock wait by
/// [`AUTHORIZE_WAIT`], share-locks pick `pick`'s row, then (through
/// `businesses::api::lock_member_seat`) the person's member row, and answers [`viewable`]'s
/// binding decided on the locked seat (an unknown pick has no binding). Lock order pick, payment
/// (`pick_intent`), job, member: this takes the two it needs (pick, member) in that order.
async fn authorize(
    tx: &mut PgConnection,
    who: (Uuid, Uuid),
    pick: Uuid,
) -> Result<Option<ReleaseBinding>, PicksError> {
    sqlx::query!("SET LOCAL lock_timeout = '2s'")
        .execute(&mut *tx)
        .await
        .map_err(database_failure(PicksError::Database))?;
    sqlx::query_scalar!("SELECT id FROM picks.pick WHERE id = $1 FOR SHARE", pick)
        .fetch_optional(&mut *tx)
        .await
        .map_err(database_failure(PicksError::Database))?;
    decide(tx, who, pick, true).await
}

/// The release binding of `pick` when [`may_view`] lets `person` of `business` see it, else
/// `None`; reads `picks` and `businesses::api` only,
/// never the vault (PICK-024, BIZ-037, BIZ-043).
pub(crate) async fn viewable(
    conn: &mut PgConnection,
    who: (Uuid, Uuid),
    pick: Uuid,
) -> Result<Option<ReleaseBinding>, PicksError> {
    decide(conn, who, pick, false).await
}

/// [`viewable`]'s rule, the seat read through `businesses::api::members`, or share-locked through
/// `businesses::api::lock_member_seat` when `locked`.
async fn decide(
    conn: &mut PgConnection,
    (person, business): (Uuid, Uuid),
    pick: Uuid,
    locked: bool,
) -> Result<Option<ReleaseBinding>, PicksError> {
    let codes = release_shown_codes();
    let Some(bound) = models::release_binding(conn, pick, &codes).await? else {
        return Ok(None);
    };
    let same_business = bound.business == business;
    let seat = match (same_business, locked) {
        (false, _) => Seat::Absent,
        (true, false) => seat_of(conn, bound.business, person).await?,
        (true, true) => locked_seat(conn, bound.business, person).await?,
    };
    let facts = ViewFacts {
        same_business,
        released: true,
        shown_status: bound.shown_status,
        seat,
    };
    Ok(may_view(facts).then_some(bound))
}

/// `person`'s seat in `business` now, through `businesses::api` (BIZ-023, BIZ-037).
async fn seat_of(
    conn: &mut PgConnection,
    business: Uuid,
    person: Uuid,
) -> Result<Seat, PicksError> {
    let team = members(conn, business)
        .await
        .map_err(|_| PicksError::Database)?;
    Ok(team
        .iter()
        .find(|m| m.id == person)
        .map_or(Seat::Absent, seat))
}

/// `person`'s seat in `business`, its member row share-locked until the transaction ends
/// (`businesses::api::lock_member_seat`).
async fn locked_seat(
    tx: &mut PgConnection,
    business: Uuid,
    person: Uuid,
) -> Result<Seat, PicksError> {
    let member = lock_member_seat(tx, business, person)
        .await
        .map_err(|_| PicksError::Database)?;
    Ok(member.as_ref().map_or(Seat::Absent, seat))
}

/// A current member's [`Seat`] (BIZ-023, BIZ-043).
fn seat(m: &TeamMember) -> Seat {
    if m.owner {
        Seat::Owner
    } else {
        Seat::Member {
            confirm_and_billing: m.roles.confirm_and_billing(),
        }
    }
}

/// Opens the bound contact's name and address, and the email only when she chose email contact
/// (PICK-018, PICK-023); a cleared contact is [`ViewAnswer::Removed`].
async fn open(
    conn: &mut PgConnection,
    vault: &Vault,
    proof: &BusinessSessionProof,
    (pick, bound): (Uuid, &ReleaseBinding),
) -> Result<ViewAnswer, PicksError> {
    let fields: &[Field] = if bound.email_chosen {
        &EMAIL_CHOSEN_FIELDS
    } else {
        &RELEASE_FIELDS
    };
    match read_released(conn, vault, proof, (pick, bound.contact), fields).await {
        Ok(Some(details)) => Ok(ViewAnswer::Shown(ReleaseView::from_details(details))),
        Ok(None) | Err(VaultError::NotFound) => Ok(ViewAnswer::Removed),
        Err(_) => Err(PicksError::Database),
    }
}

/// BIZ-035. One business attempt and, when due, the missed-call notice state.
pub type ReleasedCall = (
    laftly_payments::api::CallRecord,
    Option<laftly_messaging::api::NoticeDelivery>,
);

/// BIZ-035, TXT-030. Read a released pick's business attempts in start order,
/// including its one missed-call notice. Only the billing seat may read them.
/// The line's number and the contact stay here.
///
/// # Errors
/// [`PicksError::Database`] when the release, line or notice cannot be read.
pub async fn released_calls(
    db: &mut PgConnection,
    proof: &BusinessSessionProof,
    pick: Uuid,
) -> Result<Vec<ReleasedCall>, PicksError> {
    use crate::unreachable_refund::{MISSED_CALL_TEMPLATE, call_record, missed_call_at};
    use laftly_calls::api::{call_log, job_line};
    let who = (proof.person(), proof.business());
    let Some(bound) = viewable(db, who, pick).await? else {
        return Ok(Vec::new());
    };
    let row = sqlx::query!(
        "SELECT job_id, released_at FROM picks.release WHERE pick_id = $1",
        pick
    )
    .fetch_one(&mut *db)
    .await
    .map_err(database_failure(PicksError::Database))?;
    let parties = (row.job_id, bound.business, bound.contact);
    let Some((line, _)) = job_line(db, parties)
        .await
        .map_err(|_| PicksError::Database)?
    else {
        return Ok(Vec::new());
    };
    let log = call_log(db, line).await.map_err(|_| PicksError::Database)?;
    let released = row.released_at.to_jiff();
    let mut calls = log
        .iter()
        .map(call_record)
        .filter(|c| c.caller == laftly_payments::api::Caller::Business && c.at >= released)
        .collect::<Vec<_>>();
    calls.sort_by_key(|c| c.at);
    let mut notice = if missed_call_at(released, &calls).is_some() {
        Some(
            laftly_messaging::api::notice_delivery(db, bound.contact, pick, MISSED_CALL_TEMPLATE)
                .await
                .map_err(|_| PicksError::Database)?,
        )
    } else {
        None
    };
    Ok(calls.into_iter().map(|c| (c, notice.take())).collect())
}
