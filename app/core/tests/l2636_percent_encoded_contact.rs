//! Percent-encoded emails and phone numbers in logged URLs are masked before Sentry.
//!
//! Requirements: PRIV-017. Decisions: L-2636.

use laftly_core::api::scrub_text;

#[test]
fn l2636_percent_encoded_email_and_phone_are_masked() {
    let out = scrub_text("url ?email=jane%40example.com&to=%2B1%20555%20123%204567");
    assert!(!out.contains("jane"), "{out}");
    assert!(!out.contains("555"), "{out}");
    assert!(!out.contains("4567"), "{out}");
    assert!(out.contains("[redacted]"), "{out}");

    let twice = scrub_text("error for url (https://x.test/?e=jane%2540example.com)");
    assert!(!twice.contains("jane"), "{twice}");

    let plain = scrub_text("jane@example.com +1 555 123 4567");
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
