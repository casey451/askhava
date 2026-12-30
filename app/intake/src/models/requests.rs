//! Reads active jobs and properties and stores request outcomes.
//! Requirements: CARD-001, CARD-023, CON-029, FEE-013, INT-005, INT-009, INT-010, INT-017, INT-019, INT-025, INT-027, INT-029, INT-032, INT-037, INT-038, INT-049, JOB-019, OPS-040, OPS-041, PRIV-008, PRIV-011, PRIV-028.

use super::*;

/// The time of the latest stored answer to `question` in `conversation`, if any.
pub(crate) async fn latest_answer_time(
    db: &mut PgConnection,
    conversation: Uuid,
    question: &str,
) -> Result<Option<Timestamp>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT max(answered_at) FROM intake.intake_answer WHERE conversation_id = $1 \
         AND question_id = $2",
        conversation,
        question
    )
    .fetch_one(db)
    .await
    .map(|t| t.map(|t| t.to_jiff()))
    .map_err(database_failure(IntakeError::Database))
}

/// Whether a question that can be asked more than once in one request is open: it was asked, and
/// its newest ask (`asked`) is later than its newest stored answer (`answered`), so an answer to
/// an earlier ask never closes a later one (INT-027, INT-037).
pub(crate) fn asked_since_answer(asked: Option<Timestamp>, answered: Option<Timestamp>) -> bool {
    asked.is_some_and(|asked| answered.is_none_or(|answered| asked > answered))
}

/// INT-029: consent, SAFE, the emergency choice and the property's area check.
pub(crate) struct ReleaseState {
    pub(crate) consented: bool,
    pub(crate) waiting_safe: bool,
    pub(crate) emergency: bool,
    pub(crate) property: Option<Uuid>,
}

/// INT-005, INT-029: all gates and this request's linked or legacy property together.
pub(crate) async fn release_state(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<ReleaseState, IntakeError> {
    sqlx::query_as!(
        ReleaseState,
        r#"SELECT EXISTS (SELECT 1 FROM intake.consent_record WHERE conversation_id = c.id) AS "consented!",
             EXISTS (SELECT 1 FROM intake.emergency_event WHERE conversation_id = c.id
               AND text_queued_at IS NOT NULL AND safe_at IS NULL) AS "waiting_safe!",
             COALESCE((SELECT choice = 'emergency' FROM intake.intake_answer WHERE conversation_id = c.id
               AND question_id = 'emergency_choice' ORDER BY answered_at DESC, id DESC LIMIT 1), false) AS "emergency!",
             (SELECT p.id FROM intake.property p WHERE p.homeowner_id = c.homeowner_id
               AND (p.id = z.property_id OR (z.property_id IS NULL AND p.created_at >= c.opened_at
                 AND (c.closed_at IS NULL OR p.created_at <= c.closed_at)
                 AND (p.zip IS NULL OR NOT EXISTS (SELECT 1 FROM intake.intake_answer a
                   WHERE a.conversation_id <> c.id AND a.question_id = 'zip_property'
                     AND a.choice = replace(p.id::text, '-', '')))))
               ORDER BY p.created_at DESC, p.id DESC LIMIT 1) AS "property?"
           FROM intake.conversation c LEFT JOIN LATERAL (SELECT choice::uuid AS property_id
             FROM intake.intake_answer WHERE conversation_id = c.id AND question_id = 'zip_property'
             ORDER BY answered_at DESC, id DESC LIMIT 1) z ON true WHERE c.id = $1"#,
        conversation
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))?
    .ok_or(IntakeError::UnknownRequest)
}

/// Locks the homeowner row until the transaction ends, so two messages at once open one job
/// (INT-009).
pub(crate) async fn lock_homeowner(
    db: &mut PgConnection,
    homeowner: Uuid,
) -> Result<(), IntakeError> {
    sqlx::query_scalar!(
        "SELECT id FROM intake.homeowner WHERE id = $1 FOR UPDATE",
        homeowner
    )
    .fetch_one(db)
    .await
    .map(|_| ())
    .map_err(database_failure(IntakeError::Database))
}

/// INT-032, INT-049: use the same lock order as job opening and carrier replies.
/// A missing request is unknown. Check for closure again after any wait.
pub(crate) async fn lock_homeowner_request(
    tx: &mut PgConnection,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    let (homeowner, _) = conversation_state(tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    lock_homeowner(tx, homeowner).await?;
    lock_conversation(tx, conversation).await
}

/// The homeowner and open state of request `conversation`: `None` when it does not exist.
pub(crate) async fn conversation_state(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<(Uuid, bool)>, IntakeError> {
    sqlx::query!(
        "SELECT homeowner_id, closed_at IS NULL AS \"open!\" FROM intake.conversation WHERE id = $1",
        conversation
    )
    .fetch_optional(db)
    .await
    .map(|r| r.map(|r| (r.homeowner_id, r.open)))
    .map_err(database_failure(IntakeError::Database))
}

/// The active job stored under any of `kinds` (`job.<trade>.<property>`) in an open request of
/// the homeowner, if any (INT-009): a closed request never blocks a new job.
pub(crate) async fn active_job(
    db: &mut PgConnection,
    homeowner: Uuid,
    kinds: &[String],
) -> Result<Option<Uuid>, IntakeError> {
    let hex = sqlx::query_scalar!(
        "SELECT a.choice FROM intake.intake_answer a \
         JOIN intake.conversation c ON c.id = a.conversation_id \
         WHERE c.homeowner_id = $1 AND c.closed_at IS NULL AND a.question_id = ANY($2) LIMIT 1",
        homeowner,
        kinds
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(hex.flatten().and_then(|h| Uuid::parse_str(&h).ok()))
}

/// The homeowner's newest job and the time of the homeowner's last message to it (INT-010): the
/// later of the job's opening and the latest `heard` row of its request.
pub(crate) async fn newest_job(
    db: &mut PgConnection,
    homeowner: Uuid,
) -> Result<Option<(Uuid, Timestamp)>, IntakeError> {
    let row = sqlx::query!(
        "SELECT a.choice, GREATEST(a.answered_at, COALESCE((SELECT max(h.answered_at) \
         FROM intake.intake_answer h WHERE h.conversation_id = a.conversation_id \
         AND h.question_id = 'heard'), a.answered_at)) AS \"last!\" \
         FROM intake.intake_answer a JOIN intake.conversation c ON c.id = a.conversation_id \
         WHERE c.homeowner_id = $1 AND c.closed_at IS NULL AND a.question_id LIKE 'job.%' \
         ORDER BY a.answered_at DESC, a.id DESC LIMIT 1",
        homeowner
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(row.and_then(|r| Some((Uuid::parse_str(&r.choice?).ok()?, r.last.to_jiff()))))
}

/// Stores an answer row with no inbound text (a job link): question, choice and time.
pub(crate) async fn insert_plain(
    db: &mut PgConnection,
    conversation: Uuid,
    (question, choice): (&str, &str),
    at: Timestamp,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
         VALUES ($1, $2, $3, $4)",
        conversation,
        question,
        choice,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(IntakeError::Database))
}

/// The IDs of every job the request opened: its job links and its first job (INT-038).
pub(crate) async fn request_jobs(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<Uuid>, IntakeError> {
    let links = sqlx::query_scalar!(
        "SELECT choice FROM intake.intake_answer WHERE conversation_id = $1 AND question_id LIKE 'job.%' \
         UNION SELECT replace(job_id::text, '-', '') FROM intake.conversation WHERE id = $1",
        conversation
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(linked_jobs(links))
}

/// The jobs stored job links name, each once, by ID; a link that is no ID is passed over.
pub(crate) fn linked_jobs(links: Vec<Option<String>>) -> Vec<Uuid> {
    let ids = links.iter().flatten();
    let jobs: std::collections::BTreeSet<Uuid> =
        ids.filter_map(|h| Uuid::parse_str(h).ok()).collect();
    jobs.into_iter().collect()
}

/// Closes request `conversation` at `at` and drops its job links (INT-038); `false` if it was
/// already closed. Its `intake.request_job` rows stay. PRIV-008: a request
/// that opened no job also loses the words held for one under its own ID (`order_dispatch`); once
/// a job opened, the hold is already its kept words, which stay with the job. A text that asks for
/// SAFE and still waits to go is expired: nothing waits for SAFE any more (INT-025).
pub(crate) async fn close_request(
    db: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let done = sqlx::query!(
        "UPDATE intake.conversation SET closed_at = GREATEST($2, opened_at) \
         WHERE id = $1 AND closed_at IS NULL",
        conversation,
        at.to_sqlx() as _
    )
    .execute(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    sqlx::query!(
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1 AND question_id LIKE 'job.%'",
        conversation
    )
    .execute(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    crate::safe_again::expire_asks(db, conversation).await?;
    if request_jobs(db, conversation).await?.is_empty() {
        laftly_quotes::api::purge_job_text(db, conversation)
            .await
            .map_err(|_| IntakeError::Quotes)?;
    }
    Ok(done.rows_affected() > 0)
}

/// Deletes the request's data except its consent record (INT-038, under 13): answers, 911-list
/// events, recruiting demand and the homeowner's property rows. The conversation row stays as
/// the consent record's anchor and holds only IDs and times.
pub(crate) async fn purge_request(
    db: &mut PgConnection,
    conversation: Uuid,
    homeowner: Uuid,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1",
        conversation
    )
    .execute(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    sqlx::query!(
        "DELETE FROM intake.emergency_event WHERE conversation_id = $1",
        conversation
    )
    .execute(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    sqlx::query!(
        "DELETE FROM intake.recruiting_demand WHERE conversation_id = $1",
        conversation
    )
    .execute(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    sqlx::query!(
        "DELETE FROM intake.property WHERE homeowner_id = $1",
        homeowner
    )
    .execute(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(())
}

/// The homeowner's newest property row, if the ZIP and area check made one (INT-009).
pub(crate) async fn latest_property(
    db: &mut PgConnection,
    homeowner: Uuid,
) -> Result<Option<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT id FROM intake.property WHERE homeowner_id = $1 ORDER BY created_at DESC, id DESC LIMIT 1",
        homeowner
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Sets request `conversation`'s first job if it has none (`conversation.job_id`) and records
/// `job` in `intake.request_job`, which a close never drops (CARD-023, FEE-013, PRIV-011).
/// Both job openers (`begin_job`, `order_dispatch`'s `open_job`) call it in their
/// transaction right after the job's `job.%` link, whose time is the row's `opened_at`.
pub(crate) async fn set_first_job(
    db: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.conversation SET job_id = COALESCE(job_id, $2) WHERE id = $1",
        conversation,
        job
    )
    .execute(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    sqlx::query!(
        "INSERT INTO intake.request_job (conversation_id, job_id, opened_at) \
         SELECT $1, $2, COALESCE((SELECT max(answered_at) FROM intake.intake_answer \
         WHERE conversation_id = $1 AND question_id LIKE 'job.%' AND choice = $3), now()) \
         ON CONFLICT (conversation_id, job_id) DO NOTHING",
        conversation,
        job,
        job.simple().to_string()
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(IntakeError::Database))
}

/// Records one request no business covers yet (INT-017, OPS-041).
pub(crate) async fn insert_demand(
    db: &mut PgConnection,
    conversation: Uuid,
    (town, trade, job_type): (&str, &str, Option<&str>),
    at: Timestamp,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.recruiting_demand (conversation_id, town, trade, job_type, created_at) \
         VALUES ($1, $2, $3, $4, $5)",
        conversation,
        town,
        trade,
        job_type,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(IntakeError::Database))
}

/// The recruiting-demand rows of request `conversation`, oldest first (INT-017).
pub(crate) async fn demand_rows(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<RecruitingDemandRow>, IntakeError> {
    let rows = sqlx::query!(
        "SELECT id, conversation_id, town, trade, job_type, created_at \
         FROM intake.recruiting_demand WHERE conversation_id = $1 ORDER BY created_at, id",
        conversation
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| RecruitingDemandRow {
            id: r.id,
            conversation_id: r.conversation_id,
            town: r.town,
            trade: r.trade,
            job_type: r.job_type,
            created_at: r.created_at.to_jiff(),
        })
        .collect())
}

/// The homeowner's vault contact ID and the language code of request `conversation`, the
/// recipient of its no-reply texts (INT-019); `None` when it does not exist.
pub(crate) async fn recipient(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<(Uuid, String)>, IntakeError> {
    sqlx::query!(
        "SELECT h.contact_id, c.language FROM intake.conversation c \
         JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE c.id = $1",
        conversation
    )
    .fetch_optional(db)
    .await
    .map(|r| r.map(|r| (r.contact_id, r.language)))
    .map_err(database_failure(IntakeError::Database))
}

/// The open request that opened job `job` and its homeowner, if any (JOB-019's close button).
pub(crate) async fn request_of_job(
    db: &mut PgConnection,
    job: Uuid,
) -> Result<Option<(Uuid, Uuid)>, IntakeError> {
    sqlx::query!(
        "SELECT c.id, c.homeowner_id FROM intake.conversation c WHERE c.closed_at IS NULL \
         AND (c.job_id = $1 OR EXISTS (SELECT 1 FROM intake.intake_answer a \
         WHERE a.conversation_id = c.id AND a.question_id LIKE 'job.%' AND a.choice = $2))",
        job,
        job.simple().to_string()
    )
    .fetch_optional(db)
    .await
    .map(|r| r.map(|r| (r.id, r.homeowner_id)))
    .map_err(database_failure(IntakeError::Database))
}

/// Marks job `job` of request `conversation` paused by the homeowner from inbox row `inbox` at
/// `at` (CON-029, migration `0076_intake_optout_jobs.sql`); a job already paused keeps its pause.
/// Returns whether a pause row was inserted (`false` for a job already paused).
pub(crate) async fn insert_pause(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    inbox: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.homeowner_pause (conversation_id, job_id, inbox_id, paused_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (job_id) WHERE ended_at IS NULL DO NOTHING",
        conversation,
        job,
        inbox,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected() > 0)
    .map_err(database_failure(IntakeError::Database))
}

/// Whether job `job` has an open homeowner pause (CON-029).
pub(crate) async fn is_paused(db: &mut PgConnection, job: Uuid) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.homeowner_pause \
         WHERE job_id = $1 AND ended_at IS NULL) AS \"paused!\"",
        job
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// `intake.golden_result` (`0083_intake_golden_result.sql`): one golden-set run per catalog
/// version, counts only (OPS-040).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoldenResultRow {
    /// The catalog version the run was made for.
    pub catalog_version: String,
    /// The rows run.
    pub rows_total: i32,
    /// The rows that reached the right trade, job type and first question with no human.
    pub rows_right: i32,
    /// When it ran.
    pub ran_at: Timestamp,
}

/// Stores one run unless `version` already has one; true when stored (OPS-040).
pub(crate) async fn insert_golden(
    db: &mut PgConnection,
    row: &GoldenResultRow,
) -> Result<bool, IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.golden_result (catalog_version, rows_total, rows_right, ran_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (catalog_version) DO NOTHING",
        row.catalog_version,
        row.rows_total,
        row.rows_right,
        row.ran_at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
    .map_err(database_failure(IntakeError::Database))
}

/// Whether `intake.golden_result` already holds a run for `version` (OPS-040).
pub(crate) async fn golden_exists(
    db: &mut PgConnection,
    version: &str,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.golden_result WHERE catalog_version = $1) AS \"stored!\"",
        version
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// INT-049, PRIV-028: stores the homeowner's property with the vault contact, the town and the
/// 5-digit ZIP; never an address. Returns the property ID for the request's area check.
pub(crate) async fn insert_property(
    db: &mut PgConnection,
    (homeowner, contact): (Uuid, Uuid),
    (town, zip): (&str, &str),
    at: Timestamp,
) -> Result<Uuid, IntakeError> {
    sqlx::query_scalar!(
        "INSERT INTO intake.property (homeowner_id, contact_id, town, zip, created_at) \
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
        homeowner,
        contact,
        town,
        zip,
        at.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// INT-049, CARD-001: read the town of the exact property selected by [`release_state`].
pub(crate) async fn property_town(
    db: &mut PgConnection,
    property: Uuid,
) -> Result<Option<String>, IntakeError> {
    sqlx::query_scalar!("SELECT town FROM intake.property WHERE id = $1", property)
        .fetch_optional(db)
        .await
        .map_err(database_failure(IntakeError::Database))
}
