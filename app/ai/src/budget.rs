//! AI-028's per-step call budgets below the AI-021 daily cap, and the pool-taking reading entry
//! the app calls (AI-021, AI-028, AI-029, D-1154, D-1757, D-2038, D-7244).
//!
//! A call is for one [`CallScope`]: the request (conversation), its job, the homeowner's vault
//! contact and the [`Step`]. [`admit`] reserves the step's budgets (and the per-day and per-job
//! backstops) in one short transaction, each reservation one statement that adds a use only while
//! the budget has room, so concurrent calls (a replayed webhook among them) never pass a budget
//! together; a refusal rolls back every reservation, makes no call and records outcome `budget`;
//! it still counts as a use of those budgets for the daily purge (`touch`, D-7658).
//! Only then is the AI-021 slot of the Arizona day reserved, so a `budget` refusal never takes a
//! cap slot. The card call has no budget but its EDIT count and no backstop; a quote read has its
//! own budget per business per job and no backstop. [`read_scoped`] reads the AI-008 switch, the
//! budgets and the cap each on its own short connection, awaits the provider with no connection
//! held, then takes one again to record the call (AI-029).

use laftly_core::api::{Environment, SettingsError};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{self, AiConfig, AiError, CallRow, INTAKE_READING, Transport, number};
use crate::service::{self, AiOff, Intake, IntakeCall, Origin};
use crate::switch::{AiMode, ai_mode};

/// Readings per inbound message (AI-028, AI-011); default 2.
pub const READINGS_KEY: &str = "LAFTLY_AI_READINGS_PER_MESSAGE";
/// Rewords per question-bank question (AI-028); default 1.
pub const REWORDS_PER_QUESTION_KEY: &str = "LAFTLY_AI_REWORDS_PER_QUESTION";
/// Rewords per request (AI-028, INT-039); default 8.
pub const REWORDS_KEY: &str = "LAFTLY_AI_REWORDS";
/// Follow-ups per request (AI-028); default 1.
pub const FOLLOW_UPS_KEY: &str = "LAFTLY_AI_FOLLOW_UPS";
/// EDITs of the card and project file per job (AI-028, INT-041); default 3.
pub const CARD_EDITS_KEY: &str = "LAFTLY_AI_CARD_EDITS";
/// Concept-image prompts per request (AI-028, INT-046); default 4.
pub const CONCEPT_PROMPTS_KEY: &str = "LAFTLY_AI_CONCEPT_PROMPTS";
/// Screening calls per photo (AI-028, AI-016); default 2.
pub const PHOTO_CALLS_KEY: &str = "LAFTLY_AI_PHOTO_CALLS";
/// Screened photos per request (AI-028, AI-016); default 3.
pub const PHOTOS_KEY: &str = "LAFTLY_AI_PHOTOS";
/// Calls per homeowner contact per Arizona day, the card excepted (AI-028); default 40.
pub const DAY_CALLS_KEY: &str = "LAFTLY_AI_DAY_CALLS";
/// Calls per job, the card and quote reads excepted (AI-028); default 60.
pub const JOB_CALLS_KEY: &str = "LAFTLY_AI_JOB_CALLS";
/// Quote reads per business per job (AI-028, PICK-006); default 3.
pub const QUOTE_READS_KEY: &str = "LAFTLY_AI_QUOTE_READS";
/// Characters of a scrubbed message sent to the AI (AI-028); default 1,600.
pub const TEXT_CHARS_KEY: &str = "LAFTLY_AI_TEXT_CHARS";

/// AI-028's numbers, every one a setting (D-1154).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budgets {
    readings: i32,
    rewords_per_question: i32,
    rewords: i32,
    follow_ups: i32,
    card_edits: i32,
    concept_prompts: i32,
    photo_calls: i32,
    photos: i32,
    day_calls: i32,
    job_calls: i32,
    quote_reads: i32,
    text_chars: i32,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            readings: 2,
            rewords_per_question: 1,
            rewords: 8,
            follow_ups: 1,
            card_edits: 3,
            concept_prompts: 4,
            photo_calls: 2,
            photos: 3,
            day_calls: 40,
            job_calls: 60,
            quote_reads: 3,
            text_chars: 1600,
        }
    }
}

impl Budgets {
    /// Sets the budget named `name` (each 1 to 1,000, the characters 1 to 100,000) and answers
    /// true, or answers false for a name that is no budget (AI-028).
    pub(crate) fn set(&mut self, name: &str, value: &str) -> Result<bool, SettingsError> {
        let (key, slot) = match name {
            READINGS_KEY => (READINGS_KEY, &mut self.readings),
            REWORDS_PER_QUESTION_KEY => (REWORDS_PER_QUESTION_KEY, &mut self.rewords_per_question),
            REWORDS_KEY => (REWORDS_KEY, &mut self.rewords),
            FOLLOW_UPS_KEY => (FOLLOW_UPS_KEY, &mut self.follow_ups),
            CARD_EDITS_KEY => (CARD_EDITS_KEY, &mut self.card_edits),
            CONCEPT_PROMPTS_KEY => (CONCEPT_PROMPTS_KEY, &mut self.concept_prompts),
            PHOTO_CALLS_KEY => (PHOTO_CALLS_KEY, &mut self.photo_calls),
            PHOTOS_KEY => (PHOTOS_KEY, &mut self.photos),
            DAY_CALLS_KEY => (DAY_CALLS_KEY, &mut self.day_calls),
            JOB_CALLS_KEY => (JOB_CALLS_KEY, &mut self.job_calls),
            QUOTE_READS_KEY => (QUOTE_READS_KEY, &mut self.quote_reads),
            TEXT_CHARS_KEY => {
                self.text_chars = number(TEXT_CHARS_KEY, value, 100_000)?;
                return Ok(true);
            }
            _ => return Ok(false),
        };
        *slot = number(key, value, 1_000)?;
        Ok(true)
    }

    /// The most characters of a scrubbed message sent to the AI (AI-028).
    #[must_use]
    pub fn text_chars(&self) -> usize {
        usize::try_from(self.text_chars).unwrap_or(usize::MAX)
    }
}

/// The step an AI call is for (AI-028).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<'a> {
    /// A reading of inbound message `message` (AI-011).
    Reading {
        /// The inbound message's ID.
        message: Uuid,
    },
    /// A reword of question-bank question `question` (INT-039).
    Reword {
        /// The bank question's ID.
        question: &'a str,
    },
    /// The request's follow-up question.
    FollowUp,
    /// The job card, first or after an EDIT (INT-041): never under a backstop.
    Card,
    /// The project file, first or after an EDIT (INT-041).
    ProjectFile,
    /// A concept-image prompt (INT-046).
    ConceptPrompt,
    /// A screening call for photo `photo` (AI-016).
    PhotoScreen {
        /// The photo's ID.
        photo: Uuid,
    },
    /// A read of business `business`'s quote (PICK-006): its own budget, never the job's.
    QuoteRead {
        /// The quoting business.
        business: Uuid,
    },
}

impl Step<'_> {
    /// The `ai.call_stat.step` code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Reading { .. } => "reading",
            Self::Reword { .. } => "reword",
            Self::FollowUp => "follow_up",
            Self::Card => "card",
            Self::ProjectFile => "project_file",
            Self::ConceptPrompt => "concept_prompt",
            Self::PhotoScreen { .. } => "photo_screen",
            Self::QuoteRead { .. } => "quote_read",
        }
    }

    /// The job code and instruction version a refused call is recorded under: the reading's
    /// instruction, or the step code where no instruction is built yet (AI-015, AI-024).
    fn names(&self) -> (&'static str, &'static str) {
        match self {
            Self::Reading { .. } => (INTAKE_READING.job, INTAKE_READING.version),
            other => (other.code(), "none"),
        }
    }
}

/// What one AI call is for, passed beside [`IntakeCall`] (AI-028, D-7244).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallScope<'a> {
    /// The request (conversation) the call is for.
    pub conversation: Uuid,
    /// The job, if one is open; per-job budgets fall back to the request without one.
    pub job: Option<Uuid>,
    /// The homeowner's vault contact: a verified web-chat session and her texts share it.
    pub contact: Option<Uuid>,
    /// The step.
    pub step: Step<'a>,
}

/// One single-statement reservation: `key` gains a use only while below `limit`; a `daily` key
/// is suffixed with the Arizona date; `first_only` is reserved only when the reservation before
/// it was that key's first use.
struct Reserve {
    key: String,
    limit: i32,
    daily: bool,
    first_only: bool,
}

fn reserve(key: String, limit: i32) -> Reserve {
    Reserve {
        key,
        limit,
        daily: false,
        first_only: false,
    }
}

impl CallScope<'_> {
    /// The record (per job, or per request without a job) the per-job budgets count on.
    fn job_or_request(&self) -> Uuid {
        self.job.unwrap_or(self.conversation)
    }

    /// The step's own reservations (AI-028).
    fn step_reservations(&self, b: &Budgets) -> Vec<Reserve> {
        let (c, j) = (self.conversation, self.job_or_request());
        match self.step {
            Step::Reading { message } => vec![reserve(format!("reading:{message}"), b.readings)],
            Step::Reword { question } => vec![
                reserve(format!("reword:{c}:{question}"), b.rewords_per_question),
                reserve(format!("rewords:{c}"), b.rewords),
            ],
            Step::FollowUp => vec![reserve(format!("follow_up:{c}"), b.follow_ups)],
            Step::Card => vec![reserve(format!("card:{j}"), 1 + b.card_edits)],
            Step::ProjectFile => vec![reserve(format!("project_file:{j}"), 1 + b.card_edits)],
            Step::ConceptPrompt => vec![reserve(format!("concept:{c}"), b.concept_prompts)],
            Step::PhotoScreen { photo } => vec![
                reserve(format!("photo:{photo}"), b.photo_calls),
                Reserve {
                    first_only: true,
                    ..reserve(format!("photos:{c}"), b.photos)
                },
            ],
            Step::QuoteRead { business } => {
                vec![reserve(format!("quote:{j}:{business}"), b.quote_reads)]
            }
        }
    }

    /// The step's reservations, then the per-day and per-job backstops, which never land on the
    /// card or a quote read (AI-028).
    fn reservations(&self, b: &Budgets) -> Vec<Reserve> {
        let mut list = self.step_reservations(b);
        if !matches!(self.step, Step::Card | Step::QuoteRead { .. }) {
            let who = self.contact.unwrap_or(self.conversation);
            list.push(Reserve {
                daily: true,
                ..reserve(format!("day:{who}"), b.day_calls)
            });
            list.push(reserve(
                format!("job:{}", self.job_or_request()),
                b.job_calls,
            ));
        }
        list
    }
}

/// Whether a call may go ahead (AI-021, AI-028).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// The budgets and a daily-cap slot are reserved: make the call.
    Admitted,
    /// A budget is spent: no call, outcome `budget` recorded; run the AI-off path, say nothing.
    Budget,
    /// The daily cap is reached: no call, outcome `daily_cap` recorded.
    DailyCap,
}

/// Adds one use to `key` only while it is below `limit`, in one statement; answers the new count,
/// or none when the budget had no room (AI-028, AI-029, D-1757).
pub(crate) async fn reserve_one(
    db: &mut PgConnection,
    key: &str,
    limit: i32,
    daily: bool,
) -> Result<Option<i32>, AiError> {
    sqlx::query_scalar!(
        r#"INSERT INTO ai.call_budget (key, used)
           VALUES ($1 || CASE WHEN $3 THEN ':' || (now() AT TIME ZONE 'America/Phoenix')::date::text
                                ELSE '' END, 1)
           ON CONFLICT (key) DO UPDATE SET used = ai.call_budget.used + 1, last_used_at = now()
             WHERE ai.call_budget.used < $2
           RETURNING used"#,
        key,
        limit,
        daily
    )
    .fetch_optional(db)
    .await
    .map_err(|_| AiError::Database)
}

/// Reserves every item of `list` in one short transaction, or none of them (AI-028, AI-029).
async fn reserve_all(db: &mut PgConnection, list: &[Reserve]) -> Result<bool, AiError> {
    let mut tx = db.begin().await.map_err(|_| AiError::Database)?;
    let mut last = 1;
    for item in list {
        if item.first_only && last != 1 {
            continue;
        }
        match reserve_one(&mut tx, &item.key, item.limit, item.daily).await? {
            Some(used) => last = used,
            None => {
                tx.rollback().await.map_err(|_| AiError::Database)?;
                touch(db, list).await?;
                return Ok(false);
            }
        }
    }
    tx.commit().await.map_err(|_| AiError::Database)?;
    Ok(true)
}

/// D-7658: a refused call is a use too, so a spent budget that is still asked for never ages out
/// (PRIV-010) and starts again. Marks every budget of `list` as used now, on its own, at most once
/// a day per row, so a flood of refused calls writes nothing more; a row another call holds is
/// skipped, never waited for. A `daily` key ends with its day and needs no mark.
async fn touch(db: &mut PgConnection, list: &[Reserve]) -> Result<(), AiError> {
    let keys: Vec<String> = list
        .iter()
        .filter(|item| !item.daily)
        .map(|item| item.key.clone())
        .collect();
    sqlx::query!(
        "UPDATE ai.call_budget SET last_used_at = now() WHERE key IN \
         (SELECT key FROM ai.call_budget WHERE key = ANY ($1) \
         AND last_used_at < now() - interval '1 day' FOR UPDATE SKIP LOCKED)",
        &keys
    )
    .execute(db)
    .await
    .map(drop)
    .map_err(|_| AiError::Database)
}

/// Takes one pool connection for a short step (AI-029).
pub(crate) async fn connection(
    pool: &PgPool,
) -> Result<sqlx::pool::PoolConnection<sqlx::Postgres>, AiError> {
    pool.acquire().await.map_err(|_| AiError::Database)
}

/// The record of a call that was not made, with its scope (AI-024, AI-028).
fn refused<'a>(config: &'a AiConfig, scope: &CallScope<'_>, cap: bool) -> CallRow<'a> {
    let subject = match scope.step {
        Step::Reading { message } => message,
        _ => scope.conversation,
    };
    let mut row = CallRow::new(subject, scope.step.names(), config.model());
    row.outcome = if cap { "daily_cap" } else { "budget" };
    row.alert = cap.then_some("ai.daily_cap");
    row.with_scope(scope)
}

/// Reserves the call's AI-028 budgets, then its AI-021 slot, each on its own short connection;
/// a refusal makes no call and is recorded (`budget` or `daily_cap`, the latter alerting once a
/// day). Every AI call the app makes passes here first (AI-021, AI-028, AI-029, D-1757).
///
/// # Errors
///
/// [`AiError::Database`] when a reservation or the record cannot be written.
pub async fn admit(
    pool: &PgPool,
    config: &AiConfig,
    scope: &CallScope<'_>,
) -> Result<Admission, AiError> {
    let list = scope.reservations(config.budgets());
    if !reserve_all(&mut *connection(pool).await?, &list).await? {
        let row = refused(config, scope, false);
        service::record(&mut *connection(pool).await?, &row, None).await?;
        return Ok(Admission::Budget);
    }
    if !models::admit_call(&mut *connection(pool).await?, config).await? {
        let row = refused(config, scope, true);
        service::record(&mut *connection(pool).await?, &row, None).await?;
        return Ok(Admission::DailyCap);
    }
    Ok(Admission::Admitted)
}

/// Reads one scrubbed inbound message for the app (AI-008, AI-021, AI-028, AI-029): the AI-008
/// switch through [`ai_mode`], no call for an unverified web chat, then [`admit`]; the provider
/// is awaited with no connection held, and the call is recorded with its scope on a new one.
///
/// # Errors
///
/// [`AiError::Database`] when a read, a reservation or the record fails.
pub async fn read_scoped<T: Transport>(
    pool: &PgPool,
    (transport, config, env): (&T, &AiConfig, Environment),
    call: &IntakeCall<'_>,
    scope: &CallScope<'_>,
) -> Result<Intake, AiError> {
    if ai_mode(&mut *connection(pool).await?, env).await? == AiMode::KeywordOnly {
        return Ok(Intake::AiOff(AiOff::SwitchOff));
    }
    if call.origin
        == (Origin::WebChat {
            code_verified: false,
        })
    {
        return Ok(Intake::AiOff(AiOff::NotVerified));
    }
    match admit(pool, config, scope).await? {
        Admission::Budget => return Ok(Intake::AiOff(AiOff::Budget)),
        Admission::DailyCap => return Ok(Intake::AiOff(AiOff::DailyCap)),
        Admission::Admitted => {}
    }
    let (row, result) = service::call(transport, config, call).await;
    let row = row.with_scope(scope);
    service::record(&mut *connection(pool).await?, &row, result.as_ref().ok()).await?;
    Ok(result.map_or(Intake::AiOff(AiOff::CallEnded), Intake::Reading))
}
