//! Builds and places the safety call, and the owner's bridge to a homeowner.
//!
//! The safety call stays off unless a [`SafetySwitch`] was turned on with an attorney's
//! [`Approval`]. [`place_safety_call`] then calls within 30 minutes of the message, after the
//! opt-out check, and only the person who wrote. "Press 9" opts them out. A person answering
//! acknowledges the owner's alert. The web addresses Twilio calls back hold record IDs, never a
//! number, and each result counts once. Not connected yet: the homeowner's code call here
//! ([`code_call_twiml`]); nothing calls it.
//!
//! Requirements: BIZ-046, CALL-014, CALL-015, CALL-019, CALL-022, OPS-028.

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{CallPlan, IdempotencyKey, PoolNumber, VoiceAdapter};
use laftly_core::api::database_failure;
use laftly_core::api::{Clock, brand};
use laftly_messaging::api::{RevokeChannel, suppress_logged};
use laftly_ops::api::{Actor, AuditEntry, Change, acknowledge_alert, audit, audit_once, audited};
use laftly_privacy::api::{Field, Purpose, Reader, Vault, read_contact};
use secrecy::{ExposeSecret, SecretString};
use serde_json::Value;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{CallsError, contact_error};
use crate::owner_calls::dial_failure;
use crate::routing::{Party, xml_escape};
use crate::rules::AnsweredBy;
use crate::service::{AutomatedCall, CallGate, automated_call_gate};

/// The `core.task` kind intake queues for a safety voice call (CALL-019).
pub const SAFETY_CALL_KIND: &str = "calls.safety_call";
/// A safety call goes only this soon after the message that asked for it (CALL-022).
pub const SAFETY_WITHIN: SignedDuration = SignedDuration::from_mins(30);
/// The script version each placed safety call logs (CALL-022).
pub const SAFETY_SCRIPT_VERSION: &str = "safety_script_v1";
/// The audit action of a placed safety call; subject the triggering message (CALL-022).
pub const SAFETY_CALL_ACTION: &str = "calls.safety_call_placed";
/// The audit action of a "press 9" on a safety call (CALL-022, CON-035).
pub const SAFETY_STOP_ACTION: &str = "calls.safety_call_press_9";
/// The claim committed before a safety call is dialled; subject the owner's critical alert, so one
/// emergency gets at most one call however often the task runs (CALL-019, JOB-006).
pub const SAFETY_CLAIM_ACTION: &str = "calls.safety_call_dialing";
/// The audit action when the provider refused a claimed safety call; it is not dialled again.
pub const SAFETY_FAILED_ACTION: &str = "calls.safety_call_failed";
/// The audit action of a safety call's result: `to_status` is `person`, `machine`, `unknown` or
/// `nobody` (CALL-022).
pub const SAFETY_RESULT_ACTION: &str = "calls.safety_call_result";
/// The audit action of a key other than 9 pressed on a safety call; `field` names the key
/// (`key_0` to `key_8`, `key_star`, `key_hash`, `key_other`) (CALL-022).
pub const SAFETY_KEY_ACTION: &str = "calls.safety_call_key";
/// The mark, about the owner's alert, that a safety call's result was decided; the first deciding
/// callback writes it and every later one changes nothing (OPS-028).
pub const SAFETY_DECIDED_ACTION: &str = "calls.safety_call_decided";
/// The mark, about the owner's alert, that a safety call's key press was taken (CALL-022).
pub const SAFETY_KEY_TAKEN_ACTION: &str = "calls.safety_call_key_taken";
/// Where Twilio posts a placed call's progress and detection result (OPS-028).
pub const SAFETY_STATUS_PATH: &str = "/webhooks/twilio/voice/status";
/// Where the safety call's `Gather` posts the key pressed (CALL-022, CON-035).
pub const SAFETY_KEY_PATH: &str = "/webhooks/twilio/voice/safety-key";

/// Why placing a call failed: a `calls` step, or the voice provider.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum VoiceError {
    /// A lookup, the list check or the audit row failed.
    #[error(transparent)]
    Calls(#[from] CallsError),
    /// The adapter did not confirm placement. The audit distinguishes the outcome.
    #[error("the voice provider did not confirm placement")]
    Provider,
    /// The provider was never reached or refused the call, so none was placed.
    #[error("the call was not placed")]
    NotPlaced,
    /// As many dials as are allowed had unknown outcomes: nothing dialled now.
    #[error("the call was never confirmed and is not dialled again")]
    Unconfirmed,
    /// The call's script could not be built, so no call was placed.
    #[error("the call's script could not be built")]
    Script,
}

/// Not connected yet: nothing calls this. A code call goes only when the person tapped for it, and
/// only to a homeowner (CALL-014, BIZ-046).
#[must_use]
pub fn may_code_call(tapped: bool, to: Party) -> bool {
    tapped && matches!(to, Party::Homeowner(_))
}

/// The digits of `text` spoken one at a time with pauses ("9, 2, 8"), `None` unless it is an
/// optional `+` and 4 to 15 digits.
fn spoken(text: &str) -> Option<String> {
    let digits = text.strip_prefix('+').unwrap_or(text);
    if !(4..=15).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut parts: Vec<String> = digits.chars().map(String::from).collect();
    if text.starts_with("+1") && parts.len() == 11 {
        parts.remove(0);
    }
    Some(parts.join(", "))
}

/// The main number spoken as the callback in the groups people say ("9 2 8, 5 5 5, 0 1 0 0" for a
/// `+1` number, else digit by digit), `None` when it is not E.164 or is `from`, the number placing
/// the call (CALL-014, CALL-022).
fn callback(main: &str, from: &PoolNumber) -> Option<String> {
    // No country code starts with 0.
    if !main.starts_with('+') || main.starts_with("+0") || main == from.as_str() {
        return None;
    }
    let said = spoken(main)?;
    let digits: Vec<&str> = said.split(", ").collect();
    Some(match digits.as_slice() {
        // Only a +1 number is said in these groups; another country's may have ten digits.
        [a, b, c, d, e, f, g, h, i, j] if main.starts_with("+1") => {
            format!("{a} {b} {c}, {d} {e} {f}, {g} {h} {i} {j}")
        }
        _ => said,
    })
}

/// Not connected yet: nothing calls this. The script of a call that says the homeowner's code:
/// "This is Laftly LLC", the code said slowly twice, the main number to call back, then "Press 1
/// to hear it again" (`again` is the app's own path that replays it). `None` when the code is not
/// 4 to 8 digits, or `main` is not E.164 or is `from`. It holds the code: send it only as the
/// webhook's reply, and never log it (CALL-014, CALL-015).
#[must_use]
pub fn code_call_twiml(
    from: &PoolNumber,
    main: &str,
    code: &SecretString,
    again: &str,
) -> Option<SecretString> {
    let code = code.expose_secret();
    let digits_only = (4..=8).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_digit());
    let said = spoken(code).filter(|_| digits_only)?;
    let back = callback(main, from)?;
    let words = format!(
        "This is {}. Your code is {said}. Again, your code is {said}. \
         To call us back, dial {back}. Press 1 to hear it again.",
        brand().legal_name()
    );
    let (words, again) = (xml_escape(&words), xml_escape(again));
    Some(SecretString::from(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response><Gather input=\"dtmf\" \
         numDigits=\"1\" timeout=\"10\" action=\"{again}\"><Say><prosody rate=\"slow\">{words}\
         </prosody></Say></Gather><Hangup/></Response>"
    )))
}

/// The TCPA attorney's written approval the owner records in the owner portal (CALL-019).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    /// The approval's date.
    pub date: Date,
    /// Its reference, which must not be blank.
    pub reference: String,
}

/// The CALL-022 items, each true only once built and tested.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "CALL-022 lists independent yes-or-no conditions"
)]
pub struct Conditions {
    /// Gas, CO, smoke, fire, burning, spark and shock words only (intake's trigger).
    pub narrowed_trigger: bool,
    /// Only within 30 minutes of the message, and only to that number.
    pub recent_only: bool,
    /// The under-30-second script with "press 9".
    pub script: bool,
    /// Placed from a number other than the main number.
    pub other_number: bool,
    /// The suppression list checked before dialing.
    pub list_checked: bool,
    /// The consent text's recorded-call sentence goes live the same day (CON-031).
    pub consent_text: bool,
    /// Each call logged with message, script version, time, result and key press.
    pub logged: bool,
}

impl Conditions {
    /// Every item met. `logged` may be set only once the voice route records every answer through
    /// [`safety_call_answered`] and every key through [`safety_call_key`].
    #[must_use]
    pub fn all_met(&self) -> bool {
        let c = self;
        c.narrowed_trigger
            && c.recent_only
            && c.script
            && c.other_number
            && c.list_checked
            && c.consent_text
            && c.logged
    }
}

/// The owner-portal "safety voice call" switch (CALL-019, CALL-022): off unless turned on through
/// [`SafetySwitch::turn_on`]. The field is private, so no other path makes an "on" switch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SafetySwitch {
    on: bool,
}

impl SafetySwitch {
    /// The switch at launch: off.
    #[must_use]
    pub fn off() -> Self {
        Self { on: false }
    }

    /// CALL-019, CALL-022: on only with a recorded approval with a reference and
    /// every condition met; otherwise `None`, whatever the approval.
    #[must_use]
    pub fn turn_on(approval: Option<&Approval>, met: &Conditions) -> Option<Self> {
        let approved = approval.is_some_and(|a| !a.reference.trim().is_empty());
        (approved && met.all_met()).then_some(Self { on: true })
    }

    /// Whether safety calls may be placed.
    #[must_use]
    pub fn is_on(self) -> bool {
        self.on
    }
}

/// CALL-019, CALL-022: the safety call's words, under 30 seconds: the identity opening,
/// leave and call 911, "Laftly is not an emergency service", the main number as the callback and
/// "press 9". No job, quote or request detail. `None` when `main` is not E.164 or is `from`.
#[must_use]
pub fn safety_script(main: &str, from: &PoolNumber) -> Option<String> {
    let back = callback(main, from)?;
    let (spoken, name) = (brand().spoken_legal_name(), brand().display_name());
    Some(format!(
        "This is {spoken}. You sent us a message about a danger. Leave the building now \
         and call 9 1 1. {name} is not an emergency service. To call us back, dial {back}. \
         Press 9 to stop all calls from {name}."
    ))
}

/// The safety call's TwiML: [`safety_script`] in a one-digit `Gather` posting to `stop` (the app's
/// own path that takes "press 9"), then a hang-up; the words and `stop` are XML-escaped here, so a
/// caller passes the plain URL. `None` as for [`safety_script`].
#[must_use]
pub fn safety_twiml(main: &str, from: &PoolNumber, stop: &str) -> Option<String> {
    let words = xml_escape(&safety_script(main, from)?);
    let stop = xml_escape(stop);
    Some(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response><Gather input=\"dtmf\" \
         numDigits=\"1\" timeout=\"5\" action=\"{stop}\"><Say>{words}</Say></Gather><Hangup/>\
         </Response>"
    ))
}

/// One queued safety call: IDs and the message's arrival only (PRIV-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafetyCall {
    /// The homeowner's vault contact ID: the only number dialled.
    pub contact: Uuid,
    /// The triggering `messaging.inbox` message.
    pub message: Uuid,
    /// When it arrived.
    pub arrived_at: Timestamp,
    /// The owner's critical alert about it (OPS-028).
    pub alert: Uuid,
}

impl SafetyCall {
    /// Reads intake's task payload; `None` unless every ID and the time parse.
    #[must_use]
    pub fn from_payload(payload: &Value) -> Option<Self> {
        let id = |k: &str| payload.get(k)?.as_str()?.parse::<Uuid>().ok();
        let arrived_at = payload.get("arrived_at")?.as_str()?.parse().ok()?;
        Some(Self {
            contact: id("contact")?,
            message: id("message")?,
            arrived_at,
            alert: id("alert")?,
        })
    }

    /// The query of this call's key and status URLs: record IDs and the arrival second only, never
    /// a number (PRIV-016). Twilio signs it, so nobody can change it.
    #[must_use]
    pub fn query(&self) -> String {
        format!(
            "alert={}&message={}&contact={}&arrived={}",
            self.alert,
            self.message,
            self.contact,
            self.arrived_at.as_second()
        )
    }

    /// SEC-010: reads [`SafetyCall::query`] back; `None` for any other query, an unknown, bare or
    /// repeated key among them.
    #[must_use]
    pub fn from_query(query: &str) -> Option<Self> {
        let parts: Vec<(&str, &str)> = query
            .split('&')
            .map(|p| p.split_once('='))
            .collect::<Option<_>>()?;
        let [("alert", a), ("message", m), ("contact", c), ("arrived", t)] = parts.as_slice()
        else {
            return None;
        };
        Some(Self {
            contact: c.parse().ok()?,
            message: m.parse().ok()?,
            arrived_at: Timestamp::from_second(t.parse().ok()?).ok()?,
            alert: a.parse().ok()?,
        })
    }
}

mod safety_calls;
pub use safety_calls::{
    SafetyDialer, SafetyOutcome, place_safety_call, ring_owner, safety_answer,
    safety_call_answered, safety_call_key, safety_call_status, safety_key_once,
};
use safety_calls::{log, log_on, mark, phone_of};

/// The script the owner hears: it reads `safety_words` (the safety text, no job detail), then
/// dials the homeowner showing the pool number `from`, never the main number or the owner's own.
/// Nothing is recorded, or played to the homeowner. `None` when their number is not E.164
/// (OPS-028, CALL-006, INT-004).
#[must_use]
pub fn owner_bridge_twiml(
    from: &PoolNumber,
    homeowner: &SecretString,
    safety_words: &str,
) -> Option<SecretString> {
    let to = homeowner.expose_secret();
    let digits = to.strip_prefix('+')?;
    if !(8..=15).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let from = xml_escape(from.as_str());
    let words = xml_escape(safety_words);
    Some(SecretString::from(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response><Say>{words}</Say>\
         <Dial callerId=\"{from}\" record=\"do-not-record\"><Number>{to}</Number></Dial>\
         </Response>"
    )))
}

/// CALL-022: a receipt means the caller asked to stop. It never
/// claims suppression succeeded or prevents another attempt. A receipt
/// outage must not prevent the opt-out or the durable retry. The applied
/// audit still commits with suppression, and retries repeat this write.
pub(crate) async fn stop_receipt(db: &mut PgConnection, call: &SafetyCall) {
    let entry = AuditEntry {
        actor: Actor::System,
        action: "calls.safety_stop_requested",
        subject_kind: "messaging.inbox",
        subject_id: call.message,
        change: Change::Field("key_9"),
    };
    let _ = audit_once(db, &entry).await;
}

/// Commit the coded request before the vault read or any suppression writes.
async fn stop_key(
    db: &mut PgConnection,
    vault: &Vault,
    call: &SafetyCall,
) -> Result<PreparedKey, CallsError> {
    stop_receipt(db, call).await;
    Ok(PreparedKey::Stop(phone_of(db, vault, call.contact).await?))
}

/// Only the opt-out needs the contact number. Other keys retain a fixed field name.
enum PreparedKey {
    Stop(SecretString),
    Other(&'static str),
}

impl PreparedKey {
    /// CALL-022, CON-035: log the key and any suppression event in the caller's transaction.
    async fn record(
        self,
        tx: &mut PgConnection,
        vault: &Vault,
        message: Uuid,
        now: Timestamp,
    ) -> Result<bool, CallsError> {
        let (action, field, listed) = match self {
            Self::Other(field) => (SAFETY_KEY_ACTION, field, false),
            Self::Stop(phone) => {
                let how = (RevokeChannel::Voice, "voice:press_9");
                let (_, added) = suppress_logged(tx, vault, phone.expose_secret(), how, now)
                    .await
                    .map_err(|_| CallsError::Messaging)?;
                (SAFETY_STOP_ACTION, "key_9", added)
            }
        };
        log(tx, action, message, Change::Field(field)).await?;
        Ok(listed)
    }
}

/// CALL-022: a request known to have stopped before reaching the provider.
const SAFETY_UNSENT_ACTION: &str = "calls.safety_call_unsent";
/// CALL-022: a call may have been placed. Only a callback can confirm it.
const SAFETY_UNKNOWN_ACTION: &str = "calls.safety_call_unknown";

/// CALL-019, CALL-022: never infer refusal from a missing answer, a malformed
/// success response, a timeout or a server fault. Keep the original dial claim.
async fn dial_error(
    pool: &PgPool,
    call: &SafetyCall,
    error: &laftly_adapters::api::AdapterError,
) -> Result<SafetyOutcome, VoiceError> {
    use laftly_adapters::api::AdapterError;
    let action = match error {
        AdapterError::NotSent | AdapterError::BadConfig | AdapterError::InvalidId => {
            SAFETY_UNSENT_ACTION
        }
        AdapterError::Vendor {
            status: 400..=407 | 409..=499,
            ..
        } => SAFETY_FAILED_ACTION,
        AdapterError::OutcomeUnknown
        | AdapterError::Decode
        | AdapterError::Vendor { .. }
        | AdapterError::ObjectExists => SAFETY_UNKNOWN_ACTION,
    };
    log_on(pool, action, call).await?;
    Err(VoiceError::Provider)
}

mod placement;
pub use placement::recover_safety_dials;

/// A placement audit outage must not suppress a human answer.
async fn decide(
    db: &mut PgConnection,
    call: &SafetyCall,
    answer: Option<AnsweredBy>,
    now: Timestamp,
) -> Result<Option<bool>, CallsError> {
    let Some(answered) = answer else {
        return Ok(None);
    };
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    if !mark(&mut tx, SAFETY_DECIDED_ACTION, call.alert).await? {
        return Ok(None);
    }
    let acknowledged = safety_call_answered(&mut tx, call, answered, now).await?;
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))?;
    Ok(Some(acknowledged))
}

#[cfg(test)]
mod tests;
