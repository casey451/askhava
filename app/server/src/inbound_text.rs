//! Takes Twilio's inbound texts and delivery reports, and hands each to the right module.
//!
//! Each delivery is one transaction, and only a database error answers 500, so Twilio sends it
//! again and nothing is half done. The order in `handle` matters: opt-out first, then HELP, then
//! the homeowner's request or the business's reply. An opt-out is read from the raw text, before
//! contact details are removed, so it is never missed. Any other module error raises an alert and
//! queues a retry (`inbound_retry`). Never log a phone, a body or a URL. Tests compile this file on
//! its own, so it may name no `crate::` item.
//! Requirements: AI-003, AI-020, AI-029, BIZ-017, BIZ-032, BIZ-033, CALL-011, CALL-012, CON-008,
//! CON-016, CON-018, CON-031, CON-034, INT-002, INT-004, INT-019, INT-027, INT-038, INT-044,
//! OPS-036, PRIV-001, PRIV-016, SEC-014, SEC-015, SEC-016, SEC-039, SEC-041, TXT-012, TXT-021 to
//! TXT-024, TXT-031, TXT-039, TXT-043, WEB-007, TD-CALL-25.

#[path = "billing_text.rs"]
mod billing_text;

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::routing::post;
use axum::{Extension, Router};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{Delivery, VerifiedWebhook, WebhookVendor, refuse, verify_webhook};
use laftly_businesses::api::{
    BusinessesError, ConsentError, auto_reply_due, phone_standing, phone_stopped, public_names,
};
use laftly_calls::api::{CallsError, link_pin, link_reply, safety_switch};
use laftly_core::api::database_failure;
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
    queue_paused_safety, raise_emergency, receive_inbound, receive_status, reply_to_help,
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
use laftly_quotes::api::{QuotesError, confirmed_businesses};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

/// Where Twilio posts an inbound text (the number's messaging webhook).
pub const INBOUND_PATH: &str = "/webhooks/twilio/sms";
/// Where Twilio posts a sent text's status callback.
pub const STATUS_PATH: &str = "/webhooks/twilio/status";
/// The High alert, and its audit action, for a text a module error stopped.
pub const FAILED_ALERT: &str = "messaging.inbound_text_failed";
/// The HELP reply times until an owner setting holds them: 2 days, 24 hours if urgent.
const HELP_TIMES: (u32, u32) = (2, 24);
/// The sole-word HELP words the reader flags (CON-018).
const HELP_WORDS: [&str; 3] = ["help", "info", "ayuda"];
/// The `core.task` kind that retries a text a module error stopped, payload `{"inbox"}` plus
/// `opt_out_type` and media SIDs when present (TXT-012).
pub const RETRY_KIND: &str = "messaging.inbound_retry";
/// The wait before each of the three tries: 5 minutes, 30 minutes, 2 hours.
pub const RETRY_WAITS: [SignedDuration; 3] = [
    SignedDuration::from_mins(5),
    SignedDuration::from_mins(30),
    SignedDuration::from_hours(2),
];
/// Claims of one try before `core` dead-letters it on a database or provider error.
const RETRY_CLAIMS: i32 = 5;
/// The end of a run its [`Reach`] stopped after the opt-out and HELP steps.
const STOPPED: &str = "reach";

/// What the two routes need. The web process builds one and shares it with the call-status route and
/// the homeowner portal, which use the same vault and secrets, so no second copy can differ.
///
/// Secrets are `SecretString`; no `Debug`, so none can be printed.
pub struct Webhooks {
    /// The app pool.
    pub pool: PgPool,
    /// The injected clock.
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
    /// AI-008 gate.
    pub environment: Environment,
    /// The owner settings `intake` reads (TXT-039, CALL-019).
    pub intake: IntakeSettings,
}

/// The keys and settings the steps after the inbox insert need, borrowed from [`Webhooks`] by the
/// route or built by the retry's handler.
pub struct Ctx<'a> {
    /// The `ID_SECRET` for outbox keys (SEC-018).
    pub id_secret: &'a SecretString,
    /// The vault (PRIV-002).
    pub vault: &'a Vault,
    /// The owner settings `intake` reads.
    pub intake: IntakeSettings,
}

impl Webhooks {
    /// What the steps need, borrowed for one delivery.
    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            id_secret: &self.id_secret,
            vault: &self.vault,
            intake: self.intake,
        }
    }
}

/// One inbound text's fields, from the delivery or, for a retry, from Twilio's copy.
/// `Debug` is not derived: it holds a phone and the body (PRIV-016).
pub struct Fields<'a> {
    /// The sender's number.
    pub from: Option<&'a str>,
    /// The Laftly number she texted.
    pub to: Option<&'a str>,
    /// The raw body; read once by the scrubbing reader and never kept.
    pub body: &'a str,
    /// What the provider's Advanced Opt-Out matched (CON-030).
    pub provider: ProviderKeyword,
}

/// How far a run goes after the opt-out and HELP steps. A retry can run hours after the text came,
/// when an answer would be wrong or would wake someone, so it may have to stop early.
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

/// How a [`rerun`] ended.
#[allow(
    dead_code,
    reason = "only inbound_retry reads it; the test crates that compile this file by #[path] do not"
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
///
/// - [`INBOUND_PATH`]: one text someone sent to a Laftly number, once per MessageSid.
/// - [`STATUS_PATH`]: one delivery report about a text Laftly sent, once per MessageSid and status.
///
/// Both read only a delivery whose signature passed [`verified`]; any other gets a 403 and one log
/// line with the vendor and the reason. Both answer 200 whatever came of it, except 500 when the
/// database failed, so Twilio sends again only then.
pub fn routes(hooks: Arc<Webhooks>) -> Router {
    Router::new()
        .route(INBOUND_PATH, post(inbound))
        .route(STATUS_PATH, post(status))
        .with_state(hooks)
}

/// Why a delivery stopped before the end. The strings are the step's code name and the error's
/// variant name only, never a value (PRIV-016).
enum Halt {
    /// The database failed. The delivery rolls back, inbox row included, and is answered 500, so
    /// Twilio sends it again.
    Database,
    /// A normal end, such as a repeat or an opt-out: committed, 200, logged at info.
    Ends(&'static str),
    /// A module error after the repeat check: committed, 200, logged at warn. The owner gets an
    /// alert and one retry is queued.
    Failed(&'static str, String),
    /// A module error for a sender on the suppression list: alerted, never retried.
    Settled(&'static str, String),
}

/// What each step gives: a value, or why the delivery stops here.
type Step<T> = Result<T, Halt>;

/// What a handled text leaves for after its delivery committed (SEC-015).
#[derive(Clone, Copy)]
enum After {
    /// Nothing more.
    Nothing,
    /// A 911-list first text opened a new request with no open request before (not a START that
    /// resubscribed her). [`count_emergency`] uses its real admission instant.
    CountEmergency(Timestamp),
}

/// `POST` [`INBOUND_PATH`]: the checked text goes to [`text_turn`], with the process's AI client.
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

/// `POST` [`STATUS_PATH`]: the checked report goes to `messaging::api::receive_status`.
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
/// the voice, call-status and safety-call webhooks check theirs with this one copy. A caller must
/// run it before reading any field.
///
/// A delivery Twilio repeats passes again; the MessageSid and status then show it was handled.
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

/// The status code and the one log line for how a delivery ended. Only a database failure is a 500.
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

/// Which of the two routes a delivery came in on.
#[derive(Clone, Copy)]
enum Kind {
    /// A text someone sent.
    Text,
    /// A report about a text Laftly sent.
    Status,
}

/// Runs one delivery in one transaction: committed unless the database failed (TXT-012). So a text
/// Twilio sends again finds nothing half done. The all-numbers emergency count comes after the
/// commit, because it waits on a row every new request shares, and a 911 answer must not.
async fn in_transaction(h: &Webhooks, hook: &VerifiedWebhook, kind: Kind) -> Step<()> {
    let mut conn = h
        .pool
        .acquire()
        .await
        .map_err(database_failure(Halt::Database))?;
    let mut tx = conn
        .begin()
        .await
        .map_err(database_failure(Halt::Database))?;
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
    tx.commit()
        .await
        .map_err(database_failure(Halt::Database))?;
    drop(conn);
    if let Ok(After::CountEmergency(real)) = done {
        count_emergency(h, real).await;
    }
    done.map(|_| ())
}

/// The most [`count_emergency`] may add to an emergency delivery's answer, well inside the
/// 10-second floor of `LAFTLY_REQUEST_TIMEOUT_SECS`, so a flood's pool or `REQUESTS_ALL` row
/// wait never turns the 911 text's 200 into a timeout (INT-002).
const EMERGENCY_COUNT_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);

#[path = "inbound_text/processing.rs"]
mod processing;
#[allow(unused_imports, reason = "route-only tests omit the retry worker")]
pub(crate) use processing::rerun;
#[allow(
    unused_imports,
    reason = "integration tests compile this file as a private module and use only part of its public API"
)]
pub use processing::{answer_words, queue_held, queue_next_try, retry_key, retry_payload};
use processing::{count_emergency, paused_emergency, text};

#[path = "inbound_text/dispatch.rs"]
mod dispatch;
pub(crate) use dispatch::Media;
use dispatch::{Said, intake_steps, is_sid, media, queue_picture, read, screen};

/// Who wrote from `from`: a linked business phone's business, else the homeowner's vault
/// contact. She just wrote, so TXT-009's "written first" holds for any reply. A phone
/// whose staff phone row waits for the owner's approval takes an unknown number's path, so its
/// STOP, LINK or other text never acts for the business; a directory line with no staff phone row
/// stays the business's (CALL-012, BIZ-033).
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
/// for the owner's approval (CALL-012, BIZ-033). Read in the delivery's transaction.
async fn acts_for_business(db: &mut PgConnection, line: Uuid) -> Step<bool> {
    let standing = phone_standing(db, line).await.map_err(|_| Halt::Database)?;
    Ok(standing != Some(false))
}

/// BIZ-032: the reply to a business phone's text that `auto_reply_due` says needs one,
/// queued once per inbound text through the outbox. The route is never waiting for a
/// business's text, so `expected` is false; HELP and opt-outs already ended in [`screen`]. The row's
/// `recipient` is the phone's line ID (`sender_line`), as `business_notices` stores it and
/// `businesses::api::may_text` takes it, so the outbox sender checks CON-019 and reads the number
/// for this row at send time (BIZ-036, TXT-035). The same text, not a command, first opens or joins
/// the business's help request with its scrubbed words (`intake::api::business_help`, OPS-036).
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
    let line = sender_line(db, h.vault, msg.phone)
        .await
        .map_err(outbox_halt)?;
    let Some((business, line)) = line.filter(|(id, _)| *id == msg.contact) else {
        return Err(Halt::Ends("business"));
    };
    let body = billing_text::answer(db, business, line, msg.text).await?;
    let text = NewText {
        template_id: &body.id,
        subject: &[msg.inbox_id],
        recipient: line,
        relation: Relation::Business,
        body: &body.body,
    };
    enqueue(db, h.id_secret, &text).await.map_err(outbox_halt)?;
    Err(Halt::Ends("business_auto_reply"))
}

/// A business phone's "LINK <PIN>" text, handed to `calls::api::link_reply` in the delivery's
/// transaction. Linked or refused, it ends the same way with no auto-reply and no text answer, so
/// the reply tells the sender nothing (CALL-011, CALL-012, CALL-025).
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
/// Two first texts from one new phone race here: the loser's `store_contact` answers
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
/// kept unhandled because an audit row could not be written (PRIV-003).
fn vault_halt(e: VaultError) -> Halt {
    if matches!(e, VaultError::Database | VaultError::Audit) {
        Halt::Database
    } else {
        Halt::Failed("vault", variant(&e))
    }
}

/// A database or audit-row failure in `businesses` is a database error (500, Twilio resends), so
/// a business STOP is never lost before its owner email is queued (BIZ-017).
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

/// An inbound text's delivery with the AI step handed off (`intake::api::handing_off`), then, once
/// the transaction committed, the AI turn (`intake::api::run_ai_turn`) off it, over the process's
/// one AI client from the router's `Extension` (none: the AI-off path, no request made) and the
/// route's environment, with the stored switches read again ([`turn_settings`]). No connection is
/// held while the AI answers; a failed turn is logged (no value) and left to its queued backstop
/// (AI-029, AI-023, AI-008, INT-021).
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

/// The intake settings for the AI turn after the commit, read from the stored switches as
/// [`switched`] reads them inside the delivery, so the step it takes speaks Spanish when the
/// Spanish switch is on and the request is Spanish. A failed read leaves the step to its backstop,
/// which reads the Spanish switch itself (TXT-003, TXT-039, TXT-043, CALL-022).
async fn turn_settings(h: &Webhooks) -> Result<IntakeSettings, Halt> {
    let mut db = h
        .pool
        .acquire()
        .await
        .map_err(database_failure(Halt::Database))?;
    let safety = safety_switch(&mut db).await.map_err(|_| Halt::Database)?;
    let spanish = spanish_switch(&mut db).await.map_err(|_| Halt::Database)?;
    Ok(IntakeSettings {
        safety_call_on: safety.is_on(),
        spanish_conversations_on: spanish.is_on(),
    })
}

/// TXT-012: take the retry admission lock before recording the inbox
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

/// CON-030: the retry payload, with the picture text's media SIDs only when there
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
    /// A retry's media from the inbox row's MessageSid and the task's media SIDs; a bad message SID
    /// or any non-`ME` SID is ignored (INT-044, SEC-041).
    #[allow(
        dead_code,
        reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not"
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

/// INT-023, INT-044: commit both kinds of follow-up with the inbound event.
async fn queue_followups(
    db: &mut PgConnection,
    picture: (&InboundText<'_>, &Media, Timestamp),
    was_open: bool,
    replied: &Reply,
) -> Step<()> {
    if !was_open {
        laftly_intake::api::schedule_callback_check(db, replied, picture.0.phone, picture.2)
            .await
            .map_err(intake_halt)?;
    }
    queue_picture(db, picture).await
}
