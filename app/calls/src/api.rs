//! The public face of `laftly-calls`: everything other crates may call.
//!
//! It gives a connected job its masked number and closes it again, answers a call to that number
//! and routes it, asks for a PIN where it must, logs finished calls, links a staff phone after a
//! blocked call, sends the text that says who will call, and places the safety call and the calls
//! to the owner. No function here gives out a phone number: a caller gets a line, a script or a yes
//! or no.
//!
//! Requirements: CALL-001, CALL-002, CALL-003, CALL-004, CALL-005, CALL-006, CALL-007, CALL-008,
//! CALL-009, CALL-010, CALL-011, CALL-012, CALL-013, CALL-014, CALL-015, CALL-017, CALL-019,
//! CALL-020, CALL-021, CALL-022, CALL-023, CALL-025, CON-035, FEE-022, OPS-028, OPS-035, SEC-017.

pub use crate::call_back::{CallBack, call_back_dial, call_back_unavailable_twiml};
pub use crate::close_tasks::{
    CLOSE_EXPIRED_KIND, run_close_expired_at, run_close_line, schedule_close_expired,
};
pub use crate::contact_records::contact_has_line;
pub use crate::count_purge::purge_counts;
pub use crate::handlers::{
    DIALED_STATUS_PATH, FinishedCall, HOMEOWNER_CALL_QUERY, LoggedCall, call_log,
    call_start_confirmed, dial_twiml, finished_call, line_parties, log_finished_call,
};
pub use crate::lifecycle::{
    BUSINESS_NOTICE_KIND, CANCELLED_TEMPLATE, CloseReason, LINE_DAYS, LINK_TEMPLATE, LINK_TEXT_TO,
    PhoneStanding, close_expired, close_line, expired, gate, greeting_en, greeting_es,
    greeting_twiml, last4, phone_works, request_link,
};
pub use crate::link_reply::{
    LINK_REFUSALS_PER_DAY, LinkAction, LinkReply, link_by_action, link_pin, link_reply,
    pending_link,
};
pub use crate::link_request::{LINK_REQUEST_LIFE, link_after_dial, link_request_backlog};
pub use crate::models::CallsError;
pub use crate::owner_calls::{
    OWNER_BRIDGE_KIND, OwnerCall, OwnerDialer, alert_facts, bridge_owner, owner_alert_twiml,
    owner_alert_words, place_owner_alert_call,
};
pub use crate::pick_line::pick_has_line;
pub use crate::pins::{
    PIN_DRAWS, PIN_TRY_LABEL, VoiceCall, VoiceKeys, VoiceReply, arizona_day, call_start,
    caller_digest, dialed_line, pin_tries_today, stored_pin, voice_confirm,
    voice_confirm_reporting, voice_turn, voice_turn_reporting,
};
pub use crate::routing::{
    Answer, Attestation, CallTurn, IncomingCall, JobPin, PIN_ALERT, PIN_GOODBYE, PIN_PROMPT,
    PIN_WAIT_KEY, PIN_WAIT_MIN, Party, PinHeard, PinWait, READBACK_AFTER, READBACK_CONFIRM,
    RoutedLine, Step, TRIES_PER_CALL, TRIES_PER_DAY, answer_call, hangup_twiml, pin_heard,
    pin_prompt_twiml, readback_twiml, route_with,
};
pub use crate::rules::{
    AnsweredBy, Caller, REPORT_MARK, answered_by, business_attempt, reached_report_mark, talked,
};
pub use crate::safety_key_retry::{
    SAFETY_KEY_LOST_ALERT, SAFETY_KEY_RETRY_ATTEMPTS, SAFETY_KEY_RETRY_KIND,
    queue_safety_key_retry, recover_safety_key_alerts, run_safety_key_retry, safety_key_lost,
};
pub use crate::safety_switch::{
    SAFETY_CONDITIONS, SAFETY_SWITCH_ACTION, SwitchChange, safety_approval, safety_switch,
    turn_safety_switch_off, turn_safety_switch_on, unmet_conditions,
};
pub use crate::scorecard_inputs::{CallsAnswered, calls_answered};
pub use crate::service::{
    ASSIGNED_ACTION, AutomatedCall, CallGate, Connected, Line, POOL_ALERT,
    SAFETY_NOT_DIALABLE_ALERT, assign_number, automated_call_gate, hold_line_assignments,
};
pub use crate::voice::{
    Approval, Conditions, SAFETY_CALL_ACTION, SAFETY_CALL_KIND, SAFETY_CLAIM_ACTION,
    SAFETY_DECIDED_ACTION, SAFETY_FAILED_ACTION, SAFETY_KEY_ACTION, SAFETY_KEY_PATH,
    SAFETY_KEY_TAKEN_ACTION, SAFETY_RESULT_ACTION, SAFETY_SCRIPT_VERSION, SAFETY_STATUS_PATH,
    SAFETY_STOP_ACTION, SAFETY_WITHIN, SafetyCall, SafetyDialer, SafetyOutcome, SafetySwitch,
    VoiceError, code_call_twiml, may_code_call, owner_bridge_twiml, place_safety_call, ring_owner,
    safety_answer, safety_call_answered, safety_call_key, safety_call_status, safety_key_once,
    safety_script, safety_twiml,
};
pub use crate::whos_calling::{
    CallRelease, JobLanguage, JobSms, LINE_WAIT_ATTEMPTS, WHOS_CALLING_EMAIL_TEMPLATE,
    WHOS_CALLING_KIND, WHOS_CALLING_TEMPLATE, WhosCalling, WhosCallingSent, generic_name,
    her_language, her_sms, page_call_notice, queue_whos_calling, run_whos_calling,
    run_whos_calling_consented, run_whos_calling_in, send_whos_calling,
};
use laftly_core::api::database_failure;

/// Whether job `job` ever had a masked line, open or closed (CALL-001, CALL-010): the
/// release's line retry (`picks.line_retry`) opens one only when this is false, so a line closed
/// after 30 days is never reopened.
///
/// # Errors
///
/// [`CallsError::Database`].
pub async fn job_had_line(
    db: &mut sqlx::PgConnection,
    job: sqlx::types::Uuid,
) -> Result<bool, CallsError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM calls.number_pool WHERE job_id = $1) AS "had!""#,
        job
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(CallsError::Database))
}

/// The newest masked line of job `job` between business `business` and homeowner contact
/// `homeowner`, open or closed: its ID (for [`call_log`]) and its pool number (CALL-001, FEE-022,
/// TXT-030); `None` when they never had one. `picks`' unreachable steps read it for one
/// pick's release (its job, business and bound contact), so a later pick's line on the same job is
/// never read for an earlier pick.
///
/// # Errors
///
/// [`CallsError::Database`].
pub async fn job_line(
    db: &mut sqlx::PgConnection,
    (job, business, homeowner): (sqlx::types::Uuid, sqlx::types::Uuid, sqlx::types::Uuid),
) -> Result<Option<(sqlx::types::Uuid, String)>, CallsError> {
    sqlx::query!(
        "SELECT id, pool_number FROM calls.number_pool WHERE job_id = $1 AND business_id = $2 AND homeowner_id = $3 ORDER BY seq DESC LIMIT 1",
        job,
        business,
        homeowner
    )
    .fetch_optional(db)
    .await
    .map(|row| row.map(|r| (r.id, r.pool_number)))
    .map_err(database_failure(CallsError::Database))
}

pub use crate::voice::recover_safety_dials;
