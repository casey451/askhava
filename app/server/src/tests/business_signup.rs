//! Checks sign-up form fields, fixture links and failed saves with synthetic businesses.
//! Requirements: BIZ-049, BIZ-030, SEC-010.

use super::*;
use laftly_portals::api::save_checked_links;

fn pairs(names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .map(|n| ((*n).to_owned(), "1".to_owned()))
        .collect()
}

#[test]
fn sec_010_same_site_names_refuse_an_unknown_name() {
    let known = pairs(&["csrf", "lang", "code"]);
    assert!(strict_names(&known, IDENTITY_CHECK_NAMES));
    let planted = pairs(&["csrf", "code", "made_up"]);
    assert!(!strict_names(&planted, IDENTITY_CHECK_NAMES));
    let elsewhere = pairs(&["csrf", "business_name"]);
    assert!(!strict_names(&elsewhere, SERVICE_AREA_NAMES));
}

#[test]
fn sec_010_same_site_names_refuse_a_repeated_single_value_name() {
    let ticks = pairs(&[
        "csrf",
        "category",
        "category",
        "pest_category",
        "pest_category",
    ]);
    assert!(strict_names(&ticks, START_NAMES));
    let planted = pairs(&["csrf", "email", "email"]);
    assert!(!strict_names(&planted, START_NAMES));
    let twice = pairs(&["csrf", "csrf", "code"]);
    assert!(!strict_names(&twice, IDENTITY_CHECK_NAMES));
}

/// Opens every link, so a test holds a well-shaped saved pair with no network.
struct Opens;

impl LinkOpener for Opens {
    async fn opens(&self, _: ReviewSite, _: &str) -> bool {
        true
    }
}

const GOOGLE: &str = "https://g.page/example-fixture-open";

/// The fixture's exact link for `site`, built from the brand file as the fixture is.
fn fixture(site: ReviewSite) -> String {
    let at = if site == ReviewSite::Google {
        "https://g.page/"
    } else {
        "https://www.yelp.com/biz/"
    };
    format!(
        "{at}{}-fixture-open",
        brand().short_name().to_ascii_lowercase()
    )
}

/// TD-BIZ-32, SEC-041: the fixture only with the feature compiled and dev or CI.
#[test]
fn td_biz_32_fixture_opener_only_when_compiled_in_dev_or_ci() {
    for env in [
        Environment::Dev,
        Environment::Ci,
        Environment::Test,
        Environment::Live,
    ] {
        assert_eq!(SignupOpener::chosen(false, env), SignupOpener::Guarded);
    }
    assert_eq!(
        SignupOpener::chosen(true, Environment::Dev),
        SignupOpener::Fixture
    );
    assert_eq!(
        SignupOpener::chosen(true, Environment::Ci),
        SignupOpener::Fixture
    );
    assert_eq!(
        SignupOpener::chosen(true, Environment::Test),
        SignupOpener::Guarded
    );
    assert_eq!(
        SignupOpener::chosen(true, Environment::Live),
        SignupOpener::Guarded
    );
    let built = SignupOpener::chosen(TEST_CONTROL_COMPILED, Environment::Dev);
    assert_eq!(built == SignupOpener::Fixture, TEST_CONTROL_COMPILED);
}

/// TD-BIZ-32: the fixture opens only its exact pair, each on its own site.
#[test]
fn td_biz_32_fixture_opens_only_the_exact_pair() {
    let (google, yelp) = (fixture(ReviewSite::Google), fixture(ReviewSite::Yelp));
    assert!(fixture_opens(ReviewSite::Google, &google));
    assert!(fixture_opens(ReviewSite::Yelp, &yelp));
    assert!(!fixture_opens(ReviewSite::Google, &yelp));
    assert!(!fixture_opens(ReviewSite::Yelp, &google));
    assert!(!fixture_opens(
        ReviewSite::Google,
        &format!("{google}-extra")
    ));
    assert!(!fixture_opens(
        ReviewSite::Yelp,
        &yelp.replace("-open", "-closed")
    ));
    assert!(!fixture_opens(ReviewSite::Google, GOOGLE));
}

/// TD-BIZ-32, SEC-041: a wrong-site link is refused on its field before any fetch, under
/// either opener, and the fixture opens nothing in a build without the feature.
#[tokio::test]
async fn td_biz_32_wrong_site_refused_before_any_fetch() {
    let yelp = fixture(ReviewSite::Yelp);
    for opener in [SignupOpener::Guarded, SignupOpener::Fixture] {
        let refused = check_links(&opener, Some(yelp.as_str()), None).await;
        assert_eq!(refused, Err(LinkRefusal::WrongSite(ReviewSite::Google)));
        let refused = check_links(&opener, None, Some(GOOGLE)).await;
        assert_eq!(refused, Err(LinkRefusal::WrongSite(ReviewSite::Yelp)));
    }
    let google = fixture(ReviewSite::Google);
    let opened = SignupOpener::Fixture
        .opens(ReviewSite::Google, &google)
        .await;
    assert_eq!(opened, TEST_CONTROL_COMPILED);
}

/// Each refusal names its own field; English keeps the link check's reason, Spanish shows its
/// own (BIZ-052, A11Y-030).
#[test]
fn td_biz_32_link_problem_names_the_field_in_each_language() {
    let closed = LinkRefusal::DoesNotOpen(ReviewSite::Yelp);
    assert_eq!(
        link_problem(closed, PageLanguage::En),
        ("yelp_link", closed.reason())
    );
    assert_eq!(
        link_problem(closed, PageLanguage::Es),
        ("yelp_link", ES_LINK_CLOSED)
    );
    let google = LinkRefusal::WrongSite(ReviewSite::Google);
    assert_eq!(
        link_problem(google, PageLanguage::Es),
        ("google_link", ES_GOOGLE_WRONG)
    );
    let yelp = LinkRefusal::WrongSite(ReviewSite::Yelp);
    assert_eq!(
        link_problem(yelp, PageLanguage::Es),
        ("yelp_link", ES_YELP_WRONG)
    );
    let shut = LinkRefusal::DoesNotOpen(ReviewSite::Google);
    assert_eq!(link_problem(shut, PageLanguage::En).0, "google_link");
}

/// TD-BIZ-32: a save error is reported, never ignored (the sign-up then answers the
/// bare failure with no cookie); both blank saves nothing and passes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_32_a_link_save_error_is_never_ignored(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let unknown = Uuid::from_u128(0x916);
    let links = check_links(&Opens, Some(GOOGLE), None)
        .await
        .expect("links");
    assert!(save_checked_links(&mut db, unknown, &links).await.is_err());
    let blank = check_links(&Opens, None, None).await.expect("blank");
    assert!(save_checked_links(&mut db, unknown, &blank).await.is_ok());
}

#[test]
fn sec_010_capability_form_refuses_an_unknown_and_a_repeated_name() {
    let good = pairs(&["csrf", "job_type", "job_type", "town", "town", "largest"]);
    assert!(CapabilityForm::try_from(good).is_ok());
    let unknown = pairs(&["csrf", "job_type", "made_up"]);
    assert!(CapabilityForm::try_from(unknown).is_err());
    let repeated = pairs(&["csrf", "largest", "largest"]);
    assert!(CapabilityForm::try_from(repeated).is_err());
}
