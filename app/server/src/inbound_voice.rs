//! Answers calls to the masked numbers and connects each to the right person.
//!
//! A business hears a PIN prompt when its call needs one, and a homeowner's call rings the business
//! on their job. A call to the main number gets a short greeting with the 911 line. Every turn is a
//! new signed request from Twilio, and each wrong PIN counts once. A turn that is dropped closes
//! its database connection, so a lock on the call never stays in the pool. Nothing is recorded, and
//! no number or PIN is logged or put in a URL.
//! Requirements: CALL-002 to CALL-005, CALL-008, CALL-011, CALL-020, CALL-025, FEE-022, PRIV-016,
//! SEC-016, SEC-017.

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Router};
use laftly_adapters::api::{MaskedPool, VerifiedWebhook};
use laftly_businesses::api::call_back_lines;
use laftly_calls::api::{
    Attestation, CallBack, CallsError, DIALED_STATUS_PATH, IncomingCall, JobPin, PinWait,
    TRIES_PER_CALL, VoiceCall, VoiceKeys, VoiceReply, call_back_dial, call_back_unavailable_twiml,
    greeting_twiml, hangup_twiml, link_after_dial, pin_prompt_twiml, readback_twiml,
    voice_confirm_reporting, voice_turn_reporting,
};
use laftly_core::api::database_failure;
use laftly_privacy::api::{BusinessContactError, BusinessPurpose, read_staff_phone};
use secrecy::{ExposeSecret, SecretString};
use sqlx::pool::PoolConnection;
use sqlx::{PgConnection, PgPool, Postgres};

use crate::inbound_text::{Webhooks, verified};

/// Where Twilio posts a call to a pool number and each of its turns (the numbers' voice URL).
pub const VOICE_PATH: &str = "/webhooks/twilio/voice";
/// The `ID_SECRET` version the calling-number digest is keyed by (PRIV-024).
const ID_SECRET_VERSION: u16 = 1;

/// What the voice route needs: the shared Twilio webhook state, the masked pool and the PIN wait.
pub struct VoiceHooks {
    /// Pool, clock, public base URL, auth token, `ID_SECRET` and vault (`inbound_text`).
    pub hooks: Arc<Webhooks>,
    /// The pool numbers this route answers for (CALL-017, CALL-021).
    pub pool: MaskedPool,
    /// How long each prompt waits for digits (CALL-013).
    pub wait: PinWait,
}

/// The Laftly main number (`LAFTLY_MAIN_NUMBER`, E.164), whose callers hear the greeting
/// (CALL-020); the voice route reads it as an optional extension, so a route served without the
/// layer, or with `None` in it (the default), has no main number.
#[derive(Clone, Default)]
pub struct MainNumber(Option<String>);

impl From<Option<String>> for MainNumber {
    /// The main number `number`, as `core::settings::main_number` gives it (CALL-020).
    fn from(number: Option<String>) -> Self {
        Self(number)
    }
}

/// The voice route over `v`, for `build_router` to merge (SEC-016).
pub fn routes(v: Arc<VoiceHooks>) -> Router {
    Router::new().route(VOICE_PATH, post(voice)).with_state(v)
}

/// Which turn of a call a delivery is, from the signed query.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    First,
    Try(u8),
    Confirm(u8),
}

impl Turn {
    /// SEC-010: `None` for any query this route never sets, an unknown or repeated key among them.
    fn parse(query: Option<&str>) -> Option<Self> {
        let Some(query) = query.filter(|q| !q.is_empty()) else {
            return Some(Self::First);
        };
        let (name, n) = query.split_once('=')?;
        let n = n
            .parse::<u8>()
            .ok()
            .filter(|n| (1..=TRIES_PER_CALL).contains(n))?;
        match name {
            "try" => Some(Self::Try(n)),
            "confirm" => Some(Self::Confirm(n)),
            _ => None,
        }
    }

    /// The try number this turn is about (0 before any digits).
    fn number(self) -> u8 {
        match self {
            Self::First => 0,
            Self::Try(n) | Self::Confirm(n) => n,
        }
    }
}

async fn voice(
    State(v): State<Arc<VoiceHooks>>,
    main: Option<Extension<MainNumber>>,
    uri: Uri,
    head: HeaderMap,
    body: Bytes,
) -> Response {
    let hook = match verified(&v.hooks, &uri, &head, &body) {
        Ok(hook) => hook,
        Err(code) => return code.into_response(),
    };
    let Some(turn) = Turn::parse(uri.query()) else {
        return twiml(hangup_twiml());
    };
    let main = main.as_ref().and_then(|Extension(m)| m.0.as_deref());
    match answer(&v, &hook, turn, main).await {
        Ok(xml) => twiml(xml),
        Err(CallsError::Database) => {
            tracing::error!("twilio voice webhook database error");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        Err(e) => {
            tracing::warn!(error = ?e, "twilio voice webhook step failed; the call was ended");
            twiml(hangup_twiml())
        }
    }
}

/// The carrier's attestation from Twilio's `StirVerstat` (`TN-Validation-Passed-A` is A).
fn attestation(verstat: Option<&str>) -> Attestation {
    let a = verstat.is_some_and(|s| s.starts_with("TN-Validation-Passed-") && s.ends_with("-A"));
    Attestation::parse(a.then_some("A"))
}

/// The TwiML for one checked turn (CALL-002 to CALL-005, CALL-025); a call to `main`, the main
/// number, gets the greeting and nothing is read or stored (CALL-020).
async fn answer(
    v: &VoiceHooks,
    hook: &VerifiedWebhook,
    turn: Turn,
    main: Option<&str>,
) -> Result<String, CallsError> {
    let field = |name: &str| {
        let found = hook.params().iter().find(|(k, _)| k == name);
        found.map(|(_, value)| value.as_str())
    };
    if main.is_some_and(|m| field("To") == Some(m)) {
        return Ok(greeting_twiml());
    }
    let (Some(sid), Some(to), Some(from)) = (field("CallSid"), field("To"), field("From")) else {
        return Ok(hangup_twiml());
    };
    if !v.pool.numbers().iter().any(|n| n.as_str() == to) {
        return Ok(hangup_twiml());
    }
    let caller = SecretString::from(from.to_owned());
    let call = VoiceCall {
        call: IncomingCall {
            pool_number: to,
            caller: &caller,
        },
        call_sid: sid,
        attestation: attestation(field("StirVerstat")),
        try_no: turn.number(),
        entered: matches!(turn, Turn::Try(_))
            .then(|| field("Digits").and_then(JobPin::parse))
            .flatten(),
    };
    let mut db = TurnConn::acquire(&v.hooks.pool).await?;
    let (vault, now) = (&v.hooks.vault, v.hooks.clock.now());
    let pressed = field("Digits") == Some("1");
    let reply = run_turn(&mut db, v, (turn, pressed), &call, now).await?;
    if matches!(reply, VoiceReply::Dial(_)) {
        after_dial(&mut db, vault, (sid, &caller), now).await;
    }
    db.finish();
    Ok(render(v.wait, turn, reply))
}

/// A turn's pooled connection (SEC-017, CALL-002): only [`TurnConn::finish`], on a turn
/// that returned its reply, hands it back to the pool. Dropped any other way (the turn future
/// dropped on the request timeout or Twilio's hang-up, or an error) it is closed, so no
/// connection re-enters the pool still holding a parent CallSid lock (`calls` `lock_parent`).
pub(crate) struct TurnConn {
    conn: PoolConnection<Postgres>,
    finished: bool,
}

impl TurnConn {
    /// One connection from `pool`, closed on drop unless finished.
    pub(crate) async fn acquire(pool: &PgPool) -> Result<Self, CallsError> {
        let conn = pool
            .acquire()
            .await
            .map_err(database_failure(CallsError::Database))?;
        Ok(Self {
            conn,
            finished: false,
        })
    }

    /// The turn returned: the connection goes back to the pool when dropped.
    pub(crate) fn finish(mut self) {
        self.finished = true;
    }
}

impl Deref for TurnConn {
    type Target = PgConnection;

    fn deref(&self) -> &PgConnection {
        &self.conn
    }
}

impl DerefMut for TurnConn {
    fn deref_mut(&mut self) -> &mut PgConnection {
        &mut self.conn
    }
}

impl Drop for TurnConn {
    fn drop(&mut self) {
        if !self.finished {
            self.conn.close_on_drop();
        }
    }
}

/// Runs `turn` of `call` (`pressed`: the confirm key was 1); a dial asks for the dialed leg's
/// status callbacks at the public base plus `DIALED_STATUS_PATH` (CALL-008).
async fn run_turn(
    db: &mut sqlx::PgConnection,
    v: &VoiceHooks,
    (turn, pressed): (Turn, bool),
    call: &VoiceCall<'_>,
    now: jiff::Timestamp,
) -> Result<VoiceReply, CallsError> {
    let keys = VoiceKeys {
        id_secret: &v.hooks.id_secret,
        version: ID_SECRET_VERSION,
        pool: v.pool.numbers(),
    };
    let status_url = format!("{}{DIALED_STATUS_PATH}", v.hooks.public_base);
    let (vault, dialing) = (&v.hooks.vault, (&keys, status_url.as_str()));
    let reply = match turn {
        Turn::Confirm(_) => {
            voice_confirm_reporting(db, vault, dialing, call, (pressed, now)).await?
        }
        Turn::First | Turn::Try(_) => voice_turn_reporting(db, vault, dialing, call, now).await?,
    };
    match reply {
        VoiceReply::CallBack(back) => call_business(db, (v, dialing), call, back, now).await,
        reply => Ok(reply),
    }
}

/// CALL-002: rings the first of the business's approved phones that has a stored number
/// for the homeowner's call; [`VoiceReply::CallBack`] comes back when none has.
async fn call_business(
    db: &mut sqlx::PgConnection,
    (v, dialing): (&VoiceHooks, (&VoiceKeys<'_>, &str)),
    call: &VoiceCall<'_>,
    back: CallBack,
    now: jiff::Timestamp,
) -> Result<VoiceReply, CallsError> {
    let lines = call_back_lines(db, back.business)
        .await
        .map_err(|_| CallsError::Database)?;
    for line in lines {
        match read_staff_phone(db, &v.hooks.vault, BusinessPurpose::CallBack, line).await {
            Ok(phone) => return call_back_dial(db, dialing, call, (back, &phone), now).await,
            Err(BusinessContactError::NotFound) => {}
            Err(_) => return Err(CallsError::Database),
        }
    }
    tracing::warn!("a homeowner called back and the business has no phone to ring");
    Ok(VoiceReply::CallBack(back))
}

/// CALL-011: the dial still answers if the LINK step fails. The voice route logs the variant
/// once. A separate SQL diagnostic may identify the failed operation. Neither includes the
/// phone number, line ID or PIN.
async fn after_dial(
    db: &mut sqlx::PgConnection,
    vault: &laftly_privacy::api::Vault,
    (sid, caller): (&str, &SecretString),
    now: jiff::Timestamp,
) {
    if let Err(e) = link_after_dial(db, vault, sid, caller, now).await {
        tracing::warn!(error = ?e, "twilio voice link step failed; the call was dialed");
    }
}

/// The reply's TwiML; a prompt posts the next try, a read-back its confirm.
fn render(wait: PinWait, turn: Turn, reply: VoiceReply) -> String {
    let n = turn.number();
    let next = n.saturating_add(1);
    let prompt = || {
        if next > TRIES_PER_CALL {
            return hangup_twiml();
        }
        pin_prompt_twiml(wait, &format!("{VOICE_PATH}?try={next}"))
    };
    match reply {
        VoiceReply::Dial(xml) => xml.expose_secret().to_owned(),
        VoiceReply::AskPin => prompt(),
        VoiceReply::ReadBack(words) => {
            let action = format!("{VOICE_PATH}?confirm={n}");
            readback_twiml(&words, wait, &action)
                .map_or_else(prompt, |x| x.expose_secret().to_owned())
        }
        VoiceReply::CallBack(_) => call_back_unavailable_twiml(),
        VoiceReply::HangUp => hangup_twiml(),
    }
}

/// A `text/xml` 200 with `body`.
fn twiml(body: String) -> Response {
    ([(header::CONTENT_TYPE, "text/xml")], body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_010_parse_reads_the_queries_this_route_writes() {
        assert!(Turn::parse(None) == Some(Turn::First));
        assert!(Turn::parse(Some("try=1")) == Some(Turn::Try(1)));
        assert!(Turn::parse(Some("confirm=2")) == Some(Turn::Confirm(2)));
    }

    #[test]
    fn sec_010_parse_refuses_an_unknown_and_a_repeated_key() {
        for planted in [
            "try=1&extra=1",
            "extra=1",
            "try=1&try=1",
            "confirm=1&confirm=2",
        ] {
            assert!(Turn::parse(Some(planted)).is_none(), "{planted}");
        }
    }
}
