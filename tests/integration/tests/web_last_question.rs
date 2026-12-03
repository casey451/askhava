//! T874; INT-027, INT-043, INT-038, PRIV-001; D-5989, D-5997, D-6101, D-6146.
//! No TD row assigned by the task prompt. Fake data only; real verified web sessions and database.
use askhava_intake::api::rules::{
    AgeStop, Inbound, NAME_ADDRESS_TEMPLATE, Settings, UNDER_18_TEMPLATE,
};
use askhava_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, IntakeError, JobStart, Opened, Taken,
    TextIn, ask_last_question_for_page, ask_name_address, ask_name_address_for_page, begin_job,
    chat_contact, chat_message, check_code, name_address_open, send_code, start_chat,
    stop_if_under_18, stop_if_under_18_for_page, take_name_address,
};
use askhava_messaging::api::Language;
use askhava_privacy::api::Vault;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const RIGHT: &str = "246810";

/// The fake code step: [`RIGHT`] is the right code; nothing leaves the test.
struct FakeVerify;

impl CodeStep for FakeVerify {
    /// Accept a fake send.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Accept only the fake code.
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
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Fixed test instant.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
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

/// Fake inbound message, after the verified session.
fn text_in(contact: Uuid, words: &str) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(contact.as_u128() + 1),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(5),
    }
}

/// A verified web-chat request on fake number `phone(k)`: (request, session, contact).
async fn web(db: &mut PgConnection, k: u8) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    let session = start_chat(db, &key(k), None, at(0)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x8570_0000 + u128::from(k)),
        words: "my sink leaks",
        received_at: at(1),
    };
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    chat_message(db, &secret, &key(k), &first, s.settings)
        .await
        .expect("message");
    let number = SecretString::from(phone(k));
    send_code(db, (&vault, &FakeVerify), &key(k), &number, at(2))
        .await
        .expect("send");
    let checked = check_code(
        db,
        (&secret, &vault, &FakeVerify),
        &key(k),
        (&number, RIGHT),
        (s, at(3)),
    )
    .await
    .expect("check");
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    let contact = chat_contact(db, &key(k))
        .await
        .expect("contact query")
        .expect("contact");
    (request, session, contact)
}

/// Area completion fixture, created after the request opened.
async fn area_done(db: &mut PgConnection, request: Uuid, contact: Uuid) {
    sqlx::query!(
        r#"INSERT INTO intake.property (homeowner_id, contact_id, town, created_at) SELECT homeowner_id, $2, 'lake_havasu_city', opened_at + interval '1 minute' FROM intake.conversation WHERE id = $1"#,
        request,
        contact
    )
        .execute(db)
        .await
        .expect("property");
}

/// Count all outbox records in the isolated database.
async fn outbox(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM messaging.outbox"#)
        .fetch_one(db)
        .await
        .expect("outbox")
}

/// Count the real once/re-ask marker.
async fn markers(db: &mut PgConnection, request: Uuid) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'name_address_asked'"#,
        request
    )
    .fetch_one(&mut *db)
    .await
    .expect("count")
}

/// Open a job through intake; keeps the retention fixture current even on a later claim date.
async fn job_of(db: &mut PgConnection, request: Uuid) -> Uuid {
    let start = JobStart {
        conversation: request,
        words: "my kitchen sink is leaking",
        emergency: false,
        trade: "plumbing",
        at: at(4),
    };
    match begin_job(db, &start).await.expect("job") {
        Opened::Created(job) | Opened::Existing(job) => job,
        Opened::Refused => panic!("job refused"),
    }
}

/// INT-027: before area check nothing; after it exactly one page question and marker.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn last_question_waits_for_area_and_is_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 11).await;
    let before = outbox(&mut db).await;
    let msg = text_in(contact, "next");
    assert!(
        ask_last_question_for_page(&mut db, session, (&msg, request), true)
            .await
            .expect("before area")
            .is_none()
    );
    assert_eq!(markers(&mut db, request).await, 0);
    area_done(&mut db, request, contact).await;
    let page = ask_last_question_for_page(&mut db, session, (&msg, request), true)
        .await
        .expect("ask")
        .expect("page");
    assert_eq!(page.template, NAME_ADDRESS_TEMPLATE);
    assert_eq!(page.conversation, request);
    assert!(
        page.body
            .contains("Only the business you pick gets this, after you pick it.")
    );
    assert!(
        page.body
            .contains("We never ask about immigration status or ID.")
    );
    assert_eq!(markers(&mut db, request).await, 1);
    assert!(name_address_open(&mut db, contact).await.expect("open"));
    assert!(
        ask_last_question_for_page(&mut db, session, (&msg, request), true)
            .await
            .expect("retry")
            .is_none()
    );
    assert_eq!(markers(&mut db, request).await, 1);
    assert_eq!(outbox(&mut db).await, before);
}

/// D-5997(b): a re-ask writes another marker, unlike the last-question gate.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn name_address_reask_writes_each_marker(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 12).await;
    area_done(&mut db, request, contact).await;
    let before = outbox(&mut db).await;
    let mut msg = text_in(contact, "SAFE");
    for n in 1..=2 {
        msg.inbox_id = Uuid::new_v4();
        msg.received_at = at(4 + n);
        let page = ask_name_address_for_page(&mut db, session, &msg, request, true)
            .await
            .expect("ask")
            .expect("page");
        assert_eq!(page.template, NAME_ADDRESS_TEMPLATE);
        assert_eq!(markers(&mut db, request).await, n);
    }
    assert_eq!(outbox(&mut db).await, before);
}

/// Refused session delivery must not consume the once marker.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn wrong_session_leaves_question_due(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 13).await;
    let (_, other, other_contact) = web(&mut db, 14).await;
    area_done(&mut db, request, contact).await;
    let before = outbox(&mut db).await;
    let msg = text_in(contact, "next");
    assert!(matches!(
        ask_last_question_for_page(&mut db, other, (&msg, request), true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_eq!(markers(&mut db, request).await, 0);
    let forged = text_in(other_contact, "I'm 12");
    assert!(matches!(
        stop_if_under_18_for_page(&mut db, session, &forged, request, true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert!(matches!(
        ask_name_address_for_page(&mut db, session, &forged, request, true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_eq!(markers(&mut db, request).await, 0);
    assert!(
        ask_last_question_for_page(&mut db, session, (&msg, request), true)
            .await
            .expect("own")
            .is_some()
    );
    assert_eq!(markers(&mut db, request).await, 1);
    assert_eq!(outbox(&mut db).await, before);
}

/// PRIV-001: the real answer path stores contact ID, never plaintext in the intake answer.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn answer_is_vault_only(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 15).await;
    area_done(&mut db, request, contact).await;
    job_of(&mut db, request).await;
    let before = outbox(&mut db).await;
    let msg = text_in(contact, "next");
    assert!(
        ask_last_question_for_page(&mut db, session, (&msg, request), true)
            .await
            .expect("ask")
            .is_some()
    );
    let invalid = SecretString::from("Zelda no street number".to_owned());
    assert_eq!(
        take_name_address(
            &mut db,
            &vault(),
            (request, Uuid::new_v4()),
            &invalid,
            at(6)
        )
        .await
        .expect("invalid"),
        Taken::Again
    );
    assert!(
        ask_name_address_for_page(&mut db, session, &msg, request, true)
            .await
            .expect("bad address re-ask")
            .is_some()
    );
    assert_eq!(markers(&mut db, request).await, 2);
    let raw = SecretString::from("Zelda 12 Test Street".to_owned());
    let saved = take_name_address(&mut db, &vault(), (request, Uuid::new_v4()), &raw, at(7))
        .await
        .expect("answer");
    assert_eq!(saved, Taken::Stored(contact));
    assert_vault_only(&mut db, request, contact).await;
    assert_eq!(outbox(&mut db).await, before);
}

/// PRIV-001: the stored answer is a contact reference, never plaintext.
async fn assert_vault_only(db: &mut PgConnection, request: Uuid, contact: Uuid) {
    let choice: String = sqlx::query_scalar!(
        r#"SELECT choice AS "choice!" FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'address_contact'"#,
        request
    )
    .fetch_one(&mut *db)
    .await
    .expect("reference");
    assert!(
        choice == contact.simple().to_string(),
        "contact reference only"
    );
    let leaked = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intake.intake_answer WHERE conversation_id = $1 AND (choice ILIKE '%zelda%' OR choice ILIKE '%test%street%')"#,
        request
    )
    .fetch_one(&mut *db)
    .await
    .expect("count");
    assert_eq!(leaked, 0);
    let sealed: Vec<u8> = sqlx::query_scalar!(
        r#"SELECT address AS "address!" FROM privacy.contact WHERE id = $1"#,
        contact
    )
    .fetch_one(&mut *db)
    .await
    .expect("sealed address");
    assert!(!sealed.is_empty());
    assert!(
        !sealed
            .windows(b"12 Test Street".len())
            .any(|w| w.eq_ignore_ascii_case(b"12 Test Street")),
        "sealed"
    );
    assert!(!name_address_open(db, contact).await.expect("answered"));
}

/// Assert the durable close, cancellation and audit, not only the returned page.
async fn stopped(db: &mut PgConnection, request: Uuid, job: Uuid) {
    let closed = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intake.conversation WHERE id = $1 AND closed_at IS NOT NULL"#,
        request
    )
    .fetch_one(&mut *db)
    .await
    .expect("count");
    assert_eq!(closed, 1);
    let cancelled = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM jobs.job WHERE id = $1 AND status = 'cancelled'"#,
        job
    )
    .fetch_one(&mut *db)
    .await
    .expect("count");
    assert_eq!(cancelled, 1);
    let audited = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM ops.audit_log WHERE subject_id = $1 AND action = 'intake.under_18_closed'"#,
        request
    )
    .fetch_one(&mut *db)
    .await
    .expect("count");
    assert_eq!(audited, 1);
}

/// INT-038: age 18 and another person's age do not stop; 13 stops without purging.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn teen_stop_closes_without_text_or_purge(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 16).await;
    area_done(&mut db, request, contact).await;
    let job = job_of(&mut db, request).await;
    let before = outbox(&mut db).await;
    for words in ["I'm 18", "my 15-year-old broke the door"] {
        let msg = text_in(contact, words);
        assert!(
            stop_if_under_18_for_page(&mut db, session, &msg, request, true)
                .await
                .expect("control")
                .is_none()
        );
    }
    let msg = text_in(contact, "I'm 13");
    let (stop, page) = stop_if_under_18_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("stop")
        .expect("age");
    assert_eq!(stop, AgeStop::Under18);
    assert_eq!(page.expect("page").template, UNDER_18_TEMPLATE);
    stopped(&mut db, request, job).await;
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM intake.property WHERE contact_id = $1"#,
            contact
        )
        .fetch_one(&mut *db)
        .await
        .expect("count"),
        1
    );
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-038: an under-13 stop on the verified page closes, cancels, purges and audits.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn child_stop_purges_on_verified_page(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 17).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    let msg = child(contact);
    let (stop, page) = stop_if_under_18_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("stop")
        .expect("age");
    assert_eq!(stop, AgeStop::Under13);
    assert_eq!(page.map(|p| p.template), Some(UNDER_18_TEMPLATE));
    stopped(&mut db, request, job).await;
    assert_purged(&mut db, request, contact).await;
    assert_eq!(outbox(&mut db).await, before);
}

/// D-6464: another session or another contact is refused before anything closes or purges.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn child_stop_refuses_wrong_session_or_contact(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 18).await;
    let (_, other, other_contact) = web(&mut db, 19).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    for (target, sender) in [(other, contact), (session, other_contact)] {
        let msg = child(sender);
        assert!(matches!(
            stop_if_under_18_for_page(&mut db, target, &msg, request, true).await,
            Err(IntakeError::UnknownRequest)
        ));
        assert_intact(&mut db, request, contact, job).await;
    }
    assert_eq!(outbox(&mut db).await, before);
}

/// Area done and the last question asked; returns the job and the outbox count.
async fn asked(
    db: &mut PgConnection,
    (request, session, contact): (Uuid, Uuid, Uuid),
) -> (Uuid, i64) {
    area_done(db, request, contact).await;
    let job = job_of(db, request).await;
    let msg = text_in(contact, "next");
    assert!(
        ask_last_question_for_page(db, session, (&msg, request), true)
            .await
            .expect("ask")
            .is_some()
    );
    (job, outbox(db).await)
}

/// A fresh "I'm 12" message from `contact`.
fn child(contact: Uuid) -> TextIn<'static> {
    let mut msg = text_in(contact, "I'm 12");
    msg.received_at = at(6);
    msg.inbox_id = Uuid::new_v4();
    msg
}

/// D-6464: the request is open, its job not cancelled, no stop audit, its data kept.
async fn assert_intact(db: &mut PgConnection, request: Uuid, contact: Uuid, job: Uuid) {
    let (open, live, audits, answers, homes) = sqlx::query_as::<_, (bool, bool, i64, i64, i64)>(
        "SELECT (SELECT closed_at IS NULL FROM intake.conversation WHERE id = $1), \
         (SELECT status <> 'cancelled' FROM jobs.job WHERE id = $3), \
         (SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 \
          AND action = 'intake.under_18_closed'), \
         (SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1), \
         (SELECT count(*) FROM intake.property WHERE contact_id = $2)",
    )
    .bind(request)
    .bind(contact)
    .bind(job)
    .fetch_one(&mut *db)
    .await
    .expect("state");
    assert!(open && live);
    assert_eq!((audits, homes), (0, 1));
    assert!(answers > 0);
}

/// INT-038: request data removed, consent retained.
async fn assert_purged(db: &mut PgConnection, request: Uuid, contact: Uuid) {
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM intake.intake_answer WHERE conversation_id = $1"#,
            request
        )
        .fetch_one(&mut *db)
        .await
        .expect("count"),
        0
    );
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM intake.property WHERE contact_id = $1"#,
            contact
        )
        .fetch_one(&mut *db)
        .await
        .expect("count"),
        0
    );
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM intake.consent_record WHERE conversation_id = $1"#,
            request
        )
        .fetch_one(&mut *db)
        .await
        .expect("count"),
        1
    );
}

/// INT-027, INT-043: two concurrent calls must consume only one final-question marker.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn concurrent_final_question_has_one_winner(pool: PgPool) {
    let mut a = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut a, 20).await;
    area_done(&mut a, request, contact).await;
    let before = outbox(&mut a).await;
    let mut b = pool.acquire().await.expect("db");
    let first = text_in(contact, "next");
    let mut second = text_in(contact, "next");
    second.inbox_id = Uuid::new_v4();
    let (x, y) = tokio::join!(
        ask_last_question_for_page(&mut a, session, (&first, request), true),
        ask_last_question_for_page(&mut b, session, (&second, request), true)
    );
    assert_ne!(x.expect("first").is_some(), y.expect("second").is_some());
    assert_eq!(markers(&mut a, request).await, 1);
    assert_eq!(outbox(&mut a).await, before);
}

/// INT-038: an unknown request is refused and a second stop on a closed request changes nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_stop_refuses_unknown_and_closed_requests(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 21).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    let msg = text_in(contact, "I'm 13");
    assert!(matches!(
        stop_if_under_18_for_page(&mut db, session, &msg, Uuid::new_v4(), true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_intact(&mut db, request, contact, job).await;
    let first = stop_if_under_18_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("stop");
    assert_eq!(first.map(|s| s.0), Some(AgeStop::Under18));
    let again = stop_if_under_18_for_page(&mut db, session, &child(contact), request, true)
        .await
        .expect("closed");
    assert!(again.is_none());
    stopped(&mut db, request, job).await;
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-027: the page ask writes no marker before the area check, for an unknown or a closed request.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn page_name_address_waits_for_an_open_request_with_an_area(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 22).await;
    let before = outbox(&mut db).await;
    let msg = text_in(contact, "next");
    for target in [request, Uuid::new_v4()] {
        let page = ask_name_address_for_page(&mut db, session, &msg, target, true)
            .await
            .expect("not yet");
        assert!(page.is_none());
    }
    assert_eq!(markers(&mut db, request).await, 0);
    area_done(&mut db, request, contact).await;
    let stop = text_in(contact, "I'm 13");
    stop_if_under_18_for_page(&mut db, session, &stop, request, true)
        .await
        .expect("stop")
        .expect("closed");
    let closed = ask_name_address_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("closed");
    assert!(closed.is_none());
    assert_eq!(markers(&mut db, request).await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-027: the text ask, unchanged in signature, also refuses another contact and waits for the area.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn text_name_address_refuses_other_contact_and_waits_for_area(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 23).await;
    let (_, _, other_contact) = web(&mut db, 24).await;
    let before = outbox(&mut db).await;
    let own = text_in(contact, "next");
    let early = ask_name_address(&mut db, &secret(), &own, request, true)
        .await
        .expect("before area");
    assert!(early.is_none());
    area_done(&mut db, request, contact).await;
    let forged = text_in(other_contact, "next");
    assert!(matches!(
        ask_name_address(&mut db, &secret(), &forged, request, true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_eq!(markers(&mut db, request).await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-038: the text stop, unchanged in signature, refuses an unknown request and never reopens a closed one.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn text_stop_refuses_unknown_and_closed_requests(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 25).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    let msg = text_in(contact, "I'm 13");
    assert!(matches!(
        stop_if_under_18(&mut db, &secret(), &msg, Uuid::new_v4(), true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_intact(&mut db, request, contact, job).await;
    stop_if_under_18_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("stop")
        .expect("closed");
    let again = stop_if_under_18(&mut db, &secret(), &child(contact), request, true)
        .await
        .expect("closed");
    assert!(again.is_none());
    stopped(&mut db, request, job).await;
    assert_eq!(outbox(&mut db).await, before);
}
