//! Decides whether a message may trigger the safety voice call, and queues it.
//! Requirements: CALL-019, CALL-022, INT-004, PRIV-002.
//!
//! Narrower than the 911 list: [`safety_call_trigger`] calls only on a match that list already
//! made, and [`enqueue_safety_call`] queues one task for `calls`, which intake may not call.

use jiff::Timestamp;
use laftly_core::api::{NewTask, enqueue};
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::{BURNING, ELECTRIC_PARTS, Folded, Hazard, hazards, strip_addresses};
use crate::models::IntakeError;

/// The `core.task` kind `calls` handles to place the safety voice call (CALL-019, D-491); equal
/// to `calls::api::SAFETY_CALL_KIND`, which intake may not name (`tests/integration/tests/voice_calls.rs`).
pub const SAFETY_CALL_KIND: &str = "calls.safety_call";
/// CALL-022's spark, burning and electrocution words beyond the 911 list's own matches, English
/// and Spanish, as whole words only ("sparkling", "quemador" and "quemadura" never count).
const CALL_WORDS: &[&str] = &[
    "spark",
    "sparks",
    "sparked",
    "sparking",
    "chispa",
    "chispas",
    "chispea",
    "chispean",
    "chispeando",
    "electrocuted",
    "electrocution",
    "electrocutado",
    "electrocutada",
    "quema",
    "quemando",
    "quemado",
    "quemada",
];
/// CALL-022's electrical-shock words: they count only beside an electric word or part, so
/// "shocked by the price" or "la descarga del inodoro" never call.
const SHOCK_WORDS: &[&str] = &["shock", "shocks", "shocked", "descarga", "descargas"];
/// CALL-022, L-1671: complete electrical words and inflections beyond the
/// singular ELECTRIC_PARTS. Prefixes would include "wireless" and "cordless".
const ELECTRIC_WORDS: &[&str] = &[
    "electric",
    "electrical",
    "electricity",
    "electricidad",
    "electrica",
    "electricas",
    "electrico",
    "electricos",
    "corriente",
    "corrientes",
    "wire",
    "wires",
    "wiring",
    "wired",
    "outlets",
    "plugs",
    "cords",
    "switches",
    "breakers",
    "panels",
    "paneles",
    "enchufes",
    "tomas",
    "tomacorriente",
    "tomacorrientes",
    "cables",
    "interruptores",
];
/// Phrases that name none of them.
const NOT_CALL: &[&str] = &[
    "spark plug",
    "spark plugs",
    "shock absorber",
    "shock absorbers",
];
/// CALL-022, L-1670: keep compounds together before folding turns "co-op" into "co op".
/// A hyphen may join CO to the device itself in either language.
fn names_co(words: &str) -> bool {
    // Sentence dashes separate reports, as in "going off—CO detected".
    let hyphen = |c: char| matches!(c, '-' | '\u{2010}' | '\u{2011}' | '\u{fe63}' | '\u{ff0d}');
    let boundary = |c: char| !c.is_alphanumeric() && !hyphen(c) && c != '_';
    let device = |name: &str| {
        matches!(
            name,
            "alarm" | "alarms" | "alarma" | "alarmas" | "detector" | "detectors" | "detectores"
        )
    };
    words.to_lowercase().split(boundary).any(|word| {
        let word = word.trim_matches(hyphen);
        match word.split_once(hyphen) {
            Some(("co", name) | (name, "co")) => device(name),
            _ => word == "co",
        }
    })
}

/// CALL-022: voice qualifiers use complete words even when the text screen accepts stems.
fn alarm_qualifies(words: &str, text: &Folded) -> bool {
    text.any_word(&["monoxido", "smoke", "humo", "humos"])
        || text.0.contains(" carbon monoxide ")
        || text.0.contains(" fire alarm ")
        || text.0.contains(" fire alarms ")
        || names_co(words)
}

/// CALL-022, D-384, D-1705, D-7414: whether `words` may trigger the safety voice call. Only a
/// 911-list match ([`check`] gives `Match`, so the INT-004 text and Casey's critical alert exist)
/// may call, and then for a gas phrase (INT-004), smoke, fire or electrical match, or a CO, smoke
/// or fire alarm or detector going off, wherever it stands in the message (each entry is read on
/// its own, so "the alarm is going off and the kitchen is on fire" calls); a match with none of
/// those calls only with whole spark, burning, electrocution or electrical-shock words, English
/// or Spanish. Never a bare smell, odor, buzz, hot, alarm, flood, dizzy or heat-only message, and
/// never a street name (D-165).
#[must_use]
pub fn safety_call_trigger(words: &str) -> bool {
    let stripped = strip_addresses(words);
    let text = Folded::screen(&stripped);
    let found: Vec<Hazard> = hazards(&text).collect();
    let always = found.iter().any(|entry| match entry {
        Hazard::Gas | Hazard::SmokeFire | Hazard::Electrical => true,
        Hazard::CoAlarm => alarm_qualifies(&stripped, &text),
        // `hazards` never gives a person hurt, whose text is all she gets (D-7690).
        Hazard::PowerLine | Hazard::PersonHurt => false,
    });
    let own = Folded::new(&text.without(NOT_CALL));
    let shock =
        own.any_word(SHOCK_WORDS) && (own.any_word(ELECTRIC_PARTS) || own.any_word(ELECTRIC_WORDS));
    let named = shock || own.any_word(CALL_WORDS) || own.any_word(BURNING);
    always || (!found.is_empty() && named)
}

/// One safety voice call to ask `calls` for: IDs and the message's arrival time only (PRIV-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafetyCallAsk {
    /// The homeowner's vault contact ID, the only number the call may go to.
    pub contact: Uuid,
    /// The triggering message's `messaging.inbox` ID.
    pub message: Uuid,
    /// When it arrived; the call goes only within 30 minutes of it (CALL-022).
    pub arrived_at: Timestamp,
    /// Casey's critical alert about it, acknowledged when a person answers (OPS-028).
    pub alert: Uuid,
}

/// CALL-019, CALL-022, D-491, D-1705: enqueues one [`SAFETY_CALL_KIND`] task in the caller's
/// transaction when the safety voice call is on (`switch_on`) and `words` pass
/// [`safety_call_trigger`]; deduped on the critical alert, so a second message about the same
/// emergency queues no second call. Returns whether a task was queued. The caller (T096's
/// suspension path, TXT-024) decides that texting cannot reach her.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn enqueue_safety_call(
    tx: &mut PgConnection,
    words: &str,
    ask: SafetyCallAsk,
    switch_on: bool,
) -> Result<bool, IntakeError> {
    if !switch_on || !safety_call_trigger(words) {
        return Ok(false);
    }
    let payload = json!({
        "contact": ask.contact, "message": ask.message,
        "arrived_at": ask.arrived_at.to_string(), "alert": ask.alert,
    });
    let mut task = NewTask::new(SAFETY_CALL_KIND, payload, ask.arrived_at);
    task.dedupe_key = Some(format!("{SAFETY_CALL_KIND}.{}", ask.alert));
    let queued = enqueue(tx, &task)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(queued.is_some())
}
