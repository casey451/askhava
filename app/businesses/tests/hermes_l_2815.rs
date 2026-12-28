//! BIZ-052: a review link hiding a link or phone number under repeated percent-encoding, or a
//! link without a scheme, is refused; plain links on the same shape are still accepted.

use laftly_businesses::api::{ReviewSite, on_site};

#[test]
fn double_encoded_or_scheme_less_nested_link_or_phone_is_refused() {
    let refused = [
        "https://www.google.com/maps/place/x?u=https%253A%252F%252Fevil.example",
        "https://www.google.com/maps/place/x?q=928%2520555%25200100",
        "https://www.google.com/maps/place/x?ref=//evil.example",
        "https://www.google.com/maps/place/x?ref=%2F%2Fevil.example",
        "https://www.google.com/maps/place/x?u=www.evil.example",
        "https://www.google.com/maps/place/x?u=%25252570lumber",
    ];
    for url in refused {
        assert!(!on_site(ReviewSite::Google, url), "{url}");
    }
    let accepted = [
        "https://www.google.com/maps/place/x?u=plumber",
        "https://www.google.com/maps/place/x?u=plumber//",
        "https://www.google.com/maps/place/x?u=awww.plumber",
        "https://www.google.com/maps/place/x?u=%252570lumber",
    ];
    for url in accepted {
        assert!(on_site(ReviewSite::Google, url), "{url}");
    }
}

#[test]
fn review_link_length_is_measured_in_characters_before_decoding() {
    let prefix = "https://www.google.com/maps/place/";
    let at_limit = format!("{prefix}{}", "é".repeat(500 - prefix.len()));
    assert!(on_site(ReviewSite::Google, &at_limit));
    assert!(!on_site(ReviewSite::Google, &format!("{at_limit}x")));
}
