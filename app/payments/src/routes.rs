//! Receives Stripe's webhook: the main way a paid pick is released.
//! [`STRIPE_WEBHOOK_PATH`] checks the sender's address and then the signature on the raw body,
//! before anything reads the event. An event for another mode or account, or of a type nobody
//! handles, changes nothing, and an event ID already stored is not handled again.
//! A payment goes to [`paid_release`] and then the [`ReleaseSink`]; refunds and disputes go to
//! their own files; a fraud warning becomes a [`FRAUD_WARNING_KIND`] task. A failure on our side
//! answers 500, so Stripe sends the event again; every effect is safe to repeat.
//! An event that lacks a field we need raises [`UNREADABLE_EVENT_ALERT`] for the owner. Nothing is
//! ever released from metadata alone.
//! Requirements: FEE-026, FEE-027, FEE-029, FEE-050, FEE-052, PICK-022, SEC-016, SEC-017, SEC-039,
//! SEC-040, SEC-049, TD-FEE-25, TD-FEE-43, TD-SEC-31.

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{
    AdapterError, AdapterMode, Delivery, PaymentsAdapter, VerifiedWebhook, WebhookVendor,
    check_webhook_source, refuse, verify_webhook,
};
use laftly_core::api::database_failure;
use laftly_core::api::{ClientIpPolicy, Clock, NewTask, enqueue};
use laftly_ops::api::{
    Actor, AuditEntry, Change, NewAlert, Severity, audit_once, raise_alert, raise_alert_once,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

mod inquiry;

use crate::disputes::{DISPUTE_EARLY_ALERT, record_opening};
use crate::ledger::{EntryKind, LedgerEntry, LedgerError, NewEntry, dispute_key, ledger_append};
use crate::models::MoneyEventError;
use crate::refund_stripe::{RefundState, RefundStripe};
use crate::refunds::{FRAUD_WARNING_ALERT, apply_refund_read, refund_canceled, refund_failed};
use crate::release_proof::{
    Releasable, ReleaseError, SUCCEEDED_EVENT, StripeAccount, VerifiedStripeEvent,
    names_own_intent, paid_release,
};

/// The Stripe webhook's path (SEC-039).
///
/// The sender's address must be on our own copy of Stripe's list, or be the stand-in's when the app
/// runs with fakes. The signature is checked on the raw bytes, and one older than 5 minutes is
/// refused, so a captured request can't be sent again later. Either refusal is a 403 with one log
/// line.
pub const STRIPE_WEBHOOK_PATH: &str = "/webhooks/stripe";

/// The `picks` task an early fraud warning enqueues, payload `{"pick": …}`, one per pick (FEE-052);
/// `picks` registers its handler.
pub const FRAUD_WARNING_KIND: &str = "picks.fraud_warning";

/// The audit action and High alert kind of a closed dispute (FEE-027).
pub const DISPUTE_CLOSED_ACTION: &str = "payments.dispute_closed";

const DISPUTE_SUBJECT: &str = "payments.dispute";

/// The subject kind of a pick's alert, as `refunds` and `late` raise it.
const PICK_SUBJECT: &str = "payments.pick_intent";

/// The High alert kind of a handled Stripe event whose object the route cannot read (FEE-027);
/// one per event ID, no subject (the event names no record `payments` holds).
///
/// It is written in the same transaction as the event's own row, so it is raised once. Examples are
/// a dispute with no PaymentIntent, or a payment whose pick ID is missing. The owner handles it by hand,
/// and the nightly reconcile still matches a charge by its PaymentIntent.
pub const UNREADABLE_EVENT_ALERT: &str = "payments.stripe_event_unreadable";

/// The event types the route acts on besides `payment_intent.succeeded`.
///
/// Some events come before we have what they need. A closed dispute we never recorded, or a dispute
/// or fraud warning for a pick whose charge evidence isn't stored yet, answers 500, so Stripe sends
/// it again later. The last two also raise one alert each, however often they come.
///
/// An event about something we don't know answers 200. A refund with no row, or a fraud warning for
/// a payment no pick made, keeps its event row; that fraud warning also alerts the owner. A dispute
/// on a charge no pick made writes nothing.
///
/// Any other type of event is acknowledged and ignored.
const HANDLED: [&str; 8] = [
    "refund.failed",
    "refund.updated",
    "charge.refund.updated",
    "charge.dispute.created",
    "charge.dispute.updated",
    "charge.dispute.funds_withdrawn",
    "charge.dispute.closed",
    "radar.early_fraud_warning.created",
];

/// Where a cleared pick goes: the holder of `server`'s release minter, which mints the proof for
/// the pick's homeowner contact and releases once however often it is called (PICK-022).
pub trait ReleaseSink: Send + Sync + 'static {
    /// Mints and releases for `cleared`.
    ///
    /// # Errors
    /// A [`ReleaseError`] the route answers 500 to, so Stripe sends the event again.
    fn release(&self, cleared: Releasable)
    -> impl Future<Output = Result<(), ReleaseError>> + Send;
}

/// What the route needs: the pool, the Stripe client used for the re-fetch, the webhook signing
/// secret, the configured [`StripeAccount`], the adapter mode and stand-in host for the source
/// rule, the SEC-040 client-address policy, the clock and the release sink (SEC-039, SEC-049).
///
/// What each event does, once its sender, signature, mode and account are checked:
/// - `payment_intent.succeeded` clears the pick with [`paid_release`], and the [`ReleaseSink`]
///   releases it.
/// - A `succeeded` payment for a pick that already ended releases nothing, and is refunded once.
/// - A refund event moves the refund on by its status. A `succeeded` one is read from Stripe again
///   first, because it is the one status Stripe can still take back.
/// - `charge.dispute.created` records the dispute.
/// - `charge.dispute.closed` writes one audit row and one alert. A dispute that was won also gives
///   back its amount and the fee for answering it.
/// - `radar.early_fraud_warning.created` queues a task that `picks` runs.
///
/// The last two store the event in the same transaction as their effect. The others commit their
/// effect first and the event right after. A crash in between means Stripe sends the event again,
/// and each effect is keyed so that it happens once.
///
/// A failure of our database, of Stripe or of the release answers 500, and nothing is stored as
/// done. Everything else answers 200, so Stripe stops sending it.
pub struct StripeWebhook<S, R> {
    /// The app's pool.
    pub pool: PgPool,
    /// The Stripe client the success and a `succeeded` refund are re-fetched with (SEC-049).
    pub stripe: S,
    /// The endpoint's `whsec_…` signing secret.
    pub secret: SecretString,
    /// This process's Stripe mode and account (SEC-036, SEC-039).
    pub account: StripeAccount,
    /// Stand-in, sandbox or live: which source rule applies (SEC-049).
    pub mode: AdapterMode,
    /// The stand-in's host, the only accepted source in stand-in mode.
    pub stand_in_host: IpAddr,
    /// How the client address is read (SEC-040).
    pub client_ip: ClientIpPolicy,
    /// The clock the signature tolerance is measured on.
    pub clock: Arc<dyn Clock>,
    /// Where a cleared pick is minted and released.
    pub sink: R,
}

/// The webhook router; `server` merges it and serves with connect info, so the socket peer is
/// known (SEC-040). No cross-site refusal is layered over it: Stripe sends no `Origin`.
pub fn stripe_webhook_routes<S, R>(hooks: Arc<StripeWebhook<S, R>>) -> Router
where
    S: PaymentsAdapter + Send + Sync + 'static,
    R: ReleaseSink,
{
    Router::new()
        .route(STRIPE_WEBHOOK_PATH, post(receive::<S, R>))
        .with_state(hooks)
}

/// One delivery: source, signature, then the event once by its ID (see the module docs).
async fn receive<S, R>(
    State(h): State<Arc<StripeWebhook<S, R>>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode
where
    S: PaymentsAdapter + Send + Sync + 'static,
    R: ReleaseSink,
{
    let client = h.client_ip.client_ip(&headers, peer.ip());
    if let Err(error) = check_webhook_source(h.mode, client, h.stand_in_host) {
        return rejected(error);
    }
    let pairs: Vec<(&str, &str)> = headers
        .iter()
        .filter_map(|(name, value)| value.to_str().ok().map(|v| (name.as_str(), v)))
        .collect();
    let delivery = Delivery {
        url: STRIPE_WEBHOOK_PATH,
        body: &body,
        headers: &pairs,
    };
    let now = h.clock.now();
    let fresh = h.clock.real_now().as_second();
    let hook = match verify_webhook(WebhookVendor::Stripe, &h.secret, delivery, fresh) {
        Ok(hook) => hook,
        Err(error) => return rejected(error),
    };
    let Some(event) = checked(&h.account, hook.body()) else {
        return StatusCode::OK;
    };
    match seen(&h.pool, &event.id).await {
        Ok(false) => status(&event, dispatch(&h, &hook, &event, now).await),
        Ok(true) => StatusCode::OK,
        Err(_) => status(&event, Acted::Retry),
    }
}

/// The 403 of a refused source or signature, with its one log line (SEC-016).
fn rejected(error: laftly_adapters::api::SignatureError) -> StatusCode {
    StatusCode::from_u16(refuse(WebhookVendor::Stripe, error)).unwrap_or(StatusCode::FORBIDDEN)
}

/// A checked event's ID, type and what it asks for, parsed once (SEC-039).
struct Event {
    id: String,
    kind: String,
    dispatch: Dispatch,
}

/// What an event asks of `payments` (FEE-026, FEE-027, FEE-052, PICK-022).
enum Dispatch {
    Release(Uuid),
    Refund(String, RefundState),
    Dispute(String, String, i64, Option<Timestamp>),
    Inquiry(String, bool),
    DisputeClosed(String, bool),
    FraudWarning(String),
    Unreadable,
}

/// What became of an event: done (its row still to write), done with its row written, about an
/// object `payments` does not know (nothing written), or to be resent.
enum Acted {
    Done,
    Recorded,
    Unknown,
    Retry,
}

#[derive(serde::Deserialize)]
struct Envelope {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    livemode: bool,
    #[serde(default)]
    account: Option<String>,
    // A supported event can still need a High alert when data is
    // absent or malformed. Only a named object field may supply its payload.
    // Accepting a positional sequence here would let an array's first item
    // stand in for that field.
    #[serde(default)]
    data: Value,
}

/// The event, when it is of this process's mode and account, has a well-formed `evt_…` ID and is
/// of a type `payments` acts on (SEC-017, SEC-039); `None` is acknowledged with nothing changed.
fn checked(account: &StripeAccount, body: &[u8]) -> Option<Event> {
    let e: Envelope = serde_json::from_slice(body).ok()?;
    let ours = e.livemode == account.live;
    let same_account = e.account.as_ref().is_none_or(|a| *a == account.account);
    let well_formed = e.id.strip_prefix("evt_").is_some_and(|rest| {
        (1..=200).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_alphanumeric())
    });
    if !(ours && same_account && well_formed) {
        return None;
    }
    let dispatch = dispatch_of(&e.kind, e.data.get("object").unwrap_or(&Value::Null))?;
    Some(Event {
        id: e.id,
        kind: e.kind,
        dispatch,
    })
}

/// The string at `pointer` in the event's object.
fn text(object: &Value, pointer: &str) -> Option<String> {
    object.pointer(pointer)?.as_str().map(str::to_owned)
}

/// What the event type and object ask for (FEE-026, FEE-027, FEE-052); a handled type
/// whose object cannot be read is [`Dispatch::Unreadable`], never dropped. A success whose
/// `metadata.pick_id` is missing or not a UUID is unreadable too: recorded and alerted, nothing
/// released from it (SEC-017, PICK-022).
fn dispatch_of(kind: &str, object: &Value) -> Option<Dispatch> {
    if kind == SUCCEEDED_EVENT {
        return Some(pick_of(object).map_or(Dispatch::Unreadable, Dispatch::Release));
    }
    if !HANDLED.contains(&kind) {
        return None;
    }
    Some(read_object(kind, object).unwrap_or(Dispatch::Unreadable))
}

/// The handled event's object read into its [`Dispatch`]; `None` when a needed field is missing.
fn read_object(kind: &str, object: &Value) -> Option<Dispatch> {
    let id = text(object, "/id");
    match kind {
        "refund.failed" => Some(Dispatch::Refund(id?, RefundState::Failed)),
        "refund.updated" | "charge.refund.updated" => {
            let state = RefundState::parse(object.get("status")?.as_str()?)?;
            Some(Dispatch::Refund(id?, state))
        }
        "charge.dispute.created" | "charge.dispute.updated" | "charge.dispute.funds_withdrawn" => {
            match object.get("status").and_then(Value::as_str) {
                Some("warning_needs_response" | "warning_under_review") => {
                    id?;
                    return Some(Dispatch::Inquiry(text(object, "/payment_intent")?, false));
                }
                Some("warning_closed") => {
                    id?;
                    return Some(Dispatch::Inquiry(text(object, "/payment_intent")?, true));
                }
                Some("needs_response" | "under_review" | "won" | "lost") => {}
                None if kind == "charge.dispute.created" && object.get("status").is_none() => {}
                _ => return None,
            }
            let amount = object.get("amount")?.as_i64()?;
            let due = object
                .pointer("/evidence_details/due_by")
                .and_then(Value::as_i64)
                .filter(|n| *n > 0)
                .and_then(|n| Timestamp::from_second(n).ok());
            let intent = text(object, "/payment_intent")?;
            Some(Dispatch::Dispute(id?, intent, amount, due))
        }
        "charge.dispute.closed" => {
            if text(object, "/status").as_deref() == Some("warning_closed") {
                id?;
                return Some(Dispatch::Inquiry(text(object, "/payment_intent")?, true));
            }
            let won = text(object, "/status").as_deref() == Some("won");
            Some(Dispatch::DisputeClosed(id?, won))
        }
        "radar.early_fraud_warning.created" => {
            text(object, "/payment_intent").map(Dispatch::FraudWarning)
        }
        _ => None,
    }
}

/// The pick a checked success's PaymentIntent names in `metadata[pick_id]`; [`paid_release`]
/// then holds it to that pick's stored PaymentIntent and the re-fetched metadata (SEC-039).
fn pick_of(object: &Value) -> Option<Uuid> {
    Uuid::parse_str(&text(object, "/metadata/pick_id")?).ok()
}

/// Runs the event's effect once (SEC-017; see the module docs).
async fn dispatch<S, R>(
    h: &StripeWebhook<S, R>,
    hook: &VerifiedWebhook,
    event: &Event,
    now: Timestamp,
) -> Acted
where
    S: PaymentsAdapter + Send + Sync + 'static,
    R: ReleaseSink,
{
    let acted = match &event.dispatch {
        Dispatch::Release(pick) => release(h, hook, *pick, now).await,
        Dispatch::Refund(refund, state) => refund_event(h, refund, *state, now).await,
        Dispatch::Dispute(dispute, intent, amount_cents, due_at) => {
            let fields = (dispute.as_str(), intent.as_str(), *amount_cents);
            let due = due_at.filter(|due| *due > now);
            match record_opening(&h.pool, fields, due, now).await {
                Err(MoneyEventError::NoEvidence(pick)) => early_dispute(&h.pool, pick).await,
                recorded => money(recorded),
            }
        }
        Dispatch::Inquiry(..)
        | Dispatch::DisputeClosed(..)
        | Dispatch::FraudWarning(_)
        | Dispatch::Unreadable => {
            return in_event_tx(&h.pool, event, now)
                .await
                .unwrap_or(Acted::Retry);
        }
    };
    if !matches!(acted, Acted::Done) {
        return acted;
    }
    let written = async {
        let mut conn = h.pool.acquire().await?;
        insert_event(&mut conn, event, now).await
    };
    written.await.map_or(Acted::Retry, |_| Acted::Recorded)
}

/// The 200 or 500 for what became of the event, with one log line when it is resent (R5).
fn status(event: &Event, acted: Acted) -> StatusCode {
    if matches!(acted, Acted::Retry) {
        tracing::warn!(event_type = %event.kind, "stripe event not finished; Stripe resends");
        return StatusCode::INTERNAL_SERVER_ERROR;
    }
    StatusCode::OK
}

/// The High alert kind of a success [`paid_release`] refused for a reason the owner must see: money
/// may have moved with no release (SEC-049). One kind per reason, so `raise_alert_once` keeps one
/// open alert per pick and reason.
fn refused_alert(refused: &ReleaseError) -> Option<&'static str> {
    match refused {
        ReleaseError::WrongAmount => Some("payments.success_refused_wrong_amount"),
        ReleaseError::WrongPick => Some("payments.success_refused_wrong_pick"),
        ReleaseError::NotPaid => Some("payments.success_refused_not_paid"),
        ReleaseError::WrongIntent => Some("payments.success_refused_wrong_intent"),
        _ => None,
    }
}

/// Hands back `refused`, first raising its one High alert (the pick's ID and the reason only) when
/// the event names the pick's own stored PaymentIntent; a success naming another intent, or a pick
/// with none, raises nothing. A failed read or alert write is `Database`, so Stripe resends
/// (PICK-022, SEC-049).
async fn alerted(
    pool: &PgPool,
    event: &VerifiedStripeEvent,
    pick: Uuid,
    refused: ReleaseError,
) -> Result<(), ReleaseError> {
    if let Some(kind) = refused_alert(&refused)
        && names_own_intent(pool, event, pick).await?
    {
        let mut conn = pool
            .acquire()
            .await
            .map_err(database_failure(ReleaseError::Database))?;
        raise_alert_once(&mut conn, kind, Severity::High, (PICK_SUBJECT, pick))
            .await
            .map_err(|_| ReleaseError::Database)?;
    }
    Err(refused)
}

/// PICK-022, SEC-049: retry all sink failures. Only proof refusals go through [`alerted`].
async fn release<S, R>(
    h: &StripeWebhook<S, R>,
    hook: &VerifiedWebhook,
    pick: Uuid,
    now: Timestamp,
) -> Acted
where
    S: PaymentsAdapter + Send + Sync + 'static,
    R: ReleaseSink,
{
    let Ok(event) = VerifiedStripeEvent::from_webhook(hook) else {
        return Acted::Unknown;
    };
    let refused = match paid_release(&h.pool, &h.stripe, &h.account, &event, pick, now).await {
        Ok(cleared) => {
            let result = h.sink.release(cleared).await;
            return result.map_or(Acted::Retry, |()| Acted::Done);
        }
        Err(refused) => refused,
    };
    match alerted(&h.pool, &event, pick, refused).await {
        Ok(()) => Acted::Done,
        Err(ReleaseError::Stripe | ReleaseError::Database) => Acted::Retry,
        Err(other) => {
            tracing::info!(reason = %other, "stripe event cleared nothing");
            Acted::Done
        }
    }
}

/// FEE-026: a refund event by its status; a `succeeded` one is re-read through the adapter
/// first and Stripe's present state applied, so a late `succeeded` never undoes a `failed`. A
/// refund Stripe does not know, or answers unreadably, is unknown; an unreachable Stripe resends.
/// A re-read still `succeeded` goes to `refund_succeeded` as the `Refund` read, so
/// its amount and currency are checked (and alerted) as on the request path.
async fn refund_event<S, R>(
    h: &StripeWebhook<S, R>,
    refund: &str,
    state: RefundState,
    now: Timestamp,
) -> Acted
where
    S: PaymentsAdapter + Send + Sync + 'static,
{
    if state == RefundState::Succeeded {
        return match h.stripe.fetch_refund(refund).await {
            // Keep the PaymentIntent even if Stripe has since failed or canceled
            // the refund. A reversal needs the same check as a success.
            Ok(read) => money(apply_refund_read(&h.pool, &read, now).await),
            Err(
                AdapterError::Vendor { status: 404, .. }
                | AdapterError::InvalidId
                | AdapterError::Decode,
            ) => Acted::Unknown,
            Err(_) => Acted::Retry,
        };
    }

    // A failed or canceled event already names the refund to end.
    // These events do not need a second call to Stripe.
    let pool = &h.pool;
    money(match state {
        RefundState::Failed => refund_failed(pool, refund, now).await,
        RefundState::Canceled => refund_canceled(pool, refund, now).await,
        RefundState::Succeeded | RefundState::Pending | RefundState::RequiresAction => Ok(false),
    })
}

/// A money handler's answer: an unknown charge changes nothing, any other error is resent.
fn money(result: Result<bool, MoneyEventError>) -> Acted {
    match result {
        Ok(_) => Acted::Done,
        Err(MoneyEventError::UnknownCharge) => Acted::Unknown,
        Err(_) => Acted::Retry,
    }
}

/// What an effect run in the event row's transaction found.
enum Found {
    /// Done: commit the row and the effect.
    Yes,
    /// About nothing `payments` holds: roll back, answer 200.
    Unknown,
    /// Not yet recorded: roll back, answer 500 so Stripe resends.
    NotYet,
    /// A fraud warning on this pick before its evidence row: roll back, alert once, answer 500.
    NoEvidence(Uuid),
}

/// A closed dispute, an early fraud warning or an unreadable event: the event row and its effect
/// in one transaction; a repeat rolls back and changes nothing (SEC-017). A closed dispute
/// not yet recorded rolls back and is resent; so is a fraud warning whose pick has no
/// evidence row yet, after one alert for the pick in its own transaction (FEE-052).
async fn in_event_tx(pool: &PgPool, event: &Event, now: Timestamp) -> Result<Acted, OpsOrDb> {
    let mut tx = pool.begin().await?;
    if !insert_event(&mut tx, event, now).await? {
        return Ok(Acted::Recorded);
    }
    let found = match &event.dispatch {
        Dispatch::Inquiry(intent, closed) => inquiry::record(&mut tx, intent, *closed).await?,
        Dispatch::DisputeClosed(dispute, won) => dispute_closed(&mut tx, dispute, *won).await?,
        Dispatch::FraudWarning(intent) => fraud_warning(&mut tx, intent, now).await?,
        Dispatch::Unreadable => unreadable(&mut tx, &event.kind).await?,
        Dispatch::Release(_) | Dispatch::Refund(..) | Dispatch::Dispute(..) => Found::Unknown,
    };
    match found {
        Found::Yes => {
            tx.commit().await?;
            Ok(Acted::Recorded)
        }
        Found::Unknown => Ok(Acted::Unknown),
        Found::NotYet => Ok(Acted::Retry),
        Found::NoEvidence(pick) => {
            tx.rollback().await?;
            no_evidence_alert(pool, pick).await?;
            Ok(Acted::Retry)
        }
    }
}

/// FEE-052: one High [`FRAUD_WARNING_ALERT`] for `pick`, raised in its own short
/// transaction only when no unresolved one with the pick as subject is open (checked in that
/// transaction under `ops`' advisory lock), so Stripe's resends raise nothing new.
async fn no_evidence_alert(pool: &PgPool, pick: Uuid) -> Result<(), OpsOrDb> {
    let mut conn = pool.acquire().await?;
    let subject = (PICK_SUBJECT, pick);
    raise_alert_once(&mut conn, FRAUD_WARNING_ALERT, Severity::High, subject).await?;
    Ok(())
}

/// FEE-027: a dispute on a pick whose evidence row is not stored yet raises one
/// High [`DISPUTE_EARLY_ALERT`] for the pick (as [`no_evidence_alert`] does for a fraud warning)
/// and answers 500, so Stripe resends it until the row exists; nothing else is written.
async fn early_dispute(pool: &PgPool, pick: Uuid) -> Acted {
    let alerted = async {
        let mut conn = pool.acquire().await?;
        let subject = (PICK_SUBJECT, pick);
        raise_alert_once(&mut conn, DISPUTE_EARLY_ALERT, Severity::High, subject).await?;
        Ok::<(), OpsOrDb>(())
    };
    if alerted.await.is_err() {
        tracing::warn!("dispute before its evidence row; its alert was not written");
    }
    Acted::Retry
}

/// Any failure of [`in_event_tx`]: the transaction rolls back and Stripe resends.
struct OpsOrDb;

impl From<sqlx::Error> for OpsOrDb {
    fn from(error: sqlx::Error) -> Self {
        laftly_core::api::database_failure(Self)(error)
    }
}

impl From<laftly_ops::api::OpsError> for OpsOrDb {
    fn from(_: laftly_ops::api::OpsError) -> Self {
        Self
    }
}

impl From<LedgerError> for OpsOrDb {
    fn from(_: LedgerError) -> Self {
        Self
    }
}

impl From<laftly_core::api::TaskError> for OpsOrDb {
    fn from(_: laftly_core::api::TaskError) -> Self {
        Self
    }
}

/// Writes the event's row; `false` when its ID is already there (SEC-017).
async fn insert_event(
    conn: &mut PgConnection,
    event: &Event,
    now: Timestamp,
) -> Result<bool, sqlx::Error> {
    let new = sqlx::query_scalar!(
        "INSERT INTO payments.webhook_event (stripe_event_id, event_type, received_at)
         VALUES ($1, $2, $3) ON CONFLICT (stripe_event_id) DO NOTHING RETURNING true AS \"new!\"",
        event.id,
        event.kind,
        now.to_sqlx() as _,
    )
    .fetch_optional(conn)
    .await?;
    Ok(new.is_some())
}

/// Whether the event ID was already handled (SEC-017).
async fn seen(pool: &PgPool, id: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM payments.webhook_event WHERE stripe_event_id = $1) AS \"seen!\"",
        id,
    )
    .fetch_one(pool)
    .await
}

/// FEE-027: one audit row and one High alert per closed dispute `dp_…`, whatever its
/// outcome and however many events report it; a `won` one also gets [`dispute_won`]'s entries,
/// any other status moves no money. An unknown dispute is not yet recorded.
async fn dispute_closed(
    conn: &mut PgConnection,
    dispute: &str,
    won: bool,
) -> Result<Found, OpsOrDb> {
    let id = sqlx::query_scalar!(
        "SELECT id FROM payments.dispute WHERE stripe_dispute_id = $1",
        dispute,
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(id) = id else {
        return Ok(Found::NotYet);
    };
    let entry = AuditEntry {
        actor: Actor::System,
        action: DISPUTE_CLOSED_ACTION,
        subject_kind: DISPUTE_SUBJECT,
        subject_id: id,
        change: Change::Action,
    };
    if audit_once(conn, &entry).await? {
        let alert = NewAlert {
            kind: DISPUTE_CLOSED_ACTION,
            severity: Severity::High,
            subject: Some((DISPUTE_SUBJECT, id)),
        };
        raise_alert(conn, &alert).await?;
    }
    if won {
        dispute_won(conn, dispute).await?;
    }
    Ok(Found::Yes)
}

/// FEE-027, FEE-028, FEE-030, FEE-050: a won dispute's money back, on the event's
/// connection: a `countering-fee-return` equal to the recorded countering fee, only when one was
/// recorded, and a `dispute-reversal` of the disputed amount naming the `dp_…` (Stripe keeps its
/// $15 dispute fee, so that stays a cost). Each has a key derived from the dispute, so a resend or
/// a second `won` event appends nothing.
async fn dispute_won(conn: &mut PgConnection, dispute: &str) -> Result<(), OpsOrDb> {
    let row = sqlx::query!(
        "SELECT d.amount_cents, e.business_id, e.job_id,
                (SELECT l.amount_cents FROM payments.ledger_entry l
                  WHERE l.kind = 'countering-fee' AND l.stripe_id = d.stripe_dispute_id
                  ORDER BY l.seq LIMIT 1) AS countering
           FROM payments.dispute d JOIN payments.charge_evidence e ON e.pick_id = d.pick_id
          WHERE d.stripe_dispute_id = $1",
        dispute,
    )
    .fetch_one(&mut *conn)
    .await?;
    if let Some(cents) = row.countering {
        let key = dispute_key("countering-return", dispute);
        let entry = LedgerEntry::new(NewEntry {
            kind: EntryKind::CounteringFeeReturn,
            business: Some(row.business_id),
            job: Some(row.job_id),
            amount_cents: cents,
            stripe_id: Some(dispute),
            idempotency_key: &key,
        })?;
        ledger_append(conn, &entry).await?;
    }
    let key = dispute_key("dispute-reversal", dispute);
    let (business, job) = (row.business_id, row.job_id);
    let entry = LedgerEntry::dispute_reversal(business, job, row.amount_cents, dispute, &key)?;
    ledger_append(conn, &entry).await?;
    Ok(())
}

/// FEE-027: a handled event the route cannot read is logged and raises one High
/// [`UNREADABLE_EVENT_ALERT`] (once per event ID, by the event row in the same transaction).
async fn unreadable(conn: &mut PgConnection, kind: &str) -> Result<Found, OpsOrDb> {
    tracing::warn!(event_type = %kind, "stripe event lacks a field its handler needs; the owner is alerted");
    let alert = NewAlert {
        kind: UNREADABLE_EVENT_ALERT,
        severity: Severity::High,
        subject: None,
    };
    raise_alert(conn, &alert).await?;
    Ok(Found::Yes)
}

/// FEE-052: enqueues one [`FRAUD_WARNING_KIND`] task for the pick charged
/// through `intent` (its `charge_evidence` row). A pick holding the PaymentIntent with no evidence
/// row yet is [`Found::NoEvidence`]; a PaymentIntent no pick holds raises one High
/// [`FRAUD_WARNING_ALERT`] with no subject and queues nothing. The dedupe key
/// `picks.fraud_warning.<pick>` stays taken for good (`core.task`'s unique `dedupe_key`), so a
/// later task on the pick, such as the hourly re-run, must use another key.
async fn fraud_warning(
    conn: &mut PgConnection,
    intent: &str,
    now: Timestamp,
) -> Result<Found, OpsOrDb> {
    let charged = sqlx::query_scalar!(
        "SELECT pick_id FROM payments.charge_evidence WHERE stripe_intent_id = $1",
        intent,
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(pick) = charged else {
        return unmatched_warning(conn, intent).await;
    };
    let mut task = NewTask::new(FRAUD_WARNING_KIND, json!({"pick": pick}), now);
    task.dedupe_key = Some(format!("{FRAUD_WARNING_KIND}.{pick}"));
    enqueue(conn, &task).await?;
    Ok(Found::Yes)
}

/// FEE-052: a warning with no evidence row: [`Found::NoEvidence`] when a pick holds the
/// PaymentIntent, else one High [`FRAUD_WARNING_ALERT`] with no subject in the event row's
/// transaction (a warning always reaches the owner).
async fn unmatched_warning(conn: &mut PgConnection, intent: &str) -> Result<Found, OpsOrDb> {
    let pick = sqlx::query_scalar!(
        "SELECT pick_id FROM payments.pick_intent WHERE stripe_intent_id = $1",
        intent,
    )
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(pick) = pick {
        return Ok(Found::NoEvidence(pick));
    }
    tracing::warn!("early fraud warning on a charge no pick made; the owner is alerted");
    let alert = NewAlert {
        kind: FRAUD_WARNING_ALERT,
        severity: Severity::High,
        subject: None,
    };
    raise_alert(conn, &alert).await?;
    Ok(Found::Yes)
}

#[cfg(test)]
mod tests {
    //! TD-SEC-31 at the route (SEC-039, SEC-049); the database cases of the release are in
    //! `tests/integration/tests/confirm_and_pay.rs`, those of the dispatch
    //! `tests/integration/tests/stripe_webhook_dispatch.rs` (TD-FEE-43). Fake data only.
    use std::sync::Mutex;

    use axum::body::Body;
    use axum::http::Request;
    use hmac::{Hmac, KeyInit, Mac};
    use laftly_adapters::api::StripePayments;
    use laftly_core::api::ManualClock;
    use sha2::Sha256;
    use tower::ServiceExt;

    use super::*;

    const SECRET: &str = "whsec_fake_signing_secret_for_tests";
    const STAND_IN: [u8; 4] = [127, 0, 0, 1];

    #[derive(Default)]
    struct Recorded(Mutex<Vec<Uuid>>);

    impl ReleaseSink for Arc<Recorded> {
        async fn release(&self, cleared: Releasable) -> Result<(), ReleaseError> {
            self.0
                .lock()
                .map_err(|_| ReleaseError::Database)?
                .push(cleared.pick());
            Ok(())
        }
    }

    fn hooks(
        mode: AdapterMode,
        live: bool,
        sink: Arc<Recorded>,
    ) -> Arc<StripeWebhook<StripePayments, Arc<Recorded>>> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_secs(1))
            .connect_lazy("postgres://fake@127.0.0.1:1/none")
            .expect("a lazy pool");
        let stripe = StripePayments::new("http://127.0.0.1:1", SecretString::from("sk_test_fake"))
            .expect("a client");
        let none: [(String, String); 0] = [];
        Arc::new(StripeWebhook {
            pool,
            stripe,
            secret: SecretString::from(SECRET),
            account: StripeAccount {
                live,
                account: "acct_fake".to_owned(),
            },
            mode,
            stand_in_host: IpAddr::from(STAND_IN),
            client_ip: ClientIpPolicy::from_pairs(none).expect("default policy"),
            clock: Arc::new(ManualClock::new(
                jiff::Timestamp::from_second(1_800_000_000).expect("time"),
            )),
            sink,
        })
    }

    fn event(kind: &str, livemode: bool) -> String {
        format!(
            r#"{{"id":"evt_fake1","type":"{kind}","livemode":{livemode},"data":{{"object":{{"id":"pi_fake1","metadata":{{"pick_id":"{}"}}}}}}}}"#,
            Uuid::nil()
        )
    }

    fn signed(body: &str, secret: &str) -> String {
        let stamp = "1800000000";
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret.as_bytes()).expect("key");
        mac.update(format!("{stamp}.{body}").as_bytes());
        let sig: String = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        format!("t={stamp},v1={sig}")
    }

    async fn post(
        hooks: Arc<StripeWebhook<StripePayments, Arc<Recorded>>>,
        from: [u8; 4],
        body: String,
        signature: String,
    ) -> StatusCode {
        post_with(hooks, from, &[], body, signature).await
    }

    async fn post_with(
        hooks: Arc<StripeWebhook<StripePayments, Arc<Recorded>>>,
        from: [u8; 4],
        extra: &[(&str, String)],
        body: String,
        signature: String,
    ) -> StatusCode {
        let mut builder = Request::post(STRIPE_WEBHOOK_PATH).header("stripe-signature", signature);
        for (name, value) in extra {
            builder = builder.header(*name, value);
        }
        let mut request = builder.body(Body::from(body)).expect("a request");
        let peer = SocketAddr::from((from, 443));
        request.extensions_mut().insert(ConnectInfo(peer));
        let reply = stripe_webhook_routes(hooks)
            .oneshot(request)
            .await
            .expect("an answer");
        reply.status()
    }

    #[tokio::test]
    async fn td_sec_31_a_forged_signature_gets_403() {
        let sink = Arc::new(Recorded::default());
        let body = event(SUCCEEDED_EVENT, false);
        let forged = signed(&body, "whsec_someone_else");
        let status = post(
            hooks(AdapterMode::StandIn, false, sink.clone()),
            STAND_IN,
            body,
            forged,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(sink.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn td_sec_31_stand_in_mode_takes_only_the_stand_ins_host() {
        let sink = Arc::new(Recorded::default());
        let body = event("charge.updated", false);
        let sig = signed(&body, SECRET);
        let hooks = hooks(AdapterMode::StandIn, false, sink.clone());
        let other = post(hooks.clone(), [10, 0, 0, 9], body.clone(), sig.clone()).await;
        assert_eq!(other, StatusCode::FORBIDDEN);
        let stand_in = post(hooks, STAND_IN, body, sig).await;
        assert_eq!(stand_in, StatusCode::OK);
        assert!(sink.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn td_sec_31_sandbox_refuses_an_address_off_stripes_list() {
        let sink = Arc::new(Recorded::default());
        let body = event(SUCCEEDED_EVENT, false);
        let sig = signed(&body, SECRET);
        let status = post(
            hooks(AdapterMode::Sandbox, false, sink.clone()),
            [203, 0, 113, 7],
            body,
            sig,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(sink.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn td_sec_31_sandbox_reads_only_the_edge_header_never_a_forwarded_or_cloudflare_one() {
        let sink = Arc::new(Recorded::default());
        let hooks = hooks(AdapterMode::Sandbox, false, sink.clone());
        let stripe_ip = laftly_adapters::api::webhook_source_list()
            .first()
            .expect("the committed Stripe list")
            .to_string();
        let body = event("charge.updated", false);
        let sig = signed(&body, SECRET);
        let off_list = [203, 0, 113, 7];
        for name in ["x-forwarded-for", "cf-connecting-ip", "forwarded"] {
            let forged = [(name, stripe_ip.clone())];
            let status = post_with(hooks.clone(), off_list, &forged, body.clone(), sig.clone());
            assert_eq!(status.await, StatusCode::FORBIDDEN, "{name} is never read");
        }
        let edge = [("x-real-ip", "203.0.113.8".to_owned())];
        let status = post_with(hooks.clone(), off_list, &edge, body.clone(), sig.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "an off-list edge address");
        let edge = [("x-real-ip", stripe_ip)];
        let status = post_with(hooks, off_list, &edge, body, sig).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "the edge header, which Railway overwrites"
        );
        assert!(sink.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn td_sec_31_a_test_mode_event_at_the_live_endpoint_builds_no_proof() {
        let sink = Arc::new(Recorded::default());
        let body = event(SUCCEEDED_EVENT, false);
        let sig = signed(&body, SECRET);
        let status = post(
            hooks(AdapterMode::StandIn, true, sink.clone()),
            STAND_IN,
            body,
            sig,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "acknowledged, so Stripe stops resending"
        );
        assert!(
            sink.0.lock().expect("lock").is_empty(),
            "no release from a test-mode event"
        );
    }

    /// SEC-017: this lazy pool fails at the first read, the event lookup, so it shows only
    /// that an unreachable database asks Stripe to resend. The failed pick read itself is
    /// `td_fee_25_a_success_whose_pick_store_is_down_is_resent_not_released` in
    /// `tests/integration/tests/stripe_webhook_dispatch.rs`.
    #[tokio::test]
    async fn a_success_with_no_database_is_resent_not_released() {
        let sink = Arc::new(Recorded::default());
        let body = event(SUCCEEDED_EVENT, false);
        let sig = signed(&body, SECRET);
        let status = post(
            hooks(AdapterMode::StandIn, false, sink.clone()),
            STAND_IN,
            body,
            sig,
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(sink.0.lock().expect("lock").is_empty());
    }

    /// A success with no readable pick is never acknowledged unread: it goes to the
    /// database, so with none reachable Stripe is asked to resend; nothing is released. This lazy
    /// pool fails at the first read, so the recording itself is guarded by `td_fee_53` in
    /// `tests/integration/tests/stripe_webhook_dispatch.rs`.
    #[tokio::test]
    async fn an_event_without_a_pick_releases_nothing_and_reaches_the_database() {
        let sink = Arc::new(Recorded::default());
        let body = r#"{"id":"evt_fake2","type":"payment_intent.succeeded","livemode":false,"data":{"object":{"id":"pi_fake2","metadata":{"pick_id":"not-a-pick"}}}}"#.to_owned();
        let sig = signed(&body, SECRET);
        let status = post(
            hooks(AdapterMode::StandIn, false, sink.clone()),
            STAND_IN,
            body,
            sig,
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(sink.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn td_fee_43_an_event_nothing_acts_on_never_reaches_the_database() {
        let sink = Arc::new(Recorded::default());
        let hooks = hooks(AdapterMode::StandIn, false, sink.clone());
        let object = r#"{"id":"re_Fake1","status":"succeeded"}"#;
        let bodies = [
            format!(r#"{{"id":"evt_fake3","type":"refund.updated","livemode":false,"account":"acct_other","data":{{"object":{object}}}}}"#),
            format!(r#"{{"id":"evt_bad-id","type":"refund.updated","livemode":false,"data":{{"object":{object}}}}}"#),
            r#"{"id":"evt_fake4","type":"customer.created","livemode":false,"data":{"object":{"id":"cus_Fake1"}}}"#.to_owned(),
        ];
        for body in bodies {
            let sig = signed(&body, SECRET);
            let status = post(hooks.clone(), STAND_IN, body, sig).await;
            assert_eq!(
                status,
                StatusCode::OK,
                "acknowledged before any database read"
            );
        }
        assert!(sink.0.lock().expect("lock").is_empty());
    }
}
