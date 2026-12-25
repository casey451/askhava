//! Notice-address and channel changes: owner only, a fresh Verify code, verify-before-use, the old
//! address told, every change audit-logged, and the one laftly.com sender (TD-SEC-07, TD-SEC-17,
//! TD-BIZ-13: SEC-024, SEC-025, SEC-038, BIZ-036, BIZ-040). All IDs are fake.

use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{
    ACTED_BY_ACTION, Acting, CHANGED_KIND, EmailCheckError, NoticeChannel, Returned, Roles,
    add_member, add_owner, confirm_mailbox, create, mark_returned, may_get_notices, record_step_up,
    remove_member, request_notice_change, verified_by_link,
};
use laftly_core::api::{Brand, brand};
use laftly_messaging::api::{
    Audience, FROM, Language, MailboxKind, Notice, PostalAddress, Recipient, Registry, SIGN_IN_URL,
    WHY_CHARGED_PREFIX, render_email, reply_to,
};
use laftly_portals::api::{
    BUSINESS_SESSION_LIFE, BusinessPrincipal, ChannelChangeError, ChannelFacts, CookieJar,
    NoticeAddress, Realm, business_principal, change_channel, notice_settings_page, start_session,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const OWNER_BOX: Uuid = Uuid::from_u128(0xb1);
const MEMBER_BOX: Uuid = Uuid::from_u128(0xb2);
const NEW_BOX: Uuid = Uuid::from_u128(0xb3);

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-for-tests-only-0123456789".to_owned())
}

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("time") + SignedDuration::from_secs(secs)
}

/// A business with its owner and one "Cards and quotes" member: (owner, member) as `Acting`.
async fn team(db: &mut PgConnection) -> (Acting, Acting) {
    let business = create(db, false, at(0)).await.expect("business");
    let owner = add_owner(db, business, OWNER_BOX, at(0))
        .await
        .expect("owner");
    let owner = Acting {
        business,
        member: owner,
    };
    let roles = Roles::new(true, false).expect("roles");
    let member = add_member(db, owner, MEMBER_BOX, roles, at(0))
        .await
        .expect("member");
    (owner, Acting { business, member })
}

async fn audits(db: &mut PgConnection, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE action = $1")
        .bind(action)
        .fetch_one(db)
        .await
        .expect("audit rows")
}

/// TD-SEC-17 (SEC-038, D-492): with a live session but no Verify code in the last 5 minutes the
/// change is refused and logged; a 4-minute-old code works; at 5:01 it is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_17_a_change_needs_a_code_from_the_last_five_minutes(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let (owner, _) = team(&mut db).await;
    let change = (owner.member, NEW_BOX);
    let none = request_notice_change(&mut db, &s, owner, change, at(0)).await;
    assert_eq!(none.err(), Some(EmailCheckError::NoFreshCode));
    assert_eq!(audits(&mut db, "businesses.notice_change_refused").await, 1);
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let late = request_notice_change(&mut db, &s, owner, change, at(301)).await;
    assert_eq!(
        late.err(),
        Some(EmailCheckError::NoFreshCode),
        "5:01 is refused"
    );
    let ok = request_notice_change(&mut db, &s, owner, change, at(240)).await;
    assert!(ok.expect("4 minutes is fresh").is_some());
}

/// TD-SEC-07 (SEC-024, BIZ-040): a member cannot change the owner's address; a changed address
/// gets nothing until verified, then the old one is told and the change is audit-logged.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_07_only_the_owner_changes_and_the_new_address_is_verified_first(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let (owner, member) = team(&mut db).await;
    verified_by_link(&mut db, owner, OWNER_BOX, at(0))
        .await
        .expect("link");
    record_step_up(&mut db, member, at(0)).await.expect("code");
    let theirs = request_notice_change(&mut db, &s, member, (owner.member, NEW_BOX), at(1)).await;
    assert_eq!(theirs.err(), Some(EmailCheckError::NotAllowed));
    let own = request_notice_change(
        &mut db,
        &s,
        member,
        (member.member, Uuid::from_u128(0xb4)),
        at(1),
    )
    .await;
    assert!(
        own.expect("own address").is_some(),
        "a member changes their own address"
    );
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let change = (owner.member, NEW_BOX);
    let code = request_notice_change(&mut db, &s, owner, change, at(2)).await;
    let code = code.expect("owner").expect("code");
    assert!(
        !may_get_notices(&mut db, owner.business, NEW_BOX)
            .await
            .expect("read")
    );
    assert!(
        may_get_notices(&mut db, owner.business, OWNER_BOX)
            .await
            .expect("read")
    );
    let ok = confirm_mailbox(&mut db, &s, (owner.business, NEW_BOX), &code, at(3)).await;
    assert!(ok.expect("confirmed"));
    assert!(
        may_get_notices(&mut db, owner.business, NEW_BOX)
            .await
            .expect("read")
    );
    let told: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = $1 AND payload->>'old' = $2",
    )
    .bind(CHANGED_KIND)
    .bind(OWNER_BOX.to_string())
    .fetch_one(&mut *db)
    .await
    .expect("tasks");
    assert_eq!(told, 1, "the old address is told");
    assert_eq!(
        audits(&mut db, "businesses.notice_address_changed").await,
        1
    );
    assert_eq!(
        audits(&mut db, "businesses.notice_change_requested").await,
        2
    );
    assert_eq!(audits(&mut db, "businesses.notice_change_refused").await, 1);
}

/// TD-SEC-07 (SEC-025): every business email comes from the one laftly.com sending subdomain.
#[test]
fn td_sec_07_business_email_comes_from_the_sending_subdomain() {
    let b = brand();
    assert_eq!(
        FROM.to_string(),
        format!("\"{}\" <jobs@notify.{}>", b.email_from_name(), b.domain())
    );
}

/// A brand file like the embedded one with `short` as both short names (fake, D-1932).
fn fake_brand(short: &str) -> Brand {
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("../../../app/core/data/brand.json")).expect("brand");
    data["short_name"] = short.into();
    data["es"]["short_name"] = short.into();
    Brand::parse(&data.to_string()).expect("fake brand")
}

/// `text` with its brand tokens filled from the brand file (D-1932, D-3347).
fn branded(text: &str, spanish: bool) -> String {
    brand().fill(text, spanish).expect("fill")
}

/// One template in each language, `segments` 1, with the English and Spanish text given.
fn one_template(en: &str, es: &str) -> (String, String) {
    let entry = |text: &str, draft: bool| {
        serde_json::json!({"t": {"audience": "homeowner", "segments": 1, "draft": draft, "text": text}})
            .to_string()
    };
    (entry(en, false), entry(es, true))
}

/// TD-WORD-35 (WORD-001, WORD-008, TXT-001, TXT-044, D-1932): every registry text is today's under
/// the embedded brand and opens `<short_name>:`; a registry filled under a brand whose text then
/// lacks `<short_name>:` or needs more segments than recorded is refused.
#[test]
fn td_word_35_the_registry_fills_the_brand_and_refuses_a_lacking_or_longer_text() {
    let registry = Registry::embedded().expect("registry");
    let raw: [serde_json::Value; 2] = [
        serde_json::from_str(include_str!("../../../app/messaging/templates/en.json")).expect("en"),
        serde_json::from_str(include_str!("../../../app/messaging/templates/es.json")).expect("es"),
    ];
    for (language, file, spanish) in [
        (Language::En, &raw[0], false),
        (Language::Es, &raw[1], true),
    ] {
        for id in registry.ids() {
            let before = brand()
                .fill(file[&id]["text"].as_str().expect("text"), spanish)
                .expect("fill");
            let (text, _) = registry.template(&id, language).expect("template");
            assert_eq!(text, before, "{id}");
            assert!(
                text.starts_with(&branded("{brand_short}:", spanish)),
                "{id}"
            );
        }
    }
    let tail = "a".repeat(140);
    let (en, es) = one_template(
        &format!("{{brand_short}}: {tail}"),
        &format!("{{brand_short}}: {tail}"),
    );
    let filled = Registry::parse_with(&en, &es, brand()).expect("fits one segment");
    assert_eq!(
        filled.template("t", Language::En).expect("t").0,
        branded(&format!("{{brand_short}}: {tail}"), false)
    );
    let longer = fake_brand("Fakeco Home Services");
    assert!(
        Registry::parse_with(&en, &es, &longer).is_err(),
        "a longer brand adds a segment"
    );
    let (en, es) = one_template("{brand_short}: Hi.", "{brand_short}: Hola.");
    assert!(Registry::parse_with(&en, &es, &longer).is_ok());
    let (en, es) = one_template("Laftly: Hi.", "Laftly: Hola.");
    assert!(
        Registry::parse_with(&en, &es, &longer).is_err(),
        "lacks <short_name>:"
    );
    let (en, es) = one_template("{brand_short}: Hi.", "{brand_nope}: Hola.");
    assert!(
        Registry::parse_with(&en, &es, brand()).is_err(),
        "an unknown brand token"
    );
}

/// Each audience and language: the still-open email's subject and why-line in today's words, with
/// the brand tokens filled in that language.
const EMAIL_CASES: [(Audience, Language, &str, &str); 4] = [
    (
        Audience::Business,
        Language::En,
        "{brand_short}: Request 1042 is still open",
        "You get these emails because your business signed up for job requests from {brand}.",
    ),
    (
        Audience::Homeowner,
        Language::En,
        "{brand_short}: Request 1042 is still open",
        "You get these emails because you asked {brand} for quotes.",
    ),
    (
        Audience::Business,
        Language::Es,
        "{brand_short}: La solicitud 1042 sigue abierta",
        "Recibe estos correos porque su negocio se inscribió para recibir solicitudes de trabajo de {brand}.",
    ),
    (
        Audience::Homeowner,
        Language::Es,
        "{brand_short}: La solicitud 1042 sigue abierta",
        "Recibe estos correos porque pidió cotizaciones a {brand}.",
    ),
];

/// TD-WORD-35 (SEC-025, WORD-001, WORD-008, D-1932): the sender, Reply-To, subjects, why-lines and
/// footer entity come from the brand file, in today's words.
#[test]
fn td_word_35_the_email_sender_subjects_and_footers_come_from_the_brand() {
    let b = brand();
    assert_eq!(
        FROM.to_string(),
        format!("\"{}\" <{}>", b.email_from_name(), b.email_from_address())
    );
    assert_eq!(reply_to(), branded("help@{domain}", false));
    assert_eq!(
        WHY_CHARGED_PREFIX.to_string(),
        branded("https://{domain}/b/charges/", false)
    );
    assert_eq!(
        SIGN_IN_URL.to_string(),
        branded("https://{domain}/b/sign-in", false)
    );
    let postal = PostalAddress::new(
        "PO Box 1234, Lake Havasu City, AZ 86405",
        MailboxKind::PoBox,
    )
    .expect("postal");
    for (audience, language, subject, why) in EMAIL_CASES {
        let to = Recipient {
            id: Uuid::from_u128(1),
            audience,
            language,
            manage_url: "https://laftly.com/b",
        };
        let spanish = language == Language::Es;
        let (subject, why) = (branded(subject, spanish), branded(why, spanish));
        let email = render_email(&postal, &to, Notice::StillOpen(1042)).expect("email");
        assert_eq!(email.subject, subject);
        assert!(email.subject.starts_with(&format!("{}:", b.short_name())));
        assert!(email.plain.contains(&format!("\n{why}\n")), "{why}");
        assert!(email.plain.ends_with(&branded(
            "\n{brand_legal}, PO Box 1234, Lake Havasu City, AZ 86405\n",
            false
        )));
        assert!(email.html.contains(&branded(
            "<p>{brand_legal}, PO Box 1234, Lake Havasu City, AZ 86405</p>",
            false
        )));
        assert!(email.html.contains(&format!("<p>{}, ", b.legal_name())));
    }
}

async fn principal(db: &mut PgConnection, who: Acting) -> BusinessPrincipal {
    let login = (Realm::Business, who.member);
    let jar = start_session(db, CookieJar::new(), login, BUSINESS_SESSION_LIFE, at(0)).await;
    let jar = jar.expect("session");
    sqlx::query(
        "INSERT INTO portals.business_session (session_id, business_id) \
         SELECT id, $2 FROM portals.session WHERE actor_id = $1",
    )
    .bind(who.member)
    .bind(who.business)
    .execute(&mut *db)
    .await
    .expect("business session");
    business_principal(db, &jar, at(1))
        .await
        .expect("read")
        .expect("signed in")
}

/// TD-BIZ-13 (BIZ-036, BIZ-040, SEC-024): the page lists verified and waiting addresses, shows the
/// returned banner, offers only email while texting is off, and only the owner changes it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_13_the_notice_page_and_owner_only_channel(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (owner, member) = team(&mut db).await;
    let (boss, staff) = (
        principal(&mut db, owner).await,
        principal(&mut db, member).await,
    );
    let shown = |a: &str, verified, returned| NoticeAddress {
        shown: a.to_owned(),
        verified,
        returned,
    };
    let list = [
        shown("owner@example.test", true, false),
        shown("new@example.test", false, false),
        shown("old@example.test", false, true),
    ];
    let off = ChannelFacts {
        channel: NoticeChannel::Text,
        texting_on: false,
    };
    let html = notice_settings_page(&boss, &list, off, "tok").expect("page");
    assert!(html.contains("owner@example.test") && html.contains("Not confirmed yet"));
    assert!(html.contains(&branded(
        "{brand} emails to old@example.test are being returned or marked as spam",
        false
    )));
    assert!(html.contains("value=\"email\" checked") && !html.contains("value=\"text\""));
    let on = ChannelFacts {
        texting_on: true,
        ..off
    };
    let html = notice_settings_page(&boss, &list, on, "tok").expect("page");
    assert!(html.contains("value=\"both\"") && html.contains("value=\"text\" checked"));
    let html = notice_settings_page(&staff, &list, on, "tok").expect("page");
    assert!(
        !html.contains("<form")
            && html.contains("Only the account owner")
            && html.contains("Now: Text")
    );
    assert!(
        !html.contains("serviceWorker") && !html.contains("Notification"),
        "no push"
    );
    let r = change_channel(&mut db, &staff, on, at(2)).await;
    assert_eq!(r, Err(ChannelChangeError::NotOwner));
    assert_eq!(
        change_channel(&mut db, &boss, off, at(2)).await,
        Err(ChannelChangeError::TextingOff)
    );
    let email = ChannelFacts {
        channel: NoticeChannel::Email,
        ..off
    };
    assert_eq!(change_channel(&mut db, &boss, email, at(2)).await, Ok(()));
    assert_eq!(
        audits(&mut db, "businesses.notice_channel_changed").await,
        1
    );
    assert_eq!(
        audits(&mut db, "businesses.notice_channel_refused").await,
        1
    );
    assert_eq!(
        by_rows(&mut db, member.member).await,
        1,
        "the refused member"
    );
    assert_eq!(
        by_rows(&mut db, owner.member).await,
        1,
        "the owner who changed it"
    );
}

/// The [`ACTED_BY_ACTION`] rows naming `member` as the one who acted (SEC-024, D-1850).
async fn by_rows(db: &mut PgConnection, member: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE action = $1 AND subject_id = $2")
        .bind(ACTED_BY_ACTION)
        .bind(member)
        .fetch_one(db)
        .await
        .expect("audit rows")
}

async fn changed_tasks(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(CHANGED_KIND)
        .fetch_one(db)
        .await
        .expect("tasks")
}

/// SEC-038, D-1850: a step-up time in the future is no fresh code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_17_a_step_up_from_the_future_is_refused(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let (owner, _) = team(&mut db).await;
    record_step_up(&mut db, owner, at(60)).await.expect("code");
    let r = request_notice_change(&mut db, &s, owner, (owner.member, NEW_BOX), at(0)).await;
    assert_eq!(r.err(), Some(EmailCheckError::NoFreshCode));
}

/// SEC-024, D-1850: a newer change cancels the older one's code; a change back to an address
/// verified before (A to B to A) asks for a code again and moves, naming the acting member.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_07_a_newer_change_cancels_the_older_and_back_again_works(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let (owner, member) = team(&mut db).await;
    verified_by_link(&mut db, member, MEMBER_BOX, at(0))
        .await
        .expect("link");
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let to = |b| (member.member, b);
    let first = request_notice_change(&mut db, &s, owner, to(NEW_BOX), at(1)).await;
    let first = first.expect("asked").expect("code");
    let other = Uuid::from_u128(0xb5);
    let second = request_notice_change(&mut db, &s, owner, to(other), at(2)).await;
    let second = second.expect("asked").expect("code");
    let late = confirm_mailbox(&mut db, &s, (owner.business, NEW_BOX), &first, at(3)).await;
    assert!(!late.expect("read"), "the older code stopped working");
    let ok = confirm_mailbox(&mut db, &s, (owner.business, other), &second, at(3)).await;
    assert!(ok.expect("read"));
    let back = request_notice_change(&mut db, &s, owner, to(MEMBER_BOX), at(4)).await;
    let back = back
        .expect("asked")
        .expect("a code for the earlier address");
    let ok = confirm_mailbox(&mut db, &s, (owner.business, MEMBER_BOX), &back, at(5)).await;
    assert!(ok.expect("read"), "the address moved back");
    assert_eq!(changed_tasks(&mut db).await, 2);
    assert_eq!(
        by_rows(&mut db, owner.member).await,
        5,
        "3 requests and 2 changes"
    );
    let same = request_notice_change(&mut db, &s, owner, to(MEMBER_BOX), at(6)).await;
    assert_eq!(
        same.expect("asked"),
        None,
        "already verified: nothing to do"
    );
}

/// SEC-024, D-1850: a code taken after the member was removed moves nothing and tells no one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_07_a_removed_members_change_never_lands(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let (owner, member) = team(&mut db).await;
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let asked = request_notice_change(&mut db, &s, owner, (member.member, NEW_BOX), at(1)).await;
    let code = asked.expect("asked").expect("code");
    remove_member(&mut db, owner, member.member, at(2))
        .await
        .expect("removed");
    let r = confirm_mailbox(&mut db, &s, (owner.business, NEW_BOX), &code, at(3)).await;
    assert!(!r.expect("read"));
    assert!(
        !may_get_notices(&mut db, owner.business, NEW_BOX)
            .await
            .expect("read")
    );
    assert_eq!(changed_tasks(&mut db).await, 0);
    assert_eq!(
        audits(&mut db, "businesses.notice_address_changed").await,
        0
    );
}

/// TD-SEC-07, TD-BIZ-13 (BIZ-040): a spam complaint stops every notice to the address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_07_a_complaint_stops_notices(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (owner, _) = team(&mut db).await;
    verified_by_link(&mut db, owner, OWNER_BOX, at(0))
        .await
        .expect("link");
    let to = (owner.business, OWNER_BOX);
    assert!(
        mark_returned(&mut db, to, Returned::Complaint, at(3))
            .await
            .expect("marked")
    );
    assert!(
        !may_get_notices(&mut db, owner.business, OWNER_BOX)
            .await
            .expect("read")
    );
}

/// A code that is not `right`.
fn wrong(right: &str) -> &'static str {
    if right == "000000" {
        "111111"
    } else {
        "000000"
    }
}

/// SEC-048, BIZ-040, D-1850 (9), D-7645 (Hermes L-1384): asking for another address in between
/// does not give the first one's code five new tries; 30 minutes after its first send it does. A
/// right code ends the count, so an address verified and asked for again starts at none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_07_wrong_codes_still_count_after_another_address_was_asked(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let (owner, _) = team(&mut db).await;
    let business = owner.business;
    let other = Uuid::from_u128(0xb5);
    let to = |b| (owner.member, b);
    let first = request_notice_change(&mut db, &s, owner, to(NEW_BOX), at(0)).await;
    assert_eq!(first.err(), Some(EmailCheckError::NoFreshCode));
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let first = request_notice_change(&mut db, &s, owner, to(NEW_BOX), at(1)).await;
    let first = first.expect("asked").expect("code");
    for _ in 0..5 {
        let r = confirm_mailbox(&mut db, &s, (business, NEW_BOX), wrong(&first), at(2)).await;
        assert!(!r.expect("wrong code"));
    }
    let between = request_notice_change(&mut db, &s, owner, to(other), at(3)).await;
    assert!(between.expect("asked").is_some());
    let again = request_notice_change(&mut db, &s, owner, to(NEW_BOX), at(4)).await;
    let again = again.expect("asked").expect("code");
    let r = confirm_mailbox(&mut db, &s, (business, NEW_BOX), &again, at(5)).await;
    assert!(!r.expect("read"), "the five wrong tries still count");

    record_step_up(&mut db, owner, at(1801))
        .await
        .expect("code");
    let later = request_notice_change(&mut db, &s, owner, to(NEW_BOX), at(1802)).await;
    let later = later.expect("asked").expect("code");
    for _ in 0..4 {
        let r = confirm_mailbox(&mut db, &s, (business, NEW_BOX), wrong(&later), at(1803)).await;
        assert!(!r.expect("wrong code"));
    }
    let r = confirm_mailbox(&mut db, &s, (business, NEW_BOX), &later, at(1804)).await;
    assert!(r.expect("read"), "30 minutes after the first send");

    let away = request_notice_change(&mut db, &s, owner, to(other), at(1805)).await;
    let away = away.expect("asked").expect("code");
    let r = confirm_mailbox(&mut db, &s, (business, other), &away, at(1806)).await;
    assert!(r.expect("moved away"));
    let back = request_notice_change(&mut db, &s, owner, to(NEW_BOX), at(1807)).await;
    let back = back.expect("asked").expect("code");
    let r = confirm_mailbox(&mut db, &s, (business, NEW_BOX), wrong(&back), at(1808)).await;
    assert!(!r.expect("wrong code"));
    let r = confirm_mailbox(&mut db, &s, (business, NEW_BOX), &back, at(1809)).await;
    assert!(r.expect("read"), "a right code ended the earlier count");
}

/// Whether at least `n` connections to this test's database come to wait on a lock within five
/// seconds.
async fn lock_waiters(pool: &PgPool, n: i64) -> bool {
    for _ in 0..100 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity \
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .expect("lock waiters");
        if waiting >= n {
            return true;
        }
        let nap = sqlx::query("SELECT pg_sleep(0.05)").execute(pool).await;
        nap.expect("pause");
    }
    false
}

/// SEC-024, SEC-038 (Hermes L-3315): two requests at once from one person for their own address
/// wait for each other; neither fails on a deadlock. A holder of the member row lets both reach
/// their first lock before either goes on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_07_two_own_changes_at_once_both_answer(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (owner, _) = team(&mut db).await;
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let mut hold = pool.begin().await.expect("holder");
    sqlx::query("SELECT id FROM businesses.team_member WHERE id = $1 FOR SHARE")
        .bind(owner.member)
        .execute(&mut *hold)
        .await
        .expect("hold the member row");
    let asks = [NEW_BOX, Uuid::from_u128(0xb5)].map(|mailbox| {
        let p = pool.clone();
        tokio::spawn(async move {
            let mut c = p.acquire().await.expect("conn");
            let change = (owner.member, mailbox);
            request_notice_change(&mut c, &secret(), owner, change, at(1)).await
        })
    });
    assert!(lock_waiters(&pool, 2).await, "both requests are under way");
    hold.commit().await.expect("release");
    for ask in asks {
        let code = ask.await.expect("task").expect("no deadlock");
        assert!(code.is_some());
    }
    assert_eq!(
        audits(&mut db, "businesses.notice_change_requested").await,
        2
    );
}

/// SEC-024, BIZ-042 (Hermes L-3315, review): a change request takes the business row before the
/// member row, the order `record_alert_answer` takes them, so the two never deadlock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_07_a_change_and_an_alert_answer_never_deadlock(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let owner = team(&mut db).await.0;
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let mut answer = pool.begin().await.expect("the answer");
    sqlx::query("SELECT id FROM businesses.business WHERE id = $1 FOR UPDATE")
        .bind(owner.business)
        .execute(&mut *answer)
        .await
        .expect("the business row");
    let p = pool.clone();
    let asked = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("conn");
        request_notice_change(&mut c, &secret(), owner, (owner.member, NEW_BOX), at(1)).await
    });
    assert!(lock_waiters(&pool, 1).await, "the request is under way");
    sqlx::query("SELECT id FROM businesses.team_member WHERE id = $1 FOR SHARE")
        .bind(owner.member)
        .execute(&mut *answer)
        .await
        .expect("the answer goes on");
    answer.commit().await.expect("answered");
    let code = asked.await.expect("task");
    assert!(code.is_ok(), "the request goes on: {:?}", code.err());
}
