//! T932 — TD-CALL-02, TD-CALL-13, TD-CALL-14; C02/C03 and C04 pin; D-6225, D-6104, D-1755, D-1836, D-2201, D-3527. Fake data only.
use std::sync::Arc;

use laftly_adapters::api::{MaskedPool, TwilioConfig};
use laftly_calls::api::{
    CloseReason, Connected, assign_number, call_start, close_line, stored_pin,
};
use laftly_core::api::{Environment, MIGRATOR, ManualClock, Settings};
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_messaging::api::sender_add;
use laftly_privacy::api::{NewContact, Vault, store_contact};
/// Real signed webhook composition, following link_reply.rs.
#[path = r"../../../app/server/src/inbound_text.rs"]
#[allow(dead_code, reason = "only the inbound route and Webhooks are used")]
mod inbound_text;
/// Real voice route.
#[path = r"../../../app/server/src/inbound_voice.rs"]
mod inbound_voice;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::Webhooks;
use inbound_voice::{TurnConn, VOICE_PATH, VoiceHooks, routes};
use jiff::Timestamp;
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt as _;

const BASE: &str = "https://hooks.example.test";
const TOKEN: &str = "fake_twilio_auth_token";
const NUMBER: &str = "+15005550100";
const HER: &str = "+19285550171";
const SHOP: &str = "+19285550172";
const OTHER: &str = "+19285550173";
/// A phone neither linked nor in the vault.
const STRANGER: &str = "+19285550174";
const PASSED_A: &str = "TN-Validation-Passed-A";

/// Fixed webhook clock.
fn at() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("instant")
}

/// Fake masked number pool.
fn pool() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", TOKEN),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", NUMBER),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    TwilioConfig::from_settings(&settings, pairs)
        .expect("pool")
        .pool()
        .clone()
}

/// Test vault.
fn vault() -> Vault {
    vault_keyed(0x73)
}

/// A vault with encryption key byte `b` and the test index key: another `b` finds the same
/// contacts but cannot open them (a vault read that fails before the dial).
fn vault_keyed(b: u8) -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(b), &key(0x74), &url).expect("vault")
}

/// Builds the real route state.
fn hooks(db: &PgPool) -> Arc<VoiceHooks> {
    hooks_with(db, at(), 0x73)
}

/// The real route state with its clock at `now` and vault key byte `key`.
fn hooks_with(db: &PgPool, now: Timestamp, key: u8) -> Arc<VoiceHooks> {
    let text = Webhooks {
        pool: db.clone(),
        clock: Arc::new(ManualClock::new(now)),
        public_base: BASE.to_owned(),
        auth_token: SecretString::from(TOKEN),
        id_secret: SecretString::from("test-only-id-secret-not-a-real-key".to_owned()),
        vault: vault_keyed(key),
        environment: Environment::Test,
        intake: IntakeSettings::default(),
    };
    Arc::new(VoiceHooks {
        hooks: Arc::new(text),
        pool: pool(),
        wait: laftly_calls::api::PinWait::default(),
    })
}

/// One linked business, using the real sender directory.
async fn business(db: &mut PgConnection) -> Uuid {
    let business = Uuid::new_v4();
    sender_add(db, &vault(), (business, Uuid::new_v4()), SHOP)
        .await
        .expect("link");
    business
}

/// Creates a separate job and vault contact for each open line.
async fn line(db: &mut PgConnection, business: Uuid, phone: &str) -> (Uuid, Uuid, Uuid) {
    let s = |v: &str| Some(SecretString::from(v.to_owned()));
    let new = NewContact {
        name: s("Zelda Example"),
        phone: s(phone),
        email: None,
        address: s("12 Test St, Lake Havasu City, AZ 86403"),
        onsite_contact: None,
    };
    let her = store_contact(db, &vault(), &new).await.expect("contact");
    let job = Uuid::new_v4();
    let connected = Connected {
        job,
        homeowner: her,
        business,
    };
    let id = assign_number(db, &pool(), connected, at())
        .await
        .expect("line")
        .id();
    (job, id, her)
}

/// Closes the given job's line through the production close helper.
async fn close(db: &mut PgConnection, job: Uuid) {
    assert!(
        close_line(db, (job, 1042), CloseReason::Expired, at())
            .await
            .expect("close")
            .is_some()
    );
}

/// Counts audited contact reads for the bridge/read-back, without opening the vault.
async fn reads(db: &mut PgConnection, contact: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action IN ('vault_read.calls.bridge_call', 'vault_read.calls.call_readback')")
        .bind(contact).fetch_one(db).await.expect("reads")
}

/// Form URL encoding for the signed stand-in fixture.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// POSTs `fields` to the voice path with `query`, signed with `token`; status and body.
async fn post(
    v: &Arc<VoiceHooks>,
    query: &str,
    fields: &[(&str, &str)],
    token: &str,
) -> (StatusCode, String) {
    let path = format!("{VOICE_PATH}{query}");
    let body: Vec<String> = fields
        .iter()
        .map(|(n, v)| format!("{n}={}", encode(v)))
        .collect();
    let mut sorted = fields.to_vec();
    sorted.sort_unstable();
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(token.as_bytes()).expect("key");
    mac.update(format!("{BASE}{path}").as_bytes());
    for (name, value) in sorted {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let request = Request::post(path)
        .header(
            "X-Twilio-Signature",
            STANDARD.encode(mac.finalize().into_bytes()),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let answer = routes(Arc::clone(v))
        .oneshot(request)
        .await
        .expect("answer");
    let status = answer.status();
    let bytes = to_bytes(answer.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8(bytes.to_vec()).expect("utf-8"))
}

/// One turn of call `sid` from `from`: `query` names the turn, `digits` what was keyed.
async fn turn(
    v: &Arc<VoiceHooks>,
    (sid, from, verstat): (&str, &str, &str),
    query: &str,
    digits: Option<&str>,
) -> String {
    let mut fields = vec![
        ("CallSid", sid),
        ("From", from),
        ("To", NUMBER),
        ("StirVerstat", verstat),
    ];
    fields.extend(digits.map(|d| ("Digits", d)));
    let (status, body) = post(v, query, &fields, TOKEN).await;
    assert_eq!(status, StatusCode::OK);
    body
}

/// Fake parent CallSid.
fn sid(n: u32) -> String {
    format!("CA{n:032}")
}

/// A PIN that is none of `pins`.
fn wrong_for(pins: &[String]) -> String {
    (0..10_000_u16)
        .map(|n| format!("{n:04}"))
        .find(|p| !pins.contains(p))
        .expect("a free PIN")
}

/// C02: a replay while A remains open must bridge only A, even after B opens.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c02_open_binding_survives_new_line(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let business = business(&mut db).await;
    let (_, a, _) = line(&mut db, business, HER).await;
    let v = hooks(&pool);
    let id = sid(1);
    let call = (id.as_str(), SHOP, PASSED_A);
    let first = turn(&v, call, "", None).await;
    assert!(first.contains("<Dial") && first.contains(HER));
    let (_, _, b_contact) = line(&mut db, business, OTHER).await;
    let replay = turn(&v, call, "", None).await;
    assert!(replay.contains("<Dial") && replay.contains(HER) && !replay.contains(OTHER));
    assert_eq!(reads(&mut db, b_contact).await, 0);
    assert_eq!(
        call_start(&mut db, &id).await.expect("start"),
        Some((a, at()))
    );
}

/// C02: closing A then opening B on the same number cannot rebind an old parent CallSid.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c02_closed_binding_never_reads_or_dials_b(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let business = business(&mut db).await;
    let (job, a, _) = line(&mut db, business, HER).await;
    let v = hooks(&pool);
    let id = sid(2);
    let call = (id.as_str(), SHOP, PASSED_A);
    let first = turn(&v, call, "", None).await;
    assert!(first.contains("<Dial") && first.contains(HER));
    close(&mut db, job).await;
    let (_, b, contact) = line(&mut db, business, OTHER).await;
    let replay = turn(&v, call, "", None).await;
    let observed = reads(&mut db, contact).await;
    assert_eq!(
        call_start(&mut db, &id).await.expect("start"),
        Some((a, at()))
    );
    assert!(replay.contains("<Hangup") && !replay.contains("<Dial") && !replay.contains(OTHER));
    assert_eq!(observed, 0, "no B read");
    let fresh = sid(3);
    let dial = turn(&v, (fresh.as_str(), SHOP, PASSED_A), "", None).await;
    assert!(dial.contains("<Dial") && dial.contains(OTHER));
    assert_eq!(
        call_start(&mut db, &fresh).await.expect("start"),
        Some((b, at()))
    );
}

/// Drives C03 with a prior PIN prompt and either wrong, missing or correct digits.
async fn after_prompt(pool: PgPool, which: &str) {
    let mut db = pool.acquire().await.expect("db");
    let business = business(&mut db).await;
    let (job, a, _) = line(&mut db, business, HER).await;
    let (_, b, contact) = line(&mut db, business, OTHER).await;
    let pa = stored_pin(&mut db, a)
        .await
        .expect("read")
        .expect("pin")
        .digits();
    let pb = stored_pin(&mut db, b)
        .await
        .expect("read")
        .expect("pin")
        .digits();
    let wrong = wrong_for(&[pa, pb.clone()]);
    let v = hooks(&pool);
    let id = sid(4);
    let call = (id.as_str(), SHOP, PASSED_A);
    let prompt = turn(&v, call, "", None).await;
    assert!(prompt.contains("<Gather") && prompt.contains("?try=1") && !prompt.contains("<Dial"));
    close(&mut db, job).await;
    let digits = match which {
        "wrong" => Some(wrong.as_str()),
        "correct" => Some(pb.as_str()),
        _ => None,
    };
    let response = turn(&v, call, "?try=1", digits).await;
    if which == "correct" {
        assert!(response.contains("<Dial") && response.contains(OTHER));
        assert_eq!(
            call_start(&mut db, &id).await.expect("start"),
            Some((b, at()))
        );
    } else {
        assert!(!response.contains("<Dial") && !response.contains(OTHER));
        assert!(response.contains("<Gather") && response.contains("?try=2"));
        assert_eq!(reads(&mut db, contact).await, 0);
        assert_eq!(call_start(&mut db, &id).await.expect("start"), None);
    }
}

/// C03: a wrong PIN cannot become a single-line shortcut after the prompt.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c03_wrong_digits_after_close(pool: PgPool) {
    after_prompt(pool, "wrong").await;
}
/// C03: missing digits cannot become a single-line shortcut after the prompt.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c03_missing_digits_after_close(pool: PgPool) {
    after_prompt(pool, "missing").await;
}
/// C03: the surviving line's own PIN still works.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c03_correct_surviving_pin(pool: PgPool) {
    after_prompt(pool, "correct").await;
}

/// C04 accepted residual: a committed close before routing cannot expose the contact.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c04_close_before_route_reads_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let business = business(&mut db).await;
    let (job, _, contact) = line(&mut db, business, HER).await;
    close(&mut db, job).await;
    let v = hooks(&pool);
    let id = sid(5);
    let call = (id.as_str(), SHOP, PASSED_A);
    let response = turn(&v, call, "", None).await;
    assert!(
        !response.contains("<Dial")
            && !response.contains(HER)
            && !response.contains("Zelda")
            && !response.contains("Test St")
    );
    assert_eq!(reads(&mut db, contact).await, 0);
    assert_eq!(call_start(&mut db, &id).await.expect("start"), None);
}

/// C01 pin/control: a linked phone with one open line connects even without A attestation.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c01_linked_single_line_non_a_still_connects(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let business = business(&mut db).await;
    let (_, line, _) = line(&mut db, business, HER).await;
    let v = hooks(&pool);
    let id = sid(6);
    let response = turn(&v, (id.as_str(), SHOP, "TN-Validation-Passed-B"), "", None).await;
    assert!(response.contains("<Dial") && response.contains(HER));
    assert!(response.contains(&format!("callerId=\"{NUMBER}\"")));
    assert_eq!(
        call_start(&mut db, &id).await.expect("start"),
        Some((line, at()))
    );
}

/// D-6295 / I03 pin (TD-CALL-02/13/14): replayed signed try-0 is a new first turn,
/// but a later signed try-1 still requires the PIN, even after the CallSid binds.
#[sqlx::test(migrator = "MIGRATOR")]
async fn d6295_replayed_first_turn_still_requires_pin_on_try_one(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let business = business(&mut db).await;
    let (job, a, a_contact) = line(&mut db, business, HER).await;
    let (_, b, b_contact) = line(&mut db, business, OTHER).await;
    let pa = stored_pin(&mut db, a)
        .await
        .expect("read")
        .expect("pin")
        .digits();
    let pb = stored_pin(&mut db, b)
        .await
        .expect("read")
        .expect("pin")
        .digits();
    let wrong = wrong_for(&[pa, pb]);
    let v = hooks(&pool);
    let id = sid(7);
    let call = (id.as_str(), SHOP, PASSED_A);
    let prompt = turn(&v, call, "", None).await;
    assert!(prompt.contains("<Gather") && prompt.contains("?try=1") && !prompt.contains("<Dial"));
    assert_eq!(call_start(&mut db, &id).await.expect("start"), None);
    assert_eq!(reads(&mut db, a_contact).await, 0);
    assert_eq!(reads(&mut db, b_contact).await, 0);
    close(&mut db, job).await;
    let replay = turn(&v, call, "", None).await;
    assert!(replay.contains("<Dial") && replay.contains(OTHER) && !replay.contains(HER));
    assert_eq!(reads(&mut db, a_contact).await, 0);
    assert_eq!(
        call_start(&mut db, &id).await.expect("start"),
        Some((b, at()))
    );
    let before = reads(&mut db, b_contact).await;
    let response = turn(&v, call, "?try=1", Some(&wrong)).await;
    assert!(
        response.contains("<Gather") && response.contains("?try=2") && !response.contains("<Dial")
    );
    assert!(!response.contains(HER) && !response.contains(OTHER));
    assert_eq!(reads(&mut db, a_contact).await, 0);
    assert_eq!(reads(&mut db, b_contact).await, before);
    assert_eq!(
        call_start(&mut db, &id).await.expect("start"),
        Some((b, at()))
    );
    let starts: i64 =
        sqlx::query_scalar("SELECT count(*) FROM calls.call_start WHERE parent_sid = $1")
            .bind(&id)
            .fetch_one(&mut *db)
            .await
            .expect("starts");
    assert_eq!(starts, 1);
    let tries: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM calls.pin_call WHERE call_sid = $1 AND try_no = 1",
    )
    .bind(&id)
    .fetch_one(&mut *db)
    .await
    .expect("wrong try");
    assert_eq!(tries, 1);
}

// D-6343 (PF-NEXT8N N07 to N09): signed Try counting, read-back, binding races and caps.

/// Counts rows of a literal count query bound to `sid`.
async fn rows(db: &mut PgConnection, sql: &'static str, sid: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(sid)
        .fetch_one(db)
        .await
        .expect("count")
}

/// The day's stored wrong tries over every caller and the PIN alerts raised.
async fn tries_and_alerts(db: &mut PgConnection) -> (i64, i64) {
    let tries = sqlx::query_scalar("SELECT coalesce(sum(tries), 0)::bigint FROM calls.pin_try")
        .fetch_one(&mut *db)
        .await
        .expect("tries");
    let alerts = sqlx::query_scalar(
        "SELECT count(*) FROM ops.alert WHERE kind = 'calls.pin_tries_exceeded'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("alerts");
    (tries, alerts)
}

/// Two open lines of one linked business on the number: (A, B) lines, contacts and stored PINs,
/// and a PIN of neither.
struct Two {
    lines: (Uuid, Uuid),
    contacts: (Uuid, Uuid),
    pins: (String, String),
    wrong: String,
    job_a: Uuid,
}

async fn two(db: &mut PgConnection) -> Two {
    let business = business(db).await;
    let (job_a, a, ca) = line(db, business, HER).await;
    let (_, b, cb) = line(db, business, OTHER).await;
    let pa = stored_pin(db, a)
        .await
        .expect("read")
        .expect("pin")
        .digits();
    let pb = stored_pin(db, b)
        .await
        .expect("read")
        .expect("pin")
        .digits();
    let wrong = wrong_for(&[pa.clone(), pb.clone()]);
    Two {
        lines: (a, b),
        contacts: (ca, cb),
        pins: (pa, pb),
        wrong,
        job_a,
    }
}

/// Waits (no sleep: a database poll that yields) until `n` turns found the parent lock held and
/// pause between their bounded tries, then releases the parent lock `gate` holds for `sid`;
/// fails when they never pause within 30 seconds (a connect that takes no parent lock, D-6377).
async fn release_after(gate: &mut PgConnection, sid: &str, n: i64) {
    let queued = tokio::time::timeout(std::time::Duration::from_secs(30), queue(gate, n)).await;
    sqlx::query("SELECT pg_advisory_unlock(hashtextextended('calls.call_start:' || $1, 0))")
        .bind(sid)
        .execute(&mut *gate)
        .await
        .expect("unlock");
    assert!(queued.is_ok(), "both connects queue on the parent lock");
}

/// Returns once `n` other sessions pause between tries of the parent lock (`pg_sleep`, D-6377).
async fn queue(gate: &mut PgConnection, n: i64) {
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE pid <> pg_backend_pid() \
             AND state = 'active' AND query LIKE '%FROM pg_sleep(%'",
        )
        .fetch_one(&mut *gate)
        .await
        .expect("locks");
        if waiting >= n {
            break;
        }
        tokio::task::yield_now().await;
    }
}

/// TD-CALL-14, N08: two first connects of one parent CallSid to lines A and B, forced to queue
/// on the parent lock, bind one line: one start, the losing line never read nor dialed, and a
/// replay re-bridges only the winner, never after it closes.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_14_parallel_connects_bind_one_line(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let t = two(&mut db).await;
    let v = hooks(&pool);
    let id = sid(10);
    let call = (id.as_str(), STRANGER, PASSED_A);
    let mut gate = pool.acquire().await.expect("gate");
    sqlx::query("SELECT pg_advisory_lock(hashtextextended('calls.call_start:' || $1, 0))")
        .bind(&id)
        .execute(&mut *gate)
        .await
        .expect("lock");
    let (ra, rb, ()) = tokio::join!(
        turn(&v, call, "?try=1", Some(&t.pins.0)),
        turn(&v, call, "?try=2", Some(&t.pins.1)),
        release_after(&mut gate, &id, 2),
    );
    let (won, _) = call_start(&mut db, &id).await.expect("start").expect("one");
    let a_won = won == t.lines.0;
    let (win, lose, win_phone, lose_phone) = if a_won {
        (ra, rb, HER, OTHER)
    } else {
        (rb, ra, OTHER, HER)
    };
    let lose_contact = if a_won { t.contacts.1 } else { t.contacts.0 };
    assert!(win.contains("<Dial") && win.contains(win_phone));
    assert!(!lose.contains("<Dial") && !lose.contains(lose_phone));
    assert_eq!(reads(&mut db, lose_contact).await, 0, "no losing-line read");
    let sql = "SELECT count(*) FROM calls.call_start WHERE parent_sid = $1";
    assert_eq!(rows(&mut db, sql, &id).await, 1);
    let replay = turn(&v, call, "", None).await;
    assert!(replay.contains(win_phone) && !replay.contains(lose_phone));
    if a_won {
        close(&mut db, t.job_a).await;
        let closed = turn(&v, call, "", None).await;
        assert!(closed.contains("<Hangup") && !closed.contains("<Dial"));
    }
    assert_eq!(reads(&mut db, lose_contact).await, 0);
    assert_eq!(
        call_start(&mut db, &id).await.expect("start").map(|s| s.0),
        Some(won)
    );
}

/// TD-CALL-14, N08: a vault read failing before the dial stores no start and keeps no lock; the
/// retry dials A once, and a later replay keeps the first start's time; B is never read.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_14_failure_before_dial_then_retry(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let t = two(&mut db).await;
    let id = sid(11);
    let fields = [
        ("CallSid", id.as_str()),
        ("From", STRANGER),
        ("To", NUMBER),
        ("StirVerstat", PASSED_A),
        ("Digits", t.pins.0.as_str()),
    ];
    let (_, failed) = post(&hooks_with(&pool, at(), 0x75), "?try=1", &fields, TOKEN).await;
    assert!(!failed.contains("<Dial"));
    assert_eq!(call_start(&mut db, &id).await.expect("start"), None);
    let call = (id.as_str(), STRANGER, PASSED_A);
    let retry = turn(&hooks(&pool), call, "?try=1", Some(&t.pins.0)).await;
    assert!(retry.contains("<Dial") && retry.contains(HER));
    let later = hooks_with(&pool, "2026-11-02T18:00:00Z".parse().expect("at"), 0x73);
    let replay = turn(&later, call, "", None).await;
    assert!(replay.contains("<Dial") && replay.contains(HER) && !replay.contains(OTHER));
    let start = call_start(&mut db, &id).await.expect("start");
    assert_eq!(start, Some((t.lines.0, at())));
    assert_eq!(reads(&mut db, t.contacts.1).await, 0);
}

/// Holds the parent lock of `sid` on `gate`, as another turn of the call would.
async fn hold_parent(gate: &mut PgConnection, sid: &str) {
    sqlx::query("SELECT pg_advisory_lock(hashtextextended('calls.call_start:' || $1, 0))")
        .bind(sid)
        .execute(&mut *gate)
        .await
        .expect("lock");
}

/// Whether `probe` can take, and then gives back, the parent lock of `sid`.
async fn parent_free(probe: &mut PgConnection, sid: &str) -> bool {
    let free: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_lock(hashtextextended('calls.call_start:' || $1, 0))",
    )
    .bind(sid)
    .fetch_one(&mut *probe)
    .await
    .expect("try");
    if free {
        sqlx::query("SELECT pg_advisory_unlock(hashtextextended('calls.call_start:' || $1, 0))")
            .bind(sid)
            .execute(&mut *probe)
            .await
            .expect("unlock");
    }
    free
}

/// TD-CALL-14, D-6377: while another session holds the parent lock past the 2 s bound, a valid
/// PIN turn fails closed to the hang-up within the bound: no contact read, no Dial, no start and
/// no counted try; once the lock is free the same turn dials A (the nearest wrong input).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_14_held_parent_lock_hangs_up_bounded(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let t = two(&mut db).await;
    let v = hooks(&pool);
    let id = sid(12);
    let call = (id.as_str(), STRANGER, PASSED_A);
    let mut gate = pool.acquire().await.expect("gate");
    hold_parent(&mut gate, &id).await;
    let bound = std::time::Duration::from_secs(10);
    let held = tokio::time::timeout(bound, turn(&v, call, "?try=1", Some(&t.pins.0))).await;
    let held = held.expect("the wait on a held parent lock is bounded");
    assert!(held.contains("<Hangup") && !held.contains("<Dial"));
    assert_eq!(reads(&mut db, t.contacts.0).await, 0, "no contact read");
    assert_eq!(reads(&mut db, t.contacts.1).await, 0, "no contact read");
    assert_eq!(call_start(&mut db, &id).await.expect("start"), None);
    assert_eq!(tries_and_alerts(&mut db).await, (0, 0), "no counted try");
    assert!(
        !parent_free(&mut db, &id).await,
        "the holder keeps its lock"
    );
    release_after(&mut gate, &id, 0).await;
    let freed = turn(&v, call, "?try=1", Some(&t.pins.0)).await;
    assert!(freed.contains("<Dial") && freed.contains(HER) && !freed.contains(OTHER));
    assert_eq!(reads(&mut db, t.contacts.1).await, 0);
}

/// TD-CALL-14, D-6377: a turn future dropped (request timeout, Twilio hang-up) while it holds
/// the parent lock, blocked on its start insert, leaves no pooled connection holding the lock:
/// the lock comes free and a replay of the same parent CallSid through the real route dials.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_14_dropped_turn_frees_the_parent_lock(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let business = business(&mut db).await;
    let (_, a, _) = line(&mut db, business, HER).await;
    let v = hooks(&pool);
    let id = sid(13);
    let mut gate = pool.begin().await.expect("gate");
    sqlx::query("LOCK TABLE calls.call_start IN EXCLUSIVE MODE")
        .execute(&mut *gate)
        .await
        .expect("block the start insert");
    let (v2, id2) = (Arc::clone(&v), id.clone());
    let dropped = tokio::spawn(async move { turn(&v2, (&id2, SHOP, PASSED_A), "", None).await });
    blocked_on_start(&mut db).await;
    assert!(!parent_free(&mut db, &id).await, "the turn holds the lock");
    dropped.abort();
    assert!(dropped.await.expect_err("dropped").is_cancelled());
    gate.rollback().await.expect("unblock");
    let freed = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while !parent_free(&mut db, &id).await {
            tokio::task::yield_now().await;
        }
    });
    assert!(
        freed.await.is_ok(),
        "no pooled connection keeps the parent lock"
    );
    let replay = turn(&v, (id.as_str(), SHOP, PASSED_A), "", None).await;
    assert!(replay.contains("<Dial") && replay.contains(HER));
    assert_eq!(
        call_start(&mut db, &id).await.expect("start").map(|s| s.0),
        Some(a)
    );
}

/// D-6377: the voice route's connection guard closes a connection dropped unfinished, so its
/// session lock goes with it, even on a one-connection pool that would hand the same session
/// back; a finished guard returns its connection to the pool (the nearest wrong input).
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_14_unfinished_turn_connection_is_closed(pool: PgPool) {
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("one-connection pool");
    let mut probe = pool.acquire().await.expect("probe");
    let id = sid(14);
    let mut finished = TurnConn::acquire(&one).await.expect("conn");
    let kept: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *finished)
        .await
        .expect("pid");
    finished.finish();
    let mut dropped = TurnConn::acquire(&one).await.expect("conn");
    let again: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *dropped)
        .await
        .expect("pid");
    assert_eq!(
        again, kept,
        "a finished turn's connection goes back to the pool"
    );
    hold_parent(&mut dropped, &id).await;
    assert!(!parent_free(&mut probe, &id).await);
    drop(dropped);
    let freed = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while !parent_free(&mut probe, &id).await {
            tokio::task::yield_now().await;
        }
    });
    assert!(
        freed.await.is_ok(),
        "the dropped turn's session lock is gone"
    );
    let mut next = TurnConn::acquire(&one).await.expect("conn");
    let fresh: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *next)
        .await
        .expect("pid");
    assert_ne!(
        fresh, kept,
        "the unfinished connection was closed, not pooled"
    );
    next.finish();
}

/// Returns once a session waits on the lock of `calls.call_start` (the gate's table lock).
async fn blocked_on_start(db: &mut PgConnection) {
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_locks WHERE locktype = 'relation' AND NOT granted \
             AND relation = 'calls.call_start'::regclass",
        )
        .fetch_one(&mut *db)
        .await
        .expect("locks");
        if waiting >= 1 {
            break;
        }
        tokio::task::yield_now().await;
    }
}

/// TD-CALL-13, N09: a wrong and a missing signed Try each count once; the identical replay
/// answers the same prompt and counts, reads and starts nothing.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_13_wrong_and_missing_tries_count_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let t = two(&mut db).await;
    let v = hooks(&pool);
    for (n, digits) in [(12, Some(t.wrong.as_str())), (13, None)] {
        let id = sid(n);
        let call = (id.as_str(), STRANGER, PASSED_A);
        let (before, _) = tries_and_alerts(&mut db).await;
        let first = turn(&v, call, "?try=1", digits).await;
        assert!(first.contains("?try=2") && !first.contains("<Dial"));
        assert_eq!(
            first.matches("<Gather").count(),
            2,
            "the prompt is said once more"
        );
        assert_eq!(turn(&v, call, "?try=1", digits).await, first);
        assert_eq!(tries_and_alerts(&mut db).await.0, before + 1);
        let sql = "SELECT count(*) FROM calls.pin_call WHERE call_sid = $1";
        assert_eq!(rows(&mut db, sql, &id).await, 1);
        assert_eq!(call_start(&mut db, &id).await.expect("start"), None);
    }
    assert_eq!(reads(&mut db, t.contacts.0).await, 0);
    assert_eq!(reads(&mut db, t.contacts.1).await, 0);
}

/// TD-CALL-13, N07/N09: the third counted Try of a call hangs up with one alert, a replay adds
/// none; the sixth of the day hangs up too, and then even the right PIN is refused.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_13_call_and_day_caps_hang_up(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let t = two(&mut db).await;
    let v = hooks(&pool);
    let (one, two_, three) = (sid(14), sid(15), sid(16));
    let c1 = (one.as_str(), STRANGER, PASSED_A);
    for n in ["?try=1", "?try=2"] {
        assert!(turn(&v, c1, n, None).await.contains("<Gather"));
    }
    let end = turn(&v, c1, "?try=3", None).await;
    assert!(end.contains("<Hangup") && !end.contains("<Gather"));
    assert_eq!(tries_and_alerts(&mut db).await, (3, 1));
    assert_eq!(turn(&v, c1, "?try=3", None).await, end);
    assert_eq!(tries_and_alerts(&mut db).await, (3, 1));
    let c2 = (two_.as_str(), STRANGER, PASSED_A);
    turn(&v, c2, "?try=1", Some(&t.wrong)).await;
    turn(&v, c2, "?try=2", None).await;
    let day = turn(&v, c2, "?try=3", Some(&t.wrong)).await;
    assert!(day.contains("<Hangup") && !day.contains("<Gather"));
    assert_eq!(tries_and_alerts(&mut db).await, (6, 2));
    let c3 = (three.as_str(), STRANGER, PASSED_A);
    assert!(!turn(&v, c3, "", None).await.contains("<Gather"));
    let refused = turn(&v, c3, "?try=1", Some(&t.pins.0)).await;
    assert!(refused.contains("<Hangup") && !refused.contains("<Dial"));
    assert_eq!(tries_and_alerts(&mut db).await, (6, 2));
    assert_eq!(reads(&mut db, t.contacts.0).await, 0);
}

/// Two signed Tries of call `n` from `(from, verstat)` (`true`: entered wrong digits, `false`:
/// none); the second's answer, the lines and the route state.
async fn second_try(
    pool: &PgPool,
    (n, from, verstat): (u32, &str, &str),
    (first, second): (bool, bool),
) -> (String, Two, Arc<VoiceHooks>) {
    let mut db = pool.acquire().await.expect("db");
    let t = two(&mut db).await;
    let v = hooks(pool);
    let id = sid(n);
    let call = (id.as_str(), from, verstat);
    let digits = |entered: bool| entered.then_some(t.wrong.as_str());
    let one = turn(&v, call, "?try=1", digits(first)).await;
    assert!(one.contains("?try=2") && !one.contains("Test St"));
    let body = turn(&v, call, "?try=2", digits(second)).await;
    (body, t, v)
}

/// TD-CALL-02, N07: entered wrong digits on the second Try of the paid business's A-attested
/// call read back its last line (B); the confirm connects only when 1 is pressed.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_02_entered_second_try_reads_back_and_confirms(pool: PgPool) {
    let (body, t, v) = second_try(&pool, (20, SHOP, PASSED_A), (true, true)).await;
    assert!(body.contains("Test St") && body.contains("?confirm=2"));
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(reads(&mut db, t.contacts.0).await, 0);
    let id = sid(20);
    let call = (id.as_str(), SHOP, PASSED_A);
    let not = turn(&v, call, "?confirm=2", Some("2")).await;
    assert!(!not.contains("<Dial") && !not.contains(OTHER));
    let pressed = turn(&v, call, "?confirm=2", Some("1")).await;
    assert!(pressed.contains("<Dial") && pressed.contains(OTHER));
    let start = call_start(&mut db, &id).await.expect("start").map(|s| s.0);
    assert_eq!(start, Some(t.lines.1));
}

/// TD-CALL-02, N07 (D-6343 Q3): a missing second Try is counted but never reads back.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_02_missing_second_try_never_reads_back(pool: PgPool) {
    let (missing, t, _) = second_try(&pool, (21, SHOP, PASSED_A), (true, false)).await;
    assert!(missing.contains("?try=3") && !missing.contains("Test St"));
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(reads(&mut db, t.contacts.1).await, 0);
}

/// TD-CALL-02, N07 (D-6343 Q4): a missing first and an entered wrong second Try reads back.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_02_missing_then_wrong_reads_back(pool: PgPool) {
    let (body, ..) = second_try(&pool, (22, SHOP, PASSED_A), (false, true)).await;
    assert!(body.contains("Test St") && body.contains("?confirm=2"));
}

/// TD-CALL-02, N07: a non-A call from the paid business hears nothing back.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_02_non_a_hears_nothing(pool: PgPool) {
    let other = "TN-Validation-Passed-B";
    let (body, ..) = second_try(&pool, (23, SHOP, other), (true, true)).await;
    assert!(!body.contains("Test St") && body.contains("?try=3"));
}

/// TD-CALL-02, N07: an unlinked A-attested caller hears nothing back.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_02_unlinked_hears_nothing(pool: PgPool) {
    let (body, ..) = second_try(&pool, (24, STRANGER, PASSED_A), (true, true)).await;
    assert!(!body.contains("Test St") && body.contains("?try=3"));
}

/// TD-CALL-14, N08: once the call started on A, the stored read-back of B and its signed
/// confirm replay hang up with nothing read or dialed; after A closes, A's PIN no longer
/// connects and a first-turn replay hangs up.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_14_started_call_never_reads_back_or_confirms_b(pool: PgPool) {
    let (body, t, v) = second_try(&pool, (25, SHOP, PASSED_A), (true, true)).await;
    assert!(body.contains("Test St"));
    let mut db = pool.acquire().await.expect("db");
    let id = sid(25);
    let call = (id.as_str(), SHOP, PASSED_A);
    let dial = turn(&v, call, "?try=3", Some(&t.pins.0)).await;
    assert!(dial.contains("<Dial") && dial.contains(HER));
    let read_b = reads(&mut db, t.contacts.1).await;
    let again = turn(&v, call, "?try=2", Some(&t.wrong)).await;
    assert!(again.contains("<Hangup") && !again.contains("Test St"));
    let confirm = turn(&v, call, "?confirm=2", Some("1")).await;
    assert!(!confirm.contains("<Dial") && !confirm.contains(OTHER));
    assert_eq!(reads(&mut db, t.contacts.1).await, read_b);
    close(&mut db, t.job_a).await;
    let closed = turn(&v, call, "?try=3", Some(&t.pins.0)).await;
    assert!(!closed.contains("<Dial") && !closed.contains(OTHER));
    assert!(!turn(&v, call, "", None).await.contains("<Dial"));
    assert_eq!(reads(&mut db, t.contacts.1).await, read_b);
    let start = call_start(&mut db, &id).await.expect("start");
    assert_eq!(start, Some((t.lines.0, at())));
}

/// TD-CALL-14 (CALL-002, PRIV-003, L-2403): a contact read whose audit row cannot be written is a
/// database fault, so the voice route answers 500 with nothing dialed and no start stored; once
/// the audit log works again the same turn dials.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_call_14_a_failed_audit_write_answers_500(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let shop = business(&mut db).await;
    line(&mut db, shop, HER).await;
    let id = sid(51);
    let fields = [
        ("CallSid", id.as_str()),
        ("From", SHOP),
        ("To", NUMBER),
        ("StirVerstat", PASSED_A),
    ];
    let rename = |from: &str, to: &str| format!("ALTER TABLE ops.{from} RENAME TO {to}");
    sqlx::raw_sql(sqlx::AssertSqlSafe(rename("audit_log", "audit_l2403")))
        .execute(&mut *db)
        .await
        .expect("break the audit log");
    let (status, failed) = post(&hooks(&pool), "", &fields, TOKEN).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!failed.contains("<Dial"));
    assert_eq!(call_start(&mut db, &id).await.expect("start"), None);
    sqlx::raw_sql(sqlx::AssertSqlSafe(rename("audit_l2403", "audit_log")))
        .execute(&mut *db)
        .await
        .expect("mend the audit log");
    let answer = turn(&hooks(&pool), (&id, SHOP, PASSED_A), "", None).await;
    assert!(answer.contains("<Dial") && answer.contains(HER));
}
