//! T876; TD-TXT-40; D-5989, D-5995, D-5997. Real cards-out worker, verified web-chat
//! request, update-address APIs, fixed clock; fake data only.

use std::collections::BTreeSet;
use std::sync::Mutex;

use laftly_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};

use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, pause_self, request_welcome,
    save_business_name, set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    CardsOutKeys, CardsSent, ChatError, ChatIn, ChatSettings, Checked, CodeStep, JobStart, Opened,
    TextIn, WebUpdateMark, ZipStep, answer_zip, answer_zip_for_page, ask_zip, ask_zip_for_page,
    begin_job, chat_contact, chat_message, check_code, close_from_page, has_web_update_mark,
    mark_web_update, receive_text, send_approved, send_code, start_chat, store_web_update_address,
    web_dispatch,
};
use laftly_integration::set_app_role;
use laftly_licensing::api::import_city_list;
use laftly_messaging::api::{
    DailyLimit, EmailSent, EmailTo, Language, MailboxKind, PostalAddress, UpdateChannel,
    send_email, set_update_channel, set_update_footer, update_channel,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::{
    CommonWords, Known, NameMemory, NewContact, UpdateAddress, Vault, confirm_update_address,
    mark_update_bounced, scrub, store_contact, store_shared_email, store_update_address,
    update_status,
};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff::civil::date;
use jiff_sqlx::ToSqlx;
use laftly_quotes::api::{
    CardFacts, CardParts, DEFAULT_MIN_WORDS, JobCard, Place, build_card, card_digest, keep_card,
    keep_description,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

const TOWN: &str = "lake_havasu_city";
const CLEANING: &str = "house_cleaning";
const REGULAR: &str = "regular cleaning";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-9001,Sample Shine One LLC,,,2019-03-04\nCL-9002,Sample Shine Two LLC,,,2019-03-04\n\
CL-9003,Sample Shine Three LLC,,,2019-03-04\nCL-9004,Sample Shine Four LLC,,,2019-03-04\n";

/// 10:00 Arizona.
const DAY: &str = "2026-11-02T17:00:00Z";

/// Parse a fixed instant.
fn ts(s: &str) -> Timestamp {
    s.parse().expect("instant")
}

/// Later.
fn later(s: &str, minutes: i64) -> Timestamp {
    ts(s) + jiff::SignedDuration::from_mins(minutes)
}

/// Vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x51), &key(0x61), &url).expect("vault")
}

/// Secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-251".to_owned())
}

/// Keys.
fn keys() -> CardsOutKeys {
    CardsOutKeys::new(secret(), vault())
}

/// Text.
fn text<'a>(contact: Uuid, words: &'a str, at: Timestamp) -> TextIn<'a> {
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound,
        received_at: at,
    }
}

/// One request: her contact, the request and its job.
#[derive(Clone, Copy)]
struct Request {
    her: Uuid,
    conversation: Uuid,
    job: Uuid,
}

/// A homeowner with `phone` texts in, gets a house-cleaning job and answers the ZIP question.
async fn request(db: &mut PgConnection, phone: &str, at: Timestamp) -> Request {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(phone.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let words = "please clean my whole house every other week";
    let handled = receive_text(db, &secret(), &text(her, words, at), Settings::default()).await;
    let conversation = handled.expect("open").conversation.expect("request");
    let job = job(db, conversation, CLEANING, at).await;
    let first = text(her, "", at);
    ask_zip(db, &secret(), (&first, conversation), Settings::default())
        .await
        .expect("asked");
    let reply = text(her, "86403", at);
    let zip = answer_zip(db, &secret(), (&reply, conversation), Settings::default()).await;
    assert!(matches!(zip.expect("zip"), ZipStep::Stored(_)));
    Request {
        her,
        conversation,
        job,
    }
}

/// Job.
async fn job(db: &mut PgConnection, conversation: Uuid, trade: &str, at: Timestamp) -> Uuid {
    let start = JobStart {
        conversation,
        words: "please clean my whole house every other week",
        emergency: false,
        trade,
        at,
    };
    let Ok(Opened::Created(job)) = begin_job(db, &start).await else {
        panic!("a new job");
    };
    job
}

/// Stores her scrubbed words and the card for `job` with its facts; returns the card.
async fn store(db: &mut PgConnection, r: Request, job: Uuid, emergency: bool) -> JobCard {
    let words = "Whole house cleaning every other week, three bedrooms";
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let scrubbed = scrub(words, &known, &mut NameMemory::default());
    let at = ts(DAY);
    let kept = keep_description(db, (r.conversation, job), Uuid::new_v4(), &scrubbed, at).await;
    assert_eq!(kept, Ok(true));
    let card = build_card(&parts(scrubbed.as_str()), DEFAULT_MIN_WORDS);
    let facts = CardFacts {
        category: CLEANING.to_owned(),
        candidates: vec![REGULAR.to_owned()],
        emergency,
    };
    let digest = card_digest(card.text());
    let ids = (r.conversation, job);
    keep_card(db, ids, &digest, &card, &facts, at)
        .await
        .expect("kept");
    card
}

/// Parts.
fn parts(words: &str) -> CardParts {
    CardParts {
        category: "House cleaning".to_owned(),
        town: "Lake Havasu City".to_owned(),
        place: Place::House,
        description: words.to_owned(),
        answers: Vec::new(),
        timing: None,
        danger: None,
        photos: Vec::new(),
        concept: None,
    }
}

/// How a test business differs from an ordinary one that may get the card.
#[derive(Clone, Copy, Default)]
struct Shape {
    /// No welcome email went, so `may_get_cards` is false (TD-BIZ-41).
    no_consent: bool,
    /// A capability row: (largest job in cents or none for no limit, recurring work).
    capability: Option<(Option<i64>, bool)>,
    /// It paused itself.
    paused: bool,
}

/// An active business numbered `n` (1 to 4, its city-list name) serving the town and ticking
/// regular cleaning.
async fn business(db: &mut PgConnection, n: u128, shape: Shape) -> Uuid {
    let t = ts("2026-11-01T17:00:00Z");
    let b = create(db, false, t).await.expect("business");
    add_owner(db, b, Uuid::new_v4(), t).await.expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, b, Event::Checked(ok), Actor::System, t)
        .await
        .expect("active");
    if !shape.no_consent {
        request_welcome(db, b, t).await.expect("welcome");
        welcome_sent(db, b, t).await.expect("sent");
    }
    let name = ["One", "Two", "Three", "Four"][usize::try_from(n - 1).expect("n")];
    let name = format!("Sample Shine {name} LLC");
    save_business_name(db, b, (&name, None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = JobTypeChoice::new(CLEANING, REGULAR);
    let allowed: BTreeSet<_> = [choice.clone()].into();
    set_job_types(db, b, &[choice], &allowed, actor)
        .await
        .expect("job types");
    finish_shape(db, b, shape).await;
    b
}

/// Finish shape.
async fn finish_shape(db: &mut PgConnection, b: Uuid, shape: Shape) {
    if let Some((largest, recurring)) = shape.capability {
        sqlx::query(
            "INSERT INTO businesses.capability (business_id, largest_job_cents, recurring, \
             changed_at) VALUES ($1, $2, $3, now())",
        )
        .bind(b)
        .bind(largest)
        .bind(recurring)
        .execute(&mut *db)
        .await
        .expect("capability");
    }
    if shape.paused {
        pause_self(db, b, ts("2026-11-01T18:00:00Z"))
            .await
            .expect("paused");
    }
}

/// The catalog and the fake city list, once per database; then the app role, as production runs.
async fn setup(pool: &PgPool) -> PgConnection {
    let mut db = pool.acquire().await.expect("conn").detach();
    load_embedded(&mut db).await.expect("catalog");
    import_city_list(&mut db, date(2026, 11, 1), CITY)
        .await
        .expect("city list");
    set_app_role(&mut db).await.expect("SET ROLE laftly_app");
    db
}

/// (card rows, card-notice tasks) of `job`.
async fn counts(db: &mut PgConnection, job: Uuid) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM quotes.job_card WHERE job_id = $1), \
         (SELECT count(*) FROM core.task WHERE kind = 'messaging.business_notice' \
          AND payload->>'job' = $1::text)",
    )
    .bind(job)
    .fetch_one(db)
    .await
    .expect("counts")
}

/// Verify stand-in used by the existing web chat harness.
struct ChatVerify;
impl CodeStep for ChatVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Record-free fake send.
    async fn send(&self, _: &SecretString, _: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Accept only the test code.
    async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == "246810")
    }
}

/// INT-049: each request must have its own verified ZIP, including a returning homeowner.
async fn page_zip(
    db: &mut PgConnection,
    session: Uuid,
    her: Uuid,
    conversation: Uuid,
    at: Timestamp,
) {
    ask_zip_for_page(
        db,
        session,
        (&text(her, "", at), conversation),
        Settings::default(),
    )
    .await
    .expect("ask zip");
    let zip = answer_zip_for_page(
        db,
        session,
        (&text(her, "86403", at), conversation),
        Settings::default(),
    )
    .await
    .expect("zip");
    assert!(matches!(zip, ZipStep::Stored(_)));
}

/// Open a verified web-only request, and seed the ZIP via the real page ZIP route.
async fn web_request(db: &mut PgConnection) -> Request {
    let (conversation, session, her) = verify_web(db, "fake-t876-chat-session", ts(DAY)).await;
    let at = ts(DAY);
    let job = job(db, conversation, CLEANING, at).await;
    page_zip(db, session, her, conversation, at).await;
    Request {
        her,
        conversation,
        job,
    }
}

/// A new real verified session on the same test phone.
async fn verify_web(db: &mut PgConnection, session_key: &str, at: Timestamp) -> (Uuid, Uuid, Uuid) {
    let key = SecretString::from(session_key.to_owned());
    let phone = SecretString::from("928-555-0176");
    let v = vault();
    let s = secret();
    start_chat(db, &key, None, at).await.expect("chat");
    let first = ChatIn {
        message_id: Uuid::new_v4(),
        words: "please clean my whole house every other week",
        received_at: at,
    };
    chat_message(db, &s, &key, &first, Settings::default())
        .await
        .expect("message");
    send_code(db, (&v, &ChatVerify), &key, &phone, at)
        .await
        .expect("send");
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let Checked::Verified(conversation, _) = check_code(
        db,
        (&s, &v, &ChatVerify),
        &key,
        (&phone, "246810"),
        (settings, at),
    )
    .await
    .expect("verify") else {
        panic!("web request not verified")
    };
    let her = chat_contact(db, &key)
        .await
        .expect("contact lookup")
        .expect("contact");
    let session: Uuid = sqlx::query_scalar("SELECT web_chat_session FROM intake.consent_record WHERE conversation_id = $1 AND channel = 'web_chat'").bind(conversation).fetch_one(&mut *db).await.expect("session");
    (conversation, session, her)
}

/// Create one approved card, using the durable approval marker read by approved_card.
/// This fixture bypasses UI approval only; send_approved itself is the real worker path.
async fn approved(db: &mut PgConnection, r: Request) -> String {
    let card = store(db, r, r.job, false).await;
    let digest = card_digest(card.text());
    let question = format!("card.{}", r.job.simple());
    let choice = format!("sent.{digest}");
    sqlx::query("INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) VALUES ($1, $2, $3, now())")
        .bind(r.conversation).bind(question).bind(choice).execute(&mut *db).await.expect("approval fixture");
    assert!(
        laftly_intake::api::approved_card(db, (r.conversation, r.job), &card)
            .await
            .expect("approved")
    );
    digest
}

/// One fake address, independent of the vault contact's shared email.
async fn address(db: &mut PgConnection, r: Request) -> Uuid {
    let typed = UpdateAddress::parse("zelda@example.invalid").expect("address shape");
    store_update_address(db, &vault(), r.her, &typed, ts(DAY))
        .await
        .expect("address stored")
}

/// The actual queued cards-out email's subject IDs and rendered plain body.
async fn emails(db: &mut PgConnection, r: Request) -> Vec<(Vec<Uuid>, String)> {
    sqlx::query_as("SELECT subject_ids, coalesce(plain, '') FROM messaging.email_outbox WHERE recipient_id = $1 AND template_id = 'update.cards_out_web_email'")
        .bind(r.her).fetch_all(db).await.expect("email rows")
}

/// Run the real regular cards-out worker, returning the number of new card recipients.
async fn run(db: &mut PgConnection, r: Request, digest: &str) -> usize {
    let sent = send_approved(db, &keys(), (r.conversation, r.job, digest), later(DAY, 40))
        .await
        .expect("send approved");
    let CardsSent::Sent { recipients, .. } = sent else {
        panic!("cards not sent")
    };
    recipients.len()
}

/// A fixture with one eligible business and a web-only or SMS request.
async fn fixture(pool: &PgPool, web: bool) -> (PgConnection, Request, String) {
    let postal = PostalAddress::new("PO Box 0730, Sample City, AZ 86400", MailboxKind::PoBox)
        .expect("postal");
    set_update_footer(postal);
    let mut db = setup(pool).await;
    business(&mut db, 1, Shape::default()).await;
    let r = if web {
        web_request(&mut db).await
    } else {
        request(&mut db, "+19285550177", ts(DAY)).await
    };
    let digest = approved(&mut db, r).await;
    (db, r, digest)
}

/// Test the row's job/address binding, copy and confirm-link policy without printing contact data.
async fn assert_email(db: &mut PgConnection, r: Request, row: Uuid, confirm: bool) {
    let rows = emails(db, r).await;
    assert_eq!(rows.len(), 1);
    let sms: i64 = sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id IN ('request_out', 'request_out_held', 'request_out_today', 'request_out_slow')").bind(r.her).fetch_one(&mut *db).await.expect("cards-out SMS rows");
    assert_eq!(sms, 0);
    let (ids, plain) = &rows[0];
    assert!(ids.contains(&r.job) && ids.contains(&row));
    assert!(plain.contains("is out to 1 House cleaning businesses."));
    assert!(plain.contains("Not every business answers."));
    assert!(plain.contains("We'll email you when the first quote comes in."));
    assert!(plain.contains("Your quote page:"));
    assert_eq!(plain.contains("Confirm this email:"), confirm);
}

/// Email channel, unconfirmed address, exactly one update; replay creates no second email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_email_unconfirmed_and_replay(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    let row = address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Email, ts(DAY))
        .await
        .expect("channel");
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert_email(&mut db, r, row, true).await;
    assert_eq!(run(&mut db, r, &digest).await, 0);
    assert_email(&mut db, r, row, true).await;
}

/// Both channel and confirmed address get the same email with no confirm link.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_both_confirmed_no_confirm_link(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    let row = address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Both, ts(DAY))
        .await
        .expect("channel");
    assert!(
        confirm_update_address(&mut db, row, ts(DAY))
            .await
            .expect("confirmed")
    );
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert_email(&mut db, r, row, false).await;
}

/// No stored address means no email even if the stored channel is Email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_no_address_no_email(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Email, ts(DAY))
        .await
        .expect("channel");
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert!(emails(&mut db, r).await.is_empty());
}

/// A bounced address cannot receive cards-out even if its channel is still Email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_bounced_no_email(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    let row = address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Email, ts(DAY))
        .await
        .expect("channel");
    assert!(
        mark_update_bounced(&mut db, row, ts(DAY))
            .await
            .expect("bounce")
    );
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert!(emails(&mut db, r).await.is_empty());
}

/// A stored Text choice cannot receive the new email even with an address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_text_channel_no_email(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Text, ts(DAY))
        .await
        .expect("channel");
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert!(emails(&mut db, r).await.is_empty());
}

/// SMS request remains outside the web-only email branch.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_sms_request_no_cards_out_email(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, false).await;
    address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Both, ts(DAY))
        .await
        .expect("channel");
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert!(emails(&mut db, r).await.is_empty());
}

/// Fault injection proves card rows and notice tasks roll back if the email insert fails.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_email_failure_rolls_back_cards_transaction(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    let row = address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Email, ts(DAY))
        .await
        .expect("channel");
    sqlx::query("CREATE FUNCTION public.fail_cards_email() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.template_id = 'update.cards_out_web_email' THEN RAISE EXCEPTION 'test injected failure'; END IF; RETURN NEW; END $$").execute(&pool).await.expect("fault function");
    sqlx::query("CREATE TRIGGER fail_cards_email BEFORE INSERT ON messaging.email_outbox FOR EACH ROW EXECUTE FUNCTION public.fail_cards_email()").execute(&pool).await.expect("fault trigger");
    let failed = send_approved(
        &mut db,
        &keys(),
        (r.conversation, r.job, &digest),
        later(DAY, 40),
    )
    .await;
    assert!(
        failed.is_err(),
        "email insertion failure must fail cards worker"
    );
    assert_eq!(counts(&mut db, r.job).await, (0, 0));
    assert!(emails(&mut db, r).await.is_empty());
    sqlx::query("DROP TRIGGER fail_cards_email ON messaging.email_outbox")
        .execute(&pool)
        .await
        .expect("remove fault");
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert_eq!(counts(&mut db, r.job).await, (1, 1));
    assert_email(&mut db, r, row, true).await;
}
/// The routed quote update templates, `quote_update_one` a wording of the second (D-7644); cards-out email is a direct queue path.
#[test]
fn td_txt_40_quote_update_templates_unchanged() {
    assert_eq!(
        laftly_messaging::api::UPDATE_TEMPLATES,
        [
            "first_quote",
            "quote_update",
            "quote_update_one",
            "all_quotes_in"
        ]
    );
}

/// N01: exercise the actual reply dispatcher; a missing T878 seam must fail, not fake a choice.
async fn later_choice(
    db: &mut PgConnection,
    earlier: Request,
    channel: UpdateChannel,
    choice: &str,
) -> (Request, i64) {
    let (r, session) = later_request(db, earlier, channel).await;
    let (her, conversation) = (r.her, r.conversation);
    let mut tx = db.begin().await.expect("marker transaction");
    assert!(
        mark_web_update(&mut tx, conversation, WebUpdateMark::Asked, later(DAY, 3))
            .await
            .expect("open 11a fixture")
    );
    tx.commit().await.expect("marker commit");
    let before = update_status(db, her)
        .await
        .expect("status")
        .expect("address");
    let sms_before = homeowner_sms(db, her).await;
    let turn = web_dispatch(
        db,
        (session, conversation),
        &text(her, choice, later(DAY, 4)),
        Settings::default(),
    )
    .await
    .expect("actual page choice");
    assert!(
        turn.replies
            .iter()
            .any(|r| r.body.contains("You're getting updates by email now."))
    );
    let marker = if choice == "SKIP" {
        WebUpdateMark::Closed
    } else {
        WebUpdateMark::TextUnavailable
    };
    assert!(
        has_web_update_mark(db, conversation, marker)
            .await
            .expect("choice marker")
    );
    assert_eq!(
        update_channel(db, her).await.expect("durable channel"),
        channel
    );
    assert_eq!(update_status(db, her).await.expect("status"), Some(before));
    assert_eq!(homeowner_sms(db, her).await, sms_before);
    (r, sms_before)
}

/// N01: store her earlier durable choice, close the earlier request and open her later web request through the real page path.
async fn later_request(
    db: &mut PgConnection,
    earlier: Request,
    channel: UpdateChannel,
) -> (Request, Uuid) {
    let mut tx = db.begin().await.expect("choice transaction");
    assert!(
        store_web_update_address(
            &mut tx,
            &vault(),
            earlier.her,
            "zelda@example.invalid",
            channel,
            ts(DAY)
        )
        .await
        .expect("store earlier choice")
    );
    tx.commit().await.expect("earlier commit");
    assert!(
        close_from_page(db, earlier.job, later(DAY, 1))
            .await
            .expect("close earlier request")
    );
    let (conversation, session, her) =
        verify_web(db, "fake-t876-later-session", later(DAY, 2)).await;
    assert_eq!(her, earlier.her);
    assert_ne!(conversation, earlier.conversation);
    let job = job(db, conversation, CLEANING, later(DAY, 2)).await;
    page_zip(db, session, her, conversation, later(DAY, 2)).await;
    let r = Request {
        her,
        conversation,
        job,
    };
    (r, session)
}

async fn homeowner_sms(db: &mut PgConnection, contact: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1")
        .bind(contact)
        .fetch_one(db)
        .await
        .expect("homeowner SMS count")
}

/// Send through the real update-prefix resolver with a distinct pick-shared address.
#[derive(Default)]
struct Capture(Mutex<Vec<String>>);
impl EmailAdapter for Capture {
    async fn send_email(
        &self,
        _: &IdempotencyKey,
        email: &Email<'_>,
    ) -> Result<String, AdapterError> {
        self.0.lock().expect("capture").push(email.to.to_owned());
        Ok("re_fake_t876".to_owned())
    }
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}
async fn drain_update(db: &mut PgConnection, r: Request) {
    store_shared_email(
        db,
        &vault(),
        r.her,
        &SecretString::from("pick-only@example.com".to_owned()),
    )
    .await
    .expect("distinct pick email");
    let id: Uuid = sqlx::query_scalar("SELECT id FROM messaging.email_outbox WHERE recipient_id = $1 AND template_id = 'update.cards_out_web_email'").bind(r.her).fetch_one(&mut *db).await.expect("email ID");
    let now = later(DAY, 41);
    let queued = later(DAY, 40);
    sqlx::query("UPDATE messaging.email_outbox SET queued_at = $1, not_before = $1 WHERE id = $2")
        .bind(queued.to_sqlx())
        .bind(id)
        .execute(&mut *db)
        .await
        .expect("fixture clock");
    let capture = Capture::default();
    let limit = DailyLimit::new(100, 90).expect("limit");
    let sent = send_email(
        db,
        (&secret(), &capture, limit),
        id,
        EmailTo::Homeowner(&vault()),
        now,
    )
    .await
    .expect("real drain");
    assert!(matches!(sent, EmailSent::Sent(_)));
    assert_eq!(
        *capture.0.lock().expect("capture"),
        vec!["zelda@example.invalid".to_owned()]
    );
}

/// Each choice starts in an independent migrated database and uses a later real request.
async fn choice_vector(pool: PgPool, channel: UpdateChannel, choice: &str) {
    let (mut db, earlier, _) = fixture(&pool, true).await;
    let (r, sms_before) = later_choice(&mut db, earlier, channel, choice).await;
    let row = update_status(&mut db, r.her)
        .await
        .expect("status")
        .expect("address")
        .row;
    let digest = approved(&mut db, r).await;
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert_email(&mut db, r, row, true).await;
    assert_eq!(run(&mut db, r, &digest).await, 0);
    assert_email(&mut db, r, row, true).await;
    drain_update(&mut db, r).await;
    assert_eq!(homeowner_sms(&mut db, r.her).await, sms_before);
}
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_earlier_email_then_skip(pool: PgPool) {
    choice_vector(pool, UpdateChannel::Email, "SKIP").await;
}
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_earlier_both_then_text(pool: PgPool) {
    choice_vector(pool, UpdateChannel::Both, "2").await;
}
/// Independent of T878: the queued prefix resolves the update address, never the pick address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_40_real_drain_uses_update_address(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    let row = address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Email, ts(DAY))
        .await
        .expect("channel");
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert_email(&mut db, r, row, true).await;
    drain_update(&mut db, r).await;
}

/// A request opened in Spanish gets the English business count when Spanish is off.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_out_email_respects_the_spanish_switch(pool: PgPool) {
    let (mut db, r, digest) = fixture(&pool, true).await;
    let row = address(&mut db, r).await;
    set_update_channel(&mut db, r.her, UpdateChannel::Email, ts(DAY))
        .await
        .expect("channel");
    sqlx::query("UPDATE intake.conversation SET language = 'es' WHERE id = $1")
        .bind(r.conversation)
        .execute(&mut db)
        .await
        .expect("Spanish request");
    assert_eq!(run(&mut db, r, &digest).await, 1);
    assert_email(&mut db, r, row, true).await;
}
