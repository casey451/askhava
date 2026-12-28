//! Voice formatting and safety call query checks.

use super::*;

/// CALL-014. Validate the input before building the list of spoken digits.
#[test]
fn spoken_rejects_invalid_digits_and_keeps_the_local_number() {
    assert!(spoken(&"9".repeat(100_000)).is_none());
    for bad in ["123", "+1234567890123456", "123x", "12é3"] {
        assert!(spoken(bad).is_none());
    }
    assert_eq!(spoken("0123").as_deref(), Some("0, 1, 2, 3"));
    assert_eq!(
        spoken("+19285550100").as_deref(),
        Some("9, 2, 8, 5, 5, 5, 0, 1, 0, 0")
    );
}

fn written() -> String {
    let call = SafetyCall {
        contact: Uuid::from_u128(1),
        message: Uuid::from_u128(2),
        arrived_at: Timestamp::from_second(1_700_000_000).expect("time"),
        alert: Uuid::from_u128(3),
    };
    call.query()
}

#[test]
fn sec_010_from_query_reads_back_only_its_own_query() {
    let query = written();
    let read = SafetyCall::from_query(&query).expect("own query");
    assert_eq!(read.query(), query);
}

#[test]
fn sec_010_from_query_refuses_an_unknown_and_a_repeated_key() {
    let query = written();
    let alert = format!("alert={}", Uuid::from_u128(3));
    for planted in [
        format!("{query}&extra=1"),
        format!("{query}&extra"),
        format!("{query}&{alert}"),
        query.replacen("message=", "made_up=", 1),
    ] {
        assert!(SafetyCall::from_query(&planted).is_none(), "{planted}");
    }
}
