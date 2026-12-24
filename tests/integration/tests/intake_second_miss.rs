//! T823; TD-INT-04, TD-INT-11, TD-INT-20, TD-INT-42, TD-INT-46; D-5400, D-5459,
//! D-6062, D-6101. Real intake reply entry, fixed clock; fake data only.

use std::collections::BTreeSet;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::date;
use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{
    Acting, Checks, EMERGENCY_YES_LIFE, Event, JobTypeChoice, add_owner, apply, create,
    record_alert_answer, request_welcome, save_business_name, send_emergency_test, set_after_hours,
    set_emergency_emails, set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_intake::api::rules::{
    CONSENT_TEMPLATE, Inbound, NAME_ADDRESS_TEMPLATE, SAFETY_TEMPLATE, Settings, UNDER_18_TEMPLATE,
    split_name_address,
};
use laftly_intake::api::{
    CHOICE_TEMPLATE, COUNT_MANY_TEMPLATE, EMERGENCY_RELEASED_KIND, HOW_SOON_TEMPLATE, Handled,
    PHOTO_ASK_TEMPLATE, RawReply, Reply, SAFE_AGAIN_TEMPLATE, TRADE_QUESTION_TEMPLATE, TextIn,
    ZIP_QUESTION_TEMPLATE, receive_raw_reply,
};
use laftly_integration::set_app_role;
use laftly_licensing::api::import_city_list;
use laftly_ops::api::Actor;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const TOWN: &str = "lake_havasu_city";
/// A Lake Havasu City ZIP (INT-048).
const HOME_ZIP: &str = "86403";
/// A first text naming one trade (`handyman`) and one job type of it, door repair (D-4441).
const DOOR: &str = "my front door is sticking badly";
/// The fake city list the two handyman businesses are matched on.
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Sample Fixit One LLC,,,2019-03-04\nCL-7302,Sample Fixit Two LLC,,,2019-03-04\n";
const NAMES: [&str; 2] = ["One", "Two"];

const Q: &str = TRADE_QUESTION_TEMPLATE;

/// Secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x71), &key(0x72), &url).expect("vault")
}

/// `minute` minutes after 11:00 Arizona on a fixed day.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T11:00:00-07:00".parse().expect("time");
    start + SignedDuration::from_mins(minute)
}

/// The templates `words` from fake contact `contact` at `minute` queued, in order, through the
/// route's entry.
async fn sent(db: &mut PgConnection, contact: u128, words: &str, minute: i64) -> Vec<&'static str> {
    let reply = raw_reply(db, contact, words, minute).await;
    match reply {
        Reply::Handled(Handled { texts, .. }) | Reply::NameAddress(_, Handled { texts, .. }) => {
            texts.iter().map(|q| q.template).collect()
        }
        Reply::UnderAge(_, queued) => queued.iter().map(|q| q.template).collect(),
        _ => panic!("expected an intake or age reply"),
    }
}

/// Actual carrier result, including the check-in outcome.
async fn raw_reply(db: &mut PgConnection, contact: u128, words: &str, minute: i64) -> Reply {
    let msg = TextIn {
        inbox_id: Uuid::from_u128(
            contact
                .wrapping_mul(1000)
                .wrapping_add(0x72_0000 + minute.unsigned_abs() as u128),
        ),
        contact: Uuid::from_u128(contact),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    let raw = SecretString::from(words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    receive_raw_reply(db, &secret(), (&msg, keys), (Settings::default(), &[]))
        .await
        .expect("reply")
}

/// The `n`th (0 or 1) active, welcomed handyman business serving the town, ticking door repair;
/// with `night`, its owner covers after-hours emergencies (BIZ-007, D-2010).
async fn business(db: &mut PgConnection, n: usize, night: bool) {
    let b = create(db, false, at(-60)).await.expect("business");
    sqlx::query(
        "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, $2, now(), ARRAY['handyman'])",
    )
    .bind(b)
    .bind(Uuid::new_v4())
    .execute(&mut *db)
    .await
    .expect("signed up as a handyman");
    let member = add_owner(db, b, Uuid::new_v4(), at(-60)).await;
    let owner = Acting {
        business: b,
        member: member.expect("owner"),
    };
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let checked = apply(db, b, Event::Checked(ok), Actor::System, at(-60)).await;
    checked.expect("active");
    request_welcome(db, b, at(-60)).await.expect("welcome");
    welcome_sent(db, b, at(-60)).await.expect("sent");
    let name = format!("Sample Fixit {} LLC", NAMES[n]);
    let named = save_business_name(db, b, (&name, None), None).await;
    named.expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = JobTypeChoice::new("handyman", "door repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
    if night {
        let on = set_emergency_emails(db, owner, true, at(-59)).await;
        on.expect("on");
        send_emergency_test(db, owner, at(-59)).await.expect("test");
        let yes = record_alert_answer(db, owner, true, at(-59)).await;
        yes.expect("yes");
        let life = (at(-58), EMERGENCY_YES_LIFE);
        set_after_hours(db, b, true, life).await.expect("tick");
    }
}

/// The catalog, the fake city list and both handyman businesses (after-hours ones with `night`),
/// then the app role.
async fn setup(db: &mut PgConnection, night: bool) {
    load_embedded(db).await.expect("catalog");
    let listed = import_city_list(db, date(2026, 11, 1), CITY).await;
    listed.expect("city list");
    business(db, 0, night).await;
    business(db, 1, night).await;
    set_app_role(db).await.expect("SET ROLE laftly_app");
}

/// Fake contact `contact` sends [`DOOR`] and her ZIP from `minute` on; returns her request once
/// the coverage line and "How soon?" went (steps 1 to 6).
async fn asked_how_soon(db: &mut PgConnection, contact: u128, minute: i64) -> Uuid {
    let first = sent(db, contact, DOOR, minute).await;
    assert_eq!(first, [CONSENT_TEMPLATE, ZIP_QUESTION_TEMPLATE]);
    let zip = sent(db, contact, HOME_ZIP, minute + 1).await;
    assert_eq!(zip, [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]);
    request(db, contact).await
}

/// As [`asked_how_soon`] at minute 0, then the request's first `trade_reading` row is made
/// `hvac_repair`, so its trade questions are the HVAC set (the one with a smell list and a
/// question marked for emergency jobs); no licensed fake HVAC business is set up here, so the
/// coverage line before it is the handyman one.
async fn asked_how_soon_hvac(db: &mut PgConnection, contact: u128) -> Uuid {
    let id = asked_how_soon(db, contact, 0).await;
    plant(db, id, ("trade_reading", "hvac_repair"), -1).await;
    id
}

/// Fake contact `contact`'s newest request.
async fn request(db: &mut PgConnection, contact: u128) -> Uuid {
    sqlx::query_scalar(
        "SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE h.contact_id = $1 ORDER BY c.opened_at DESC LIMIT 1",
    )
    .bind(Uuid::from_u128(contact))
    .fetch_one(db)
    .await
    .expect("request")
}

/// Request `id`'s stored answers to the questions named like `like`, as "question=choice", oldest
/// first.
async fn answers(db: &mut PgConnection, id: Uuid, like: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT question_id || '=' || choice FROM intake.intake_answer \
         WHERE conversation_id = $1 AND question_id LIKE $2 ORDER BY answered_at, id",
    )
    .bind(id)
    .bind(like)
    .fetch_all(db)
    .await
    .expect("answers")
}

/// Writes request `id`'s answer row `question` with `choice` at `minute`.
async fn plant(db: &mut PgConnection, id: Uuid, (question, choice): (&str, &str), minute: i64) {
    sqlx::query(
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
         VALUES ($1, $2, $3, to_timestamp($4))",
    )
    .bind(id)
    .bind(question)
    .bind(choice)
    .bind(at(minute).as_second())
    .execute(db)
    .await
    .expect("row");
}

/// One count: `sql` with request `id` bound.
async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    let n = sqlx::query_scalar(sql).bind(id).fetch_one(db).await;
    n.expect("count")
}

/// How many `intake.emergency_released` events are queued.
async fn released(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(EMERGENCY_RELEASED_KIND)
        .fetch_one(db)
        .await
        .expect("tasks")
}

/// Vault-backed fake contact for cases that actually store a name and address.
async fn real_contact(db: &mut PgConnection, phone: &str) -> u128 {
    let new = laftly_privacy::api::NewContact {
        phone: Some(SecretString::from(phone.to_owned())),
        ..Default::default()
    };
    laftly_privacy::api::store_contact(db, &vault(), &new)
        .await
        .expect("contact")
        .as_u128()
}

/// Finishes the existing handyman bank and photo question, leaving name/address open.
async fn to_address(db: &mut PgConnection, c: u128, start: i64) {
    for (i, words) in ["door repair", "1", "not sure", "it sticks at the top"]
        .into_iter()
        .enumerate()
    {
        let got = sent(db, c, words, start + i as i64).await;
        if i < 3 {
            assert_eq!(got, [Q]);
        } else {
            assert!(got.contains(&PHOTO_ASK_TEMPLATE));
        }
    }
    assert_eq!(sent(db, c, "no", start + 4).await, [NAME_ADDRESS_TEMPLATE]);
}

/// Compare two misses to the real answer-2 path and pin the card's timing line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_46_second_miss_matches_answer_two_and_card(mut db: Db) {
    setup(&mut db, false).await;
    let c = real_contact(&mut db, "+19285550121").await;
    let id = asked_how_soon(&mut db, c, 0).await;
    let control = 0x823_0102;
    let other = asked_how_soon(&mut db, control, 10).await;
    assert_eq!(sent(&mut db, c, "hmm", 2).await, [HOW_SOON_TEMPLATE]);
    let fallback = sent(&mut db, c, "maybe", 3).await;
    assert_eq!(fallback, sent(&mut db, control, "2", 12).await);
    assert_eq!(fallback, [Q]);
    assert_eq!(
        answers(&mut db, id, "how_soon").await,
        ["how_soon=not_sure"]
    );
    assert_eq!(
        answers(&mut db, other, "how_soon").await,
        ["how_soon=few_days"]
    );
    to_address(&mut db, c, 4).await;
    sent(&mut db, c, "Zelda 12 Test St", 9).await;
    let line = "SELECT count(*) FROM quotes.shown_card WHERE request_id = $1 AND NOT emergency AND card_text LIKE '%How soon: Not sure%'";
    assert_eq!(count(&mut db, line, id).await, 1);
    assert_eq!(released(&mut db).await, 0);
}

/// Explicit uncertainty goes forward immediately without an urgent flag.
async fn explicit_uncertainty(db: &mut PgConnection, words: &str) {
    setup(db, false).await;
    let c = 0x823_0103;
    let id = asked_how_soon(db, c, 0).await;
    assert_eq!(sent(db, c, words, 2).await, [Q]);
    assert_eq!(answers(db, id, "how_soon").await, ["how_soon=not_sure"]);
    assert!(answers(db, id, "emergency_choice").await.is_empty());
    assert_eq!(released(db).await, 0);
}

/// English uncertainty.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_04_not_sure_is_an_answer(mut db: Db) {
    explicit_uncertainty(&mut db, "Not sure").await;
}

/// Spanish folded uncertainty.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_04_no_se_is_an_answer(mut db: Db) {
    explicit_uncertainty(&mut db, "No sé").await;
}

/// A longer word is not the uncertainty answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_04_uncertainty_is_whole_words(mut db: Db) {
    setup(&mut db, false).await;
    let c = 0x823_0104;
    let id = asked_how_soon(&mut db, c, 0).await;
    assert_eq!(sent(&mut db, c, "not surely", 2).await, [HOW_SOON_TEMPLATE]);
    assert!(answers(&mut db, id, "how_soon").await.is_empty());
}

/// The emergency choice defaults to Regular on the second miss, just like explicit Regular.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_04_two_choice_misses_are_regular(mut db: Db) {
    setup(&mut db, false).await;
    let c = 0x823_0105;
    let id = asked_how_soon_hvac(&mut db, c).await;
    assert_eq!(sent(&mut db, c, "1", 2).await, [CHOICE_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "hmm", 3).await, [CHOICE_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "maybe", 4).await, [Q]);
    assert_eq!(
        answers(&mut db, id, "emergency_choice").await,
        ["emergency_choice=regular"]
    );
    assert_eq!(released(&mut db).await, 0);
}

/// Two bad addresses, silence on the second and subsequent bad replies, then a real card.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_42_second_address_miss_stays_open(mut db: Db) {
    setup(&mut db, false).await;
    let c = real_contact(&mut db, "+19285550122").await;
    let id = asked_how_soon(&mut db, c, 0).await;
    assert_eq!(sent(&mut db, c, "2", 2).await, [Q]);
    to_address(&mut db, c, 3).await;
    assert_eq!(
        sent(&mut db, c, "Zelda 5pm", 8).await,
        [NAME_ADDRESS_TEMPLATE]
    );
    assert!(sent(&mut db, c, "Zelda 928-555-0101", 9).await.is_empty());
    assert!(sent(&mut db, c, "Zelda 12", 10).await.is_empty());
    assert!(answers(&mut db, id, "address_contact").await.is_empty());
    sent(&mut db, c, "Zelda 12 Test St", 11).await;
    assert_eq!(answers(&mut db, id, "address_contact").await.len(), 1);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM quotes.shown_card WHERE request_id = $1",
            id
        )
        .await,
        1
    );
}

/// Hazard, held reply and SAFE re-ask do not consume the timing miss allowance.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_04_safe_does_not_consume_timing_misses(mut db: Db) {
    setup(&mut db, false).await;
    let c = 0x823_0107;
    let id = asked_how_soon(&mut db, c, 0).await;
    assert_eq!(sent(&mut db, c, "I smell gas", 2).await, [SAFETY_TEMPLATE]);
    // INT-025, D-7635: held, and asked again for SAFE.
    assert_eq!(sent(&mut db, c, "maybe", 3).await, [SAFE_AGAIN_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "SAFE", 4).await, [HOW_SOON_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "hmm", 5).await, [HOW_SOON_TEMPLATE]);
    assert!(answers(&mut db, id, "how_soon").await.is_empty());
    assert_eq!(sent(&mut db, c, "maybe", 6).await, [CHOICE_TEMPLATE]);
    assert_eq!(
        answers(&mut db, id, "how_soon").await,
        ["how_soon=not_sure"]
    );
}

/// Hazard, hold and SAFE do not consume the choice allowance.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_04_safe_does_not_consume_choice_misses(mut db: Db) {
    setup(&mut db, false).await;
    let c = 0x823_0108;
    let id = asked_how_soon(&mut db, c, 0).await;
    assert_eq!(sent(&mut db, c, "1", 2).await, [CHOICE_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "I smell gas", 3).await, [SAFETY_TEMPLATE]);
    // INT-025, D-7635: held, and asked again for SAFE.
    assert_eq!(sent(&mut db, c, "maybe", 4).await, [SAFE_AGAIN_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "SAFE", 5).await, [CHOICE_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "hmm", 6).await, [CHOICE_TEMPLATE]);
    assert!(answers(&mut db, id, "emergency_choice").await.is_empty());
    assert_eq!(sent(&mut db, c, "maybe", 7).await, [Q]);
    assert_eq!(
        answers(&mut db, id, "emergency_choice").await,
        ["emergency_choice=regular"]
    );
}

/// Seed a real older connected job through the existing job and status APIs.
async fn connected_job(db: &mut PgConnection, phone: &str) -> (Uuid, Uuid, Uuid) {
    use laftly_intake::api::{JobStart, Opened, begin_job};
    use laftly_privacy::api::{NewContact, store_contact};
    let her = store_contact(
        db,
        &vault(),
        &NewContact {
            phone: Some(SecretString::from(phone.to_owned())),
            ..NewContact::default()
        },
    )
    .await
    .expect("contact");
    // Use a fixed distinct inbox ID rather than overflowing the helper's arithmetic for a random UUID.
    let words = "my sink leaks";
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x823_987),
        contact: her,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(-22000),
    };
    let handled = laftly_intake::api::receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("open");
    let id = handled.conversation.expect("conversation");
    let Ok(Opened::Created(job)) = begin_job(
        db,
        &JobStart {
            conversation: id,
            words,
            emergency: false,
            trade: "plumbing",
            at: at(-22000),
        },
    )
    .await
    else {
        panic!("new job")
    };
    connect_job(db, job).await;
    (her, id, job)
}

/// Advance through the real job state machine.
async fn connect_job(db: &mut PgConnection, job: Uuid) {
    use laftly_jobs::api::{JobStatus, move_to};
    let path = [
        JobStatus::Intake,
        JobStatus::Open,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
        JobStatus::PaymentPending,
        JobStatus::Connected,
    ];
    for pair in path.windows(2) {
        assert!(
            move_to(db, job, (pair[0], pair[1]), at(-22000), Actor::System)
                .await
                .expect("move")
                .applied()
                .is_some()
        );
    }
}

/// A real adult PROBLEM must reach this exact due check-in; roll back the control so the child
/// turn sees the same fixture, without a consumed answer or newly granted SMS consent.
async fn due_control(db: &mut PgConnection, her: Uuid, job: Uuid, minute: i64) {
    use sqlx::Connection;
    let mut probe = db.begin().await.expect("control transaction");
    let result = raw_reply(
        &mut probe,
        her.as_u128(),
        "PROBLEM the sink leaks again",
        minute,
    )
    .await;
    assert!(
        matches!(result, Reply::CheckedIn(found) if found == job),
        "due check-in reachable"
    );
    probe.rollback().await.expect("rollback adult control");
}

/// A due connected job must not consume a child's PROBLEM text as a check-in.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_20_child_problem_is_stopped_before_check_in(mut db: Db) {
    let (her, _, job) = connected_job(&mut db, "+19285550123").await;
    let c = her.as_u128();
    due_control(&mut db, her, job, 0).await;
    assert_eq!(
        sent(&mut db, c, "PROBLEM I'm 12 and the sink leaks again", 0).await,
        [UNDER_18_TEMPLATE]
    );
    assert_eq!(count(&mut db, "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'jobs.check_in_answer'", job).await, 0);
    assert_eq!(count(&mut db, "SELECT count(*) FROM privacy.message_body WHERE job_id = $1 AND words LIKE '%sink leaks again%'", job).await, 0);
}

/// Phones, bare numbers, times, durations and 1 to 2 digit suffix-less replies: never a name and
/// address (D-6800, D-6818).
const NOT_ADDRESS: &[&str] = &[
    "Zelda 928-555-0101",
    "Zelda 9285550101",
    "Zelda 5pm",
    "Zelda 12",
    "Zelda 928-555-0101 12 Test St",
    "Zelda 1234567 Test St",
    "Zelda １２ Test St",
    "12 Test St",
    "Zelda a las 5 y media",
    "Zelda 5 y cuarto",
    "Zelda 5 en punto",
    "Zelda 5 de la madrugada",
    "Zelda 5 el viernes",
    "Zelda after 5 Friday",
    "Zelda around 5 or 6",
    "Zelda 5 ish",
    "Zelda 3 hrs",
    "Zelda 2 weeks",
    "Zelda 12 AZ 86403",
    "Zelda 5 p.m.",
    "Zelda 5 tomorrow morning",
    "Zelda 5 in the afternoon",
    "Zelda 5 in the morning",
    "Zelda 5 In the afternoon",
    "Zelda 3 weeks ago",
    "Zelda 2 days ago",
    "Zelda 10 minutes away",
    "Zelda 6 y pico",
    "Zelda 5 tonight thx",
    "Zelda 3 years old",
    "Zelda 2 kids",
    "Zelda 3 Weeks ago",
    "Zelda 5 o'clock works",
    "Zelda 5 works for me later",
    "Zelda 55 Example",
    "Zelda 5 Sharp",
    "Zelda 5 ASAP",
    "Zelda 5 Urgente",
    "Zelda 2 Bathrooms",
    "Zelda 2 Baños",
    "Zelda 3 Toilets",
    "Zelda 5 Cualquier Hora",
    "Zelda 5 P.M.",
    "Zelda 1 Main",
    "Zelda 21 smoke tree",
    "zelda 12 w sample 86403",
    "Zelda 210 5pm",
];

/// Real-shaped fake addresses that must stay accepted (D-6800, D-6818); "Zelda 100 Dollars" and
/// "Zelda 5 by the way" are D-6818's accepted residuals (a 3+ digit number, a street-type word).
const ADDRESS: &[&str] = &[
    "Zelda 12 Test St",
    "Zelda 1 Test St",
    "Zelda 123456 Test St",
    "Zelda 12, Test St",
    "Zelda 12 Test St AZ 86403",
    "Zelda 12 El Sample Dr",
    "Zelda 12 Sample St gas leak in the kitchen",
    "José 1450 Calle Sample",
    "zelda 12 sample st",
    "zelda 1450 calle sample",
    "Zelda 12 sample way",
    "Zelda 2150 Example Ave",
    "Zelda 2150 Example",
    "zelda 3001 example",
    "Zelda 1234 Test Ave N",
    "Zelda 789 Test Blvd S",
    "Zelda 55 Calle Ejemplo",
    "Zelda 12 test st.",
    "Zelda 2150 El Camino",
    "Testa 210 smoke tree",
    "Zelda 100 Dollars",
    "Zelda 5 by the way",
];

/// Direct split controls complement the real address reply test.
#[test]
fn td_int_11_house_number_is_ascii_digits_followed_by_street() {
    for raw in NOT_ADDRESS {
        assert!(
            split_name_address(raw).is_none(),
            "invalid name/address accepted"
        );
    }
    for raw in ADDRESS {
        assert!(split_name_address(raw).is_some(), "valid address refused");
    }
}
/// Fake Verify for a real web-opened conversation, not a fabricated SMS consent row.
struct WebVerify;
impl laftly_intake::api::CodeStep for WebVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// A fake send.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), laftly_intake::api::ChatError> {
        Ok(())
    }
    /// Only the fake code works.
    async fn check(
        &self,
        _: &SecretString,
        code: &str,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(code == "246810")
    }
}

/// Exact verified page IDs, through the same replay seam used by T860's fixture.
#[derive(Clone, Copy)]
struct Page {
    session: Uuid,
    req: Uuid,
    her: Uuid,
}

/// Open a verified web request and replay the pre-code description into the real dispatcher.
async fn open_web(db: &mut PgConnection, number: &str, words: &str) -> Page {
    use laftly_intake::api::{
        ChatIn, ChatSettings, Checked, chat_contact, chat_message, check_code_replay, send_code,
        start_chat,
    };
    use laftly_messaging::api::Language;
    let key = SecretString::from("fake-t823-chat-session".to_owned());
    let phone = SecretString::from(number.to_owned());
    let raw = SecretString::from(words.to_owned());
    let (v, s) = (vault(), secret());
    let session = start_chat(db, &key, None, at(0)).await.expect("chat");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x823_125),
        words,
        received_at: at(1),
    };
    chat_message(db, &s, &key, &first, Settings::default())
        .await
        .expect("message");
    send_code(db, (&v, &WebVerify), &key, &phone, at(2))
        .await
        .expect("send");
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let (checked, _) = check_code_replay(
        db,
        (&s, &v, &WebVerify),
        &key,
        (&phone, "246810", Some(&raw)),
        (settings, at(3)),
    )
    .await
    .expect("verify");
    let Checked::Verified(req, _) = checked else {
        panic!("web verification")
    };
    let her = chat_contact(db, &key)
        .await
        .expect("contact lookup")
        .expect("contact");
    Page { session, req, her }
}

/// Drive a prepared page turn and acknowledge its render, including the raw-address seam.
async fn page(db: &mut PgConnection, p: Page, words: &str, minute: i64) -> Vec<&'static str> {
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x823_200 + minute.unsigned_abs() as u128),
        contact: p.her,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    let raw = SecretString::from(words.to_owned());
    let (turn, _) = laftly_intake::api::web_dispatch_rendered(
        db,
        (p.session, p.req),
        (
            &msg,
            RawReply {
                raw: &raw,
                vault: &vault(),
            },
            &secret(),
        ),
        Settings::default(),
        |_| Ok(((), at(minute))),
    )
    .await
    .expect("page turn");
    turn.replies.iter().map(|r| r.template).collect()
}

/// The homeowner carrier outbox baseline after verification.
async fn page_outbox(db: &mut PgConnection, p: Page) -> i64 {
    count(db, "SELECT count(*) FROM messaging.outbox WHERE recipient_kind='homeowner' AND recipient_id=$1", p.her).await
}

/// D-6101, D-6325 L07: timing and address misses use the same policy on the verified page.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_46_page_timing_and_address_misses(mut db: Db) {
    setup(&mut db, false).await;
    let p = open_web(&mut db, "+19285550126", DOOR).await;
    let baseline = page_outbox(&mut db, p).await;
    assert!(
        page(&mut db, p, HOME_ZIP, 4)
            .await
            .contains(&HOW_SOON_TEMPLATE)
    );
    assert_eq!(page(&mut db, p, "hmm", 5).await, [HOW_SOON_TEMPLATE]);
    assert_eq!(page(&mut db, p, "maybe", 6).await, [Q]);
    assert_eq!(
        answers(&mut db, p.req, "how_soon").await,
        ["how_soon=not_sure"]
    );
    assert_eq!(
        answers(&mut db, p.req, "how_soon_miss_first").await,
        ["how_soon_miss_first=miss"]
    );
    assert_eq!(
        answers(&mut db, p.req, "how_soon_miss_second").await,
        ["how_soon_miss_second=miss"]
    );
    let mut last = Vec::new();
    for (minute, words) in (7..).zip(["door repair", "1", "not sure", "it sticks at the top", "no"])
    {
        last = page(&mut db, p, words, minute).await;
    }
    assert!(last.contains(&NAME_ADDRESS_TEMPLATE));
    assert_eq!(
        page(&mut db, p, "Zelda 5pm", 12).await,
        [NAME_ADDRESS_TEMPLATE]
    );
    assert!(page(&mut db, p, "Zelda 12", 13).await.is_empty());
    assert!(answers(&mut db, p.req, "address_contact").await.is_empty());
    assert_eq!(
        answers(&mut db, p.req, "name_address_miss_second").await,
        ["name_address_miss_second=miss"]
    );
    let card = page(&mut db, p, "Zelda 12 Test St", 14).await;
    assert!(card.contains(&laftly_intake::api::CARD_SHOWN_TEMPLATE));
    assert_eq!(answers(&mut db, p.req, "address_contact").await.len(), 1);
    assert_eq!(page_outbox(&mut db, p).await, baseline);
}

/// D-6101: page choice defaults to Regular on the second miss, without sending carrier text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_04_page_choice_misses(mut db: Db) {
    setup(&mut db, false).await;
    let p = open_web(&mut db, "+19285550127", DOOR).await;
    let baseline = page_outbox(&mut db, p).await;
    assert!(
        page(&mut db, p, HOME_ZIP, 4)
            .await
            .contains(&HOW_SOON_TEMPLATE)
    );
    assert_eq!(page(&mut db, p, "1", 5).await, [CHOICE_TEMPLATE]);
    assert_eq!(page(&mut db, p, "hmm", 6).await, [CHOICE_TEMPLATE]);
    assert_eq!(page(&mut db, p, "maybe", 7).await, [Q]);
    assert_eq!(
        answers(&mut db, p.req, "emergency_choice").await,
        ["emergency_choice=regular"]
    );
    assert_eq!(
        answers(&mut db, p.req, "emergency_choice_miss_second").await,
        ["emergency_choice_miss_second=miss"]
    );
    assert_eq!(page(&mut db, p, "door repair", 8).await, [Q]);
    assert_eq!(released(&mut db).await, 0);
    assert_eq!(page_outbox(&mut db, p).await, baseline);
}

/// Test-database-only insert observer: identity order is actual trigger execution order, not
/// UUID or transaction timestamp order. Installed before the child turn, no product SQL change.
async fn observe_outbox(db: &mut PgConnection) {
    for sql in [
        "CREATE TABLE public.t823_enqueue (n bigint GENERATED ALWAYS AS IDENTITY, recipient uuid, template text)",
        "CREATE FUNCTION public.t823_capture() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN INSERT INTO public.t823_enqueue(recipient, template) VALUES (NEW.recipient_id, NEW.template_id); RETURN NEW; END $$",
        "CREATE TRIGGER t823_capture AFTER INSERT ON messaging.outbox FOR EACH ROW EXECUTE FUNCTION public.t823_capture()",
    ] {
        sqlx::query(sql)
            .execute(&mut *db)
            .await
            .expect("outbox observer");
    }
}

/// TD-INT-20 first carrier text into a verified web-only request must record consent before age stop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_20_first_sms_into_web_request_stops_child(mut db: Db) {
    let (her, old, job) = connected_job(&mut db, "+19285550125").await;
    sqlx::query("UPDATE intake.conversation SET closed_at=to_timestamp($2) WHERE id=$1")
        .bind(old)
        .bind(at(-100).as_second())
        .execute(&mut *db)
        .await
        .expect("close earlier request");
    let p = open_web(&mut db, "+19285550125", "my sink leaks").await;
    assert_eq!(her, p.her);
    assert_ne!(old, p.req);
    let records = laftly_intake::api::consent_records(&mut db, p.req)
        .await
        .expect("consent");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].channel, "web_chat");
    assert_eq!(records[0].web_chat_session, Some(p.session));
    due_control(&mut db, her, job, 4).await;
    let records = laftly_intake::api::consent_records(&mut db, p.req)
        .await
        .expect("consent");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].channel, "web_chat");
    assert_eq!(records[0].web_chat_session, Some(p.session));
    observe_outbox(&mut db).await;
    let sql = "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id = $2";
    let before: i64 = sqlx::query_scalar(sql)
        .bind(her)
        .bind(CONSENT_TEMPLATE)
        .fetch_one(&mut *db)
        .await
        .expect("consent count");
    let got = sent(
        &mut db,
        her.as_u128(),
        "PROBLEM I'm 12 and the sink leaks again",
        4,
    )
    .await;
    assert!(got.contains(&UNDER_18_TEMPLATE));
    let after: i64 = sqlx::query_scalar(sql)
        .bind(her)
        .bind(CONSENT_TEMPLATE)
        .fetch_one(&mut *db)
        .await
        .expect("consent count");
    assert_eq!(after, before + 1);
    let records = laftly_intake::api::consent_records(&mut db, p.req)
        .await
        .expect("consent");
    assert_eq!(records.iter().filter(|r| r.channel == "sms").count(), 1);
    assert_eq!(
        records.iter().filter(|r| r.channel == "web_chat").count(),
        1
    );
    assert_eq!(records.len(), 2);
    let ordered: Vec<String> = sqlx::query_scalar(
        "SELECT template FROM public.t823_enqueue WHERE recipient=$1 ORDER BY n",
    )
    .bind(her)
    .fetch_all(&mut *db)
    .await
    .expect("observed insert order");
    assert_eq!(ordered, [CONSENT_TEMPLATE, UNDER_18_TEMPLATE]);
    assert_eq!(count(&mut db, "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'jobs.check_in_answer'", job).await, 0);
    assert_eq!(count(&mut db, "SELECT count(*) FROM privacy.message_body WHERE job_id = $1 AND words LIKE '%sink leaks again%'", job).await, 0);
}

/// A hazard reply and a held reply are not address misses; SAFE repeats the address question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_42_safe_does_not_consume_address_misses(mut db: Db) {
    setup(&mut db, false).await;
    let c = real_contact(&mut db, "+19285550124").await;
    let id = asked_how_soon(&mut db, c, 0).await;
    assert_eq!(sent(&mut db, c, "2", 2).await, [Q]);
    to_address(&mut db, c, 3).await;
    assert_eq!(sent(&mut db, c, "I smell gas", 8).await, [SAFETY_TEMPLATE]);
    // INT-025, D-7635: held, and asked again for SAFE.
    assert_eq!(
        sent(&mut db, c, "not ready", 9).await,
        [SAFE_AGAIN_TEMPLATE]
    );
    assert_eq!(sent(&mut db, c, "SAFE", 10).await, [NAME_ADDRESS_TEMPLATE]);
    assert_eq!(
        sent(&mut db, c, "no street number", 11).await,
        [NAME_ADDRESS_TEMPLATE]
    );
    assert!(sent(&mut db, c, "still no number", 12).await.is_empty());
    assert!(answers(&mut db, id, "address_contact").await.is_empty());
    sent(&mut db, c, "Zelda 12 Test St", 13).await;
    assert_eq!(answers(&mut db, id, "address_contact").await.len(), 1);
}
