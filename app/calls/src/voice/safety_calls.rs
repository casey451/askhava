//! Places safety calls and records their outcomes.
//! Requirements: CALL-019, CALL-022, CON-035, JOB-006, OPS-028, PRIV-003, PRIV-028, SEC-016, SEC-018.

use super::*;

/// What [`place_safety_call`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafetyOutcome {
    /// The switch is off: no call; the owner's alert pushes as before (OPS-028).
    SwitchOff,
    /// The message is over 30 minutes old (CALL-022).
    TooLate,
    /// The only number to place it from is the main number (CALL-022).
    FromMain,
    /// The number is on the suppression list or cannot be dialled (CON-035).
    Refused(CallGate),
    /// Placed: the provider's call SID.
    Placed(String),
    /// A call for this alert was already claimed: nothing dialled (CALL-019, JOB-006).
    AlreadyPlaced,
}

/// What dials a safety call: the voice adapter, the pool number to call from, the main number, the
/// switch and the secret its idempotency key derives from (SEC-018).
pub struct SafetyDialer<'a, V> {
    /// The voice adapter.
    pub voice: &'a V,
    /// The pool number shown.
    pub from: &'a PoolNumber,
    /// The Laftly main number, read as the callback.
    pub main: &'a str,
    /// The safety voice call switch.
    pub switch: SafetySwitch,
    /// The key secret (`LAFTLY_ID_SECRET`).
    pub secret: &'a SecretString,
    /// `LAFTLY_PUBLIC_BASE_URL`, which the call's key and status URLs start with (SEC-016).
    pub public_base: &'a str,
}

/// CALL-019, CALL-022: the checks before any lookup, in order: switch, 30 minutes, other number.
fn precheck(switch: SafetySwitch, from_main: bool, age: SignedDuration) -> Option<SafetyOutcome> {
    if !switch.is_on() {
        Some(SafetyOutcome::SwitchOff)
    } else if age > SAFETY_WITHIN || age.is_negative() {
        Some(SafetyOutcome::TooLate)
    } else {
        from_main.then_some(SafetyOutcome::FromMain)
    }
}

/// [`SAFETY_CALL_KIND`] (CALL-019, CALL-022): checks the switch, age, calling
/// number and suppression, reads the phone under the bridge-call grant and claims the alert
/// once. Rechecks age just before dialing, records an expired claim as unsent and audits a placed
/// call with the message, [`SAFETY_SCRIPT_VERSION`] and time, or records refusal, an unsent
/// request or an unknown result via `dial_error`. No outcome permits another dial. The call runs
/// [`safety_twiml`] inline with machine detection, its key and status URLs on the public base
/// ([`safety_plan`]); a script that cannot be built is logged as unsent and is
/// [`VoiceError::Script`].
/// Call outside a transaction for the vault read. The dial holds no pooled connection
/// while waiting on the provider.
///
/// # Errors
///
/// [`VoiceError::Calls`] when the list or phone cannot be read or the audit row cannot be written,
/// [`VoiceError::Provider`] for an unconfirmed placement, [`VoiceError::Script`] as above.
pub async fn place_safety_call<V: VoiceAdapter>(
    pool: &PgPool,
    vault: &Vault,
    dialer: &SafetyDialer<'_, V>,
    call: &SafetyCall,
    clock: &dyn Clock,
) -> Result<SafetyOutcome, VoiceError> {
    let from_main = dialer.from.as_str() == dialer.main;
    let check =
        |at: Timestamp| precheck(dialer.switch, from_main, at.duration_since(call.arrived_at));
    let now = clock.now();
    if let Some(stop) = check(now) {
        return Ok(stop);
    }
    let plan = safety_plan(dialer, call);
    let phone = match claimed_phone(pool, vault, call, now, plan.is_some()).await? {
        Ok(phone) => phone,
        Err(stop) => return Ok(stop),
    };
    let plan = plan.ok_or(VoiceError::Script)?;
    let alert = call.alert.to_string();
    let key = IdempotencyKey::derive(dialer.secret, SAFETY_CALL_KIND, &[&alert]);
    if let Some(stop) = check(clock.now()) {
        log_on(pool, SAFETY_UNSENT_ACTION, call).await?;
        return Ok(stop);
    }
    let result = dialer
        .voice
        .open_call(&key, phone.expose_secret(), dialer.from, &plan)
        .await;
    let state = match result {
        Ok(state) => state,
        Err(error) => return dial_error(pool, call, &error).await,
    };
    log_on(pool, SAFETY_CALL_ACTION, call).await?;
    Ok(SafetyOutcome::Placed(state.sid))
}

/// The suppression gate, her phone and the claim on the alert, on one connection that is given
/// back before the dial: her phone to dial, or the outcome that stops the call.
async fn claimed_phone(
    pool: &PgPool,
    vault: &Vault,
    call: &SafetyCall,
    now: Timestamp,
    plan_ready: bool,
) -> Result<Result<SecretString, SafetyOutcome>, VoiceError> {
    let mut db = pool
        .acquire()
        .await
        .map_err(database_failure(CallsError::Database))?;
    let gate = (call.contact, AutomatedCall::Safety);
    let gate = automated_call_gate(&mut db, vault, gate, now).await?;
    if gate != CallGate::Dial {
        return Ok(Err(SafetyOutcome::Refused(gate)));
    }
    let phone = phone_of(&mut db, vault, call.contact).await?;
    if !claim(&mut db, call, now, plan_ready).await? {
        return Ok(Err(SafetyOutcome::AlreadyPlaced));
    }
    Ok(Ok(phone))
}

/// Store the provider outcome separately from writing its recoverable audit row.
pub(super) async fn log_on(
    pool: &PgPool,
    action: &'static str,
    call: &SafetyCall,
) -> Result<(), VoiceError> {
    let mut db = pool
        .acquire()
        .await
        .map_err(database_failure(CallsError::Database))?;
    placement::observe(&mut db, call, action).await?;
    Ok(())
}

/// The safety call's plan (CALL-022, OPS-028): [`safety_twiml`] with its `Gather`
/// posting to the absolute [`SAFETY_KEY_PATH`] URL (inline TwiML has no URL to resolve a relative
/// one against; [`safety_twiml`] writes its `&` as `&amp;` in the attribute), progress and detection to
/// [`SAFETY_STATUS_PATH`], both with [`SafetyCall::query`]. `None` as for [`safety_twiml`].
fn safety_plan<V>(dialer: &SafetyDialer<'_, V>, call: &SafetyCall) -> Option<CallPlan> {
    let (base, query) = (dialer.public_base, call.query());
    let stop = format!("{base}{SAFETY_KEY_PATH}?{query}");
    let twiml = safety_twiml(dialer.main, dialer.from, &stop)?;
    let status = format!("{base}{SAFETY_STATUS_PATH}?{query}");
    Some(CallPlan::new(SecretString::from(twiml), status)?.detecting_machine())
}

/// The claim on `alert`, committed before dialling; false when one is already there.
pub(super) async fn claim(
    db: &mut PgConnection,
    call: &SafetyCall,
    t: Timestamp,
    plan_ready: bool,
) -> Result<bool, CallsError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action: SAFETY_CLAIM_ACTION,
        subject_kind: "ops.alert",
        subject_id: call.alert,
        change: script_field(),
    };
    placement::claim(db, &entry, call, t, plan_ready).await
}

/// The script version as the audit row's field (CALL-022).
fn script_field() -> Change {
    Change::Field(SAFETY_SCRIPT_VERSION)
}

/// Her phone, read under `(Calls, BridgeCall)` (PRIV-003).
pub(super) async fn phone_of(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<SecretString, CallsError> {
    let access = (Reader::Calls, Purpose::BridgeCall);
    let details = read_contact(db, vault, access, contact, &[Field::Phone])
        .await
        .map_err(contact_error)?;
    details.phone.ok_or(CallsError::Contact)
}

/// One system audit row about the triggering message (CALL-022): its time is the row's.
pub(super) async fn log(
    db: &mut PgConnection,
    action: &'static str,
    message: Uuid,
    change: Change,
) -> Result<(), CallsError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action,
        subject_kind: "messaging.inbox",
        subject_id: message,
        change,
    };
    audit(db, &entry).await.map_err(|_| CallsError::Ops)?;
    Ok(())
}

/// CALL-022, CON-035: every key pressed on a safety call is audited about the message; a "9" lists
/// her number on the one suppression list ([`SAFETY_STOP_ACTION`]), any other key is only logged
/// ([`SAFETY_KEY_ACTION`], the key in `field`). Returns whether she was listed now.
///
/// # Errors
///
/// [`CallsError::Messaging`], [`CallsError::Contact`], [`CallsError::Database`] or
/// [`CallsError::Ops`].
pub async fn safety_call_key(
    db: &mut PgConnection,
    vault: &Vault,
    call: &SafetyCall,
    digits: &str,
    now: Timestamp,
) -> Result<bool, CallsError> {
    let key = prepare_key(db, vault, call, digits).await?;
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    let listed = key.record(&mut tx, vault, call.message, now).await?;
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))?;
    Ok(listed)
}

/// Read the vault outside the key transaction and only for an opt-out.
async fn prepare_key(
    db: &mut PgConnection,
    vault: &Vault,
    call: &SafetyCall,
    digits: &str,
) -> Result<PreparedKey, CallsError> {
    match digits.trim() {
        "9" => stop_key(db, vault, call).await,
        other => Ok(PreparedKey::Other(key_name(other))),
    }
}

/// The code name of a pressed key other than 9 (never the raw input, PRIV-028).
fn key_name(pressed: &str) -> &'static str {
    match pressed {
        "0" => "key_0",
        "1" => "key_1",
        "2" => "key_2",
        "3" => "key_3",
        "4" => "key_4",
        "5" => "key_5",
        "6" => "key_6",
        "7" => "key_7",
        "8" => "key_8",
        "*" => "key_star",
        "#" => "key_hash",
        _ => "key_other",
    }
}

/// CALL-022, OPS-028: logs the call's result ([`SAFETY_RESULT_ACTION`], `to_status`
/// `person`, `machine`, `unknown` or `nobody`) about the message; a person answering also
/// acknowledges the owner's critical alert through `ops` (audited, listed in the weekly digest);
/// any other answer leaves it pushing. Returns whether it was acknowledged now.
///
/// # Errors
///
/// [`CallsError::Ops`].
pub async fn safety_call_answered(
    db: &mut PgConnection,
    call: &SafetyCall,
    answered: AnsweredBy,
    now: Timestamp,
) -> Result<bool, CallsError> {
    let to = match answered {
        AnsweredBy::Person => "person",
        AnsweredBy::Machine => "machine",
        AnsweredBy::Unknown => "unknown",
        AnsweredBy::Nobody => "nobody",
    };
    let result = Change::Status { from: "placed", to };
    log(db, SAFETY_RESULT_ACTION, call.message, result).await?;
    if answered != AnsweredBy::Person {
        return Ok(false);
    }
    acknowledge_alert(db, call.alert, now)
        .await
        .map_err(|_| CallsError::Ops)
}

/// OPS-028: who answered a safety call, from one Twilio callback: the detection result
/// (`AnsweredBy` `human` a person, `machine_…` or `fax` a machine, anything else unknown) or a final
/// `CallStatus` of `no-answer`, `busy`, `failed` or `canceled` (nobody). `None` for every other
/// callback: with asynchronous detection `answered` comes before the result and without it.
#[must_use]
pub fn safety_answer(call_status: Option<&str>, detected: Option<&str>) -> Option<AnsweredBy> {
    if let Some(d) = detected {
        return Some(crate::rules::answered_by("completed", Some(d)));
    }
    matches!(
        call_status,
        Some("no-answer" | "busy" | "failed" | "canceled")
    )
    .then_some(AnsweredBy::Nobody)
}

/// CALL-022, OPS-028: one safety-call callback. A deciding one ([`safety_answer`]) runs
/// [`safety_call_answered`] once per call: the [`SAFETY_DECIDED_ACTION`] mark on the alert and the
/// result commit together. A signed progress callback can also confirm a pending placement.
/// Returns whether the alert was acknowledged now or `None` if no new decision was made.
///
/// Only pass progress from a verified callback. A callback can arrive before the adapter
/// returns or after it lost the response. A placement update never takes the decision mark.
/// If placement logging fails, still process a human answer and report the failure so the
/// callback can retry. The hourly recovery job also retries stored outcomes.
///
/// # Errors
///
/// Placement evidence and the call result commit independently.
pub async fn safety_call_status(
    db: &mut PgConnection,
    call: &SafetyCall,
    (call_status, detected): (Option<&str>, Option<&str>),
    now: Timestamp,
) -> Result<Option<bool>, CallsError> {
    let placement = placement::callback(db, call, call_status, detected).await;
    let decision = safety_answer(call_status, detected);
    let acknowledged = decide(db, call, decision, now).await?;
    placement?;
    Ok(acknowledged)
}

/// CALL-022, CON-035: the fast check avoids a repeat vault read.
/// After preparing the key outside the transaction, `mark` serializes callbacks
/// and retries on the alert. Its mark, audit and any opt-out commit together.
/// Returns `None` for a repeat, otherwise whether her number was newly listed.
///
/// # Errors
///
/// As [`safety_call_key`].
pub async fn safety_key_once(
    db: &mut PgConnection,
    vault: &Vault,
    call: &SafetyCall,
    digits: &str,
    now: Timestamp,
) -> Result<Option<bool>, CallsError> {
    let subject = ("ops.alert", call.alert);
    if audited(db, SAFETY_KEY_TAKEN_ACTION, subject)
        .await
        .map_err(|_| CallsError::Ops)?
    {
        return Ok(None);
    }
    let key = prepare_key(db, vault, call, digits).await?;
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(CallsError::Database))?;
    if !mark(&mut tx, SAFETY_KEY_TAKEN_ACTION, call.alert).await? {
        return Ok(None);
    }
    let listed = key.record(&mut tx, vault, call.message, now).await?;
    tx.commit()
        .await
        .map_err(database_failure(CallsError::Database))?;
    Ok(Some(listed))
}

/// Writes the system mark `action` about the alert once; false when it was already there.
pub(super) async fn mark(
    db: &mut PgConnection,
    action: &'static str,
    alert: Uuid,
) -> Result<bool, CallsError> {
    let subject = ("ops.alert", alert);
    let entry = AuditEntry::system_action(action, subject);
    audit_once(db, &entry).await.map_err(|_| CallsError::Ops)
}

/// OPS-028: rings the owner's phone from the Laftly pool number `from` for the alert
/// `alert` and the press `press` (each run is a real call; `bridge_owner` counts them); the call runs [`owner_bridge_twiml`] for
/// `homeowner` and `safety_words` inline, so her number is never in a URL, and posts its progress to
/// [`SAFETY_STATUS_PATH`]`?bridge=<alert>` on `public_base`, which changes nothing.
///
/// # Errors
///
/// [`VoiceError::Script`] when her number is not E.164 (nothing dialled), else
/// [`VoiceError::NotPlaced`] or [`VoiceError::Provider`].
pub async fn ring_owner<V: VoiceAdapter>(
    voice: &V,
    secret: &SecretString,
    (owner_phone, from): (&SecretString, &PoolNumber),
    (alert, press): (Uuid, Uuid),
    (homeowner, safety_words): (&SecretString, &str),
    public_base: &str,
) -> Result<String, VoiceError> {
    let status = format!("{public_base}{SAFETY_STATUS_PATH}?bridge={alert}");
    let plan = owner_bridge_twiml(from, homeowner, safety_words)
        .and_then(|twiml| CallPlan::new(twiml, status))
        .ok_or(VoiceError::Script)?;
    let ids = [alert.to_string(), press.to_string()];
    let key = IdempotencyKey::derive(secret, "calls.owner_bridge", &[&ids[0], &ids[1]]);
    let state = voice
        .open_call(&key, owner_phone.expose_secret(), from, &plan)
        .await
        .map_err(|error| dial_failure(&error))?;
    Ok(state.sid)
}
