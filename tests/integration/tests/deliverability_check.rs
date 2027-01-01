//! The sign-up inbox check and the sample pick step (TD-BIZ-18, TD-BIZ-28: BIZ-042, BIZ-040,
//! CON-020, SEC-025; D-328, D-352, D-380, D-462). The test emergency email is TD-BIZ-24's (T150).
//! All IDs and addresses are fake.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::{
    Acting, EmailCheck, InboxAnswer, PICK_ALERT_YES_LIFE, Roles, SAMPLE_CARD_KIND,
    SAMPLE_PICK_KIND, add_member, add_owner, business, create, email_check, offer_sample_pick,
    queue_pick_retests, record_inbox_answer, record_ok_reply, record_pick_alert, sample_card_words,
    sample_pick_words, send_sample_card, send_sample_pick,
};
use laftly_core::api::{add_business_minutes, brand};
use laftly_portals::api::{
    BUSINESS_SESSION_LIFE, BusinessPrincipal, CookieJar, HELP_REQUEST_KIND, LAST_STEP_LINE,
    MailApp, NO_EMAIL_LINE, PICK_DND_LINE, PICK_SKIP_LINE, REPLY_RECEIVED, Realm,
    SAMPLE_PICK_TITLE, StepList, business_principal, email_check_page, sample_pick_on_open,
    sample_pick_page, start_session, steps,
};
use serde_json::Value;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const OWNER_BOX: Uuid = Uuid::from_u128(0xe1);
const BILLING_BOX: Uuid = Uuid::from_u128(0xe2);
const CARDS_BOX: Uuid = Uuid::from_u128(0xe3);

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("time") + SignedDuration::from_secs(secs)
}

/// The owner, a "Confirm and billing" member and a "Cards and quotes" member.
async fn team(db: &mut PgConnection) -> [Acting; 3] {
    let business = create(db, false, at(0)).await.expect("business");
    let owner = add_owner(db, business, OWNER_BOX, at(0))
        .await
        .expect("owner");
    let owner = Acting {
        business,
        member: owner,
    };
    let mut people = vec![owner];
    for (mailbox, roles) in [(BILLING_BOX, (false, true)), (CARDS_BOX, (true, false))] {
        let roles = Roles::new(roles.0, roles.1).expect("roles");
        let member = add_member(db, owner, mailbox, roles, at(0)).await;
        people.push(Acting {
            business,
            member: member.expect("member"),
        });
    }
    [people[0], people[1], people[2]]
}

async fn notices(db: &mut PgConnection, kind: &str) -> Vec<Value> {
    sqlx::query_scalar("SELECT payload FROM core.task WHERE kind = $1 ORDER BY id")
        .bind(kind)
        .fetch_all(db)
        .await
        .expect("tasks")
}

async fn principal(db: &mut PgConnection, who: Acting) -> BusinessPrincipal {
    let login = (Realm::Business, who.member);
    let jar = start_session(db, CookieJar::new(), login, BUSINESS_SESSION_LIFE, at(0)).await;
    let jar = jar.expect("session");
    sqlx::query(
        "INSERT INTO portals.business_session (session_id, business_id) \
         SELECT id, $2 FROM portals.session WHERE actor_id = $1",
    )
    .bind(who.member)
    .bind(who.business)
    .execute(&mut *db)
    .await
    .expect("business session");
    business_principal(db, &jar, at(1))
        .await
        .expect("read")
        .expect("signed in")
}

/// TD-BIZ-18 (BIZ-042, SEC-025, CON-020): the sample card goes to the person's main address with
/// IDs only, its words are fake and say it is not a real job in both languages; the resend is the
/// same call; activation never waits on it and it is no job card (the sender's FROM is
/// `messaging`'s, D-1987).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_18_the_sample_card_comes_from_the_real_sender(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [owner, ..] = team(&mut db).await;
    let before = business(&mut db, owner.business)
        .await
        .expect("read")
        .status;
    send_sample_card(&mut db, owner, at(10))
        .await
        .expect("send");
    send_sample_card(&mut db, owner, at(70))
        .await
        .expect("resend");
    let sent = notices(&mut db, SAMPLE_CARD_KIND).await;
    assert_eq!(sent.len(), 2, "send and resend");
    assert_eq!(sent[0]["to"], serde_json::json!([OWNER_BOX.to_string()]));
    assert!(
        sent[0]["card"].is_null() && sent[0]["values"]["job"].is_null(),
        "no job, no card"
    );
    let [subject, body] = sample_card_words(false);
    assert_eq!(
        subject,
        format!("{}: Sample job card (not a real job)", brand().short_name())
    );
    assert!(body.contains("made up") && body.contains("did it arrive in your inbox?"));
    let [es_subject, _] = sample_card_words(true);
    assert!(es_subject.contains("no es un trabajo real"));
    let after = business(&mut db, owner.business)
        .await
        .expect("read")
        .status;
    assert_eq!(
        before.code(),
        after.code(),
        "the check never moves the account"
    );
    assert_eq!(after.code(), "pending");
    let job_cards: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE payload->>'template' = 'job_card_notice'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("count");
    assert_eq!(job_cards, 0, "the sample is not counted as a card");
}

/// TD-BIZ-18 (BIZ-042): the screen holds the Spam line and a resend; Spam, Promotions or Not yet
/// show that mail app's steps, Inbox shows none; the last step and its per-app guide (Gmail's
/// Primary tab) always show; a team member at first sign-in gets the same screen.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_18_answers_show_the_mail_apps_steps(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [owner, billing, _] = team(&mut db).await;
    let first = email_check(&mut db, billing).await.expect("read");
    assert_eq!(
        first,
        EmailCheck::default(),
        "a member starts at the first step"
    );
    let page = email_check_page(first, MailApp::Gmail, "csrf").expect("page");
    assert!(page.contains(NO_EMAIL_LINE) && page.contains("Send me a sample job card"));
    send_sample_card(&mut db, owner, at(1)).await.expect("send");
    for answer in InboxAnswer::ALL {
        record_inbox_answer(&mut db, owner, answer, at(2))
            .await
            .expect("answer");
        let check = email_check(&mut db, owner).await.expect("read");
        assert_eq!(check.answer, Some(answer));
        for app in MailApp::ALL {
            let page = email_check_page(check, app, "csrf").expect("page");
            let first_step = &steps(StepList::Inbox, app)[0].text;
            let shown = page.contains(&askama_escape(first_step));
            assert_eq!(shown, answer != InboxAnswer::Inbox, "{answer:?} {app:?}");
            assert!(page.contains("Send the sample again") && page.contains(LAST_STEP_LINE));
        }
    }
    let gmail = steps(StepList::LastStep, MailApp::Gmail);
    assert!(gmail.iter().any(|s| s.text.contains("Primary tab")));
    let spam = steps(StepList::Inbox, MailApp::Gmail);
    assert!(
        spam.iter()
            .any(|s| s.text.contains("Never send it to Spam"))
    );
}

/// TD-BIZ-18 (BIZ-042, BIZ-038, D-352): an OK reply shows "Reply received", runs no command and
/// opens no help request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_18_an_ok_reply_is_shown_and_never_a_command(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [owner, ..] = team(&mut db).await;
    let page = email_check_page(EmailCheck::default(), MailApp::Other, "c").expect("page");
    assert!(!page.contains(REPLY_RECEIVED));
    record_ok_reply(&mut db, owner, at(5)).await.expect("ok");
    let check = email_check(&mut db, owner).await.expect("read");
    assert!(check.reply_received);
    let page = email_check_page(check, MailApp::Other, "c").expect("page");
    assert!(page.contains(REPLY_RECEIVED));
    let tasks: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(HELP_REQUEST_KIND)
        .fetch_one(&mut *db)
        .await
        .expect("count");
    assert_eq!(tasks, 0, "no help request");
}

/// BIZ-042: every step names its maker's help page (but "another mail app") and a check date.
#[test]
fn every_step_has_its_help_page_and_check_date() {
    for list in [StepList::Inbox, StepList::LastStep, StepList::PickAlert] {
        for app in MailApp::ALL {
            let all = steps(list, app);
            assert!(!all.is_empty(), "{list:?} {app:?}");
            for s in all {
                assert_eq!(s.help_page.is_empty(), app == MailApp::Other, "{}", s.text);
                assert!(s.help_page.is_empty() || s.help_page.starts_with("https://"));
                assert_eq!(s.checked.len(), 10, "{}", s.text);
            }
        }
    }
}

/// TD-BIZ-28 (BIZ-042, D-462): the sample pick step shows the first time an owner or "Confirm
/// and billing" person opens a real job card, never again, never to "Cards and quotes" only and
/// not during sign-up; it holds the Do Not Disturb line and the "Skip this" line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_28_the_sample_pick_shows_on_the_first_real_card(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [owner, billing, cards] = team(&mut db).await;
    let signup = email_check_page(EmailCheck::default(), MailApp::Gmail, "c").expect("page");
    assert!(!signup.contains(SAMPLE_PICK_TITLE), "not during sign-up");
    let me = principal(&mut db, owner).await;
    let step = sample_pick_on_open(&mut db, &me, MailApp::IPhone, ("c", at(5))).await;
    let step = step.expect("open").expect("first real card");
    assert!(step.contains(SAMPLE_PICK_TITLE) && step.contains(PICK_DND_LINE));
    assert!(step.contains(&askama_escape(PICK_SKIP_LINE)));
    let again = sample_pick_on_open(&mut db, &me, MailApp::IPhone, ("c", at(6))).await;
    assert!(again.expect("open").is_none(), "only the first time");
    assert!(
        offer_sample_pick(&mut db, billing, at(7))
            .await
            .expect("billing")
    );
    assert!(
        !offer_sample_pick(&mut db, cards, at(7))
            .await
            .expect("cards")
    );
    let no = sample_pick_page(MailApp::Gmail, true, "c").expect("page");
    let alert = &steps(StepList::PickAlert, MailApp::Gmail)[0].text;
    assert!(
        no.contains(&askama_escape(alert)),
        "a No shows the steps again"
    );
}

/// TD-BIZ-28 (BIZ-042, D-380): the sample pick goes with a Confirm-by time; a Yes lasts 90 days,
/// then one re-test email; a No keeps no Yes; nothing changes the account.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_28_a_yes_lasts_ninety_days_then_a_retest(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [owner, billing, cards] = team(&mut db).await;
    send_sample_pick(&mut db, owner, at(0)).await.expect("send");
    let sent = notices(&mut db, SAMPLE_PICK_KIND).await;
    assert!(sent[0]["confirm_by"].is_i64(), "Confirm by a time");
    let four_business_hours = add_business_minutes(at(0), 240).as_second();
    assert_eq!(sent[0]["confirm_by"].as_i64(), Some(four_business_hours));
    let [subject, body] = sample_pick_words("2 p.m. Arizona time", false);
    assert!(subject.ends_with("Sample pick (not a real job). Confirm by 2 p.m. Arizona time."));
    assert!(body.ends_with("did your phone alert you?"));
    assert!(sample_pick_words("2 p.m.", true)[0].contains("Confirme antes de 2 p.m."));
    record_pick_alert(&mut db, owner, true, at(10))
        .await
        .expect("yes");
    record_pick_alert(&mut db, billing, false, at(10))
        .await
        .expect("no");
    record_pick_alert(&mut db, cards, true, at(10))
        .await
        .expect("a Yes from someone who gets no picks");
    let day = SignedDuration::from_hours(24).as_secs();
    let early = queue_pick_retests(&mut db, PICK_ALERT_YES_LIFE, at(10 + 89 * day)).await;
    assert_eq!(early.expect("89 days"), 0);
    let due = queue_pick_retests(&mut db, PICK_ALERT_YES_LIFE, at(10 + 90 * day)).await;
    assert_eq!(
        due.expect("90 days"),
        1,
        "only the Yes of a person who gets picks is re-tested"
    );
    let twice = queue_pick_retests(&mut db, PICK_ALERT_YES_LIFE, at(11 + 90 * day)).await;
    assert_eq!(twice.expect("again"), 0);
    assert_eq!(notices(&mut db, SAMPLE_PICK_KIND).await.len(), 2);
    let status = business(&mut db, owner.business)
        .await
        .expect("read")
        .status;
    assert_eq!(status.code(), "pending");
}

/// The page escapes text as askama does, so an apostrophe or quote matches.
fn askama_escape(s: &str) -> String {
    s.replace('&', "&#38;")
        .replace('\'', "&#39;")
        .replace('"', "&#34;")
}

/// L-2760: one eligible owner per business. Matching, monotone fake IDs
/// put member 65 alone on the second page of 64.
async fn due_owners(db: &mut PgConnection) {
    sqlx::query(
        "WITH firms AS (
             INSERT INTO businesses.business (id, status, created_at, status_changed_at)
             SELECT lpad(to_hex(n), 32, '0')::uuid, 'pending', now(), now()
             FROM generate_series(1, 65) AS n RETURNING id
         ), owners AS (
             INSERT INTO businesses.team_member
                 (id, business_id, mailbox_id, is_owner, cards_and_quotes, confirm_and_billing, added_at)
             SELECT id, id, gen_random_uuid(), true, true, true, now() FROM firms
             RETURNING id, business_id
         )
         INSERT INTO businesses.email_check (member_id, business_id, pick_alert_yes_at)
         SELECT id, business_id, $1 FROM owners",
    )
    .bind(at(0).to_sqlx())
    .execute(&mut *db)
    .await
    .expect("due owners");
    sqlx::query(
        "CREATE FUNCTION pg_temp.reject_last_retest() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF NEW.kind = 'businesses.sample_pick' AND
                NEW.payload->>'member' = '00000000-0000-0000-0000-000000000041' THEN
                 RAISE EXCEPTION 'last retest unavailable';
             END IF;
             RETURN NEW;
         END $$",
    )
    .execute(&mut *db)
    .await
    .expect("fault function");
    sqlx::query(
        "CREATE TRIGGER reject_last_retest BEFORE INSERT ON core.task
         FOR EACH ROW EXECUTE FUNCTION pg_temp.reject_last_retest()",
    )
    .execute(db)
    .await
    .expect("fault trigger");
}

/// Compare exact recipients, including multiplicity, and remaining Yes answers.
async fn assert_retest_progress(db: &mut PgConnection, completed: u128) {
    let mut recipients: Vec<Uuid> = notices(db, SAMPLE_PICK_KIND)
        .await
        .iter()
        .map(|task| {
            task["member"]
                .as_str()
                .expect("member")
                .parse()
                .expect("uuid")
        })
        .collect();
    recipients.sort_unstable();
    let expected: Vec<_> = (1..=completed).map(Uuid::from_u128).collect();
    assert_eq!(recipients, expected);
    let due: Vec<Uuid> = sqlx::query_scalar(
        "SELECT CASE WHEN pick_alert_yes_at = $1 THEN member_id END FROM businesses.email_check WHERE pick_alert_yes_at IS NOT NULL
         ORDER BY member_id",
    )
    .bind(at(0).to_sqlx())
    .fetch_all(db)
    .await
    .expect("remaining answers");
    let remaining: Vec<_> = (completed + 1..=65).map(Uuid::from_u128).collect();
    assert_eq!(due, remaining);
}

/// BIZ-042, L-2760: failure on the second page leaves its Yes available
/// for retry without rolling back or duplicating the first page.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_retests_commit_each_batch_and_resume_after_failure(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    due_owners(&mut db).await;
    let now = at(0) + PICK_ALERT_YES_LIFE;
    let result = queue_pick_retests(&mut db, PICK_ALERT_YES_LIFE, now).await;
    assert!(result.is_err());
    assert_retest_progress(&mut db, 64).await;
    sqlx::query("DROP TRIGGER reject_last_retest ON core.task")
        .execute(&mut *db)
        .await
        .expect("restore task inserts");
    for (seconds, expected) in [(1, 1), (2, 0)] {
        let retry = now + SignedDuration::from_secs(seconds);
        let queued = queue_pick_retests(&mut db, PICK_ALERT_YES_LIFE, retry).await;
        assert_eq!(queued.expect("retry"), expected);
        assert_retest_progress(&mut db, 65).await;
    }
}

/// BIZ-042: receipt validation and answer storage share a domain operation.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sample_receipt_matches_the_member_and_the_time_window(pool: PgPool) {
    use laftly_businesses::api::answer_sample_pick;
    let mut db = pool.acquire().await.expect("connection");
    let [owner, billing, _] = team(&mut db).await;
    let receipt = send_sample_pick(&mut db, owner, at(1))
        .await
        .expect("sample");
    for (who, time) in [
        (billing, at(2)),
        (owner, at(0)),
        (owner, at(1) + PICK_ALERT_YES_LIFE),
    ] {
        let accepted = answer_sample_pick(&mut db, who, (receipt, true), time).await;
        assert!(!accepted.expect("invalid receipt"));
    }
    let accepted = answer_sample_pick(&mut db, owner, (receipt, true), at(2)).await;
    assert!(accepted.expect("current receipt"));
}
