//! T864; INT-043, INT-022, INT-016, INT-017, INT-002, INT-038, PRIV-008, TXT-034; D-5848, D-6036, D-6091; TD-AI-30 (the EDIT-state case, AI-003, AI-020, D-6689). Fake data only.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::rules::NAME_ADDRESS_TEMPLATE;
use laftly_intake::api::rules::{Inbound, SAFETY_TEMPLATE, Settings, UNDER_18_TEMPLATE};
use laftly_intake::api::{
    CARD_EDIT_TEMPLATE, CARD_SHOWN_TEMPLATE, ChatError, ChatIn, ChatSettings, Checked, CodeStep,
    IntakeError, PageReply, RawReply, WebTurn, chat_message, check_code_replay, send_code,
    start_chat, web_dispatch, web_dispatch_rendered,
};
use laftly_intake::api::{TextIn, receive_text};
use laftly_messaging::api::{Language, render};
use laftly_privacy::api::{InboundWords, Vault, read_inbound_for};
use secrecy::SecretString;
use sqlx::{PgConnection, types::Uuid};
type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
const RIGHT: &str = "246810";
/// The fake code step: [`RIGHT`] is the right code; nothing leaves the test.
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

    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// Fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Fake vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Fixed test clock.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T18:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

/// Fake session key.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// Session `k`'s fake number, 928 555 01xx.
fn phone(k: u8) -> String {
    format!("928-555-01{k:02}")
}

/// A pending code and its original page message ID.
async fn pending(db: &mut PgConnection, k: u8, words: &str, minute: i64) -> Uuid {
    let session = start_chat(db, &key(k), None, at(minute))
        .await
        .expect("start");
    let first = ChatIn {
        message_id: first_id(k),
        words,
        received_at: at(minute + 1),
    };
    chat_message(db, &secret(), &key(k), &first, Settings::default())
        .await
        .expect("message");
    send_code(
        db,
        (&vault(), &FakeVerify),
        &key(k),
        &SecretString::from(phone(k)),
        at(minute + 2),
    )
    .await
    .expect("code");
    session
}
/// Original pre-code message ID.
fn first_id(k: u8) -> Uuid {
    Uuid::from_u128(0x864000 + u128::from(k))
}
/// Replay her normalized page words on the code check; T864 public API is not yet on main.
async fn verify(
    db: &mut PgConnection,
    k: u8,
    said: Option<&str>,
    minute: i64,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let raw = said.map(|s| SecretString::from(s.to_owned()));
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    check_code_replay(
        db,
        (&secret(), &vault(), &FakeVerify),
        &key(k),
        (&SecretString::from(phone(k)), RIGHT, raw.as_ref()),
        (settings, at(minute + 3)),
    )
    .await
}
/// A verified request, its exact web session and contact.
#[derive(Clone, Copy)]
struct Open {
    request: Uuid,
    session: Uuid,
    contact: Uuid,
}
/// Open using the public code replay API.
async fn open(db: &mut PgConnection, k: u8, words: &str, minute: i64) -> (Open, Vec<PageReply>) {
    let session = pending(db, k, words, minute).await;
    let before = outbox(db).await;
    let (checked, shown) = verify(db, k, Some(words), minute).await.expect("verify");
    assert_eq!(outbox(db).await, before);
    assert_eq!(count(db, CONSENT, session).await, 1);
    let Checked::Verified(request, _) = checked else {
        panic!("expected verified")
    };
    let contact =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(db)
            .await
            .expect("contact");
    (
        Open {
            request,
            session,
            contact,
        },
        shown,
    )
}
/// The actual page dispatch entry with a deterministic message ID.
async fn dispatch(
    db: &mut PgConnection,
    x: Open,
    words: &str,
    minute: i64,
) -> Result<WebTurn, IntakeError> {
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x858000 + minute as u128),
        contact: x.contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    web_dispatch(db, (x.session, x.request), &msg, Settings::default()).await
}
/// Ordered page templates, not queued text.
fn templates(replies: &[PageReply]) -> Vec<&'static str> {
    replies.iter().map(|r| r.template).collect()
}
/// Dispatch and require an answer on the same request.
async fn send(db: &mut PgConnection, x: Open, words: &str, minute: i64) -> Vec<&'static str> {
    let turn = dispatch(db, x, words, minute).await.expect("page turn");
    assert_eq!(turn.conversation, x.request);
    templates(&turn.replies)
}
/// Count an exact bound ID using only static SQL (SQLx 0.9).
async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}
/// Homeowner queue baseline, not the consent text itself.
async fn outbox(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_kind = 'homeowner'")
        .fetch_one(db)
        .await
        .expect("outbox")
}
/// Exact request answer count.
async fn markers(db: &mut PgConnection, id: Uuid, question: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2",
    )
    .bind(id)
    .bind(question)
    .fetch_one(db)
    .await
    .expect("marker")
}
const ANSWERS: &str = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1";
const KEPT: &str = "SELECT count(*) FROM quotes.job_description WHERE request_id = $1";
const CONSENT: &str = "SELECT count(*) FROM intake.consent_record WHERE web_chat_session = $1 AND channel = 'web_chat'";
const SESSION: &str = "SELECT count(*) FROM intake.web_chat_session WHERE id = $1";
const MARKER: &str = "SELECT count(*) FROM intake.web_chat_session WHERE id = $1 AND contact_id IS NULL AND age_stopped";
const PROPERTY: &str = "SELECT count(*) FROM intake.property WHERE contact_id = $1";
use jiff::civil::date;
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_intake::api::{
    COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE, NOT_COVERED_TEMPLATE, OUT_OF_AREA_TEMPLATE,
    TRADE_ASK_TEMPLATE, WEB_DESCRIBE_AGAIN_TEMPLATE, WHICH_FITS_TEMPLATE, ZIP_AGAIN_TEMPLATE,
    ZIP_QUESTION_TEMPLATE,
};
use laftly_integration::set_app_role;
use laftly_licensing::api::{ROC_HEADER, import_city_list, import_roc_list};
use laftly_ops::api::Actor;
use laftly_privacy::api::{NewContact, store_contact};
use std::collections::BTreeSet;
const TOWN: &str = "lake_havasu_city";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Sample Hinge One LLC,,,2019-03-04\nCL-7302,Sample Hinge Two LLC,,,2019-03-04\n";
const ROC_NUMBER: &str = "ROC900137";
const LEAK: (&str, &str) = ("plumbing_repair", "leak repair");
const DOOR: (&str, &str) = ("handyman", "door repair");
/// The catalog, the fake city and ROC lists, `businesses` (signed up as `handyman` or holding
/// R-37, each ticking its job type and serving the town), then the app role.
async fn setup(db: &mut PgConnection, businesses: &[(bool, (&str, &str))]) {
    load_embedded(db).await.expect("catalog");
    import_city_list(db, date(2026, 11, 1), CITY)
        .await
        .expect("city list");
    let roc = format!("{ROC_HEADER}\n{ROC_NUMBER},R-37,Active,2012-05-01\n");
    import_roc_list(db, date(2026, 11, 1), &roc)
        .await
        .expect("roc list");
    for (n, (handyman, ticked)) in businesses.iter().enumerate() {
        business(db, n, *handyman, *ticked).await;
    }
    set_app_role(db).await.expect("SET ROLE laftly_app");
}

/// The `n`th active, welcomed business serving the town, ticking `ticked`: a handyman matched on
/// the city list (LIC-031), else an R-37 holder with an Active check.
async fn business(db: &mut PgConnection, n: usize, handyman: bool, ticked: (&str, &str)) {
    let b = create(db, false, at(0)).await.expect("business");
    let signup = "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
                  VALUES ($1, $2, now(), ARRAY['handyman'])";
    let check = "INSERT INTO licensing.license_check (business_id, source, license_number, \
                 list_date, status, checked_at) VALUES ($1, 'roc', $2, '2026-11-01', 'active', now())";
    let (sql, value) = if handyman {
        (signup, Uuid::new_v4().to_string())
    } else {
        (check, ROC_NUMBER.to_owned())
    };
    let bound = sqlx::query(sql).bind(b);
    let bound = if handyman {
        bound.bind(Uuid::parse_str(&value).expect("uuid"))
    } else {
        bound.bind(value)
    };
    bound.execute(&mut *db).await.expect("license");
    add_owner(db, b, Uuid::new_v4(), at(0))
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, b, Event::Checked(ok), Actor::System, at(0))
        .await
        .expect("active");
    request_welcome(db, b, at(0)).await.expect("welcome");
    welcome_sent(db, b, at(0)).await.expect("sent");
    let name = ["Sample Hinge One LLC", "Sample Hinge Two LLC"][n % 2];
    save_business_name(db, b, (name, None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = JobTypeChoice::new(ticked.0, ticked.1);
    let allowed: BTreeSet<_> = [choice.clone()].into();
    set_job_types(db, b, &[choice], &allowed, actor)
        .await
        .expect("job types");
}

const PLUMBERS: [(bool, (&str, &str)); 2] = [(false, LEAK), (false, LEAK)];
const HANDYMEN: [(bool, (&str, &str)); 2] = [(true, DOOR), (true, DOOR)];
const SINK: &str = "my kitchen sink leaks under the cabinet";
/// Confirm a request has closed.
async fn closed(db: &mut PgConnection, x: Open) -> bool {
    sqlx::query_scalar("SELECT closed_at IS NOT NULL FROM intake.conversation WHERE id = $1")
        .bind(x.request)
        .fetch_one(db)
        .await
        .expect("closed")
}

/// Steps 4–5, kept once and no new homeowner outbox rows.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn replayed_job_reaches_the_coverage_line_on_the_page_with_no_new_outbox_rows(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let (x, shown) = open(&mut db, 1, SINK, 0).await;
    assert_eq!(templates(&shown), [ZIP_QUESTION_TEMPLATE]);
    let base = outbox(&mut db).await;
    assert_eq!(
        send(&mut db, x, "86403", 4).await,
        [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]
    );
    assert_eq!(count(&mut db, PROPERTY, x.contact).await, 1);
    assert_eq!(count(&mut db, KEPT, x.request).await, 1);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM quotes.job_description WHERE message_id = $1",
            first_id(1)
        )
        .await,
        1
    );
    assert_eq!(outbox(&mut db).await, base);
}
/// Area refusal closes only the request and leaves no property or texts.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_out_of_area_zip_closes_with_its_page_reply(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let (x, _) = open(&mut db, 2, SINK, 0).await;
    let base = outbox(&mut db).await;
    assert_eq!(send(&mut db, x, "86401", 4).await, [OUT_OF_AREA_TEMPLATE]);
    assert!(closed(&mut db, x).await);
    assert_eq!(count(&mut db, PROPERTY, x.contact).await, 0);
    assert!(matches!(
        dispatch(&mut db, x, "86403", 5).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_eq!(outbox(&mut db).await, base);
}
/// Invalid ZIP asks again once, then waits without outbox writes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn no_zip_is_asked_again_once_on_the_page_then_waits(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let (x, _) = open(&mut db, 3, SINK, 0).await;
    let base = outbox(&mut db).await;
    assert_eq!(send(&mut db, x, "not sure", 4).await, [ZIP_AGAIN_TEMPLATE]);
    assert!(send(&mut db, x, "not sure", 5).await.is_empty());
    assert_eq!(count(&mut db, PROPERTY, x.contact).await, 0);
    assert_eq!(outbox(&mut db).await, base);
}
/// Disabled trade receives the not-covered line, not a queue entry.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_trade_not_open_gets_the_not_covered_line_on_the_page(mut db: Db) {
    disabled_handyman(&mut db).await;
    let (x, _) = open(&mut db, 4, "my front door is sticking badly", 0).await;
    let base = outbox(&mut db).await;
    assert_eq!(send(&mut db, x, "86403", 4).await, [NOT_COVERED_TEMPLATE]);
    assert_eq!(outbox(&mut db).await, base);
}

/// A disabled first trade closes the request after storing its ZIP.
async fn disabled_handyman(db: &mut PgConnection) {
    setup(db, &PLUMBERS).await;
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    sqlx::query("UPDATE catalog.category SET enabled=false WHERE code='handyman'")
        .execute(&mut *db)
        .await
        .expect("disable");
    set_app_role(db).await.expect("app");
}

/// INT-043, INT-049, L-1778: the code check starts at minute 7 but finishes after the
/// previous request stores a ZIP and closes at minute 8. Neither timestamp proves ownership.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_late_zip_from_the_previous_request_does_not_advance_the_new_one(mut db: Db) {
    disabled_handyman(&mut db).await;
    let (old, _) = open(&mut db, 17, "my front door is sticking badly", 0).await;
    let session = second_browser(&mut db, 18, 17).await;
    let started = at(7);
    assert_eq!(send(&mut db, old, "86403", 8).await, [NOT_COVERED_TEMPLATE]);
    assert!(closed(&mut db, old).await);
    let empty = SecretString::from(String::new());
    let (checked, shown) = replay_18(&mut db, &empty, started).await.expect("verify");
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    assert_ne!(request, old.request);
    assert_eq!(templates(&shown), [WEB_DESCRIBE_AGAIN_TEMPLATE]);
    let new = Open {
        request,
        session,
        contact: old.contact,
    };
    let base = outbox(&mut db).await;
    assert_eq!(send(&mut db, new, SINK, 9).await, [ZIP_QUESTION_TEMPLATE]);
    assert_eq!(markers(&mut db, request, "trade_reading").await, 1);
    assert_eq!(
        send(&mut db, new, "not sure", 10).await,
        [ZIP_AGAIN_TEMPLATE]
    );
    assert_eq!(
        send(&mut db, new, "86404", 11).await,
        [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]
    );
    let linked = "SELECT count(*) FROM intake.intake_answer a
                  JOIN intake.property p ON p.id = a.choice::uuid
                  WHERE a.conversation_id = $1 AND a.question_id = 'zip_property'
                    AND p.zip = '86404' AND p.town = 'lake_havasu_city'";
    assert_eq!(count(&mut db, linked, request).await, 1);
    assert_eq!(outbox(&mut db).await, base);
}

/// INT-049: a request already at the trade question before the property link existed
/// must not restart the ZIP step when the homeowner replies.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_preexisting_trade_question_resumes_without_a_property_link(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let (x, _) = open(&mut db, 5, "it is broken", 0).await;
    assert_eq!(send(&mut db, x, "86403", 4).await, [TRADE_ASK_TEMPLATE]);
    let removed = sqlx::query(
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'zip_property'",
    )
    .bind(x.request)
    .execute(&mut *db)
    .await
    .expect("legacy fixture");
    assert_eq!(removed.rows_affected(), 1);
    assert_eq!(send(&mut db, x, "plumbing", 5).await, [WHICH_FITS_TEMPLATE]);
}

/// Missing trade gets the question, a trade-only answer gets the job-type question (INT-040), then a
/// count; only her first description is kept, for the job (D-7601), never the ZIP or her answers.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn no_trade_read_gets_trade_ask_then_the_answer_reaches_the_count(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let (x, shown) = open(&mut db, 5, "it is broken", 0).await;
    assert_eq!(templates(&shown), [ZIP_QUESTION_TEMPLATE]);
    let base = outbox(&mut db).await;
    assert_eq!(send(&mut db, x, "86403", 4).await, [TRADE_ASK_TEMPLATE]);
    assert_eq!(send(&mut db, x, "plumbing", 5).await, [WHICH_FITS_TEMPLATE]);
    assert_eq!(
        send(&mut db, x, "leak repair", 6).await,
        [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]
    );
    assert_eq!(count(&mut db,"SELECT count(*) FROM quotes.job_description WHERE request_id=$1 AND words LIKE '%it is broken%'",x.request).await,1);
    assert_eq!(
        count(&mut db, KEPT, x.request).await,
        1,
        "nothing else kept"
    );
    assert_eq!(count(&mut db,"SELECT count(*) FROM quotes.job_description WHERE request_id=$1 AND words LIKE '%86403%'",x.request).await,0);
    assert_eq!(outbox(&mut db).await, base);
}
/// Candidate choice precedes coverage.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn which_fits_is_asked_on_the_page_before_the_count(mut db: Db) {
    setup(&mut db, &HANDYMEN).await;
    let (x, _) = open(&mut db, 6, "I need a handyman for a few things", 0).await;
    let base = outbox(&mut db).await;
    assert_eq!(send(&mut db, x, "86403", 4).await, [WHICH_FITS_TEMPLATE]);
    assert_eq!(
        send(&mut db, x, "1", 5).await,
        [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]
    );
    assert_eq!(outbox(&mut db).await, base);
}
/// Another session or sender is refused before any mutation.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn another_session_an_sms_request_or_another_contact_gets_unknown_request(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let (x, _) = open(&mut db, 7, SINK, 0).await;
    let (other, _) = open(&mut db, 8, SINK, 0).await;
    let base = outbox(&mut db).await;
    let before = count(&mut db, ANSWERS, x.request).await;
    for bad in [
        Open {
            session: other.session,
            ..x
        },
        Open {
            contact: other.contact,
            ..x
        },
    ] {
        assert!(matches!(
            dispatch(&mut db, bad, "86403", 4).await,
            Err(IntakeError::UnknownRequest)
        ));
    }
    assert_eq!(count(&mut db, PROPERTY, x.contact).await, 0);
    assert_eq!(count(&mut db, ANSWERS, x.request).await, before);
    assert!(!closed(&mut db, x).await);
    assert_eq!(outbox(&mut db).await, base);
    let contact = Uuid::new_v4();
    let msg = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound: Inbound {
            words: SINK,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(5),
    };
    let sms = receive_text(&mut db, &secret(), &msg, Settings::default())
        .await
        .expect("sms request")
        .conversation
        .expect("request");
    let sms_base = outbox(&mut db).await;
    let sms_answers = count(&mut db, ANSWERS, sms).await;
    assert!(matches!(
        dispatch(
            &mut db,
            Open {
                request: sms,
                session: x.session,
                contact
            },
            "86403",
            6
        )
        .await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_eq!(count(&mut db, ANSWERS, sms).await, sms_answers);
    assert_eq!(count(&mut db, PROPERTY, contact).await, 0);
    assert_eq!(outbox(&mut db).await, sms_base);
}
/// A vault name is scrubbed and repeated code POST retains only one description.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_replayed_description_is_scrubbed_and_kept_once(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let _ = store_contact(
        &mut db,
        &vault(),
        &NewContact {
            name: Some(SecretString::from("Dana".to_owned())),
            phone: Some(SecretString::from(phone(9))),
            email: None,
            address: None,
            onsite_contact: None,
        },
    )
    .await
    .expect("contact");
    let words = "Dana here, my kitchen sink leaks under the cabinet";
    let (x, _) = open(&mut db, 9, words, 0).await;
    let base = outbox(&mut db).await;
    let kept: String =
        sqlx::query_scalar("SELECT words FROM quotes.job_description WHERE request_id=$1")
            .bind(x.request)
            .fetch_one(&mut *db)
            .await
            .expect("description");
    assert!(
        !kept.to_lowercase().contains("dana"),
        "vault name must be absent"
    );
    let before = markers(&mut db, x.request, "trade_reading").await;
    assert!(
        verify(&mut db, 9, Some(words), 1)
            .await
            .expect("retry")
            .1
            .is_empty()
    );
    assert_eq!(count(&mut db, KEPT, x.request).await, 1);
    assert_eq!(markers(&mut db, x.request, "trade_reading").await, before);
    assert_eq!(outbox(&mut db).await, base);
}
/// Compare encrypted address fields, without opening or printing them.
async fn contact_addresses(db: &mut PgConnection, contact: Uuid) -> String {
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    let value: String = sqlx::query_scalar("SELECT COALESCE(jsonb_object_agg(e.key,e.value),'{}'::jsonb)::text FROM privacy.contact c CROSS JOIN LATERAL jsonb_each(to_jsonb(c)) e WHERE c.id=$1 AND (e.key LIKE '%address%' OR e.key LIKE '%email%' OR e.key = 'name' OR e.key = 'onsite_contact')")
        .bind(contact).fetch_one(&mut *db).await.expect("address fields");
    set_app_role(db).await.expect("app");
    assert_ne!(value, "{}", "verify vault field names against migration");
    value
}

/// A replayed emergency must not persist job words or stated names.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_stated_name_and_a_cued_address_in_a_911_replay_persist_nothing(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    for (k, words) in [
        (10, "I'm Dana Fakename, 12 Test St, I smell gas"),
        (11, "huele a gas"),
        (20, "my email is dana@example.test\nI smell gas"),
    ] {
        let (x, shown) = {
            let session = pending(&mut db, k, SINK, 0).await;
            let before = outbox(&mut db).await;
            let contact: Uuid =
                sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id=$1")
                    .bind(session)
                    .fetch_one(&mut *db)
                    .await
                    .expect("pending contact");
            let addresses = contact_addresses(&mut db, contact).await;
            let (checked, shown) = verify(&mut db, k, Some(words), 0).await.expect("replay");
            let Checked::Verified(request, _) = checked else {
                panic!("not verified")
            };
            assert_eq!(outbox(&mut db).await, before);
            assert_eq!(count(&mut db, CONSENT, session).await, 1);
            let contact =
                sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id=$1")
                    .bind(session)
                    .fetch_one(&mut *db)
                    .await
                    .expect("contact");
            assert!(
                contact_addresses(&mut db, contact).await == addresses,
                "vault addresses changed"
            );
            (
                Open {
                    request,
                    session,
                    contact,
                },
                shown,
            )
        };
        let base = outbox(&mut db).await;
        assert_eq!(templates(&shown), [SAFETY_TEMPLATE]);
        assert_eq!(count(&mut db, KEPT, x.request).await, 0);
        assert_eq!(
            count(
                &mut db,
                "SELECT count(*) FROM privacy.stated_name WHERE contact_id=$1",
                x.contact
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &mut db,
                "SELECT count(*) FROM privacy.conversation_email WHERE contact_id=$1",
                x.contact
            )
            .await,
            0
        );
        assert_eq!(count(&mut db, PROPERTY, x.contact).await, 0);
        assert_eq!(markers(&mut db, x.request, "trade_reading").await, 0);
        assert_eq!(markers(&mut db, x.request, "zip").await, 0);
        assert_eq!(outbox(&mut db).await, base);
    }
    // T862 is merged; architecture.md documents the conversation_email table.
}
/// TD-INT-67 (INT-004, INT-005, D-7628): the page repeats the 911 words before each reply until
/// SAFE in the language it first showed them in, whatever the request's language.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_repeated_911_words_keep_their_language(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    for (k, words, language) in [
        (21, "huele a gas", Language::Es),
        (22, "I smell gas", Language::En),
    ] {
        let warning = render(SAFETY_TEMPLATE, language, false, &[])
            .expect("render")
            .body;
        let (x, shown) = open(&mut db, k, words, 0).await;
        assert_eq!(shown[0].body, warning, "{words}");
        let minute = i64::from(k);
        let turn = dispatch(&mut db, x, "ok wait", minute).await.expect("turn");
        assert_eq!(turn.replies[0].body, warning, "after {words}");
    }
}
/// Stated ages stop before opening; a third-person age does not.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_forged_age_line_opens_no_request(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let base = outbox(&mut db).await;
    // D-6047, D-6683: the under-13 session stays as one detached, age-stopped marker.
    for (k, words, kept) in [
        (12, "I'm 12 and my sink leaks", Some(MARKER)),
        (13, "I am 16 years old", None),
        (14, "tengo 15 años", None),
    ] {
        let session = pending(&mut db, k, SINK, 0).await;
        let (checked, _) = verify(&mut db, k, Some(words), 0).await.expect("age stop");
        assert!(matches!(checked, Checked::Stopped(UNDER_18_TEMPLATE, _)));
        assert_eq!(count(&mut db, kept.unwrap_or(SESSION), session).await, 1);
        assert_eq!(count(&mut db, CONSENT, session).await, 0);
        assert_eq!(
            count(
                &mut db,
                "SELECT count(*) FROM intake.conversation WHERE first_inbox_id=$1",
                first_id(k)
            )
            .await,
            0
        );
        assert_eq!(outbox(&mut db).await, base);
    }
    let (_, shown) = open(&mut db, 15, "my 15-year-old broke the door", 0).await;
    assert_eq!(templates(&shown), [ZIP_QUESTION_TEMPLATE]);
}
/// A failed description write rolls back the opening; the same code can retry.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_failure_after_the_open_leaves_no_request_and_the_retry_replays(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let session = pending(&mut db, 16, SINK, 0).await;
    let base = outbox(&mut db).await;
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    sqlx::query(
        "ALTER TABLE quotes.job_description ADD CONSTRAINT t864_fail CHECK (false) NOT VALID",
    )
    .execute(&mut *db)
    .await
    .expect("fault");
    set_app_role(&mut db).await.expect("app");
    assert!(verify(&mut db, 16, Some(SINK), 0).await.is_err());
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.web_chat_session WHERE id=$1 AND conversation_id IS NULL",
            session
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.conversation WHERE first_inbox_id=$1",
            first_id(16)
        )
        .await,
        0
    );
    assert_eq!(outbox(&mut db).await, base);
    assert_eq!(count(&mut db, CONSENT, session).await, 0);
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    sqlx::query("ALTER TABLE quotes.job_description DROP CONSTRAINT t864_fail")
        .execute(&mut *db)
        .await
        .expect("unfault");
    set_app_role(&mut db).await.expect("app");
    let (checked, shown) = verify(&mut db, 16, Some(SINK), 1).await.expect("retry");
    let Checked::Verified(id, _) = checked else {
        panic!("not verified")
    };
    assert_eq!(templates(&shown), [ZIP_QUESTION_TEMPLATE]);
    assert_eq!(count(&mut db, KEPT, id).await, 1);
    assert_eq!(count(&mut db, CONSENT, session).await, 1);
    assert_eq!(outbox(&mut db).await, base);
}
/// A new browser attached to an existing request must not replay a second description.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_attach_path_replays_nothing(db: Db) {
    attach_with_replay(db, "my roof leaks").await;
}

/// INT-038, CON-010, D-6036: forged stop words are ignored on an attachment.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn attach_ignores_forged_age(db: Db) {
    attach_with_replay(db, "I am 12 years old").await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn attach_ignores_forged_stop(db: Db) {
    attach_with_replay(db, "STOP").await;
}

/// Session 18's code POST for phone 17 with replay words `raw`, at `when`.
async fn replay_18(
    db: &mut PgConnection,
    raw: &SecretString,
    when: Timestamp,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let number = SecretString::from(phone(17));
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    check_code_replay(
        db,
        (&secret(), &vault(), &FakeVerify),
        &key(18),
        (&number, RIGHT, Some(raw)),
        (settings, when),
    )
    .await
}

async fn attach_with_replay(mut db: Db, words: &str) {
    setup(&mut db, &PLUMBERS).await;
    let (x, _) = open(&mut db, 17, SINK, 0).await;
    let base = outbox(&mut db).await;
    let session = start_chat(&mut db, &key(18), None, at(4))
        .await
        .expect("new session");
    let first = ChatIn {
        message_id: first_id(18),
        words: "my roof leaks",
        received_at: at(5),
    };
    chat_message(&mut db, &secret(), &key(18), &first, Settings::default())
        .await
        .expect("first");
    let number = SecretString::from(phone(17));
    send_code(&mut db, (&vault(), &FakeVerify), &key(18), &number, at(6))
        .await
        .expect("send");
    let raw = SecretString::from(words.to_owned());
    let (checked, shown) = replay_18(&mut db, &raw, at(7)).await.expect("attach");
    assert!(matches!(checked,Checked::Verified(id,_) if id==x.request));
    assert!(shown.is_empty());
    assert_eq!(count(&mut db, SESSION, session).await, 1);
    assert_eq!(count(&mut db, CONSENT, session).await, 1);
    let (retried, replayed) = replay_18(&mut db, &raw, at(8)).await.expect("retry");
    assert!(matches!(retried, Checked::Verified(id, ref q) if id == x.request && q.is_empty()));
    assert!(replayed.is_empty());
    assert_eq!(count(&mut db, CONSENT, session).await, 1);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM quotes.job_description WHERE message_id=$1",
            first_id(18)
        )
        .await,
        0
    );
    assert_eq!(outbox(&mut db).await, base);
}
/// Empty normalized replay asks for a description rather than opening a job from stale words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_missing_empty_or_over_cap_said_gets_one_description_request(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let long = "a".repeat(2001);
    for (k, raw) in [(19, Some("")), (21, None), (22, Some(long.as_str()))] {
        let session = pending(&mut db, k, SINK, 0).await;
        let base = outbox(&mut db).await;
        let (checked, shown) = verify(&mut db, k, raw, 0)
            .await
            .expect("missing description");
        let Checked::Verified(id, _) = checked else {
            panic!("not verified")
        };
        assert_eq!(templates(&shown), [WEB_DESCRIBE_AGAIN_TEMPLATE]);
        assert_eq!(count(&mut db, KEPT, id).await, 0);
        assert_eq!(count(&mut db, SESSION, session).await, 1);
        assert_eq!(count(&mut db, CONSENT, session).await, 1);
        assert_eq!(outbox(&mut db).await, base);
    }
    // Raw posted line boundary is covered by site unit tests.
}

/// Already verified must not inspect forged replay or change consent/persistence.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn already_verified_ignores_forged_replay(mut db: Db) {
    setup(&mut db, &PLUMBERS).await;
    let (x, _) = open(&mut db, 23, SINK, 0).await;
    let base = outbox(&mut db).await;
    let before = count(&mut db, ANSWERS, x.request).await;
    let (done, shown) = verify(&mut db, 23, Some("I am 12 years old"), 1)
        .await
        .expect("already verified");
    assert!(matches!(done,Checked::Verified(id,_) if id==x.request));
    assert!(shown.is_empty());
    assert_eq!(count(&mut db, SESSION, x.session).await, 1);
    assert_eq!(count(&mut db, CONSENT, x.session).await, 1);
    assert_eq!(count(&mut db, KEPT, x.request).await, 1);
    assert_eq!(count(&mut db, ANSWERS, x.request).await, before);
    assert_eq!(outbox(&mut db).await, base);
}

/// D-6036 (pre-review finding 1): the attach precheck is a cross-session fence. A code POST with
/// a forged under-13 line waits on the homeowner row while another transaction holds it and
/// reopens her request; once that commits, the POST attaches to it and stops nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_request_reopened_while_the_code_post_waits_is_attached_not_stopped(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    setup(&mut db, &PLUMBERS).await;
    let (x, _) = open(&mut db, 17, SINK, 0).await;
    let close = "UPDATE intake.conversation SET closed_at = now() WHERE id = $1";
    let reopen = "UPDATE intake.conversation SET closed_at = NULL WHERE id = $1";
    sqlx::query(close)
        .bind(x.request)
        .execute(&mut *db)
        .await
        .expect("close");
    let session = second_browser(&mut db, 18, 17).await;
    let mut holder = pool.begin().await.expect("holder");
    sqlx::query("SELECT id FROM intake.homeowner WHERE contact_id = $1 FOR UPDATE")
        .bind(x.contact)
        .fetch_one(&mut *holder)
        .await
        .expect("lock");
    let waiter = tokio::spawn(code_post(pool.clone(), 18, 17, "I am 12 years old"));
    for _ in 0..250 {
        if waiting_on_a_lock(&mut db).await || waiter.is_finished() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(
        waiting_on_a_lock(&mut db).await,
        "the code POST waits on the homeowner row"
    );
    sqlx::query(reopen)
        .bind(x.request)
        .execute(&mut *holder)
        .await
        .expect("reopen");
    holder.commit().await.expect("commit");
    let (checked, shown) = waiter.await.expect("join").expect("attach");
    assert!(matches!(checked, Checked::Verified(id, _) if id == x.request));
    assert!(shown.is_empty());
    assert_eq!(count(&mut db, SESSION, session).await, 1);
}

/// Session `k`'s browser with a code sent to session `of`'s number.
async fn second_browser(db: &mut PgConnection, k: u8, of: u8) -> Uuid {
    let session = start_chat(db, &key(k), None, at(4)).await.expect("start");
    let first = ChatIn {
        message_id: first_id(k),
        words: "my roof leaks",
        received_at: at(5),
    };
    chat_message(db, &secret(), &key(k), &first, Settings::default())
        .await
        .expect("first");
    let number = SecretString::from(phone(of));
    send_code(db, (&vault(), &FakeVerify), &key(k), &number, at(6))
        .await
        .expect("send");
    session
}

/// Session `k`'s code POST with session `of`'s number and the replayed `words`.
async fn code_post(
    pool: sqlx::PgPool,
    k: u8,
    of: u8,
    words: &'static str,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let mut conn = pool.acquire().await.expect("conn");
    let raw = SecretString::from(words.to_owned());
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let parts = (&secret(), &vault(), &FakeVerify);
    let typed = (&SecretString::from(phone(of)), RIGHT, Some(&raw));
    check_code_replay(&mut conn, parts, &key(k), typed, (settings, at(7))).await
}

/// Whether a backend of this database waits on a lock (`pg_locks`, visible to every role).
async fn waiting_on_a_lock(db: &mut PgConnection) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE NOT granted AND pid IN \
         (SELECT pid FROM pg_stat_activity WHERE datname = current_database()))",
    )
    .fetch_one(db)
    .await
    .expect("activity")
}

/// Her made-up name-and-address answer: the vault name a later turn must not keep.
const VAULT_ANSWER: &str = "Maria Sample, 42 Sample St";

/// One page turn as the composition runs it: `words` scrubbed with her vault name and stated
/// names (`privacy::api::read_inbound_for`), then web dispatch through the render seam with a
/// test renderer that accepts every page (D-6689).
async fn rendered(db: &mut PgConnection, x: Open, words: &str, minute: i64) -> Vec<PageReply> {
    let lists = InboundWords {
        emergency: &[],
        opt_out: &[],
        help: &[],
        start: &[],
    };
    let read = read_inbound_for(db, &vault(), x.contact, words, &lists)
        .await
        .expect("scrub");
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x0066_8900 + minute as u128),
        contact: x.contact,
        inbound: Inbound {
            words: read.text.as_str(),
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    let raw = SecretString::from(words.to_owned());
    let raw = RawReply {
        raw: &raw,
        vault: &vault(),
    };
    let seam = (x.session, x.request);
    let page = |_: &WebTurn| Ok(((), at(minute)));
    let secret = secret();
    let turn = web_dispatch_rendered(db, seam, (&msg, raw, &secret), Settings::default(), page);
    turn.await.expect("page turn").0.replies
}

/// Every kept description and intake answer of `request`, joined.
async fn stored(db: &mut PgConnection, request: Uuid) -> String {
    sqlx::query_scalar(
        "SELECT coalesce(string_agg(v, ' | '), '') FROM ( \
         SELECT words AS v FROM quotes.job_description WHERE request_id = $1 \
         UNION ALL SELECT question_id || '=' || coalesce(choice, '') \
         FROM intake.intake_answer WHERE conversation_id = $1) s",
    )
    .bind(request)
    .fetch_one(db)
    .await
    .expect("stored rows")
}

/// TD-AI-30 (AI-003, AI-020, INT-041; D-6689): in the card's EDIT state a later turn naming her
/// vault name and a name she stated earlier ("my name is Dana") is kept with both names removed;
/// no stored row holds either name, and no homeowner text is queued.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_edit_turn_keeps_her_words_without_her_vault_or_stated_name(mut db: Db) {
    setup(&mut db, &HANDYMEN).await;
    let (x, _) = open(&mut db, 66, "my front door is sticking badly", 0).await;
    let before = outbox(&mut db).await;
    let steps = ["86403", "2", "door repair", "1", "not sure"];
    for (minute, words) in (4..).zip(steps) {
        rendered(&mut db, x, words, minute).await;
    }
    rendered(&mut db, x, "my name is Dana, it sticks at the top", 9).await;
    let asked = rendered(&mut db, x, "no", 10).await;
    assert!(
        templates(&asked).contains(&NAME_ADDRESS_TEMPLATE),
        "{:?}",
        templates(&asked)
    );
    let card = rendered(&mut db, x, VAULT_ANSWER, 11).await;
    assert!(
        templates(&card).contains(&CARD_SHOWN_TEMPLATE),
        "{:?}",
        templates(&card)
    );
    rendered(&mut db, x, "SKIP", 12).await;
    let edit = rendered(&mut db, x, "EDIT", 13).await;
    assert!(
        templates(&edit).contains(&CARD_EDIT_TEMPLATE),
        "{:?}",
        templates(&edit)
    );
    let later = "Maria Sample and Dana say the top hinge is loose too";
    let changed = rendered(&mut db, x, later, 14).await;
    let card = changed.iter().map(|r| r.body.as_str()).collect::<String>();
    let kept = stored(&mut db, x.request).await;
    let scrubbed = "[removed] and [removed] say the top hinge is loose too";
    assert!(card.contains(scrubbed), "the changed card: {card}");
    assert!(
        kept.contains(scrubbed),
        "the EDIT turn's words kept: {kept}"
    );
    for name in ["Maria", "Sample", "Dana"] {
        assert!(!card.contains(name), "the card shows no {name}");
        assert!(!kept.contains(name), "no stored row holds {name}: {kept}");
    }
    assert_eq!(outbox(&mut db).await, before, "no homeowner text");
}
