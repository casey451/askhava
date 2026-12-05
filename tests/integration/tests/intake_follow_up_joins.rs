//! T736 / TD-INT-58; INT-010, INT-022, INT-043; D-485, D-4441, D-4727, D-5567, D-5670.
//! Real SMS entry, PostgreSQL, fixed clock; fake data only. TD-INT-35 stays unchanged.
use askhava_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use askhava_catalog::api::load_embedded;
use askhava_intake::api::rules::{Inbound, Settings, shares_words};
use askhava_intake::api::{
    CARD_LINK_TEMPLATE, CARD_SHOWN_TEMPLATE, COUNT_MANY_TEMPLATE, COUNT_ONE_TEMPLATE, Handled,
    NOT_COVERED_TEMPLATE, PHOTO_ASK_TEMPLATE, Queued, RawReply, Reply, SPLIT_TEMPLATE, TextIn,
    ZIP_QUESTION_TEMPLATE, keyword_reading, receive_raw_reply,
};
use askhava_integration::set_app_role;
use askhava_licensing::api::import_city_list;
use askhava_ops::api::Actor;
use askhava_privacy::api::{NewContact, Vault, store_contact};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::date;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use std::collections::BTreeSet;
type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
/// A first text naming one trade (`handyman`) and one job type of it, door repair (D-4441).
const DOOR: &str = "my front door is sticking badly";
/// Her fake answer to the name-and-address question.
const ANSWER: &str = "Zelda 12 Test St";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7321,Sample Fixit One LLC,,,2019-03-04\n";
/// Fake idempotency secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}
/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x75), &key(0x76), &url).expect("vault")
}
/// The texts `words` from fake homeowner `her` queued, in order, `second` seconds after 11:00
/// Arizona on a fixed day, through the route's entry.
async fn sent(db: &mut PgConnection, her: Uuid, words: &str, second: i64) -> Vec<Queued> {
    let start: Timestamp = "2026-11-02T11:00:00-07:00".parse().expect("time");
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x7360_0000 + second as u128),
        contact: her,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: start + SignedDuration::from_secs(second),
    };
    let (raw, vault) = (SecretString::from(words.to_owned()), vault());
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    let reply = receive_raw_reply(db, &secret(), (&msg, keys), (Settings::default(), &[])).await;
    match reply.expect("reply") {
        Reply::Handled(Handled { texts, .. }) | Reply::NameAddress(_, Handled { texts, .. }) => {
            texts
        }
        _ => panic!("expected handled reply"),
    }
}
/// The catalog, the fake city list and one active, welcomed fake handyman business serving the
/// town and ticking door repair; then the app role.
async fn setup(db: &mut PgConnection) {
    load_embedded(db).await.expect("catalog");
    let listed = import_city_list(db, date(2026, 11, 1), CITY).await;
    listed.expect("city list");
    let before: Timestamp = "2026-11-02T10:00:00-07:00".parse().expect("time");
    let b = create(db, false, before).await.expect("business");
    sqlx::query(
        "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, $2, now(), ARRAY['handyman'])",
    )
    .bind(b)
    .bind(Uuid::from_u128(0x7360_0100))
    .execute(&mut *db)
    .await
    .expect("signed up as a handyman");
    let owner = add_owner(db, b, Uuid::from_u128(0x7360_0101), before).await;
    owner.expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let checked = apply(db, b, Event::Checked(ok), Actor::System, before).await;
    checked.expect("active");
    request_welcome(db, b, before).await.expect("welcome");
    welcome_sent(db, b, before).await.expect("sent");
    let named = save_business_name(db, b, ("Sample Fixit One LLC", None), None).await;
    named.expect("name");
    let actor = Actor::Business(b);
    let towns = set_towns(db, b, &["lake_havasu_city"], actor).await;
    towns.expect("towns");
    let choice = JobTypeChoice::new("handyman", "door repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
    set_app_role(db).await.expect("SET ROLE askhava_app");
}
/// Create a contact and take the real SMS path to the approved card, at second 540.
async fn approved(db: &mut PgConnection) -> (Uuid, Uuid, Uuid) {
    setup(db).await;
    let new = NewContact {
        phone: Some(SecretString::from("+19285550181".to_owned())),
        ..NewContact::default()
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let steps = [
        DOOR,
        "86403",
        "2",
        "door repair",
        "1",
        "not sure",
        "it sticks at the top",
        "no",
        ANSWER,
    ];
    for (minute, words) in (0_i64..).zip(steps) {
        let texts = sent(db, her, words, minute * 60).await;
        if minute == 8 {
            assert!(
                texts
                    .iter()
                    .any(|q| matches!(q.template, CARD_SHOWN_TEMPLATE | CARD_LINK_TEMPLATE)),
                "card shown"
            );
        }
    }
    sent(db, her, "SEND", 540).await;
    let id = request(db, her).await;
    let jobs = links(db, id).await;
    assert_eq!(jobs.len(), 1);
    let job = jobs[0];
    let state: String = sqlx::query_scalar("SELECT choice FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2 ORDER BY answered_at DESC, id DESC LIMIT 1")
        .bind(id).bind(format!("card.{}", job.simple())).fetch_one(db).await.expect("card state");
    assert!(state.starts_with("sent."), "card must be past approval");
    (her, id, job)
}
/// Read the open request for this contact.
async fn request(db: &mut PgConnection, her: Uuid) -> Uuid {
    sqlx::query_scalar("SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = $1 AND c.closed_at IS NULL ORDER BY c.opened_at DESC LIMIT 1")
        .bind(her).fetch_one(db).await.expect("open request")
}
/// Read all durable job links, including same-trade jobs.
async fn links(db: &mut PgConnection, id: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT job_id FROM intake.request_job WHERE conversation_id = $1 ORDER BY job_id",
    )
    .bind(id)
    .fetch_all(db)
    .await
    .expect("links")
}
/// Seed extra already-scrubbed fixture words for the exact overlap vectors, without changing the clock.
async fn seed_words(db: &mut PgConnection, id: Uuid, job: Uuid, words: &str) {
    sqlx::query("INSERT INTO quotes.job_description (request_id, job_id, message_id, words, recorded_at) VALUES ($1, $2, $3, $4, to_timestamp($5))")
        .bind(id).bind(job).bind(Uuid::from_u128(0x7360_9999)).bind(words)
        .bind(1793638800_f64).execute(db).await.expect("seed description");
}
/// Produce distinct alphabetic fake words, without contact-like numbers.
fn words(start: usize, end: usize) -> Vec<String> {
    (start..end)
        .map(|n| {
            format!(
                "zqx{}{}",
                char::from(b'a' + (n / 26) as u8),
                char::from(b'a' + (n % 26) as u8)
            )
        })
        .collect()
}
/// Build a same-trade message with precisely the specified overlap, verified against stored words.
async fn overlap(
    db: &mut PgConnection,
    id: Uuid,
    job: Uuid,
    shared: usize,
    total: usize,
) -> String {
    let known = words(0, shared - 1);
    seed_words(db, id, job, &known.join(" ")).await;
    let mut message = vec!["door".to_owned()];
    message.extend(known);
    message.extend(words(100, 100 + total - shared));
    let message = message.join(" ");
    let kept = askhava_quotes::api::description(db, job)
        .await
        .expect("description")
        .expect("kept words")
        .text();
    let percentage = (shared * 100 / total) as u8;
    assert!(shares_words(&message, &kept, percentage));
    assert!(!shares_words(&message, &kept, percentage + 1));
    assert_eq!(keyword_reading(&message).trades, ["handyman"]);
    message
}
/// A coverage reply or the INT-017 refusal, not an unrelated text.
fn coverage(q: &Queued) -> bool {
    matches!(
        q.template,
        COUNT_ONE_TEMPLATE | COUNT_MANY_TEMPLATE | NOT_COVERED_TEMPLATE | SPLIT_TEMPLATE
    )
}
/// Pin a joined turn: the request and its job are unchanged and no new coverage is told.
async fn joins(
    db: &mut PgConnection,
    (her, id, job): (Uuid, Uuid, Uuid),
    words: &str,
    second: i64,
) {
    let card = card_snapshot(db, job).await;
    assert!(!card.is_empty());
    let texts = sent(db, her, words, second).await;
    assert_eq!(request(db, her).await, id);
    assert_eq!(links(db, id).await, [job]);
    assert!(!texts.iter().any(coverage), "no new job coverage");
    association(db, id, job, words, second).await;
    assert_eq!(card_snapshot(db, job).await, card);
}
/// Pin the message-to-job association, including actual safe fixture words (D-6325).
async fn association(db: &mut PgConnection, id: Uuid, job: Uuid, words: &str, second: i64) {
    let rows: Vec<(Uuid, Uuid, String)> = sqlx::query_as(
        "SELECT request_id, job_id, words FROM quotes.job_description WHERE message_id = $1",
    )
    .bind(Uuid::from_u128(0x7360_0000 + second as u128))
    .fetch_all(db)
    .await
    .expect("message association");
    assert_eq!(rows.len(), 1, "only one job retains this message");
    assert_eq!((rows[0].0, rows[0].1), (id, job));
    let unique = words.split_whitespace().last().expect("safe fixture word");
    assert!(rows[0].2.split_whitespace().any(|w| w == unique));
}

/// Read the approved card separately from its underlying description.
async fn card_snapshot(db: &mut PgConnection, job: Uuid) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT digest, card_text FROM quotes.shown_card WHERE job_id = $1 ORDER BY digest",
    )
    .bind(job)
    .fetch_all(db)
    .await
    .expect("card snapshot")
}

/// Pin a new job's link, same request, distinct ID, no property lookup, and coverage on this turn.
async fn opens(
    db: &mut PgConnection,
    (her, id, old): (Uuid, Uuid, Uuid),
    words: &str,
    second: i64,
    trade: &str,
) {
    let card = card_snapshot(db, old).await;
    assert!(!card.is_empty());
    let texts = sent(db, her, words, second).await;
    assert_eq!(request(db, her).await, id);
    let jobs = links(db, id).await;
    assert_eq!(jobs.len(), 2, "two durable links");
    assert!(jobs.contains(&old));
    let new = *jobs.iter().find(|&&job| job != old).expect("new job");
    let kind: String = sqlx::query_scalar("SELECT question_id FROM intake.intake_answer WHERE conversation_id = $1 AND choice = $2 AND question_id LIKE 'job.%'")
        .bind(id).bind(new.simple().to_string()).fetch_one(&mut *db).await.expect("new link");
    assert_eq!(kind, format!("job.{trade}.none"));
    association(db, id, new, words, second).await;
    assert_eq!(card_snapshot(db, old).await, card);
    assert_eq!(
        texts.iter().filter(|q| coverage(q)).count(),
        1,
        "one new coverage line"
    );
    if trade == "handyman" {
        assert!(
            texts.iter().any(|q| q.template == COUNT_ONE_TEMPLATE),
            "covered door repair"
        );
        assert!(
            askhava_intake::api::job_answers(db, new)
                .await
                .expect("new answers")
                .is_empty()
        );
    } else {
        assert!(texts.iter().any(|q| q.template == NOT_COVERED_TEMPLATE));
        assert_eq!(
            askhava_jobs::api::current(db, new)
                .await
                .expect("new job")
                .status
                .code(),
            "not_covered"
        );
    }
}
/// TD-INT-58: 1:59:59 after the last heard message joins even another trade.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_other_trade_inside_window_joins(mut db: Db) {
    let ids = approved(&mut db).await;
    let words = "the toilet runs and it is loud";
    assert_eq!(keyword_reading(words).trades, ["plumbing_repair"]);
    joins(&mut db, ids, words, 540 + 7199).await;
}
/// TD-INT-58: exactly 2:00:00, five of ten non-common words and same trade join.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_exact_boundary_half_joins(mut db: Db) {
    let ids = approved(&mut db).await;
    let message = overlap(&mut db, ids.1, ids.2, 5, 10).await;
    joins(&mut db, ids, &message, 540 + 7200).await;
}
/// TD-INT-58: exactly 2:00:00, 49 of 100 opens a separate same-trade job.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_exact_boundary_below_half_opens(mut db: Db) {
    let ids = approved(&mut db).await;
    let message = overlap(&mut db, ids.1, ids.2, 49, 100).await;
    opens(&mut db, ids, &message, 540 + 7200, "handyman").await;
}
/// TD-INT-58/D-5670: another trade outside the window opens; the current heard row is excluded.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_other_trade_outside_window_opens(mut db: Db) {
    let ids = approved(&mut db).await;
    opens(
        &mut db,
        ids,
        "the toilet runs and it is loud",
        540 + 7201,
        "plumbing_repair",
    )
    .await;
}
/// TD-INT-58: a pending ZIP question still consumes the answer rather than opening a job.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_waiting_question_keeps_precedence(mut db: Db) {
    setup(&mut db).await;
    let her = store_contact(
        &mut db,
        &vault(),
        &NewContact {
            phone: Some(SecretString::from("+19285550182".to_owned())),
            ..NewContact::default()
        },
    )
    .await
    .expect("contact");
    let first = sent(&mut db, her, DOOR, 0).await;
    assert!(first.iter().any(|q| q.template == ZIP_QUESTION_TEMPLATE));
    let id = request(&mut db, her).await;
    let before = links(&mut db, id).await;
    assert_eq!(before.len(), 1);
    let texts = sent(&mut db, her, "86403", 7201).await;
    assert_eq!(links(&mut db, id).await, before);
    assert!(
        texts.iter().any(coverage),
        "ZIP answer proceeds to coverage"
    );
    let zip: String = sqlx::query_scalar("SELECT p.zip FROM intake.property p JOIN intake.conversation c ON c.homeowner_id = p.homeowner_id WHERE c.id = $1 ORDER BY p.created_at DESC LIMIT 1")
        .bind(id).fetch_one(&mut *db).await.expect("stored ZIP");
    assert_eq!(zip, "86403");
}
/// TD-INT-58: a trade-bearing free-text answer belongs to the pending details question,
/// even after the join window. The real question bank consumes it and advances to photos.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_trade_text_answers_open_details_question(mut db: Db) {
    setup(&mut db).await;
    let new = NewContact {
        phone: Some(SecretString::from("+19285550183".to_owned())),
        ..NewContact::default()
    };
    let her = store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact");
    for (minute, words) in (0_i64..).zip([DOOR, "86403", "2", "door repair", "1", "not sure"]) {
        sent(&mut db, her, words, minute * 60).await;
    }
    let id = request(&mut db, her).await;
    let before = links(&mut db, id).await;
    assert_eq!(before.len(), 1);
    let answer = "the toilet runs and it is loud";
    assert_eq!(keyword_reading(answer).trades, ["plumbing_repair"]);
    let texts = sent(&mut db, her, answer, 300 + 7201).await;
    assert_eq!(links(&mut db, id).await, before);
    let answers = askhava_intake::api::job_answers(&mut db, before[0])
        .await
        .expect("answers");
    assert!(
        answers
            .iter()
            .any(|a| a.question == "details" && a.value == "text")
    );
    assert!(texts.iter().any(|q| q.template == PHOTO_ASK_TEMPLATE));
    assert!(!texts.iter().any(coverage));
}
/// INT-010/D-5670: the previous heard row, not the opening or approval time, restarts the window.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_previous_heard_restarts_window(mut db: Db) {
    let ids = approved(&mut db).await;
    joins(&mut db, ids, "the door rubs against its frame", 540 + 7100).await;
    joins(
        &mut db,
        ids,
        "the toilet runs and it is loud",
        540 + 7100 + 7199,
    )
    .await;
}
/// TD-INT-58, INT-022: a not-covered follow-up job is final, so a later covered text inside the
/// window joins the request's open job, never the closed one, and tells no new coverage.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_int_58_closed_follow_up_job_is_never_joined(mut db: Db) {
    let (her, id, old) = approved(&mut db).await;
    let toilet = "the toilet runs and it is loud";
    opens(
        &mut db,
        (her, id, old),
        toilet,
        540 + 7201,
        "plumbing_repair",
    )
    .await;
    let card = card_snapshot(&mut db, old).await;
    let door = "the door hinge squeaks too";
    assert_eq!(keyword_reading(door).trades, ["handyman"]);
    let texts = sent(&mut db, her, door, 540 + 7201 + 600).await;
    assert_eq!(request(&mut db, her).await, id);
    assert_eq!(links(&mut db, id).await.len(), 2, "no third job");
    assert!(!texts.iter().any(coverage), "no new job coverage");
    association(&mut db, id, old, door, 540 + 7201 + 600).await;
    assert_eq!(card_snapshot(&mut db, old).await, card);
}
