//! What opens a job, duplicates, exact answers, the name and address and the under-18 reply
//! (TD-INT-02, TD-INT-11, TD-INT-14, TD-INT-20: INT-007 to INT-012, INT-027, INT-032, INT-038).
//!
//! Pure cases call the rules; database cases run `receive_text` and the conversation functions on
//! a fresh database with fake IDs and fake text only. The two-trade cases are TD-INT-35's (T042).

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::{Language, render};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::types::Uuid;

use crate::api::{
    Answer, JobStart, Opened, Recorded, Taken, TextIn, ask_name_address, begin_job,
    consent_records, conversation, hear, joining_job, receive_text, record_answer,
    stop_if_under_18, take_name_address,
};
use crate::conversation::shows_business_intent;
use crate::conversation::text_unless_refused;
use crate::models::IntakeError;
use crate::rules::{
    AgeStop, Inbound, JOIN_WINDOW, NAME_ADDRESS_TEMPLATE, Settings, accepts_word_answer, age_stop,
    cancel_like, joins_open_job, opens_job, pick_option, split_name_address,
};
use crate::service::Queued;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + SignedDuration::from_mins(minute)
}

fn inbound(words: &str) -> Inbound<'_> {
    Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    }
}

fn text_in(contact: Uuid, minute: i64, inbound: Inbound<'_>) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(0x400 + minute as u128),
        contact,
        inbound,
        received_at: at(minute),
    }
}

/// A fake open request from one text, and the homeowner row's ID.
async fn open_request(db: &mut Db, who: u128, words: &str) -> (Uuid, Uuid) {
    let msg = text_in(Uuid::from_u128(who), 0, inbound(words));
    let handled = receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("open");
    let id = handled.conversation.expect("request");
    let row = conversation(db, id).await.expect("read").expect("row");
    (id, row.homeowner_id)
}

fn start<'a>(conversation: Uuid, words: &'a str, trade: &'a str, minute: i64) -> JobStart<'a> {
    JobStart {
        conversation,
        words,
        emergency: false,
        trade,
        at: at(minute),
    }
}

async fn answers(db: &mut Db, id: Uuid) -> Vec<(String, Option<String>)> {
    sqlx::query!(
        "SELECT question_id, choice FROM intake.intake_answer WHERE conversation_id = $1",
        id
    )
    .fetch_all(&mut **db)
    .await
    .expect("answers")
    .into_iter()
    .map(|r| (r.question_id, r.choice))
    .collect()
}

/// TD-INT-02 (INT-007, INT-008, D-138): "ME", a bare ZIP and "ok sure" open nothing, a cancel-like
/// message opens nothing even with an emergency word, and an emergency keyword opens at any length.
#[test]
fn td_int_02_short_and_cancel_like_messages_open_nothing() {
    for words in ["ME", "86403", "ok sure", "yes", ""] {
        assert!(!opens_job(words, false), "{words}");
    }
    assert!(opens_job("sink is leaking", false));
    assert!(opens_job("gas smell", true));
    assert!(opens_job("fuego", true));
    for words in [
        "cancel",
        "CANCEL my request please",
        "stop",
        "cancelar",
        "never mind the sink",
        "cancel the AC repair job now",
    ] {
        assert!(cancel_like(words), "{words}");
        assert!(!opens_job(words, false), "{words}");
    }
    assert!(!opens_job("cancel gas leak", true));
    assert!(!cancel_like("the leak will not stop and the floor is wet"));
    assert!(!cancel_like("baja presion de agua en la cocina"));
    assert!(!cancel_like("alto voltaje en el panel y huele a quemado"));
    assert!(opens_job(
        "the leak will not stop and the floor is wet",
        false
    ));
}

/// TD-INT-02 (INT-010): a second message within 1:59:59 joins; 2:00:00 does not (T042's rule).
#[test]
fn td_int_02_the_join_window_ends_at_two_hours() {
    let last = at(0);
    let secs = |s: i64| last + SignedDuration::from_secs(s);
    assert!(joins_open_job(last, secs(7199), JOIN_WINDOW));
    assert!(!joins_open_job(last, secs(7200), JOIN_WINDOW));
    assert!(!joins_open_job(last, secs(-1), JOIN_WINDOW));
    assert!(joins_open_job(
        last,
        secs(7200),
        SignedDuration::from_hours(3)
    ));
}

/// TD-INT-02 (INT-011, INT-012): "ok" inside "broke" is not an answer; word answers are accepted.
#[test]
fn td_int_02_answers_match_exactly_and_word_answers_count() {
    let options = [("yes", "ok"), ("no", "no"), ("ac", "ac")];
    assert_eq!(pick_option("ok", &options), Some("yes"));
    assert_eq!(pick_option("the AC one", &options), Some("ac"));
    assert_eq!(pick_option("Yes! ok", &[("yes", "yes")]), Some("yes"));
    assert_eq!(pick_option("my pipe broke", &options), None);
    assert_eq!(pick_option("no, ok fine", &options), Some("no"));
    for words in ["the AC one", "Yes!", "Maria", "my email is a@example.com"] {
        assert!(accepts_word_answer(words), "{words}");
    }
    assert!(!accepts_word_answer("  "));
}

/// TD-INT-02 (INT-007, INT-009, INT-032): the job-opening path refuses a short message, opens one
/// job per homeowner, property and trade, and opens the ALSO reply's second job for another trade.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_02_one_active_job_per_trade(mut db: Db) {
    let (id, _) = open_request(&mut db, 0xA1, "my sink is leaking").await;
    let me = begin_job(&mut db, &start(id, "ME", "plumbing", 1)).await;
    assert_eq!(me, Ok(Opened::Refused));
    let first = begin_job(&mut db, &start(id, "my sink is leaking", "plumbing", 2)).await;
    let Ok(Opened::Created(job)) = first else {
        panic!("{first:?}");
    };
    let again = begin_job(&mut db, &start(id, "the sink leaks again", "plumbing", 3)).await;
    assert_eq!(again, Ok(Opened::Existing(job)));
    let also = begin_job(&mut db, &start(id, "also the AC is warm", "hvac", 4)).await;
    assert!(matches!(also, Ok(Opened::Created(second)) if second != job));
    let bad = begin_job(&mut db, &start(id, "water is leaking", "Bad Trade", 5)).await;
    assert!(bad.is_err());
    let row = conversation(&mut db, id).await.expect("read").expect("row");
    assert_eq!(row.job_id, Some(job));
}

/// TD-INT-02 (INT-007, D-138): a one-word emergency message opens a job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_02_an_emergency_keyword_opens_a_job_at_any_length(mut db: Db) {
    let (id, _) = open_request(&mut db, 0xA2, "gas").await;
    let mut gas = start(id, "gas", "plumbing", 1);
    assert_eq!(begin_job(&mut db, &gas).await, Ok(Opened::Refused));
    gas.emergency = true;
    assert!(matches!(
        begin_job(&mut db, &gas).await,
        Ok(Opened::Created(_))
    ));
}

/// TD-INT-02 (INT-010): a message 1:59:59 after the last homeowner message joins the open job, even
/// as another trade; a message at 2:00:00 does not (T042's rule); a newer message restarts it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_02_a_follow_up_inside_the_window_joins(mut db: Db) {
    let (id, _) = open_request(&mut db, 0xA3, "my sink is leaking").await;
    let Ok(Opened::Created(job)) =
        begin_job(&mut db, &start(id, "my sink is leaking", "plumbing", 0)).await
    else {
        panic!("no job");
    };
    let last = at(0);
    for (secs, joined) in [(7199, Some(job)), (7200, None)] {
        let found = joining_job(
            &mut db,
            id,
            last + SignedDuration::from_secs(secs),
            JOIN_WINDOW,
        )
        .await;
        assert_eq!(found, Ok(joined), "{secs}");
    }
    let msg = text_in(Uuid::from_u128(0xA3), 60, inbound("and the AC is warm"));
    hear(&mut db, id, &msg).await.expect("heard");
    assert_eq!(
        joining_job(
            &mut db,
            id,
            at(60) + SignedDuration::from_secs(7199),
            JOIN_WINDOW
        )
        .await,
        Ok(Some(job))
    );
}

/// TD-INT-02 (INT-011, INT-012): an answer counts only for an open request, matched exactly; a
/// free-answer question takes any words and stores no text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_02_answers_count_only_for_an_open_request(mut db: Db) {
    let (id, _) = open_request(&mut db, 0xA4, "my sink is leaking").await;
    let options = [("yes", "ok"), ("ac", "ac")];
    let ask = |words, options| Answer {
        conversation: id,
        question: "which_one",
        options,
        words,
        reply: (Uuid::from_u128(0x900), at(1)),
    };
    let broke = record_answer(&mut db, &ask("my pipe broke", Some(&options))).await;
    assert_eq!(broke, Ok(Recorded::Unclear));
    let ac = record_answer(&mut db, &ask("the AC one", Some(&options))).await;
    assert_eq!(ac, Ok(Recorded::Stored("ac".into())));
    let free = record_answer(&mut db, &ask("my email is a@example.com", None)).await;
    assert_eq!(free, Ok(Recorded::Stored("text".into())));
    let stored = answers(&mut db, id).await;
    assert_eq!(stored.iter().filter(|(q, _)| q == "which_one").count(), 2);
    sqlx::query!(
        "UPDATE intake.conversation SET closed_at = opened_at WHERE id = $1",
        id
    )
    .execute(&mut *db)
    .await
    .expect("close");
    let late = record_answer(&mut db, &ask("the AC one", Some(&options))).await;
    assert_eq!(late, Ok(Recorded::Closed));
}

/// TD-INT-11, TD-INT-14 (INT-027, D-238, D-437): the question is not asked before the area check,
/// carries the who-sees-it line in both languages and asks nothing about owning or renting; the
/// answer is stored in the vault, nothing of it in `intake`.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_11_the_name_and_address_question_and_its_vault_answer(mut db: Db) {
    let key = SecretString::from("1:MTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTE=".to_owned());
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    let index = SecretString::from("1:MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjI=".to_owned());
    let vault = Vault::new(&key, &index, &url).expect("keys");
    let phone = Some(SecretString::from("928-555-0165".to_owned()));
    let new = NewContact {
        phone,
        ..NewContact::default()
    };
    let her = store_contact(&mut db, &vault, &new).await.expect("contact");
    let (id, homeowner) = open_request(&mut db, her.as_u128(), "my sink is leaking").await;
    let msg = text_in(her, 5, inbound("86403"));
    let early = ask_name_address(&mut db, &secret(), &msg, id, false).await;
    assert_eq!(early, Ok(None));
    sqlx::query!(
        "INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) \
         VALUES ($1, $2, 'lake_havasu_city', now())",
        homeowner,
        her
    )
    .execute(&mut *db)
    .await
    .expect("property");
    let asked = ask_name_address(&mut db, &secret(), &msg, id, false).await;
    assert_eq!(
        asked.expect("ask").map(|q| q.template),
        Some(NAME_ADDRESS_TEMPLATE)
    );
    for language in [Language::En, Language::Es] {
        let text = render(NAME_ADDRESS_TEMPLATE, language, true, &[])
            .expect("render")
            .body;
        let line = if language == Language::En {
            "Only the business you pick gets this, after you pick it. We never ask about immigration status or ID."
        } else {
            "Solo el negocio que usted elija recibe estos datos, después de que lo elija."
        };
        assert!(text.contains(line), "{text}");
        for word in ["own", "rent", "landlord", "alquil", "propietario"] {
            assert!(!text.to_lowercase().contains(word), "{text}");
        }
    }
    let raw = SecretString::from("Zelda 12 Test Street".to_owned());
    let inbox = (id, Uuid::from_u128(0x901));
    let taken = take_name_address(&mut db, &vault, inbox, &raw, at(6)).await;
    let Ok(Taken::Stored(contact)) = taken else {
        panic!("{taken:?}");
    };
    let kept = answers(&mut db, id).await;
    let hex = contact.simple().to_string();
    assert!(kept.contains(&("address_contact".to_owned(), Some(hex))));
    let text = format!("{kept:?}").to_lowercase();
    assert!(!text.contains("zelda") && !text.contains("test street"));
    let none = SecretString::from("Zelda".to_owned());
    let again = take_name_address(&mut db, &vault, inbox, &none, at(7)).await;
    assert_eq!(again, Ok(Taken::Again));
    assert_eq!(
        split_name_address("Zelda Q 12 Test St"),
        Some(("Zelda Q".into(), "12 Test St".into()))
    );
}

/// TD-INT-20 (INT-038): the stated-age and school rules, and someone else's age as a normal request.
#[test]
fn td_int_20_age_rules() {
    for (words, stop) in [
        ("I'm 15 and our sink leaks", AgeStop::Under18),
        ("I am 16 years old", AgeStop::Under18),
        ("tengo 15 años", AgeStop::Under18),
        ("im in high school and the sink leaks", AgeStop::Under18),
        ("I'm in middle school", AgeStop::Under18),
        ("I go to junior high", AgeStop::Under18),
        ("I'm 11", AgeStop::Under13),
        ("tengo 12 años", AgeStop::Under13),
    ] {
        assert_eq!(age_stop(words), Some(stop), "{words}");
    }
    for words in [
        "my 15-year-old broke the door",
        "I'm 45 and the AC is out",
        "I'm 15 minutes away",
        "my son is in high school and the sink leaks",
        "the high school gym roof leaks",
        "I'm 18",
        "tengo 2 y uno no enfria",
        "tengo 3 en la sala y no enfria",
        "I live near the high school and my AC is out",
        "the kids go to the high school and the AC is out",
    ] {
        assert_eq!(age_stop(words), None, "{words}");
    }
}

/// TD-INT-20 (INT-038, INT-004, D-385): "I'm 15 and our sink leaks" gets one under-18 reply and
/// the request closes with no job; "I'm 15 and I smell gas" gets the 911 text first; "I'm 11" is
/// deleted except the consent record; "my 15-year-old broke the door" is a normal request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_20_an_under_18_sender_gets_one_reply_and_the_request_closes(mut db: Db) {
    let settings = Settings::default();
    let words = "I'm 15 and our sink leaks";
    let msg = text_in(Uuid::from_u128(0xB1), 0, inbound(words));
    let handled = receive_text(&mut db, &secret(), &msg, settings)
        .await
        .expect("open");
    let id = handled.conversation.expect("request");
    let stop = stop_if_under_18(&mut db, &secret(), &msg, id, false)
        .await
        .expect("stop");
    let (kind, first) = stop.expect("age stop");
    assert_eq!(
        (kind, first.as_ref().map(|q| q.template)),
        (AgeStop::Under18, Some("under_18"))
    );
    let again = stop_if_under_18(&mut db, &secret(), &msg, id, false)
        .await
        .expect("again");
    // One reply in all: the repeat stop holds and names the same outbox row; the row count itself
    // is checked across schemas in `td_int_62_the_same_inbound_twice_writes_one_outbox_row`.
    assert_eq!(
        again.map(|(s, q)| (s, q.map(|q| q.outbox_id))),
        Some((AgeStop::Under18, first.map(|q| q.outbox_id)))
    );
    let row = conversation(&mut db, id).await.expect("read").expect("row");
    assert!(row.closed_at.is_some() && row.job_id.is_none());
    assert_eq!(
        begin_job(&mut db, &start(id, words, "plumbing", 1)).await,
        Ok(Opened::Refused)
    );

    let gas = Inbound {
        emergency: true,
        ..inbound("I'm 15 and I smell gas")
    };
    let msg = text_in(Uuid::from_u128(0xB2), 0, gas);
    let handled = receive_text(&mut db, &secret(), &msg, settings)
        .await
        .expect("gas");
    let order: Vec<_> = handled.texts.iter().map(|q| q.template).collect();
    assert_eq!(order, ["emergency_911", "consent"]);
    let gas_id = handled.conversation.expect("request");
    let stop = stop_if_under_18(&mut db, &secret(), &msg, gas_id, false)
        .await
        .expect("stop");
    assert_eq!(
        stop.and_then(|(_, q)| q).map(|q| q.template),
        Some("under_18")
    );

    let young = text_in(Uuid::from_u128(0xB3), 0, inbound("I'm 11"));
    let handled = receive_text(&mut db, &secret(), &young, settings)
        .await
        .expect("young");
    let young_id = handled.conversation.expect("request");
    let ids = (young_id, Uuid::from_u128(0x902));
    crate::models::insert_answer(&mut db, ids, ("how_soon", "today"), at(1))
        .await
        .expect("answer");
    let stop = stop_if_under_18(&mut db, &secret(), &young, young_id, false)
        .await
        .expect("stop");
    assert_eq!(stop.map(|(s, _)| s), Some(AgeStop::Under13));
    assert!(answers(&mut db, young_id).await.is_empty());
    let records = consent_records(&mut db, young_id).await.expect("records");
    assert_eq!(records.len(), 1);

    let other = text_in(
        Uuid::from_u128(0xB4),
        0,
        inbound("my 15-year-old broke the door"),
    );
    let handled = receive_text(&mut db, &secret(), &other, settings)
        .await
        .expect("other");
    let other_id = handled.conversation.expect("request");
    let none = stop_if_under_18(&mut db, &secret(), &other, other_id, false).await;
    assert_eq!(none, Ok(None));
    assert!(matches!(
        begin_job(
            &mut db,
            &start(other_id, "my 15-year-old broke the door", "carpentry", 1)
        )
        .await,
        Ok(Opened::Created(_))
    ));
}

/// A fake queued INT-038 text (no real outbox row; the helper never reads the database).
fn fake_under_18() -> Queued {
    Queued {
        outbox_id: Uuid::from_u128(0x0872_0001),
        template: "under_18",
    }
}

/// INT-038, PRIV-008, D-5982: a text the consent guard refused is no text, so the stop still
/// closes and purges; never an error that rolls the stop back.
#[test]
fn d_5982_a_refused_age_stop_text_is_none() {
    assert_eq!(text_unless_refused(Err(IntakeError::NoConsent)), Ok(None));
}

/// INT-038, D-5982: a database failure still rolls the stop back.
#[test]
fn d_5982_a_database_error_still_rolls_the_stop_back() {
    assert_eq!(
        text_unless_refused(Err(IntakeError::Database)),
        Err(IntakeError::Database)
    );
}

/// INT-038, D-5982: an outbox failure is not a refusal and still rolls the stop back.
#[test]
fn d_5982_an_outbox_error_still_rolls_the_stop_back() {
    assert_eq!(
        text_unless_refused(Err(IntakeError::Outbox)),
        Err(IntakeError::Outbox)
    );
}

/// INT-038, D-5982: a queued text passes through unchanged; the helper never makes one.
#[test]
fn d_5982_a_queued_age_stop_text_passes_through() {
    let queued = fake_under_18();
    assert_eq!(text_unless_refused(Ok(queued)), Ok(Some(queued)));
}

/// `text` with the brand file's names in place of its brand tokens, the Spanish names when
/// `spanish` (WORD-001, WORD-008, D-1932).
fn branded(text: &str, spanish: bool) -> String {
    laftly_core::api::brand()
        .fill(text, spanish)
        .expect("the brand fills")
}

/// TD-INT-20 (INT-038): the Spanish reply stays Spanish while Spanish conversations are off.
#[test]
fn td_int_20_the_spanish_reply_stays_on() {
    let es = render("under_18", Language::Es, false, &[])
        .expect("render")
        .body;
    assert_eq!(
        es,
        branded(
            "{brand_short}: Lo sentimos, debe tener 18 años o más para usar {brand}. Pídale a su madre, a su padre o a otro adulto que nos escriba.",
            true
        )
    );
    let en = render("under_18", Language::En, false, &[])
        .expect("render")
        .body;
    assert_eq!(
        en,
        branded(
            "{brand_short}: Sorry, you must be 18 or older to use {brand}. Please ask a parent or adult to text us.",
            false
        )
    );
}

/// TD-INT-20 (INT-038): the stop cancels the job the request opened, and a closed request no
/// longer blocks a new job or the INT-010 join (INT-009).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_20_the_stop_cancels_the_job_and_frees_the_trade(mut db: Db) {
    let (id, _) = open_request(&mut db, 0xC1, "I'm 15 and our sink leaks").await;
    let opened = begin_job(&mut db, &start(id, "our sink leaks badly", "plumbing", 1)).await;
    let Ok(Opened::Created(job)) = opened else {
        panic!("{opened:?}");
    };
    let msg = text_in(
        Uuid::from_u128(0xC1),
        2,
        inbound("I'm 15 and our sink leaks"),
    );
    let stop = stop_if_under_18(&mut db, &secret(), &msg, id, false)
        .await
        .expect("stop");
    assert!(stop.is_some());
    let status = laftly_jobs::api::current(&mut db, job).await.expect("job");
    assert!(status.status.code() == "cancelled");
    assert_eq!(
        joining_job(&mut db, id, at(3), SignedDuration::from_hours(2)).await,
        Ok(None)
    );
    let (next, _) = open_request(&mut db, 0xC1, "my sink is leaking again").await;
    let again = begin_job(&mut db, &start(next, "my sink is leaking", "plumbing", 4)).await;
    assert!(
        matches!(again, Ok(Opened::Created(new)) if new != job),
        "{again:?}"
    );
}

/// TD-INT-02 (INT-009): a job opened before the area check and one after are one active job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_02_a_job_before_and_after_the_area_check_is_one_job(mut db: Db) {
    let (id, homeowner) = open_request(&mut db, 0xC3, "my sink is leaking").await;
    let first = begin_job(&mut db, &start(id, "my sink is leaking", "plumbing", 1)).await;
    let Ok(Opened::Created(job)) = first else {
        panic!("{first:?}");
    };
    sqlx::query!(
        "INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) \
         VALUES ($1, $2, 'lake_havasu_city', now())",
        homeowner,
        Uuid::from_u128(0xC3)
    )
    .execute(&mut *db)
    .await
    .expect("property");
    let second = begin_job(&mut db, &start(id, "the sink still leaks", "plumbing", 2)).await;
    assert_eq!(second, Ok(Opened::Existing(job)));
}

/// TD-INT-11 (INT-027): asking again after an answer with no street number sends a second text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_11_a_re_ask_sends_again(mut db: Db) {
    let (id, homeowner) = open_request(&mut db, 0xC4, "my sink is leaking").await;
    sqlx::query!(
        "INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) \
         VALUES ($1, $2, 'lake_havasu_city', now())",
        homeowner,
        Uuid::from_u128(0xC4)
    )
    .execute(&mut *db)
    .await
    .expect("property");
    let one = TextIn {
        inbox_id: Uuid::from_u128(0x911),
        ..text_in(Uuid::from_u128(0xC4), 5, inbound("x"))
    };
    let two = TextIn {
        inbox_id: Uuid::from_u128(0x912),
        ..one
    };
    let a = ask_name_address(&mut db, &secret(), &one, id, false).await;
    let b = ask_name_address(&mut db, &secret(), &two, id, false).await;
    let (Ok(Some(a)), Ok(Some(b))) = (a, b) else {
        panic!("no ask");
    };
    assert_ne!(a.outbox_id, b.outbox_id);
}

/// L-1875, INT-007, INT-008: "stop" may describe the repair. An explicit
/// cancellation or a separate STOP command still prevents opening a job.
#[test]
fn short_repair_descriptions_are_not_stop_commands() {
    for words in [
        "Please stop the leak!",
        "stop the leak",
        "The leak won't stop",
        "Faucet doesn’t stop.",
        "Water won’t stop",
        "leak will not stop",
        "Faucet won’t stop dripping",
        "stop the water leak",
        "Stop the dripping",
        "Parar la fuga",
        "stop sign is down",
    ] {
        assert!(!cancel_like(words), "{words}");
        assert!(opens_job(words, false), "{words}");
    }
    for words in [
        "STOP",
        "please stop",
        "stop my request",
        "please cancel my request",
        "cancel the leak",
        "stop the leak repair",
        "stop texting me",
        "STOP. The leak",
        "stop the leak, cancel",
        "nevermind leak won't stop",
        "cancel leak won't stop",
    ] {
        assert!(cancel_like(words), "{words}");
        assert!(!opens_job(words, true), "{words}");
    }
    assert!(!opens_job("stop leaking", false));
    let mut opted_out = inbound("please stop the leak");
    opted_out.opt_out = true;
    let plan = crate::rules::plan(false, &opted_out, Settings::default());
    assert!(plan.texts.is_empty());
    assert_eq!(plan.then, crate::rules::Then::Nothing);
}

/// The initial repair opens once and a follow-up for that trade finds it again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn short_leak_request_opens_one_job(mut db: Db) {
    let words = "please stop the leak";
    let (id, _) = open_request(&mut db, 0x1875, words).await;
    let first = begin_job(&mut db, &start(id, words, "plumbing", 1)).await;
    let Ok(Opened::Created(job)) = first else {
        panic!("{first:?}");
    };
    let again = start(id, "The leak won't stop", "plumbing", 2);
    assert_eq!(begin_job(&mut db, &again).await, Ok(Opened::Existing(job)));
    let stop = start(id, "stop my request", "plumbing", 3);
    assert_eq!(begin_job(&mut db, &stop).await, Ok(Opened::Refused));
}

/// L-1648, INT-020, D-7632: a business phrase she refuses is no business intent, so her request opens;
/// a business that says "why don't you" or negates something else still is.
#[test]
fn a_refused_business_phrase_is_no_business_intent() {
    for words in [
        "dont put me on your list, just fix my AC",
        "Please don't add me to your list. My sink leaks",
        "I'm not looking for leads, I need a plumber",
        "I don't want to get on your list, I need my AC fixed",
        "don't want you to send me jobs, I need a roofer",
        "no soy contratista, necesito un plomero",
        "no quiero registrar mi negocio, tengo una fuga",
    ] {
        assert!(!shows_business_intent(words), "{words}");
    }
    for words in [
        "put me on your list",
        "why don't you send me jobs",
        "can't you add me to your list?",
        "I can't get on your list",
        "we cannot get on your list, help",
        "No, I'm a contractor",
        "no im a contractor",
        "I'm not a homeowner, I'm a contractor",
        "not enough work, send me leads",
        "dont put me on hold, put me on your list",
        "No, soy contratista",
        "soy contratista",
    ] {
        assert!(shows_business_intent(words), "{words}");
    }
}

/// L-1874, INT-007, INT-008, D-7632: "don't forget it" asks for the repair; "forget it" still cancels.
#[test]
fn dont_forget_it_is_no_cancellation() {
    for words in [
        "need a plumber, dont forget it is leaking",
        "I need a plumber, don't forget it is leaking",
        "Do not forget it, the sink still leaks",
    ] {
        assert!(!cancel_like(words), "{words}");
        assert!(opens_job(words, false), "{words}");
    }
    for words in [
        "forget it, I fixed the sink",
        "it still doesn't. Forget it please",
        "if you don't, forget it all",
        "don't forget it is leaking, no, forget it",
        "don't come, never mind the sink",
        "olvidalo, ya no gotea",
    ] {
        assert!(cancel_like(words), "{words}");
        assert!(!opens_job(words, true), "{words}");
    }
}

/// INT-023, INT-037. With no timing answer, an emergency keyword shortens
/// the call-back deadline even when a beep question is the latest event.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn callback_urgency_uses_any_non_beep_event(mut db: Db) {
    use crate::handlers::request_urgent;
    use crate::models::insert_event;

    let (id, _) = open_request(&mut db, 0x402, "The kitchen tap needs a new washer").await;
    assert_eq!(request_urgent(&mut db, id).await, Ok(false));
    for (minute, matched, urgent) in [
        (1, "beep_question", false),
        (2, "gas", true),
        (3, "beep_question", true),
    ] {
        insert_event(
            &mut db,
            (id, Uuid::from_u128(0x800 + minute as u128)),
            matched,
            None,
            at(minute),
        )
        .await
        .expect("event");
        assert_eq!(request_urgent(&mut db, id).await, Ok(urgent));
    }
}
