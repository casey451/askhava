//! Help requests and the owner's HELP notification (T151; TD-OPS-11, TD-OPS-20, TD-OPS-22,
//! TD-PRIV-11; OPS-036, PRIV-026, PRIV-030, CON-034). Fake data only: 555 numbers, example.com
//! addresses, a made-up street.

use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use askhava_core::api::{Claimed, Environment, ManualClock, brand};
use askhava_intake::api::rules::Settings as IntakeSettings;
use askhava_intake::api::{
    CHARGE_QUESTION, business_help, help_answered, help_follow_up, note_help, receive_help_email,
    run_help_request_opened,
};
use askhava_messaging::api::{
    DailyLimit, HELP_NOTICE_KIND, HELP_PAGE_PATH, HelpNotice, HelpSender, MailboxKind, help_lines,
    run_help_notice, sender_add,
};
use askhava_ops::api::{
    HelpOpened, add_owner_reply, help_request, open_help_requests, set_help_closed,
};
use askhava_portals::api::{ChargeAsked, HELP_REQUEST_KIND, ask_about_charge};
use askhava_privacy::api::{
    CommonWords, EmailContext, InboundWords, Known, NameMemory, ScrubbedText, SignedDelivery,
    Vault, cut_problem_words, read_inbound_email, scrub,
};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use serde_json::Value;
use sha1::Sha1;
use sha2::Sha256;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

/// The route under test, compiled into this test crate.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

use inbound_text::{INBOUND_PATH, Webhooks, routes};

const SENTINEL: &str =
    "why was I charged? call 928-555-0142 or fake.person@example.com, 123 Fake Street";
const LEAKS: [&str; 4] = ["555", "example.com", "Fake Street", "0142"];
/// Names from the WORD-021 scan's kind: none may reach a notification (TD-WORD-04, D-493).
const NAMES: [&str; 3] = ["Casey", "Pat", "Hava "];

type Sent = Arc<Mutex<Vec<(String, String, String)>>>;

/// The fake provider: records each email it took.
struct FakeMail {
    sent: Sent,
}

impl EmailAdapter for FakeMail {
    async fn send_email(&self, _: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        let mut sent = self.sent.lock().expect("lock");
        sent.push((e.to.to_owned(), e.subject.to_owned(), e.text.to_owned()));
        Ok(format!("re_{:08}", sent.len()))
    }
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

fn sender() -> (HelpSender<FakeMail>, Sent) {
    let sent = Sent::default();
    let fake = FakeMail {
        sent: Arc::clone(&sent),
    };
    let mail = HelpSender::new(
        (
            SecretString::from("fake-id-secret-for-tests-only-0123456789"),
            fake,
        ),
        ("PO Box 100, Faketown, AZ 00000", MailboxKind::PoBox),
        DailyLimit::new(1000, 80).expect("limit"),
        SecretString::from("alerts@example.test"),
    );
    (mail.expect("sender"), sent)
}

/// Arizona `hh:mm` on Nov 10, 2026 (UTC-7).
fn az(hour: i64, minute: i64) -> Timestamp {
    let midnight: Timestamp = "2026-11-10T07:00:00Z".parse().expect("time");
    midnight + SignedDuration::from_mins(hour * 60 + minute)
}

fn words(text: &str) -> ScrubbedText {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(text, &known, &mut NameMemory::default())
}

async fn notices(db: &mut PgConnection) -> Vec<Value> {
    sqlx::query_scalar::<_, Value>("SELECT payload FROM core.task WHERE kind = $1 ORDER BY id")
        .bind(HELP_NOTICE_KIND)
        .fetch_all(db)
        .await
        .expect("tasks")
}

async fn send_all(pool: &PgPool, mail: &HelpSender<FakeMail>, at: Timestamp) {
    let mut conn = pool.acquire().await.expect("conn");
    for payload in notices(&mut conn).await {
        let task = Claimed {
            id: 1,
            kind: HELP_NOTICE_KIND.to_owned(),
            payload,
            attempts: 1,
        };
        run_help_notice(pool, Some(mail), &task, at)
            .await
            .expect("sent");
    }
}

/// The email text without its one owner link (`{HELP_PAGE_PATH}{request}`): the request is a
/// random UUID whose hex can hold "555" by chance. Exactly one cut, so a link that changes shape
/// fails the test.
fn cut_owner_link(text: &str, request: Uuid) -> String {
    let link = format!("{HELP_PAGE_PATH}{request}");
    assert_eq!(text.matches(&link).count(), 1, "one owner link");
    text.replacen(&link, "", 1)
}

/// The first `LEAKS` or `NAMES` item found in the text (link cut) or the whole subject.
fn first_leak(rest: &str, subject: &str) -> Option<&'static str> {
    LEAKS
        .iter()
        .chain(&NAMES)
        .find(|leak| rest.contains(**leak) || subject.contains(**leak))
        .copied()
}

/// TD-OPS-20: a link UUID holding "555" and "0142" passes the scan, while a partial number
/// outside the link is still caught.
#[test]
fn td_ops_20_leak_scan_ignores_only_the_link() {
    let request = Uuid::from_u128(0x0555_0142_0000_4000_8000_0000_0000_0555);
    let text = format!("Reply by 2:10 AM\nhttps://laftly.test{HELP_PAGE_PATH}{request}");
    let rest = cut_owner_link(&text, request);
    assert_eq!(first_leak(&rest, "Laftly HELP: business B-1"), None);
    let leaky = format!("call 928-555-0142\n{text}");
    let rest = cut_owner_link(&leaky, request);
    assert_eq!(first_leak(&rest, "Laftly HELP: business B-1"), Some("555"));
}

/// TD-OPS-11, TD-OPS-20: a business's "why was I charged?" at 02:10 is one email to the alert
/// address at once, with the subject, a reply-by time, one owner link and no phone, email, street
/// or personal name; nothing is texted.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_td_ops_20_one_scrubbed_email_at_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let (business, inbox) = (Uuid::from_u128(0xb1), Uuid::from_u128(0x1b1));
    let opened = business_help(&mut db, (inbox, business), &words(SENTINEL), az(2, 10)).await;
    let HelpOpened::Opened {
        request,
        notify: true,
    } = opened.expect("opened")
    else {
        panic!("not notified at once");
    };
    let (mail, sent) = sender();
    send_all(&pool, &mail, az(2, 10)).await;
    send_all(&pool, &mail, az(2, 11)).await;
    let emails = sent.lock().expect("lock").clone();
    assert_eq!(emails.len(), 1);
    let (to, subject, text) = &emails[0];
    assert_eq!(to, "alerts@example.test");
    let start = format!("{} HELP: business B-", brand().short_name());
    assert!(subject.starts_with(&start) && subject.contains(", reply by Nov 12, 2:10 AM"));
    assert!(text.contains(&format!("{HELP_PAGE_PATH}{request}")));
    assert!(text.contains("why was I charged?"));
    let rest = cut_owner_link(text, request);
    assert_eq!(first_leak(&rest, subject), None, "leaked");
    let texts: i64 = sqlx::query_scalar("SELECT count(*) FROM messaging.outbox")
        .fetch_one(&mut *db)
        .await
        .expect("outbox");
    assert_eq!(texts, 0, "a HELP notification is never a text");
}

/// TD-OPS-11: 02:50 joins the 02:10 request with no new email; 03:11 is a new one.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_joins_within_the_hour_and_opens_after(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let business = Uuid::from_u128(0xb2);
    let mut seen = Vec::new();
    for (n, at) in [(1, az(2, 10)), (2, az(2, 50)), (3, az(3, 11))] {
        let said = words("cargo incorrecto");
        let opened = business_help(&mut db, (Uuid::from_u128(n), business), &said, at);
        seen.push(opened.await.expect("help"));
    }
    assert_eq!(seen[1], HelpOpened::Joined(seen[0].request()));
    assert!(matches!(seen[2], HelpOpened::Opened { notify: true, .. }));
    assert_ne!(seen[2].request(), seen[0].request());
    assert_eq!(notices(&mut db).await.len(), 2);
}

/// TD-OPS-11: the 11th notification of a day waits for the 9:00 push.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_the_eleventh_of_a_day_waits_for_the_push(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let mut last = None;
    for n in 1..=11 {
        let who = (Uuid::from_u128(0x100 + n), Uuid::from_u128(0x200 + n));
        let at = az(2, i64::try_from(n).expect("n"));
        last = Some(
            business_help(&mut db, who, &words("why was I charged?"), at)
                .await
                .expect("help"),
        );
    }
    let Some(HelpOpened::Opened {
        request,
        notify: false,
    }) = last
    else {
        panic!("the 11th was notified");
    };
    assert_eq!(notices(&mut db).await.len(), 10);
    let show_from: Timestamp = sqlx::query_scalar::<_, jiff_sqlx::Timestamp>(
        "SELECT show_from FROM ops.push_item WHERE subject_id = $1 AND done_at IS NULL",
    )
    .bind(request)
    .fetch_one(&mut *db)
    .await
    .expect("push item")
    .to_jiff();
    assert!(show_from <= az(9, 0), "listed by the 9:00 push");
}

/// TD-OPS-22: open requests list with their due dates for the digest; a request still open at
/// its due time is in the push; the owner's reply, close and reopen keep references only.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_22_open_requests_with_due_dates(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let at = az(10, 0);
    let said = words("why was I charged?");
    let ids = (Uuid::from_u128(7), Uuid::from_u128(0xb7));
    let opened = business_help(&mut db, ids, &said, at);
    let request = opened.await.expect("help").request();
    let due = at + SignedDuration::from_hours(48);
    assert_eq!(
        open_help_requests(&mut db).await.expect("open"),
        vec![(request, due)]
    );
    let show_from = sqlx::query_scalar::<_, jiff_sqlx::Timestamp>(
        "SELECT show_from FROM ops.push_item WHERE subject_id = $1",
    )
    .bind(request)
    .fetch_one(&mut *db)
    .await
    .expect("push item");
    assert_eq!(
        show_from.to_jiff(),
        due - SignedDuration::from_hours(24),
        "still open at its due time, it is in the next push"
    );
    add_owner_reply(
        &mut db,
        request,
        Uuid::from_u128(8),
        at + SignedDuration::from_mins(5),
    )
    .await
    .expect("reply");
    let row = help_request(&mut db, request)
        .await
        .expect("read")
        .expect("row");
    assert_eq!(row.messages.len(), 2);
    assert!(row.messages[1].1 && row.messages[0].0 == Uuid::from_u128(7));
    assert!(
        set_help_closed(&mut db, request, (true, at))
            .await
            .expect("close")
    );
    assert!(open_help_requests(&mut db).await.expect("open").is_empty());
    assert!(
        set_help_closed(&mut db, request, (false, at))
            .await
            .expect("reopen")
    );
    assert!(
        !set_help_closed(&mut db, request, (false, at))
            .await
            .expect("again")
    );
}

async fn seed_job(db: &mut PgConnection, contact: Uuid, job: Uuid) {
    let (home, conv, property) = (
        Uuid::from_u128(0xa1),
        Uuid::from_u128(0xa2),
        Uuid::from_u128(0xa3),
    );
    let kind = format!("job.plumbing.{}", &property.simple().to_string()[..12]);
    let statements = [
        "INSERT INTO jobs.job (id, status, created_at, status_at, timer_from) VALUES ($1, 'quotes_ready', $6, $6, $6)",
        "INSERT INTO jobs.job_number (number, job_id, issued_at) VALUES (1209, $1, $6)",
        "INSERT INTO intake.homeowner (id, contact_id, created_at) VALUES ($2, $3, $6)",
        "INSERT INTO intake.conversation (id, homeowner_id, language, first_inbox_id, consent_template, consent_sent_at, opened_at) VALUES ($4, $2, 'en', $1, 'consent', $6, $6)",
        "INSERT INTO intake.property (id, homeowner_id, contact_id, town, created_at) VALUES ($5, $2, $3, 'lake_havasu_city', $6)",
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) VALUES ($4, $7, replace($1::text, '-', ''), $6)",
    ];
    for sql in statements {
        sqlx::query(sql)
            .bind(job)
            .bind(home)
            .bind(contact)
            .bind(conv)
            .bind(property)
            .bind(jiff_sqlx::Timestamp::from(az(1, 0)))
            .bind(&kind)
            .execute(&mut *db)
            .await
            .expect(sql);
    }
}

/// TD-OPS-11, CON-034: HELP only records its time; her follow-up opens the request with her
/// job's number, status, trade and town and the message scrubbed.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_a_homeowner_follow_up_after_help(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let (contact, job) = (Uuid::from_u128(0xc1), Uuid::from_u128(0xd1));
    seed_job(&mut db, contact, job).await;
    note_help(&mut db, contact, az(2, 0)).await.expect("noted");
    assert!(
        notices(&mut db).await.is_empty(),
        "HELP alone notifies nobody"
    );
    assert!(
        help_answered(&mut db, contact, az(2, 10))
            .await
            .expect("read")
    );
    assert!(
        !help_answered(&mut db, contact, az(2, 0) + SignedDuration::from_hours(25))
            .await
            .expect("read")
    );
    let text = "the sink is still leaking, text me at 928-555-0142";
    help_follow_up(
        &mut db,
        (Uuid::from_u128(0xe1), contact),
        &words(text),
        az(2, 10),
    )
    .await
    .expect("help");
    let payload = notices(&mut db).await.pop().expect("one notice");
    let notice: HelpNotice = serde_json::from_value(payload).expect("notice");
    assert_eq!(
        (notice.asker.as_str(), notice.number.as_str()),
        ("homeowner", "1209")
    );
    assert_eq!(notice.status.as_deref(), Some("quotes_ready"));
    assert_eq!(notice.trade.as_deref(), Some("plumbing"));
    assert_eq!(notice.town.as_deref(), Some("lake_havasu_city"));
    assert!(
        help_lines(&notice)
            .1
            .iter()
            .any(|line| line == "Quotes: none yet")
    );
    assert!(notice.message.contains("leaking") && !notice.message.contains("555"));
}

async fn quote_notice(db: &mut PgConnection, contact: Uuid) -> String {
    help_follow_up(
        db,
        (Uuid::from_u128(0xe1), contact),
        &words("the sink is still leaking"),
        az(2, 10),
    )
    .await
    .expect("help");
    let payload = notices(db).await.pop().expect("notice");
    assert!(!payload.to_string().contains("Fake Plumber"));
    let notice: HelpNotice = serde_json::from_value(payload).expect("notice");
    help_lines(&notice)
        .1
        .into_iter()
        .find(|line| line.starts_with("Quotes:"))
        .expect("quotes")
}

/// OPS-036, PRIV-030: keep the first available number and amounts without business text.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_quotes_skip_closed_rows_and_omit_names(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let (contact, job) = (Uuid::from_u128(0xc1), Uuid::from_u128(0xd1));
    seed_job(&mut db, contact, job).await;
    sqlx::query(
        "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site, \
         notes, original, ai_read, confirmed, received_at, withdrawn_at, unavailable_at) VALUES \
         ($1, gen_random_uuid(), 'firm', 10000, false, '', '', false, true, now(), now(), NULL), \
         ($1, gen_random_uuid(), 'firm', 12000, false, '', '', false, true, now(), NULL, now())",
    )
    .bind(job)
    .execute(&mut *db)
    .await
    .expect("closed quotes");
    assert_eq!(
        askhava_quotes::api::help_quote_summary(&mut db, job)
            .await
            .expect("history"),
        "none available"
    );
    sqlx::query(
        "INSERT INTO quotes.quote (job_id, business_id, format, tier_names, tier_cents, \
         confirm_on_site, notes, original, ai_read, confirmed, received_at) VALUES \
         ($1, gen_random_uuid(), 'tiers', ARRAY['Fake Plumber', 'Fake Plus'], ARRAY[12500, 15000]::bigint[], \
          false, 'Fake Plumber', 'Fake Plumber', false, true, now())",
    ).bind(job).execute(&mut *db).await.expect("available quote");
    assert_eq!(
        quote_notice(&mut db, contact).await,
        "Quotes: 3. $125; $150."
    );
}

/// OPS-036: even a SQL error in the optional read must leave the HELP transaction usable.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_survives_quote_read_failure(pool: PgPool) {
    let mut tx = pool.begin().await.expect("inbound");
    let (contact, job) = (Uuid::from_u128(0xc1), Uuid::from_u128(0xd1));
    seed_job(&mut tx, contact, job).await;
    let mut gate = pool.begin().await.expect("gate");
    sqlx::query("LOCK TABLE quotes.quote IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *gate)
        .await
        .expect("hold quote reads");
    sqlx::query("SET LOCAL lock_timeout = '100ms'")
        .execute(&mut *tx)
        .await
        .expect("timeout");
    let line = quote_notice(&mut tx, contact).await;
    tx.commit().await.expect("commit help");
    gate.rollback().await.expect("release");
    assert_eq!(line, "Quotes: details unavailable");
}

/// TD-OPS-11: "Ask about a charge" from an action page opens one help request with one notice.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_ask_about_a_charge_opens_one_request(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let job = Uuid::from_u128(0xd2);
    seed_job(&mut db, Uuid::from_u128(0xc2), job).await;
    let asked = ChargeAsked {
        business: Uuid::from_u128(0xb9),
        charge: Uuid::from_u128(0xf9),
        job,
    };
    ask_about_charge(&mut db, asked, az(2, 10))
        .await
        .expect("asked");
    let payload: Value = sqlx::query_scalar("SELECT payload FROM core.task WHERE kind = $1")
        .bind(HELP_REQUEST_KIND)
        .fetch_one(&mut *db)
        .await
        .expect("event");
    sqlx::query("UPDATE jobs.job SET emergency = true WHERE id = $1")
        .bind(job)
        .execute(&mut *db)
        .await
        .expect("emergency");
    let task = Claimed {
        id: 1,
        kind: HELP_REQUEST_KIND.to_owned(),
        payload,
        attempts: 1,
    };
    run_help_request_opened(pool.clone(), task.clone(), az(2, 10))
        .await
        .expect("handled");
    let notice: HelpNotice =
        serde_json::from_value(notices(&mut db).await.pop().expect("notice")).expect("notice");
    assert_eq!(
        (notice.asker.as_str(), notice.number.as_str()),
        ("business", "1209")
    );
    assert_eq!(notice.message, CHARGE_QUESTION);
    assert!(notice.urgent);
    let due = az(2, 10) + SignedDuration::from_hours(24);
    assert_eq!(
        notice.due,
        due.as_second(),
        "an urgent job is due in 24 hours"
    );
    let open = open_help_requests(&mut db).await.expect("open");
    assert_eq!(open, vec![(notice.request, due)]);
    set_help_closed(&mut db, notice.request, (true, az(3, 0)))
        .await
        .expect("closed");
    run_help_request_opened(pool.clone(), task, az(5, 0))
        .await
        .expect("rerun");
    assert_eq!(
        notices(&mut db).await.len(),
        1,
        "JOB-006: a rerun sends nothing"
    );
    assert!(open_help_requests(&mut db).await.expect("open").is_empty());
    let row = help_request(&mut db, notice.request).await.expect("read");
    assert_eq!(row.expect("row").messages.len(), 1);
}

/// OPS-036: the daily limit counts by Arizona day: ten at 23:5x leave 00:01 notified.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_the_limit_resets_at_arizona_midnight(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let mut last = None;
    for (n, at) in (0..10)
        .map(|n| az(23, 50 + n))
        .chain([az(24, 1)])
        .enumerate()
    {
        let n = u128::try_from(n).expect("n");
        let who = (Uuid::from_u128(0x300 + n), Uuid::from_u128(0x400 + n));
        let said = words("why was I charged?");
        last = Some(business_help(&mut db, who, &said, at).await.expect("help"));
    }
    assert!(matches!(
        last,
        Some(HelpOpened::Opened { notify: true, .. })
    ));
    assert_eq!(notices(&mut db).await.len(), 11);
}

/// OPS-036, D-4278: a second message while the first request's transaction is open waits for
/// it, then joins it: two at once never open two requests for one asker.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_two_at_once_open_one_request(pool: PgPool) {
    let business = Uuid::from_u128(0xb5);
    let mut first = pool.begin().await.expect("tx");
    let said = words("why was I charged?");
    let opened = business_help(
        &mut first,
        (Uuid::from_u128(0x51), business),
        &said,
        az(2, 10),
    );
    let request = opened.await.expect("help").request();
    let pool2 = pool.clone();
    let second = tokio::spawn(async move {
        let mut tx = pool2.begin().await.expect("tx");
        let said = words("cargo incorrecto");
        let ids = (Uuid::from_u128(0x52), business);
        let opened = business_help(&mut tx, ids, &said, az(2, 11)).await;
        tx.commit().await.expect("commit");
        opened
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!second.is_finished(), "the second waits for the lock");
    first.commit().await.expect("commit");
    let joined = second.await.expect("task").expect("help");
    assert_eq!(joined, HelpOpened::Joined(request));
}

fn signed_email(text: &str, dmarc: &str) -> askhava_privacy::api::InboundEmail {
    let key = b"fake-resend-signing-key";
    let secret = SecretString::from(format!("whsec_{}", STANDARD.encode(key)));
    let vkey = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid:5432/askhava");
    let vault = Vault::new(&vkey(0x31), &vkey(0x41), &url).expect("vault");
    let body = serde_json::to_vec(&serde_json::json!({"type": "email.received", "data": {
        "from": "fake.sender@example.com", "text": text,
        "auth": {"spf": "pass", "dkim": "pass", "dmarc": dmarc}}}))
    .expect("json");
    let now = Timestamp::now();
    let stamp = now.as_second().to_string();
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("key");
    mac.update(format!("msg_1.{stamp}.").as_bytes());
    mac.update(&body);
    let signature = format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()));
    let delivery = SignedDelivery {
        id: "msg_1",
        timestamp: &stamp,
        signature: &signature,
        body: &body,
    };
    let common = CommonWords::default();
    let words = InboundWords {
        emergency: &[],
        opt_out: &["stop"],
        help: &["help"],
        start: &["start"],
    };
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let ctx = EmailContext {
        secret: &secret,
        vault: &vault,
        words,
        known,
        now,
    };
    read_inbound_email(&delivery, &ctx, &mut NameMemory::default()).expect("read")
}

/// TD-PRIV-11: a signed help email's sentinel body is kept only in `privacy.message_body`
/// (never in an `ops` row) and is gone at day 31; a DMARC failure opens nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_priv_11_a_help_email_body_stays_in_privacy(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let at = Timestamp::now();
    let failing = signed_email("zq-sentinel-7f3a help", "fail");
    let failed = receive_help_email(&mut db, &failing, at);
    assert_eq!(failed.await.expect("read"), None);
    let email = signed_email("zq-sentinel-7f3a my sink leaks", "pass");
    let opened = receive_help_email(&mut db, &email, at)
        .await
        .expect("help")
        .expect("opened");
    let kept: Vec<String> = sqlx::query_scalar("SELECT words FROM privacy.message_body")
        .fetch_all(&mut *db)
        .await
        .expect("words");
    assert!(kept.len() == 1 && kept[0].contains("zq-sentinel-7f3a"));
    let ops: String = sqlx::query_scalar(
        "SELECT concat((SELECT string_agg(r::text, ' ') FROM ops.help_request r), \
         (SELECT string_agg(m::text, ' ') FROM ops.help_message m))",
    )
    .fetch_one(&mut *db)
    .await
    .expect("ops rows");
    assert!(ops.contains(&opened.request().to_string()) && !ops.contains("zq-sentinel"));
    let cut = cut_problem_words(&mut db, at + SignedDuration::from_hours(31 * 24)).await;
    assert_eq!(cut.expect("cut"), 1);
}

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";

fn hooks(pool: &PgPool) -> Arc<Webhooks> {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(az(2, 0))),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from("test-only-id-secret-not-a-real-key".to_owned()),
        vault: Vault::new(&key(0x53), &key(0x63), &url).expect("vault"),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    })
}

/// POSTs one inbound text, signed with the fake token, through the route; its status.
async fn text(h: &Arc<Webhooks>, n: u32, from: &str, said: &str) -> StatusCode {
    let sid = format!("SM{n:032}");
    let mut fields = [
        ("MessageSid", sid.as_str()),
        ("From", from),
        ("To", "+19285550100"),
        ("Body", said),
    ];
    let encode = |v: &str| -> String {
        v.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    let body: Vec<String> = fields
        .iter()
        .map(|(n, v)| format!("{n}={}", encode(v)))
        .collect();
    fields.sort_unstable();
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(TOKEN.as_bytes()).expect("key");
    mac.update(format!("{BASE}{INBOUND_PATH}").as_bytes());
    for (name, value) in fields {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let request = Request::post(INBOUND_PATH)
        .header(
            "X-Twilio-Signature",
            STANDARD.encode(mac.finalize().into_bytes()),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let answer = routes(Arc::clone(h)).oneshot(request).await;
    answer.expect("answer").status()
}

/// CON-034, OPS-036 through the route: HELP records its time and notifies nobody, and her
/// follow-up's notification names the HELP reply as the last text sent to her.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_route_help_records_its_time(pool: PgPool) {
    let h = hooks(&pool);
    assert_eq!(text(&h, 1, "+19285550161", "HELP").await, StatusCode::OK);
    let mut db = pool.acquire().await.expect("conn");
    let contact: Uuid = sqlx::query_scalar("SELECT contact_id FROM ops.help_keyword")
        .fetch_one(&mut *db)
        .await
        .expect("HELP time recorded");
    assert!(notices(&mut db).await.is_empty());
    let reply: String =
        sqlx::query_scalar("SELECT template_id FROM messaging.outbox WHERE recipient_id = $1")
            .bind(contact)
            .fetch_one(&mut *db)
            .await
            .expect("HELP reply queued");
    let said = words("still stuck");
    help_follow_up(&mut db, (Uuid::from_u128(0xe9), contact), &said, az(2, 5))
        .await
        .expect("help");
    let notice: HelpNotice =
        serde_json::from_value(notices(&mut db).await.pop().expect("notice")).expect("notice");
    assert_eq!(notice.last_text, Some(reply));
}

/// TD-OPS-11 through the route: a linked business's "cargo incorrecto" opens one request with
/// one notification.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_11_route_business_text_opens_one_request(pool: PgPool) {
    let h = hooks(&pool);
    let (business, phone) = (Uuid::from_u128(0xb8), "+19285550162");
    let mut db = pool.acquire().await.expect("conn");
    sender_add(&mut db, &h.vault, (business, Uuid::from_u128(0xb81)), phone)
        .await
        .expect("linked phone");
    assert_eq!(text(&h, 2, phone, "cargo incorrecto").await, StatusCode::OK);
    let asked: Vec<(String, Option<Uuid>)> =
        sqlx::query_as("SELECT asker, asker_id FROM ops.help_request")
            .fetch_all(&mut *db)
            .await
            .expect("requests");
    assert_eq!(asked, vec![("business".to_owned(), Some(business))]);
    assert_eq!(notices(&mut db).await.len(), 1);
}

/// L-0505, OPS-032, OPS-036: hold only the reminder write. The owner can
/// retry a failed close or reopen and get exactly one transition.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_ops_22_request_and_reminder_roll_back_together(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let at = az(10, 0);
    let ids = (Uuid::from_u128(7), Uuid::from_u128(0xb7));
    let request = business_help(&mut db, ids, &words("why was I charged?"), at)
        .await
        .expect("help")
        .request();
    sqlx::query("SET lock_timeout = '100ms'")
        .execute(&mut *db)
        .await
        .expect("timeout");
    for (close, before, after) in [(true, (1, 1), (1, 0)), (false, (1, 0), (2, 1))] {
        let mut lock = pool.begin().await.expect("lock connection");
        sqlx::query("LOCK TABLE ops.push_item IN SHARE MODE")
            .execute(&mut *lock)
            .await
            .expect("block push writes");
        assert!(matches!(
            set_help_closed(&mut db, request, (close, at)).await,
            Err(askhava_ops::api::OpsError::Database)
        ));
        lock.rollback().await.expect("unlock");
        assert_help_state(&mut db, request, !close, before).await;
        assert!(
            set_help_closed(&mut db, request, (close, at))
                .await
                .expect("retry")
        );
        assert!(
            !set_help_closed(&mut db, request, (close, at))
                .await
                .expect("repeat")
        );
        assert_help_state(&mut db, request, close, after).await;
    }
    // A caller's surrounding transaction still controls both changes.
    let mut outer = pool.begin().await.expect("outer");
    assert!(
        set_help_closed(&mut outer, request, (true, at))
            .await
            .expect("nested")
    );
    assert_help_state(&mut outer, request, true, (2, 0)).await;
    outer.rollback().await.expect("abort");
    assert_help_state(&mut db, request, false, (2, 1)).await;
}

async fn assert_help_state(db: &mut PgConnection, request: Uuid, closed: bool, counts: (i64, i64)) {
    let row = help_request(db, request)
        .await
        .expect("read")
        .expect("request");
    assert_eq!(row.closed_at.is_some(), closed);
    let items: (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE done_at IS NULL) FROM ops.push_item \
         WHERE kind = 'ops.help_request' AND subject_kind = kind AND subject_id = $1",
    )
    .bind(request)
    .fetch_one(db)
    .await
    .expect("reminders");
    assert_eq!(items, counts, "total and open reminders");
}

/// The provider waits for independent work on the worker's only slot before replying.
struct HelpProbe {
    first_status: u16,
    pool: PgPool,
    keys: Arc<Mutex<Vec<String>>>,
    accepted: FakeMail,
}

impl EmailAdapter for HelpProbe {
    async fn send_email(
        &self,
        key: &IdempotencyKey,
        email: &Email<'_>,
    ) -> Result<String, AdapterError> {
        let claims: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM messaging.email_outbox WHERE status = 'sending'",
        )
        .fetch_one(&self.pool)
        .await
        .expect("worker slot free during HELP delivery");
        assert_eq!(claims, 1);
        {
            let mut keys = self.keys.lock().expect("keys");
            keys.push(key.as_str().to_owned());
            if keys.len() == 1 {
                return Err(AdapterError::Vendor {
                    status: self.first_status,
                    code: None,
                });
            }
        }
        self.accepted.send_email(key, email).await
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// OPS-036, PRIV-030, D-7418, L-2158: hold the scrubbed request and retry with the same key.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_releases_the_only_connection_during_delivery(pool: PgPool) {
    use askhava_core::api::Ran;

    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(2))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("single slot");
    let mut db = one.acquire().await.expect("seed");
    let who = (Uuid::from_u128(0x1b1), Uuid::from_u128(0xb1));
    let request = business_help(&mut db, who, &words(SENTINEL), az(2, 10))
        .await
        .expect("help")
        .request();
    let task = Claimed {
        id: 1,
        kind: HELP_NOTICE_KIND.to_owned(),
        payload: notices(&mut db).await.pop().expect("notification"),
        attempts: 1,
    };
    drop(db);
    let keys = Arc::new(Mutex::new(Vec::new()));
    let sent = Sent::default();
    let probe = HelpProbe {
        first_status: 429,
        pool: one.clone(),
        keys: Arc::clone(&keys),
        accepted: FakeMail {
            sent: Arc::clone(&sent),
        },
    };
    let mail = HelpSender::new(
        (
            SecretString::from("fake-id-secret-for-tests-only-0123456789"),
            probe,
        ),
        ("PO Box 100, Faketown, AZ 00000", MailboxKind::PoBox),
        DailyLimit::new(1000, 80).expect("limit"),
        SecretString::from("alerts@example.test"),
    )
    .expect("sender");
    let run = |now| run_help_notice(&one, Some(&mail), &task, now);
    let until = az(2, 11);
    assert_eq!(run(az(2, 10)).await, Ok(Ran::WaitUntil(until)));
    assert_eq!(run(az(2, 10)).await, Ok(Ran::WaitUntil(until)));
    assert_eq!(keys.lock().expect("keys").len(), 1);
    assert_eq!(run(until).await, Ok(Ran::Done));
    assert_eq!(run(until).await, Ok(Ran::Done));
    let keys = keys.lock().expect("keys");
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0], keys[1]);
    let sent = sent.lock().expect("sent");
    assert_eq!(sent.len(), 1);
    let (_, subject, text) = &sent[0];
    assert_eq!(first_leak(&cut_owner_link(text, request), subject), None);
}

/// Queue newer, unrelated messages too, including a business recipient with the same UUID.
async fn queue_help_history_emails(db: &mut PgConnection, contact: Uuid) {
    sqlx::query(
        "INSERT INTO messaging.email_outbox
         (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids,
          class, subject, html, plain, not_before, queued_at)
         SELECT repeat(k, 64), template, recipient, kind, '{}', 'notice',
                'private', 'private', 'private', now(), timestamptz '2026-11-10 07:00Z' +
                CASE WHEN k = 'a' THEN interval '0' ELSE interval '3 hours' END FROM (VALUES
            ('a', 'first_email', $1::uuid, 'homeowner'),
            ('b', 'other_person', $2::uuid, 'homeowner'),
            ('c', 'staff', $1, 'business')) AS e(k, template, recipient, kind)",
    )
    .bind(contact)
    .bind(Uuid::from_u128(0xf102))
    .execute(db)
    .await
    .expect("emails");
}

async fn queue_help_history_texts(db: &mut PgConnection, contact: Uuid) {
    sqlx::query(
        "INSERT INTO messaging.outbox
         (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, body, created_at)
         VALUES (repeat('d', 64), 'later_text', $1, 'homeowner', '{}', 'private', '2026-11-10 07:00Z'),
                (repeat('e', 64), 'staff_text', $1, 'business', '{}', 'private', '2026-11-10 08:30Z')",
    )
    .bind(contact)
    .execute(db)
    .await
    .expect("text");
}

/// OPS-036, D-4276, L-2153: only template metadata for this contact reaches HELP.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn last_queued_template_across_text_and_email(pool: PgPool) {
    use askhava_messaging::api::last_text;
    use askhava_ops::api::Asker;

    let mut db = pool.acquire().await.expect("conn");
    let contact = Uuid::from_u128(0xf101);
    let who = Asker::Homeowner(contact);
    assert_eq!(last_text(&mut db, who).await.expect("empty"), None);
    queue_help_history_emails(&mut db, contact).await;
    assert_eq!(
        last_text(&mut db, who).await.expect("email").as_deref(),
        Some("first_email")
    );
    assert_eq!(
        last_text(&mut db, Asker::Business(contact))
            .await
            .expect("business"),
        None
    );
    queue_help_history_texts(&mut db, contact).await;
    assert_eq!(
        last_text(&mut db, who).await.expect("tie").as_deref(),
        Some("later_text")
    );
    sqlx::query("UPDATE messaging.outbox SET created_at = created_at + interval '5 minutes'")
        .execute(&mut *db)
        .await
        .expect("later text");
    assert_eq!(
        last_text(&mut db, who)
            .await
            .expect("newer text")
            .as_deref(),
        Some("later_text")
    );
    sqlx::query("UPDATE messaging.email_outbox SET queued_at = queued_at + interval '1 hour'")
        .execute(&mut *db)
        .await
        .expect("newer emails");
    assert_help_history(&mut db, contact).await;
}

async fn assert_help_history(db: &mut PgConnection, contact: Uuid) {
    help_follow_up(
        db,
        (Uuid::from_u128(0xf103), contact),
        &words("still stuck"),
        az(2, 5),
    )
    .await
    .expect("help");
    let payload = notices(db).await.pop().expect("notification");
    assert!(!payload.to_string().contains("private"));
    let notice: HelpNotice = serde_json::from_value(payload).expect("notice");
    assert_eq!(notice.last_text.as_deref(), Some("first_email"));
    assert!(
        help_lines(&notice)
            .1
            .iter()
            .any(|line| line == "Last text or email queued (template): first email")
    );
}

/// L-2156: one real HELP task and a local provider that refuses the first attempt.
async fn help_provider_result(pool: &PgPool, first_status: u16) {
    use askhava_core::api::Ran;

    let mut db = pool.acquire().await.expect("seed");
    let who = (Uuid::from_u128(0x1b1), Uuid::from_u128(0xb1));
    business_help(&mut db, who, &words(SENTINEL), az(2, 10))
        .await
        .expect("help");
    let task = Claimed {
        id: 1,
        kind: HELP_NOTICE_KIND.to_owned(),
        payload: notices(&mut db).await.pop().expect("notification"),
        attempts: 1,
    };
    drop(db);
    let keys = Arc::new(Mutex::new(Vec::new()));
    let probe = HelpProbe {
        first_status,
        pool: pool.clone(),
        keys: Arc::clone(&keys),
        accepted: FakeMail {
            sent: Sent::default(),
        },
    };
    let mail = HelpSender::new(
        (
            SecretString::from("fake-id-secret-for-tests-only-0123456789"),
            probe,
        ),
        ("PO Box 100, Faketown, AZ 00000", MailboxKind::PoBox),
        DailyLimit::new(1000, 80).expect("limit"),
        SecretString::from("alerts@example.test"),
    )
    .expect("sender");
    let run = |now| run_help_notice(pool, Some(&mail), &task, now);
    let first = run(az(2, 10)).await;
    let replay = run(az(2, 15)).await;
    assert_eq!(replay, Ok(Ran::Done));
    if first_status == 500 {
        assert!(first.is_err());
        assert_eq!(keys.lock().expect("calls").len(), 2);
        assert_help_delivery(pool, "sent", 0).await;
    } else {
        assert_eq!(first, Ok(Ran::Done));
        assert_eq!(keys.lock().expect("calls").len(), 1);
        assert_help_delivery(pool, "dropped", 1).await;
    }
}

async fn assert_help_delivery(pool: &PgPool, status: &str, alerts: i64) {
    use askhava_messaging::api::{HELP_EMAIL_TEMPLATE, REFUSED_ALERT};
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT e.status, (SELECT count(*) FROM ops.alert a WHERE a.kind = $1 AND a.subject_id = e.id)
         FROM messaging.email_outbox e WHERE e.template_id = $2",
    )
    .bind(REFUSED_ALERT)
    .bind(HELP_EMAIL_TEMPLATE)
    .fetch_all(pool)
    .await
    .expect("HELP delivery and refusal alerts");
    assert_eq!(rows, [(status.to_owned(), alerts)]);
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_provider_400_ends_the_task_even_on_replay(pool: PgPool) {
    help_provider_result(&pool, 400).await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_provider_422_ends_the_task_even_on_replay(pool: PgPool) {
    help_provider_result(&pool, 422).await;
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn help_provider_500_still_retries(pool: PgPool) {
    help_provider_result(&pool, 500).await;
}
