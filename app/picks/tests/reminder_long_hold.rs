//! The reminder's Hold line counts every business minute, however long the HOLD setting is.
//!
//! Requirements: PICK-037, PICK-043. Decisions: D-380, D-1974.

use jiff::Timestamp;
use laftly_core::api::add_business_minutes;
use laftly_messaging::api::Language;
use laftly_picks::api::{Reminder, reminder_lines};

/// The Hold line of a reminder at 8:00 a.m. Arizona time whose window ends an hour later and
/// whose HOLD adds `hold` business minutes.
fn hold_line(hold: u32) -> String {
    let at: Timestamp = "2026-03-02T15:00:00Z".parse().expect("a fixed test time");
    let due = add_business_minutes(at, 60);
    let r = Reminder {
        at,
        last: false,
        hold_to: Some(add_business_minutes(due, hold)),
    };
    let lines = reminder_lines(7, due, r, Language::En);
    lines.get(1).cloned().expect("a Hold line")
}

#[test]
fn hold_line_counts_past_sixty_business_hours() {
    assert!(
        hold_line(60).contains("Hold for 1 more hour:"),
        "{}",
        hold_line(60)
    );
    let long = hold_line(3601);
    assert!(long.contains("Hold for 3601 more minutes:"), "{long}");
}
