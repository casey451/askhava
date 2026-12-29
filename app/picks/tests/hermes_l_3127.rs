//! PICK-037, D-1974: the reminder's Hold line states the HOLD's true length in business minutes,
//! also past five business days, never a capped value.

use jiff::Timestamp;
use laftly_core::api::add_business_minutes;
use laftly_messaging::api::Language;
use laftly_picks::api::{Reminder, reminder_lines};

fn hold_line(minutes: u32) -> String {
    let due: Timestamp = "2026-03-09T15:00:00Z"
        .parse()
        .expect("a fixed test timestamp parses");
    let r = Reminder {
        at: due,
        last: false,
        hold_to: Some(add_business_minutes(due, minutes)),
    };
    let lines = reminder_lines(7, due, r, Language::En);
    assert_eq!(lines.len(), 2, "{lines:?}");
    lines[1].clone()
}

#[test]
fn l3127_hold_line_beyond_five_business_days_is_exact() {
    let short = hold_line(120);
    assert!(
        short.starts_with("Need more time? Hold for 2 more hours: confirm by "),
        "{short}"
    );
    let edge = hold_line(3600);
    assert!(
        edge.starts_with("Need more time? Hold for 60 more hours: confirm by "),
        "{edge}"
    );
    let long = hold_line(4000);
    assert!(
        long.starts_with("Need more time? Hold for 4000 more minutes: confirm by "),
        "{long}"
    );
    assert!(!long.contains("60 more hours"), "{long}");
}
