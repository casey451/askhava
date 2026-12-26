//! Decides when a person gets the open-cards email, and which cards it lists.
//!
//! `picks` gathers the facts and asks [`digest_goes`], because `messaging`
//! can't read them. [`slot_due`] matches the hour the person chose, so a run a
//! little late still sends. A card is listed only with [`MIN_LEFT`] of its
//! window left. A paused or busy business gets nothing. The window itself is
//! never changed here, and the email is bulk, so it waits when the day's limit
//! is nearly used.
//!
//! Requirements: CARD-022, OPS-038, PICK-001.

use jiff::{SignedDuration, Timestamp};
use laftly_core::api::arizona_time;

/// CARD-022: the least quote-window time a card needs to be listed, 1 hour (a setting).
pub const MIN_LEFT: SignedDuration = SignedDuration::from_hours(1);
/// How long after a chosen time a run still counts as that time's run.
const SLOT_SPAN: u16 = 60;

/// The facts of one person's open-cards email at one run (CARD-022).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestFacts {
    /// The person's chosen times, minutes after midnight Arizona time; empty is "off".
    pub chosen: Vec<u16>,
    /// The business is paused (BIZ-034's pause or an account pause).
    pub paused: bool,
    /// The business is set to busy (BIZ-038).
    pub busy: bool,
    /// The end of each card the business has not quoted.
    pub card_ends: Vec<Timestamp>,
    /// How many picks wait for this person's Confirm (only for a person who gets picks).
    pub picks_waiting: usize,
}

/// CARD-022: the chosen time (minutes after midnight, Arizona time) whose hour holds `now`, or
/// `None`: at 17:00 and up to 17:59 the 5 p.m. time is due, at 16:59 none is.
#[must_use]
pub fn slot_due(chosen: &[u16], now: Timestamp) -> Option<u16> {
    let t = arizona_time(now);
    let minute = u16::try_from(i32::from(t.hour()) * 60 + i32::from(t.minute())).ok()?;
    chosen
        .iter()
        .copied()
        .find(|slot| minute >= *slot && minute < slot.saturating_add(SLOT_SPAN))
}

/// CARD-022: whether a card ending at `end` is listed at `now`: 60 minutes left is, 59 is not.
#[must_use]
pub fn listable(end: Timestamp, now: Timestamp, min_left: SignedDuration) -> bool {
    end.duration_since(now) >= min_left
}

/// CARD-022: whether `facts`' person gets the open-cards email at `now`: a
/// chosen time is due, the business is neither paused nor busy, and a card is listable or a pick
/// waits.
#[must_use]
pub fn digest_goes(facts: &DigestFacts, now: Timestamp, min_left: SignedDuration) -> bool {
    let has_cards = facts.card_ends.iter().any(|e| listable(*e, now, min_left));
    slot_due(&facts.chosen, now).is_some()
        && !facts.paused
        && !facts.busy
        && (has_cards || facts.picks_waiting > 0)
}
