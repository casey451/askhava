//! Twilio's inbound-text and status webhooks, routed to the modules (SEC-016, SEC-039, TXT-012,
//! CON-008, CON-018, TXT-031, INT-019; D-861, D-999, D-1216, T241).
//!
//! [`routes`] adds two POST routes, [`INBOUND_PATH`] and [`STATUS_PATH`]. Each takes only a
//! delivery whose `X-Twilio-Signature` passed `adapters::api::verify_webhook` over
//! `LAFTLY_PUBLIC_BASE_URL` plus the route path and query (Twilio signs the full public URL it
//! posted to); any other gets 403 and one log line (vendor and reason only). A checked delivery
//! is answered 200 whatever the outcome, except 500 on a database error, so Twilio retries only
//! then; the whole delivery is one transaction, so a retry finds nothing half done. Any other
//! module error that stops a text is logged at warn with the step and the error's variant name
//! only (D-1311), and raises one High [`FAILED_ALERT`] about its inbox row in the delivery's
//! transaction, the step in the alert's audit row, never a body, phone or error text (D-2207).
//!
//! An inbound text runs, in order and once per MessageSid: `messaging::api::receive_inbound` (a
//! repeat stops here), the sender's lookup (blind index only), `privacy::api::read_inbound_for` (a
//! homeowner's text, scrubbed with her vault name and the names she stated before, AI-003, AI-020,
//! D-1752) or `read_inbound` (a business phone's, empty context; the raw `Body` goes no further),
//! `messaging::api::on_received_read` (an opt-out stops here, CON-008; the opt-out detector runs
//! on the raw `Body` first and only its verdict is passed on, D-6192 TR-01; a homeowner's read that
//! failed on a vault value other than a database or audit error falls back to the empty-context
//! read for this and the HELP step and then stops before `intake`, D-2088),
//! `messaging::api::reply_to_help` (HELP, INFO, AYUDA: the reply is queued, never to a listed
//! number, T803, and nothing else runs; any other text from a listed number stops here, CON-016), then,
//! for a number that is not a linked business phone, `intake::api::receive_raw_reply` (TXT-031,
//! INT-019, D-999) with the raw `Body` as a `SecretString` and the vault, so her answer to the open
//! name-and-address question goes onto her own contact and is never 911-screened when
//! `intake::api::hides_as_address` holds: it reads as an address and states no age under 18
//! (INT-027, INT-002, INT-038, D-146, D-165, D-3704, D-3705, D-7414). A business phone's text goes
//! to no homeowner path: its opt-out also calls `businesses::api::phone_stopped`, and any other
//! text for which `businesses::api::auto_reply_due` holds queues `business_auto_reply` (BIZ-017,
//! BIZ-032, D-1715), except a text that is exactly `LINK` and 4 digits (`calls::api::link_pin`),
//! which goes only to `calls::api::link_reply` and gets no reply whether it linked or not
//! (CALL-011, D-3079, T391). A business text that gets the auto reply also opens or joins the
//! business's help request, and a homeowner's answered HELP records its time for CON-034's check of
//! her next message (`intake::api::business_help`, `note_help`; OPS-036, T151, D-3881). A directory
//! hit counts as the business's only if `businesses::api::phone_standing` is not `Some(false)`: a
//! staff phone waiting for the owner's approval takes an unknown number's path, so its STOP, LINK
//! or other text never acts for the business; `None` (no staff phone row) keeps the business. Read
//! in the delivery's transaction (CALL-012, BIZ-033, D-3081, D-3677, T435; test
//! `tests/integration/tests/phone_approval_routes.rs`, TD-CALL-25). A first text whose new vault
//! contact loses the unique phone index to a concurrent first text from the same phone continues
//! with the winner's contact; if none is found the whole delivery rolls back, inbox row included,
//! so Twilio sends it again (PRIV-001, TXT-012, D-1751). A status callback runs
//! `messaging::api::receive_status`, once per (MessageSid, MessageStatus). While homeowner texting
//! is switched off or her number suspended (`messaging::api::load_lines`), or Casey's `ops`
//! `texting` or `all` pause is on, a homeowner's emergency text first runs
//! `messaging::api::emergency_plan` (TXT-021 to TXT-024, T279, D-2187; an opted-out or listed
//! homeowner's from the opt-out step, with no second critical alert and no call, D-2189):
//! `raise_emergency` raises the critical alert once per message, `ops::api` turns the WEB-007
//! banner on, `queue_paused_safety` asks for the INT-004 email or Casey's call list, and intake's
//! safety call is asked for only where the plan keeps it; intake's own step then runs as usual and
//! nothing here texts. The owner settings' `safety_call_on` is read per message from the stored
//! switch (`calls::api::safety_switch`, T407, CON-031), and `spanish_conversations_on` from
//! `messaging::api::spanish_switch` (T480, TXT-039, TXT-043). Nothing here logs a phone, a body or a URL (PRIV-016). This file is also
//! compiled into `tests/integration/tests/inbound_text_route.rs` with `#[path]`, so it names no
//! `crate::` item.
//!
//! T336 (D-2307, D-3135 to D-3139): a text stopped by `Halt::Failed` also queues one [`RETRY_KIND`]
//! task (payload its inbox row ID, `OptOutType` and media SIDs only, deduped per row) for
//! `inbound_retry`, which reads the body back from Twilio and runs [`rerun`]: the same steps after
//! the inbox insert. A listed sender's failure (`Halt::Settled`) and `BadWebhook` are not retried. Each step is safe to run
//! again: the sender lookup and store are keyed by phone, the reads write audit rows only,
//! `on_received_read` is retried only when it listed nothing (an `Open` or `Resubscribed` repeat
//! writes nothing), the HELP reply, the business auto reply, the paused emergency claim and the
//! safety call are keyed per inbox row, and SEC-014's count and `receive_raw_reply` share one
//! savepoint, so a failed `receive_raw_reply` keeps no count. A 911-list first text that opened a
//! new request is counted in SEC-015's all-numbers limit only after the delivery committed,
//! best-effort and never refused ([`count_emergency`], D-3613); a retry's run ([`rerun`]) does not
//! count it.
//!
//! T299 (AI-029, D-2065): after a text's delivery committed, [`text_turn`] runs its handed-off AI
//! step over the router's one AI client (an `Extension`, not a [`Webhooks`] field; none: AI-off).
//!
//! T675 (INT-044, SEC-041, D-4360, D-5251): a homeowner text with media (`NumMedia`,
//! `MediaUrl<n>`) keeps only the media SIDs of URLs that are exactly Twilio media URLs of its own
//! message ([`media`]; any other is refused and never fetched), marks itself a picture text of
//! her open request (before `receive_raw_reply` when one was open, after it when the text opened
//! it) and queues one `intake.picture_text` task whose payload is the inbox ID and the SIDs. No
//! fetch or provider delete runs in the webhook's transaction; a retry's [`rerun`] takes the
//! media SIDs its task kept (L-0147), and a business phone's media is ignored.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::routing::post;
use axum::{Extension, Router};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{Delivery, VerifiedWebhook, WebhookVendor, refuse, verify_webhook};
use laftly_businesses::api::{
    AUTO_REPLY_TEMPLATE, BusinessesError, ConsentError, auto_reply_due, phone_standing,
    phone_stopped, public_names,
};
use laftly_calls::api::{CallsError, link_pin, link_reply, safety_switch};
use laftly_core::api::{Clock, Environment, NewTask, enqueue as enqueue_task};
use laftly_intake::api::StartResult;
use laftly_intake::api::rules::{
    Check, Inbound, SAFETY_TEMPLATE, Settings as IntakeSettings, check, safety_call_trigger,
    safety_language, wanted_language,
};
use laftly_intake::api::{
    Admission, Handled, IntakeError, LimitError, MAX_PICTURES, RawReply, Reply, SafetyCallAsk,
    SharedAi, TextIn, admit_new_request, answer_opted_out_pick, business_help,
    count_emergency_request, enqueue_safety_call, handing_off, hides_as_address, list_ask,
    name_address_open, note_help, note_picture_text, on_opt_out, on_start, open_request_jobs,
    open_request_language, pause_on_repeat_cancel, queue_picture_text, receive_raw_reply,
    run_ai_turn,
};
use laftly_messaging::api::{
    APP_OPT_OUT_WORDS, Detected, EmergencyFacts, FollowUp, HelpSettings, InboundText, InboxError,
    Language, ModeStateError, NewText, OutboxError, Outcome, PROVIDER_OPT_OUT_WORDS,
    ProviderKeyword, RESUBSCRIBE_WORDS, Relation, SendingNumber, detect_opt_out, emergency_plan,
    enqueue, keyword, listed_by, load_lines, on_received_read, queue_optout_followup,
    queue_paused_safety, raise_emergency, receive_inbound, receive_status, render, reply_to_help,
    sender_line, spanish_switch,
};
use laftly_ops::api::{
    Actor, AuditEntry, BannerBy, Change, NewAlert, OpsError, Severity, Switch, audit, is_paused,
    raise_alert, show_banner,
};
use laftly_picks::api::rules::read_text_pick;
use laftly_privacy::api::{
    CommonWords, Inbound as Read, InboundWords, Known, NameMemory, NewContact, REMOVED,
    ScrubbedText, Vault, VaultError, find_by_phone, read_inbound, read_inbound_for, store_contact,
};
use laftly_quotes::api::{QuotesError, quoted_prices};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

/// Where Twilio posts an inbound text (the number's messaging webhook).
pub const INBOUND_PATH: &str = "/webhooks/twilio/sms";
/// Where Twilio posts a sent text's status callback.
pub const STATUS_PATH: &str = "/webhooks/twilio/status";
/// The High alert, and its audit action, for a text a module error stopped (D-2207).
pub const FAILED_ALERT: &str = "messaging.inbound_text_failed";
/// The HELP reply times until an owner setting holds them: 2 days, 24 hours if urgent (D-887).
const HELP_TIMES: (u32, u32) = (2, 24);
/// The sole-word HELP words the reader flags (CON-018).
const HELP_WORDS: [&str; 3] = ["help", "info", "ayuda"];
/// The `core.task` kind that retries a text a module error stopped, payload `{"inbox"}` plus
/// `opt_out_type` and media SIDs when present (TXT-012, D-801, D-2307).
pub const RETRY_KIND: &str = "messaging.inbound_retry";
/// The wait before each of the three tries: 5 minutes, 30 minutes, 2 hours (D-2307).
pub const RETRY_WAITS: [SignedDuration; 3] = [
    SignedDuration::from_mins(5),
    SignedDuration::from_mins(30),
    SignedDuration::from_hours(2),
];
/// Claims of one try before `core` dead-letters it on a database or provider error.
const RETRY_CLAIMS: i32 = 5;
/// The end of a run its [`Reach`] stopped after the opt-out and HELP steps.
const STOPPED: &str = "reach";

/// What the two routes need. Secrets are `SecretString`; no `Debug`, so none can be printed.
pub struct Webhooks {
    /// The app pool.
    pub pool: PgPool,
    /// The injected clock (D-863).
    pub clock: Arc<dyn Clock>,
    /// `LAFTLY_PUBLIC_BASE_URL`, no trailing slash (`core::api::Settings::public_base_url`).
    pub public_base: String,
    /// The Twilio auth token, the webhook signing secret (SEC-016).
    pub auth_token: SecretString,
    /// The `ID_SECRET` for outbox keys (SEC-018).
    pub id_secret: SecretString,
    /// The vault: phone lookups and the sender directory (PRIV-002).
    pub vault: Vault,
    /// The environment the route runs in (`core::api::Settings::environment`): the AI turn's
    /// AI-008 gate (D-2065, D-2206).
    pub environment: Environment,
    /// The owner settings `intake` reads (TXT-039, CALL-019).
    pub intake: IntakeSettings,
}

/// The keys and settings the steps after the inbox insert need, borrowed from [`Webhooks`] by the
/// route or built by the retry's handler (D-2307).
pub struct Ctx<'a> {
    /// The `ID_SECRET` for outbox keys (SEC-018).
    pub id_secret: &'a SecretString,
    /// The vault (PRIV-002).
    pub vault: &'a Vault,
    /// The owner settings `intake` reads.
    pub intake: IntakeSettings,
}

impl Webhooks {
    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            id_secret: &self.id_secret,
            vault: &self.vault,
            intake: self.intake,
        }
    }
}

/// One inbound text's fields, from the delivery or, for a retry, from Twilio's copy (D-2307).
/// `Debug` is not derived: it holds a phone and the body (PRIV-016).
pub struct Fields<'a> {
    /// The sender's number.
    pub from: Option<&'a str>,
    /// The Laftly number she texted.
    pub to: Option<&'a str>,
    /// The raw body; read once by the scrubbing reader and never kept (D-801).
    pub body: &'a str,
    /// What the provider's Advanced Opt-Out matched (CON-030).
    pub provider: ProviderKeyword,
}

/// How far a run goes after the opt-out and HELP steps (D-2307).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Every step, as the route runs them.
    All,
    /// Opt-out and HELP only (CON-008, CON-018): a stale retry.
    Screen,
    /// Outside quiet hours (QH-001): opt-out and HELP only, except that an emergency text runs
    /// every step, its INT-004 911 text being an any-hour text (QH-004).
    Night,
}

/// How a [`rerun`] ended (D-2307).
#[allow(
    dead_code,
    reason = "only inbound_retry reads it; the test crates that compile this file by #[path] do not (D-3136)"
)]
pub enum Rerun {
    /// The steps ran, or ended normally (a repeat-safe end such as `opted_out`, `help`).
    Done,
    /// Stopped after the opt-out and HELP steps by its [`Reach`].
    Stopped,
    /// A module error: the step's code name and the error's variant name; `retry` is false for a
    /// listed sender (not retried).
    Failed(&'static str, String, bool),
    /// A database error: nothing of this run is kept.
    Database,
}

/// The two POST routes over `hooks`, for `build_router` to merge (SEC-016, SEC-039).
pub fn routes(hooks: Arc<Webhooks>) -> Router {
    Router::new()
        .route(INBOUND_PATH, post(inbound))
        .route(STATUS_PATH, post(status))
        .with_state(hooks)
}

/// Why a delivery stopped before the end: `Database` is answered 500, `Ends` (a normal end, info)
/// and `Failed` (a module error after the duplicate check, warn) 200. `Failed` holds the step and
/// the error's variant name only, never a value (PRIV-016, D-1311).
enum Halt {
    Database,
    Ends(&'static str),
    Failed(&'static str, String),
    /// A module error for a sender on the suppression list: alerted, never retried (D-2307).
    Settled(&'static str, String),
}

type Step<T> = Result<T, Halt>;

/// What a handled text leaves for after its delivery committed (SEC-015, D-3613).
#[derive(Clone, Copy)]
enum After {
    /// Nothing more.
    Nothing,
    /// A 911-list first text opened a new request with no open request before (not a START that
    /// resubscribed her). [`count_emergency`] uses its real admission instant (D-5836).
    CountEmergency(Timestamp),
}

async fn inbound(
    State(h): State<Arc<Webhooks>>,
    ai: Option<Extension<SharedAi>>,
    uri: Uri,
    head: HeaderMap,
    body: Bytes,
) -> StatusCode {
    match verified(&h, &uri, &head, &body) {
        Ok(hook) => answer(text_turn(&h, &hook, ai.map(|Extension(ai)| ai)).await),
        Err(code) => code,
    }
}

async fn status(
    State(h): State<Arc<Webhooks>>,
    uri: Uri,
    head: HeaderMap,
    body: Bytes,
) -> StatusCode {
    match verified(&h, &uri, &head, &body) {
        Ok(hook) => answer(in_transaction(&h, &hook, Kind::Status).await),
        Err(code) => code,
    }
}

/// The delivery checked against the URL Twilio signed: the public base, path and query (SEC-016);
/// the voice, call-status and safety-call webhooks check theirs with this one copy (T517).
pub(crate) fn verified(
    h: &Webhooks,
    uri: &Uri,
    head: &HeaderMap,
    body: &[u8],
) -> Result<VerifiedWebhook, StatusCode> {
    let tail = uri.path_and_query().map_or(uri.path(), |p| p.as_str());
    let url = format!("{}{tail}", h.public_base);
    let pairs: Vec<(&str, &str)> = head
        .iter()
        .filter_map(|(n, v)| v.to_str().ok().map(|v| (n.as_str(), v)))
        .collect();
    let delivery = Delivery {
        url: &url,
        body,
        headers: &pairs,
    };
    let fresh = h.clock.real_now().as_second();
    verify_webhook(WebhookVendor::Twilio, &h.auth_token, delivery, fresh).map_err(|e| {
        StatusCode::from_u16(refuse(WebhookVendor::Twilio, e)).unwrap_or(StatusCode::FORBIDDEN)
    })
}

fn answer(done: Step<()>) -> StatusCode {
    match done {
        Ok(()) => StatusCode::OK,
        Err(Halt::Ends(step)) => {
            tracing::info!(step, "twilio webhook ended");
            StatusCode::OK
        }
        Err(Halt::Failed(step, error) | Halt::Settled(step, error)) => {
            tracing::warn!(
                step,
                error,
                "twilio webhook step failed; the text was not handled"
            );
            StatusCode::OK
        }
        Err(Halt::Database) => {
            tracing::error!("twilio webhook database error");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Status,
}

/// Runs one delivery in one transaction: committed unless the database failed (TXT-012).
async fn in_transaction(h: &Webhooks, hook: &VerifiedWebhook, kind: Kind) -> Step<()> {
    let mut conn = h.pool.acquire().await.map_err(|_| Halt::Database)?;
    let mut tx = conn.begin().await.map_err(|_| Halt::Database)?;
    let now = h.clock.now();
    let done = match kind {
        Kind::Text => text(h, &mut tx, hook, now).await,
        Kind::Status => match receive_status(&mut tx, hook, now).await {
            Ok(_) => Ok(After::Nothing),
            Err(e) => Err(inbox_halt(e)),
        },
    };
    if matches!(done, Err(Halt::Database)) {
        return done.map(|_| ());
    }
    tx.commit().await.map_err(|_| Halt::Database)?;
    drop(conn);
    if let Ok(After::CountEmergency(real)) = done {
        count_emergency(h, real).await;
    }
    done.map(|_| ())
}

/// The most [`count_emergency`] may add to an emergency delivery's answer, well inside the
/// 10-second floor of `LAFTLY_REQUEST_TIMEOUT_SECS`, so a flood's pool or `REQUESTS_ALL` row
/// wait never turns the 911 text's 200 into a timeout (INT-002, D-3615).
const EMERGENCY_COUNT_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);

/// SEC-015, INT-002, INT-004, D-3613, D-3615: counts a 911-list first text's new request in the
/// all-numbers limit after its delivery committed, on its own pool connection, through
/// `intake::api::count_emergency_request`, which raises the High alert past the limit and never
/// refuses, within [`EMERGENCY_COUNT_LIMIT`]. A counter or alert error, or the limit passing
/// (`Timeout`, the count dropped), is logged (its variant only: no phone, no body) and swallowed,
/// so the 911 text, the request and the route's answer are as they were.
async fn count_emergency(h: &Webhooks, now: Timestamp) {
    let counted =
        tokio::time::timeout(EMERGENCY_COUNT_LIMIT, count_emergency_request(&h.pool, now));
    let error = match counted.await {
        Ok(Ok(())) => return,
        Ok(Err(e)) => variant(&e),
        Err(_) => "Timeout".to_owned(),
    };
    tracing::warn!(
        error,
        "emergency request count failed; the emergency was handled"
    );
}

/// The inbound-text steps, in order (TXT-012, PRIV-026, CON-008, CON-018, D-999). A homeowner's
/// text whose contact-aware read failed on a vault value (D-2088) still runs the opt-out and HELP
/// steps on its empty-context read, then stops before `intake` with `Halt::Failed`.
async fn text(
    h: &Webhooks,
    db: &mut PgConnection,
    hook: &VerifiedWebhook,
    now: Timestamp,
) -> Step<After> {
    let inbox_id = receive_locked(h, db, hook, now)
        .await
        .map_err(inbox_halt)?
        .ok_or(Halt::Ends("repeat"))?;
    let fields = Fields {
        from: field(hook, "From"),
        to: field(hook, "To"),
        body: field(hook, "Body").unwrap_or_default(),
        provider: ProviderKeyword::from_opt_out_type(field(hook, "OptOutType")),
    };
    let media = media(hook);
    let at = (inbox_id, now, h.clock.real_now());
    let done = handle(&h.ctx(), db, (&fields, &media), at, Reach::All).await;
    match &done {
        Err(Halt::Failed(step, _)) => {
            failure_alert(db, inbox_id, step).await?;
            queue_retry(db, (inbox_id, fields.provider, &media.sids), now).await?;
        }
        Err(Halt::Settled(step, _)) => failure_alert(db, inbox_id, step).await?,
        _ => {}
    }
    done
}

/// TXT-012, D-801, D-2307: one [`RETRY_KIND`] task for inbox row `inbox_id`, due after the first
/// wait, in the delivery's transaction; its payload is the row ID and the webhook's `OptOutType`
/// code (no body text, D-3172) and its dedupe key [`retry_key`] `(inbox_id, 1)`, so a row is
/// queued once. An insert error is `Halt::Database`.
async fn queue_retry(
    db: &mut PgConnection,
    inbox: (Uuid, ProviderKeyword, &[String]),
    now: Timestamp,
) -> Step<()> {
    queue_try(db, inbox, (1, now + RETRY_WAITS[0]))
        .await
        .map(|_| ())
}

/// CON-030, D-866, D-3172, L-0147: a retry's payload: the inbox row ID, Twilio's `OptOutType`
/// (`STOP` or `START`) and, for a picture text, its media SIDs (see [`retry_payload_with`]).
#[must_use]
pub fn retry_payload(
    inbox_id: Uuid,
    provider: ProviderKeyword,
    media: &[String],
) -> serde_json::Value {
    retry_payload_with(inbox_id, provider, media)
}

/// Queues try `n` of inbox row `inbox_id` at `at`; true when it was new (D-2307).
async fn queue_try(
    db: &mut PgConnection,
    (inbox_id, provider, media): (Uuid, ProviderKeyword, &[String]),
    (n, at): (usize, Timestamp),
) -> Step<bool> {
    let mut task = NewTask::new(RETRY_KIND, retry_payload(inbox_id, provider, media), at);
    task.max_attempts = RETRY_CLAIMS;
    task.dedupe_key = Some(retry_key(inbox_id, n));
    enqueue_task(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| Halt::Database)
}

/// The dedupe key of try `n` (1 to 3) of inbox row `inbox_id`; try 1 is the route's (D-2307).
#[must_use]
pub fn retry_key(inbox_id: Uuid, n: usize) -> String {
    if n == 1 {
        format!("{RETRY_KIND}:{inbox_id}")
    } else {
        format!("{RETRY_KIND}:{inbox_id}:{n}")
    }
}

/// D-2307: after a failed try, queues the next one (try 2 after 30 minutes, try 3 after 2 hours
/// from `now`, its payload as [`retry_payload`]), the first whose dedupe key is free; false when
/// try 3 already exists, so the last failure adds nothing and T325's alert stays the record.
///
/// # Errors
///
/// [`Rerun::Database`] on an insert error.
#[allow(
    dead_code,
    reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not (D-3136)"
)]
pub async fn queue_next_try(
    db: &mut PgConnection,
    inbox: (Uuid, ProviderKeyword, &[String]),
    now: Timestamp,
) -> Result<bool, Rerun> {
    for n in 2..=RETRY_WAITS.len() {
        let queued = queue_try(db, inbox, (n, now + RETRY_WAITS[n - 1])).await;
        match queued {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(_) => return Err(Rerun::Database),
        }
    }
    Ok(false)
}

/// D-2307: queues the night-held run of inbox row `inbox_id` at `until`, the next instant QH-001
/// opens, once per row; false when it was queued before.
///
/// # Errors
///
/// [`Rerun::Database`] on an insert error.
#[allow(
    dead_code,
    reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not (D-3136)"
)]
pub async fn queue_held(
    db: &mut PgConnection,
    (inbox_id, provider, media): (Uuid, ProviderKeyword, &[String]),
    until: Timestamp,
) -> Result<bool, Rerun> {
    let mut task = NewTask::new(RETRY_KIND, retry_payload(inbox_id, provider, media), until);
    task.max_attempts = RETRY_CLAIMS;
    task.dedupe_key = Some(format!("{RETRY_KIND}:{inbox_id}:held"));
    enqueue_task(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| Rerun::Database)
}

/// TXT-012, CON-008, CON-018, D-801, D-2307: the steps after the inbox insert for inbox row
/// `inbox_id`, run again by the retry from Twilio's copy of the body in the caller's transaction;
/// `reach` other than [`Reach::All`] stops after the opt-out and HELP steps. Nothing here stores or
/// logs the body; no alert is raised (T325's stays the record).
#[allow(
    dead_code,
    reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not (D-3136)"
)]
pub(crate) async fn rerun(
    ctx: &Ctx<'_>,
    db: &mut PgConnection,
    fields: &Fields<'_>,
    (inbox_id, now, reach, media): (Uuid, Timestamp, Reach, &Media),
) -> Rerun {
    let at = (inbox_id, now, now);
    match handle(ctx, db, (fields, media), at, reach).await {
        Err(Halt::Ends(STOPPED)) => Rerun::Stopped,
        Ok(_) | Err(Halt::Ends(_)) => Rerun::Done,
        Err(Halt::Failed(step, error)) => Rerun::Failed(step, error, true),
        Err(Halt::Settled(step, error)) => Rerun::Failed(step, error, false),
        Err(Halt::Database) => Rerun::Database,
    }
}

/// TXT-012, D-801, D-1311, D-2207 (fourth audit F25): a text stopped by a module error after the
/// repeat check (`Halt::Failed`) is answered 200, so Twilio never resends it, and its body is not
/// kept; one High [`FAILED_ALERT`] about its inbox row, with one system audit row (subject the
/// alert, field the failed step's code name), lets Casey see it and ask the sender to write again.
/// Both commit in the delivery's transaction; a resend stops at the repeat check and raises none.
/// Neither holds a body, phone, address or error text (PRIV-016, PRIV-028). A write that fails is
/// `Halt::Database`: the delivery rolls back and Twilio resends, so no failure is left unseen.
async fn failure_alert(db: &mut PgConnection, inbox_id: Uuid, step: &'static str) -> Step<()> {
    let alert = NewAlert {
        kind: FAILED_ALERT,
        severity: Severity::High,
        subject: Some(("messaging.inbox", inbox_id)),
    };
    let id = raise_alert(db, &alert).await.map_err(|_| Halt::Database)?;
    let entry = AuditEntry {
        actor: Actor::System,
        action: FAILED_ALERT,
        subject_kind: "ops.alert",
        subject_id: id,
        change: Change::Field(step),
    };
    audit(db, &entry).await.map_err(|_| Halt::Database)?;
    Ok(())
}

/// The steps after the repeat check for inbox row `inbox_id`, in order, with `safety_call_on`
/// read from the stored owner-portal switch for this message ([`switched`]); `now` is business
/// time and `real` the instant the SEC-014 new-request limit counts at (D-5836).
async fn handle(
    ctx: &Ctx<'_>,
    db: &mut PgConnection,
    (fields, media): (&Fields<'_>, &Media),
    (inbox_id, now, real): (Uuid, Timestamp, Timestamp),
    reach: Reach,
) -> Step<After> {
    let (from, to) = match (fields.from, fields.to) {
        (Some(from), Some(to)) => (from, to),
        _ => return Err(Halt::Ends("no_number")),
    };
    let h = &switched(ctx, db).await?;
    let (contact, relation) = sender(db, h.vault, from).await?;
    let raw_opt_out = detect_opt_out(fields.body);
    let (read, unread) = read(h, db, fields.body, (contact, relation)).await?;
    let answer = address_answer(db, (contact, relation), (fields.body, read.text.as_str())).await?;
    let words = answer_words(read.text.as_str(), answer);
    let emergency = matches!(check(words, answer), Check::Match(_));
    let msg = InboundText {
        inbox_id,
        contact,
        relation,
        phone: from,
        text: words,
        provider: fields.provider,
        emergency,
    };
    let resubscribed = screen(h, db, (&msg, raw_opt_out), (to, now)).await?;
    if reach == Reach::Screen || (reach == Reach::Night && !emergency) {
        return Err(Halt::Ends(STOPPED));
    }
    if relation == Relation::Business {
        if let Some(pin) = link_pin(words) {
            return link(h, db, (contact, from), pin, now)
                .await
                .map(|()| After::Nothing);
        }
        return auto_reply(h, db, (&msg, &read.text), now)
            .await
            .map(|()| After::Nothing);
    }
    paused_emergency(h, db, &msg, (to, now), false).await?;
    if let Some(error) = unread {
        return Err(Halt::Failed("vault", error));
    }
    let text = (&msg, &read, fields.body, media);
    intake(h, db, text, (resubscribed, now, real)).await
}

/// CALL-019, CALL-022, CON-031, TXT-024, D-3134 (T407): `ctx` with `safety_call_on` read from the
/// stored owner-portal switch (`calls::api::safety_switch`) for each message, so the consent text
/// carries CALL-022's call sentence and a 911-list message during a suspension asks for the
/// safety call from the moment the switch is on and never before. TXT-039, TXT-043, D-3753
/// (T480): `spanish_conversations_on` is read the same way from `messaging::api::spanish_switch`,
/// so a change is honoured from the next text; the retry runs this through [`rerun`] too. A
/// failed read is `Halt::Database`: the delivery rolls back and Twilio sends it again.
async fn switched<'a>(ctx: &Ctx<'a>, db: &mut PgConnection) -> Step<Ctx<'a>> {
    let on = safety_switch(db).await.map_err(|_| Halt::Database)?.is_on();
    let spanish = spanish_switch(db).await.map_err(|_| Halt::Database)?;
    Ok(Ctx {
        id_secret: ctx.id_secret,
        vault: ctx.vault,
        intake: IntakeSettings {
            safety_call_on: on,
            spanish_conversations_on: spanish.is_on(),
        },
    })
}

/// The scrubbed words every step after the read gets (INT-027, PRIV-001, D-3705): for her answer
/// to the name-and-address question only [`REMOVED`], since the scrubber keeps a first name it
/// has not seen yet; her raw text reaches `take_name_address` alone.
#[must_use]
pub fn answer_words(scrubbed: &str, address_answer: bool) -> &str {
    if address_answer { REMOVED } else { scrubbed }
}

/// INT-002, INT-027, INT-038, D-165, D-3704, D-3705, D-7414: whether a homeowner's text (a
/// [`Said`]) answers her open name-and-address question, so no 911-list screen reads it.
async fn address_answer(db: &mut PgConnection, from: (Uuid, Relation), t: Said<'_>) -> Step<bool> {
    if from.1 != Relation::OpenRequest || !hides_as_address(t.0, t.1) {
        return Ok(false);
    }
    name_address_open(db, from.0).await.map_err(intake_halt)
}

/// TXT-023, INT-004, D-7628: asks for the paused line's 911 follow-up in `safety_language`'s language.
async fn paused_follow_up(
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    now: Timestamp,
) -> Step<()> {
    let stored = open_request_language(db, msg.contact)
        .await
        .map_err(intake_halt)?;
    let language = safety_language(msg.text, None, stored);
    let template = match check(msg.text, false) {
        Check::Match(hazard) => hazard.template(),
        Check::BeepQuestion | Check::Clear => SAFETY_TEMPLATE,
    };
    let text = (template, language);
    queue_paused_safety(db, (msg.contact, msg.inbox_id), text, now)
        .await
        .map_err(mode_halt)
}

/// TXT-021 to TXT-024, INT-004, WEB-007, CALL-019, D-1805, D-2187: a homeowner's emergency text
/// while her line is paused (switched off, suspended, restored and waiting for Casey, or the `ops`
/// `texting` or `all` pause on, which `send_on_line` also obeys; the line's number is the `To` she
/// texted, so a `To` that is no +1 number counts as paused). Once per inbox message
/// (`raise_emergency`'s claim; a resent delivery does nothing more): the critical alert (none for
/// an `opted_out` number, whose alert is optout's), the banner on, the INT-004 email or call-list
/// follow-up, and intake's safety call only when the plan keeps it. An open line or no 911-list
/// match changes nothing here.
async fn paused_emergency(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    (to, now): (&str, Timestamp),
    opted_out: bool,
) -> Step<()> {
    if !msg.emergency || msg.relation == Relation::Business {
        return Ok(());
    }
    let mut line = load_lines(db, (SendingNumber::parse(to).ok(), None))
        .await
        .map_err(mode_halt)?
        .homeowner;
    line.texting_on &= !owner_paused(db).await?;
    let facts = EmergencyFacts {
        matched: true,
        call_trigger: safety_call_trigger(msg.text),
        arrived_at: now,
        has_email: false,
        opted_out,
        safety_switch_on: h.intake.safety_call_on,
    };
    let Some(plan) = emergency_plan(&line, &facts) else {
        return Ok(());
    };
    let pair = (msg.contact, msg.inbox_id);
    let Some(raised) = raise_emergency(db, (&plan, &line), pair)
        .await
        .map_err(ops_halt)?
    else {
        return Ok(());
    };
    if plan.banner_on {
        let cause = BannerBy::System("messaging.inbox", msg.inbox_id);
        show_banner(db, cause, now).await.map_err(ops_halt)?;
    }
    paused_follow_up(db, msg, now).await?;
    let Some(alert) = raised.alert else {
        return Ok(());
    };
    let ask = SafetyCallAsk {
        contact: msg.contact,
        message: msg.inbox_id,
        arrived_at: now,
        alert,
    };
    enqueue_safety_call(db, msg.text, ask, raised.voice_call)
        .await
        .map(|_| ())
        .map_err(intake_halt)
}

/// Whether Casey's `ops` `texting` or `all` pause is on (OPS-003, TXT-021), which closes every
/// line as `send_on_line` does.
async fn owner_paused(db: &mut PgConnection) -> Step<bool> {
    for switch in [Switch::Texting, Switch::All] {
        if is_paused(db, switch).await.map_err(ops_halt)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Hands a homeowner's scrubbed text, and her raw text for the name-and-address answer only, to
/// `intake::api::receive_raw_reply` (TXT-031, INT-019, INT-027, D-999, D-3704).
/// With an open request, a LIST text gets its quoted businesses' public names read now
/// ([`list_names`]); with none, SEC-014's new-request limit is counted first ([`admitted`]),
/// except for a START that just took her number off the opt-out list (`resubscribed`, CON-015)
/// and a 911-list text, which is never refused or counted here, so the INT-002 safety text always
/// runs; a 911-list text that opened her first request is counted toward the all-numbers limit
/// only after the delivery commits ([`count_emergency`], SEC-015, D-3613) (INT-002, INT-003,
/// D-2206, D-3083, D-3087). The count and `receive_raw_reply` share one
/// savepoint, rolled back on a module error, so a text that fails here and is retried is counted
/// once (SEC-014, D-2307).
async fn intake(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    text: (&InboundText<'_>, &Read, &str, &Media),
    at: (bool, Timestamp, Timestamp),
) -> Step<After> {
    let mut savepoint = db.begin().await.map_err(|_| Halt::Database)?;
    let done = intake_steps(h, &mut savepoint, text, at).await;
    match done {
        Err(Halt::Failed(..) | Halt::Settled(..)) => {
            savepoint.rollback().await.map_err(|_| Halt::Database)?
        }
        Err(Halt::Database) => {}
        Ok(_) | Err(Halt::Ends(_)) => savepoint.commit().await.map_err(|_| Halt::Database)?,
    }
    done
}

/// The read of her open request, the count and `receive_raw_reply`, inside [`intake`]'s savepoint.
/// A provider START (`OptOutType=START`) with an open request restarts it with the consent text
/// and ends (CON-001, CON-015): decided from the keyword, not only from `resubscribed`, so a
/// retry of a START whose lift already committed is still never heard as an answer (D-3480).
/// A 911-list text with no open request before, not a resubscribing START, that opened one is
/// [`After::CountEmergency`] (SEC-015, D-3613).
async fn intake_steps(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (msg, read, body, media): (&InboundText<'_>, &Read, &str, &Media),
    (resubscribed, now, real): (bool, Timestamp, Timestamp),
) -> Step<After> {
    let inbound = Inbound {
        words: msg.text,
        opt_out: read.flags.opt_out,
        help: read.flags.help,
        emergency: msg.emergency,
        ai_spanish: None,
    };
    let reply = TextIn {
        inbox_id: msg.inbox_id,
        contact: msg.contact,
        inbound,
        received_at: now,
    };
    if resubscribed || msg.provider == ProviderKeyword::Start {
        let start = on_start(db, h.id_secret, &reply, h.intake).await;
        if start.map_err(intake_halt)? != StartResult::NoRequest {
            return Err(Halt::Ends("start_handled"));
        }
    }
    let open = open_request_jobs(db, msg.contact)
        .await
        .map_err(intake_halt)?;
    let names = match &open {
        Some(jobs) if list_ask(msg.text).is_some() => list_names(db, jobs).await?,
        Some(_) => Vec::new(),
        None if resubscribed || msg.emergency => Vec::new(),
        None => {
            admitted(db, msg.contact, real).await?;
            Vec::new()
        }
    };
    let raw = SecretString::from(body.to_owned());
    let raw = RawReply {
        raw: &raw,
        vault: h.vault,
    };
    let picture = (msg, media, now);
    let heard = (&reply, raw, names.as_slice());
    let replied = picture_reply(h, db, heard, (picture, open.is_some())).await?;
    let first = open.is_none() && msg.emergency && !resubscribed;
    Ok(if first && opened(&replied) {
        After::CountEmergency(real)
    } else {
        After::Nothing
    })
}

/// `receive_raw_reply` with a picture text's marker before it (an open request) or after it (a
/// request the text opened), and its `intake.picture_text` task queued after it (T675, D-5251).
async fn picture_reply(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (reply, raw, names): (&TextIn<'_>, RawReply<'_>, &[(Uuid, String)]),
    (picture, was_open): ((&InboundText<'_>, &Media, Timestamp), bool),
) -> Step<Reply> {
    if was_open {
        mark_picture(db, picture).await?;
    }
    let replied = receive_raw_reply(db, h.id_secret, (reply, raw), (h.intake, names))
        .await
        .map_err(intake_halt)?;
    if !was_open {
        mark_picture(db, picture).await?;
    }
    queue_picture(db, picture).await?;
    Ok(replied)
}

/// A homeowner picture text's Twilio SIDs, from the delivery or a retry payload (INT-044, SEC-041, L-0147, T675).
#[derive(Default)]
pub(crate) struct Media {
    /// The delivery's `MessageSid`.
    message: String,
    /// The media SIDs kept, at most `intake::api::MAX_PICTURES`.
    sids: Vec<String>,
}

/// The `/2010-04-01/Accounts/` prefix of every media URL taken: Twilio's API host only (SEC-041).
const TWILIO_MEDIA: &str = "https://api.twilio.com/2010-04-01/Accounts/";

/// INT-044, SEC-041, D-5251 (T675): the first `NumMedia` `MediaUrl<n>` of a delivery, at most
/// `MAX_PICTURES`, each kept as its media SID only when the URL is exactly a Twilio media URL of
/// this message ([`media_sid`]); any other URL is refused here and never fetched. No URL is kept.
fn media(hook: &VerifiedWebhook) -> Media {
    let message = field(hook, "MessageSid").unwrap_or_default();
    if !(is_sid(message, "MM") || is_sid(message, "SM")) {
        return Media::default();
    }
    let count = field(hook, "NumMedia").and_then(|n| n.trim().parse::<usize>().ok());
    let sids = (0..count.unwrap_or(0).min(MAX_PICTURES))
        .filter_map(|n| field(hook, &format!("MediaUrl{n}")))
        .filter_map(|url| media_sid(url, message))
        .collect();
    Media {
        message: message.to_owned(),
        sids,
    }
}

/// The media SID of `url` when it is `https://api.twilio.com/2010-04-01/Accounts/{AC}/Messages/
/// {message}/Media/{ME}` and nothing else (SEC-041, SEC-032).
fn media_sid(url: &str, message: &str) -> Option<String> {
    let rest = url.strip_prefix(TWILIO_MEDIA)?;
    let (account, rest) = rest.split_once("/Messages/")?;
    let (sent, sid) = rest.split_once("/Media/")?;
    (is_sid(account, "AC") && sent == message && is_sid(sid, "ME")).then(|| sid.to_owned())
}

/// Whether `sid` is a Twilio SID: `prefix` and 32 hex digits.
fn is_sid(sid: &str, prefix: &str) -> bool {
    sid.len() == 34 && sid.starts_with(prefix) && sid.bytes().skip(2).all(|b| b.is_ascii_hexdigit())
}

/// A homeowner's text as `(raw, scrubbed)` for `address_answer` (INT-002, INT-027, INT-038,
/// D-7414): it hides as her name-and-address answer only when `hides_as_address` holds (it reads
/// as an address and states no age under 18), and then later steps get only [`REMOVED`]; a stated
/// age keeps her words for the INT-038 stop.
type Said<'a> = (&'a str, &'a str);

/// INT-044 (T675, D-5251): marks a homeowner picture text in her open request
/// (`intake::api::note_picture_text`), in the delivery's transaction, so its body never moves
/// steps 9 and 10 on; nothing for a text with no media taken.
async fn mark_picture(
    db: &mut PgConnection,
    (msg, media, now): (&InboundText<'_>, &Media, Timestamp),
) -> Step<()> {
    if media.sids.is_empty() {
        return Ok(());
    }
    let marked = note_picture_text(db, msg.contact, msg.inbox_id, now).await;
    marked.map(|_| ()).map_err(intake_halt)
}

/// INT-044 (T675, D-4360): queues the one `intake.picture_text` task of a homeowner picture text
/// in the delivery's transaction (payload: the inbox ID and the Twilio SIDs only); the fetch and
/// the provider delete run in that task, never here.
async fn queue_picture(
    db: &mut PgConnection,
    (msg, media, now): (&InboundText<'_>, &Media, Timestamp),
) -> Step<()> {
    if media.sids.is_empty() {
        return Ok(());
    }
    let sids: Vec<&str> = media.sids.iter().map(String::as_str).collect();
    let queued = queue_picture_text(db, msg.inbox_id, (&media.message, &sids), now).await;
    queued.map(|_| ()).map_err(intake_halt)
}

/// Whether `receive_raw_reply` handled the text in a request (D-3613).
fn opened(replied: &Reply) -> bool {
    matches!(
        replied,
        Reply::Handled(Handled {
            conversation: Some(_),
            ..
        })
    )
}

/// SEC-014, SEC-015, D-1951, D-2206, D-3083: the new-request limit for a homeowner with no open
/// request, keyed by her vault contact (no IP: Twilio posts the text), counted on the delivery's
/// transaction as its last step before `receive_raw_reply`, so a rolled-back delivery counts
/// nothing and nothing waits on the network while the shared hourly row is held. A refused text
/// ends here (200, its inbox row kept, so Twilio's resend is a repeat): it opens nothing and is
/// answered by nothing; its alert (one per window, no body or phone) is `intake`'s. A counter or
/// alert error is a database error, so the delivery rolls back and Twilio resends it. `now` is
/// the route's `real_now()` (a test-control advance never opens a new window; a worker rerun
/// passes its `now()`), D-5836.
async fn admitted(db: &mut PgConnection, contact: Uuid, now: Timestamp) -> Step<()> {
    match admit_new_request(&mut *db, (contact, None), now).await {
        Ok(Admission::Admitted) => Ok(()),
        Ok(Admission::Refused(_)) => Err(Halt::Ends("limited")),
        Err(LimitError::Counter | LimitError::Alert) => Err(Halt::Database),
    }
}

/// TXT-031, PICK-041, D-1310, D-2206, D-3083: the public names, read now through
/// `businesses::api::public_names`, of every business that quoted one of `jobs`, for the LIST
/// reply; a business with no usable name is left out, so `receive_raw_reply` keeps D-1310's
/// fallback.
async fn list_names(db: &mut PgConnection, jobs: &[Uuid]) -> Step<Vec<(Uuid, String)>> {
    let mut quoted: Vec<Uuid> = Vec::new();
    for &job in jobs {
        let prices = quoted_prices(db, job).await.map_err(quotes_halt)?;
        quoted.extend(prices.iter().map(|p| p.business));
    }
    quoted.sort_unstable();
    quoted.dedup();
    public_names(db, &quoted).await.map_err(businesses_halt)
}

/// The opt-out check, then the HELP reply (CON-008, CON-013, CON-016, CON-018): an opt-out ends
/// the text; a listed number's text ends with no HELP reply (T803, D-5280); a
/// HELP text ends after its reply. `to` is the Laftly number Twilio delivered to; the HELP
/// settings are built from it only for a HELP, INFO or AYUDA text (`keyword`), so a bad `To`
/// never stops any other text (D-1311). A text that carries on answers whether it was the
/// provider's START that just took the number off the list (`Outcome::Resubscribed`, D-3087).
/// `raw_opt_out` is the opt-out verdict on her text before the scrub, the only thing of the raw
/// text passed on (`messaging::api::on_received_read`), so a hidden character the scrub drops or
/// her address answer never hides a revocation (CON-010, CON-035, D-6192 TR-01, TR-02).
async fn screen(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (msg, raw_opt_out): (&InboundText<'_>, Option<Detected>),
    (to, now): (&str, Timestamp),
) -> Step<bool> {
    let keys = (h.id_secret, h.vault);
    let outcome = on_received_read(db, keys, (msg, raw_opt_out), now)
        .await
        .map_err(outbox_halt)?;
    let listed = match outcome {
        Outcome::OptedOut { email, .. } => {
            if msg.relation == Relation::Business {
                phone_stopped(db, msg.contact, msg.inbox_id, now)
                    .await
                    .map_err(|e| settled(consent_halt(e)))?;
            } else {
                homeowner_opted_out(db, (h.vault, msg), (email, raw_opt_out), now)
                    .await
                    .map_err(settled)?;
            }
            paused_emergency(h, db, msg, (to, now), true)
                .await
                .map_err(settled)?;
            return Err(Halt::Ends("opted_out"));
        }
        Outcome::Suppressed { .. } => {
            paused_emergency(h, db, msg, (to, now), true)
                .await
                .map_err(settled)?;
            if msg.relation != Relation::Business && keyword(msg.text).is_none() {
                wrote_again(h, db, msg, now).await?;
            }
            true
        }
        Outcome::Resubscribed | Outcome::Open => false,
    };
    help(h, db, msg, (to, listed, now)).await?;
    Ok(outcome == Outcome::Resubscribed)
}

/// A listed homeowner's text that is not HELP (CON-016, CON-013, PICK-030, D-1612, D-4727, D-5670):
/// the wrote-again follow-up (an email or the digest, never a text) is queued for every such text;
/// one with no provider keyword and no 911-list match (the paused-emergency path is the caller's)
/// that reads as "<number> YES" also goes to `intake::api::answer_opted_out_pick`, which may store
/// a pick with channel `page` and queues no text (T741). A module error is `Halt::Settled`
/// (D-2307); the delivery then ends as `suppressed`.
async fn wrote_again(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    now: Timestamp,
) -> Step<()> {
    let language = match wanted_language(msg.text, None) {
        Language::Es if h.intake.spanish_conversations_on => Language::Es,
        _ => Language::En,
    };
    let her = (msg.inbox_id, msg.contact, language);
    queue_optout_followup(db, her, FollowUp::WroteAgain, now)
        .await
        .map_err(|e| settled(outbox_halt(e)))?;
    let plain = msg.provider == ProviderKeyword::None && !msg.emergency;
    if plain && read_text_pick(msg.text).is_some() {
        answer_opted_out_pick(db, msg.contact, msg.text, now)
            .await
            .map_err(|e| settled(intake_halt(e)))?;
    }
    Ok(())
}

/// A homeowner's opt-out (CON-028, CON-029, CON-030, D-1229, D-2629), in the delivery's
/// transaction: with `email` (texting off, suspended or paused, so no text confirmed it) one
/// confirmation follow-up task, in Spanish for a Spanish opt-out (CON-009, read from the raw
/// verdict `raw_opt_out` first, D-6192 TR-01); then
/// `intake::api::on_opt_out`, which pauses her live jobs on a sole CANCEL (withdrawing a waiting
/// pick) and queues `intake.opted_out_live_job` for T330's handler, when this text is the one
/// that listed her (`messaging::api::listed_by`); a text from a number listed earlier (a repeat
/// STOP, or after a portal or safety-call opt-out) goes to `pause_on_repeat_cancel`, which still
/// pauses on a sole CANCEL but queues no second "still open" email (CON-028, CON-029, D-3480).
async fn homeowner_opted_out(
    db: &mut PgConnection,
    (vault, msg): (&Vault, &InboundText<'_>),
    (email, raw_opt_out): (bool, Option<Detected>),
    now: Timestamp,
) -> Step<()> {
    if email {
        let detected = raw_opt_out.or_else(|| detect_opt_out(msg.text));
        let spanish = detected.is_some_and(Detected::spanish);
        let language = if spanish { Language::Es } else { Language::En };
        let her = (msg.inbox_id, msg.contact, language);
        queue_optout_followup(db, her, FollowUp::Confirmation, now)
            .await
            .map_err(outbox_halt)?;
    }
    let first = listed_by(db, vault, msg.phone, msg.inbox_id)
        .await
        .map_err(outbox_halt)?;
    let inbound = Inbound {
        words: msg.text,
        opt_out: true,
        help: false,
        emergency: msg.emergency,
        ai_spanish: None,
    };
    let opt_out = TextIn {
        inbox_id: msg.inbox_id,
        contact: msg.contact,
        inbound,
        received_at: now,
    };
    if first {
        on_opt_out(db, &opt_out).await.map_err(intake_halt)?;
    } else {
        pause_on_repeat_cancel(db, &opt_out)
            .await
            .map_err(intake_halt)?;
    }
    Ok(())
}

/// The HELP reply (CON-018, D-131) and the listed number's end (CON-016); a module error for a
/// listed sender is `Halt::Settled`, never retried (D-2307). A homeowner's answered HELP also has
/// its time recorded by `intake::api::note_help`, so her next message is checked against CON-034
/// first; no help request opens and nothing is sent to the owner yet (OPS-036, D-3881).
async fn help(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    (to, listed, now): (&str, bool, Timestamp),
) -> Step<()> {
    let keep = |e: Halt| if listed { settled(e) } else { e };
    let replied = if keyword(msg.text).is_some() {
        let help = HelpSettings::new(HELP_TIMES, None, (None, to))
            .map_err(|e| keep(Halt::Failed("help_settings", variant(&e))))?;
        reply_to_help(db, h.id_secret, msg, &help)
            .await
            .map_err(|e| keep(outbox_halt(e)))?
    } else {
        None
    };
    if replied.is_some() && msg.relation != Relation::Business {
        note_help(db, msg.contact, now)
            .await
            .map_err(|e| keep(intake_halt(e)))?;
    }
    match (replied, listed) {
        (Some(_), _) => Err(Halt::Ends("help")),
        (None, true) => Err(Halt::Ends("suppressed")),
        (None, false) => Ok(()),
    }
}

/// A module error for a listed sender: alerted, not retried (D-2307).
fn settled(e: Halt) -> Halt {
    match e {
        Halt::Failed(step, error) => Halt::Settled(step, error),
        other => other,
    }
}

/// The reader over the raw text: the sole-word flags and the scrubbed words (PRIV-026, AI-002).
/// A homeowner's text is scrubbed with her vault name and the names she stated in earlier texts,
/// inside this delivery's transaction, so a resent delivery is read and audited again (AI-003,
/// AI-020, D-1752); a business phone's text with an empty context. The emergency flag is
/// `intake`'s own screen of the scrubbed words (INT-002, INT-026).
///
/// A vault database or audit failure is `Halt::Database` (500, the delivery rolls back and Twilio
/// resends). Any other vault error (a value that will not open, a contact not found) falls back to
/// the empty-context read, so an opt-out or HELP still runs (CON-008, CON-018), and returns the
/// error's variant name so the text stops before `intake` and the AI (AI-003, D-2088).
async fn read(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    raw: &str,
    (contact, relation): (Uuid, Relation),
) -> Step<(Read, Option<String>)> {
    let opt_out: Vec<&str> = PROVIDER_OPT_OUT_WORDS
        .iter()
        .chain(&APP_OPT_OUT_WORDS)
        .copied()
        .collect();
    let words = InboundWords {
        emergency: &[],
        opt_out: &opt_out,
        help: &HELP_WORDS,
        start: &RESUBSCRIBE_WORDS,
    };
    if relation == Relation::Business {
        return Ok((plain_read(raw, &words), None));
    }
    match read_inbound_for(db, h.vault, contact, raw, &words).await {
        Ok(read) => Ok((read, None)),
        Err(e @ (VaultError::Database | VaultError::Audit)) => Err(vault_halt(e)),
        Err(e) => Ok((plain_read(raw, &words), Some(variant(&e)))),
    }
}

/// `raw` read with an empty context: no vault name, no stated names (PRIV-026).
fn plain_read(raw: &str, words: &InboundWords<'_>) -> Read {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    read_inbound(raw, words, &known, &mut NameMemory::default())
}

/// Who wrote from `from`: a linked business phone's business (D-492), else the homeowner's vault
/// contact. She just wrote, so TXT-009's "written first" holds for any reply (D-1308). A phone
/// whose staff phone row waits for the owner's approval takes an unknown number's path, so its
/// STOP, LINK or other text never acts for the business; a directory line with no staff phone row
/// stays the business's (CALL-012, BIZ-033, D-3081, D-3263).
async fn sender(db: &mut PgConnection, vault: &Vault, from: &str) -> Step<(Uuid, Relation)> {
    let business = match sender_line(db, vault, from).await.map_err(outbox_halt)? {
        Some((id, line)) if acts_for_business(db, line).await? => Some(id),
        _ => None,
    };
    match business {
        Some(id) => Ok((id, Relation::Business)),
        None => Ok((homeowner(db, vault, from).await?, Relation::OpenRequest)),
    }
}

/// Whether directory phone `line` may act for its business: not a staff phone row still waiting
/// for the owner's approval (CALL-012, BIZ-033, D-3081). Read in the delivery's transaction.
async fn acts_for_business(db: &mut PgConnection, line: Uuid) -> Step<bool> {
    let standing = phone_standing(db, line).await.map_err(|_| Halt::Database)?;
    Ok(standing != Some(false))
}

/// BIZ-032, D-1715: the reply to a business phone's text that `auto_reply_due` says needs one,
/// queued once per inbound text through the outbox. The route expects no business text yet, so
/// `expected` is false; HELP and opt-outs already ended in [`screen`] (D-2039). The row's
/// `recipient` is the phone's line ID (`sender_line`), as `business_notices` stores it and
/// `businesses::api::may_text` takes it, so the outbox sender checks CON-019 and reads the number
/// for this row at send time (BIZ-036, TXT-035; D-2042 closed by D-4051). The same text, not a command, first opens or joins the business's
/// help request with its scrubbed words (`intake::api::business_help`, OPS-036, D-3881).
async fn auto_reply(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (msg, words): (&InboundText<'_>, &ScrubbedText),
    now: Timestamp,
) -> Step<()> {
    if !auto_reply_due(msg.text, false) {
        return Err(Halt::Ends("business"));
    }
    business_help(db, (msg.inbox_id, msg.contact), words, now)
        .await
        .map_err(intake_halt)?;
    let body = render(AUTO_REPLY_TEMPLATE, Language::En, false, &[])
        .map_err(|e| Halt::Failed("auto_reply", variant(&e)))?;
    let line = sender_line(db, h.vault, msg.phone)
        .await
        .map_err(outbox_halt)?;
    let Some((_, line)) = line else {
        return Err(Halt::Ends("business"));
    };
    let text = NewText {
        template_id: AUTO_REPLY_TEMPLATE,
        subject: &[msg.inbox_id],
        recipient: line,
        relation: Relation::Business,
        body: &body.body,
    };
    enqueue(db, h.id_secret, &text).await.map_err(outbox_halt)?;
    Err(Halt::Ends("business_auto_reply"))
}

/// CALL-011, CALL-012, CALL-025, D-3079: a business phone's "LINK <PIN>" text, handed to
/// `calls::api::link_reply` in the delivery's transaction. Linked or refused, it ends the same way
/// with no auto-reply and no text answer, so the reply tells the sender nothing.
async fn link(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (business, from): (Uuid, &str),
    pin: &str,
    now: Timestamp,
) -> Step<()> {
    let from = SecretString::from(from.to_owned());
    link_reply(db, h.vault, (business, &from), pin, now)
        .await
        .map_err(calls_halt)?;
    Err(Halt::Ends("link"))
}

/// The vault contact of homeowner phone `from`, stored (phone only) on her first text (PRIV-001).
/// Two first texts from one new phone race here (D-1751): the loser's `store_contact` answers
/// `PhoneTaken` after its savepoint rolled back, so the winner's contact is looked up again in
/// this transaction and used; none found is `Halt::Database`, so the delivery, inbox row
/// included, rolls back and Twilio resends it (TXT-012). The unique phone index stays.
async fn homeowner(db: &mut PgConnection, vault: &Vault, from: &str) -> Step<Uuid> {
    if let Some(id) = find_by_phone(db, vault, from).await.map_err(vault_halt)? {
        return Ok(id);
    }
    let new = NewContact {
        name: None,
        phone: Some(SecretString::from(from.to_owned())),
        email: None,
        address: None,
        onsite_contact: None,
    };
    match store_contact(db, vault, &new).await {
        Err(VaultError::PhoneTaken) => find_by_phone(db, vault, from)
            .await
            .map_err(vault_halt)?
            .ok_or(Halt::Database),
        stored => stored.map_err(vault_halt),
    }
}

/// The value of form field `name`, if present and not blank.
fn field<'a>(hook: &'a VerifiedWebhook, name: &str) -> Option<&'a str> {
    let found = hook.params().iter().find(|(n, _)| n == name);
    found
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.trim().is_empty())
}

fn inbox_halt(e: InboxError) -> Halt {
    match e {
        InboxError::Database => Halt::Database,
        InboxError::BadWebhook => Halt::Failed("inbox", variant(&e)),
    }
}

fn outbox_halt(e: OutboxError) -> Halt {
    if matches!(e, OutboxError::Database) {
        Halt::Database
    } else {
        Halt::Failed("messaging", variant(&e))
    }
}

/// A vault database or audit-row failure is a database error (500, Twilio resends), so no text is
/// kept unhandled because an audit row could not be written (PRIV-003, D-2088).
fn vault_halt(e: VaultError) -> Halt {
    if matches!(e, VaultError::Database | VaultError::Audit) {
        Halt::Database
    } else {
        Halt::Failed("vault", variant(&e))
    }
}

/// A database or audit-row failure in `businesses` is a database error (500, Twilio resends), so
/// a business STOP is never lost before its owner email is queued (BIZ-017, D-2039).
fn consent_halt(e: ConsentError) -> Halt {
    if matches!(e, ConsentError::Database | ConsentError::Audit) {
        Halt::Database
    } else {
        Halt::Failed("businesses", variant(&e))
    }
}

fn quotes_halt(e: QuotesError) -> Halt {
    if matches!(e, QuotesError::Database) {
        Halt::Database
    } else {
        Halt::Failed("quotes", variant(&e))
    }
}

/// A database or audit-row failure in the LINK step is a database error (500, Twilio resends).
fn calls_halt(e: CallsError) -> Halt {
    if matches!(e, CallsError::Database | CallsError::Ops) {
        Halt::Database
    } else {
        Halt::Failed("link", variant(&e))
    }
}

fn businesses_halt(e: BusinessesError) -> Halt {
    if matches!(e, BusinessesError::Database) {
        Halt::Database
    } else {
        Halt::Failed("businesses", variant(&e))
    }
}

fn mode_halt(e: ModeStateError) -> Halt {
    if matches!(e, ModeStateError::Database) {
        Halt::Database
    } else {
        Halt::Failed("mode", variant(&e))
    }
}

fn ops_halt(e: OpsError) -> Halt {
    if matches!(e, OpsError::Database) {
        Halt::Database
    } else {
        Halt::Failed("ops", variant(&e))
    }
}

fn intake_halt(e: IntakeError) -> Halt {
    if matches!(e, IntakeError::Database) {
        Halt::Database
    } else {
        Halt::Failed("intake", variant(&e))
    }
}

/// The variant name of error `e` (its `Debug` text up to the first non-name character), so a
/// log line names the error and never a value it may carry (PRIV-016).
fn variant(e: &impl std::fmt::Debug) -> String {
    let text = format!("{e:?}");
    text.chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect()
}

/// AI-029, AI-023, AI-008, INT-021 (T299, D-2065): an inbound text's delivery with the AI step
/// handed off (`intake::api::handing_off`), then, once the transaction committed, the AI turn
/// (`intake::api::run_ai_turn`) off it, over the process's one AI client from the router's
/// `Extension` (none: the AI-off path, no request made) and the route's environment, with the
/// stored switches read again ([`turn_settings`]). No connection is held while the AI answers; a
/// failed turn is logged (no value) and left to its queued backstop.
async fn text_turn(h: &Webhooks, hook: &VerifiedWebhook, ai: Option<SharedAi>) -> Step<()> {
    let (done, hand) = handing_off(in_transaction(h, hook, Kind::Text)).await;
    if let Some(hand) = hand.filter(|_| !matches!(done, Err(Halt::Database))) {
        let ai = (ai.as_deref(), h.environment);
        let failed = match turn_settings(h).await {
            Ok(settings) => run_ai_turn(&h.pool, &h.id_secret, ai, hand, settings)
                .await
                .is_err(),
            Err(_) => true,
        };
        if failed {
            tracing::warn!(
                step = "ai_turn",
                "the AI turn failed; its backstop takes the step"
            );
        }
    }
    done
}

/// TXT-003, TXT-039, TXT-043, CALL-022 (T299, D-7276): the intake settings for the AI turn after
/// the commit, read from the stored switches as [`switched`] reads them inside the delivery, so
/// the step it takes speaks Spanish when the Spanish switch is on and the request is Spanish. A
/// failed read leaves the step to its backstop, which reads the Spanish switch itself.
async fn turn_settings(h: &Webhooks) -> Result<IntakeSettings, Halt> {
    let mut db = h.pool.acquire().await.map_err(|_| Halt::Database)?;
    let safety = safety_switch(&mut db).await.map_err(|_| Halt::Database)?;
    let spanish = spanish_switch(&mut db).await.map_err(|_| Halt::Database)?;
    Ok(IntakeSettings {
        safety_call_on: safety.is_on(),
        spanish_conversations_on: spanish.is_on(),
    })
}

/// TXT-012, L-0142: take the retry admission lock before recording the inbox
/// row and retain it until the entire webhook transaction commits.
async fn receive_locked(
    h: &Webhooks,
    db: &mut PgConnection,
    hook: &VerifiedWebhook,
    now: Timestamp,
) -> Result<Option<Uuid>, InboxError> {
    if let Some(from) = field(hook, "From") {
        laftly_messaging::api::lock_inbound_sender(
            db,
            &h.vault,
            laftly_messaging::api::InboundDelivery::Webhook,
            from,
        )
        .await?;
    }
    receive_inbound(db, hook, now).await
}

/// L-0147, CON-030, D-3172: the retry payload, with the picture text's media SIDs only when there
/// are any, so a text with no media keeps its payload unchanged.
fn retry_payload_with(
    inbox_id: Uuid,
    provider: ProviderKeyword,
    media: &[String],
) -> serde_json::Value {
    let mut payload = match provider {
        ProviderKeyword::OptOut => json!({ "inbox": inbox_id, "opt_out_type": "STOP" }),
        ProviderKeyword::Start => json!({ "inbox": inbox_id, "opt_out_type": "START" }),
        ProviderKeyword::None => json!({ "inbox": inbox_id }),
    };
    if !media.is_empty()
        && let Some(map) = payload.as_object_mut()
    {
        map.insert("media".to_owned(), json!(media));
    }
    payload
}

impl Media {
    /// L-0147, INT-044, SEC-041: a retry's media from the inbox row's MessageSid and the task's
    /// media SIDs; a bad message SID or any non-`ME` SID is ignored.
    #[allow(
        dead_code,
        reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not (D-3136)"
    )]
    pub(crate) fn from_sids(message: String, sids: Vec<String>) -> Self {
        if !(is_sid(&message, "MM") || is_sid(&message, "SM")) {
            return Media::default();
        }
        let sids = sids
            .into_iter()
            .filter(|sid| is_sid(sid, "ME"))
            .take(MAX_PICTURES)
            .collect();
        Media { message, sids }
    }
}
