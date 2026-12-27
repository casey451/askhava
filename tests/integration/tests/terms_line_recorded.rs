//! T636 (PICK-016, PICK-046, PICK-015, TD-PICK-27, TD-PICK-40; D-492, D-6916): a queued text
//! that ends with the PICK-016 Terms line is recorded in `picks.terms_line` by its own sender, so a
//! "1 YES" after it picks at once. The LIST text (`intake::api::answer_list`) records one row per
//! `quote_list` page and the lapse text listing other quotes (`job_text_step`, `pick_lapsed`) one
//! row, each with its outbox row and `picks::api::template_version`; the no-quote lapse text and
//! the first-quote text record nothing, so a "1 YES" after either still gets the Terms-first
//! reply. Fake IDs, numbers and wording only.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff::civil::date;
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::create as create_business;
use laftly_core::api::IdSecret;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    JobStart, JobTextKeys, JobTextStep, Opened, PublishedTerms, TextIn, answer_list,
    answer_text_pick, begin_job, job_text_step, parse_job_text, receive_text, terms_acceptances,
};
use laftly_jobs::api::{JobStatus, job_number, move_to, record_job_facts};
use laftly_licensing::api::LicenseKind;
use laftly_messaging::api::{Language, SpanishRecords, spanish_template_versions, turn_spanish_on};
use laftly_ops::api::Actor;
use laftly_picks::api::rules::Plan;
use laftly_picks::api::{TextPickIn, template_version, terms_line, text_pick};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use laftly_quotes::api::{
    DayPart, Format, Price, Quote, QuoteForm, QuoteRules, Submitted, parse_quote, submit_quote,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const PHONE: &str = "+19285550163";
const NAMES: [&str; 2] = ["Sample Drain Co A", "Sample Drain Co B"];
const TERMS: PublishedTerms<'static> = PublishedTerms {
    version: "2026-11-01",
    text: "Sample homeowner terms for tests only.",
};

fn at(text: &str) -> Timestamp {
    format!("2026-11-{text}-07:00").parse().expect("time")
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-636".to_owned())
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x56), &key(0x64), &url).expect("vault")
}

fn keys() -> JobTextKeys {
    JobTextKeys::new(IdSecret::new(1, secret()).expect("key"), secret(), vault())
}

fn text(words: &str, when: Timestamp, contact: Uuid) -> TextIn<'_> {
    let second = u128::try_from(when.as_second()).expect("positive");
    TextIn {
        inbox_id: Uuid::from_u128((0x636 << 64) + second),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: when,
    }
}

/// A firm form quote in fake words.
fn quote() -> Quote {
    let form = QuoteForm {
        price: Price::Firm(19_000),
        notes: String::new(),
        original: "Sample wording".to_owned(),
        ai_read: false,
        earliest_visit: Some((date(2026, 11, 9), DayPart::Evening)),
    };
    let rules = QuoteRules {
        format: Format::Firm,
        construction_type: false,
        license: LicenseKind::None,
        handyman: false,
        certified: false,
    };
    parse_quote(form, &rules).expect("quote")
}

/// Her request on a fake number and one Open plumbing job: her contact, request and job.
async fn open_job(db: &mut Db) -> (Uuid, Uuid, Uuid) {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(PHONE.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let first = text(
        "my kitchen sink is leaking under the cabinet",
        at("02T20:00:00"),
        her,
    );
    let handled = receive_text(db, &secret(), &first, Settings::default()).await;
    let conversation = handled.expect("open").conversation.expect("request");
    let start = JobStart {
        conversation,
        words: first.inbound.words,
        emergency: false,
        trade: "plumbing",
        at: at("02T20:01:00"),
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    let types = ["leak repair".to_owned()];
    record_job_facts(db, job, "plumbing_repair", &types)
        .await
        .expect("job facts");
    let open = (JobStatus::Intake, JobStatus::Open);
    let _ = move_to(db, job, open, at("02T20:02:00"), Actor::System)
        .await
        .expect("open");
    (her, conversation, job)
}

/// A named business holding `job`'s card that sends a form quote at `when`; its ID.
async fn quoter(db: &mut Db, job: Uuid, (name, when): (&str, &str)) -> Uuid {
    let id = create_business(db, false, at("01T09:00:00"))
        .await
        .expect("business");
    sqlx::query("INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) VALUES ($1, $2, false, $3)")
        .bind(job)
        .bind(id)
        .bind(at("03T08:00:00").to_sqlx())
        .execute(&mut **db)
        .await
        .expect("card");
    sqlx::query(
        "INSERT INTO businesses.business_name (business_id, business_name, changed_at) \
         VALUES ($1, $2, now())",
    )
    .bind(id)
    .bind(name)
    .execute(&mut **db)
    .await
    .expect("name");
    let saved = submit_quote(db, (job, id), &quote(), at(when)).await;
    assert_eq!(saved, Ok(Submitted::Saved));
    id
}

/// Her job in Quotes ready with `count` quotes (1 or 2): her contact, request, job and businesses.
async fn quoted(db: &mut Db, count: usize) -> (Uuid, Uuid, Uuid, Vec<Uuid>) {
    let (her, conversation, job) = open_job(db).await;
    let mut businesses = Vec::new();
    for (name, when) in NAMES
        .into_iter()
        .zip(["03T09:00:00", "03T09:05:00"])
        .take(count)
    {
        businesses.push(quoter(db, job, (name, when)).await);
    }
    let step = (JobStatus::Open, JobStatus::QuotesReady);
    let _ = move_to(db, job, step, at("03T09:15:00"), Actor::System)
        .await
        .expect("quotes ready");
    (her, conversation, job, businesses)
}

/// The job's recorded Terms lines: outbox row and template version.
async fn recorded(db: &mut Db, job: Uuid) -> Vec<(Uuid, String)> {
    sqlx::query_as("SELECT outbox_id, template_version FROM picks.terms_line WHERE job_id = $1")
        .bind(job)
        .fetch_all(&mut **db)
        .await
        .expect("terms lines")
}

/// The body of the one queued `template` row: its outbox ID and words.
async fn queued(db: &mut Db, template: &str) -> (Uuid, String) {
    sqlx::query_as("SELECT id, body FROM messaging.outbox WHERE template_id = $1")
        .bind(template)
        .fetch_one(&mut **db)
        .await
        .expect("queued text")
}

/// Her "1 YES" text on `job`: the plan it carried out.
async fn one_yes(db: &mut Db, (her, job): (Uuid, Uuid)) -> Plan {
    pick_reply(db, (her, job), ("1 YES", Language::En)).await
}

/// Her pick reply `words` in `language` on `job`: the plan it carried out.
async fn pick_reply(db: &mut Db, (her, job): (Uuid, Uuid), reply: (&str, Language)) -> Plan {
    let (words, language) = reply;
    let input = TextPickIn {
        contact: her,
        inbox: Uuid::new_v4(),
        words,
        jobs: &[(job, false)],
        language: (language, false),
        actor: Actor::System,
        at: at("03T13:05:00"),
    };
    let done = text_pick(db, &secret(), &input).await.expect("text pick");
    done.expect("a text pick").plan
}

/// Queues job text `template` for `job` with `values` at 12:00 (inside the texting window).
async fn job_text(db: &mut Db, job: Uuid, template: &str, values: Value) -> JobTextStep {
    let version: i32 = sqlx::query_scalar("SELECT version FROM jobs.job WHERE id = $1")
        .bind(job)
        .fetch_one(&mut **db)
        .await
        .expect("job");
    let payload = json!({"job": job, "version": version, "template": template, "values": values});
    let event = parse_job_text(&payload).expect("job text");
    job_text_step(db, &keys(), &event, at("03T12:00:00"))
        .await
        .expect("job text step")
}

/// The PICK-046 text for the ended pick of `business` on `job`.
async fn lapse(db: &mut Db, job: Uuid, business: Uuid) -> JobTextStep {
    let values = json!({"job": job, "pick": Uuid::new_v4(), "business": business});
    job_text(db, job, "pick_lapsed", values).await
}

/// TD-PICK-40, TD-PICK-27 (PICK-016, PICK-015, D-6916): LIST records its page's Terms line with the
/// page's outbox row and version, and "1 YES" then picks at once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_40_list_then_one_yes_picks_at_once(mut db: Db) {
    let (her, conversation, job, businesses) = quoted(&mut db, 2).await;
    let names: Vec<(Uuid, String)> = businesses
        .iter()
        .zip(NAMES)
        .map(|(b, n)| (*b, n.to_owned()))
        .collect();
    let ask = text("LIST", at("03T13:00:00"), her);
    let pages = answer_list(&mut db, &secret(), &ask, (conversation, false), &names).await;
    let pages = pages.expect("list");
    assert_eq!(pages.len(), 1);
    let (outbox, body) = queued(&mut db, "quote_list").await;
    assert_eq!(pages[0].outbox_id, outbox);
    assert!(body.ends_with(terms_line(Language::En)), "{body}");
    let version = template_version("quote_list", Language::En, &body);
    assert_eq!(recorded(&mut db, job).await, vec![(outbox, version)]);
    assert_eq!(one_yes(&mut db, (her, job)).await, Plan::Pick(job));
}

/// TD-PICK-27 (PICK-046, PICK-016, D-6916): B's lapse text listing A ends with the Terms line and
/// records it once; "1 YES" then picks A at once, and a repeat run records nothing more.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_27_lapse_with_other_quotes_then_one_yes_picks_at_once(mut db: Db) {
    let (her, _, job, businesses) = quoted(&mut db, 2).await;
    let values = json!({"job": job, "pick": Uuid::new_v4(), "business": businesses[1]});
    let step = job_text(&mut db, job, "pick_lapsed", values.clone()).await;
    assert!(matches!(step, JobTextStep::Queued(_)), "{step:?}");
    let (outbox, body) = queued(&mut db, "pick_lapsed").await;
    assert!(
        body.contains(&format!("\n1. {}: $190.", NAMES[0])),
        "{body}"
    );
    assert!(body.ends_with(terms_line(Language::En)), "{body}");
    let version = template_version("pick_lapsed", Language::En, &body);
    assert!(version.starts_with("pick_lapsed:en:"), "{version}");
    assert_eq!(
        recorded(&mut db, job).await,
        vec![(outbox, version.clone())]
    );
    let again = job_text(&mut db, job, "pick_lapsed", values).await;
    assert!(!matches!(again, JobTextStep::Queued(_)), "{again:?}");
    assert_eq!(recorded(&mut db, job).await, vec![(outbox, version)]);
    assert_eq!(one_yes(&mut db, (her, job)).await, Plan::Pick(job));
}

/// Turns the stored Spanish switch on with a fake review of every Spanish template (TXT-039) and
/// makes her request Spanish.
async fn spanish_request(db: &mut Db) {
    let records = SpanishRecords {
        reviewed_on: Some(date(2026, 11, 1)),
        reviewer: "FAKE-T636-REVIEWER".to_owned(),
        reviewed: spanish_template_versions().expect("versions"),
        note_on: Some(date(2026, 11, 1)),
        note_reference: "FAKE-T636-CAMPAIGN".to_owned(),
        sample: "FAKE-T636-SAMPLE Hola, recibimos su solicitud.".to_owned(),
    };
    let on = turn_spanish_on(db, Uuid::from_u128(0x636), &records, at("01T12:00:00")).await;
    assert!(on.is_ok(), "switch on");
    sqlx::query("UPDATE intake.conversation SET language = 'es'")
        .execute(&mut **db)
        .await
        .expect("fixture: a Spanish request");
}

/// TD-PICK-27 (PICK-046, PICK-016, TERMS-033, D-6916, D-6980): the Spanish lapse text listing A
/// ends with `terms_line(Language::Es)` and records it with a `pick_lapsed:es:` version, so "1 SÍ"
/// then picks A at once and the acceptance stores that same line as its assent line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_27_spanish_lapse_with_other_quotes_then_one_si_picks_at_once(mut db: Db) {
    let (her, conversation, job, businesses) = quoted(&mut db, 2).await;
    spanish_request(&mut db).await;
    let values = json!({"job": job, "pick": Uuid::new_v4(), "business": businesses[1]});
    let step = job_text(&mut db, job, "pick_lapsed", values).await;
    assert!(matches!(step, JobTextStep::Queued(_)), "{step:?}");
    let (outbox, body) = queued(&mut db, "pick_lapsed").await;
    assert!(body.contains("no pudo tomarlo esta vez."), "{body}");
    assert!(
        body.contains(&format!("\n1. {}: $190.", NAMES[0])),
        "{body}"
    );
    let line = terms_line(Language::Es);
    assert!(
        line.starts_with("Al elegir, usted acepta los Términos: "),
        "{line}"
    );
    assert!(body.ends_with(&format!("\n{line}")), "{body}");
    let version = template_version("pick_lapsed", Language::Es, &body);
    assert!(version.starts_with("pick_lapsed:es:"), "{version}");
    assert_eq!(recorded(&mut db, job).await, vec![(outbox, version)]);
    let msg = text("1 SÍ", at("03T13:05:00"), her);
    let done = answer_text_pick(&mut db, &secret(), &msg, (Settings::default(), &TERMS)).await;
    let plan = done.expect("text pick").expect("a text pick").plan;
    assert_eq!(plan, Plan::Pick(job));
    let accepted = terms_acceptances(&mut db, conversation)
        .await
        .expect("acceptances");
    assert_eq!(accepted.len(), 1);
    assert_eq!(
        (
            accepted[0].channel.as_str(),
            accepted[0].assent_line.as_str()
        ),
        ("text_pick", line)
    );
}

/// PICK-046, PICK-016, D-6916: the no-quote lapse text has no Terms line and records nothing, so
/// "1 YES" still gets the Terms-first reply.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_27_no_quote_lapse_then_one_yes_is_terms_first(mut db: Db) {
    let (her, _, job, businesses) = quoted(&mut db, 1).await;
    let step = lapse(&mut db, job, businesses[0]).await;
    assert!(matches!(step, JobTextStep::Queued(_)), "{step:?}");
    let (_, body) = queued(&mut db, "pick_lapsed").await;
    assert!(body.contains("another quote comes in"), "{body}");
    assert!(!body.contains(terms_line(Language::En)), "{body}");
    assert_eq!(recorded(&mut db, job).await, Vec::new());
    assert_eq!(one_yes(&mut db, (her, job)).await, Plan::Terms(job));
}

/// TD-PICK-40 (PICK-016, D-6916): the first-quote text has no Terms line and records nothing, so
/// "1 YES" still gets the Terms-first reply.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_40_first_quote_then_one_yes_is_terms_first(mut db: Db) {
    let (her, _, job, _) = quoted(&mut db, 1).await;
    let number = job_number(&mut db, job).await.expect("number");
    let step = job_text(&mut db, job, "first_quote", json!({"job": number})).await;
    assert!(matches!(step, JobTextStep::Queued(_)), "{step:?}");
    let (_, body) = queued(&mut db, "first_quote").await;
    assert!(!body.contains(terms_line(Language::En)), "{body}");
    assert_eq!(recorded(&mut db, job).await, Vec::new());
    assert_eq!(one_yes(&mut db, (her, job)).await, Plan::Terms(job));
}

/// At night, check the actual outbox rows for both the Terms line and the pick receipt.
async fn night_pick(db: &mut Db, emergency: bool) {
    let (her, _, job, _) = quoted(db, 1).await;
    sqlx::query("UPDATE jobs.job SET emergency = $2 WHERE id = $1")
        .bind(job)
        .bind(emergency)
        .execute(&mut **db)
        .await
        .expect("set the job's emergency choice");
    for (minute, plan) in [(10, Plan::Terms(job)), (11, Plan::Pick(job))] {
        let input = TextPickIn {
            contact: her,
            inbox: Uuid::new_v4(),
            words: "1 YES",
            jobs: &[(job, false)],
            language: (Language::En, false),
            actor: Actor::System,
            at: at(&format!("03T23:{minute}:00")),
        };
        let done = text_pick(db, &secret(), &input)
            .await
            .expect("reply")
            .expect("pick");
        assert_eq!(done.plan, plan);
        assert_eq!(done.texts.len(), 1);
        let exempt: Option<bool> = sqlx::query_scalar(
            "SELECT quiet_exempt_until = 'infinity'::timestamptz FROM messaging.outbox WHERE id = $1",
        )
        .bind(done.texts[0])
        .fetch_one(&mut **db)
        .await
        .expect("outbox row");
        assert_eq!(exempt, emergency.then_some(true));
    }
}

/// Only a job the homeowner marked as an emergency permits these texts overnight.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn emergency_pick_replies_go_at_once(mut db: Db) {
    night_pick(&mut db, true).await;
}

/// An ordinary job keeps the sender's normal quiet hours.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn regular_pick_replies_keep_quiet_hours(mut db: Db) {
    night_pick(&mut db, false).await;
}
