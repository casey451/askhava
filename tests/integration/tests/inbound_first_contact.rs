//! Two first texts from one new phone, and a business phone's STOP and stray texts, through
//! Twilio's inbound route on a real database (TD-TXT-32, TD-BIZ-39; TXT-012, PRIV-001, CON-008,
//! CON-019, CON-020, BIZ-017, BIZ-032; D-1715, D-1751, T256).
//!
//! The route is `app/server/src/inbound_text.rs`, compiled in with `#[path]` as in
//! `inbound_text_route.rs`. The race is forced, not slept on: a third connection holds
//! `privacy.contact_index` in SHARE mode, which lets both deliveries record their inbox row and
//! find no contact but holds each at its blind-index insert; once `pg_locks` shows both waiting
//! (the barrier) the lock is released and one contact wins the unique index while the other
//! delivery gets `PhoneTaken`. A test-only trigger that raises `unique_violation` stands in for a
//! winner that cannot be found again. All data is fake.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use jiff::Timestamp;
use laftly_businesses::api::PHONE_STOPPED_KIND;
use laftly_core::api::{Environment, ManualClock};
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_messaging::api::sender_add;
use laftly_privacy::api::{IndexPurpose, Vault, normalize_phone};
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{AssertSqlSafe, PgPool};
use tower::ServiceExt;

/// The route under test, compiled into this test crate.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HOME: &str = "+19285550143";
const SHOP: &str = "+19285550151";
const SHOP_STAFF: &str = "+19285550152";
const LAFTLY: &str = "+19285550100";

fn hooks(pool: &PgPool) -> Arc<Webhooks> {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    let at: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(at)),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from("test-only-id-secret-not-a-real-key".to_owned()),
        vault: Vault::new(&key(0x53), &key(0x63), &url).expect("vault"),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    })
}

fn sid(n: u32) -> String {
    format!("SM{n:032}")
}

/// POSTs one inbound text signed by the fake token over `BASE` + the path; the status.
async fn text(h: Arc<Webhooks>, n: u32, from: &str, words: &str) -> StatusCode {
    let sid = sid(n);
    let mut fields = [
        ("MessageSid", sid.as_str()),
        ("From", from),
        ("To", LAFTLY),
        ("Body", words),
    ];
    let encode = |v: &str| -> String {
        v.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    let body: Vec<String> = fields
        .iter()
        .map(|(n, v)| format!("{n}={}", encode(v)))
        .collect();
    fields.sort_unstable();
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(TOKEN.as_bytes()).expect("key");
    mac.update(format!("{BASE}{INBOUND_PATH}").as_bytes());
    for (name, value) in fields {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let signature = STANDARD.encode(mac.finalize().into_bytes());
    let request = Request::post(INBOUND_PATH)
        .header("X-Twilio-Signature", signature)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    routes(h).oneshot(request).await.expect("answer").status()
}

async fn count(pool: &PgPool, sql: &'static str, bind: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(bind)
        .fetch_one(pool)
        .await
        .expect("count")
}

async fn total(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .expect("total")
}

/// Sends texts `1` and `2` from [`HOME`] at once, both held at the blind-index insert after
/// their absent-contact lookups until both wait (the barrier, failing after 30 seconds rather
/// than hanging), then released together.
async fn race(pool: &PgPool, h: &Arc<Webhooks>, first: &'static str, second: &'static str) {
    let mut lock = pool.begin().await.expect("lock connection");
    sqlx::query("LOCK TABLE privacy.contact_index IN SHARE MODE")
        .execute(&mut *lock)
        .await
        .expect("lock");
    let a = tokio::spawn(text(Arc::clone(h), 1, HOME, first));
    let b = tokio::spawn(text(Arc::clone(h), 2, HOME, second));
    let waiting = "SELECT count(*) FROM pg_locks \
                   WHERE relation = $1::regclass AND NOT granted";
    let barrier = async {
        while count(pool, waiting, "privacy.contact_index").await < 2 {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), barrier)
        .await
        .expect("both deliveries wait at the blind-index write");
    lock.commit().await.expect("release");
    assert_eq!(a.await.expect("first"), StatusCode::OK);
    assert_eq!(b.await.expect("second"), StatusCode::OK);
}

/// How often the text with MessageSid `n` reached intake: it opened the request or was heard in it.
async fn reached_intake(pool: &PgPool, n: u32) -> i64 {
    let sql = "SELECT (SELECT count(*) FROM intake.conversation WHERE first_inbox_id = i.id) \
               + (SELECT count(*) FROM intake.intake_answer WHERE inbox_id = i.id) \
               FROM messaging.inbox i WHERE i.message_sid = $1";
    count(pool, sql, &sid(n)).await
}

/// TD-TXT-32 (TXT-012, PRIV-001): two first texts racing for one new phone make one vault
/// contact, no orphan, and both reach intake once; each MessageSid again changes nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_32_two_first_texts_both_reach_intake(pool: PgPool) {
    let h = hooks(&pool);
    race(
        &pool,
        &h,
        "my kitchen sink is leaking",
        "it drips under the cabinet",
    )
    .await;
    assert_eq!(total(&pool, "privacy.contact").await, 1, "one contact");
    assert_eq!(total(&pool, "privacy.contact_index").await, 1);
    assert_eq!(total(&pool, "messaging.inbox").await, 2);
    assert_eq!(total(&pool, "intake.conversation").await, 1);
    assert_eq!(reached_intake(&pool, 1).await, 1, "first text once");
    assert_eq!(reached_intake(&pool, 2).await, 1, "second text once");
    let tables = [
        "privacy.contact",
        "privacy.contact_index",
        "intake.conversation",
        "messaging.inbox",
        "intake.intake_answer",
        "messaging.outbox",
    ];
    let mut before = Vec::new();
    for table in tables {
        before.push(total(&pool, table).await);
    }
    for n in [1, 2] {
        assert_eq!(text(Arc::clone(&h), n, HOME, "again").await, StatusCode::OK);
    }
    for (table, was) in tables.into_iter().zip(before) {
        assert_eq!(total(&pool, table).await, was, "{table} after the resends");
    }
}

/// TD-TXT-32 (CON-008): the second of a racing pair being a sole-word STOP still opts the
/// number out, with one contact and both inbox rows.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_32_a_racing_stop_still_opts_out(pool: PgPool) {
    let h = hooks(&pool);
    race(&pool, &h, "my kitchen sink is leaking", "STOP").await;
    assert_eq!(total(&pool, "privacy.contact").await, 1);
    assert_eq!(total(&pool, "messaging.inbox").await, 2);
    let stops = "SELECT count(*) FROM messaging.optout_event WHERE action = $1";
    assert_eq!(count(&pool, stops, "opt_out").await, 1);
    assert!(total(&pool, "messaging.suppression").await > 0);
}

/// TD-TXT-32 (TXT-012, D-1751): `PhoneTaken` with no contact found again answers 500 and keeps
/// no inbox row or contact, so the resend of that MessageSid is handled.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_32_a_lost_winner_rolls_back_and_the_resend_is_handled(pool: PgPool) {
    let h = hooks(&pool);
    let taken = "CREATE FUNCTION public.t256_taken() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN RAISE EXCEPTION 'taken' USING ERRCODE = 'unique_violation'; END $$";
    let trigger = "CREATE TRIGGER t256_taken BEFORE INSERT ON privacy.contact_index \
                   FOR EACH ROW EXECUTE FUNCTION public.t256_taken()";
    for sql in [taken, trigger] {
        sqlx::query(sql).execute(&pool).await.expect("trigger");
    }
    let words = "my kitchen sink is leaking";
    assert_eq!(
        text(Arc::clone(&h), 5, HOME, words).await,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(total(&pool, "messaging.inbox").await, 0);
    assert_eq!(total(&pool, "privacy.contact").await, 0);
    sqlx::query("DROP TRIGGER t256_taken ON privacy.contact_index")
        .execute(&pool)
        .await
        .expect("drop");
    assert_eq!(text(Arc::clone(&h), 5, HOME, words).await, StatusCode::OK);
    assert_eq!(total(&pool, "privacy.contact").await, 1);
    assert_eq!(reached_intake(&pool, 5).await, 1);
}

async fn link(pool: &PgPool, h: &Webhooks, business: Uuid, phone: &str) {
    let mut db = pool.acquire().await.expect("connection");
    sender_add(&mut db, &h.vault, (business, Uuid::new_v4()), phone)
        .await
        .expect("linked phone");
}

/// TD-BIZ-39 (BIZ-017, CON-008, D-1715): STOP from a linked business phone queues one
/// `phone_stopped` owner email (a resend changes nothing) and makes no homeowner contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_39_a_business_stop_reaches_businesses_once(pool: PgPool) {
    let h = hooks(&pool);
    let business = Uuid::from_u128(0x7256);
    link(&pool, &h, business, SHOP).await;
    for _ in 0..2 {
        assert_eq!(text(Arc::clone(&h), 1, SHOP, "STOP").await, StatusCode::OK);
    }
    let tasks = "SELECT count(*) FROM core.task WHERE kind = $1";
    assert_eq!(count(&pool, tasks, PHONE_STOPPED_KIND).await, 1);
    let theirs = "SELECT count(*) FROM core.task WHERE payload->>'business' = $1";
    assert_eq!(count(&pool, theirs, &business.to_string()).await, 1);
    assert_eq!(total(&pool, "privacy.contact").await, 0, "no homeowner");
    assert_eq!(total(&pool, "intake.homeowner_pause").await, 0);
    let phone = normalize_phone(SHOP).expect("fake phone");
    let listed = "SELECT count(*) FROM messaging.suppression WHERE digest = $1";
    for (_, digest) in h.vault.blind_index(IndexPurpose::HomeownerPhone, &phone) {
        let n: i64 = sqlx::query_scalar(listed)
            .bind(digest.as_slice())
            .fetch_one(&pool)
            .await
            .expect("listed");
        assert_eq!(n, 1, "the business phone is on the suppression list");
    }
}

/// TD-BIZ-39 (BIZ-032, D-1715): a business phone's text for which `auto_reply_due` holds queues
/// one `business_auto_reply`; a command word, HELP and a resend queue none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_39_auto_reply_only_when_due(pool: PgPool) {
    let h = hooks(&pool);
    let business = Uuid::from_u128(0x7257);
    link(&pool, &h, business, SHOP_STAFF).await;
    let replies = "SELECT count(*) FROM messaging.outbox WHERE template_id = $1";
    for (n, words) in [(1, "CONFIRM 1042"), (2, "HELP"), (3, "BUSY 5")] {
        assert_eq!(
            text(Arc::clone(&h), n, SHOP_STAFF, words).await,
            StatusCode::OK
        );
        assert_eq!(
            count(&pool, replies, "business_auto_reply").await,
            0,
            "{words}"
        );
    }
    for _ in 0..2 {
        let words = "Yes, why was I charged?";
        assert_eq!(
            text(Arc::clone(&h), 4, SHOP_STAFF, words).await,
            StatusCode::OK
        );
    }
    assert_eq!(count(&pool, replies, "business_auto_reply").await, 1);
    let row = "SELECT recipient_kind, recipient_id FROM messaging.outbox WHERE template_id = $1";
    let (kind, recipient): (String, Uuid) = sqlx::query_as(row)
        .bind("business_auto_reply")
        .fetch_one(&pool)
        .await
        .expect("reply row");
    assert_eq!(kind, "business");
    let line: Uuid =
        sqlx::query_scalar("SELECT line_id FROM messaging.sender_directory WHERE business_id = $1")
            .bind(business)
            .fetch_one(&pool)
            .await
            .expect("line");
    assert_eq!(
        recipient, line,
        "D-4051: the phone's line ID (D-2042 closed)"
    );
    assert_eq!(total(&pool, "privacy.contact").await, 0);
}

/// An approved phone and a money role. Start with no consent and the default email channel.
async fn billing_line(pool: &PgPool, h: &Webhooks) -> (Uuid, Uuid, Uuid) {
    use laftly_businesses::api::{Acting, Roles, add_member, add_owner, create};
    let mut db = pool.acquire().await.expect("connection");
    let now = Timestamp::now();
    let b = create(&mut db, false, now).await.expect("business");
    let owner = add_owner(&mut db, b, Uuid::new_v4(), now)
        .await
        .expect("owner");
    let member = add_member(
        &mut db,
        Acting {
            business: b,
            member: owner,
        },
        Uuid::new_v4(),
        Roles::new(true, true).expect("both"),
        now,
    )
    .await
    .expect("member");
    let line = sqlx::query_scalar(
        "INSERT INTO businesses.staff_phone (business_id, linked_by, linked_at, approved_at)
         VALUES ($1,$2,now(),now()) RETURNING id",
    )
    .bind(b)
    .bind(member)
    .fetch_one(&mut *db)
    .await
    .expect("line");
    sender_add(&mut db, &h.vault, (b, line), SHOP_STAFF)
        .await
        .expect("directory");
    sqlx::query("INSERT INTO messaging.mode_state (audience, texting_on, line_state,
               launch_channel, actor_id, changed_at) VALUES ('business', true, 'working', 'sms', $1, now())")
        .bind(Uuid::new_v4()).execute(&mut *db).await.expect("switch");
    (b, member, line)
}

async fn fee_paid(pool: &PgPool, business: Uuid) -> (Uuid, i64) {
    let mut db = pool.acquire().await.expect("connection");
    let job = laftly_jobs::api::create(
        &mut db,
        Timestamp::now(),
        false,
        laftly_ops::api::Actor::System,
    )
    .await
    .expect("job");
    let number = laftly_jobs::api::job_number(&mut db, job)
        .await
        .expect("number");
    let (pick, press) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query(
        "INSERT INTO payments.pick_intent VALUES ($1,$2,$3,2500,'pi_FakeBilling',false,now(),NULL)",
    )
    .bind(pick)
    .bind(business)
    .bind(job)
    .execute(&mut *db)
    .await
    .expect("intent");
    sqlx::query("INSERT INTO payments.charge_attempt VALUES ($1,1,$2,'succeeded',now(),now())")
        .bind(pick)
        .bind(press)
        .execute(&mut *db)
        .await
        .expect("attempt");
    sqlx::query(
        "INSERT INTO payments.charge_evidence VALUES ($1,$2,$3,$4,1,$5,'cus_FakeBilling',
         'pi_FakeBilling',NULL,2500,now(),now())",
    )
    .bind(pick)
    .bind(business)
    .bind(job)
    .bind(press)
    .bind(format!("pick-{pick}-try1"))
    .execute(&mut *db)
    .await
    .expect("evidence");
    (pick, number)
}

/// BIZ-032, BIZ-037: an unconsented phone, an email-only account and a member
/// who lost billing cannot get the receipt. Replay never queues a second copy.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_charge_reply_needs_consent_channel_and_billing(pool: PgPool) {
    use laftly_businesses::api::{
        ConsentChannel, NoticeChannel, billing_phone, record_consent, set_notice_channel,
    };
    use laftly_messaging::api::{CHARGE_REPLY_TEMPLATE, WHY_CHARGED_PREFIX};
    let h = hooks(&pool);
    let (b, member, line) = billing_line(&pool, &h).await;
    let (pick, number) = fee_paid(&pool, b).await;
    let mut db = pool.acquire().await.expect("connection");
    let ask = |n| text(Arc::clone(&h), n, SHOP_STAFF, "Why was I charged?");
    let bills = "SELECT count(*) FROM messaging.outbox WHERE template_id = $1";
    let t = Timestamp::now();
    assert_eq!(ask(1).await, StatusCode::OK);
    set_notice_channel(&mut db, b, (NoticeChannel::Text, true), t)
        .await
        .expect("texts");
    assert_eq!(ask(2).await, StatusCode::OK);
    assert_eq!(count(&pool, bills, CHARGE_REPLY_TEMPLATE).await, 0);
    record_consent(
        &mut db,
        (b, member, Some(line)),
        &[ConsentChannel::Text],
        true,
        t,
    )
    .await
    .expect("consent");
    assert_eq!(ask(3).await, StatusCode::OK);
    assert_eq!(ask(3).await, StatusCode::OK);
    assert_eq!(count(&pool, bills, CHARGE_REPLY_TEMPLATE).await, 1);
    let body: String = sqlx::query_scalar(
        "SELECT body FROM messaging.outbox WHERE template_id=$1 AND recipient_id=$2",
    )
    .bind(CHARGE_REPLY_TEMPLATE)
    .bind(line)
    .fetch_one(&mut *db)
    .await
    .expect("billing answer");
    assert!(body.contains(&format!("Job {number}: $25.00 (small job)")));
    assert!(body.contains(&format!("Why was I charged? {WHY_CHARGED_PREFIX}{pick}")));
    assert!(body.contains("usually replies within 2 days.") && body.contains("Text HELP"));
    sqlx::query("UPDATE businesses.team_member SET confirm_and_billing=false WHERE id=$1")
        .bind(member)
        .execute(&mut *db)
        .await
        .expect("cards only");
    assert!(!billing_phone(&mut db, b, line).await.expect("check again"));
    assert_eq!(ask(4).await, StatusCode::OK);
    assert_eq!(count(&pool, bills, CHARGE_REPLY_TEMPLATE).await, 1);
}
