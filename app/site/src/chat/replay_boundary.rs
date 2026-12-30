//! Verifies the replay length limit before truncation.

use super::{MAX_SAID, SAID_LINE_MAX_CHARS, replay_said};
use secrecy::ExposeSecret;

#[test]
fn raw_replay_cap_before_truncation() {
    for raw in ["", "us hello", "malformed", "you "] {
        assert!(replay_said(raw).expose_secret().trim().is_empty());
    }
    let exactly = vec!["you my sink leaks"; MAX_SAID].join("\n");
    assert_eq!(
        replay_said(&exactly).expose_secret().lines().count(),
        MAX_SAID
    );
    for first in ["you I smell gas", "you I am 12 years old", "malformed"] {
        let within = format!(
            "{first}\n{}",
            vec!["you my sink leaks"; MAX_SAID - 1].join("\n")
        );
        if let Some(words) = first.strip_prefix("you ") {
            assert!(replay_said(&within).expose_secret().starts_with(words));
        } else {
            let kept = replay_said(&within).expose_secret().lines().count();
            assert_eq!(kept, MAX_SAID - 1, "only the malformed line is skipped");
        }
        let capped = format!("{first}\n{exactly}");
        assert!(replay_said(&capped).expose_secret().is_empty());
    }
    // Count characters, including the speaker prefix. A single oversized
    // line must suppress even the valid lines on either side.
    let prefix = "you ";
    let body = "é".repeat(SAID_LINE_MAX_CHARS - prefix.chars().count());
    let exact = format!("you first\n{prefix}{body}\nyou last");
    assert_eq!(
        replay_said(&exact).expose_secret(),
        format!("first\n{body}\nlast")
    );
    let over = format!("you first\n{prefix}{body}é\nyou last");
    assert!(replay_said(&over).expose_secret().is_empty());
    assert_eq!(
        replay_said("us hello\nyou sink\ninvalid\nyou leaks").expose_secret(),
        "sink\nleaks"
    );
}
