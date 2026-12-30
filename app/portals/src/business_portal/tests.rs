//! Tests for business portal.

use laftly_businesses::api::{
    Acting, BusinessesError, NewComplaint, add_owner, complaints, create, open_cards_times,
    record_complaint, record_session_step_up,
};
use laftly_payments::api::MoneyView;

use super::*;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

/// TD-PICK-17 and TD-BIZ-11 page cases (BIZ-025): every panel number shows as given, fee per
/// win is fees over confirms, and the typical quotes per trade show.
#[test]
fn td_pick_17_your_numbers_panel_shows_each_number() {
    let n = YourNumbers {
        cards: 12,
        cards_without_quote: 7,
        quotes: 5,
        picks: 3,
        confirms: 2,
        fees_cents: 10_000,
        lapsed_picks: 1,
        finished: (4, 2, 9),
        typical_quotes: vec![("Plumbing".to_owned(), 25)],
    };
    let off = InboxSwitch::default();
    let page = business_home_page(&n, (OpenCardsTimes::DEFAULT, false), (&[], &off), "t");
    let page = page.expect("page");
    for want in [
        "<dd>12</dd>",
        "<dd>7</dd>",
        "$100.00",
        "<dd>$50.00</dd>",
        "<dd>9</dd>",
    ] {
        assert!(page.contains(want), "{want}");
    }
    assert!(page.contains("Plumbing: 2.5"));
    assert!(page.contains(r#"value="5pm" checked"#), "5 p.m. by default");
    assert!(!page.contains("role=\"alert\""));
    let none = business_home_page(
        &YourNumbers::default(),
        (OpenCardsTimes::DEFAULT, true),
        (&[], &off),
        "t",
    );
    let none = none.expect("page");
    assert!(none.contains("None yet") && none.contains("<title>Error: "));
    assert!(none.contains(r#"aria-describedby="times-hint times-error""#));
    assert!(!page.contains("times-error"));
}

/// CARD-022: the person's own times are stored; more than two times or an unknown
/// value stores nothing; a person not on the business's team is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn card_022_save_open_cards_times_for_the_person_only(mut db: Db) {
    let at = Timestamp::from_second(1_790_000_000).expect("time");
    let business = create(&mut db, false, at).await.expect("business");
    let member = add_owner(&mut db, business, Uuid::from_u128(0xd1), at).await;
    let me = BusinessPrincipal {
        member: member.expect("owner"),
        business,
        owner: true,
        roles: (true, true),
        session: Uuid::new_v4(),
    };
    let codes = |c: &[&str]| c.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    for bad in [codes(&["8am", "noon", "5pm"]), codes(&["9am"])] {
        let none = save_open_cards_times(&mut db, &me, &bad, at).await;
        assert_eq!(none.expect("ok"), None, "{bad:?}");
    }
    let unchanged = open_cards_times(&mut db, me.member).await.expect("read");
    assert_eq!(unchanged, OpenCardsTimes::DEFAULT, "nothing stored");
    let saved = save_open_cards_times(&mut db, &me, &codes(&["noon"]), at).await;
    let noon = OpenCardsTimes::new(&[OpenCardsTime::Noon]).expect("one");
    assert_eq!(saved.expect("ok"), Some(noon));
    assert_eq!(open_cards_times(&mut db, me.member).await.expect("r"), noon);
    let stranger = BusinessPrincipal {
        member: Uuid::from_u128(0xd2),
        ..me
    };
    let refused = save_open_cards_times(&mut db, &stranger, &codes(&["8am"]), at).await;
    assert_eq!(refused, Err(BusinessesError::UnknownBusiness));
}

fn t(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + secs).expect("time")
}

const LEDGER_JOB: Uuid = Uuid::from_u128(0x10b);

/// A fake ledger: a free first win, a $75 fee refunded, a $25 credit, a $199 fee disputed (with
/// the dispute fee on the dispute line) and one of Laftly's own processing fees.
fn ledger() -> Statement {
    let job = LEDGER_JOB;
    let entries = [
        (EntryKind::FreeFirstWin, 0),
        (EntryKind::Charge, 7_500),
        (EntryKind::ProcessingFee, 248),
        (EntryKind::Refund, 7_500),
        (EntryKind::Credit, 2_500),
        (EntryKind::Charge, 19_900),
        (EntryKind::Dispute, 19_900 + DISPUTE_FEE_CENTS),
    ];
    let lines: Vec<_> = (entries.iter())
        .map(
            |&(kind, amount_cents)| laftly_payments::api::StatementLine {
                kind,
                job: Some(job),
                amount_cents,
                recorded_at: t(0),
            },
        )
        .collect();
    let totals = MoneyView::from_entries(entries).expect("ledger totals");
    Statement { lines, totals }
}

/// TD-BIZ-04 page case (BIZ-015): the totals and rows equal the
/// ledger's business lines (a dispute without the dispute fee; money back shown negative), Ask
/// Hava's own costs are left out, the cards show brand and last four, and no PDF is offered.
#[test]
fn td_biz_04_billing_page_equals_the_ledger() {
    let statement = ledger();
    let visa = PaymentMethod {
        brand: "visa".to_owned(),
        last4: "4242".to_owned(),
    };
    let page = billing_page(&statement, &[visa], Some(50_000), &JobNumbers::new()).expect("page");
    for want in [
        "<dd>$274.00</dd>",
        "<dd>1</dd>",
        "<dd>$75.00</dd>",
        "<dd>$25.00</dd>",
    ] {
        assert!(page.contains(want), "{want}");
    }
    assert!(page.contains("Visa card ending in 4242") && page.contains("$500.00"));
    assert!(page.contains(STATEMENT_ROUTE) && !page.to_lowercase().contains("pdf"));
    assert!(!page.contains("$2.48") && page.contains("<td>$199.00</td>"));
    assert!(page.contains("<td>-$75.00</td>") && page.contains("<td>-$25.00</td>"));
    assert!(page.contains("<td>-$199.00</td>") && page.contains("minus sign"));
}

/// TD-BIZ-04 CSV case (BIZ-015): one line per business row, money back to the
/// business negative, so the amount column sums to what the business paid net.
#[test]
fn td_biz_04_csv_equals_the_ledger() {
    let (statement, job) = (ledger(), LEDGER_JOB);
    let csv = statement_csv(&statement);
    let rows: Vec<&str> = csv.lines().collect();
    assert_eq!(rows.len(), 7, "header and six business lines");
    assert_eq!(rows[0], "date,entry,job,amount");
    assert_eq!(
        rows[2],
        format!("2026-09-21,Introduction fee by job size,{job},75.00")
    );
    assert!(rows[3].starts_with("2026-09-21,Refund,") && rows[3].ends_with(",-75.00"));
    assert!(rows[4].ends_with(",-25.00") && rows[5].ends_with(",199.00"));
    assert!(rows[6].ends_with(",-199.00") && rows.iter().all(|r| r.split(',').count() == 4));
    let sum: f64 = (rows[1..].iter())
        .map(|r| {
            r.rsplit(',')
                .next()
                .and_then(|a| a.parse().ok())
                .unwrap_or(f64::NAN)
        })
        .sum();
    assert!(
        (sum + 25.0).abs() < 0.001,
        "75 - 75 - 25 + 199 - 199 = -25, got {sum}"
    );
}

/// TD-BIZ-04 empty case (BIZ-015): an empty ledger shows no card, no limit and a header-only
/// CSV; a negative amount keeps its sign.
#[test]
fn td_biz_04_empty_statement() {
    let empty = Statement {
        lines: Vec::new(),
        totals: MoneyView::default(),
    };
    let none = billing_page(&empty, &[], None, &JobNumbers::new()).expect("page");
    assert!(none.contains("No card saved.") && none.contains("haven't set a monthly limit"));
    assert_eq!(statement_csv(&empty), "date,entry,job,amount\n");
    assert_eq!(signed_money(-150), "-$1.50");
}

/// TD-BIZ-09 page case (BIZ-029): kind and date only, no job; the box is open at
/// 4 days 23:59 and closed at exactly 5 days; a written reply shows; a refusal is summarized in
/// its own words, linked and repeated by the box with the words kept only while the box shows.
#[test]
fn td_biz_09_complaint_shows_kind_and_date_and_a_five_day_box() {
    let job = Uuid::from_u128(0x10c);
    let c = complaint();
    let open_at = t(5 * 86_400 - 60);
    let open = complaints_page(std::slice::from_ref(&c), (open_at, None), "t").expect("page");
    assert!(open.contains("No show, Sep 21, 2026") && open.contains("<textarea"));
    assert!(!open.contains(&job.to_string()) && !open.contains("role=\"alert\""));
    let replied = Complaint {
        reply: Some("We came on Tuesday.".to_owned()),
        ..c
    };
    let page = complaints_page(&[replied], (open_at, None), "t").expect("page");
    assert!(page.contains("Your reply: We came on Tuesday.") && !page.contains("<textarea"));
    let none = complaints_page(&[], (open_at, None), "t").expect("page");
    assert!(none.contains("No complaints."));
    assert_eq!(kind_words(""), "");
    assert_eq!(kind_words("hvac_repair"), "HVAC repair");
    assert_eq!(kind_words("car_truck_and_rv"), "Car truck and RV");
}

/// A fake no-show complaint received at `t(0)`, not replied to.
fn complaint() -> Complaint {
    Complaint {
        id: Uuid::from_u128(0xc1),
        kind: "no_show".to_owned(),
        received_at: t(0),
        reply_until: t(0) + laftly_businesses::api::REPLY_BOX,
        reply: None,
    }
}

/// TD-BIZ-09 refusal case (BIZ-029, A11Y-030): a closed box gets the closed message,
/// no link and no field; too-long words get the field message, linked, repeated by the box,
/// with the words kept; a failed save asks to send again.
#[test]
fn td_biz_09_a_refused_reply_says_why() {
    let (c, open_at) = (complaint(), t(5 * 86_400 - 60));
    let refused = |error, words| RefusedReply {
        complaint: c.id,
        error,
        words,
    };
    let closed = Some(refused(ComplaintError::Closed, "We came."));
    let shut = complaints_page(std::slice::from_ref(&c), (t(5 * 86_400), closed), "t");
    let shut = shut.expect("page");
    assert!(!shut.contains("<textarea") && shut.contains("reply box closed"));
    assert!(shut.contains("<title>Error: ") && !shut.contains("href=\"#reply-"));
    assert!(shut.contains("box for this complaint is closed") && !shut.contains("1,000 char"));
    assert!(!shut.contains("We came.") && !shut.contains("-error\""));
    let long = "x".repeat(1_001);
    let words = Some(refused(ComplaintError::BadReply, long.as_str()));
    let bad = complaints_page(std::slice::from_ref(&c), (open_at, words), "t").expect("page");
    let field = format!("reply-{}", c.id);
    assert!(bad.contains(&format!(
        "<a href=\"#{field}\">Write a reply of up to 1,000"
    )));
    assert!(bad.contains(&format!("<p id=\"{field}-error\">Error: Write a reply")));
    assert!(bad.contains(&format!("hint-{} {field}-error\" aria-invalid", c.id)));
    assert!(bad.contains(&format!(">\n{long}</textarea>")));
    assert!(bad.contains(&format!("action=\"/b/complaints/{}/reply\"", c.id)));
    let lost = Some(refused(ComplaintError::Database, "We came."));
    let again = complaints_page(std::slice::from_ref(&c), (open_at, lost), "t");
    assert!(again.expect("page").contains("Please send it again."));
    let other = RefusedReply {
        complaint: Uuid::from_u128(0xc2),
        ..refused(ComplaintError::Unknown, "We came.")
    };
    let gone = complaints_page(std::slice::from_ref(&c), (open_at, Some(other)), "t");
    let gone = gone.expect("page");
    assert!(gone.contains("<p>Your reply was not sent because") && !gone.contains("We came."));
    assert_eq!(
        refusal_words(ComplaintError::BoxOpen),
        refusal_words(ComplaintError::Closed)
    );
    assert_eq!(
        refusal_words(ComplaintError::Audit),
        refusal_words(ComplaintError::BadKind)
    );
}

async fn owner(db: &mut Db) -> (Acting, BusinessPrincipal) {
    let business = create(db, false, t(0)).await.expect("business");
    let member = add_owner(db, business, Uuid::from_u128(0xd1), t(0)).await;
    let member = member.expect("owner");
    let me = BusinessPrincipal {
        member,
        business,
        owner: true,
        roles: (true, true),
        session: Uuid::new_v4(),
    };
    (Acting { business, member }, me)
}

/// TD-SEC-17 billing cases (SEC-038, FEE-041): the fee limit and the card change need
/// the role and a Verify code from the last 5 minutes: none is refused before `payments` is
/// called, at 4 minutes `payments` decides (a 0 limit is its refusal), at 5:01 it is refused.
/// A member without the billing role is refused on role even with no Verify code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_17_billing_changes_need_a_fresh_code(mut db: Db) {
    let (who, me) = owner(&mut db).await;
    let needs = Err(BillingChangeError::StepUp(StepUpError::NeedsCode));
    let none = change_fee_limit(&mut db, &me, Some(0), t(10)).await;
    assert_eq!(none, needs, "the gate refuses before payments sees the 0");
    let card = SavedCard::new("pm_fake1", "card", "visa", "4242").expect("card");
    assert_eq!(change_saved_card(&mut db, &me, &card, t(10)).await, needs);
    let cards_only = BusinessPrincipal {
        member: me.member,
        business: me.business,
        owner: false,
        roles: (true, false),
        session: me.session,
    };
    let no_role = Err(BillingChangeError::Role);
    let limit = change_fee_limit(&mut db, &cards_only, None, t(10)).await;
    assert_eq!(limit, no_role, "role before a step-up prompt");
    let saved = change_saved_card(&mut db, &cards_only, &card, t(10)).await;
    assert_eq!(saved, no_role, "role before a step-up prompt");
    let code = record_session_step_up(&mut db, who, me.session(), t(100));
    code.await.expect("code");
    let zero = change_fee_limit(&mut db, &me, Some(0), t(100 + 240)).await;
    assert_eq!(zero, Err(BillingChangeError::Payments), "payments reached");
    let ok = change_fee_limit(&mut db, &me, Some(9_000), t(100 + 240)).await;
    assert_eq!(ok, Ok(()));
    let late = change_fee_limit(&mut db, &me, Some(0), t(100 + 301)).await;
    assert_eq!(late, needs);
    let role = change_fee_limit(&mut db, &cards_only, None, t(120)).await;
    assert_eq!(role, Err(BillingChangeError::Role));
    let fresh = change_saved_card(&mut db, &me, &card, t(120)).await;
    assert_eq!(
        fresh,
        Err(BillingChangeError::Payments),
        "no Stripe customer"
    );
}

/// TD-BIZ-09 In case (BIZ-029): through `businesses::api`, a reply at 4 days 23:59 is
/// accepted and shown; at exactly 5 days it is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_09_reply_through_the_portal(mut db: Db) {
    let (who, me) = owner(&mut db).await;
    let mut ids = Vec::new();
    for job in [0xa1, 0xa2] {
        let new = NewComplaint {
            business: who.business,
            job: Uuid::from_u128(job),
            kind: "no_show",
            words: "Nobody came.",
        };
        ids.push(record_complaint(&mut db, &new, t(0)).await.expect("in").id);
    }
    let first = reply_to_complaint(&mut db, &me, (ids[0], "We came."), t(5 * 86_400 - 60));
    assert_eq!(first.await, Ok(()));
    let late = reply_to_complaint(&mut db, &me, (ids[1], "We came."), t(5 * 86_400));
    assert_eq!(late.await, Err(ComplaintError::Closed));
    let list = complaints(&mut db, who.business).await.expect("list");
    let page = complaints_page(&list, (t(5 * 86_400), None), "t").expect("page");
    assert!(page.contains("Your reply: We came.") && !page.contains("Nobody came."));
}
