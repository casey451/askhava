//! PICK-037: a reminder list cut short by its 64-reminder bound marks no reminder "Last reminder",
//! while a list that `due` ends still marks its final one last. Fake times only.

use jiff::Timestamp;
use jiff::civil::date;
use laftly_picks::api::{WindowRules, reminders};

/// Arizona wall-clock time on November `day`, 2026 (UTC-7 all year).
fn az(day: i8, hour: i8, minute: i8) -> Timestamp {
    date(2026, 11, day)
        .at(hour, minute, 0, 0)
        .to_zoned(jiff::tz::TimeZone::fixed(jiff::tz::offset(-7)))
        .expect("time")
        .timestamp()
}

/// The default rules with `reminder_minutes` set to `every`.
fn rules(every: u32) -> WindowRules {
    WindowRules {
        hold_minutes: 120,
        away_max_minutes: 240,
        emergency_minutes: 60,
        emergency_reminder_minutes: 30,
        reminder_minutes: every,
        bounce_grace_minutes: 60,
    }
}

#[test]
fn capped_reminders_mark_none_last() {
    let start = az(9, 10, 0);
    let due = az(13, 10, 0);
    let list = reminders(start, due, false, rules(1));
    assert_eq!(list.len(), 64);
    assert!(list.iter().all(|r| r.at < due));
    assert!(list.iter().all(|r| !r.last));
}

#[test]
fn hourly_reminders_still_mark_the_final_one_last() {
    let list = reminders(az(9, 10, 0), az(9, 13, 0), false, rules(60));
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].at, az(9, 11, 0));
    assert!(!list[0].last);
    assert_eq!(list[1].at, az(9, 12, 0));
    assert!(list[1].last);
}

#[test]
fn sixty_four_reminders_ended_by_due_mark_the_final_one_last() {
    let list = reminders(az(9, 10, 0), az(9, 11, 5), false, rules(1));
    assert_eq!(list.len(), 64);
    assert_eq!(list[63].at, az(9, 11, 4));
    assert!(list[63].last);
    assert!(list[..63].iter().all(|r| !r.last));
}
