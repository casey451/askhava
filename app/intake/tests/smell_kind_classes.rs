//! Checks which numbered answers bring the smell question: every smell of no named kind does,
//! a smell whose kind is named right before it does not.
//!
//! Fake option wording only.
//! Requirements: INT-039, INT-004.

use laftly_intake::api::asks_smell_kind;

#[test]
fn td_l1839_regression() {
    let unnamed = [
        "Strange noise or smell",
        "Unusual smell",
        "Noise, then a funny smell",
        "Unusual odor",
        "Fuel smell or unusual smell",
        "Smell of fuel",
    ];
    for option in unnamed {
        assert!(asks_smell_kind(option), "{option}");
    }
    let named = [
        "Fuel smell",
        "Burning smell",
        "Gas smell",
        "Rotten egg odor",
        "Gas or rotten egg",
    ];
    for option in named {
        assert!(!asks_smell_kind(option), "{option}");
    }
}
