//! T966 (split from T120, D-6334); TD-PRIV-02, TD-PRIV-13; PRIV-005/006/016/017/019/028;
//! D-3891, D-3892, D-5709, D-5876. Fake data only.
//! Forced panic through assembled router; recording AI transport uses public scrub/gate APIs
//! because the served intake route does not call AI at this stage (D-3844).
use std::sync::{Arc, Mutex, PoisonError};

use askhava_ai::api::{
    AiConfig, Endpoint, Fault, IntakeCall, OpenTrades, Origin, Reply, Transport, read_intake,
};
use askhava_core::api::{Environment, MIGRATOR, Redacted, json_layer, sentry_options};
use askhava_privacy::api::{InboundWords, NewContact, Vault, read_inbound_for, store_contact};
use askhava_server::{RouterParts, build_router};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use secrecy::SecretString;
use sentry::integrations::tracing::ErrorLayer;
use sentry::{Client, Envelope, Hub, SentryFutureExt, Transport as SentryTransport};
use serde_json::{Value, json};
use sqlx::{Connection, PgPool, types::Uuid};
use tower::ServiceExt;
use tracing_subscriber::{Layer as _, filter::LevelFilter, layer::SubscriberExt};

const NAME: &str = "Zelda Canary";
const PHONE: &str = "+19285550199";
const EMAIL: &str = "canary@example.invalid";
const STREET: &str = "12 Test St";
const RAW: &str =
    "Zelda Canary at 12 Test St, canary@example.invalid, +1 928 555 0199: kitchen sink leaks";

/// TD-PRIV-02: fold the digit families accepted by the scrubber and fullwidth ASCII.
fn fold_sentinel(c: char) -> char {
    let base = match c {
        '\u{0660}'..='\u{0669}' => 0x0660,
        '\u{06f0}'..='\u{06f9}' => 0x06f0,
        '\u{0966}'..='\u{096f}' => 0x0966,
        '\u{ff01}'..='\u{ff5e}' => {
            return char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c);
        }
        _ => return c,
    };
    char::from_u32(u32::from(c) - base + u32::from('0')).unwrap_or(c)
}

/// TD-PRIV-02: detect clear spellings without putting contact values into a failure message.
fn clean(text: &str) -> bool {
    let lower = text
        .chars()
        .map(fold_sentinel)
        .collect::<String>()
        .to_lowercase();
    let compact: String = lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    [
        "zelda",
        "canary",
        NAME,
        PHONE,
        EMAIL,
        STREET,
        "12 test st",
        "12+test+st",
        "12%20test%20st",
        "9285550199",
        "555-0199",
        "555 0199",
        "555.0199",
        "5550199",
    ]
    .iter()
    .all(|s| {
        let folded = s.to_lowercase();
        let joined: String = folded
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let hex = |value: &str| {
            value
                .bytes()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        !lower.contains(&folded)
            && !compact.contains(&joined)
            && !lower.contains(&hex(s))
            && !lower.contains(&hex(&folded))
            && !compact.contains(&hex(s))
            && !compact.contains(&hex(&folded))
            && !text.contains(&STANDARD.encode(s))
    })
}

/// Plant each field into the actual captured surface, never into production or its output.
fn surface_controls(text: &str) {
    assert!(!text.is_empty(), "empty capture");
    assert!(clean(text), "sentinel leaked");
    for field in [NAME, PHONE, EMAIL, STREET] {
        let hex = field
            .bytes()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let split = field
            .chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(" | ");
        for planted in [field.to_owned(), hex, STANDARD.encode(field), split] {
            assert!(!clean(&format!("{text}\n{planted}")), "planted leak missed");
        }
    }
    for planted in [
        "٩٢٨-٥٥٥-٠١٩٩",
        "９２８-５５５-０１９９",
        "९२८-५५५-०१९९",
        "928\u{200b}555\u{200b}0199",
        "928\u{2012}555\u{2012}0199",
    ] {
        assert!(
            !clean(&format!("{text}\n{planted}")),
            "planted phone missed"
        );
    }
    assert!(
        clean(&format!("{text}\nkitchen sink leaks")),
        "harmless contrast"
    );
}

/// The detector itself must recognize each fake detail and allow innocent job words.
#[test]
fn td_priv_02_sentinel_detector_controls() {
    for s in [
        NAME,
        PHONE,
        EMAIL,
        STREET,
        RAW,
        "928-555-0199",
        "12%20Test%20St",
        "Zel da",
        "928 | 555 | 0199",
        "12 | Test | St",
    ] {
        assert!(!clean(s), "planted positive missed");
    }
    surface_controls("Kitchen sink leaks");
    assert!(clean("Kitchen sink leaks"));
}

/// In-memory JSON log and Sentry envelope capture, like sentinel_db_logs.rs.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);
impl Sink {
    /// Copies the captured text after the request.
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }
}
impl std::io::Write for Sink {
    /// Captures writer output.
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }
    /// Flushes an in-memory writer.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl SentryTransport for Sink {
    /// Captures the envelope instead of using a network transport.
    fn send_envelope(&self, envelope: Envelope) {
        envelope.to_writer(self.clone()).expect("envelope");
    }
}

/// A test-only handler, holding all four Redacted values; its panic payload also carries the
/// clear fake phone, so logging or forwarding the panic message fails the leak check.
async fn panics() -> &'static str {
    let held = [NAME, PHONE, EMAIL, STREET].map(Redacted::new);
    tracing::info!(contact = ?held, "test contact held");
    panic!("test-only forced panic: {held:?} {PHONE}");
}

/// TD-PRIV-13: caught panic generates a real stub event and JSON log, neither contains contact data.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_priv_13_caught_panic_keeps_contact_out_of_log_and_sentry(pool: PgPool) {
    let (log, envelopes) = (Sink::default(), Sink::default());
    // As production's `sentry::init`: default integrations, including the panic hook.
    let mut options = sentry::apply_defaults(sentry_options(
        "https://fakepublic@example.invalid/1".parse().expect("dsn"),
        Environment::Ci,
    ));
    options.transport = Some(Arc::new(Arc::new(envelopes.clone())));
    let hub = Arc::new(Hub::new(
        Some(Arc::new(Client::with_options(options))),
        Arc::default(),
    ));
    let writer = log.clone();
    let subscriber = tracing_subscriber::registry()
        .with(json_layer(move || writer.clone()))
        .with(ErrorLayer::new().with_filter(LevelFilter::ERROR));
    let _guard = tracing::subscriber::set_default(subscriber);
    let routes = Router::new().route("/__sentinel_panic", get(panics));
    let app = build_router(pool, routes, RouterParts::from((None, None, None, None)));
    let response = app
        .oneshot(
            Request::get("/__sentinel_panic")
                .header(header::HOST, "askhava.test")
                .body(Body::empty())
                .expect("request"),
        )
        .bind_hub(Arc::clone(&hub))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    assert!(bytes.is_empty(), "panic body must be empty");
    assert!(hub.client().expect("client").flush(None));
    assert_panic_captures(&log.text(), &envelopes.text());
}

/// TD-PRIV-13: the panic integration's exception event (its value is the panic message) was sent.
fn has_panic_exception(sent: &str) -> bool {
    sent.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|value| value.pointer("/exception/values").cloned())
        .filter_map(|values| values.as_array().cloned())
        .flatten()
        .any(|exception| {
            exception.pointer("/mechanism/type").and_then(Value::as_str) == Some("panic")
                && exception.get("value").is_some()
        })
}

/// TD-PRIV-13: prove the event, JSON schema and planted leaks on both real captures.
fn assert_panic_captures(logged: &str, sent: &str) {
    assert!(
        logged.contains("a request handler panicked"),
        "missing panic log"
    );
    assert!(
        sent.contains("a request handler panicked"),
        "missing Sentry panic event"
    );
    assert!(
        logged.contains("test contact held"),
        "missing contact log control"
    );
    assert!(logged.contains("[redacted]"), "missing redacted field");
    assert!(
        sent.lines().any(|line| {
            serde_json::from_str::<Value>(line)
                .is_ok_and(|value| value.get("type").and_then(Value::as_str) == Some("event"))
        }),
        "missing Sentry event item"
    );
    assert!(has_panic_exception(sent), "missing Sentry panic exception");
    assert!(clean(logged) && clean(sent), "sentinel leaked");
    surface_controls(logged);
    surface_controls(sent);
    for line in logged.lines() {
        let value: Value = serde_json::from_str(line).expect("one JSON object per log line");
        assert!(value.get("message").is_some() && value.get("level").is_some());
    }
}

/// Recording transport with the valid reply shape used in inbound_scrub_context.rs.
#[derive(Default)]
struct Recording(Mutex<Vec<String>>);
impl Transport for Recording {
    /// Records exactly the outbound AI request and returns a fixed stand-in response.
    async fn post(&self, _: Endpoint, _: &str, _: Uuid, body: &Value) -> Result<Reply, Fault> {
        self.0.lock().expect("recording").push(body.to_string());
        let fields = json!({"trade":"plumbing_repair","trade_confidence":0.9,"job_type":"leak repair",
            "job_type_confidence":0.8,"emergency":false,"urgent":false,"language":"en","major":false,"missing_info":[]});
        Ok(Reply {
            body: json!({"id":"msg_fake120","stop_reason":"end_turn",
            "content":[{"type":"text","text":fields.to_string()}]}),
            request_id: Some("req_fake120".to_owned()),
        })
    }
}

/// Uses a fake key to seal the real sentinel contact; no clear values returned by SQL.
async fn contact(pool: &PgPool) -> (Vault, Uuid) {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava");
    let vault = Vault::new(&key(0x31), &key(0x41), &url).expect("vault");
    let new = NewContact {
        name: Some(SecretString::from(NAME)),
        phone: Some(SecretString::from(PHONE)),
        email: Some(SecretString::from(EMAIL)),
        address: Some(SecretString::from(STREET)),
        onsite_contact: None,
    };
    let mut db = pool.acquire().await.expect("db");
    let id = store_contact(&mut db, &vault, &new).await.expect("contact");
    (vault, id)
}

/// TD-PRIV-02: contact-aware intake scrub feeds the actual gated AI transport, not a hand-built prompt.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_priv_02_ai_request_contains_only_scrubbed_job_words(pool: PgPool) {
    let (vault, id) = contact(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    let words = InboundWords {
        emergency: &[],
        opt_out: &["stop"],
        help: &["help"],
        start: &["start"],
    };
    let mut tx = db.begin().await.expect("tx");
    let read = read_inbound_for(&mut tx, &vault, id, RAW, &words)
        .await
        .expect("scrub");
    tx.rollback().await.expect("rollback");
    assert!(clean(read.text.as_str()), "scrub leaked a detail");
    let open = OpenTrades::new([("plumbing_repair".to_owned(), vec!["Leak repair".to_owned()])]);
    let call = IntakeCall {
        subject: Uuid::from_u128(120),
        origin: Origin::Text,
        text: &read.text,
        open: &open,
    };
    let recording = Recording::default();
    read_intake(
        &mut db,
        &recording,
        &AiConfig::from_pairs([]).expect("config"),
        Environment::Dev,
        &call,
    )
    .await
    .expect("reading");
    let requests = recording.0.lock().expect("recording");
    assert_eq!(
        requests.len(),
        1,
        "the transport must actually be exercised"
    );
    assert!(
        requests[0].contains("kitchen sink leaks"),
        "job words missing"
    );
    assert!(clean(&requests[0]), "AI request leaked contact detail");
    surface_controls(&requests[0]);
}
// The stage-5 served intake router has no AI client seam; the preceding test drives the
// authorized public scrub/gate/transport path separately, as inbound_scrub_context.rs does.
