//! Who gets an EMERGENCY pick email and when (PICK-037, PICK-044, BIZ-007, BIZ-037, CARD-021;
//! T150, D-344, D-346).
//!
//! An emergency pick goes by email only, marked EMERGENCY ([`emergency_pick_subject`], the
//! `pick_notice_emergency` words). By day it goes to every person who gets picks; at night only to
//! the owner and "Confirm and billing" members with "Emergency emails at any hour" on at a
//! business ticked after-hours and not suspended (`businesses::api::night_people`); with nobody
//! such, the business is not an after-hours one and its notice waits for 8 a.m.
//! ([`emergency_pick_plan`] over `confirm::emergency_plan`: the 60-minute window and its one
//! reminder 30 minutes after the send). No call is placed (BIZ-039).

use askhava_businesses::api::night_people;
use askhava_core::api::{brand, is_business_hours};
use jiff::{SignedDuration, Timestamp};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::confirm::{EmergencyPlan, WindowRules, emergency_plan};
use crate::models::PicksError;

/// PICK-037, D-346: "Ask Hava: EMERGENCY: a homeowner picked your quote for job <n>. Accept by
/// <time>.", with `time` as the sender writes it (Arizona time).
#[must_use]
pub fn emergency_pick_subject(job: i64, time: &str) -> String {
    let b = brand().short_name();
    format!("{b}: EMERGENCY: a homeowner picked your quote for job {job}. Accept by {time}.")
}

/// PICK-044, QH-004, D-7599: how many minutes after an emergency pick made by day its notice still
/// goes at once, even past 8 p.m.: the worker's own delay does not make it a night pick. Counted
/// from the pick, so the end the homeowner was told moves by no more than this.
pub(crate) const EMERGENCY_NOTICE_GRACE_MINUTES: i64 = 10;

/// PICK-044, D-7599: until when the notice of an emergency picked at `picked` goes at once whatever
/// the hour; `None` for a pick made between 8 p.m. and 8 a.m.
pub(crate) fn at_once_until(picked: Timestamp) -> Option<Timestamp> {
    is_business_hours(picked)
        .then(|| picked + SignedDuration::from_mins(EMERGENCY_NOTICE_GRACE_MINUTES))
}

/// The people an emergency pick goes to and its timing (PICK-044, BIZ-037).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmergencyPick {
    /// The opaque mailbox IDs it goes to at the plan's send time.
    pub to: Vec<Uuid>,
    /// The send, Confirm end and reminder times.
    pub plan: EmergencyPlan,
}

/// QH-004, BIZ-037: the opaque mailbox IDs of the people of `business` who get its emergency picks
/// at night: switched on, able to confirm, at a business ticked after-hours and not suspended.
///
/// # Errors
/// [`PicksError::Database`].
pub(crate) async fn night_mailboxes(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<Vec<Uuid>, PicksError> {
    let people = night_people(conn, business)
        .await
        .map_err(|_| PicksError::Database)?;
    Ok(people
        .into_iter()
        .filter(|p| p.picks)
        .map(|p| p.mailbox)
        .collect())
}

/// PICK-044, BIZ-037, CARD-021: the emergency pick of `business` made at `picked`: by day, or for
/// a business with nobody switched on, every `day_people` (picks recipients) under the plan; at
/// night with someone switched on, only those people, at once.
///
/// # Errors
/// [`PicksError::Database`].
pub async fn emergency_pick_plan(
    conn: &mut PgConnection,
    business: Uuid,
    (day_people, picked): (&[Uuid], Timestamp),
    rules: WindowRules,
) -> Result<EmergencyPick, PicksError> {
    let night = night_mailboxes(conn, business).await?;
    let after_hours = !night.is_empty();
    let to = if after_hours && !is_business_hours(picked) {
        night
    } else {
        day_people.to_vec()
    };
    Ok(EmergencyPick {
        to,
        plan: emergency_plan(picked, after_hours, rules),
    })
}

#[cfg(test)]
mod tests {
    //! D-7599: which emergency picks' notices may still go just after 8 p.m. Arizona time.

    use super::at_once_until;

    /// A day pick has 10 minutes from the pick; 8 p.m. itself and the last second before 8 a.m.
    /// are night.
    #[test]
    fn only_a_day_pick_has_a_grace() {
        let until = |s: &str| at_once_until(s.parse().expect("instant")).map(|t| t.to_string());
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(until("2026-11-03T02:59:59Z"), some("2026-11-03T03:09:59Z"));
        assert_eq!(until("2026-11-03T15:00:00Z"), some("2026-11-03T15:10:00Z"));
        for night in ["2026-11-03T03:00:00Z", "2026-11-03T14:59:59Z"] {
            assert_eq!(until(night), None, "{night}");
        }
    }
}
