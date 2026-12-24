//! A homeowner's call back over her masked line (CALL-002, CALL-006, CALL-007, CALL-009; D-7659).
//!
//! The who's-calling and missed-call texts tell her to call the business back on the number it
//! called from. `calls` may not open a business phone (only `server` reads one, SEC-004), so the
//! turn takes two steps: [`offer`] checks the call may reach that line and answers with the line
//! and its business ([`CallBack`]), then `server` opens the business's phone and
//! [`call_back_dial`] checks again, under the parent CallSid's lock, that the line is still open
//! and the call not started on another line, and dials from the pool number. Neither side hears
//! or sees the other's number. The status URL carries [`HOMEOWNER_CALL_QUERY`], so the call is
//! logged as hers and never counts as a business call attempt (CALL-007, FEE-022).

use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::handlers::{HOMEOWNER_CALL_QUERY, dial_twiml};
use crate::models::{self, CallsError};
use crate::pins::{VoiceCall, VoiceKeys, VoiceReply};
use crate::routing::{lines_on, xml_escape};

/// Said when no phone of the business can be rung (CALL-002, D-7659), in English.
const UNAVAILABLE_EN: &str =
    "Sorry, we can't connect your call right now. For help, reply HELP to our text messages.";
/// [`UNAVAILABLE_EN`] in Spanish.
const UNAVAILABLE_ES: &str = "Lo sentimos, no podemos conectar su llamada en este momento. \
     Si necesita ayuda, responda AYUDA a nuestros mensajes.";

/// The line a homeowner's call reached and the business to ring on it (CALL-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallBack {
    /// The line's `calls.number_pool` ID.
    pub line: Uuid,
    /// The connected business.
    pub business: Uuid,
}

/// Whether the call may reach `line`: the line is open on the number called, is `her` own and the
/// call was not started on another line. Reads no contact and stores nothing (CALL-002, D-6343).
pub(crate) async fn offer(
    db: &mut PgConnection,
    v: &VoiceCall<'_>,
    (her, line): (Uuid, Uuid),
) -> Result<VoiceReply, CallsError> {
    let started = models::call_start(db, v.call_sid).await?;
    if started.is_some_and(|(s, _)| s != line) {
        return Ok(VoiceReply::HangUp);
    }
    let lines = lines_on(db, v.call.pool_number).await?;
    let own = lines
        .iter()
        .find(|(l, _)| l.line == line && l.homeowner == her);
    Ok(own.map_or(VoiceReply::HangUp, |(l, _)| {
        VoiceReply::CallBack(CallBack {
            line,
            business: l.business,
        })
    }))
}

/// Dials the business's `phone` for the homeowner's call `v` from the pool number and stores the
/// call's start once per parent CallSid, under that CallSid's lock (CALL-002, CALL-006, SEC-017,
/// D-6343). A line closed since [`VoiceReply::CallBack`] was answered, or a call started on
/// another line, hangs up. `status_url` is the public base plus `DIALED_STATUS_PATH`.
///
/// # Errors
///
/// [`CallsError::Database`].
pub async fn call_back_dial(
    db: &mut PgConnection,
    (keys, status_url): (&VoiceKeys<'_>, &str),
    v: &VoiceCall<'_>,
    (back, phone): (CallBack, &SecretString),
    now: Timestamp,
) -> Result<VoiceReply, CallsError> {
    if !models::lock_parent(db, v.call_sid).await? {
        return Ok(VoiceReply::HangUp);
    }
    let url = format!("{status_url}?{HOMEOWNER_CALL_QUERY}");
    let reply = dial_locked(db, (keys, &url), v, (back, phone), now).await;
    models::unlock_parent(db, v.call_sid).await?;
    reply
}

/// [`call_back_dial`] under the lock: the start is stored only once the dial is built.
async fn dial_locked(
    db: &mut PgConnection,
    (keys, url): (&VoiceKeys<'_>, &str),
    v: &VoiceCall<'_>,
    (back, phone): (CallBack, &SecretString),
    now: Timestamp,
) -> Result<VoiceReply, CallsError> {
    let started = models::call_start(db, v.call_sid).await?;
    let lines = lines_on(db, v.call.pool_number).await?;
    let open = lines
        .iter()
        .any(|(l, _)| l.line == back.line && l.business == back.business);
    if !open || started.is_some_and(|(s, _)| s != back.line) {
        return Ok(VoiceReply::HangUp);
    }
    let from = keys.pool.iter().find(|n| n.as_str() == v.call.pool_number);
    let Some(twiml) = from.and_then(|from| dial_twiml(from, phone, url)) else {
        return Ok(VoiceReply::HangUp);
    };
    models::insert_call_start(db, v.call_sid, back.line, now).await?;
    Ok(VoiceReply::Dial(twiml))
}

/// The reply when the business has no phone to ring: two spoken lines to the caller alone, in
/// English then Spanish, and a hang-up (CALL-002, CALL-023, D-7659).
#[must_use]
pub fn call_back_unavailable_twiml() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response>\
         <Say language=\"en-US\">{}</Say><Say language=\"es-MX\">{}</Say><Hangup/></Response>",
        xml_escape(UNAVAILABLE_EN),
        xml_escape(UNAVAILABLE_ES)
    )
}
