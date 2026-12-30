//! The Get help form's checks, pages and answers, and the help-form screens (BIZ-047,
//! CON-035, PRIV-031).

use super::*;

fn input(topic: &str, job: &str, message: &str) -> GetHelpInput {
    GetHelpInput {
        topic: topic.to_owned(),
        job: job.to_owned(),
        message: message.to_owned(),
    }
}

/// TD-BIZ-23, TD-CON-22: "emails not arriving" answers with its help answer first and the
/// fixed "Got it ... within 2 days" line last, on screen with data-fixed="BIZ-047".
#[test]
fn td_biz_23_the_answer_puts_the_topic_answer_first() {
    let lines = get_help_answer(Topic::Emails).expect("answer");
    let short = brand().short_name();
    let got = format!(
        "{short}: Got it. The {} owner has your message and usually replies within 2 days, \
         or within 24 hours when a pick or an emergency job is waiting.",
        brand().display_name()
    );
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains("spam"), "{lines:?}");
    assert_eq!(lines[1], got);
    let page = get_help_page("t", GetHelpScreen::Sent(&lines)).expect("page");
    assert!(
        page.find("spam").expect("answer") < page.find("data-fixed=\"BIZ-047\"").expect("fixed")
    );
    assert!(page.contains(&got.replace('\'', "&#39;")) || page.contains(&got));
    let other = get_help_answer(Topic::Other).expect("answer");
    assert_eq!(other, vec![got]);
}

#[test]
fn every_topic_has_an_answer_ending_in_got_it() {
    for topic in Topic::ALL {
        let lines = get_help_answer(topic).expect("answer");
        assert!(lines.last().expect("line").contains("Got it."), "{topic:?}");
    }
}

#[test]
fn the_form_checks_each_field_once() {
    let ok = GetHelpForm::parse(&input("emails", " 1042 ", "No emails since Monday.")).expect("ok");
    assert_eq!((ok.topic(), ok.job), (Topic::Emails, Some(1042)));
    assert!(GetHelpForm::parse(&input("other", "", "Hi")).is_ok());
    let bad = GetHelpForm::parse(&input("", "10a", " ")).expect_err("bad");
    assert_eq!(
        bad.iter().map(|p| p.0).collect::<Vec<_>>(),
        ["topic", "job", "message"]
    );
    let long = "x".repeat(GET_HELP_MESSAGE_MAX + 1);
    assert!(GetHelpForm::parse(&input("job", "", &long)).is_err());
}

#[test]
fn a_failed_submit_keeps_values_and_links_the_summary() {
    let kept = input("charge", "10a", "Fake question.");
    let problems = GetHelpForm::parse(&kept).expect_err("bad");
    let page = get_help_page("tok", GetHelpScreen::Problems(&kept, &problems)).expect("page");
    assert!(page.contains("<title>Error: Get help"));
    assert!(page.contains("href=\"#job\"") && page.contains("aria-invalid=\"true\""));
    assert!(page.contains("value=\"10a\"") && page.contains("Fake question."));
    assert!(page.contains("value=\"charge\" checked") && page.contains("value=\"tok\""));
}

/// TD-BIZ-23: the Get help page, a business page, carries the header link; the
/// business help page links the form by [`GET_HELP_ROUTE`].
#[test]
fn td_biz_23_business_pages_link_get_help() {
    let page = get_help_page("t", GetHelpScreen::Ask).expect("page");
    let link = format!("<a href=\"{GET_HELP_ROUTE}\" data-get-help>Get help</a>");
    assert!(page.contains(&link), "{page}");
    let site = include_str!("../../../site/templates/business_help.html");
    assert!(site.contains(&format!("href=\"{GET_HELP_ROUTE}\"")));
    let form = help_form_page(HelpFormScreen::Sent).expect("page");
    assert!(!form.contains("data-get-help"));
}

/// TD-PRIV-16, TD-CON-17: every help-form answer but the refusal links the sign-in;
/// the opt-out screen acknowledges receipt; the refusal says what to do.
#[test]
fn td_priv_16_help_form_screens() {
    let link = format!("href=\"{HOMEOWNER_SIGNIN_ROUTE}\"");
    for screen in [
        HelpFormScreen::Sent,
        HelpFormScreen::OptedOut,
        HelpFormScreen::NeedsNumber,
    ] {
        assert!(
            help_form_page(screen).expect("page").contains(&link),
            "{screen:?}"
        );
    }
    assert!(
        help_form_page(HelpFormScreen::OptedOut)
            .expect("page")
            .contains("reply STOP")
    );
    let refused = help_form_page(HelpFormScreen::TooMany).expect("page");
    assert!(refused.contains("Too many messages. Try again later, or email help@"));
    assert!(!refused.contains(&link));
}

#[test]
fn an_ipv6_client_counts_by_its_64() {
    let a: IpAddr = "2001:db8:1:2:aaaa::1".parse().expect("ip");
    let b: IpAddr = "2001:db8:1:2:bbbb::9".parse().expect("ip");
    assert_eq!(help_form_client(a), help_form_client(b));
    let v4: IpAddr = "192.0.2.7".parse().expect("ip");
    assert_eq!(help_form_client(v4), v4);
}

/// SEC-014, SEC-040: an IPv4 client written as an IPv6 address counts as itself, so
/// two of them never share one count.
#[test]
fn l0362_a_mapped_ipv4_client_counts_as_its_own_address() {
    for ip in ["192.0.2.7", "198.51.100.9"] {
        let mapped: IpAddr = format!("::ffff:{ip}").parse().expect("ip");
        assert_eq!(help_form_client(mapped).to_string(), ip);
    }
}
