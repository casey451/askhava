//! The sign-up consent box, the welcome request at activation and the welcome and phone-stopped
//! emails, against PostgreSQL and a fake email provider (TD-CON-29: CON-019, CON-020, BIZ-016,
//! PICK-049; T268, D-1715, D-1788, D-3184 to D-3188), and a welcome the provider holds to its
//! daily reset waiting on the task queue instead of dead-lettering (D-7418, L-2691), with a guard
//! that no task handler turns a held email into a failure. Every address, number and ID is fake.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use askhava_adapters::api::{
    AdapterError, Charge, Email, EmailAdapter, IdempotencyKey, PaymentIntent, PaymentsAdapter,
};
use askhava_businesses::api::{
    AccountDirectory, AccountMailer, Acting, ConsentChannel, Flag, PHONE_STOPPED_KIND, ReviewLinks,
    Roles, SenderLink, SignUpForm, TeamError, WELCOME_KIND, add_member, approve, consent_box,
    may_get_cards, phone_stopped, record_consent, record_match, run_phone_stopped, run_welcome,
    welcome_card_line,
};
use askhava_core::api::{
    Claimed, Clock, HandlerError, Lease, ManualClock, Registry, SystemClock, WorkerId, claim,
};
use askhava_licensing::api::ClassMap;
use askhava_messaging::api::{DailyLimit, EmailTo, MailboxKind, next_reset, send_email};
use askhava_picks::api::{ConfirmSettings, WindowRules};
use askhava_portals::api::{
    CONSENT_MISSING, Entered, PageLanguage, Parts, Screen, SignupConsent, SignupRefusal,
    TEXT_PHONE_MISSING, fee_numbers, refusal_problem, signup_channels, signup_page, submit_signup,
};
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use ConsentChannel::{Email as ByEmail, Text};

const OWNER_ADDRESS: &str = "owner@example.test";
const MEMBER_ADDRESS: &str = "member@example.test";
const OWNER_MAILBOX: Uuid = Uuid::from_u128(0xe1);
const MEMBER_MAILBOX: Uuid = Uuid::from_u128(0xe2);
const FULL_NUMBER: &str = "+15555550142";
const CATS: &str = "categories:
  - {id: plumbing_repair, enabled: true, launch_open: true, job_types: [leak repair]}
";

struct FakeStripe;

impl PaymentsAdapter for FakeStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok("cus_Fake1".to_owned())
    }
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::InvalidId)
    }
    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::InvalidId)
    }
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::InvalidId)
    }
}

/// A sender directory that accepts every fake number (the real one is `sender_directory_sync.rs`'s).
struct AnyPhone;

impl SenderLink for AnyPhone {
    async fn link(
        &self,
        _: &mut PgConnection,
        _: (Uuid, Uuid),
        _: &SecretString,
    ) -> Result<(), TeamError> {
        Ok(())
    }
}

/// A sender directory where every number is already another business's phone (BIZ-033).
struct TakenPhone;

impl SenderLink for TakenPhone {
    async fn link(
        &self,
        _: &mut PgConnection,
        _: (Uuid, Uuid),
        _: &SecretString,
    ) -> Result<(), TeamError> {
        Err(TeamError::PhoneTaken)
    }
}

/// One email the fake provider took: its provider key, recipient, subject and plain text.
#[derive(Clone)]
struct Took {
    key: String,
    to: String,
    subject: String,
    text: String,
}

/// The fake provider: refuses while `down`, answers the provider's rate limit (429) while
/// `limited`, else records each email it took.
#[derive(Default)]
struct FakeMail {
    down: Mutex<bool>,
    limited: Mutex<bool>,
    sent: Mutex<Vec<Took>>,
}

impl EmailAdapter for FakeMail {
    async fn send_email(
        &self,
        key: &IdempotencyKey,
        e: &Email<'_>,
    ) -> Result<String, AdapterError> {
        if *self.down.lock().expect("lock") {
            return Err(AdapterError::Vendor {
                status: 500,
                code: None,
            });
        }
        if *self.limited.lock().expect("lock") {
            return Err(AdapterError::Vendor {
                status: 429,
                code: None,
            });
        }
        let mut sent = self.sent.lock().expect("lock");
        sent.push(Took {
            key: key.as_str().to_owned(),
            to: e.to.to_owned(),
            subject: e.subject.to_owned(),
            text: e.text.to_owned(),
        });
        Ok(format!("re_{:08}", sent.len()))
    }
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// The composition's directory: the owner's and a member's mailbox each have their own fake
/// address (any other has none); the stopped phone's "last 4" is whatever `digits` holds, so a
/// directory that hands back the whole number can be tried.
struct FakeDirectory {
    digits: &'static str,
}

impl AccountDirectory for FakeDirectory {
    async fn address(
        &self,
        _: &mut PgConnection,
        mailbox: Uuid,
    ) -> Result<Option<SecretString>, HandlerError> {
        let found = match mailbox {
            OWNER_MAILBOX => Some(OWNER_ADDRESS),
            MEMBER_MAILBOX => Some(MEMBER_ADDRESS),
            _ => None,
        };
        Ok(found.map(|a| SecretString::from(a.to_owned())))
    }
    async fn last4(
        &self,
        _: &mut PgConnection,
        _: (Uuid, Uuid),
    ) -> Result<Option<String>, HandlerError> {
        Ok(Some(self.digits.to_owned()))
    }
}

type Mailer = Arc<AccountMailer<FakeMail, FakeDirectory>>;

fn mailer() -> Mailer {
    mailer_with("0142")
}

fn mailer_with(digits: &'static str) -> Mailer {
    Arc::new(AccountMailer {
        secret: SecretString::from("fake-id-secret-for-tests-only-0123456789".to_owned()),
        postal: (
            "PO Box 100, Faketown, AZ 00000".to_owned(),
            MailboxKind::PoBox,
        ),
        provider: FakeMail::default(),
        limit: DailyLimit::new(1000, 80).expect("limit"),
        directory: FakeDirectory { digits },
        clock: Arc::new(SystemClock),
    })
}

fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + minute * 60).expect("time")
}

fn form() -> SignUpForm {
    SignUpForm {
        categories: vec!["plumbing_repair".to_owned()],
        mailbox_id: Some(OWNER_MAILBOX),
        heard_from: None,
        g_code: None,
    }
}

async fn count(db: &mut PgConnection, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect("count")
}

async fn tasks(db: &mut PgConnection, kind: &str) -> i64 {
    let q = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1").bind(kind);
    q.fetch_one(db).await.expect("tasks")
}

async fn signup<L: SenderLink>(
    pool: &PgPool,
    consent: SignupConsent<'_, L>,
) -> Result<Uuid, SignupRefusal> {
    let map = ClassMap::load("commercial_only: []\nclasses: []\n", CATS).expect("map");
    let secret = SecretString::from("fake-id-secret-for-tests-only-0123456789".to_owned());
    let links = ReviewLinks::default();
    let keys = (&FakeStripe, &secret, &map);
    let up = submit_signup(pool, keys, (&form(), &links), consent, at(0)).await;
    up.map(|u| u.business)
}

fn email_only(ticked: bool) -> SignupConsent<'static, AnyPhone> {
    SignupConsent {
        ticked,
        channels: &[ByEmail],
        text_phone: None,
    }
}

fn claimed(kind: &str, payload: serde_json::Value) -> Claimed {
    Claimed {
        id: 1,
        kind: kind.to_owned(),
        payload,
        attempts: 1,
    }
}

/// TD-CON-29 (CON-019, PICK-049): the form shows the box for the chosen channels, never ticked,
/// and a post without the tick comes back saying why by the box.
#[test]
fn td_con_29_the_form_shows_the_box_unticked_for_the_chosen_channels() {
    let parts = |texting_on| Parts {
        texting_on,
        language: PageLanguage::En,
        csrf: "fake-csrf",
        fees: fee_numbers(ConfirmSettings::default(), WindowRules::default()),
    };
    let cats = [("plumbing_repair".to_owned(), "Open now")];
    let page = signup_page(Screen::Form(&cats), &parts(false)).expect("form");
    assert!(page.contains(&consent_box(&[ByEmail]).wording));
    assert!(
        page.contains("<input type=\"checkbox\" id=\"consent\" name=\"consent\" value=\"yes\">")
    );
    assert!(
        !page.contains("job-card texts"),
        "no text wording without the text choice"
    );
    let chose = Entered {
        text_chosen: true,
        ..Entered::default()
    };
    let text = signup_page(Screen::FormAgain(&cats, &chose), &parts(true)).expect("form");
    assert!(text.contains(&consent_box(&[ByEmail, Text]).wording));
    assert_eq!(
        signup_channels(true, false),
        vec![ByEmail],
        "texting off: email only"
    );
    let missing = Entered {
        problem: Some(("consent", CONSENT_MISSING)),
        ..Entered::default()
    };
    let again = signup_page(Screen::FormAgain(&cats, &missing), &parts(false)).expect("form");
    assert!(again.contains("<a href=\"#consent\">Tick the box to agree to get notices."));
    assert!(again.contains("id=\"consent-error\" class=\"error\">Error: Tick the box"));
    assert!(again.contains("aria-invalid=\"true\" aria-describedby=\"consent-error\""));
    assert!(
        !again.contains("checked"),
        "never ticked, also after an error"
    );
}

/// TD-CON-29 (CON-019, A11Y-030): each refusal that stored nothing names its own fix by the box:
/// no tick asks for the tick, a ticked text box with no phone asks for the phone, never the tick.
#[test]
fn td_con_29_each_refusal_says_its_own_fix() {
    assert_eq!(
        refusal_problem(&SignupRefusal::NoConsent),
        Some(("consent", CONSENT_MISSING))
    );
    assert_eq!(
        refusal_problem(&SignupRefusal::NoTextPhone),
        Some(("consent", TEXT_PHONE_MISSING))
    );
    assert_ne!(CONSENT_MISSING, TEXT_PHONE_MISSING);
    assert!(!TEXT_PHONE_MISSING.contains("Tick"));
    let failed = SignupRefusal::Team(TeamError::Database);
    assert_eq!(refusal_problem(&failed), None, "not a form problem");
    let parts = Parts {
        texting_on: true,
        language: PageLanguage::En,
        csrf: "fake-csrf",
        fees: fee_numbers(ConfirmSettings::default(), WindowRules::default()),
    };
    let cats = [("plumbing_repair".to_owned(), "Open now")];
    let shown = Entered {
        problem: refusal_problem(&SignupRefusal::NoTextPhone),
        text_chosen: true,
        ..Entered::default()
    };
    let page = signup_page(Screen::FormAgain(&cats, &shown), &parts).expect("form");
    assert!(page.contains(&format!("class=\"error\">Error: {TEXT_PHONE_MISSING}")));
    assert!(!page.contains(CONSENT_MISSING));
}

/// TD-CON-29 (CON-019): without the tick, or a text box with no phone, nothing is stored; with
/// it, one consent row per channel beside the owner, and a repeat of the rows adds none.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_signup_stores_consent_only_with_the_tick(pool: PgPool) {
    let refused = signup(&pool, email_only(false)).await;
    assert!(matches!(refused, Err(SignupRefusal::NoConsent)));
    let no_phone = SignupConsent::<AnyPhone> {
        ticked: true,
        channels: &[ByEmail, Text],
        text_phone: None,
    };
    assert!(matches!(
        signup(&pool, no_phone).await,
        Err(SignupRefusal::NoTextPhone)
    ));
    let mut db = pool.acquire().await.expect("conn");
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM businesses.business").await,
        0
    );
    assert_eq!(
        count(&mut db, "SELECT count(*) FROM businesses.esign_consent").await,
        0
    );
    let number = SecretString::from("+15555550142".to_owned());
    let both = SignupConsent {
        ticked: true,
        channels: &[ByEmail, Text],
        text_phone: Some((&AnyPhone, &number)),
    };
    let b = signup(&pool, both).await.expect("signed up");
    let rows: Vec<(String, bool, String)> = sqlx::query_as(
        "SELECT channel, line_id IS NOT NULL, wording_version FROM businesses.esign_consent \
         WHERE business_id = $1 ORDER BY channel",
    )
    .bind(b)
    .fetch_all(&mut *db)
    .await
    .expect("rows");
    let v = || "con019-v1".to_owned();
    assert_eq!(
        rows,
        vec![
            ("email".to_owned(), false, v()),
            ("text".to_owned(), true, v())
        ]
    );
    let owners = "SELECT count(*) FROM businesses.team_member WHERE is_owner";
    assert_eq!(count(&mut db, owners).await, 1);
    repeat_adds_no_consent_row(&mut db, b).await;
}

/// TD-CON-29 (BIZ-001, CALL-012, CON-019; L-0223): a text phone another business already holds
/// refuses the sign-up with nothing stored (no business, sign-up row, owner or consent), so a
/// retry adds no second pending business with no owner.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_a_taken_text_phone_stores_no_business(pool: PgPool) {
    let number = SecretString::from(FULL_NUMBER.to_owned());
    for _ in 0..2 {
        let taken = SignupConsent {
            ticked: true,
            channels: &[ByEmail, Text],
            text_phone: Some((&TakenPhone, &number)),
        };
        let refused = signup(&pool, taken).await;
        let phone_taken = matches!(refused, Err(SignupRefusal::Team(TeamError::PhoneTaken)));
        assert!(phone_taken, "{refused:?}");
    }
    let mut db = pool.acquire().await.expect("conn");
    for sql in [
        "SELECT count(*) FROM businesses.business",
        "SELECT count(*) FROM businesses.signup",
        "SELECT count(*) FROM businesses.team_member",
        "SELECT count(*) FROM businesses.esign_consent",
    ] {
        assert_eq!(count(&mut db, sql).await, 0, "{sql}");
    }
}

/// TD-CON-29 (BIZ-001, BIZ-040, SEC-019; L-0052): when the sign-up email's check cannot be opened
/// (here a test-only trigger fails its insert), the sign-up is refused with nothing stored: no
/// business, sign-up row, owner or consent is left that the browser could never reach.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_a_failed_email_check_stores_no_business(pool: PgPool) {
    for sql in [
        "CREATE FUNCTION public.l0052_fail() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN RAISE EXCEPTION 'fake failure'; END $$",
        "CREATE TRIGGER l0052_fail BEFORE INSERT ON businesses.mailbox_check FOR EACH ROW \
         EXECUTE FUNCTION public.l0052_fail()",
    ] {
        sqlx::query(sql).execute(&pool).await.expect("test trigger");
    }
    let refused = signup(&pool, email_only(true)).await;
    assert!(
        matches!(refused, Err(SignupRefusal::EmailCheck(_))),
        "{refused:?}"
    );
    let mut db = pool.acquire().await.expect("conn");
    for sql in [
        "SELECT count(*) FROM businesses.business",
        "SELECT count(*) FROM businesses.signup",
        "SELECT count(*) FROM businesses.team_member",
        "SELECT count(*) FROM businesses.esign_consent",
    ] {
        assert_eq!(count(&mut db, sql).await, 0, "{sql}");
    }
}

/// Records the same owner's email and text consent again for the same phone: no new row.
async fn repeat_adds_no_consent_row(db: &mut PgConnection, b: Uuid) {
    let (owner, line): (Uuid, Uuid) = sqlx::query_as(
        "SELECT member_id, line_id FROM businesses.esign_consent \
         WHERE business_id = $1 AND channel = 'text'",
    )
    .bind(b)
    .fetch_one(&mut *db)
    .await
    .expect("text row");
    for _ in 0..2 {
        record_consent(db, (b, owner, Some(line)), &[ByEmail, Text], true, at(5))
            .await
            .expect("repeat");
    }
    let all = "SELECT count(*) FROM businesses.esign_consent";
    assert_eq!(count(db, all).await, 2, "a repeat adds no consent row");
}

/// A sign-up with its identity code done and its sign-up email verified (BIZ-040: the sign-up
/// opens the email's check, which holds activation until the emailed code is taken).
async fn signed_up_with_code(pool: &PgPool, db: &mut PgConnection) -> Uuid {
    let b = signup(pool, email_only(true)).await.expect("signed up");
    sqlx::query("UPDATE businesses.signup SET code_done = true WHERE business_id = $1")
        .bind(b)
        .execute(&mut *db)
        .await
        .expect("code done");
    let verified = "UPDATE businesses.mailbox_check SET verified_at = now(), open = false \
                    WHERE business_id = $1 AND member_id IS NULL";
    sqlx::query(verified)
        .bind(b)
        .execute(db)
        .await
        .expect("email verified");
    b
}

/// TD-CON-29 (CON-020, BIZ-016): activation by code and match queues one welcome; a provider
/// failure never marks it; it goes once, by email to the owner, with the contact card, and only
/// then may cards go; repeats change nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_activation_sends_one_welcome(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signed_up_with_code(&pool, &mut db).await;
    let s = record_match(&mut db, b, Some(true), None, at(1))
        .await
        .expect("match");
    assert_eq!(s.code(), "active");
    record_match(&mut db, b, Some(true), None, at(2))
        .await
        .expect("again");
    assert_eq!(tasks(&mut db, WELCOME_KIND).await, 1);
    let (m, task) = (mailer(), claimed(WELCOME_KIND, json!({"business": b})));
    *m.provider.down.lock().expect("lock") = true;
    let failed = run_welcome(pool.clone(), Some(Arc::clone(&m)), task.clone()).await;
    assert!(failed.is_err());
    assert!(
        !may_get_cards(&mut db, b).await.expect("gate"),
        "never marked on a failure"
    );
    *m.provider.down.lock().expect("lock") = false;
    for _ in 0..2 {
        run_welcome(pool.clone(), Some(Arc::clone(&m)), task.clone())
            .await
            .expect("sent");
    }
    assert!(may_get_cards(&mut db, b).await.expect("gate"));
    let sent = m.provider.sent.lock().expect("lock").clone();
    assert_eq!(sent.len(), 1, "one welcome");
    assert_eq!(sent[0].to, OWNER_ADDRESS);
    assert!(sent[0].text.contains(&welcome_card_line()));
    let texts = "SELECT count(*) FROM messaging.outbox";
    assert_eq!(count(&mut db, texts).await, 0, "never a text");
    let none = run_welcome::<FakeMail, FakeDirectory>(pool.clone(), None, task).await;
    assert!(none.is_err(), "no sender: tried again, never marked");
}

/// TD-CON-29 (BIZ-016, CON-020): Casey's approval with the code and the match activates and
/// queues one welcome; a needs-review sign-up queues none before.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_approval_queues_one_welcome(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signed_up_with_code(&pool, &mut db).await;
    let flag = Some(Flag::NameMismatch);
    let s = record_match(&mut db, b, Some(true), flag, at(1))
        .await
        .expect("flag");
    assert_eq!(s.code(), "needs_review");
    assert_eq!(tasks(&mut db, WELCOME_KIND).await, 0);
    let s = approve(&mut db, b, (Uuid::from_u128(0xca5e), at(2)))
        .await
        .expect("approve");
    assert_eq!(s.code(), "active");
    assert_eq!(tasks(&mut db, WELCOME_KIND).await, 1);
}

/// TD-CON-29 (BIZ-017): a business phone's STOP queues one email to the owner's account address
/// naming only the last 4 digits; repeats change nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_phone_stop_emails_the_owner_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signup(&pool, email_only(true)).await.expect("signed up");
    let inbox = Uuid::from_u128(0x1b0);
    for _ in 0..2 {
        phone_stopped(&mut db, b, inbox, at(1))
            .await
            .expect("stopped");
    }
    assert_eq!(tasks(&mut db, PHONE_STOPPED_KIND).await, 1);
    let m = mailer();
    let task = claimed(PHONE_STOPPED_KIND, json!({"business": b, "inbox": inbox}));
    for _ in 0..2 {
        run_phone_stopped(pool.clone(), Some(Arc::clone(&m)), task.clone())
            .await
            .expect("sent");
    }
    let sent = m.provider.sent.lock().expect("lock").clone();
    assert_eq!(sent.len(), 1, "one email");
    assert_eq!(sent[0].to, OWNER_ADDRESS);
    assert!(sent[0].text.contains("the phone ending 0142"));
    assert!(!sent[0].text.contains("5550142"), "only the last 4 digits");
}

/// TD-CON-29 (CON-020, SEC-018): a crash after the provider took the welcome but before it was
/// marked sent leaves `sent_at` empty; the retry finds the same outbox row and provider key and
/// sends nothing more, then marks it. A random key per run would send a second welcome.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_a_retry_after_a_crash_sends_no_second_welcome(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signed_up_with_code(&pool, &mut db).await;
    record_match(&mut db, b, Some(true), None, at(1))
        .await
        .expect("match");
    let (m, task) = (mailer(), claimed(WELCOME_KIND, json!({"business": b})));
    run_welcome(pool.clone(), Some(Arc::clone(&m)), task.clone())
        .await
        .expect("sent");
    sqlx::query("UPDATE businesses.welcome SET sent_at = NULL WHERE business_id = $1")
        .bind(b)
        .execute(&mut *db)
        .await
        .expect("crash before the mark");
    assert!(!may_get_cards(&mut db, b).await.expect("gate"));
    run_welcome(pool.clone(), Some(Arc::clone(&m)), task)
        .await
        .expect("retried");
    assert!(may_get_cards(&mut db, b).await.expect("gate"), "marked now");
    let sent = m.provider.sent.lock().expect("lock").clone();
    assert_eq!(sent.len(), 1, "the provider took one welcome");
    let rows = "SELECT count(*) FROM messaging.email_outbox";
    assert_eq!(count(&mut db, rows).await, 1, "one outbox row");
}

/// TD-CON-29 (CON-020, D-964): with another member on the account, the welcome goes to the
/// owner's account address only, never the member's.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_the_welcome_goes_to_the_owner_not_a_member(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signed_up_with_code(&pool, &mut db).await;
    let owner: Uuid = sqlx::query_scalar(
        "SELECT id FROM businesses.team_member WHERE business_id = $1 AND is_owner",
    )
    .bind(b)
    .fetch_one(&mut *db)
    .await
    .expect("owner");
    let by = Acting {
        business: b,
        member: owner,
    };
    let roles = Roles::new(true, true).expect("roles");
    add_member(&mut db, by, MEMBER_MAILBOX, roles, at(1))
        .await
        .expect("member");
    record_match(&mut db, b, Some(true), None, at(2))
        .await
        .expect("match");
    let m = mailer();
    run_welcome(
        pool.clone(),
        Some(Arc::clone(&m)),
        claimed(WELCOME_KIND, json!({"business": b})),
    )
    .await
    .expect("sent");
    let sent = m.provider.sent.lock().expect("lock").clone();
    let to: Vec<&str> = sent.iter().map(|t| t.to.as_str()).collect();
    assert_eq!(to, vec![OWNER_ADDRESS], "the owner alone");
}

/// TD-CON-29 (CON-020, D-3188): the activation and the welcome request commit together: when
/// the welcome request fails, the business stays pending with no status move recorded; once it
/// works, the same checks activate and queue one welcome.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_a_failed_welcome_request_rolls_back_the_activation(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signed_up_with_code(&pool, &mut db).await;
    for sql in [
        "CREATE FUNCTION pg_temp.no_welcome() RETURNS trigger LANGUAGE plpgsql AS \
         $$BEGIN RAISE EXCEPTION 'injected welcome failure'; END$$",
        "CREATE TRIGGER no_welcome BEFORE INSERT ON businesses.welcome \
         FOR EACH ROW EXECUTE FUNCTION pg_temp.no_welcome()",
    ] {
        sqlx::query(sql).execute(&mut *db).await.expect("inject");
    }
    let failed = record_match(&mut db, b, Some(true), None, at(1)).await;
    assert!(failed.is_err(), "the welcome request failed");
    let status: String = sqlx::query_scalar("SELECT status FROM businesses.business WHERE id = $1")
        .bind(b)
        .fetch_one(&mut *db)
        .await
        .expect("status");
    assert_eq!(status, "pending", "the activation rolled back with it");
    assert_eq!(tasks(&mut db, WELCOME_KIND).await, 0);
    sqlx::query("DROP TRIGGER no_welcome ON businesses.welcome")
        .execute(&mut *db)
        .await
        .expect("heal");
    let s = record_match(&mut db, b, Some(true), None, at(2))
        .await
        .expect("match");
    assert_eq!(s.code(), "active");
    assert_eq!(tasks(&mut db, WELCOME_KIND).await, 1);
}

/// TD-CON-29 (BIZ-017, PRIV-001): a directory that hands back the whole number gets no email
/// out at all, so the full number never reaches a subject, a body or the outbox.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_a_full_number_never_reaches_the_stop_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signup(&pool, email_only(true)).await.expect("signed up");
    let inbox = Uuid::from_u128(0x1b1);
    phone_stopped(&mut db, b, inbox, at(1))
        .await
        .expect("stopped");
    let task = claimed(PHONE_STOPPED_KIND, json!({"business": b, "inbox": inbox}));
    let leaky = mailer_with(FULL_NUMBER);
    let refused = run_phone_stopped(pool.clone(), Some(Arc::clone(&leaky)), task.clone()).await;
    assert!(refused.is_err(), "only 4 digits are sent");
    assert!(leaky.provider.sent.lock().expect("lock").is_empty());
    let rows = "SELECT count(*) FROM messaging.email_outbox";
    assert_eq!(count(&mut db, rows).await, 0, "nothing stored");
    let m = mailer();
    run_phone_stopped(pool.clone(), Some(Arc::clone(&m)), task)
        .await
        .expect("sent");
    let sent = m.provider.sent.lock().expect("lock").clone();
    assert_eq!(sent.len(), 1);
    for words in [&sent[0].subject, &sent[0].text, &sent[0].key] {
        assert!(!words.contains("5550142"), "never more than 4 digits");
    }
    assert!(sent[0].subject.ends_with("ending 0142 are off"));
}

/// A mailer on `clock` whose provider day holds a single email (OPS-038), so the second email of a
/// day finds the day full.
fn one_a_day_mailer(clock: Arc<ManualClock>) -> Mailer {
    Arc::new(AccountMailer {
        secret: SecretString::from("fake-id-secret-for-tests-only-0123456789".to_owned()),
        postal: (
            "PO Box 100, Faketown, AZ 00000".to_owned(),
            MailboxKind::PoBox,
        ),
        provider: FakeMail::default(),
        limit: DailyLimit::new(1, 100).expect("limit"),
        directory: FakeDirectory { digits: "0142" },
        clock,
    })
}

/// The welcome task's (claims, when it runs next, dead-lettered, done).
async fn welcome_task(db: &mut PgConnection) -> (i32, Timestamp, bool, bool) {
    let (attempts, run_at, dead, done): (i32, jiff_sqlx::Timestamp, bool, bool) = sqlx::query_as(
        "SELECT attempts, run_at, dead_at IS NOT NULL, done_at IS NOT NULL FROM core.task \
         WHERE kind = $1",
    )
    .bind(WELCOME_KIND)
    .fetch_one(db)
    .await
    .expect("welcome task");
    (attempts, run_at.to_jiff(), dead, done)
}

/// Runs every task due on `clock`'s now through `registry`, as the worker does.
async fn run_due(pool: &PgPool, registry: &Registry, clock: &ManualClock) {
    let owner = WorkerId::new(pool).await.expect("worker");
    let lease = Lease::WORKER.length;
    let tasks = claim(pool, owner, clock.now(), lease, 10)
        .await
        .expect("claim");
    for task in tasks {
        let _outcome = registry.run(pool, clock, owner, task, Lease::WORKER).await;
    }
}

/// TD-CON-29 (CON-020, OPS-038; D-7418, L-2691): on a full provider day the provider's 429 holds
/// the welcome until the daily reset. The task waits for the reset without spending its attempts
/// (it used to fail on each claim and dead-letter after 5, about 8 minutes, leaving the business
/// without cards for good); once the drain sends the held email at the reset, the task's next run
/// finds it sent and marks the welcome, so cards may go.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_con_29_a_welcome_held_to_the_reset_waits_and_is_marked(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let b = signed_up_with_code(&pool, &mut db).await;
    record_match(&mut db, b, Some(true), None, at(1))
        .await
        .expect("match");
    let clock = Arc::new(ManualClock::new(at(2)));
    let m = one_a_day_mailer(Arc::clone(&clock));
    let stopped = claimed(
        PHONE_STOPPED_KIND,
        json!({"business": b, "inbox": Uuid::from_u128(0x1b1)}),
    );
    run_phone_stopped(pool.clone(), Some(Arc::clone(&m)), stopped)
        .await
        .expect("the day's one email");
    *m.provider.limited.lock().expect("lock") = true;
    let mut registry = Registry::new();
    let welcome = Arc::clone(&m);
    registry.register(WELCOME_KIND, move |pool, task| {
        run_welcome(pool, Some(Arc::clone(&welcome)), task)
    });
    let reset = next_reset(at(2));
    run_due(&pool, &registry, &clock).await;
    for _ in 0..5 {
        let (_, next, dead, _) = welcome_task(&mut db).await;
        if dead || next >= reset {
            break;
        }
        clock.set(next);
        run_due(&pool, &registry, &clock).await;
    }
    let (attempts, next, dead, _) = welcome_task(&mut db).await;
    assert!(!dead, "a held welcome is never dead-lettered");
    assert_eq!(
        (attempts, next),
        (0, reset),
        "waits for the reset, no attempt spent"
    );
    assert!(!may_get_cards(&mut db, b).await.expect("gate"));
    *m.provider.limited.lock().expect("lock") = false;
    clock.set(reset);
    let row: Uuid = sqlx::query_scalar(
        "SELECT id FROM messaging.email_outbox WHERE template_id = 'business_welcome'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("the held welcome row");
    let keys = (&m.secret, &m.provider, m.limit);
    let to = EmailTo::Business(OWNER_ADDRESS);
    send_email(&mut db, keys, row, to, reset)
        .await
        .expect("the drain sends it at the reset");
    run_due(&pool, &registry, &clock).await;
    assert!(welcome_task(&mut db).await.3, "the task finished");
    assert!(may_get_cards(&mut db, b).await.expect("gate"), "marked");
    let sent = m.provider.sent.lock().expect("lock").clone();
    assert_eq!(sent.len(), 2, "the stop email, then one welcome");
}

/// Request-path senders, not task handlers: a held code email there tells the visitor at once to
/// try again (no task waits), so the hold stays an error (D-7418).
const HELD_IS_AN_ERROR: [&str; 2] = [
    "app/messaging/src/mailbox_code_mail.rs",
    "app/messaging/src/signin_mail.rs",
];

/// Every `.rs` file under `dir`, test folders left out.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).expect("source folder");
    for entry in entries.map(|e| e.expect("entry").path()) {
        if entry.is_dir() && !entry.ends_with("tests") {
            sources(&entry, found);
        } else if entry.extension().is_some_and(|x| x == "rs") {
            found.push(entry);
        }
    }
}

/// D-7418, L-2691, L-2837 class guard: outside the request-path senders, every arm that reads a
/// held email (`EmailSent::Waiting`) hands its time to the task queue as `Ran::WaitUntil`, so no
/// task handler turns a hold into a failure that uses up its attempts.
#[test]
fn no_task_handler_turns_a_held_email_into_a_failure() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    sources(&root.join("app"), &mut files);
    let mut wrong = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("source");
        let shown = file.strip_prefix(&root).expect("under root").display();
        let allowed = HELD_IS_AN_ERROR.contains(&shown.to_string().as_str());
        for (n, line) in text.lines().enumerate() {
            let arm = line.contains("EmailSent::Waiting(") && line.contains("=>");
            if arm && !allowed && !line.contains("Ran::WaitUntil(") {
                wrong.push(format!("{shown}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "a held email treated as a failure: {wrong:#?}"
    );
}

/// L-2689: delivery cannot finish until another query gets the worker's only slot.
struct ProbeMail {
    pool: PgPool,
    inner: FakeMail,
    keys: Mutex<Vec<String>>,
}

impl EmailAdapter for ProbeMail {
    async fn send_email(
        &self,
        key: &IdempotencyKey,
        email: &Email<'_>,
    ) -> Result<String, AdapterError> {
        let mut db = self.pool.acquire().await.expect("free during delivery");
        let sending = "SELECT count(*) FROM messaging.email_outbox WHERE status = 'sending'";
        assert_eq!(count(&mut db, sending).await, 1, "committed claim");
        drop(db);
        self.keys
            .lock()
            .expect("keys")
            .push(key.as_str().to_owned());
        self.inner.send_email(key, email).await
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

type ProbeMailer = Arc<AccountMailer<ProbeMail, FakeDirectory>>;

/// OPS-038: both handlers must preserve the same one-minute hold.
async fn both_notices(
    pool: &PgPool,
    mailer: &ProbeMailer,
    business: Uuid,
    expected: askhava_core::api::Ran,
) {
    let welcome = claimed(WELCOME_KIND, json!({"business": business}));
    let stopped = claimed(
        PHONE_STOPPED_KIND,
        json!({"business": business, "inbox": Uuid::from_u128(0x1b2)}),
    );
    let sender = Some(mailer.clone());
    assert_eq!(
        run_welcome(pool.clone(), sender.clone(), welcome)
            .await
            .expect("welcome"),
        expected
    );
    assert_eq!(
        run_phone_stopped(pool.clone(), sender, stopped)
            .await
            .expect("stopped"),
        expected
    );
}

/// L-2689, CON-020, BIZ-017: retry after a hold with the same keys. No provider
/// calls during the hold or after a successful send, and no early job cards.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn account_notices_release_the_only_connection_while_sending(pool: PgPool) {
    use askhava_core::api::Ran;
    let mut db = pool.acquire().await.expect("fixture");
    let b = signed_up_with_code(&pool, &mut db).await;
    record_match(&mut db, b, Some(true), None, at(1))
        .await
        .expect("match");
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(2))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("single slot");
    let clock = Arc::new(ManualClock::new(at(2)));
    let m = Arc::new(AccountMailer {
        secret: SecretString::from("fake-id-secret-for-tests-only-0123456789"),
        postal: (
            "PO Box 100, Faketown, AZ 00000".to_owned(),
            MailboxKind::PoBox,
        ),
        limit: DailyLimit::new(1000, 80).expect("limit"),
        directory: FakeDirectory { digits: "0142" },
        provider: ProbeMail {
            pool: one.clone(),
            inner: FakeMail::default(),
            keys: Mutex::default(),
        },
        clock: clock.clone(),
    });
    *m.provider.inner.limited.lock().expect("limited") = true;
    both_notices(&one, &m, b, Ran::WaitUntil(at(3))).await;
    *m.provider.inner.limited.lock().expect("limited") = false;
    both_notices(&one, &m, b, Ran::WaitUntil(at(3))).await;
    assert!(!may_get_cards(&mut db, b).await.expect("gate"));
    clock.set(at(3));
    both_notices(&one, &m, b, Ran::Done).await;
    both_notices(&one, &m, b, Ran::Done).await;
    assert!(may_get_cards(&mut db, b).await.expect("gate"));
    let keys = m.provider.keys.lock().expect("keys");
    assert_eq!(keys.len(), 4);
    assert_ne!(keys[0], keys[1]);
    assert_eq!(keys[..2], keys[2..]);
    assert_eq!(m.provider.inner.sent.lock().expect("sent").len(), 2);
}
