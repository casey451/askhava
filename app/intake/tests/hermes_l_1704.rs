//! Regression test for finding L-1704 (`call_back_due` overflow and negative-day handling).

use askhava_intake::api::call_back_due;
use jiff::Timestamp;

#[test]
fn td_l1704_regression() {
    let requested_at = Timestamp::UNIX_EPOCH;
    let overflow_days = i64::MAX / 24 + 1;

    let overflow_due =
        std::panic::catch_unwind(|| call_back_due(requested_at, false, overflow_days))
            .expect("call_back_due should not panic on days overflow");
    assert!(
        overflow_due >= requested_at,
        "overflowed call_back_due wrapped before requested_at: {overflow_due}"
    );

    let negative_due = std::panic::catch_unwind(|| call_back_due(requested_at, false, -1))
        .expect("call_back_due should not panic on negative days");
    assert!(
        negative_due <= requested_at,
        "negative days produced a due timestamp after requested_at: {negative_due}"
    );
}
