//! T878; TD-INT-59, TD-INT-60; D-5995, D-5997, D-6037, D-6101.
//! Real verified web chat, database storage and timer; fake data only.
//! Use T860's verified page renderer, not the legacy SMS dispatch.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::date;
use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_core::api::{Claimed, IdSecret};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    CARDS_APPROVED_KIND, ChatError, ChatIn, ChatSettings, Checked, CodeStep, JobTextKeys,
    JobTextStep, PAGE_CARD_TIMER_KIND, Queued, RawReply, TextIn, chat_contact, chat_message,
    check_code_replay, consent_records, job_text_step, parse_job_text, receive_text,
    run_page_card_timer_at, send_code, start_chat, store_web_update_address,
    web_dispatch_rendered_with_number,
};
use laftly_licensing::api::import_city_list;
use laftly_messaging::api::{
    Language, MailboxKind, PostalAddress, RevokeChannel, SendWindow, UpdateChannel, send_window,
    set_update_footer, suppress,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::{InboundWords, Vault, read_inbound_for};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use std::collections::BTreeSet;

const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\nCL-7321,Sample Fixit One LLC,,,2019-03-04\n";
const ASK: &str = "web_updates_ask";
const EMAIL: &str = "web_updates_email_ask";
const SAVED: &str = "web_updates_saved";
const SKIP: &str = "web_updates_skip";
const UNAVAILABLE: &str = "web_updates_text_unavailable";
const ADDRESS: &str = "Zelda Test, 12 Test St";
const MAIL: &str = "zelda@example.com";
const PHONE: &str = "+19285550181";
const LIVE: &str = "+19285550199";
const TEXT_HOW: &str = "web_updates_text_how";
const NOW: &str = "web_updates_email_now";

/// No provider is contacted.
struct FakeVerify;
impl CodeStep for FakeVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Accept the send locally.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Check only the fake code.
    async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == "246810")
    }
}

/// Fixed test time; no sleeps.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T11:00:00-07:00".parse().expect("time");
    start + SignedDuration::from_mins(minute)
}
/// Fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}
/// Fake vault keys as in intake_order_card.rs.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x75), &key(0x76), &url).expect("vault")
}
/// A single fake session per isolated database.
fn key() -> SecretString {
    SecretString::from("fake-session-key-t878".to_owned())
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
    .bind(Uuid::new_v4())
    .execute(&mut *db)
    .await
    .expect("signed up as a handyman");
    let owner = add_owner(db, b, Uuid::new_v4(), before).await;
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
}

/// The verified contact, its web chat session and its request.
async fn page_ids(db: &mut PgConnection) -> (Uuid, Uuid, Uuid) {
    let contact = chat_contact(db, &key())
        .await
        .expect("contact")
        .expect("verified");
    let (session, request): (Uuid, Uuid) = sqlx::query_as(
        "SELECT id, conversation_id FROM intake.web_chat_session WHERE contact_id = $1",
    )
    .bind(contact)
    .fetch_one(&mut *db)
    .await
    .expect("verified session");
    (contact, session, request)
}
/// Drive the actual public raw web entry point, keeping the same ID on exact retries.
async fn turn(db: &mut PgConnection, words: &str, minute: i64) -> String {
    turn_with(db, words, minute, None).await
}
/// As [`turn`], with the resolved public homeowner texting number while texting is live.
async fn turn_with(
    db: &mut PgConnection,
    words: &str,
    minute: i64,
    number: Option<&str>,
) -> String {
    let replies = replies(db, words, minute, number).await;
    let names: Vec<_> = replies.iter().map(|(t, _)| *t).collect();
    names.join(" ")
}
/// The page replies of one turn: template and rendered body.
async fn replies(
    db: &mut PgConnection,
    words: &str,
    minute: i64,
    number: Option<&str>,
) -> Vec<(&'static str, String)> {
    let raw = SecretString::from(words.to_owned());
    let v = vault();
    let (contact, session, request) = page_ids(db).await;
    let lists = InboundWords {
        emergency: &[],
        opt_out: &[],
        help: &[],
        start: &[],
    };
    let read = read_inbound_for(db, &v, contact, words, &lists)
        .await
        .expect("scrub");
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x878000 + minute as u128),
        contact,
        inbound: Inbound {
            words: read.text.as_str(),
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    let (answer, _) = web_dispatch_rendered_with_number(
        db,
        (session, request),
        (
            &msg,
            RawReply {
                raw: &raw,
                vault: &v,
            },
            &secret(),
        ),
        Settings::default(),
        number,
        |_| Ok(((), at(minute))),
    )
    .await
    .expect("web turn");
    answer
        .replies
        .into_iter()
        .map(|r| (r.template, r.body))
        .collect()
}

/// Send and check the Verify code, replaying her first words; returns the request.
async fn verify(db: &mut PgConnection) -> Uuid {
    let phone = SecretString::from(PHONE.to_owned());
    send_code(db, (&vault(), &FakeVerify), &key(), &phone, at(1))
        .await
        .expect("send");
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let said = SecretString::from("you my front door is sticking badly".to_owned());
    let (checked, _) = check_code_replay(
        db,
        (&secret(), &vault(), &FakeVerify),
        &key(),
        (&phone, "246810", Some(&said)),
        (settings, at(2)),
    )
    .await
    .expect("check");
    let Checked::Verified(id, queued) = checked else {
        panic!("not verified")
    };
    setup_texts(db, &queued).await;
    id
}
/// Open through Verify and progress through the same steps as TD-INT-47's door fixture.
async fn before_address(db: &mut PgConnection) -> (Uuid, Uuid) {
    before_address_on(db, "2").await
}
/// As [`before_address`], with her how-soon answer (`1` is the emergency path).
async fn before_address_on(db: &mut PgConnection, soon: &str) -> (Uuid, Uuid) {
    setup(db).await;
    start_chat(db, &key(), None, at(0)).await.expect("session");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x878000),
        words: "my front door is sticking badly",
        received_at: at(0),
    };
    chat_message(db, &secret(), &key(), &first, Settings::default())
        .await
        .expect("first");
    let id = verify(db).await;
    let contact = chat_contact(db, &key())
        .await
        .expect("contact")
        .expect("set");
    for (i, words) in [
        "86403",
        soon,
        "door repair",
        "1",
        "not sure",
        "it sticks at the top",
        "no",
    ]
    .into_iter()
    .enumerate()
    {
        turn(db, words, 3 + i as i64).await;
    }
    (id, contact)
}
/// Assert a reply contains a template without leaking the reply in the failure output.
fn has(reply: &str, template: &str) {
    assert!(
        reply.contains(template),
        "missing expected template {template}"
    );
}
/// Drive to the regular choice prompt, ensuring card precedes it.
async fn choice(db: &mut PgConnection) -> (Uuid, Uuid) {
    let pair = before_address(db).await;
    let reply = turn(db, ADDRESS, 10).await;
    has(&reply, ASK);
    // T860's current template name, or its page-specific successor: verify the rendered ordering.
    let card = reply
        .find("card_shown")
        .or_else(|| reply.find("card_link"))
        .expect("card precedes choice");
    assert!(card < reply.find(ASK).expect("choice"));
    no_text(db, pair.1).await;
    pair
}
/// Return the explicit channel, absent if never set, and both sealed address counts.
async fn state(db: &mut PgConnection, contact: Uuid) -> (Option<String>, i64, i64) {
    sqlx::query_as("SELECT (SELECT channel FROM messaging.update_channel WHERE recipient_id = $1), (SELECT count(*) FROM privacy.update_email WHERE contact_id = $1 AND source = 'web_chat'), (SELECT count(*) FROM privacy.conversation_email WHERE contact_id = $1)")
        .bind(contact).fetch_one(db).await.expect("choice state")
}
/// Both address rows are ciphertext, not the submitted email.
async fn sealed(db: &mut PgConnection, contact: Uuid) {
    let safe: bool = sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM privacy.update_email WHERE contact_id = $1 AND email = $2) AND NOT EXISTS (SELECT 1 FROM privacy.conversation_email WHERE contact_id = $1 AND email = $2)")
        .bind(contact).bind(MAIL.as_bytes()).fetch_one(db).await.expect("sealed");
    assert!(safe);
}
/// Set aside what the code check queued before step 11a: at most the consent text, which T801
/// (after this task) removes from the web code check (CON-005, D-6657); 11a adds nothing to it.
async fn setup_texts(db: &mut PgConnection, queued: &[Queued]) {
    let consent = laftly_intake::api::rules::consent_template(false);
    assert!(queued.len() <= 1 && queued.iter().all(|q| q.template == consent));
    let ids: Vec<Uuid> = queued.iter().map(|q| q.outbox_id).collect();
    sqlx::query("CREATE TEMP TABLE setup_outbox AS SELECT unnest($1::uuid[]) AS id")
        .bind(&ids)
        .execute(db)
        .await
        .expect("setup texts");
}
/// No homeowner outbox row after the code check's own, regardless of template.
async fn no_text(db: &mut PgConnection, contact: Uuid) {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND id NOT IN (SELECT id FROM setup_outbox)",
    )
    .bind(contact)
    .fetch_one(db)
    .await
    .expect("outbox");
    assert_eq!(count, 0);
}
/// One web consent only; choosing a channel is not carrier consent.
async fn web_only(db: &mut PgConnection, id: Uuid) {
    let rows = consent_records(db, id).await.expect("records");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].channel, "web_chat");
}
/// The card timer's complete database snapshot; a re-show cannot restart it.
async fn timers(db: &mut PgConnection) -> Vec<serde_json::Value> {
    sqlx::query_scalar(
        "SELECT to_jsonb(t) FROM core.task t WHERE kind LIKE 'intake.%card%timer%' ORDER BY id",
    )
    .fetch_all(db)
    .await
    .expect("timers")
}
/// The request's one page card timer task, as the worker claims it.
async fn timer_task(db: &mut PgConnection) -> Claimed {
    let (id, payload): (i64, serde_json::Value) =
        sqlx::query_as("SELECT id, payload FROM core.task WHERE kind = $1")
            .bind(PAGE_CARD_TIMER_KIND)
            .fetch_one(db)
            .await
            .expect("page timer task");
    Claimed {
        id,
        kind: PAGE_CARD_TIMER_KIND.to_owned(),
        payload,
        attempts: 1,
    }
}
/// Fake job text keys.
fn keys() -> JobTextKeys {
    JobTextKeys::new(
        IdSecret::new(1, secret()).expect("secret"),
        secret(),
        vault(),
    )
}
/// Her email channel from an earlier explicit choice (T892's store); returns the state it left.
async fn existing_email(db: &mut PgConnection, contact: Uuid) -> (Option<String>, i64, i64) {
    let v = vault();
    let stored = store_web_update_address(db, &v, contact, MAIL, UpdateChannel::Email, at(10));
    assert!(stored.await.expect("earlier email"));
    let before = state(db, contact).await;
    assert_eq!(before.0.as_deref(), Some("email"));
    before
}
/// No explicit choice or address.
async fn empty(db: &mut PgConnection, contact: Uuid) {
    assert_eq!(state(db, contact).await, (None, 0, 0));
    no_text(db, contact).await;
}

/// T878, TD-INT-59/60: regular card then choice once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn regular_card_then_choice_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    let timer = timers(&mut db).await;
    assert_eq!(timer.len(), 1);
    let reply = turn(&mut db, "  sKiP!  ", 11).await;
    has(&reply, SKIP);
    assert!(!reply.contains(ASK));
    assert_eq!(timers(&mut db).await, timer);
    let reply = turn(&mut db, "1", 12).await;
    assert!(!reply.contains(EMAIL));
    empty(&mut db, contact).await;
    web_only(&mut db, id).await;
}

/// T878, TD-INT-59/60: email stores both sealed addresses.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn email_stores_both_sealed_addresses(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    empty(&mut db, contact).await;
    has(&turn(&mut db, MAIL, 12).await, SAVED);
    assert_eq!(
        state(&mut db, contact).await,
        (Some("email".to_owned()), 1, 1)
    );
    sealed(&mut db, contact).await;
    no_text(&mut db, contact).await;
    web_only(&mut db, id).await;
}

/// T878, TD-INT-59/60: bare email at choice is saved.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn bare_email_at_choice_is_saved(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    let reply = turn(&mut db, MAIL, 11).await;
    has(&reply, SAVED);
    assert!(!reply.contains(EMAIL));
    assert_eq!(
        state(&mut db, contact).await,
        (Some("email".to_owned()), 1, 1)
    );
    web_only(&mut db, id).await;
    no_text(&mut db, contact).await;
}

/// T878, TD-INT-59/60: bare email outside choice is not saved.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn bare_email_outside_choice_is_not_saved(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = before_address(&mut db).await;
    turn(&mut db, MAIL, 10).await;
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: bad email once then drop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn bad_email_once_then_drop(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    has(
        &turn(&mut db, "not an email", 12).await,
        "web_updates_email_bad",
    );
    let reply = turn(&mut db, "still not an email", 13).await;
    has(&reply, "web_updates_email_dropped");
    has(&reply, SKIP);
    assert!(!reply.contains(EMAIL));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: both when texting unavailable.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn both_when_texting_unavailable(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    has(&turn(&mut db, "3", 11).await, EMAIL);
    let reply = turn(&mut db, MAIL, 12).await;
    has(&reply, SAVED);
    has(&reply, "web_updates_texts_not_yet");
    assert_eq!(
        state(&mut db, contact).await,
        (Some("both".to_owned()), 1, 1)
    );
    sealed(&mut db, contact).await;
    web_only(&mut db, id).await;
    no_text(&mut db, contact).await;
    let job = timer_task(&mut db).await.payload["job"].clone();
    let version: i32 = sqlx::query_scalar("SELECT version FROM jobs.job WHERE id = $1::uuid")
        .bind(job.as_str().expect("job"))
        .fetch_one(&mut *db)
        .await
        .expect("version");
    let payload = serde_json::json!({"job": job, "version": version,
        "template": "first_quote", "values": {"job": 1001}});
    let text = parse_job_text(&payload).expect("payload");
    let postal = PostalAddress::new("PO Box 0878, Sample City, AZ 86400", MailboxKind::PoBox);
    set_update_footer(postal.expect("postal"));
    let step = job_text_step(&mut db, &keys(), &text, at(13)).await;
    let step = step.expect("step");
    assert!(matches!(step, JobTextStep::Queued(_)), "{step:?}");
    let emails: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM messaging.email_outbox WHERE recipient_id = $1 AND template_id = 'update.first_quote'",
    )
    .bind(contact)
    .fetch_one(&mut *db)
    .await
    .expect("emails");
    assert_eq!(emails, 1);
    no_text(&mut db, contact).await;
}

/// T878, TD-INT-59/60: text unavailable then email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_unavailable_then_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    has(&turn(&mut db, "2", 11).await, UNAVAILABLE);
    empty(&mut db, contact).await;
    has(&turn(&mut db, "1", 12).await, EMAIL);
    has(&turn(&mut db, MAIL, 13).await, SAVED);
    assert_eq!(
        state(&mut db, contact).await,
        (Some("email".to_owned()), 1, 1)
    );
    web_only(&mut db, id).await;
    no_text(&mut db, contact).await;
}

/// T878, TD-INT-59/60: text unavailable then skip.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_unavailable_then_skip(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "2", 11).await, UNAVAILABLE);
    has(&turn(&mut db, "SKIP", 12).await, SKIP);
    empty(&mut db, contact).await;
    assert!(!turn(&mut db, "1", 13).await.contains(EMAIL));
}

/// T878, TD-INT-59/60: text unavailable second nonanswer closes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_unavailable_second_nonanswer_closes(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "2", 11).await, UNAVAILABLE);
    let reply = turn(&mut db, "not now", 12).await;
    assert!(!reply.contains("web_updates_"));
    assert!(!turn(&mut db, "1", 13).await.contains(EMAIL));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: skip at email prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn skip_at_email_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "3", 11).await, EMAIL);
    has(&turn(&mut db, "SKIP", 12).await, SKIP);
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: exact retry choice and email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn exact_retry_choice_and_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    turn(&mut db, "1", 11).await;
    empty(&mut db, contact).await;
    has(&turn(&mut db, MAIL, 12).await, SAVED);
    let row: Uuid = sqlx::query_scalar("SELECT id FROM privacy.update_email WHERE contact_id = $1")
        .bind(contact)
        .fetch_one(&mut *db)
        .await
        .expect("address");
    turn(&mut db, MAIL, 12).await;
    let after: Uuid =
        sqlx::query_scalar("SELECT id FROM privacy.update_email WHERE contact_id = $1")
            .bind(contact)
            .fetch_one(&mut *db)
            .await
            .expect("address");
    assert_eq!(row, after);
    assert_eq!(
        state(&mut db, contact).await,
        (Some("email".to_owned()), 1, 1)
    );
    web_only(&mut db, id).await;
    no_text(&mut db, contact).await;
}

/// T878, TD-INT-59/60: leaving choice keeps timer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn leaving_choice_keeps_timer(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let before = timers(&mut db).await;
    assert_eq!(before.len(), 1);
    has(&turn(&mut db, "1", 11).await, EMAIL);
    assert_eq!(timers(&mut db).await, before);
    empty(&mut db, contact).await;
}

/// T878, INT-050, D-5997: an answer after the card's timer fired is still taken and stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn answer_after_timer_fired_is_stored(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    let task = timer_task(&mut db).await;
    run_page_card_timer_at(pool.clone(), task, at(41))
        .await
        .expect("timer");
    let sent: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(CARDS_APPROVED_KIND)
        .fetch_one(&mut *db)
        .await
        .expect("approved");
    assert_eq!(sent, 1);
    has(&turn(&mut db, "1", 42).await, EMAIL);
    has(&turn(&mut db, MAIL, 43).await, SAVED);
    assert_eq!(
        state(&mut db, contact).await,
        (Some("email".to_owned()), 1, 1)
    );
    web_only(&mut db, id).await;
    no_text(&mut db, contact).await;
}

/// T878, TD-INT-59/60: edit at choice closes choice.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn edit_at_choice_closes_choice(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let reply = turn(&mut db, "EDIT", 11).await;
    assert!(!reply.contains("web_updates_"));
    has(&reply, "card_edit");
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: edit at email closes choice.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn edit_at_email_closes_choice(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    let reply = turn(&mut db, "EDIT", 12).await;
    assert!(!reply.contains("web_updates_"));
    has(&reply, "card_edit");
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: first carrier text after both.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn first_carrier_text_after_both(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    has(&turn(&mut db, "3", 11).await, EMAIL);
    has(&turn(&mut db, MAIL, 12).await, SAVED);
    no_text(&mut db, contact).await;
    web_only(&mut db, id).await;
    let inbound = TextIn {
        inbox_id: Uuid::from_u128(0x878100),
        contact,
        inbound: Inbound {
            words: "my front door sticks",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(13),
    };
    let got = receive_text(&mut db, &secret(), &inbound, Settings::default())
        .await
        .expect("carrier");
    assert_eq!(got.conversation, Some(id));
    assert_eq!(
        got.texts.first().map(|q| q.template),
        Some(laftly_intake::api::rules::consent_template(false))
    );
    let rows = consent_records(&mut db, id).await.expect("records");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].channel, "sms");
}

/// T878, TD-INT-59/60: opted out number stays opted out.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn opted_out_number_stays_opted_out(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    suppress(
        &mut db,
        &vault(),
        PHONE,
        (RevokeChannel::Text, "word:stop"),
        at(11),
    )
    .await
    .expect("opt out");
    turn(&mut db, "2", 12).await;
    assert_eq!(
        send_window(&mut db, &vault(), contact, at(13))
            .await
            .expect("window"),
        SendWindow::OptedOut
    );
    web_only(&mut db, id).await;
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: stop at choice prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stop_at_choice_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let reply = turn(&mut db, "STOP", 12).await;
    assert_eq!(
        send_window(&mut db, &vault(), contact, at(13))
            .await
            .expect("window"),
        SendWindow::OptedOut
    );
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: cancel at choice prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cancel_at_choice_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let reply = turn(&mut db, "cancel", 12).await;
    assert_eq!(
        send_window(&mut db, &vault(), contact, at(13))
            .await
            .expect("window"),
        SendWindow::OptedOut
    );
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: parar at choice prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn parar_at_choice_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let reply = turn(&mut db, "PARAR", 12).await;
    assert_eq!(
        send_window(&mut db, &vault(), contact, at(13))
            .await
            .expect("window"),
        SendWindow::OptedOut
    );
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: gas at choice prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn gas_at_choice_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let reply = turn(&mut db, "I smell gas", 12).await;
    has(&reply, laftly_intake::api::rules::SAFETY_TEMPLATE);
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: under 13 at choice prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn under_13_at_choice_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let reply = turn(&mut db, "I'm 11", 12).await;
    has(&reply, laftly_intake::api::rules::UNDER_18_TEMPLATE);
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: stop at email prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stop_at_email_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    let reply = turn(&mut db, "STOP", 12).await;
    assert_eq!(
        send_window(&mut db, &vault(), contact, at(13))
            .await
            .expect("window"),
        SendWindow::OptedOut
    );
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: cancel at email prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cancel_at_email_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    let reply = turn(&mut db, "cancel", 12).await;
    assert_eq!(
        send_window(&mut db, &vault(), contact, at(13))
            .await
            .expect("window"),
        SendWindow::OptedOut
    );
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: parar at email prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn parar_at_email_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    let reply = turn(&mut db, "PARAR", 12).await;
    assert_eq!(
        send_window(&mut db, &vault(), contact, at(13))
            .await
            .expect("window"),
        SendWindow::OptedOut
    );
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: gas at email prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn gas_at_email_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    let reply = turn(&mut db, "I smell gas", 12).await;
    has(&reply, laftly_intake::api::rules::SAFETY_TEMPLATE);
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59/60: under 13 at email prompt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn under_13_at_email_prompt(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    has(&turn(&mut db, "1", 11).await, EMAIL);
    let reply = turn(&mut db, "I'm 11", 12).await;
    has(&reply, laftly_intake::api::rules::UNDER_18_TEMPLATE);
    assert!(!reply.contains(SAVED));
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59, CON-025: Text while texting is live shows the text-in line with the number
/// and sets nothing; the step closes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_while_live_shows_text_in_line(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    let got = replies(&mut db, "2", 11, Some(LIVE)).await;
    let names: Vec<_> = got.iter().map(|(t, _)| *t).collect();
    assert!(names.contains(&TEXT_HOW));
    assert!(!names.contains(&UNAVAILABLE) && !names.contains(&NOW));
    let how = got.iter().find(|(t, _)| *t == TEXT_HOW).expect("text in");
    assert!(how.1.contains(LIVE), "the text-in line names the number");
    empty(&mut db, contact).await;
    assert!(
        !turn_with(&mut db, "1", 12, Some(LIVE))
            .await
            .contains(EMAIL)
    );
    empty(&mut db, contact).await;
    web_only(&mut db, id).await;
}

/// T878, TD-INT-59/60: Both while texting is live saves the address, then the text-in line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn both_while_live_saves_then_text_in_line(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (id, contact) = choice(&mut db).await;
    has(&turn_with(&mut db, "3", 11, Some(LIVE)).await, EMAIL);
    let reply = turn_with(&mut db, MAIL, 12, Some(LIVE)).await;
    let saved = reply.find(SAVED).expect("saved");
    assert!(saved < reply.find(TEXT_HOW).expect("text in"));
    assert!(!reply.contains("web_updates_texts_not_yet"));
    assert_eq!(
        state(&mut db, contact).await,
        (Some("both".to_owned()), 1, 1)
    );
    web_only(&mut db, id).await;
    no_text(&mut db, contact).await;
}

/// T878, INT-050: SKIP keeps an existing email channel and says updates go by email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn skip_keeps_existing_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let before = existing_email(&mut db, contact).await;
    let reply = turn(&mut db, "SKIP", 11).await;
    assert!(reply.find(SKIP).expect("skip") < reply.find(NOW).expect("email now"));
    assert_eq!(state(&mut db, contact).await, before);
    no_text(&mut db, contact).await;
}

/// T878, INT-050: Text (not live) keeps an existing email channel and says so.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_unavailable_keeps_existing_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let before = existing_email(&mut db, contact).await;
    let reply = turn(&mut db, "2", 11).await;
    has(&reply, UNAVAILABLE);
    has(&reply, NOW);
    assert_eq!(state(&mut db, contact).await, before);
    no_text(&mut db, contact).await;
}

/// T878, INT-050: Text while live keeps an existing email channel and says so.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_live_keeps_existing_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = choice(&mut db).await;
    let before = existing_email(&mut db, contact).await;
    let reply = turn_with(&mut db, "2", 11, Some(LIVE)).await;
    assert!(reply.find(TEXT_HOW).expect("text in") < reply.find(NOW).expect("email now"));
    assert_eq!(state(&mut db, contact).await, before);
    no_text(&mut db, contact).await;
}

/// T878, TD-INT-59, D-5997: on the emergency path the cards are released before step 11, and
/// the question comes last in the reply to the name and address, with no page card or timer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn emergency_choice_after_cards(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, contact) = before_address_on(&mut db, "1").await;
    let released: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = 'intake.emergency_released'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("released");
    assert_eq!(released, 1);
    let reply = turn(&mut db, ADDRESS, 10).await;
    assert!(reply.ends_with(ASK), "question comes last");
    assert!(!reply.contains("card_shown") && !reply.contains("card_link"));
    assert!(timers(&mut db).await.is_empty());
    has(&turn(&mut db, "SKIP", 11).await, SKIP);
    empty(&mut db, contact).await;
}

/// T878, TD-INT-59, D-6037: all ten homeowner copy keys exist, ES is draft,
/// and none is classified as an update text by TD-TXT-25's real registry.
#[test]
fn all_choice_templates_are_classified_and_spanish_is_draft() {
    let en: serde_json::Value =
        serde_json::from_str(include_str!("../../../app/messaging/templates/en.json"))
            .expect("English registry");
    let es: serde_json::Value =
        serde_json::from_str(include_str!("../../../app/messaging/templates/es.json"))
            .expect("Spanish registry");
    for key in [
        ASK,
        EMAIL,
        "web_updates_email_bad",
        "web_updates_email_dropped",
        SAVED,
        "web_updates_text_how",
        UNAVAILABLE,
        "web_updates_texts_not_yet",
        "web_updates_email_now",
        SKIP,
    ] {
        assert_eq!(en[key]["audience"].as_str(), Some("homeowner"), "{key}");
        assert_eq!(es[key]["audience"].as_str(), Some("homeowner"), "{key}");
        assert_eq!(es[key]["draft"].as_bool(), Some(true), "{key}");
        assert!(
            en[key]["text"].as_str().is_some_and(|s| !s.is_empty()),
            "{key}"
        );
        assert!(
            es[key]["text"]
                .as_str()
                .is_some_and(|s| !s.is_empty() && !s.contains("novedades")),
            "{key}"
        );
        assert!(laftly_quotes::api::NOT_UPDATE_TEXTS.contains(&key), "{key}");
    }
}
