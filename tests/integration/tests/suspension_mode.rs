//! The stored texting mode, the WEB-007 banner and an emergency while texting is off, through the
//! served inbound route on a real database (TD-TXT-33; TXT-021, TXT-022, TXT-023, TXT-024, INT-004,
//! WEB-007; T279, D-1843, D-2185 to D-2187).
//!
//! The route is `app/server/src/inbound_text.rs`, compiled here with `#[path]` and driven with
//! deliveries signed by a fake Twilio token, as in `inbound_text_route.rs`. Proves: the
//! homeowner-texting switch and a recorded suspension survive a restart (a new pool); while off or
//! suspended an emergency message raises one critical alert, turns the banner on, and its follow-up
//! queues the INT-004 email for a homeowner with an email and puts one without on Casey's call
//! list, and nothing is texted; a non-emergency message is handled as today; a recorded restore
//! keeps texting off until switched on; the banner clears only by Casey's action. All data is fake.

use std::sync::{Arc, Mutex};

use laftly_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::{Claimed, Environment, ManualClock};
use laftly_intake::api::SAFETY_CALL_KIND;
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_integration::{is_permission_denied, set_app_role};
use laftly_messaging::api::{
    Audience, LaunchChannel, LineSendError, MailboxKind, ModeError, ModeStateError, NumberState,
    PAUSED_SAFETY_KIND, Relation, SafetySender, SendingNumber, To, launch_channel, load_lines,
    record_restore, record_suspension, run_paused_safety, send_on_line, set_launch_channel,
    switch_off, switch_on,
};
use laftly_ops::api::{Actor, Switch, banner_shown, clear_banner, set_switch};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

/// The route under test, compiled into this test crate.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const HOME: &str = "+19285550142";
const OTHER: &str = "+19285550143";
const LAFTLY: &str = "+19285550100";
const CASEY: Uuid = Uuid::from_u128(0xCA5E);
const GAS: &str = "I smell gas in the kitchen";

fn at() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("instant")
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x53), &key(0x63), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

fn hooks(pool: &PgPool) -> Arc<Webhooks> {
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(at())),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: secret(),
        vault: vault(),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    })
}

/// POSTs one signed inbound text with MessageSid `sid`; the route's status.
async fn text(hooks: &Arc<Webhooks>, sid: u32, from: &str, words: &str) -> StatusCode {
    let sid = format!("SM{sid:032}");
    let mut fields = [
        ("MessageSid", sid.as_str()),
        ("From", from),
        ("To", LAFTLY),
        ("Body", words),
    ];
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
    let request = Request::post(INBOUND_PATH)
        .header(
            "X-Twilio-Signature",
            STANDARD.encode(mac.finalize().into_bytes()),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let answer = routes(Arc::clone(hooks)).oneshot(request).await;
    answer.expect("answer").status()
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

async fn contact(db: &mut PgConnection, phone: &str, email: Option<&str>) -> Uuid {
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(phone.to_owned())),
        email: email.map(|e| SecretString::from(e.to_owned())),
        address: None,
        onsite_contact: None,
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

async fn paused_alerts(pool: &PgPool) -> i64 {
    count(
        pool,
        "SELECT count(*) FROM ops.alert WHERE kind = 'messaging.paused_emergency' \
         AND severity = 'critical'",
    )
    .await
}

/// The contacts on Casey's call list: High call-back alerts naming a vault contact ID.
async fn called(pool: &PgPool) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT subject_id FROM ops.alert WHERE kind = 'messaging.call_back_due' \
         AND severity = 'high' AND subject_kind = 'privacy.contact' ORDER BY raised_at",
    )
    .fetch_all(pool)
    .await
    .expect("call list")
}

/// A carrier that records every send; a paused line must never reach it.
#[derive(Default)]
struct Carrier(Mutex<u32>);

impl SmsAdapter for Carrier {
    async fn send_text(
        &self,
        _key: &IdempotencyKey,
        _to: &str,
        _from: &str,
        _body: &str,
    ) -> Result<SentText, AdapterError> {
        let mut sent = self.0.lock().expect("lock");
        *sent += 1;
        Ok(SentText {
            sid: format!("SM{:032}", *sent),
            status: "queued".to_owned(),
        })
    }
}

/// D-2188: intake still queues its texts (the INT-004 text among them) while the line is paused;
/// every one of them for `homeowners` is refused by `send_on_line` with nothing reaching the
/// carrier, and stays queued.
async fn nothing_goes(db: &mut PgConnection, homeowners: &[Uuid]) {
    let rows: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM messaging.outbox WHERE recipient_id = ANY($1) AND status = 'queued'",
    )
    .bind(homeowners)
    .fetch_all(&mut *db)
    .await
    .expect("outbox");
    assert!(!rows.is_empty(), "intake queued its INT-004 text");
    let lines = load_lines(
        db,
        (Some(SendingNumber::parse(LAFTLY).expect("number")), None),
    )
    .await
    .expect("lines");
    let (carrier, vault) = (Carrier::default(), vault());
    let to = To::Homeowner {
        vault: &vault,
        relation: Relation::OpenRequest,
    };
    for id in rows {
        let sent = send_on_line(db, (&secret(), &carrier, &vault), &lines, (id, to), at()).await;
        assert!(matches!(sent, Err(LineSendError::Paused)), "{sent:?}");
    }
    assert_eq!(*carrier.0.lock().expect("lock"), 0, "nothing is texted");
    let moved = "SELECT count(*) FROM messaging.outbox WHERE status <> 'queued'";
    assert_eq!(count_on(db, moved).await, 0);
}

async fn count_on(db: &mut PgConnection, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect("count")
}

/// Runs every queued paused-safety follow-up once with the email keys, as a worker with a footer
/// postal setting would.
async fn run_follow_ups(pool: &PgPool) {
    let sender = SafetySender::new(
        (secret(), vault()),
        ("P.O. Box 9", MailboxKind::PoBox),
        "https://laftly.com/q/fake-token",
    )
    .expect("sender");
    run_with(pool, Arc::new(sender)).await;
}

/// Runs every queued paused-safety follow-up once with `sender`.
async fn run_with(pool: &PgPool, sender: Arc<SafetySender>) {
    let rows: Vec<(i64, serde_json::Value)> =
        sqlx::query_as("SELECT id, payload FROM core.task WHERE kind = $1 ORDER BY id")
            .bind(PAUSED_SAFETY_KIND)
            .fetch_all(pool)
            .await
            .expect("tasks");
    for (id, payload) in rows {
        let task = Claimed {
            id,
            kind: PAUSED_SAFETY_KIND.to_owned(),
            payload,
            attempts: 1,
        };
        let done = run_paused_safety(pool.clone(), Arc::clone(&sender), task).await;
        done.expect("follow-up");
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_33_the_switch_and_a_suspension_survive_a_restart(pool: PgPool) {
    let number = || Some(SendingNumber::parse(LAFTLY).expect("number"));
    let mut db = pool.acquire().await.expect("connection");
    set_app_role(&mut db).await.expect("role");
    let fresh = load_lines(&mut db, (number(), None)).await.expect("lines");
    assert!(fresh.homeowner.sender().is_some() && !fresh.business.texting_on);
    let casey = (CASEY, at());
    assert!(
        switch_off(&mut db, Audience::Homeowner, casey)
            .await
            .expect("off")
    );
    assert!(
        !switch_off(&mut db, Audience::Homeowner, casey)
            .await
            .expect("repeat")
    );
    let since = at() - SignedDuration::from_hours(1);
    assert!(
        record_suspension(&mut db, Audience::Homeowner, since, casey)
            .await
            .expect("held")
    );
    drop(db);
    let options = pool.connect_options();
    pool.close().await;
    let again = PgPool::connect_with((*options).clone())
        .await
        .expect("restart");
    let mut db = again.acquire().await.expect("connection");
    set_app_role(&mut db).await.expect("role");
    let lines = load_lines(&mut db, (number(), None)).await.expect("lines");
    assert_eq!(lines.homeowner.state, NumberState::Suspended { since });
    assert!(!lines.homeowner.texting_on && !lines.business.texting_on);
    let refused = switch_on(&mut db, Audience::Homeowner, casey).await;
    assert_eq!(
        refused,
        Err(ModeStateError::Refused(ModeError::NotRestored))
    );
    assert!(
        record_restore(&mut db, Audience::Homeowner, casey)
            .await
            .expect("restored")
    );
    let lines = load_lines(&mut db, (number(), None)).await.expect("lines");
    assert_eq!(lines.homeowner.state, NumberState::Restored { since });
    assert!(
        lines.homeowner.sender().is_none(),
        "texting stays off until Casey"
    );
    assert!(
        switch_on(&mut db, Audience::Homeowner, casey)
            .await
            .expect("on")
    );
    let lines = load_lines(&mut db, (number(), None)).await.expect("lines");
    assert!(lines.homeowner.sender().is_some() && !lines.business.texting_on);
    let web = LaunchChannel::WebAndEmail;
    assert!(
        set_launch_channel(&mut db, Audience::Homeowner, web, casey)
            .await
            .expect("set")
    );
    assert_eq!(launch_channel(&mut db, Audience::Homeowner).await, Ok(web));
    let lines = load_lines(&mut db, (number(), None)).await.expect("lines");
    assert!(!lines.homeowner.texting_on);
    let rows = count(&again, "SELECT count(*) FROM messaging.mode_state").await;
    let audited = "SELECT count(*) FROM ops.audit_log WHERE action = 'messaging.mode_changed' \
                   AND actor_id = '00000000-0000-0000-0000-00000000ca5e'";
    assert_eq!((rows, count(&again, audited).await), (5, 5));
    let rewrite = sqlx::query("UPDATE messaging.mode_state SET texting_on = true")
        .execute(&mut *db)
        .await;
    assert!(is_permission_denied(&rewrite), "history is append-only");
    drop(db);
    again.close().await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_33_switched_off_an_emergency_alerts_once_and_texts_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let with = contact(&mut db, HOME, Some("ada@example.test")).await;
    let without = contact(&mut db, OTHER, None).await;
    switch_off(&mut db, Audience::Homeowner, (CASEY, at()))
        .await
        .expect("off");
    let hooks = hooks(&pool);
    assert_eq!(text(&hooks, 1, HOME, GAS).await, StatusCode::OK);
    assert_eq!(text(&hooks, 1, HOME, GAS).await, StatusCode::OK);
    assert_eq!(text(&hooks, 2, OTHER, GAS).await, StatusCode::OK);
    assert_eq!(
        paused_alerts(&pool).await,
        2,
        "one critical alert per message"
    );
    assert!(banner_shown(&mut db).await.expect("banner"));
    run_follow_ups(&pool).await;
    run_follow_ups(&pool).await;
    let emailed: Vec<Uuid> = sqlx::query_scalar(
        "SELECT recipient_id FROM messaging.email_outbox WHERE template_id = 'paused_safety_email'",
    )
    .fetch_all(&pool)
    .await
    .expect("emails");
    assert_eq!(emailed, [with]);
    assert_eq!(
        called(&pool).await,
        [without],
        "the homeowner with no email is on Casey's call list, by contact ID only"
    );
    let int_004 = "SELECT count(*) FROM intake.emergency_event";
    assert_eq!(
        count(&pool, int_004).await,
        2,
        "intake's event is still queued"
    );
    nothing_goes(&mut db, &[with, without]).await;
    let calls: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(SAFETY_CALL_KIND)
        .fetch_one(&pool)
        .await
        .expect("calls");
    assert_eq!(calls, 0, "the safety voice call setting is off");
    assert_eq!(
        text(&hooks, 3, HOME, "the kitchen sink drips").await,
        StatusCode::OK
    );
    assert_eq!(
        paused_alerts(&pool).await,
        2,
        "a plain message is handled as today"
    );
    let tasks = "SELECT count(*) FROM core.task WHERE kind = 'messaging.paused_safety'";
    assert_eq!(count(&pool, tasks).await, 2);
}

/// TXT-023, INT-004 (D-7690): a text about a person trapped, on a paused line, is followed by an email
/// with the person-hurt words, never "get everyone out".
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_person_hurt_on_a_paused_line_is_emailed_its_own_words(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    contact(&mut db, HOME, Some("ada@example.test")).await;
    switch_off(&mut db, Audience::Homeowner, (CASEY, at()))
        .await
        .expect("off");
    let hooks = hooks(&pool);
    let words = "my dad is trapped under the deck";
    assert_eq!(text(&hooks, 1, HOME, words).await, StatusCode::OK);
    assert_eq!(paused_alerts(&pool).await, 1);
    run_follow_ups(&pool).await;
    let body: String = sqlx::query_scalar(
        "SELECT plain FROM messaging.email_outbox WHERE template_id = 'paused_safety_email'",
    )
    .fetch_one(&pool)
    .await
    .expect("email");
    assert!(body.contains("hurt or trapped, call 911 now"), "{body}");
    assert!(!body.contains("get everyone out"), "{body}");
}

/// TD-INT-67 (INT-004, D-7628): the follow-up to a text on a paused line is in the match's language.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_67_a_short_spanish_text_on_a_paused_line_asks_for_spanish(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    contact(&mut db, HOME, None).await;
    switch_off(&mut db, Audience::Homeowner, (CASEY, at()))
        .await
        .expect("off");
    let hooks = hooks(&pool);
    assert_eq!(text(&hooks, 1, HOME, "huele a gas").await, StatusCode::OK);
    let asked: Vec<String> =
        sqlx::query_scalar("SELECT payload->>'language' FROM core.task WHERE kind = $1")
            .bind(PAUSED_SAFETY_KIND)
            .fetch_all(&pool)
            .await
            .expect("tasks");
    assert_eq!(asked, ["es"]);
}

/// TD-INT-67 (INT-004, D-7628): an English match in an open Spanish request asks for Spanish too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_67_a_paused_line_follows_the_open_requests_language(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    contact(&mut db, HOME, None).await;
    let hooks = hooks(&pool);
    assert_eq!(
        text(&hooks, 1, HOME, "Necesito un plomero").await,
        StatusCode::OK
    );
    let set = sqlx::query("UPDATE intake.conversation SET language = 'es'")
        .execute(&pool)
        .await
        .expect("spanish");
    assert_eq!(set.rows_affected(), 1);
    switch_off(&mut db, Audience::Homeowner, (CASEY, at()))
        .await
        .expect("off");
    assert_eq!(text(&hooks, 2, HOME, GAS).await, StatusCode::OK);
    let asked: String =
        sqlx::query_scalar("SELECT payload->>'language' FROM core.task WHERE kind = $1")
            .bind(PAUSED_SAFETY_KIND)
            .fetch_one(&pool)
            .await
            .expect("task");
    assert_eq!(asked, "es");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_33_a_restore_keeps_texting_off_and_only_casey_clears_the_banner(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    contact(&mut db, HOME, None).await;
    let casey = (CASEY, at());
    let since = at() - SignedDuration::from_hours(2);
    record_suspension(&mut db, Audience::Homeowner, since, casey)
        .await
        .expect("held");
    record_restore(&mut db, Audience::Homeowner, casey)
        .await
        .expect("restored");
    let hooks = hooks(&pool);
    assert_eq!(text(&hooks, 1, HOME, GAS).await, StatusCode::OK);
    assert_eq!(
        paused_alerts(&pool).await,
        1,
        "restored is still off until switched on"
    );
    switch_on(&mut db, Audience::Homeowner, casey)
        .await
        .expect("on");
    assert_eq!(text(&hooks, 2, HOME, GAS).await, StatusCode::OK);
    assert_eq!(
        paused_alerts(&pool).await,
        1,
        "an open line takes the normal INT-004 path"
    );
    assert!(
        banner_shown(&mut db).await.expect("banner"),
        "switching on leaves the banner"
    );
    set_app_role(&mut db).await.expect("role");
    let by_system = sqlx::query(
        "INSERT INTO ops.status_banner (shown, actor_kind, changed_at) VALUES (false, 'system', now())",
    )
    .execute(&mut *db)
    .await;
    assert!(by_system.is_err(), "only Casey clears the banner");
    let rewrite = sqlx::query("UPDATE ops.status_banner SET shown = false")
        .execute(&mut *db)
        .await;
    assert!(is_permission_denied(&rewrite));
    assert!(clear_banner(&mut db, CASEY, at()).await.expect("cleared"));
    assert!(!clear_banner(&mut db, CASEY, at()).await.expect("repeat"));
    assert!(!banner_shown(&mut db).await.expect("banner"));
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_33_the_owner_texting_pause_counts_as_paused(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let with = contact(&mut db, HOME, Some("ada@example.test")).await;
    set_switch(&mut db, Switch::Texting, true, Actor::System)
        .await
        .expect("pause");
    let hooks = hooks(&pool);
    assert_eq!(text(&hooks, 1, HOME, GAS).await, StatusCode::OK);
    assert_eq!(
        paused_alerts(&pool).await,
        1,
        "the ops texting pause closes the line"
    );
    assert!(banner_shown(&mut db).await.expect("banner"));
    nothing_goes(&mut db, &[with]).await;
    set_switch(&mut db, Switch::Texting, false, Actor::System)
        .await
        .expect("texting back");
    set_switch(&mut db, Switch::All, true, Actor::System)
        .await
        .expect("pause all");
    assert_eq!(text(&hooks, 2, HOME, GAS).await, StatusCode::OK);
    assert_eq!(paused_alerts(&pool).await, 2, "so does the all pause");
    run_with(&pool, Arc::new(SafetySender::call_list_only())).await;
    assert_eq!(
        called(&pool).await,
        [with, with],
        "with no email keys the worker's sender puts her on the call list"
    );
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_33_an_opted_out_homeowner_still_gets_the_follow_up(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let her = contact(&mut db, HOME, None).await;
    let hooks = hooks(&pool);
    assert_eq!(text(&hooks, 1, HOME, "STOP").await, StatusCode::OK);
    switch_off(&mut db, Audience::Homeowner, (CASEY, at()))
        .await
        .expect("off");
    assert_eq!(text(&hooks, 2, HOME, GAS).await, StatusCode::OK);
    assert_eq!(
        paused_alerts(&pool).await,
        0,
        "her critical alert is the opt-out flow's"
    );
    let optout = "SELECT count(*) FROM ops.alert WHERE kind = 'messaging.opted_out_emergency'";
    assert_eq!(count(&pool, optout).await, 1);
    assert!(banner_shown(&mut db).await.expect("banner"));
    run_follow_ups(&pool).await;
    assert_eq!(called(&pool).await, [her]);
    let calls: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(SAFETY_CALL_KIND)
        .fetch_one(&pool)
        .await
        .expect("calls");
    assert_eq!(calls, 0, "never a call to a number that opted out");
}

/// OPS-032, TXT-024: a recorded restoration enters the next daytime digest exactly once.
/// A repeated report is a no-op. Texting remains off until the owner switches it on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn restored_number_enters_the_daytime_push_once(pool: PgPool) {
    use laftly_messaging::api::daytime_lines;
    use laftly_ops::api::{NUMBER_RESTORED_ALERT, daytime_push_due, push_slot};
    let mut db = pool.acquire().await.expect("connection");
    set_app_role(&mut db).await.expect("role");
    let by = (CASEY, at());
    let line = Audience::Homeowner;
    assert!(!record_restore(&mut db, line, by).await.expect("working"));
    assert!(
        record_suspension(&mut db, line, at(), by)
            .await
            .expect("suspend")
    );
    assert!(record_restore(&mut db, line, by).await.expect("restore"));
    assert!(!record_restore(&mut db, line, by).await.expect("repeat"));
    let slot = push_slot(Timestamp::now() + SignedDuration::from_hours(24));
    let push = daytime_push_due(&mut db, slot)
        .await
        .expect("read")
        .expect("daytime alert");
    let mut restored = push
        .alerts
        .iter()
        .filter(|a| a.kind == NUMBER_RESTORED_ALERT);
    let alert = restored.next().expect("restoration notice");
    assert!(restored.next().is_none());
    assert!(alert.subject_id.is_some());
    let (_, lines) = daytime_lines(&push);
    assert_eq!(
        lines
            .iter()
            .filter(|s| s.contains("Twilio restored"))
            .count(),
        1
    );
    let lines = load_lines(&mut db, (None, None)).await.expect("paused");
    assert!(matches!(
        lines.homeowner.state,
        NumberState::Restored { .. }
    ));
}
