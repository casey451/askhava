//! A homeowner's own data: the download, and the delete or copy request behind a code.
//!
//! [`download_file`] writes the requests, quotes, messages and consent records still held as JSON.
//! Phone numbers, emails and web addresses are masked, so no business's contact details leave in
//! it.
//! Never break: a request acts only when it is stored, unanswered, less than 30 days old and
//! confirmed by its own code or emailed link; a code and a link together act once ([`act_once`]).
//! Requests by email or the help form are answered with a link to the portal. A delete leaves some
//! records until the timed clean-up (see `docs/status.md`).
//! Requirements: PRIV-008, PRIV-011, PRIV-031, SEC-046, SEC-055, JOB-017.

use std::collections::HashMap;
use std::fmt;

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_catalog::api::{Question, QuestionBank, QuestionSet, question_bank};
use laftly_intake::api::{
    JobAnswer, conversations, conversations_of_contact, job_answers_of, jobs_of_contact,
    lock_homeowner_of,
};
use laftly_jobs::api::feedback::GivenFeedback;
use laftly_jobs::api::{feedback, purge_feedback, status_times};
use laftly_messaging::api::optout_records;
use laftly_ops::api::{
    Actor, AuditEntry, Change, audit, audit_once, export_audit, help_keyword_of,
};
use laftly_picks::api::rules::parse_code;
use laftly_privacy::api::{
    HomeownerSessionProof, Vault, VaultError, delete_my_data, read_own_conversation_email,
};
use laftly_quotes::api::{JobDescription, forget_requests, whole_descriptions};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Map, Value, json};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::code_challenge::{Purpose, open_challenge, reserve_try, use_challenge};
use crate::homeowner_portal::OnFile;

/// The download's path in the homeowner portal.
pub const DOWNLOAD_ROUTE: &str = "/h/my-data";

/// The path that opens a delete or copy request.
pub const DATA_REQUEST_ROUTE: &str = "/h/my-data/request";

/// The path of a request's code step.
pub const DATA_CODE_ROUTE: &str = "/h/my-data/code";

/// How long Laftly has to answer a delete or copy request (PRIV-031).
pub const ANSWER_WITHIN: SignedDuration = SignedDuration::from_hours(30 * 24);

/// The audit subject of a request's received row: her vault contact.
pub(super) const CONTACT_SUBJECT: &str = "privacy.contact";

/// The audit subject of a request's confirmed row: the request, by its received row's ID.
const REQUEST_SUBJECT: &str = "portals.data_request";

/// What a homeowner asked for (PRIV-031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataRequestKind {
    /// A copy of her data.
    Copy,
    /// Delete her data (PRIV-011).
    Delete,
}

impl DataRequestKind {
    /// The audit actions for this request: received, then acted on.
    pub(super) fn actions(self) -> (&'static str, &'static str) {
        match self {
            Self::Copy => ("portals.data_copy_requested", "portals.data_copy_confirmed"),
            Self::Delete => (
                "portals.data_delete_requested",
                "portals.data_delete_confirmed",
            ),
        }
    }

    fn from_received(action: &str) -> Option<Self> {
        [Self::Copy, Self::Delete]
            .into_iter()
            .find(|kind| kind.actions().0 == action)
    }
}

/// A request as stored: its ID (the received audit row's), kind and received time (PRIV-031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataRequest {
    /// The request's ID, carried by its code step's form.
    pub id: i64,
    /// Copy or delete.
    pub kind: DataRequestKind,
    /// When it was received, as stored.
    pub received_at: Timestamp,
}

impl DataRequest {
    /// PRIV-031: the answer is due 30 days after the request was received.
    #[must_use]
    pub fn due_at(&self) -> Timestamp {
        self.received_at
            .saturating_add(ANSWER_WITHIN)
            .unwrap_or(Timestamp::MAX)
    }
}

/// Why a request was not recorded or not acted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    /// The code was not the one sent, or not six digits; nothing was done.
    #[error("the code did not match")]
    WrongCode,
    /// No open request of hers has that ID: never made, someone else's, answered or past its
    /// due date; nothing was done.
    #[error("no open request")]
    NoRequest,
    /// SEC-055: the request has no live code (none sent, expired, used, or its tries spent);
    /// Verify was not called and nothing was done; a new code is needed.
    #[error("no live code for this request")]
    NoLiveCode,
    /// Verify could not send or check the code; nothing was done.
    #[error("the code could not be sent or checked")]
    Verify,
    /// A database call failed.
    #[error("data request database call failed")]
    Database,
}

/// What a confirmed request did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acted {
    /// The copy may be handed over now ([`download_file`]).
    Copy,
    /// Her data was deleted; the PRIV-011 sentence to show.
    Deleted(&'static str),
}

fn entry(contact: Uuid, action: &'static str, subject: (&'static str, Uuid)) -> AuditEntry {
    AuditEntry {
        actor: Actor::Homeowner(contact),
        action,
        subject_kind: subject.0,
        subject_id: subject.1,
        change: Change::Action,
    }
}

fn database<E>(_: E) -> RequestError {
    RequestError::Database
}

/// PRIV-031, SEC-055: stores `kind` as received (its audit row, whose time is the received time)
/// and texts a Verify code to the number on file under the request's own challenge
/// ([`send_request_code`]). The row is written first, so a request is on record even if the send
/// fails. No connection is held across Verify.
///
/// # Errors
/// [`RequestError::Database`] or [`RequestError::Verify`] when the code could not be sent.
pub async fn open_request<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, key): (&V, &SecretString),
    on_file: &OnFile,
    (kind, now): (DataRequestKind, Timestamp),
) -> Result<DataRequest, RequestError> {
    let request = {
        let mut db = pool.acquire().await.map_err(database)?;
        open_link_request(&mut db, on_file, kind).await?
    };
    send_request_code(pool, (verify, key), on_file, (request, now)).await?;
    Ok(request)
}

/// PRIV-031: the link path's sibling of [`open_request`]: stores `kind` as
/// received on the caller's connection (its audit row, whose time is the received time) and sends
/// no Verify code; `crate::data_request_link` emails the link that confirms it.
///
/// # Errors
/// [`RequestError::Database`].
pub(crate) async fn open_link_request(
    db: &mut PgConnection,
    on_file: &OnFile,
    kind: DataRequestKind,
) -> Result<DataRequest, RequestError> {
    let subject = (CONTACT_SUBJECT, on_file.contact());
    let row = entry(on_file.contact(), kind.actions().0, subject);
    let id = audit(db, &row).await.map_err(database)?;
    stored(db, on_file.contact(), id)
        .await?
        .ok_or(RequestError::Database)
}

/// PRIV-031, SEC-055: texts a new code for her open request `request_id` (hers, not past its due
/// date at `now`); inside the code's life it reuses the request's challenge, so it gives no more
/// tries. No connection is held across Verify.
///
/// # Errors
/// [`RequestError::NoRequest`], [`RequestError::Database`] or [`RequestError::Verify`].
pub async fn resend_request_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, key): (&V, &SecretString),
    on_file: &OnFile,
    (request_id, now): (i64, Timestamp),
) -> Result<DataRequest, RequestError> {
    let request = her_open_request(pool, on_file, request_id, now).await?;
    send_request_code(pool, (verify, key), on_file, (request, now)).await?;
    Ok(request)
}

/// The challenge purpose and subject of `request` (SEC-055).
fn challenge_of(request: &DataRequest) -> (Purpose, Uuid) {
    let purpose = match request.kind {
        DataRequestKind::Copy => Purpose::DataCopy,
        DataRequestKind::Delete => Purpose::DataDelete,
    };
    (purpose, request_subject(request.id))
}

/// The request's subject UUID: its received row's ID, the confirmed row's subject and the link's
/// object (PRIV-031, SEC-037).
pub(crate) fn request_subject(request_id: i64) -> Uuid {
    Uuid::from_u128(request_id.unsigned_abs().into())
}

/// SEC-055: opens or reuses `request`'s challenge in its own committed step, then sends the code;
/// the send key is the contact, kind and challenge, so a double submit reuses it (R13).
async fn send_request_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, key): (&V, &SecretString),
    on_file: &OnFile,
    (request, now): (DataRequest, Timestamp),
) -> Result<(), RequestError> {
    let challenge = open_challenge(pool, challenge_of(&request), now)
        .await
        .map_err(database)?
        .to_string();
    let contact = on_file.contact().to_string();
    let parts = [
        contact.as_str(),
        request.kind.actions().0,
        challenge.as_str(),
    ];
    let idem = IdempotencyKey::derive(key, "verify.data_request", &parts);
    let phone = on_file.phone().expose_secret();
    verify
        .send_code(&idem, phone, CodeChannel::Sms)
        .await
        .map(|_| ())
        .map_err(|_| RequestError::Verify)
}

/// PRIV-031: her stored request `request_id` while not past its due date at `now`, on a connection
/// held only for the read.
///
/// # Errors
/// [`RequestError::NoRequest`] or [`RequestError::Database`].
pub async fn her_open_request(
    pool: &PgPool,
    on_file: &OnFile,
    request_id: i64,
    now: Timestamp,
) -> Result<DataRequest, RequestError> {
    let mut db = pool.acquire().await.map_err(database)?;
    stored(&mut db, on_file.contact(), request_id)
        .await?
        .filter(|request| now <= request.due_at())
        .ok_or(RequestError::NoRequest)
}

/// The stored request `id` when it is a received row made by and about `contact`.
pub(crate) async fn stored(
    db: &mut PgConnection,
    contact: Uuid,
    id: i64,
) -> Result<Option<DataRequest>, RequestError> {
    Ok(received(db, id)
        .await?
        .filter(|(_, by)| *by == contact)
        .map(|(request, _)| request))
}

/// The stored request `id` and the contact who made it, when it is a received row a homeowner
/// made about her own contact (the link path, which has no session, reads her from it).
pub(crate) async fn received(
    db: &mut PgConnection,
    id: i64,
) -> Result<Option<(DataRequest, Uuid)>, RequestError> {
    let rows = export_audit(db, id.saturating_sub(1), 1)
        .await
        .map_err(database)?;
    let own = |row: &laftly_ops::api::AuditRow| {
        row.id == id
            && row.actor_kind == "homeowner"
            && row.actor_id == Some(row.subject_id)
            && row.subject_kind == CONTACT_SUBJECT
    };
    Ok(rows.into_iter().find(own).and_then(|row| {
        let kind = DataRequestKind::from_received(&row.action)?;
        let request = DataRequest {
            id,
            kind,
            received_at: row.at,
        };
        Some((request, row.subject_id))
    }))
}

/// PRIV-031, PRIV-011, SEC-055: acts on her open request `request_id` only when it is hers, not
/// past its due date at `now`, a try is reserved against the request's own live challenge
/// ([`reserve_try`]; none, and Verify is never called: [`RequestError::NoLiveCode`]) and `code`
/// is the Verify code sent to the number on file; else nothing is written or deleted. The used
/// challenge, the confirmed audit row (one per request) and a delete ([`delete_her_data`]) commit
/// together, so two right checks act once. No connection is held across Verify.
///
/// # Errors
/// [`RequestError`].
pub async fn confirm_request<V: VerifyAdapter>(
    pool: &PgPool,
    verify: &V,
    on_file: &OnFile,
    (request_id, code, now): (i64, &str, Timestamp),
) -> Result<Acted, RequestError> {
    let request = her_open_request(pool, on_file, request_id, now).await?;
    let code = parse_code(code).ok_or(RequestError::WrongCode)?;
    let reserved = reserve_try(pool, challenge_of(&request), now).await;
    let challenge = reserved
        .map_err(database)?
        .ok_or(RequestError::NoLiveCode)?;
    let phone = on_file.phone().expose_secret();
    match verify.check_code(phone, code.digits()).await {
        Ok(true) => act(pool, on_file, (request, challenge, now)).await,
        Ok(false) => Err(RequestError::WrongCode),
        Err(_) => Err(RequestError::Verify),
    }
}

/// SEC-055, R11: uses `challenge` and acts ([`act_once`]) in one transaction; a challenge or
/// request already used rolls back as [`RequestError::NoRequest`].
async fn act(
    pool: &PgPool,
    on_file: &OnFile,
    (request, challenge, now): (DataRequest, i64, Timestamp),
) -> Result<Acted, RequestError> {
    let mut tx = pool.begin().await.map_err(database)?;
    if !use_challenge(&mut tx, challenge, now)
        .await
        .map_err(database)?
    {
        return Err(RequestError::NoRequest);
    }
    let acted = act_once(&mut tx, on_file.contact(), request).await?;
    let acted = acted.ok_or(RequestError::NoRequest)?;
    tx.commit().await.map_err(database)?;
    Ok(acted)
}

/// PRIV-031, PRIV-011, R11: the act both the code path and the link path call on the caller's
/// transaction. The confirmation and [`delete_her_data`] act once, even when both arrive.
///
/// # Errors
/// [`RequestError::Database`].
pub(crate) async fn act_once(
    db: &mut PgConnection,
    contact: Uuid,
    request: DataRequest,
) -> Result<Option<Acted>, RequestError> {
    // Take retention and homeowner locks before the confirmation audit write.
    if request.kind == DataRequestKind::Delete {
        laftly_privacy::api::lock_retention_for_purge(db)
            .await
            .map_err(database)?;
        lock_homeowner_of(db, contact).await.map_err(database)?;
    }
    let subject = (REQUEST_SUBJECT, request_subject(request.id));
    let done = entry(contact, request.kind.actions().1, subject);
    if !audit_once(db, &done).await.map_err(database)? {
        return Ok(None);
    }
    Ok(Some(match request.kind {
        DataRequestKind::Copy => Acted::Copy,
        DataRequestKind::Delete => {
            Acted::Deleted(delete_her_data(db, contact).await.map_err(database)?)
        }
    }))
}

/// PRIV-011. Delete her intake rows, job text, feedback words, vault details and photos
/// atomically. Take the retention key before the homeowner row and keep only the
/// protected intake rows for a later check. Return the confirmation sentence.
/// # Errors
/// [`DeleteError`] naming the step that failed.
pub async fn delete_her_data(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<&'static str, DeleteError> {
    let mut tx = sqlx::Acquire::begin(db)
        .await
        .map_err(|_| DeleteError::Intake)?;
    let db = &mut *tx;
    laftly_privacy::api::lock_retention_for_purge(db)
        .await
        .map_err(|_| DeleteError::Privacy)?;
    if let Some(owner) = lock_homeowner_of(db, contact)
        .await
        .map_err(|_| DeleteError::Intake)?
    {
        laftly_intake::api::delete_intake_rows(db, owner, Timestamp::now())
            .await
            .map_err(|_| DeleteError::Intake)?;
    }
    let requests = conversations_of_contact(db, contact)
        .await
        .map_err(|_| DeleteError::Intake)?;
    let mut jobs = jobs_of_contact(db, contact)
        .await
        .map_err(|_| DeleteError::Intake)?;
    let named = forget_requests(db, &requests)
        .await
        .map_err(|_| DeleteError::Quotes)?;
    jobs.extend(named);
    jobs.sort_unstable();
    jobs.dedup();
    for job in &jobs {
        purge_feedback(db, *job, Actor::Homeowner(contact))
            .await
            .map_err(|_| DeleteError::Jobs)?;
    }
    let confirmation = delete_my_data(db, contact, &jobs)
        .await
        .map_err(|_| DeleteError::Privacy)?;
    tx.commit().await.map_err(|_| DeleteError::Intake)?;
    Ok(confirmation)
}

/// Which step of [`delete_her_data`] failed; the transaction then commits nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DeleteError {
    /// Reading her requests or jobs failed.
    #[error("reading her requests failed")]
    Intake,
    /// Deleting the stored job text failed.
    #[error("deleting the job text failed")]
    Quotes,
    /// Blanking her feedback words failed.
    #[error("blanking the feedback failed")]
    Jobs,
    /// The vault and photo delete failed.
    #[error("the vault delete failed")]
    Privacy,
}

/// The seven parts of the download (PRIV-031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// Her requests.
    Requests,
    /// The quotes on her requests: business name, quote and time only; a business's phone, email
    /// or web address in the words is masked.
    Quotes,
    /// Her messages still held (bodies are cut at 30 days, TXT-020); contact details masked.
    Messages,
    /// Her consent and opt-out records: consent, STOP, START, the other channels' opt-outs and
    /// restarts, and HELP (CON-022).
    Consent,
    /// Each job's scrubbed description.
    Jobs,
    /// Her intake answers, never a contact answer.
    Answers,
    /// Her feedback words with its share tick.
    Feedback,
}

impl Section {
    pub(crate) const ALL: [Self; 7] = [
        Self::Requests,
        Self::Quotes,
        Self::Messages,
        Self::Consent,
        Self::Jobs,
        Self::Answers,
        Self::Feedback,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Requests => "requests",
            Self::Quotes => "quotes",
            Self::Messages => "messages",
            Self::Consent => "consent",
            Self::Jobs => "jobs",
            Self::Answers => "answers",
            Self::Feedback => "feedback",
        }
    }

    /// Whether a business's or free words can appear in this part, so they are masked.
    fn has_business_words(self) -> bool {
        !matches!(self, Self::Requests | Self::Consent)
    }
}

mod masking;
pub(crate) use masking::mask_contact_details;
pub use masking::{DownloadOwner, HeldItem, more_held_items, own_conversation_item};

/// The time each of her `jobs`' items carry: the opening of the request it was the first job of
/// (the oldest such request), else when the job entered its status.
async fn job_times(
    db: &mut PgConnection,
    contact: Uuid,
    jobs: &[Uuid],
) -> Result<HashMap<Uuid, Timestamp>, &'static str> {
    let ids = conversations_of_contact(db, contact)
        .await
        .map_err(|_| "requests")?;
    let mut times = HashMap::new();
    for row in conversations(db, &ids).await.map_err(|_| "request")? {
        if let Some(job) = row.job_id {
            times.entry(job).or_insert(row.opened_at);
        }
    }
    let later: Vec<Uuid> = (jobs.iter().copied())
        .filter(|job| !times.contains_key(job))
        .collect();
    times.extend(status_times(db, &later).await.map_err(|_| "job")?);
    Ok(times)
}

/// What is held on her jobs, each kind read once for all of them.
struct JobsHeld {
    told: HashMap<Uuid, JobDescription>,
    answers: HashMap<Uuid, Vec<JobAnswer>>,
    bank: QuestionBank,
    feedback: HashMap<Uuid, GivenFeedback>,
}

impl JobsHeld {
    async fn read(db: &mut PgConnection, jobs: &[Uuid]) -> Result<Self, &'static str> {
        Ok(Self {
            told: (whole_descriptions(db, jobs).await).map_err(|_| "job text")?,
            answers: job_answers_of(db, jobs).await.map_err(|_| "answers")?,
            bank: question_bank().map_err(|_| "questions")?,
            feedback: feedback::of_jobs(db, jobs).await.map_err(|_| "feedback")?,
        })
    }

    /// One job's description, answers and feedback, each held item of `contact`'s at `at` but
    /// the feedback, at its own time.
    fn items(&self, (contact, job): (Uuid, Uuid), at: Timestamp) -> Vec<HeldItem> {
        let held = |section, at, words| HeldItem {
            contact,
            section,
            at,
            words,
        };
        let mut items = Vec::new();
        if let Some(text) = self.told.get(&job) {
            let words = format!("What you told us about the job: {}", text.parts().join(" "));
            items.push(held(Section::Jobs, at, words));
        }
        let answers = self.answers.get(&job).map_or(&[][..], Vec::as_slice);
        for words in answer_words(&self.bank, answers) {
            items.push(held(Section::Answers, at, words));
        }
        if let Some(given) = self.feedback.get(&job) {
            let tick = if given.share {
                "You ticked the box to let us share it."
            } else {
                "You did not tick the box to let us share it."
            };
            let words = format!("Your feedback: {} {tick}", given.body);
            items.push(held(Section::Feedback, given.received_at, words));
        }
        items
    }
}

/// PRIV-031: each answer as its question and the option she chose, from the bank set that
/// holds the most of the answered questions; a question no set holds is left out.
fn answer_words(bank: &QuestionBank, answers: &[JobAnswer]) -> Vec<String> {
    let held = |set: &&QuestionSet| {
        let has = |a: &JobAnswer| set.questions.iter().any(|q| q.id == a.question);
        answers.iter().filter(|a| has(a)).count()
    };
    let Some(set) = bank.sets.values().rev().max_by_key(held) else {
        return Vec::new();
    };
    answers
        .iter()
        .filter_map(|a| {
            let q = set.questions.iter().find(|q| q.id == a.question)?;
            let asked = q.en.split(" (").next().unwrap_or(&q.en);
            Some(format!("{asked} Your answer: {}", chosen(q, &a.value)))
        })
        .collect()
}

/// The words of a stored answer code: the option, "Not sure" or a note that she typed it.
fn chosen(question: &Question, code: &str) -> String {
    let options = question.options_en.as_deref().unwrap_or_default();
    let picked = code.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
    match picked.and_then(|i| options.get(i)) {
        Some(option) => option.clone(),
        None if code == "not_sure" => "Not sure".to_owned(),
        None => "You answered in your own words.".to_owned(),
    }
}

/// CON-022: her opt-out and START records (`messaging::api::optout_records`) and her HELP
/// record (`ops::api::help_keyword_of`), each with its time.
async fn record_items(db: &mut PgConnection, contact: Uuid) -> Result<Vec<HeldItem>, &'static str> {
    let held = |at, words| HeldItem {
        contact,
        section: Section::Consent,
        at,
        words,
    };
    let records = optout_records(db, contact).await.map_err(|_| "opt-outs")?;
    let mut items: Vec<HeldItem> = (records.iter())
        .map(|r| held(r.at, optout_words(r.start, &r.channel)))
        .collect();
    if let Some(at) = help_keyword_of(db, contact).await.map_err(|_| "help")? {
        items.push(held(at, "You texted HELP".to_owned()));
    }
    Ok(items)
}

/// CON-035: an opt-out or START in plain words: "You texted STOP" or "You texted START"
/// for a text, otherwise "Texts turned off" or "Texts turned on" and the channel.
fn optout_words(start: bool, channel: &str) -> String {
    let (word, turned) = if start {
        ("START", "on")
    } else {
        ("STOP", "off")
    };
    let by = match channel {
        "text" => return format!("You texted {word}"),
        "email" => "by email",
        "email_reply" => "by a reply to one of our emails",
        "help_form" => "through the help form",
        "portal" => "in your account on our website",
        "owner" => "by our team when you asked",
        "carrier" => "by your phone carrier",
        "web_chat" => "in the web chat",
        _ => "(we have no note of how)",
    };
    format!("Texts turned {turned} {by}")
}

/// PRIV-031: the "Download my data" file for the homeowner `on_file` names, as JSON with the seven
/// sections; an item of any other contact is left out, and contact details in every section but
/// requests and consent are masked, so the file holds no business contact detail.
#[must_use]
pub fn download_file(on_file: &OnFile, items: &[HeldItem]) -> String {
    download_file_for_contact(on_file.contact(), items)
}

/// PRIV-031: the same file for `contact` alone, for a deployment with no webhook vault.
#[must_use]
pub fn download_file_for_contact(contact: Uuid, items: &[HeldItem]) -> String {
    let mut file = Map::new();
    for section in Section::ALL {
        let words = |i: &HeldItem| {
            if section.has_business_words() {
                mask_contact_details(&i.words)
            } else {
                i.words.clone()
            }
        };
        let held: Vec<Value> = items
            .iter()
            .filter(|i| i.contact == contact && i.section == section)
            .map(|i| json!({ "at": i.at.to_string(), "words": words(i) }))
            .collect();
        file.insert(section.key().to_owned(), Value::Array(held));
    }
    Value::Object(file).to_string()
}

#[cfg(test)]
mod tests;
