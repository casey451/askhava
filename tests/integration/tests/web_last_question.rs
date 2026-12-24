//! T874; INT-027, INT-043, INT-038, PRIV-001; D-5989, D-5997, D-6101, D-6146.
//! No TD row assigned by the task prompt. Fake data only; real verified web sessions and database.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::rules::{
    AgeStop, Inbound, NAME_ADDRESS_TEMPLATE, Settings, UNDER_18_TEMPLATE,
};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, IntakeError, JobStart, Opened, Taken,
    TextIn, ask_last_question_for_page, ask_name_address, ask_name_address_for_page, begin_job,
    chat_contact, chat_message, check_code, may_text_request, name_address_open, receive_text,
    send_code, start_chat, stop_if_under_18, stop_if_under_18_for_page, take_name_address,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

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
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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

/// T535, CON-005: establish this request's own SMS consent through carrier intake, after
/// the page fixture is complete (page replies refuse a request with an SMS record).
async fn carrier_consent(db: &mut PgConnection, request: Uuid, contact: Uuid) -> i64 {
    let mut msg = text_in(contact, "it drips under the cabinet");
    msg.inbox_id = Uuid::new_v4();
    assert!(!may_text_request(db, request).await.expect("web only"));
    let handled = receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("carrier intake");
    assert_eq!(handled.conversation, Some(request));
    assert!(may_text_request(db, request).await.expect("sms consent"));
    outbox(db).await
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
    assert_purged_with_consent_count(db, request, contact, 1).await;
}

/// INT-038: purge leaves the original consent records (web alone, or web and SMS).
async fn assert_purged_with_consent_count(
    db: &mut PgConnection,
    request: Uuid,
    contact: Uuid,
    expected: i64,
) {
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
        expected
    );
}

/// INT-027, INT-043: two concurrent calls must consume only one final-question marker.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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

/// INT-027, INT-038, D-6464: missing requests, missing sessions and closed requests stay inert.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn direct_reask_and_stop_early_returns(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 21).await;
    let missing = Uuid::new_v4();
    let msg = text_in(contact, "I'm 13");
    let before = outbox(&mut db).await;
    for target in [request, missing] {
        assert!(
            ask_name_address_for_page(&mut db, session, &msg, target, true)
                .await
                .expect("no area or request")
                .is_none()
        );
    }
    assert!(matches!(
        stop_if_under_18_for_page(&mut db, session, &msg, missing, true).await,
        Err(IntakeError::UnknownRequest)
    ));
    area_done(&mut db, request, contact).await;
    assert!(matches!(
        ask_name_address_for_page(&mut db, missing, &msg, request, true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert!(matches!(
        stop_if_under_18_for_page(&mut db, missing, &msg, request, true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_eq!(markers(&mut db, request).await, 0);
    let stop = stop_if_under_18_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("close without job")
        .expect("stop");
    assert_eq!(stop.0, AgeStop::Under18);
    assert_eq!(stop.1.expect("page").template, UNDER_18_TEMPLATE);
    // D-6047 B, D-6549: a stop on the already-closed request still holds and answers `Some`.
    let again = stop_if_under_18_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("already closed")
        .expect("stop holds");
    assert_eq!(again.0, AgeStop::Under18);
    assert_eq!(again.1.expect("page").template, UNDER_18_TEMPLATE);
    assert!(
        ask_name_address_for_page(&mut db, session, &msg, request, true)
            .await
            .expect("closed request")
            .is_none()
    );
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'intake.under_18_closed'")
        .bind(request).fetch_one(&mut *db).await.expect("audit");
    assert_eq!(audits, 2);
    assert_eq!(markers(&mut db, request).await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

/// Execute fixture-only DDL; clear prepared statements after a schema change.
async fn fixture_sql(db: &mut PgConnection, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(&mut *db)
        .await
        .expect("fixture DDL");
    sqlx::Connection::clear_cached_statements(db)
        .await
        .expect("clear cache");
}

/// Hide or restore a column in this isolated database (no production schema change).
async fn hide_column(db: &mut PgConnection, table: &str, column: &str, hide: bool) {
    let hidden = format!("t874_hidden_{column}");
    let (from, to) = if hide {
        (column, hidden.as_str())
    } else {
        (hidden.as_str(), column)
    };
    fixture_sql(
        db,
        &format!("ALTER TABLE {table} RENAME COLUMN {from} TO {to}"),
    )
    .await;
}

/// INT-038, PRIV-007: failing reads leave the child request and job untouched.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stop_read_faults_are_atomic(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 22).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    for (table, column, expected) in [
        ("intake.conversation", "closed_at", IntakeError::Database),
        ("intake.homeowner", "id", IntakeError::Database),
        (
            "intake.consent_record",
            "web_chat_session",
            IntakeError::Database,
        ),
        ("intake.homeowner", "contact_id", IntakeError::Database),
        // D-6047 B, D-6549: the stop reads its own jobs from `intake.request_job`, never
        // the `job.*` answers `close_request` deletes, so that link is the job read faulted.
        ("intake.request_job", "job_id", IntakeError::Database),
        ("jobs.job", "status", IntakeError::Job),
    ] {
        hide_column(&mut db, table, column, true).await;
        let result =
            stop_if_under_18_for_page(&mut db, session, &child(contact), request, true).await;
        hide_column(&mut db, table, column, false).await;
        assert_eq!(result.expect_err(column), expected);
        assert_intact(&mut db, request, contact, job).await;
        assert_eq!(outbox(&mut db).await, before);
    }
}

/// INT-027, INT-043: a failed read never writes a re-ask marker or queues a text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn reask_read_faults_are_atomic(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 23).await;
    area_done(&mut db, request, contact).await;
    let before = outbox(&mut db).await;
    let msg = text_in(contact, "SAFE");
    for (table, column) in [
        ("intake.conversation", "closed_at"),
        ("intake.homeowner", "id"),
        ("intake.homeowner", "contact_id"),
        ("intake.property", "created_at"),
        ("intake.conversation", "first_inbox_id"),
        ("intake.consent_record", "web_chat_session"),
    ] {
        hide_column(&mut db, table, column, true).await;
        let result = ask_name_address_for_page(&mut db, session, &msg, request, true).await;
        hide_column(&mut db, table, column, false).await;
        assert_eq!(result.expect_err(column), IntakeError::Database);
        assert_eq!(markers(&mut db, request).await, 0);
        assert_eq!(outbox(&mut db).await, before);
    }
    let page = ask_name_address_for_page(&mut db, session, &msg, request, true)
        .await
        .expect("recovered")
        .expect("page");
    assert_eq!(page.template, NAME_ADDRESS_TEMPLATE);
    assert_eq!(markers(&mut db, request).await, 1);
}

/// Install one failing trigger function, as in under_13_purge.rs.
async fn fail_function(db: &mut PgConnection) {
    fixture_sql(
        db,
        "CREATE FUNCTION public.t874_fail() RETURNS trigger LANGUAGE plpgsql AS \
        $$ BEGIN RAISE EXCEPTION 'synthetic T874 failure'; END $$",
    )
    .await;
}

/// INT-038, PRIV-007, CALL-010: failed close, move, line-close, audit or commit is atomic.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stop_write_faults_are_atomic(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 24).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    fail_function(&mut db).await;
    for (table, spec, expected) in [
        (
            "intake.conversation",
            "BEFORE UPDATE ON intake.conversation FOR EACH ROW",
            IntakeError::Database,
        ),
        (
            "jobs.status_history",
            "BEFORE INSERT ON jobs.status_history FOR EACH ROW",
            IntakeError::Job,
        ),
        (
            "core.task",
            "BEFORE INSERT ON core.task FOR EACH ROW WHEN (NEW.kind = 'calls.close_line')",
            IntakeError::Job,
        ),
        (
            "ops.audit_log",
            "BEFORE INSERT ON ops.audit_log FOR EACH ROW WHEN (NEW.action = 'intake.under_18_closed')",
            IntakeError::Audit,
        ),
        (
            "intake.conversation",
            "AFTER UPDATE ON intake.conversation DEFERRABLE INITIALLY DEFERRED FOR EACH ROW",
            IntakeError::Database,
        ),
    ] {
        let constraint = if spec.starts_with("AFTER") {
            "CONSTRAINT "
        } else {
            ""
        };
        fixture_sql(
            &mut db,
            &format!(
                "CREATE {constraint}TRIGGER t874_fault {spec} EXECUTE FUNCTION public.t874_fail()"
            ),
        )
        .await;
        let result =
            stop_if_under_18_for_page(&mut db, session, &child(contact), request, true).await;
        fixture_sql(&mut db, &format!("DROP TRIGGER t874_fault ON {table}")).await;
        assert_eq!(result.expect_err(spec), expected);
        assert_intact(&mut db, request, contact, job).await;
        assert_eq!(outbox(&mut db).await, before);
    }
    let result = stop_if_under_18_for_page(&mut db, session, &child(contact), request, true)
        .await
        .expect("recovered")
        .expect("stop");
    assert_eq!(result.0, AgeStop::Under13);
    stopped(&mut db, request, job).await;
    assert_purged(&mut db, request, contact).await;
}

/// INT-027, INT-043: marker-write and deferred-commit failure cannot consume the ask.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn reask_write_faults_are_atomic(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 25).await;
    area_done(&mut db, request, contact).await;
    let before = outbox(&mut db).await;
    fail_function(&mut db).await;
    let msg = text_in(contact, "SAFE");
    for spec in [
        "TRIGGER t874_fault BEFORE INSERT ON intake.intake_answer FOR EACH ROW",
        "CONSTRAINT TRIGGER t874_fault AFTER INSERT ON intake.intake_answer DEFERRABLE INITIALLY DEFERRED FOR EACH ROW",
    ] {
        fixture_sql(
            &mut db,
            &format!("CREATE {spec} EXECUTE FUNCTION public.t874_fail()"),
        )
        .await;
        let result = ask_name_address_for_page(&mut db, session, &msg, request, true).await;
        fixture_sql(&mut db, "DROP TRIGGER t874_fault ON intake.intake_answer").await;
        assert_eq!(result.expect_err(spec), IntakeError::Database);
        assert_eq!(markers(&mut db, request).await, 0);
        assert_eq!(outbox(&mut db).await, before);
    }
    assert_eq!(
        ask_name_address_for_page(&mut db, session, &msg, request, true)
            .await
            .expect("retry")
            .expect("page")
            .template,
        NAME_ADDRESS_TEMPLATE
    );
    assert_eq!(markers(&mut db, request).await, 1);
}

/// INT-038, CON-021: a real outbox failure is not mistaken for a consent refusal.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_sink_failure_rolls_back_stop_and_reask(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 26).await;
    let (job, _) = asked(&mut db, (request, session, contact)).await;
    let before = carrier_consent(&mut db, request, contact).await;
    fail_function(&mut db).await;
    fixture_sql(&mut db, "CREATE TRIGGER t874_fault BEFORE INSERT ON messaging.outbox FOR EACH ROW EXECUTE FUNCTION public.t874_fail()").await;
    let msg = child(contact);
    assert!(matches!(
        stop_if_under_18(&mut db, &secret(), &msg, request, true).await,
        Err(IntakeError::Outbox)
    ));
    assert!(matches!(
        ask_name_address(&mut db, &secret(), &msg, request, true).await,
        Err(IntakeError::Outbox)
    ));
    fixture_sql(&mut db, "DROP TRIGGER t874_fault ON messaging.outbox").await;
    assert_intact(&mut db, request, contact, job).await;
    assert_eq!(markers(&mut db, request).await, 1);
    assert_eq!(outbox(&mut db).await, before);
    let sent = ask_name_address(&mut db, &secret(), &msg, request, true)
        .await
        .expect("retry")
        .expect("text");
    assert_eq!(sent.template, NAME_ADDRESS_TEMPLATE);
    assert_eq!(markers(&mut db, request).await, 2);
    assert_eq!(outbox(&mut db).await, before + 1);
}

/// Wait for an exact pair of PostgreSQL backends, not a sleep-based race.
async fn wait_for_backend(pool: &PgPool, worker: i32, holder: i32) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let blocked: bool = sqlx::query_scalar("SELECT $2 = ANY(pg_blocking_pids($1))")
                .bind(worker)
                .bind(holder)
                .fetch_one(pool)
                .await
                .expect("blocking state");
            if blocked {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("worker never waited on expected lock");
}

/// Get the backend PID before starting the race.
async fn backend(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(db)
        .await
        .expect("backend")
}

/// INT-027, INT-038: a close winning the homeowner lock prevents a stale re-ask.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn reask_rechecks_closed_state_after_lock(pool: PgPool) {
    let mut a = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut a, 27).await;
    area_done(&mut a, request, contact).await;
    let before = outbox(&mut a).await;
    let mut b = pool.acquire().await.expect("worker");
    let (holder, worker) = (backend(&mut a).await, backend(&mut b).await);
    let mut tx = sqlx::Connection::begin(&mut *a).await.expect("lock tx");
    sqlx::query("SELECT h.id FROM intake.homeowner h JOIN intake.conversation c ON c.homeowner_id = h.id WHERE c.id = $1 FOR UPDATE OF h")
        .bind(request).execute(&mut *tx).await.expect("homeowner lock");
    let racer = tokio::spawn(async move {
        ask_name_address_for_page(&mut b, session, &text_in(contact, "SAFE"), request, true).await
    });
    wait_for_backend(&pool, worker, holder).await;
    let closed =
        stop_if_under_18_for_page(&mut tx, session, &text_in(contact, "I'm 13"), request, true)
            .await
            .expect("close")
            .expect("stop");
    assert_eq!(closed.0, AgeStop::Under18);
    tx.commit().await.expect("unlock");
    assert!(racer.await.expect("worker").expect("recheck").is_none());
    assert_eq!(markers(&mut a, request).await, 0);
    assert_eq!(outbox(&mut a).await, before);
}

/// Count masked-line close tasks for one job.
async fn line_closes(db: &mut PgConnection, job: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = 'calls.close_line' AND payload->>'job' = $1",
    )
    .bind(job.to_string())
    .fetch_one(db)
    .await
    .expect("line tasks")
}

/// INT-038, CALL-010: an already-final job must not move or queue another line close.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stop_keeps_final_job(pool: PgPool) {
    use laftly_jobs::api::{JobStatus, current, move_to};
    use laftly_ops::api::Actor;
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 28).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    let from = current(&mut db, job).await.expect("job").status;
    let applied = move_to(
        &mut db,
        job,
        (from, JobStatus::Cancelled),
        at(5),
        Actor::System,
    )
    .await
    .expect("cancel");
    assert!(matches!(applied, laftly_core::api::Guarded::Applied(())));
    let final_row = current(&mut db, job).await.expect("final");
    let lines = line_closes(&mut db, job).await;
    let stop =
        stop_if_under_18_for_page(&mut db, session, &text_in(contact, "I'm 13"), request, true)
            .await
            .expect("stop")
            .expect("age");
    assert_eq!(stop.0, AgeStop::Under18);
    stopped(&mut db, request, job).await;
    assert_eq!(
        current(&mut db, job).await.expect("unchanged").version,
        final_row.version
    );
    assert_eq!(line_closes(&mut db, job).await, lines);
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-038, CALL-010: a competing job move wins before the guarded cancel can apply.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stop_does_not_repeat_a_racing_cancel(pool: PgPool) {
    use laftly_jobs::api::{JobStatus, current, move_to};
    use laftly_ops::api::Actor;
    let mut a = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut a, 29).await;
    let (job, before) = asked(&mut a, (request, session, contact)).await;
    let old = current(&mut a, job).await.expect("job");
    let mut b = pool.acquire().await.expect("worker");
    let (holder, worker) = (backend(&mut a).await, backend(&mut b).await);
    let mut tx = sqlx::Connection::begin(&mut *a).await.expect("lock tx");
    sqlx::query("SELECT id FROM jobs.job WHERE id = $1 FOR UPDATE")
        .bind(job)
        .execute(&mut *tx)
        .await
        .expect("job lock");
    let racer = tokio::spawn(async move {
        stop_if_under_18_for_page(&mut b, session, &text_in(contact, "I'm 13"), request, true).await
    });
    wait_for_backend(&pool, worker, holder).await;
    let applied = move_to(
        &mut tx,
        job,
        (old.status, JobStatus::Cancelled),
        at(5),
        Actor::System,
    )
    .await
    .expect("winning move");
    assert!(matches!(applied, laftly_core::api::Guarded::Applied(())));
    laftly_jobs::api::queue_line_close(
        &mut tx,
        job,
        laftly_jobs::api::LineCloseReason::Cancelled,
        at(5),
    )
    .await
    .expect("winner's line close");
    tx.commit().await.expect("unlock");
    let result = racer.await.expect("worker").expect("stop").expect("age");
    assert_eq!(result.0, AgeStop::Under18);
    assert_eq!(result.1.expect("page").template, UNDER_18_TEMPLATE);
    stopped(&mut a, request, job).await;
    assert_eq!(
        current(&mut a, job).await.expect("job").version,
        old.version + 1
    );
    assert_eq!(line_closes(&mut a, job).await, 1);
    assert_eq!(outbox(&mut a).await, before);
}

/// INT-027, CON-005, CON-021: no consent cannot produce a text or a name/address marker.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn reask_without_consent_keeps_no_marker(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let contact = Uuid::from_u128(0x874030);
    // Same deliberately unconsented fixture as guarded_enqueue::no_consent.
    let home: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now()) RETURNING id",
    )
    .bind(contact)
    .fetch_one(&mut *db)
    .await
    .expect("homeowner");
    let msg = text_in(contact, "SAFE");
    let request: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
         consent_template, consent_sent_at, opened_at) \
         VALUES ($1, 'en', $2, 'consent', now(), now()) RETURNING id",
    )
    .bind(home)
    .bind(msg.inbox_id)
    .fetch_one(&mut *db)
    .await
    .expect("request");
    area_done(&mut db, request, contact).await;
    let before = outbox(&mut db).await;
    assert!(matches!(
        ask_name_address(&mut db, &secret(), &msg, request, true).await,
        Err(IntakeError::NoConsent)
    ));
    assert_eq!(markers(&mut db, request).await, 0);
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-038, D-6464: if the second page lookup fails, even the authorized close rolls back.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn age_page_delivery_failure_rolls_back(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 31).await;
    let (job, before) = asked(&mut db, (request, session, contact)).await;
    // The initial page check occurs before the close. The transactional DDL is rolled back
    // together with the close; it neither creates nor deletes any consent record.
    fixture_sql(
        &mut db,
        "CREATE FUNCTION public.t874_hide_page() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN ALTER TABLE intake.consent_record RENAME COLUMN web_chat_session TO t874_hidden_web_chat_session; RETURN NEW; END $$; \
         CREATE TRIGGER t874_fault AFTER UPDATE ON intake.conversation FOR EACH ROW \
         EXECUTE FUNCTION public.t874_hide_page()",
    )
    .await;
    let result = stop_if_under_18_for_page(&mut db, session, &child(contact), request, true).await;
    fixture_sql(&mut db, "DROP TRIGGER t874_fault ON intake.conversation").await;
    assert_eq!(
        result.expect_err("second page lookup"),
        IntakeError::Database
    );
    assert_intact(&mut db, request, contact, job).await;
    assert_eq!(outbox(&mut db).await, before);
    let stop = stop_if_under_18_for_page(&mut db, session, &child(contact), request, true)
        .await
        .expect("retry after rollback")
        .expect("stop");
    assert_eq!(stop.0, AgeStop::Under13);
    assert_eq!(stop.1.expect("page").template, UNDER_18_TEMPLATE);
    stopped(&mut db, request, job).await;
    assert_purged(&mut db, request, contact).await;
}

/// INT-038, D-6047 B: the stop audit rows of `request`; each stop that holds writes one.
async fn stop_audits(db: &mut PgConnection, request: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'intake.under_18_closed'",
    )
    .bind(request)
    .fetch_one(&mut *db)
    .await
    .expect("audits")
}

/// INT-038: an unknown request is refused; a second stop on a closed request holds (D-6047 B).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
    stopped(&mut db, request, job).await;
    // D-6047 B, D-6549: an under-13 stop on the closed request holds: `Some`, purged, no text.
    let again = stop_if_under_18_for_page(&mut db, session, &child(contact), request, true)
        .await
        .expect("closed");
    assert_eq!(again.map(|s| s.0), Some(AgeStop::Under13));
    assert_eq!(stop_audits(&mut db, request).await, 2);
    assert_purged(&mut db, request, contact).await;
    assert_eq!(outbox(&mut db).await, before);
}

/// INT-027: the page ask writes no marker before the area check, for an unknown or a closed request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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

/// INT-038: the text stop, unchanged in signature, refuses an unknown request; on a closed one it holds (D-6047 B).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_stop_refuses_unknown_and_closed_requests(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (request, session, contact) = web(&mut db, 25).await;
    let (job, _) = asked(&mut db, (request, session, contact)).await;
    let before = carrier_consent(&mut db, request, contact).await;
    let msg = text_in(contact, "I'm 13");
    assert!(matches!(
        stop_if_under_18(&mut db, &secret(), &msg, Uuid::new_v4(), true).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_intact(&mut db, request, contact, job).await;
    let first = stop_if_under_18(&mut db, &secret(), &msg, request, true)
        .await
        .expect("stop")
        .expect("closed");
    assert_eq!(first.0, AgeStop::Under18);
    assert_eq!(first.1.expect("age reply").template, UNDER_18_TEMPLATE);
    stopped(&mut db, request, job).await;
    assert_eq!(outbox(&mut db).await, before + 1);
    // D-6047 B, D-6549: the text stop on the closed request holds: `Some`, purged, its reply
    // queued once, and a repeat of that inbound adds no second outbox row.
    let msg = child(contact);
    let again = stop_if_under_18(&mut db, &secret(), &msg, request, true)
        .await
        .expect("closed")
        .expect("stop holds");
    assert_eq!(again.0, AgeStop::Under13);
    assert_eq!(stop_audits(&mut db, request).await, 2);
    assert_purged_with_consent_count(&mut db, request, contact, 2).await;
    assert!(
        may_text_request(&mut db, request)
            .await
            .expect("sms retained")
    );
    assert!(again.1.is_some(), "the age reply is queued once");
    assert_eq!(outbox(&mut db).await, before + 2);
    let repeat = stop_if_under_18(&mut db, &secret(), &msg, request, true)
        .await
        .expect("repeat");
    assert_eq!(repeat.map(|s| s.0), Some(AgeStop::Under13));
    assert_eq!(outbox(&mut db).await, before + 2);
}

/// L-1588, INT-029, PRIV-001: even on a bare connection the vault write,
/// answer and waiting pick's notification must commit together.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn address_save_rolls_back_when_release_notification_fails(pool: PgPool) {
    use laftly_intake::api::{AskedAgain, ask_again};

    let mut db = pool.acquire().await.expect("db");
    let (request, _, contact) = web(&mut db, 52).await;
    area_done(&mut db, request, contact).await;
    let job = job_of(&mut db, request).await;
    carrier_consent(&mut db, request, contact).await;
    let pick = Uuid::new_v4();
    assert_eq!(
        ask_again(&mut db, &secret(), (job, pick), at(5)).await,
        Ok(AskedAgain::Asked)
    );
    sqlx::query(
        "ALTER TABLE core.task ADD CONSTRAINT refuse_address_in CHECK (kind <> 'intake.address_in')",
    )
    .execute(&mut *db)
    .await
    .expect("refuse the release notification");
    let input = (request, Uuid::new_v4());
    let raw = SecretString::from("Zelda 12 Test Street".to_owned());
    assert_eq!(
        take_name_address(&mut db, &vault(), input, &raw, at(6)).await,
        Err(IntakeError::Database)
    );
    assert_no_address_saved(&mut db, request, contact).await;
    sqlx::query("ALTER TABLE core.task DROP CONSTRAINT refuse_address_in")
        .execute(&mut *db)
        .await
        .expect("allow release notification");
    assert_eq!(
        take_name_address(&mut db, &vault(), input, &raw, at(6)).await,
        Ok(Taken::Stored(contact))
    );
    assert_vault_only(&mut db, request, contact).await;
    let notifications: Vec<serde_json::Value> =
        sqlx::query_scalar("SELECT payload FROM core.task WHERE kind = 'intake.address_in'")
            .fetch_all(&mut *db)
            .await
            .expect("notifications");
    assert_eq!(notifications, vec![serde_json::json!({"pick": pick})]);
}

/// Neither private data nor the answer or release event survived the failed save.
async fn assert_no_address_saved(db: &mut PgConnection, request: Uuid, contact: Uuid) {
    let rolled_back: bool = sqlx::query_scalar(
        "SELECT name IS NULL AND address IS NULL
         AND NOT EXISTS (SELECT FROM intake.intake_answer
                         WHERE conversation_id = $2 AND question_id = 'address_contact')
         AND NOT EXISTS (SELECT FROM core.task WHERE kind = 'intake.address_in')
         FROM privacy.contact WHERE id = $1",
    )
    .bind(contact)
    .bind(request)
    .fetch_one(db)
    .await
    .expect("no saved address or notification");
    assert!(rolled_back);
}
