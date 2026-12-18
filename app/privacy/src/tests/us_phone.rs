//! L-0107 (SEC-008, PRIV-016; D-7402): [`UsPhone`] reads every way a US number is typed to the
//! one `+1` and ten digits the blind index hashes and Verify is given, refuses what
//! [`normalize_phone`] refuses, and its `Debug` prints no digit. Fake numbers only.

use crate::models::{UsPhone, VaultError, normalize_phone};

/// Typed forms of one fake number, each read as `+19285550142`.
const TYPED: [&str; 8] = [
    "9285550142",
    "(928) 555-0142",
    "928.555.0142",
    "928-555-0142",
    "1 928 555 0142",
    "+1 (928) 555-0142",
    "+19285550142",
    "+9285550142",
];

#[test]
fn every_typed_form_reads_as_one_e164_number() {
    for typed in TYPED {
        let phone = UsPhone::parse(typed).expect(typed);
        assert_eq!(phone.e164(), "+19285550142", "{typed}");
        assert_eq!(
            normalize_phone(typed).as_deref(),
            Ok(phone.e164()),
            "{typed}"
        );
    }
}

#[test]
fn what_normalize_refuses_is_refused() {
    for typed in [
        "",
        "555-0142",
        "+44 20 7946 0142",
        "0285550142",
        "928-555-014x",
    ] {
        assert_eq!(
            UsPhone::parse(typed).err(),
            Some(VaultError::BadPhone),
            "{typed}"
        );
    }
}

#[test]
fn debug_prints_no_digit() {
    let phone = UsPhone::parse("928-555-0142").expect("phone");
    assert!(!format!("{phone:?}").chars().any(|c| c.is_ascii_digit()));
}
