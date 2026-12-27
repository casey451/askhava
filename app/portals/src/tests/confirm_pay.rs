//! Checks the Confirm page as rendered, and the words and link each press answers.
//!
//! Fake data only. Test cases: TD-FEE-25, TD-FEE-37, TD-FEE-40, TD-PICK-08.

use axum::http::StatusCode;
use jiff::Timestamp;
use laftly_payments::api::{AUTHORIZATION_TEXT, ChargeError, ChargeOutcome, Fee, Tier};
use sqlx::types::Uuid;

use super::ConfirmFailure;
use super::access::{may_confirm, signed_out};
use super::charge::{press_outcome, stripes_answer};
use super::page_view::{ConfirmFacts, FEE_FREE_LINE, NoFee, REFUND_LINE, confirm_page, money};
use super::press::stopped;
use super::press_reply::{PORTAL_LINK, press_reply, review_fee, said};
use super::save_card::{SavePlan, with_save};
use super::wording::{
    APPROVE_NOT_SAVED_LINE, CONFIRMED_CODE_LINE, CONFIRMED_NOT_SAVED_LINE, CONFIRMED_SAVED_LINE,
    PAID_CODE_LINE, PAID_NOT_SAVED_LINE, SAVE_CODE_LABEL,
};
use crate::business_auth::{BusinessPrincipal, SIGNIN_ROUTE};
use crate::confirm_moves::Stop;
use crate::step_up_page::BUSINESS_STEP_UP_ROUTE;

/// A waiver conflict requires review, not an outage warning.
#[test]
fn a_lost_waiver_rechecks_the_fee_without_claiming_an_outage() {
    let retry = review_fee();
    let outage = stopped(Stop::NoCustomer);
    assert_eq!(retry.state, "try_later");
    assert!(retry.next_press.is_some());
    assert_eq!(retry.client_secret, None);
    assert_eq!(retry.link, Some("./confirm"));
    assert_eq!(retry.link_label, Some("Review the fee"));
    assert!(retry.message.contains("Nothing was charged"));
    assert!(retry.message.contains("Check the introduction fee again"));
    assert!(!retry.message.contains("minutes"));
    assert!(outage.message.contains("can't take payments"));
    assert_eq!(outage.link, None);
}

/// Stripe's answer is the press's outcome even when the reconcile of a pick ended
/// during the press fails after it: a bank approval keeps its approve reply (and so its
/// client secret), a success stays a success; only Stripe's own failure answers change.
#[test]
fn a_failed_reconcile_never_drops_stripes_answer() {
    let by = Some(Timestamp::from_second(1_794_700_000).expect("time"));
    let answers = [
        ChargeOutcome::NeedsApproval(by),
        ChargeOutcome::Succeeded("pi_FakeL252".to_owned()),
        ChargeOutcome::Declined(by),
        ChargeOutcome::Pending,
    ];
    for answer in answers {
        let kept = press_outcome(Ok(answer.clone()), Err(ConfirmFailure::Database));
        assert_eq!(kept, Ok(answer));
    }
    let down = press_outcome(Err(ChargeError::Stripe), Err(ConfirmFailure::Database));
    assert_eq!(down, Ok(ChargeOutcome::StripeDown));
    assert_eq!(
        press_outcome(Err(ChargeError::Database), Ok(())),
        Err(ConfirmFailure::Database)
    );
    assert_eq!(
        press_outcome(Err(ChargeError::FeeMismatch), Ok(())),
        Err(ConfirmFailure::Payment)
    );
}

/// Only a database failure after Stripe answered takes Stripe's word, and only
/// for money sent or waiting for the bank.
#[test]
fn l3202_only_a_failure_after_stripe_takes_stripes_answer() {
    let after = |stripe: &str| {
        let answered = Some((stripe.to_owned(), "pi_FakeL3202".to_owned()));
        stripes_answer(Err(ChargeError::Database), answered)
    };
    let paid = ChargeOutcome::Succeeded("pi_FakeL3202".to_owned());
    assert_eq!(after("succeeded"), Ok(paid));
    assert_eq!(after("processing"), Ok(ChargeOutcome::Pending));
    let waits = ChargeOutcome::NeedsApproval(None);
    assert_eq!(after("requires_action"), Ok(waits));
    let lost = Err(ChargeError::Database);
    assert_eq!(after("requires_payment_method"), lost);
    assert_eq!(stripes_answer(Err(ChargeError::Database), None), lost);
    let answered = Some(("succeeded".to_owned(), "pi_FakeL3202".to_owned()));
    let other = stripes_answer(Err(ChargeError::FeeMismatch), answered);
    assert_eq!(other, Err(ChargeError::FeeMismatch));
}

fn facts(fee: Fee) -> ConfirmFacts {
    ConfirmFacts {
        pick: Uuid::from_u128(7),
        job_number: 1042,
        fee: fee.into(),
        waived: None,
        terms_version: 3,
        paused: false,
        press: Uuid::from_u128(9),
        csrf: "fake-csrf".to_owned(),
        stripe_key: "pk_test_fake".to_owned(),
    }
}

fn medium() -> Fee {
    Fee::Charged {
        basis: Some(100_000),
        tier: Tier::Medium,
    }
}

fn page(facts: &ConfirmFacts) -> String {
    confirm_page(facts).expect("the page renders")
}

#[test]
fn td_fee_25_pick_021_the_page_shows_everything_before_one_pay_button() {
    let html = page(&facts(medium()));
    assert!(html.contains("Confirm job 1042"));
    assert!(html.contains(
        "Introduction fee by job size: $75. Your $1,000.00 quote makes this a medium job."
    ));
    assert!(html.contains(&REFUND_LINE.replace('\'', "&#39;")));
    assert!(html.contains("You're agreeing to business terms version 3."));
    assert_eq!(html.matches("<button").count(), 1);
    assert!(html.contains(">Confirm and pay $75</button>"));
    assert!(html.contains("data-paid=\"yes\""));
    assert!(html.contains("Go back"));
    assert!(html.contains("Can't take it"));
    assert!(!html.contains(FEE_FREE_LINE));
}

#[test]
fn td_fee_40_the_save_box_is_unticked_with_its_authorization_text() {
    let html = page(&facts(medium()));
    let input = html.split("id=\"save-card\"").nth(1).expect("a save box");
    let tag = input.split('>').next().expect("the tag");
    assert!(!tag.contains("checked"));
    assert!(html.contains("<label for=\"save-card\">Save this card for next time</label>"));
    let end = AUTHORIZATION_TEXT
        .find(" for introduction fees.")
        .expect("FEE-015's wording");
    let line = &AUTHORIZATION_TEXT[..end];
    assert!(line.starts_with("I authorize ") && line.ends_with(" to save this card with Stripe"));
    assert!(html.contains(line));
}

#[test]
fn td_fee_40_a_free_first_win_says_one_tap_and_confirms_without_a_fee() {
    let mut free = facts(medium());
    free.waived = Some(NoFee::FreeFirstWin);
    let html = page(&free);
    assert!(html.contains(">Confirm</button>"));
    assert!(!html.contains(">Confirm and pay"));
    assert!(html.contains("Next time it's one tap."));
    assert!(
        html.contains("data-paid=\"no\""),
        "the script posts no card unless saving"
    );
    assert!(
        !html
            .split("id=\"save-card\"")
            .nth(1)
            .expect("a save box")
            .split('>')
            .next()
            .expect("the tag")
            .contains("checked")
    );
}

#[test]
fn td_fee_37_a_fee_free_job_type_says_no_introduction_fee() {
    let html = page(&facts(Fee::FeeFree {
        basis: Some(40_000),
    }));
    assert!(html.contains(FEE_FREE_LINE));
    assert!(html.contains(">Confirm</button>"));
    assert!(!html.contains(">Confirm and pay"));
    assert!(!html.contains("$0"));
}

#[test]
fn td_fee_37_a_paused_job_refuses_confirm_with_no_form() {
    let mut paused = facts(medium());
    paused.paused = true;
    let html = page(&paused);
    assert!(html.contains("paused this job, so it can't be confirmed now"));
    assert!(!html.contains("<form"));
    assert!(!html.contains("<button"));
    assert!(!html.contains("js.stripe.com"));
}

#[test]
fn td_sec_04_stripe_js_loads_from_stripe_only_on_this_page() {
    let html = page(&facts(medium()));
    assert!(html.contains("<script src=\"https://js.stripe.com/v3/\"></script>"));
    assert!(html.contains("/static/portals/confirm_pay.js"));
}

#[test]
fn a_diagnostic_visit_names_the_visit_fee_size() {
    let html = page(&facts(Fee::Charged {
        basis: None,
        tier: Tier::Small,
    }));
    assert!(html.contains("$25. The price gets set on site, so the fee goes by this trade&#39;s usual visit fee: the small job."));
    let large = page(&facts(Fee::Charged {
        basis: Some(250_000),
        tier: Tier::Large,
    }));
    assert!(large.contains("$199. Your $2,500.00 quote makes this a large job."));
}

#[test]
fn td_fee_25_a_decline_shows_at_once_and_the_next_press_is_a_new_attempt() {
    let fresh = Uuid::from_u128(11);
    let declined = press_reply(&ChargeOutcome::Declined(None), fresh, None);
    assert_eq!(declined.state, "declined");
    assert!(declined.message.starts_with("Your card was declined."));
    assert_eq!(declined.next_press, Some(fresh));
    let approve = press_reply(&ChargeOutcome::NeedsApproval(None), fresh, None);
    assert_eq!((approve.state, approve.next_press), ("approve", None));
}

#[test]
fn fee_014_a_bank_approval_carries_the_client_secret_and_nothing_else_does() {
    let fresh = Uuid::from_u128(11);
    let secret = || Some("pi_fake_secret_fake".to_owned());
    let approve = press_reply(&ChargeOutcome::NeedsApproval(None), fresh, secret());
    assert_eq!(
        approve.client_secret.as_deref(),
        Some("pi_fake_secret_fake")
    );
    let declined = press_reply(&ChargeOutcome::Declined(None), fresh, secret());
    assert_eq!(declined.client_secret, None);
    let waiting = press_reply(&ChargeOutcome::Pending, fresh, secret());
    assert_eq!(waiting.client_secret, None);
}

#[test]
fn fee_041_an_over_limit_answer_carries_the_portal_link() {
    let fresh = Uuid::from_u128(11);
    let over = press_reply(&ChargeOutcome::OverLimit, fresh, None);
    assert_eq!(over.link, Some(PORTAL_LINK));
    assert!(over.message.contains("change the limit in your portal"));
    assert_eq!(press_reply(&ChargeOutcome::MovedOn, fresh, None).link, None);
}

#[test]
fn pick_022_a_success_answer_releases_nothing_by_itself() {
    let fresh = Uuid::from_u128(11);
    for outcome in [
        ChargeOutcome::Succeeded("pi_fake".to_owned()),
        ChargeOutcome::Pending,
    ] {
        let reply = press_reply(&outcome, fresh, None);
        assert_eq!(reply.state, "waiting");
        assert_eq!(reply.next_press, None);
    }
    let states: Vec<&str> = [
        ChargeOutcome::StripeDown,
        ChargeOutcome::Paused,
        ChargeOutcome::OverLimit,
        ChargeOutcome::MovedOn,
        ChargeOutcome::AlreadyPaid,
    ]
    .iter()
    .map(|o| press_reply(o, fresh, None).state)
    .collect();
    assert_eq!(states, ["try_later", "try_later", "ended", "ended", "paid"]);
}

/// TD-SEC-70 (SEC-038, FEE-014): each save outcome's words; only a change
/// without a code links the step-up page, under its own label; a linkless reply stays
/// linkless except that step-up exception; an existing portal link is kept otherwise;
/// an unticked box, a decline or an end keep their words.
#[test]
fn td_sec_70_the_reply_says_what_became_of_the_card() {
    let cases = [
        ("waiting", SavePlan::New, true, "before"),
        ("waiting", SavePlan::NeedsCode, false, PAID_CODE_LINE),
        ("waiting", SavePlan::Change, false, PAID_NOT_SAVED_LINE),
        ("waiting", SavePlan::Unread, false, PAID_NOT_SAVED_LINE),
        (
            "approve",
            SavePlan::NeedsCode,
            false,
            APPROVE_NOT_SAVED_LINE,
        ),
        ("confirmed", SavePlan::Change, true, CONFIRMED_SAVED_LINE),
        ("confirmed", SavePlan::NeedsCode, false, CONFIRMED_CODE_LINE),
        ("confirmed", SavePlan::New, false, CONFIRMED_NOT_SAVED_LINE),
        ("declined", SavePlan::New, false, "before"),
        ("waiting", SavePlan::Not, false, "before"),
    ];
    for seeded in [None, Some(PORTAL_LINK)] {
        for (at, plan, saved, words) in cases {
            assert_save_words_and_link(at, plan, saved, words, seeded);
        }
        assert_an_end_keeps_its_words(seeded);
    }
    assert!(SavePlan::New.stores() && SavePlan::Change.stores());
    assert!(!SavePlan::Not.stores() && !SavePlan::NeedsCode.stores());
    assert!(!SavePlan::Unread.stores());
}

/// An end's own words, such as "change the limit", survive every plan.
fn assert_an_end_keeps_its_words(seeded: Option<&'static str>) {
    for at in ["ended", "try_later", "paid", "declined"] {
        for plan in [SavePlan::New, SavePlan::Change, SavePlan::NeedsCode] {
            assert_save_words_and_link(at, plan, true, "before", seeded);
            assert_save_words_and_link(at, plan, false, "before", seeded);
        }
    }
}

/// `with_save` keeps a missing link missing, except the documented step-up exception.
fn assert_save_words_and_link(
    at: &'static str,
    plan: SavePlan,
    saved: bool,
    words: &'static str,
    seeded: Option<&'static str>,
) {
    let reply = with_save(said(at, "before", seeded), plan, saved);
    assert_eq!(reply.message, words, "{at} {plan:?} {seeded:?}");
    let coded = plan == SavePlan::NeedsCode && matches!(at, "waiting" | "confirmed");
    let link = if coded {
        Some(BUSINESS_STEP_UP_ROUTE)
    } else {
        seeded
    };
    assert_eq!(reply.link, link, "{at} {plan:?} {seeded:?}");
    assert_eq!(
        reply.link_label,
        coded.then_some(SAVE_CODE_LABEL),
        "{at} {plan:?}"
    );
}

#[test]
fn money_groups_thousands() {
    assert_eq!(money(123_456_789), "$1,234,567.89");
    assert_eq!(money(5), "$0.05");
}

fn person(business: u128, owner: bool, roles: (bool, bool)) -> BusinessPrincipal {
    BusinessPrincipal {
        member: Uuid::from_u128(0xb0),
        business: Uuid::from_u128(business),
        owner,
        roles,
        session: Uuid::new_v4(),
    }
}

/// TD-SEC-01, PICK-033: only the owner or a "Confirm and billing" member of the picked
/// business may Confirm; a "Cards and quotes" member, another business or no session may not.
#[test]
fn only_owner_or_confirm_and_billing_of_the_picked_business_confirms() {
    let picked = Uuid::from_u128(0xb1);
    assert!(may_confirm(Some(&person(0xb1, true, (true, true))), picked));
    assert!(may_confirm(
        Some(&person(0xb1, false, (false, true))),
        picked
    ));
    assert!(!may_confirm(
        Some(&person(0xb1, false, (true, false))),
        picked
    ));
    assert!(!may_confirm(
        Some(&person(0xb2, true, (true, true))),
        picked
    ));
    assert!(!may_confirm(None, picked));
}

/// SEC-004: the one signed-out answer the confirm route and `server`'s business portal
/// share is a 401 whose page links to sign-in.
#[tokio::test]
async fn signed_out_is_a_401_linking_to_sign_in_with_no_detail() {
    let answer = signed_out();
    assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
    let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX)
        .await
        .expect("body");
    let page = String::from_utf8(bytes.to_vec()).expect("utf-8");
    assert!(page.contains(&format!("<a href=\"{SIGNIN_ROUTE}\">Sign in</a>")));
}
