//! PICK-046's "couldn't take it" notice goes by email when the homeowner can't be texted (T446;
//! PICK-046, CON-028, CON-021, PRIV-004; D-3579, D-3880).
//!
//! A homeowner texts in (consent text and record) and a plumbing job walks to Quotes ready with
//! quotes from named businesses; `intake::api::job_text_step` then runs the `pick_lapsed` event
//! for the first business, with keys that carry the footer postal line. An opted-out number with
//! an email on file gets one email and no text, a rerun stores nothing more, no email on file gets
//! nothing, and a textable number gets the text and no email. No consent record or a number
//! that fails the area-code check gets the email too, a Spanish request gets it in Spanish, and
//! keys without the postal line send nothing and still end the step. Every number (555-01xx),
//! address, name, ID and word is fake.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::{IdSecret, brand};
use laftly_intake::api::rules::{Inbound, Settings as IntakeSettings};
use laftly_intake::api::{
    JobStart, JobText, JobTextKeys, JobTextSkip, JobTextStep, Opened, PICK_LAPSED_EMAIL, TextIn,
    begin_job, job_text_step, receive_text,
};
use laftly_jobs::api::{JobStatus, current, move_to, record_job_facts};
use laftly_messaging::api::{
    MailboxKind, PostalAddress, RevokeChannel, SpanishRecords, spanish_template_versions, suppress,
    turn_spanish_on,
};
use laftly_ops::api::Actor;
use laftly_picks::api::PICK_LAPSED_TEMPLATE;
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const ID_SECRET: &str = "test-only-id-secret-for-t446-not-a-real-key";
const PHONE: &str = "+19285550146";
/// Area code 999 is in no area-code table (QH-003): never textable.
const NO_AREA_PHONE: &str = "+19995550146";
const EMAIL: &str = "sample.homeowner@example.invalid";
/// 10:00 a.m. Arizona.
const DAY: &str = "2026-11-02T17:00:00Z";
const NAMES: [&str; 3] = [
    "Sample Drain Co A",
    "Sample Drain Co B",
    "Sample Drain Co C",
];
const PICK: Uuid = Uuid::from_u128(0x446_0001);

fn ts(s: &str) -> Timestamp {
    s.parse().expect("instant")
}

fn business(n: usize) -> Uuid {
    Uuid::from_u128(0x446_1000 + u128::try_from(n).expect("small"))
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x46), &key(0x64), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from(ID_SECRET.to_owned())
}

/// The step's keys without the footer postal line.
fn keys_without_postal() -> JobTextKeys {
    let link = IdSecret::new(1, secret()).expect("link key");
    JobTextKeys::new(link, secret(), vault())
}

fn keys() -> JobTextKeys {
    let postal = PostalAddress::new("PO Box 0146, Sample City, AZ 86400", MailboxKind::PoBox);
    keys_without_postal().with_postal(postal.expect("postal"))
}

/// The homeowner who texts in: her number, whether an email is on file, and her request's words
/// (Spanish when `spanish`).
struct Her {
    phone: &'static str,
    email: bool,
    spanish: bool,
}

impl Her {
    const fn english(email: bool) -> Self {
        Self {
            phone: PHONE,
            email,
            spanish: false,
        }
    }
}

/// `count` named businesses, each with a confirmed quote on `job`, in arrival order.
async fn quoted(db: &mut PgConnection, job: Uuid, count: usize, at: Timestamp) {
    for (i, name) in NAMES.iter().take(count).enumerate() {
        let id = business(i + 1);
        sqlx::query(
            "INSERT INTO businesses.business (id, status, created_at, status_changed_at) \
             VALUES ($1, 'active', now(), now())",
        )
        .bind(id)
        .execute(&mut *db)
        .await
        .expect("business");
        sqlx::query(
            "INSERT INTO businesses.business_name (business_id, business_name, changed_at) \
             VALUES ($1, $2, now())",
        )
        .bind(id)
        .bind(*name)
        .execute(&mut *db)
        .await
        .expect("name");
        let received = at + SignedDuration::from_mins(i64::try_from(i).expect("small"));
        sqlx::query(
            "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, \
             confirm_on_site, notes, original, ai_read, confirmed, received_at) \
             VALUES ($1, $2, 'firm', 19000, false, '', 'Sample wording', false, true, $3)",
        )
        .bind(job)
        .bind(id)
        .bind(received.to_sqlx())
        .execute(&mut *db)
        .await
        .expect("quote");
    }
}

/// Stores `job`'s facts and walks it from Intake to Quotes ready with `count` quotes.
async fn walk_to_quotes_ready(db: &mut PgConnection, job: Uuid, count: usize, at: Timestamp) {
    let types = ["drain cleaning".to_owned()];
    record_job_facts(db, job, "plumbing_repair", &types)
        .await
        .expect("job facts");
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, at, Actor::System).await;
        assert!(moved.expect("move").applied().is_some(), "{step:?}");
    }
    quoted(db, job, count, at).await;
}

/// A homeowner (with an email when `email`) texts in and her job walks to Quotes ready with
/// `count` quotes; returns the `pick_lapsed` event for business 1's ended pick.
async fn lapsed_event(db: &mut PgConnection, email: bool, count: usize) -> JobText {
    request_event(db, &Her::english(email), count, false).await
}

/// The vault contact for `her`, with her number and, when she has one, her email.
async fn her_contact(db: &mut PgConnection, her: &Her) -> Uuid {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(her.phone.to_owned())),
        email: her.email.then(|| SecretString::from(EMAIL.to_owned())),
        address: None,
        onsite_contact: None,
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// [`lapsed_event`] for the homeowner `her`.
async fn request_event(db: &mut PgConnection, her: &Her, count: usize, emergency: bool) -> JobText {
    let at = ts(DAY);
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    let contact = her_contact(db, her).await;
    let words = if her.spanish {
        "el desagüe de mi cocina está tapado"
    } else {
        "my kitchen drain is backing up"
    };
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency,
        ai_spanish: Some(her.spanish),
    };
    let settings = IntakeSettings {
        spanish_conversations_on: her.spanish,
        ..IntakeSettings::default()
    };
    let msg = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound,
        received_at: at,
    };
    let handled = receive_text(db, &secret(), &msg, settings).await;
    let conversation = handled.expect("open").conversation.expect("request");
    let start = JobStart {
        conversation,
        words,
        emergency,
        trade: "plumbing",
        at,
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    walk_to_quotes_ready(db, job, count, at).await;
    let version = current(db, job).await.expect("job").version;
    JobText {
        job,
        version,
        template: PICK_LAPSED_TEMPLATE,
        values: json!({"job": job, "pick": PICK, "business": business(1)}),
    }
}

async fn opt_out(db: &mut PgConnection) {
    let channel = (RevokeChannel::Portal, "portal");
    suppress(db, &vault(), PHONE, channel, ts(DAY))
        .await
        .expect("suppress");
}

async fn step(db: &mut PgConnection, text: &JobText) -> JobTextStep {
    job_text_step(db, &keys(), text, ts(DAY))
        .await
        .expect("step")
}

/// The stored PICK-046 emails' subjects and plain parts.
async fn emails(db: &mut PgConnection) -> Vec<(String, String)> {
    sqlx::query_as("SELECT subject, plain FROM messaging.email_outbox WHERE template_id = $1")
        .bind(PICK_LAPSED_EMAIL)
        .fetch_all(db)
        .await
        .expect("emails")
}

async fn texts(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE template_id = $1")
        .bind(PICK_LAPSED_TEMPLATE)
        .fetch_one(db)
        .await
        .expect("texts")
}

/// `body` with each quote-page token (`/q/` and 64 hex characters, `link_token`) cut down to
/// `/q/`, and the number cut, so PICK-046's no-amount check never trips on the random token
/// (D-4196).
fn without_link_tokens(body: &str) -> (String, usize) {
    let (mut out, mut cuts, mut rest) = (String::new(), 0, body);
    while let Some(at) = rest.find("/q/") {
        let (head, tail) = rest.split_at(at + 3);
        out.push_str(head);
        rest = match tail.get(..64) {
            Some(token) if token.bytes().all(|b| b.is_ascii_hexdigit()) => {
                cuts += 1;
                &tail[64..]
            }
            _ => tail,
        };
    }
    out.push_str(rest);
    (out, cuts)
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_opted_out_with_an_email_gets_one_email_and_no_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = lapsed_event(&mut db, true, 3).await;
    opt_out(&mut db).await;
    let got = step(&mut db, &text).await;
    assert_eq!(got, JobTextStep::Skipped(JobTextSkip::OptedOut));
    assert_eq!(texts(&mut db).await, 0, "no text after an opt-out");
    let stored = emails(&mut db).await;
    assert_eq!(stored.len(), 1, "one email");
    let (subject, plain) = &stored[0];
    let short = brand().short_name();
    assert_eq!(
        subject,
        &format!("{short}: {} couldn't take it this time", NAMES[0])
    );
    let link = format!("https://{}/q/", brand().domain());
    assert!(
        plain.starts_with(&format!(
            "{} couldn't take it this time. You still have other quotes. \
             You can pick another one on your quote page: {link}",
            NAMES[0]
        )),
        "{plain}"
    );
    for other in &NAMES[1..] {
        assert!(!plain.contains(other), "no other business: {plain}");
    }
    let (words, cuts) = without_link_tokens(plain);
    assert_eq!(cuts, 1, "one quote-page token: {plain}");
    assert!(!words.contains("190") && !words.contains('$'), "no amount");
    assert!(
        !plain.contains(PHONE) && !plain.contains(EMAIL),
        "no contact"
    );
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_with_no_other_quote_the_email_says_we_will_email_you(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = lapsed_event(&mut db, true, 1).await;
    opt_out(&mut db).await;
    step(&mut db, &text).await;
    let stored = emails(&mut db).await;
    assert_eq!(stored.len(), 1, "one email");
    let want = format!(
        "{} couldn't take it this time. We'll email you when another quote comes in. \
         If it can't wait, it's fine to call a company you know.\n",
        NAMES[0]
    );
    assert!(stored[0].1.starts_with(&want), "{}", stored[0].1);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_no_email_on_file_gets_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = lapsed_event(&mut db, false, 3).await;
    opt_out(&mut db).await;
    let got = step(&mut db, &text).await;
    assert_eq!(got, JobTextStep::Skipped(JobTextSkip::OptedOut));
    assert_eq!(texts(&mut db).await, 0, "no text");
    assert!(emails(&mut db).await.is_empty(), "no email");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_a_rerun_stores_one_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = lapsed_event(&mut db, true, 3).await;
    opt_out(&mut db).await;
    step(&mut db, &text).await;
    step(&mut db, &text).await;
    assert_eq!(emails(&mut db).await.len(), 1, "one email after a rerun");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_a_textable_homeowner_gets_the_text_and_no_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = lapsed_event(&mut db, true, 3).await;
    let got = step(&mut db, &text).await;
    assert!(matches!(got, JobTextStep::Queued(_)), "{got:?}");
    assert_eq!(texts(&mut db).await, 1, "the text");
    assert!(emails(&mut db).await.is_empty(), "never both");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_no_consent_record_with_an_email_gets_one_email_and_no_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = lapsed_event(&mut db, true, 3).await;
    sqlx::query("DELETE FROM intake.consent_record")
        .execute(&mut *db)
        .await
        .expect("no consent record");
    let got = step(&mut db, &text).await;
    assert_eq!(got, JobTextStep::Skipped(JobTextSkip::NoConsent));
    assert_eq!(texts(&mut db).await, 0, "no text without consent");
    let stored = emails(&mut db).await;
    assert_eq!(stored.len(), 1, "one email");
    let want = format!(
        "{} couldn't take it this time. You still have other quotes.",
        NAMES[0]
    );
    assert!(stored[0].1.starts_with(&want), "{}", stored[0].1);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_a_number_failing_the_area_code_check_gets_one_email_and_no_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = Her {
        phone: NO_AREA_PHONE,
        email: true,
        spanish: false,
    };
    let text = request_event(&mut db, &her, 3, false).await;
    let got = step(&mut db, &text).await;
    assert_eq!(got, JobTextStep::Skipped(JobTextSkip::NotTextable));
    assert_eq!(texts(&mut db).await, 0, "no text to that number");
    let stored = emails(&mut db).await;
    assert_eq!(stored.len(), 1, "one email");
    assert!(!stored[0].1.contains(NO_AREA_PHONE), "no contact");
}

/// Turns the stored Spanish switch on with a fake review of every Spanish template (TXT-039).
async fn spanish_on(db: &mut PgConnection) {
    let records = SpanishRecords {
        reviewed_on: Some("2026-11-02".parse().expect("date")),
        reviewer: "FAKE-T940-REVIEWER".to_owned(),
        reviewed: spanish_template_versions().expect("versions"),
        note_on: Some("2026-11-03".parse().expect("date")),
        note_reference: "FAKE-T940-CAMPAIGN".to_owned(),
        sample: "FAKE-T940-SAMPLE Hola, recibimos su solicitud.".to_owned(),
    };
    let on = turn_spanish_on(db, Uuid::from_u128(0x940), &records, ts(DAY)).await;
    assert!(on.is_ok(), "switch on");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_a_spanish_request_gets_the_spanish_no_other_quote_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    spanish_on(&mut db).await;
    let her = Her {
        phone: PHONE,
        email: true,
        spanish: true,
    };
    let text = request_event(&mut db, &her, 1, false).await;
    opt_out(&mut db).await;
    step(&mut db, &text).await;
    let stored = emails(&mut db).await;
    assert_eq!(stored.len(), 1, "one email");
    let (subject, plain) = &stored[0];
    let short = brand().es().short_name();
    assert_eq!(
        subject,
        &format!("{short}: {} no pudo tomarlo esta vez", NAMES[0])
    );
    let want = format!(
        "{} no pudo tomarlo esta vez. Le avisaremos por correo cuando llegue otra cotización. \
         Si no puede esperar, puede llamar a una compañía que conozca.\n",
        NAMES[0]
    );
    assert!(plain.starts_with(&want), "{plain}");
    for english in ["couldn't", "email you", "texto"] {
        assert!(!plain.contains(english), "{english}: {plain}");
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_046_without_the_postal_line_sends_nothing_and_the_step_ends(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = lapsed_event(&mut db, true, 3).await;
    opt_out(&mut db).await;
    let got = job_text_step(&mut db, &keys_without_postal(), &text, ts(DAY)).await;
    assert_eq!(
        got.expect("the step ends Ok"),
        JobTextStep::Skipped(JobTextSkip::OptedOut)
    );
    assert_eq!(texts(&mut db).await, 0, "no text");
    assert!(
        emails(&mut db).await.is_empty(),
        "no email without the postal line"
    );
}

/// JOB-025: an ordinary closure includes the request number. Only a closure
/// caused by a failed pick also carries its pick and business for PICK-046.
async fn closure(db: &mut PgConnection, failed_pick: bool) -> JobText {
    closure_for(db, failed_pick, false).await
}

async fn closure_for(db: &mut PgConnection, failed_pick: bool, emergency: bool) -> JobText {
    let job = request_event(db, &Her::english(true), 1, emergency)
        .await
        .job;
    let at = ts(DAY);
    let marked = laftly_quotes::api::mark_unavailable(db, (job, business(1)), at).await;
    assert!(marked.expect("mark unavailable").applied().is_some());
    let closed = if failed_pick {
        laftly_jobs::api::close_after_lapse(db, job, (PICK, business(1)), at).await
    } else {
        let windows = laftly_jobs::api::rules::Windows {
            sent: 1,
            quoted: 1,
            choosable: 0,
        };
        laftly_jobs::api::all_windows_ended(db, job, windows, at).await
    };
    assert!(closed.expect("close").applied().is_some());
    assert_eq!(current(db, job).await.expect("job").status.code(), "closed");
    let payload: serde_json::Value = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = $1 AND payload->>'job' = $2 \
         AND payload->>'template' = 'closed_no_quote_left'",
    )
    .bind(laftly_jobs::api::TEXT_KIND)
    .bind(job.to_string())
    .fetch_one(&mut *db)
    .await
    .expect("closing event");
    laftly_intake::api::parse_job_text(&payload).expect("valid closure payload")
}

/// No text may go without consent, whether it announces a closure or a lapse.
async fn without_consent(db: &mut PgConnection, text: &JobText) {
    sqlx::query("DELETE FROM intake.consent_record")
        .execute(&mut *db)
        .await
        .expect("remove consent");
    let got = step(db, text).await;
    assert_eq!(got, JobTextStep::Skipped(JobTextSkip::NoConsent));
}

async fn closure_texts(db: &mut PgConnection) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT body FROM messaging.outbox WHERE template_id IN ('closed_no_quote_left', 'pick_lapsed')",
    )
    .fetch_all(db)
    .await
    .expect("closure or lapse texts")
}

/// PICK-046: retrying the failed-pick closure must not promise later quotes or duplicate mail.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_pick_closure_without_consent_emails_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = closure(&mut db, true).await;
    without_consent(&mut db, &text).await;
    assert_eq!(emails(&mut db).await.len(), 1);
    step(&mut db, &text).await;
    assert!(closure_texts(&mut db).await.is_empty());
    let stored = emails(&mut db).await;
    assert_eq!(stored.len(), 1);
    let (subject, body) = &stored[0];
    let short = brand().short_name();
    assert_eq!(
        subject,
        &format!("{short}: {} couldn't take it this time", NAMES[0])
    );
    let opening = format!(
        "{} couldn't take it this time. Your request is closed because no quotes are still available.",
        NAMES[0]
    );
    assert!(body.starts_with(&opening), "{body}");
    assert!(
        !body.contains("/q/") && !body.contains("We'll email you"),
        "{body}"
    );
}

/// JOB-025: a textable homeowner gets the numbered closure once, without a fallback email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_pick_closure_with_consent_texts_only(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = closure(&mut db, true).await;
    let got = step(&mut db, &text).await;
    assert!(matches!(got, JobTextStep::Queued(_)), "{got:?}");
    let sent = closure_texts(&mut db).await;
    assert_eq!(sent.len(), 1);
    let expected = format!(
        "Request {} is closed because none of its quotes are still available.",
        text.values["job"]
    );
    assert!(sent[0].contains(&expected), "{sent:?}");
    assert!(emails(&mut db).await.is_empty());
}

/// JOB-025 alone does not authorize a transactional PICK-046 email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn ordinary_closure_without_consent_has_no_pick_fallback(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let text = closure(&mut db, false).await;
    without_consent(&mut db, &text).await;
    assert!(closure_texts(&mut db).await.is_empty());
    assert!(emails(&mut db).await.is_empty());
}

/// QH-004: a last-pick failure still carries PICK-046's emergency exception.
async fn night_delivery(pool: PgPool, failed: bool, emergency: bool) {
    let mut db = pool.acquire().await.expect("db");
    let night = ts("2026-11-03T05:00:00Z");
    let text = closure_for(&mut db, failed, emergency).await;
    let outcome = job_text_step(&mut db, &keys(), &text, night)
        .await
        .expect("delivery");
    if failed && emergency {
        assert!(matches!(outcome, JobTextStep::Queued(_)), "{outcome:?}");
        assert_eq!(closure_texts(&mut db).await.len(), 1);
    } else {
        assert!(matches!(outcome, JobTextStep::Held(_)), "{outcome:?}");
        assert!(closure_texts(&mut db).await.is_empty());
    }
    assert!(emails(&mut db).await.is_empty());
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn emergency_pick_closure_goes_at_night(pool: PgPool) {
    night_delivery(pool, true, true).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn ordinary_closure_of_emergency_job_waits_until_morning(pool: PgPool) {
    night_delivery(pool, false, true).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn non_emergency_pick_closure_waits_until_morning(pool: PgPool) {
    night_delivery(pool, true, false).await;
}
