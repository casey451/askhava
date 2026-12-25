//! Calls to Casey's own phone about a critical safety alert (T484; OPS-028, OPS-035, CALL-006;
//! D-2762, D-3753, D-3880, D-3890).
//!
//! Two calls, each from a pool number, never the main number, and never showing Casey's number:
//!
//! - OPS-035's automated call ([`place_owner_alert_call`]): one say-only call per alert, naming the alert kind and the job number ([`owner_alert_words`]) and holding no
//!   homeowner detail. It is placed at any hour and while the texting number is suspended: it goes
//!   to Casey, not a homeowner, so no quiet hours or suppression list apply.
//! - OPS-028's bridge ([`bridge_owner`]): the owner portal's call press ("Call from the" brand "number").
//!   It reads her phone inside `calls` under `(Reader::Calls, Purpose::BridgeCall)` and calls
//!   [`ring_owner`], which reads Casey the INT-004 words and dials her with the pool number shown.
//!
//! Twilio does not deduplicate a call create: a rerun of either task that dials is a second real
//! call (D-703). So each dial is counted in the audit log before it is made ([`dial_counted`],
//! D-7650): one known never to have been placed is made again by the task's retry; after an unknown
//! outcome the alert call is dialled at most once more and the bridge never. A call whose dials are
//! used up unconfirmed is [`VoiceError::Unconfirmed`], never done: the alert call's task then ends as
//! a dead letter and raises a High alert in the owner portal.
//!
//! [`alert_facts`] gives both of `server`'s handlers the alert's kind and, for an inbound-text
//! subject, the contact ID (`messaging::api::alert_contact`). The contact ID stays inside the
//! handler and this crate: no page, payload or log holds it.

use laftly_adapters::api::{AdapterError, CallPlan, IdempotencyKey, PoolNumber, VoiceAdapter};
use laftly_core::api::brand;
use laftly_messaging::api::alert_contact;
use laftly_ops::api::{AuditEntry, alert_subject, audit, audit_attempt, audited};
use laftly_privacy::api::{Field, Purpose, Reader, Vault, read_contact};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::models::{CallsError, contact_error};
use crate::routing::xml_escape;
use crate::voice::{SAFETY_STATUS_PATH, VoiceError, ring_owner};

/// OPS-028, D-3753: the task kind of one owner-portal call press (alert and press IDs).
pub const OWNER_BRIDGE_KIND: &str = "calls.owner_bridge";

/// OPS-035: the idempotency scope of the automated call, the kind T204 queues it under.
const ALERT_CALL_SCOPE: &str = "calls.owner_alert_call";

/// The audit actions that count one kind of call to Casey, the subject they are about and how many
/// dials may stand whose outcome is not known to be "never placed" (D-7650).
struct DialCount {
    dialed: &'static str,
    unsent: &'static str,
    placed: &'static str,
    subject: &'static str,
    most: i64,
}

/// OPS-035: a critical alert must reach Casey, so one dial after an unknown outcome.
const ALERT_DIALS: DialCount = DialCount {
    dialed: "calls.owner_alert_dialed",
    unsent: "calls.owner_alert_unsent",
    placed: "calls.owner_alert_placed",
    subject: "ops.alert",
    most: 2,
};

/// OPS-028: a second bridge would ring the homeowner again, so none after an unknown outcome; Casey
/// can press again.
const BRIDGE_DIALS: DialCount = DialCount {
    dialed: "calls.owner_bridge_dialed",
    unsent: "calls.owner_bridge_unsent",
    placed: "calls.owner_bridge_placed",
    subject: "calls.owner_bridge_press",
    most: 1,
};

/// What a run of an owner call did (OPS-028, OPS-035, D-7650).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnerCall {
    /// Placed: the provider's call SID.
    Placed(String),
    /// An earlier run placed it: nothing dialled.
    AlreadyPlaced,
}

/// Runs `dial` for the call `id` when [`DialCount`] still allows one. The dial is counted first, so a
/// crash or a timeout in the middle counts as an unknown outcome; an error that says nothing was
/// placed takes the count back, and one that does not ([`VoiceError::Provider`]) leaves it, so the
/// task's next run either dials its last time or is [`VoiceError::Unconfirmed`]. No connection is held during the dial.
async fn dial_counted(
    pool: &PgPool,
    count: &DialCount,
    id: Uuid,
    dial: impl Future<Output = Result<String, VoiceError>>,
) -> Result<OwnerCall, VoiceError> {
    let entry = |action| AuditEntry::system_action(action, (count.subject, id));
    let mut db = pool.acquire().await.map_err(|_| CallsError::Database)?;
    let placed = audited(&mut db, count.placed, (count.subject, id)).await;
    if placed.map_err(|_| CallsError::Ops)? {
        return Ok(OwnerCall::AlreadyPlaced);
    }
    let allowed = audit_attempt(&mut db, &entry(count.dialed), count.unsent, count.most).await;
    if !allowed.map_err(|_| CallsError::Ops)? {
        return Err(VoiceError::Unconfirmed);
    }
    drop(db);
    let outcome = dial.await;
    let mark = match &outcome {
        Err(VoiceError::Provider) => return Err(VoiceError::Provider),
        Err(_) => count.unsent,
        Ok(_) => count.placed,
    };
    // A lost mark fails nothing: the dial stays counted, as after an unknown outcome.
    if let Ok(mut db) = pool.acquire().await {
        let _ = audit(&mut db, &entry(mark)).await;
    }
    outcome.map(OwnerCall::Placed)
}

/// SEC-018, D-7650: whether a failed create is known to have placed nothing
/// ([`VoiceError::NotPlaced`]: never sent, or refused); a timeout, a server fault or an answer that
/// does not read may hide a placed call ([`VoiceError::Provider`]).
pub(crate) fn dial_failure(error: &AdapterError) -> VoiceError {
    match error {
        AdapterError::NotSent
        | AdapterError::BadConfig
        | AdapterError::InvalidId
        | AdapterError::Vendor {
            status: 400..=407 | 409..=499,
            ..
        } => VoiceError::NotPlaced,
        _ => VoiceError::Provider,
    }
}

/// What a call to Casey dials with: the voice client, the `ID_SECRET` for its key, Casey's phone
/// (`LAFTLY_OWNER_PHONE`), the pool number shown and the public base URL of its status callback.
pub struct OwnerDialer<'a, V> {
    /// The voice provider client.
    pub voice: &'a V,
    /// The `ID_SECRET` the idempotency key derives from.
    pub secret: &'a SecretString,
    /// Casey's own phone, dialled and never shown.
    pub owner_phone: &'a SecretString,
    /// The pool number the call comes from.
    pub from: &'a PoolNumber,
    /// The app's public origin.
    pub public_base: &'a str,
}

/// D-3890: an alert's kind and, when its subject is a `messaging.inbox` text with a recorded
/// sender, that sender's contact ID; `None` for an unknown alert.
///
/// # Errors
///
/// [`CallsError::Ops`] or [`CallsError::Messaging`] for a failed read.
pub async fn alert_facts(
    db: &mut PgConnection,
    alert: Uuid,
) -> Result<Option<(String, Option<Uuid>)>, CallsError> {
    let Some(subject) = alert_subject(db, alert)
        .await
        .map_err(|_| CallsError::Ops)?
    else {
        return Ok(None);
    };
    let inbox = match (subject.subject_kind.as_deref(), subject.subject_id) {
        (Some("messaging.inbox"), Some(id)) => id,
        _ => return Ok(Some((subject.kind, None))),
    };
    let contact = alert_contact(db, inbox)
        .await
        .map_err(|_| CallsError::Messaging)?;
    Ok(Some((subject.kind, contact)))
}

/// OPS-035: the automated call's words: the brand, "critical safety alert", the job number (none
/// when she has no job) and the alert kind's code name spoken as words, never a homeowner detail.
#[must_use]
pub fn owner_alert_words(kind: &str, job: Option<i64>) -> String {
    let spoken = kind.replace(['.', '_'], " ");
    let job = job.map_or_else(|| ", no job number".to_owned(), |n| format!(" on job {n}"));
    format!(
        "This is {}. Critical safety alert{job}. Alert type: {spoken}. Open the owner portal now.",
        brand().display_name()
    )
}

/// OPS-035: the say-only script: [`owner_alert_words`] twice, then a hang-up; nothing gathered,
/// nothing dialled, never recorded.
#[must_use]
pub fn owner_alert_twiml(words: &str) -> SecretString {
    let words = xml_escape(words);
    SecretString::from(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response><Say loop=\"2\">{words}</Say>\
         <Hangup/></Response>"
    ))
}

/// OPS-035, D-3880, D-7650: rings Casey's phone for `alert` with [`owner_alert_twiml`] for the alert
/// `kind` and `job` number: once, and a second time only when a rerun follows a dial whose outcome is
/// unknown (the provider would take a rerun as a new call, whatever its key). Its status goes to [`SAFETY_STATUS_PATH`]`?owner_alert=<alert>`, which changes nothing.
///
/// # Errors
///
/// [`VoiceError::Calls`] when the dial cannot be counted (nothing dialled), [`VoiceError::Script`] for
/// a status URL the plan refuses, [`VoiceError::Unconfirmed`] once both dials are used up, else
/// [`VoiceError::NotPlaced`] or [`VoiceError::Provider`].
pub async fn place_owner_alert_call<V: VoiceAdapter>(
    pool: &PgPool,
    dialer: &OwnerDialer<'_, V>,
    alert: Uuid,
    facts: (&str, Option<i64>),
) -> Result<OwnerCall, VoiceError> {
    dial_counted(pool, &ALERT_DIALS, alert, ring_alert(dialer, alert, facts)).await
}

/// One dial of [`place_owner_alert_call`].
async fn ring_alert<V: VoiceAdapter>(
    dialer: &OwnerDialer<'_, V>,
    alert: Uuid,
    (kind, job): (&str, Option<i64>),
) -> Result<String, VoiceError> {
    let status = format!(
        "{}{SAFETY_STATUS_PATH}?owner_alert={alert}",
        dialer.public_base
    );
    let twiml = owner_alert_twiml(&owner_alert_words(kind, job));
    let plan = CallPlan::new(twiml, status).ok_or(VoiceError::Script)?;
    let id = alert.to_string();
    let key = IdempotencyKey::derive(dialer.secret, ALERT_CALL_SCOPE, &[&id]);
    let state = dialer
        .voice
        .open_call(&key, dialer.owner_phone.expose_secret(), dialer.from, &plan)
        .await
        .map_err(|error| dial_failure(&error))?;
    Ok(state.sid)
}

/// OPS-028, PRIV-003, D-3890: the press's bridge: reads `contact`'s phone under
/// `(Reader::Calls, Purpose::BridgeCall)`, then [`ring_owner`] for `(alert, press)` with the
/// INT-004 `safety_words`. A rerun of the same press dials again only when the last dial is known to
/// have placed nothing (D-7650). The read takes a connection from `pool` and gives it back before the
/// owner is rung, so a slow dial holds no pooled connection (D-2349, D-3041; L-1475).
///
/// # Errors
///
/// [`VoiceError::Calls`] when her phone cannot be read or the dial cannot be counted,
/// [`VoiceError::Unconfirmed`] once the press's one dial is used up, else as [`ring_owner`].
pub async fn bridge_owner<V: VoiceAdapter>(
    pool: &PgPool,
    vault: &Vault,
    dialer: &OwnerDialer<'_, V>,
    ids: (Uuid, Uuid, Uuid),
    safety_words: &str,
) -> Result<OwnerCall, VoiceError> {
    let dial = ring_bridge(pool, vault, dialer, ids, safety_words);
    dial_counted(pool, &BRIDGE_DIALS, ids.1, dial).await
}

/// One dial of [`bridge_owner`].
async fn ring_bridge<V: VoiceAdapter>(
    pool: &PgPool,
    vault: &Vault,
    dialer: &OwnerDialer<'_, V>,
    (alert, press, contact): (Uuid, Uuid, Uuid),
    safety_words: &str,
) -> Result<String, VoiceError> {
    let access = (Reader::Calls, Purpose::BridgeCall);
    let mut db = pool.acquire().await.map_err(|_| CallsError::Database)?;
    let details = read_contact(&mut db, vault, access, contact, &[Field::Phone])
        .await
        .map_err(contact_error)?;
    drop(db);
    let her = details.phone.ok_or(CallsError::Contact)?;
    let who = (dialer.owner_phone, dialer.from);
    let base = dialer.public_base;
    ring_owner(
        dialer.voice,
        dialer.secret,
        who,
        (alert, press),
        (&her, safety_words),
        base,
    )
    .await
}
