//! Checks that the public help form never promises a reply.
//!
//! The form keeps no sender address, so no answer may say that a reply will come. The line about
//! 911 stays, and the answer about "Delete my data" is the one exception.
//! Requirements: OPS-036, WORD-029, PRIV-031.

use laftly_core::api::brand;

use crate::help::{HelpFormScreen, help_form_page};

/// Words that promise a reply or a reply time.
const PROMISES: [&str; 4] = [
    "Replies",
    "reply within",
    "within 2 days",
    "within 24 hours",
];

/// PRIV-031's line about a copy or delete ask made from the signed-in account, which does reach
/// the homeowner, keeps its 30-day answer (D-4772); every other line is checked.
const DATA_ASK: &str = "Once you're in, ask from your account. We reply within 30 days.";

/// OPS-036, WORD-029, D-4748: every screen that confirms the message promises no reply and
/// keeps the 911 sentence, with the brand from the brand file.
#[test]
fn help_form_screens_promise_no_reply() {
    let got = format!(
        "The {} owner has your message. In an emergency, call 911.",
        brand().display_name()
    );
    for screen in [
        HelpFormScreen::Sent,
        HelpFormScreen::OptedOut,
        HelpFormScreen::NeedsNumber,
    ] {
        let page = help_form_page(screen).expect("page");
        for line in page.lines().filter(|l| !l.contains(DATA_ASK)) {
            for promise in PROMISES {
                assert!(!line.contains(promise), "{screen:?}: {line}");
            }
        }
        assert!(page.contains(&got), "{screen:?}: {page}");
    }
}

/// D-4748: the form's optional email label promises no reply either.
#[test]
fn help_form_email_label_promises_no_reply() {
    let form = include_str!("../../../site/templates/help.html");
    assert!(form.contains("<label for=\"help-email\">Your email (optional)</label>"));
    assert!(!form.contains("for our reply"));
}
