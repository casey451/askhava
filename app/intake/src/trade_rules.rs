//! The keyword rules that carry every enabled trade, data only.
//!
//! `matching` reads these after its own first rules. Read the numbered rules on [`TRADE_RULES`]
//! before you add a phrase: a wrong trade sends a job to the wrong businesses, and no trade is
//! better than that.
//! Requirements: AI-011, CARD-001, INT-012, INT-014.

use crate::matching::Rule;

mod maintenance;
mod repairs;
mod services;

/// The added keyword rules, in the order that settles ties between equal phrases.
///
/// Content rules for any change here:
/// 1. Phrases are folded (lower case, no accents or apostrophes, punctuation as spaces) and match
///    whole words; the longest phrase wins.
/// 2. A job type is the catalog's exact name for that trade.
/// 3. `boundary` is true for every trade with a license; pool repair's trade-only phrases are false
///    unless they name a heater.
/// 4. A bare noun that other trades work on or around (roof, door, window, lights, yard, pool,
///    pump, filter and the like) never names a trade: use a phrase or a near rule.
/// 5. A property description (vacation rental, snowbird, rental) never names a trade.
/// 6. A near rule takes a shared license-boundary word only for a job type behind a license; the
///    one exception is "clog" near "vent" or "lint", which is dryer vent cleaning.
/// 7. Spanish takes the plain noun or verb phrase, never a word with another common meaning.
/// 8. 911 hazard words are not touched: `emergency` runs first.
/// 9. A phrase that changes how an existing finished test reads is removed, unless the old reading
///    was the defect.
/// 10. When in doubt, leave the phrase out: no trade is better than a wrong one.
pub(crate) const TRADE_RULES: &[&[Rule]] = &[repairs::RULES, maintenance::RULES, services::RULES];
