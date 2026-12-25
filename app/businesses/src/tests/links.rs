//! Pure checks of the review links and the sign-up names (BIZ-052, SEC-041, BIZ-022, LIC-011;
//! D-3034, D-3037, D-7653): the Business Profile and Yelp page shapes, the phone and nested-link
//! refusals, the guarded opener's mapping of a fetch result and the city license number screen.
//! Fake links and numbers only; no network.

use laftly_adapters::api::FetchError;

use crate::about_us::AboutUsRefusal;
use crate::links::{
    LinkOpener, LinkRefusal, NameRefusal, ReviewSite, check_links, on_site, opened, screen_names,
};

/// D-3037: the shapes Google and Yelp give out are accepted.
#[test]
fn td_biz_32_profile_shapes_are_accepted() {
    let google = [
        "https://g.page/example-sample-plumbing",
        "https://maps.app.goo.gl/AbCd1234567Ef",
        "https://share.google/AbCdEf9876543",
        "https://g.co/kgs/AbC1234",
        "https://www.google.com/maps/place/Sample+Plumbing/@34.4838826,-114.3225123,17z/data=!3m1!4b1!4m6!3m5!1s0x80d1a2b3c4d5e6f7:0x1234567890abcdef!8m2!3d34.4838826!4d-114.3225123",
        "https://maps.google.com/?cid=12345678901234567890",
        "https://business.google.com/example",
    ];
    for url in google {
        assert!(on_site(ReviewSite::Google, url), "{url}");
    }
    for url in [
        "https://www.yelp.com/biz/example-sample-plumbing-2",
        "https://yelp.com/biz/example-sample-plumbing",
    ] {
        assert!(on_site(ReviewSite::Yelp, url), "{url}");
    }
}

/// Opens every link and keeps the last one asked for.
#[derive(Default)]
struct Opens(std::sync::Mutex<String>);

impl LinkOpener for Opens {
    async fn opens(&self, _: ReviewSite, url: &str) -> bool {
        url.clone_into(&mut self.0.lock().expect("lock"));
        true
    }
}

/// BIZ-052, D-3037, D-7645 (Hermes L-2806): a `?cid=` link needs the profile's number, and only
/// the number is opened and saved, so a search or anything else beside it never is; what was
/// typed is still screened for a phone number and a second link.
#[tokio::test]
async fn td_biz_32_a_cid_link_is_saved_as_its_number_alone() {
    let base = "https://maps.google.com/?cid=";
    let bare = format!("{base}12345678901234567890");
    for tail in [
        "",
        "#about",
        "&authuser=0&entry=ttu",
        "&hl=en",
        "&q=sample+plumbers",
        "&cid=99",
    ] {
        let opener = Opens::default();
        let typed = format!("{bare}{tail}");
        let links = check_links(&opener, Some(&typed), None).await;
        let links = links.expect("a profile");
        assert_eq!(links.google(), Some(bare.as_str()), "{tail}");
        assert_eq!(*opener.0.lock().expect("lock"), bare, "{tail}");
    }
    for tail in [
        "",
        "#12345678901234567890",
        "&q=sample+plumbers",
        "sample",
        "12345678901234567890x",
        "12345678901234567890&q=928-555-0142",
        "12345678901234567890&u=https://example.test",
    ] {
        let typed = format!("{base}{tail}");
        let refused = check_links(&Opens::default(), Some(&typed), None).await;
        let wrong = LinkRefusal::WrongSite(ReviewSite::Google);
        assert_eq!(refused.err(), Some(wrong), "{tail}");
    }
}

/// Class guard (PICK-041, D-3037, D-7425; Hermes L-2817): a phone number or a second link in
/// any script's digits, dashes or signs is refused, escaped or as typed.
#[test]
fn td_biz_32_a_disguised_phone_or_link_is_refused() {
    let escaped = |text: &str| -> String { text.bytes().map(|b| format!("%{b:02X}")).collect() };
    for plain in ["928-555-0142", "(928) 555.0142", "http://example.test"] {
        for text in laftly_core::api::text_disguises(plain) {
            let url = format!("https://www.yelp.com/biz/example?n={}", escaped(&text));
            assert!(!on_site(ReviewSite::Yelp, &url), "{text:?}");
        }
    }
    let typed = "https://www.yelp.com/biz/example?n=９２８–５５５–０１４２";
    assert!(!on_site(ReviewSite::Yelp, typed));
    let named = "https://www.yelp.com/biz/caf%C3%A9-ejemplo-lake-havasu-city";
    assert!(on_site(ReviewSite::Yelp, named), "a name in any script");
}

/// D-3037: any other page on Google's or Yelp's domains is refused.
#[test]
fn td_biz_32_other_pages_on_the_domains_are_refused() {
    let google = [
        "https://www.google.com/search?q=sample+plumbing",
        "https://google.com/maps/place/x",
        "https://sites.google.com/view/example-sample",
        "https://docs.google.com/document/d/example",
        "https://www.google.com/url?q=https://example.com",
        "https://maps.google.com/url?q=https://example.com",
        "https://g.page/",
        "https://g.co/x",
        "https://evil.g.page/x",
    ];
    for url in google {
        assert!(!on_site(ReviewSite::Google, url), "{url}");
    }
    for url in [
        "https://www.yelp.com/search?find_desc=sample",
        "https://www.yelp.com/biz/",
        "https://m.yelp.com/biz/example",
        "https://www.yelp.com/user_details?userid=example",
    ] {
        assert!(!on_site(ReviewSite::Yelp, url), "{url}");
    }
}

/// D-3037: a link holding a phone number or another link is refused, also percent-encoded.
#[test]
fn td_biz_32_a_link_holding_a_phone_or_a_link_is_refused() {
    let google = [
        "https://www.google.com/maps/search/928-555-0100",
        "https://www.google.com/maps/place/Sample+Plumbing+(928)+555+0100",
        "https://www.google.com/maps/search/928%20555%200100",
        "https://maps.google.com/?cid=1&q=9285550100",
        "https://www.google.com/maps/place/x?u=https%3A%2F%2Fexample.com",
    ];
    for url in google {
        assert!(!on_site(ReviewSite::Google, url), "{url}");
    }
    let yelp = "https://www.yelp.com/biz/sample-plumbing-928-555-0100";
    assert!(!on_site(ReviewSite::Yelp, yelp));
}

/// BIZ-052 (Hermes L-2813, L-2811): a path that the browser resolves off the profile shape
/// (dot segments, `%2e`, backslashes) is refused; the shapes themselves still pass.
#[test]
fn td_biz_32_a_path_that_resolves_off_the_shape_is_refused() {
    let google = [
        "https://www.google.com/maps/../search?q=x",
        "https://www.google.com/maps/%2e%2e/search?q=x",
        "https://www.google.com/maps/./../search?q=x",
        "https://www.google.com/maps/%2E%2e/search?q=x",
        "https://www.google.com/maps\\..\\search?q=x",
        "https://maps.google.com/maps/x/../../url?q=x",
        "https://g.co/kgs/../search?q=x",
    ];
    for url in google {
        assert!(!on_site(ReviewSite::Google, url), "{url}");
    }
    for url in [
        "https://www.yelp.com/biz/../search?find_desc=x",
        "https://www.yelp.com/biz/x\\..\\..\\search?find_desc=x",
        "https://yelp.com/biz/%2e%2e/search",
    ] {
        assert!(!on_site(ReviewSite::Yelp, url), "{url}");
    }
}

/// Class guard (BIZ-052): no accepted link changes its path or host when the browser reads it,
/// over the accepted shapes and the refused tables' spellings.
#[test]
fn an_accepted_link_reads_the_same_in_the_browser() {
    let tails = [
        "", "x", "x/./y", "x/../y", "%2e%2e/y", "x\\y", "a%2Fb", "?q=1", "x#f",
    ];
    let sites = [ReviewSite::Google, ReviewSite::Yelp];
    let shapes = sites
        .iter()
        .flat_map(|s| s.shapes().iter().map(move |shape| (*s, shape)));
    for ((site, (host, prefix)), tail) in shapes.flat_map(|s| tails.map(|t| (s, t))) {
        let url = format!("https://{host}{prefix}{tail}");
        if on_site(site, &url) {
            let read = laftly_adapters::api::WebLink::read(&url).expect("reads");
            assert_eq!(read.host(), *host, "{url}");
            assert!(read.rest().starts_with(prefix), "{url}: {}", read.rest());
        }
    }
}

/// SEC-041, D-3034: a normal answer or a body over the cap opens; every other failure does not.
#[test]
fn td_sec_20_guarded_fetch_result_maps_to_open() {
    assert!(opened(&Ok(Vec::new())));
    assert!(opened(&Err(FetchError::TooLarge)));
    let shut = [
        FetchError::BadUrl,
        FetchError::HostNotAllowed,
        FetchError::AddressRefused,
        FetchError::TooManyRedirects,
        FetchError::TimedOut,
        FetchError::Status(403),
        FetchError::Status(404),
        FetchError::Failed,
    ];
    for e in shut {
        let label = format!("{e:?}");
        assert!(!opened(&Err(e)), "{label}");
    }
}

/// LIC-011, BIZ-022, D-7653: a real license number passes, however the city writes it, also one
/// with 7 or more digits; a US phone number, an address, a domain and any other mark do not.
#[test]
fn td_biz_32_real_city_license_numbers_pass() {
    let long = "9".repeat(64);
    for city in [
        "CL-7001",
        "2024-00123",
        "24/00123",
        "BL 2024.00123",
        "#24-00123",
        "HAV 1234567",
        "20240012345",
        "0285550142",
        "928/155/0142",
        "24-001 / 24-002",
        "LIC. NO. CA 4521",
        long.as_str(),
    ] {
        let got = screen_names("Sample Plumbing", None, Some(city));
        assert_eq!(got, Ok(("Sample Plumbing", None, Some(city))), "{city}");
    }
    for city in [
        "928-555-0142",
        "928 555 0142",
        "9285550142",
        "928/555/0142",
        "CL 928.555.0142",
        "1 928 555 0142",
        "1 (928) 555 0142",
        "\u{FF19}28-555-0142",
        "pat@acme",
        "acme.us",
        "acme . com",
        "www acme",
        "acme dot com",
        "24_00123",
        "24,00123",
        "24-00123!",
        "24\u{200B}00123",
        "24\u{2022}00123",
    ] {
        let got = screen_names("Sample Plumbing", None, Some(city));
        assert!(got.is_err(), "{city}");
        assert_eq!(
            got,
            screen_names("Sample Plumbing", Some("Sample"), Some(city))
        );
    }
}

/// BIZ-022, LIC-011, D-7653: the city license number's own screen; a plain number passes.
#[test]
fn td_biz_32_city_license_number_is_screened() {
    let ok = screen_names("Sample Plumbing", None, Some(" CL-7001 "));
    assert_eq!(ok, Ok(("Sample Plumbing", None, Some("CL-7001"))));
    let cases = [
        ("928-555-0100", AboutUsRefusal::Contact),
        ("sampleplumbing.com", AboutUsRefusal::Contact),
        ("https://example.com", AboutUsRefusal::Contact),
    ];
    for (city, why) in cases {
        let got = screen_names("Sample Plumbing", None, Some(city));
        assert_eq!(got, Err(NameRefusal::CityLicenseScreened(why)), "{city}");
    }
}
