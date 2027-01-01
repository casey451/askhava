//! The public face of `laftly-ai`: everything other crates may call.
//!
//! [`read_intake`] reads one scrubbed request, once [`ai_mode`] says the AI may be used.
//! [`screen_text`], [`accept_question`] and [`accept_document`] check AI-written text and fall back
//! to fixed wording or the homeowner's own words. [`write_scoped`], the AI's own writing, is not
//! connected yet, and [`quote_summary`] always returns nothing.
//! Nothing here sends a text, moves money, releases a detail or chooses a recipient.
//! Requirements: AI-001, AI-005, AI-006, AI-008, AI-010, AI-013, AI-014, AI-019, AI-021, AI-023,
//! AI-024, AI-025, AI-028, AI-029, PICK-003.

use laftly_privacy::api::ScrubbedText;
use sqlx::PgConnection;

pub use crate::budget::{
    Admission, Budgets, CARD_EDITS_KEY, CONCEPT_PROMPTS_KEY, CallScope, DAY_CALLS_KEY,
    FOLLOW_UPS_KEY, JOB_CALLS_KEY, PHOTO_CALLS_KEY, PHOTOS_KEY, QUOTE_READS_KEY, READINGS_KEY,
    REWORDS_KEY, REWORDS_PER_QUESTION_KEY, Step, TEXT_CHARS_KEY, admit, read_scoped,
};
pub use crate::budget_purge::purge_budgets;
pub use crate::checklist::{
    ChecklistError, PolicyVersion, ProviderTerms, record_policy_version, record_provider_terms,
    record_terms_submission,
};
pub use crate::health_figures::{AiFigures, ai_figures};
pub use crate::models::{
    AdapterTransport, AiConfig, AiError, BrandedText, DAILY_CAP_KEY, DEFAULT_MODEL, Endpoint,
    Fault, INSTRUCTIONS, INTAKE_READING, Instruction, MODEL_KEY, Reply, TIMEOUT_KEY, Transport,
    calls_today,
};
pub use crate::output_checks::CheckHit;
pub use crate::schemas::{
    IntakeReading, Language, OpenTrades, ScreenHit, Screened, Tag, TextKind, screen_text,
};
pub use crate::service::{AiOff, Intake, IntakeCall, Origin};
pub use crate::switch::{
    AiMode, Missing, SwitchError, WeeklyCounts, ai_mode, missing_records, read_intake,
    set_ai_switch, weekly_counts, zero_retention_in_force,
};
pub use crate::writer::{Document, WriteSources, Written, accept_document, accept_question};
pub use crate::writing::{
    INTAKE_CARD, INTAKE_FOLLOW_UP, INTAKE_PROJECT_FILE, INTAKE_REWORD, WriteCall, WriteKind,
    WriteOff, Writing, write_scoped,
};

/// The categories switched on in the catalog with their job types, for the AI-005 check, read in
/// one statement.
///
/// # Errors
///
/// [`AiError::Database`] when the catalog cannot be read.
pub async fn open_trades(db: &mut PgConnection) -> Result<OpenTrades, AiError> {
    let entries = laftly_catalog::api::enabled_job_types(db)
        .await
        .map_err(|_| AiError::Database)?;
    Ok(OpenTrades::new(entries))
}

/// The AI summary of a business quote: none, for every quote, while AI quote summaries are off,
/// as they are at launch (AI-006, PICK-003). Turning them on needs the owner's recorded
/// decision and the privacy-policy sentence first, then a task that builds the summary.
#[must_use]
pub fn quote_summary(_quote: &ScrubbedText) -> Option<String> {
    None
}
