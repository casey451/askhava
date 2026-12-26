//! Percent-encoded emails and phone numbers in logged URLs are masked before Sentry.
//!
//! Requirements: PRIV-017. Decisions: L-2636.

use laftly_core::api::scrub_text;

#[test]
fn l2636_percent_encoded_email_and_phone_are_masked() {
    let out = scrub_text("url ?email=jane%40example.com&to=%2B1%20928%20555%200199");
    assert!(!out.contains("jane"), "{out}");
    assert!(!out.contains("555"), "{out}");
    assert!(!out.contains("0199"), "{out}");
    assert!(out.contains("[redacted]"), "{out}");

    let twice = scrub_text("error for url (https://x.test/?e=jane%2540example.com)");
    assert!(!twice.contains("jane"), "{twice}");

    let plain = scrub_text("jane@example.com +1 928-555-0199");
    assert!(!plain.contains("jane"), "{plain}");
    assert!(!plain.contains("555"), "{plain}");
}

#[test]
fn l2636_text_with_no_contact_keeps_its_escapes() {
    assert_eq!(scrub_text("50% off, job 42"), "50% off, job 42");
    assert_eq!(
        scrub_text("GET /files/a%2Fb%20c%FF failed after 3 tries"),
        "GET /files/a%2Fb%20c%FF failed after 3 tries"
    );
}

#[test]
fn encoded_contacts_are_masked_independently() {
    for contact in [
        "jane%40example.test",
        "jane%2540example.test",
        "jane%252540example.test",
        "jane%25252540example.test",
        "%2b1%20928%20555%200199",
        "928%2D555%2d0199",
    ] {
        let line = format!("GET /files/a%2Fb%20c%FF {contact} retry%0Asoon");
        assert_eq!(
            scrub_text(&line),
            "GET /files/a%2Fb%20c%FF [redacted] retry%0Asoon"
        );
    }
}

#[test]
fn mixed_log_entries_keep_unrelated_escapes_literal() {
    let line = "job%2042 jane@example.test path%2Fpart%0D%0Aend";
    assert_eq!(scrub_text(line), "job%2042 [redacted] path%2Fpart%0D%0Aend");
    assert_eq!(
        scrub_text("bad % %4 %GG %FF 50% off"),
        "bad % %4 %GG %FF 50% off"
    );
}

#[test]
fn encoded_and_literal_spaces_can_share_a_number() {
    let out = scrub_text("call 928%20555 0199 now");
    assert!(out.contains("[redacted]"));
    for part in ["928", "555", "0199"] {
        assert!(!out.contains(part));
    }
}

#[test]
fn sentry_keeps_the_log_format_when_it_masks_a_contact() {
    use laftly_core::api::scrub_event;
    use sentry::protocol::{Breadcrumb, Event};

    let mut event = Event {
        message: Some("request jane%40example.test trace%0Aend".into()),
        ..Event::default()
    };
    event.breadcrumbs.values.push(Breadcrumb {
        message: Some("call 928%20555%200199 returned".to_owned()),
        ..Breadcrumb::default()
    });
    let clean = scrub_event(event);
    assert_eq!(
        clean.message.as_deref(),
        Some("request [redacted] trace%0Aend")
    );
    assert_eq!(
        clean.breadcrumbs.values[0].message.as_deref(),
        Some("call [redacted] returned")
    );
}
