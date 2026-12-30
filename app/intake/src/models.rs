//! Row types and queries of the `intake` database tables.
//!
//! Every row holds IDs, codes and times only, never a phone, a name, an address or a homeowner's
//! words: those live in the vault and in `quotes`.
//! A request's steps and answers are `intake_answer` rows, where the newest row of a question wins.
//! `lock_homeowner` is the lock every writer that opens or changes a request takes first.
//! Requirements: CON-029, INT-049, PRIV-001, PRIV-028.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use sqlx::PgConnection;
use sqlx::types::Uuid;

/// Why an intake call failed. No variant carries a value from a message, so an error
/// can be logged.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IntakeError {
    /// The card approval timer needs a positive wait that fits on the clock.
    #[error("invalid card approval wait")]
    InvalidCardWait,
    /// A database call failed.
    #[error("intake database call failed")]
    Database,
    /// A compiled-in text template is missing or broken.
    #[error("intake text template failed")]
    Template,
    /// The outbox refused or failed to queue a text.
    #[error("intake could not queue a text")]
    Outbox,
    /// The audit row could not be written (JOB-005).
    #[error("intake audit row failed")]
    Audit,
    /// No request has the given ID.
    #[error("intake request not found")]
    UnknownRequest,
    /// A trade code is not a catalog code (lower case letters, digits and underscores).
    #[error("intake trade code is not valid")]
    BadTrade,
    /// A town code is not a catalog town code (lower case letters, digits and underscores).
    #[error("intake town code is not valid")]
    BadTown,
    /// The jobs module could not create the job.
    #[error("intake could not create a job")]
    Job,
    /// The vault could not store the name and address.
    #[error("intake could not store the name and address")]
    Vault,
    /// The compiled-in question bank or golden set did not load.
    #[error("intake catalog files failed to load")]
    Catalog,
    /// The quotes module could not read the quotes or build the LIST text (TXT-031).
    #[error("intake could not read the quotes")]
    Quotes,
    /// The `ops` alert could not be raised (INT-023's call-back).
    #[error("intake could not raise an alert")]
    Alert,
    /// The card sender found no stored card to send, so its task fails and retries.
    #[error("intake found no stored card to send")]
    NoStoredCard,
    /// The consent guard refused a request text: no consent record lets it go (CON-005, CON-021);
    /// nothing is queued.
    #[error("intake request has no consent for this text")]
    NoConsent,
    /// The page's photo could not be cleaned, sealed or stored; not a database error.
    #[error("intake could not store the photo")]
    Photo,
}

/// `intake.homeowner`: one person by vault contact ID. The phone, name and address are in the
/// vault (`privacy`), so nothing here says who the person is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeownerRow {
    /// Row ID.
    pub id: Uuid,
    /// The vault contact (`privacy.contact`), never the number.
    pub contact_id: Uuid,
    /// When the first request made the row.
    pub created_at: Timestamp,
}

/// `intake.property`: only the vault contact ID, the town and the 5-digit ZIP (PRIV-028, INT-049).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyRow {
    /// Row ID.
    pub id: Uuid,
    /// The homeowner.
    pub homeowner_id: Uuid,
    /// The vault contact holding the address.
    pub contact_id: Uuid,
    /// The catalog town code.
    pub town: String,
    /// The 5-digit ZIP of the home; none on rows written before the ZIP question.
    pub zip: Option<String>,
    /// When it was recorded.
    pub created_at: Timestamp,
}

/// `intake.conversation`: one request's conversation and its consent text (CON-026, CON-027).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationRow {
    /// Row ID, the subject of its consent text's outbox key.
    pub id: Uuid,
    /// The homeowner.
    pub homeowner_id: Uuid,
    /// The `jobs.job` once opened.
    pub job_id: Option<Uuid>,
    /// `en` or `es`, the consent text's language (CON-026).
    pub language: String,
    /// The `messaging.inbox` row that opened it.
    pub first_inbox_id: Uuid,
    /// The consent template sent (CON-031); the consent-text version is in the consent record.
    pub consent_template: String,
    /// When the consent text was queued, in the transaction that opened the request.
    pub consent_sent_at: Timestamp,
    /// When the request opened.
    pub opened_at: Timestamp,
    /// When it closed; at most one open per homeowner.
    pub closed_at: Option<Timestamp>,
}

/// `intake.consent_record`: one consent (CON-005, CON-022), append-only; `receive_text` writes its
/// `sms` rows (carrier inbound only) and the web chat's code check its `web_chat` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentRecordRow {
    /// Row ID.
    pub id: Uuid,
    /// The homeowner.
    pub homeowner_id: Uuid,
    /// The request.
    pub conversation_id: Uuid,
    /// `sms` or `web_chat`.
    pub channel: String,
    /// The inbound text (channel `sms`).
    pub inbox_id: Option<Uuid>,
    /// The web-chat session (channel `web_chat`, CON-025).
    pub web_chat_session: Option<Uuid>,
    /// The consent-text version shown.
    pub consent_version: String,
    /// When consent was given.
    pub consented_at: Timestamp,
}

/// `intake.terms_acceptance`: one homeowner terms acceptance at a pick (TERMS-016, TERMS-033).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermsAcceptanceRow {
    /// Row ID.
    pub id: Uuid,
    /// The homeowner.
    pub homeowner_id: Uuid,
    /// The request.
    pub conversation_id: Uuid,
    /// The pick that accepted; one acceptance per pick.
    pub pick_id: Uuid,
    /// The document code, such as `homeowner_terms`.
    pub document: String,
    /// The terms version.
    pub version: String,
    /// SHA256 of the exact published text, 64 lower-case hex digits.
    pub text_sha256: String,
    /// `en` or `es`.
    pub language: String,
    /// `quote_page` or `text_pick`.
    pub channel: String,
    /// The assent line shown beside the pick.
    pub assent_line: String,
    /// The inbound "<number> YES" text (channel `text_pick` only).
    pub inbox_id: Option<Uuid>,
    /// When the pick accepted.
    pub accepted_at: Timestamp,
}

/// `intake.intake_answer`: one answer to one question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntakeAnswerRow {
    /// Row ID.
    pub id: Uuid,
    /// The request.
    pub conversation_id: Uuid,
    /// The question bank ID.
    pub question_id: String,
    /// The option code chosen, if a choice.
    pub choice: Option<String>,
    /// The inbound text that answered.
    pub inbox_id: Option<Uuid>,
    /// When it was answered.
    pub answered_at: Timestamp,
}

/// `intake.emergency_event`: one 911-list match (INT-004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmergencyEventRow {
    /// Row ID.
    pub id: Uuid,
    /// The request, once known.
    pub conversation_id: Option<Uuid>,
    /// The inbound text that matched.
    pub inbox_id: Uuid,
    /// The list entry code that matched.
    pub matched: String,
    /// When the 911 text was queued.
    pub text_queued_at: Option<Timestamp>,
    /// When the person replied SAFE (INT-005).
    pub safe_at: Option<Timestamp>,
    /// When it was recorded.
    pub created_at: Timestamp,
}

/// `intake.recruiting_demand`: a request no business covers yet (OPS-041).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecruitingDemandRow {
    /// Row ID.
    pub id: Uuid,
    /// The request.
    pub conversation_id: Uuid,
    /// The town code.
    pub town: String,
    /// The trade code.
    pub trade: String,
    /// The job type code, if known.
    pub job_type: Option<String>,
    /// When it was recorded.
    pub created_at: Timestamp,
}

/// The open conversation of the homeowner with vault contact `contact`, if any.
pub(crate) async fn open_conversation(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Option<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE h.contact_id = $1 AND c.closed_at IS NULL",
        contact
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// The homeowner row for `contact`, made at `now` if new.
pub(crate) async fn homeowner_for(
    db: &mut PgConnection,
    contact: Uuid,
    now: Timestamp,
) -> Result<Uuid, IntakeError> {
    // Keep the turn lock without rewriting the row. The upsert still covers two first contacts.
    if let Some(id) = crate::web_chat::lock_homeowner_of(db, contact).await? {
        return Ok(id);
    }
    sqlx::query_scalar!(
        "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, $2) \
         ON CONFLICT (contact_id) DO UPDATE SET contact_id = EXCLUDED.contact_id RETURNING id",
        contact,
        now.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Opens a request with its consent text queued now; `None` when one is already open (CON-027).
pub(crate) async fn open(
    db: &mut PgConnection,
    (homeowner, inbox): (Uuid, Uuid),
    (language, template): (&str, &str),
    now: Timestamp,
) -> Result<Option<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        "INSERT INTO intake.conversation \
         (homeowner_id, language, first_inbox_id, consent_template, consent_sent_at, opened_at) \
         VALUES ($1, $2, $3, $4, $5, $5) \
         ON CONFLICT (homeowner_id) WHERE closed_at IS NULL DO NOTHING RETURNING id",
        homeowner,
        language,
        inbox,
        template,
        now.to_sqlx() as _
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// One conversation row by ID.
pub(crate) async fn conversation(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<ConversationRow>, IntakeError> {
    Ok(conversations(db, &[id]).await?.pop())
}

/// The conversation rows of `ids`, oldest first; an unknown ID is left out.
pub(crate) async fn conversations(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<ConversationRow>, IntakeError> {
    let rows = sqlx::query!(
        "SELECT id, homeowner_id, job_id, language, first_inbox_id, consent_template, \
         consent_sent_at, opened_at, closed_at FROM intake.conversation WHERE id = ANY($1) \
         ORDER BY opened_at, id",
        ids
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let rows = rows.into_iter().map(|r| ConversationRow {
        id: r.id,
        homeowner_id: r.homeowner_id,
        job_id: r.job_id,
        language: r.language,
        first_inbox_id: r.first_inbox_id,
        consent_template: r.consent_template,
        consent_sent_at: r.consent_sent_at.to_jiff(),
        opened_at: r.opened_at.to_jiff(),
        closed_at: r.closed_at.map(|t| t.to_jiff()),
    });
    Ok(rows.collect())
}

/// Stores the SMS consent of request `conversation`, given by inbound text `inbox` (CON-005).
pub(crate) async fn record_consent(
    db: &mut PgConnection,
    (homeowner, conversation, inbox): (Uuid, Uuid, Uuid),
    version: &str,
    at: Timestamp,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.consent_record \
         (homeowner_id, conversation_id, channel, inbox_id, consent_version, consented_at) \
         VALUES ($1, $2, 'sms', $3, $4, $5)",
        homeowner,
        conversation,
        inbox,
        version,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(IntakeError::Database))
}

/// The consent records of request `conversation`, oldest first (CON-005, CON-007).
pub(crate) async fn consent_records(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<ConsentRecordRow>, IntakeError> {
    consent_records_of(db, &[conversation]).await
}

/// The consent records of every request of `conversations`, oldest first (CON-022).
pub(crate) async fn consent_records_of(
    db: &mut PgConnection,
    conversations: &[Uuid],
) -> Result<Vec<ConsentRecordRow>, IntakeError> {
    let rows = sqlx::query!(
        "SELECT id, homeowner_id, conversation_id, channel, inbox_id, web_chat_session, \
         consent_version, consented_at FROM intake.consent_record WHERE conversation_id = ANY($1) \
         ORDER BY consented_at, id",
        conversations
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| ConsentRecordRow {
            id: r.id,
            homeowner_id: r.homeowner_id,
            conversation_id: r.conversation_id,
            channel: r.channel,
            inbox_id: r.inbox_id,
            web_chat_session: r.web_chat_session,
            consent_version: r.consent_version,
            consented_at: r.consented_at.to_jiff(),
        })
        .collect())
}

/// Whether vault contact `contact` is a homeowner with an `sms` consent record, her own first
/// inbound text; a `web_chat` record never counts (CON-021, CON-005).
pub(crate) async fn contact_consented(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.consent_record r \
         JOIN intake.homeowner h ON h.id = r.homeowner_id \
         WHERE h.contact_id = $1 AND r.channel = 'sms') AS \"ok!\"",
        contact
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Whether request `conversation` has an `sms` consent record of its own, the one predicate that
/// lets a request be texted (CON-005, CON-007, CON-021); a `web_chat` record never counts.
pub(crate) async fn sms_consented(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.consent_record \
         WHERE conversation_id = $1 AND channel = 'sms') AS \"ok!\"",
        conversation
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Locks request `conversation`'s row until the transaction ends (`SELECT ... FOR UPDATE`), so two
/// racing first texts into a web-opened request append one `sms` record; true while it
/// is still open.
pub(crate) async fn lock_conversation(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT closed_at IS NULL AS \"open!\" FROM intake.conversation WHERE id = $1 FOR UPDATE",
        conversation
    )
    .fetch_optional(db)
    .await
    .map(|open| open.unwrap_or(false))
    .map_err(database_failure(IntakeError::Database))
}

/// One terms acceptance's stored values, the request first (TERMS-033).
pub(crate) struct NewAcceptance<'a> {
    pub(crate) conversation: Uuid,
    pub(crate) pick: Uuid,
    pub(crate) document: &'a str,
    pub(crate) version: &'a str,
    pub(crate) text_sha256: &'a str,
    pub(crate) language: &'a str,
    pub(crate) channel: &'a str,
    pub(crate) assent_line: &'a str,
    pub(crate) inbox: Option<Uuid>,
    pub(crate) at: Timestamp,
}

/// Stores one acceptance; `false` when the pick's acceptance is already stored (TERMS-016).
pub(crate) async fn insert_acceptance(
    db: &mut PgConnection,
    a: &NewAcceptance<'_>,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "INSERT INTO intake.terms_acceptance (homeowner_id, conversation_id, pick_id, document, \
         version, text_sha256, language, channel, assent_line, inbox_id, accepted_at) \
         SELECT homeowner_id, id, $2, $3, $4, $5, $6, $7, $8, $9, $10 \
         FROM intake.conversation WHERE id = $1 ON CONFLICT (pick_id) DO NOTHING RETURNING id",
        a.conversation,
        a.pick,
        a.document,
        a.version,
        a.text_sha256,
        a.language,
        a.channel,
        a.assent_line,
        a.inbox,
        a.at.to_sqlx() as _
    )
    .fetch_optional(db)
    .await
    .map(|row| row.is_some())
    .map_err(database_failure(IntakeError::Database))
}

/// The terms acceptances of request `conversation`, oldest first (TERMS-016).
pub(crate) async fn acceptances(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<TermsAcceptanceRow>, IntakeError> {
    let rows = sqlx::query!(
        "SELECT id, homeowner_id, conversation_id, pick_id, document, version, text_sha256, \
         language, channel, assent_line, inbox_id, accepted_at FROM intake.terms_acceptance \
         WHERE conversation_id = $1 ORDER BY accepted_at, id",
        conversation
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| TermsAcceptanceRow {
            id: r.id,
            homeowner_id: r.homeowner_id,
            conversation_id: r.conversation_id,
            pick_id: r.pick_id,
            document: r.document,
            version: r.version,
            text_sha256: r.text_sha256,
            language: r.language,
            channel: r.channel,
            assent_line: r.assent_line,
            inbox_id: r.inbox_id,
            accepted_at: r.accepted_at.to_jiff(),
        })
        .collect())
}

/// How the INT-004 warning of a SAFE hold was issued (`intake.emergency_event.warned_by`,
/// migration 0219; INT-004, INT-005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Warned {
    /// The INT-004 text was queued in the outbox.
    Text,
    /// The INT-004 words were shown on the web chat page; no outbox or email row.
    Page,
    /// The consent guard refused the text: the hold is kept and a call-back alert raised.
    None,
}

impl Warned {
    /// The stored code.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Page => "page",
            Self::None => "none",
        }
    }
}

/// Records one emergency-list event of inbound text `inbox` (INT-004, INT-037): `matched` is the
/// 911-list code or `beep_question`; `hold` when this event starts a SAFE hold, with the time the
/// INT-004 warning was issued (`text_queued_at`) and how (`warned_by`). Once per inbound
/// text.
pub(crate) async fn insert_event(
    db: &mut PgConnection,
    (conversation, inbox): (Uuid, Uuid),
    matched: &str,
    hold: Option<(Timestamp, Warned)>,
    at: Timestamp,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.emergency_event \
         (conversation_id, inbox_id, matched, text_queued_at, warned_by, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (inbox_id) DO NOTHING",
        conversation,
        inbox,
        matched,
        hold.map(|h| h.0.to_sqlx()) as _,
        hold.map(|h| h.1.code()),
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(IntakeError::Database))
}

/// INT-023, INT-037. A beep question alone does not count as an emergency
/// keyword. The call-back deadline needs only the first qualifying match.
pub(crate) async fn keyword_event(db: &mut PgConnection, id: Uuid) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.emergency_event WHERE conversation_id = $1 \
         AND matched <> 'beep_question') AS \"matched!\"",
        id
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// The emergency events of request `conversation`, oldest first.
pub(crate) async fn events(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<EmergencyEventRow>, IntakeError> {
    let rows = sqlx::query!(
        "SELECT id, conversation_id, inbox_id, matched, text_queued_at, safe_at, created_at \
         FROM intake.emergency_event WHERE conversation_id = $1 ORDER BY created_at, id",
        conversation
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| EmergencyEventRow {
            id: r.id,
            conversation_id: r.conversation_id,
            inbox_id: r.inbox_id,
            matched: r.matched,
            text_queued_at: r.text_queued_at.map(|t| t.to_jiff()),
            safe_at: r.safe_at.map(|t| t.to_jiff()),
            created_at: r.created_at.to_jiff(),
        })
        .collect())
}

/// Marks every 911 text of `conversation` still waiting for SAFE as answered at `at` (INT-005);
/// `true` when one was waiting.
pub(crate) async fn mark_safe(
    db: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    sqlx::query!(
        "UPDATE intake.emergency_event SET safe_at = $2 WHERE conversation_id = $1 \
         AND text_queued_at IS NOT NULL AND safe_at IS NULL",
        conversation,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected() > 0)
    .map_err(database_failure(IntakeError::Database))
}

/// Whether `conversation` has a SAFE hold whose INT-004 warning was shown on the page
/// (`warned_by = 'page'`, not yet answered SAFE): every page reply then starts with the INT-004
/// words while it waits.
pub(crate) async fn page_warned(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM intake.emergency_event WHERE conversation_id = $1 \
         AND text_queued_at IS NOT NULL AND safe_at IS NULL AND warned_by = 'page') AS \"w!\"",
        conversation
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// The vault contact of the request whose emergency event is inbound text `inbox` (TXT-023):
/// the subject of the call-back alert its retry task raises.
pub(crate) async fn event_contact(
    db: &mut PgConnection,
    inbox: Uuid,
) -> Result<Option<Uuid>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT h.contact_id FROM intake.emergency_event e \
         JOIN intake.conversation c ON c.id = e.conversation_id \
         JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE e.inbox_id = $1",
        inbox
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(IntakeError::Database))
}

/// Stores one answer to question `question` of `conversation` (INT-030, INT-006, INT-037).
pub(crate) async fn insert_answer(
    db: &mut PgConnection,
    (conversation, inbox): (Uuid, Uuid),
    (question, choice): (&str, &str),
    at: Timestamp,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, inbox_id, \
         answered_at) VALUES ($1, $2, $3, $4, $5)",
        conversation,
        question,
        choice,
        inbox,
        at.to_sqlx() as _
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(database_failure(IntakeError::Database))
}

/// The latest stored answer to `question` in `conversation`, if any.
pub(crate) async fn latest_answer(
    db: &mut PgConnection,
    conversation: Uuid,
    question: &str,
) -> Result<Option<String>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT choice FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2 \
         ORDER BY answered_at DESC, id DESC LIMIT 1",
        conversation,
        question
    )
    .fetch_optional(db)
    .await
    .map(Option::flatten)
    .map_err(database_failure(IntakeError::Database))
}

mod requests;
pub use requests::GoldenResultRow;
pub(crate) use requests::{
    active_job, asked_since_answer, close_request, conversation_state, demand_rows, golden_exists,
    insert_demand, insert_golden, insert_pause, insert_plain, insert_property, is_paused,
    latest_answer_time, latest_property, linked_jobs, lock_homeowner, lock_homeowner_request,
    newest_job, property_town, purge_request, recipient, release_state, request_jobs,
    request_of_job, set_first_job,
};
