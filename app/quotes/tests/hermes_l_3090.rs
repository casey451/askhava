//! Regression test for L-3090: Unicode dollar variants in quote-detail checks.

use laftly_quotes::api::{Problem, Shape, check};

#[test]
fn td_l3090_regression() {
    let link = "https://laftly.com/q/tok123";
    let shapes = [Shape::Update, Shape::Fixed];
    let variants = [
        ("ascii", "$250"),
        ("fullwidth", "\u{FF04}250"),
        ("small", "\u{FE69}250"),
    ];

    for shape in shapes {
        for (label, amount) in variants {
            let text = format!("Quote ready at {amount}. See {link}");
            let problems = check(&text, shape);
            assert!(
                problems.contains(&Problem::Details),
                "{shape:?} ({label}) should flag Details for {text:?}, got {problems:?}"
            );
        }

        let plain = format!("Quotes are in \u{FE59}today\u{FE5A}. See {link}");
        assert_eq!(check(&plain, shape), Vec::new());
    }
}
