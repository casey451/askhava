//! "Download my data" and the code-checked delete or copy request of the homeowner portal
//! (PRIV-031, D-492; T087, D-1936, D-1939).
//!
//! [`download_file`] builds the file a signed-in homeowner downloads: her own requests, quotes,
//! messages and consent records still held, as JSON, keeping only the items whose contact is hers
//! and masking any phone number, email address or web address in the quotes and messages, so no
//! business contact detail leaves in it. A delete or copy request is held until the Verify code
//! sent to the number on file is typed back: [`open_request`] stores the request (an `ops` audit
//! row whose ID is the request's and whose time is its received time) and texts a code;
//! [`confirm_request`] acts only on a stored, unanswered request of hers younger than
//! [`ANSWER_WITHIN`] and a correct code, so a code alone (the sign-in one included) acts on
//! nothing; each code is bound to its own request by a local challenge with a try cap
//! (`crate::code_challenge`, SEC-055, T346), [`resend_request_code`] texts it again, and all
//! three take the pool and hold no connection across Verify. A delete ([`delete_her_data`]) clears only her own jobs' photos
//! (`intake::api::jobs_of_contact`) and the job text and cards stored under every request of hers
//! (`quotes::api::forget_requests`, T411, PRIV-008, PRIV-011) and blanks those jobs' feedback
//! words (`jobs::api::purge_feedback`, T315, JOB-017, D-2205), in one transaction with its
//! confirmed audit row (R11). The masking also catches a bare domain and a phone number split
//! across lines (T315, D-3265). Each request is due [`ANSWER_WITHIN`] (30 days)
//! after its stored received time ([`DataRequest::due_at`]). The number on file comes only from a
//! realm-checked vault read ([`OnFile`], SEC-046). For a number on the suppression list the
//! portal request is stored with no code ([`open_link_request`]) and confirmed by an email link
//! (`crate::data_request_link`, T804, D-5281, D-5339); both paths act through [`act_once`], so a
//! code and a link together act once. Requests by email or the help form are T200's
//! (D-493). The routes wait on homeowner sign-in being served (D-1934).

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

/// The download's path in the homeowner portal (not served yet, D-1934).
pub const DOWNLOAD_ROUTE: &str = "/h/my-data";

/// The path that opens a delete or copy request (not served yet, D-1934).
pub const DATA_REQUEST_ROUTE: &str = "/h/my-data/request";

/// The path of a request's code step (not served yet, D-1934).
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

/// PRIV-031, D-5281, D-5339: the link path's sibling of [`open_request`]: stores `kind` as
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
/// transaction: the confirmed audit row of `request` (one per request, `audit_once`), then for a
/// delete [`delete_her_data`] of `contact`. `None` when the request was already acted on, so a
/// code and a link together act once.
///
/// # Errors
/// [`RequestError::Database`].
pub(crate) async fn act_once(
    db: &mut PgConnection,
    contact: Uuid,
    request: DataRequest,
) -> Result<Option<Acted>, RequestError> {
    let subject = (REQUEST_SUBJECT, request_subject(request.id));
    let done = entry(contact, request.kind.actions().1, subject);
    if !audit_once(db, &done).await.map_err(database)? {
        return Ok(None);
    }
    Ok(Some(match request.kind {
        DataRequestKind::Copy => Acted::Copy,
        DataRequestKind::Delete => {
            let deleted = delete_her_data(db, contact).await;
            Acted::Deleted(deleted.map_err(database)?)
        }
    }))
}

/// PRIV-011, PRIV-008, D-3189: "Delete my data" on the caller's transaction: the stored job text
/// and cards of every request of hers (open or closed, `intake::api::conversations_of_contact`;
/// T411), then her feedback words on each of those jobs (`jobs::api::purge_feedback`, audited as
/// her, JOB-017, T315), then `privacy::api::delete_my_data` over her jobs
/// (`intake::api::jobs_of_contact`) and every job those rows named, so a later job's photos go
/// too. Her homeowner lock is taken first, so a turn in flight commits before the rows are read
/// and what it stored goes too (L-3052). Returns the confirmation sentence.
///
/// # Errors
/// [`DeleteError`] naming the step that failed.
pub async fn delete_her_data(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<&'static str, DeleteError> {
    lock_homeowner_of(db, contact)
        .await
        .map_err(|_| DeleteError::Intake)?;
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
    delete_my_data(db, contact, &jobs)
        .await
        .map_err(|_| DeleteError::Privacy)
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

/// The seven parts of the download (PRIV-031, D-5399).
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
    /// restarts, and HELP (CON-022, D-5399).
    Consent,
    /// Each job's scrubbed description (D-5399).
    Jobs,
    /// Her intake answers, never a contact answer (D-5399).
    Answers,
    /// Her feedback words with its share tick (D-5399).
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

/// One held record the composition read for the download, with the contact it belongs to.
/// `Debug` prints no words (PRIV-016).
#[derive(Clone, PartialEq, Eq)]
pub struct HeldItem {
    /// The vault contact the record belongs to.
    pub contact: Uuid,
    /// Which part of the file it goes in.
    pub section: Section,
    /// When it happened.
    pub at: Timestamp,
    /// What it says, in plain words.
    pub words: String,
}

impl fmt::Debug for HeldItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeldItem")
            .field("contact", &self.contact)
            .field("section", &self.section)
            .field("at", &self.at)
            .field("words", &"[redacted]")
            .finish()
    }
}

/// SEC-046, PRIV-031: a phone on file and the same authenticated proof that read it.
/// Keeping both private prevents an export from labelling another proof's address as her own.
pub struct DownloadOwner {
    on_file: OnFile,
    proof: HomeownerSessionProof,
}

impl DownloadOwner {
    /// SEC-046: bind the own-record phone read to the proof that authorized it.
    ///
    /// # Errors
    /// As [`OnFile::read`]; `None` if no phone is on file.
    pub async fn read(
        db: &mut PgConnection,
        vault: &Vault,
        proof: HomeownerSessionProof,
    ) -> Result<Option<Self>, VaultError> {
        let on_file = OnFile::read(db, vault, &proof).await?;
        Ok(on_file.map(|on_file| Self { on_file, proof }))
    }

    /// The contact and phone already read through this proof.
    #[must_use]
    pub fn on_file(&self) -> &OnFile {
        &self.on_file
    }

    /// The existing phone-only view for routes that do not export data.
    #[must_use]
    pub fn into_on_file(self) -> OnFile {
        self.on_file
    }
}

/// PRIV-031, SEC-046 (D-5972, D-6311): one audited own-record conversation-address read on
/// a bare connection, with no fallback. The item represents the current value at export time,
/// not its capture time (the vault reader does not return that timestamp).
///
/// # Errors
/// A fixed label when the audited vault read fails; no address in errors or Debug output.
pub async fn own_conversation_item(
    db: &mut PgConnection,
    vault: &Vault,
    owner: &DownloadOwner,
    at: Timestamp,
) -> Result<Option<HeldItem>, &'static str> {
    let address = read_own_conversation_email(db, vault, &owner.proof)
        .await
        .map_err(|_| "conversation address")?;
    Ok(address.map(|address| {
        let secret = address.into_secret();
        HeldItem {
            contact: owner.on_file.contact(),
            section: Section::Requests,
            at,
            words: format!("Conversation email: {}", secret.expose_secret()),
        }
    }))
}

impl HeldItem {
    /// PRIV-031, L-0262: append the stored price range to a quote, using
    /// grouped dollars at each end. Both the original words and the result
    /// still pass through the usual masking when the file is written.
    #[must_use]
    pub fn quote_words(mut original: String, range: Option<(u64, u64)>) -> String {
        use crate::confirm_pay::money;
        if let Some((low, high)) = range {
            original.push_str(&format!(" Price range: {} to {}.", money(low), money(high)));
        }
        original
    }
}

/// What stands in for a masked contact detail.
const MASKED: &str = "[removed]";

/// PRIV-031: `words` with every run of 7 or more digits (joined by [`RUN_SEPARATORS`], any
/// whitespace, a Unicode dash or an invisible character), every word holding `@`, every web
/// address and every bare domain masked (T315, T448, D-3265, D-3266, D-3592). Each check reads
/// through `core`'s one normalization (`unify_text`), so a phone in any script's digits, a
/// fullwidth `@`, an ideographic full stop and a domain ending in another script or punycode are
/// masked too; her other words stay exactly as written (D-7425, Hermes L-0265).
pub(crate) fn mask_contact_details(words: &str) -> String {
    let (mut out, mut run) = (String::new(), String::new());
    for ch in words.chars() {
        if digits_in(ch) > 0 || joins_run(ch) {
            run.push(ch);
        } else {
            flush_run(&mut out, &mut run);
            out.push(ch);
        }
    }
    flush_run(&mut out, &mut run);
    let (mut masked, mut word) = (String::new(), String::new());
    for ch in out.chars() {
        if ch.is_whitespace() {
            masked.push_str(if is_web(&word) { MASKED } else { &word });
            masked.push(ch);
            word.clear();
        } else {
            word.push(ch);
        }
    }
    masked.push_str(if is_web(&word) { MASKED } else { &word });
    masked
}

/// Whether one word, read through `core`'s `unify_text`, is an email, a web address or a bare
/// domain (D-7425) in one of its [`sentences`].
fn is_web(word: &str) -> bool {
    let read = laftly_core::api::unify_text(word);
    read.contains('@') || read.contains("://") || sentences(word).iter().any(|s| is_domain(s))
}

/// The Chinese, Japanese and Korean top labels in common use, so a host ending in one is a host
/// even after an ideographic full stop (L-3215).
const CJK_TOP_LABELS: &[&str] = &[
    "中国",
    "中國",
    "香港",
    "台湾",
    "台灣",
    "公司",
    "网络",
    "網絡",
    "网址",
    "網址",
    "商店",
    "网店",
    "在线",
    "中文网",
    "みんな",
    "コム",
    "한국",
    "닷컴",
    "닷넷",
];

/// Whether `c` is a Chinese, Japanese or Korean letter (kana, Han or Hangul).
fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}')
        || matches!(c, '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}')
}

/// PRIV-031, L-3215: `word` as `unify_text` reads it, cut where an ideographic full stop ends a
/// sentence. Chinese and Japanese put no space after that stop, so a whole passage is one word.
/// The stop still joins a host's labels unless the label after it is in those scripts and is no
/// top label ([`CJK_TOP_LABELS`]).
fn sentences(word: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in laftly_core::api::visible_text(word).split('\u{3002}') {
        let label = part
            .split(|c: char| !c.is_alphanumeric() && c != '-')
            .next();
        let label = label.unwrap_or_default();
        let starts = label.chars().any(is_cjk) && !CJK_TOP_LABELS.contains(&label);
        let part = laftly_core::api::unify_text(part);
        match out.last_mut() {
            Some(host) if !starts => {
                host.push('.');
                host.push_str(&part);
            }
            _ => out.push(part),
        }
    }
    out
}

/// PRIV-031, D-3265, D-3266: some piece of the word, cut at every character a host name can't hold
/// (a scheme, port, path, comma, bracket, quote or any other mark) and at an ellipsis (L-0264), is
/// two or more dot-separated labels of letters, digits or dashes (any script) whose last is 2 to 24
/// letters of any script or a punycode label (`core`'s `is_top_label`, D-7425); "3.5",
/// "$1,250.00", "Dr.", "e.g." and "p.m." are not.
fn is_domain(word: &str) -> bool {
    word.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '.'))
        .flat_map(|piece| piece.split(".."))
        .any(is_host)
}

/// Whether `piece`, without wrapping punctuation, is a host name of two or more labels, also with
/// words joined after it by a dash of any kind, each of which `unify_text` reads as `-` (L-0264).
fn is_host(piece: &str) -> bool {
    let host = piece.trim_matches(|c: char| !c.is_alphanumeric());
    let labels: Vec<&str> = host.split('.').collect();
    let last = labels.last().copied().unwrap_or_default();
    labels.len() >= 2
        && labels
            .iter()
            .all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && [Some(last), last.split('-').next()]
            .into_iter()
            .flatten()
            .any(laftly_core::api::is_top_label)
}

/// The punctuation that continues a digit run (D-3592); `,`, `:`, `$` and every other character
/// not named here or in [`joins_run`] end one, so money and durations are never joined.
const RUN_SEPARATORS: &[char] = &['(', ')', '+', '-', '.', '/', '_'];

/// PRIV-031, D-3592: whether `ch` may sit inside a digit run: [`RUN_SEPARATORS`], any whitespace
/// (tab, non-breaking space and line breaks included), any dash or minus sign and any invisible
/// character (`core`'s `is_dash` and `is_invisible`, D-7425).
fn joins_run(ch: char) -> bool {
    let (dash, invisible) = (laftly_core::api::is_dash, laftly_core::api::is_invisible);
    RUN_SEPARATORS.contains(&ch) || ch.is_whitespace() || dash(ch) || invisible(ch)
}

/// PRIV-031, D-3592, D-7425: the decimal digits `ch` stands for as `core`'s `unify_text` reads it:
/// one for a digit of any script, fullwidth, circled or superscript, two for a circled ten and so
/// on (L-3216), none for anything else, a fraction or a Han numeral included.
fn digits_in(ch: char) -> usize {
    if ch.is_ascii() || ch.is_alphabetic() {
        return usize::from(ch.is_ascii_digit());
    }
    let read = laftly_core::api::unify_text(ch.encode_utf8(&mut [0; 4]));
    if read.bytes().all(|b| b.is_ascii_digit()) {
        read.len()
    } else {
        0
    }
}

/// PRIV-031: writes `run` to `out`, masked when it holds 7 or more digits, its outer whitespace kept.
fn flush_run(out: &mut String, run: &mut String) {
    if run.chars().map(digits_in).sum::<usize>() >= 7 {
        let lead = run.len() - run.trim_start().len();
        let tail = run.trim_end().len();
        out.push_str(&run[..lead]);
        out.push_str(MASKED);
        out.push_str(&run[tail..]);
    } else {
        out.push_str(run);
    }
    run.clear();
}

/// PRIV-031, CON-022, D-5399: the items T820 added to her file: each of her jobs' scrubbed
/// description ([`Section::Jobs`]), its intake answers ([`Section::Answers`], never a contact
/// answer) and its feedback ([`Section::Feedback`]), then her opt-out, START and HELP records
/// ([`Section::Consent`]). Each job's items carry the opening time of the request it opened with,
/// else the job's status time. On the caller's connection; the error names the failed read.
///
/// # Errors
/// The name of the read that failed.
pub async fn more_held_items(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<HeldItem>, &'static str> {
    let jobs = jobs_of_contact(db, contact).await.map_err(|_| "jobs")?;
    let times = job_times(db, contact, &jobs).await?;
    let held = JobsHeld::read(db, &jobs).await?;
    let mut items = Vec::new();
    for job in jobs {
        let at = *times.get(&job).ok_or("job")?;
        items.extend(held.items((contact, job), at));
    }
    items.extend(record_items(db, contact).await?);
    Ok(items)
}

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

/// What is held on her jobs, each kind read once for all of them (L-0307, D-7660).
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

/// PRIV-031, D-5399: each answer as its question and the option she chose, from the bank set that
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

/// CON-022, D-5399: her opt-out and START records (`messaging::api::optout_records`) and her HELP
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

/// CON-035, D-5399: an opt-out or START in plain words: "You texted STOP" or "You texted START"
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

/// PRIV-031, L-0114: the same file for `contact` alone, for a deployment with no webhook vault.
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
mod tests {
    //! TD-PRIV-15 (PRIV-031): the file holds only her records and no business contact detail; a
    //! request waits for its own right code, is due 30 days after its stored received time and is
    //! acted on once. Fake data only.

    use jiff::{SignedDuration, Timestamp};
    use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
    use laftly_ops::api::export_audit;
    use secrecy::SecretString;
    use sqlx::postgres::PgPoolOptions;
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Poll;

    use super::{
        Acted, DataRequest, DataRequestKind, HeldItem, RequestError, Section, confirm_request,
        download_file, open_request, resend_request_code,
    };
    use crate::homeowner_portal::OnFile;
    use laftly_catalog::api::{Question, QuestionBank, QuestionSet};
    use laftly_intake::api::JobAnswer;

    use super::{answer_words, chosen, optout_words};

    const CODE: &str = "123456";

    /// One shared Verify service: any code it sent to her number passes, whatever it was sent
    /// for (the sign-in code included); counts what reaches it, or hangs (TD-SEC-60).
    #[derive(Default)]
    struct Counting {
        reached: AtomicUsize,
        hang: bool,
    }

    impl VerifyAdapter for Counting {
        async fn send_code(
            &self,
            _: &IdempotencyKey,
            _: &str,
            _: CodeChannel,
        ) -> Result<String, AdapterError> {
            self.reached.fetch_add(1, Ordering::SeqCst);
            if self.hang {
                std::future::pending::<()>().await;
            }
            Ok("VEfake".to_owned())
        }
        async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
            self.reached.fetch_add(1, Ordering::SeqCst);
            if self.hang {
                std::future::pending::<()>().await;
            }
            Ok(code == CODE)
        }
    }

    struct FakeVerify;

    impl VerifyAdapter for FakeVerify {
        async fn send_code(
            &self,
            _: &IdempotencyKey,
            _: &str,
            _: CodeChannel,
        ) -> Result<String, AdapterError> {
            Ok("VEfake".to_owned())
        }
        async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
            Ok(code == CODE)
        }
    }

    fn her() -> OnFile {
        OnFile::new(Uuid::from_u128(7), "+19285550100")
    }

    fn at(secs: i64) -> Timestamp {
        Timestamp::from_second(secs).expect("time")
    }

    fn item(contact: u128, section: Section, words: &str) -> HeldItem {
        let (contact, words) = (Uuid::from_u128(contact), words.to_owned());
        HeldItem {
            contact,
            section,
            at: at(1_800_000_000),
            words,
        }
    }

    async fn actions(db: &mut PgConnection) -> Vec<String> {
        let rows = export_audit(db, 0, 100).await.expect("audit");
        rows.into_iter()
            .map(|row| row.action)
            .filter(|a| a.starts_with("portals."))
            .collect()
    }

    async fn open(pool: &PgPool, kind: DataRequestKind) -> DataRequest {
        let key = SecretString::from("fake-key-for-tests".to_owned());
        let now = Timestamp::now();
        let opened = open_request(pool, (&FakeVerify, &key), &her(), (kind, now)).await;
        opened.expect("open")
    }

    /// TD-PRIV-15: her own records only, no other person's in any of the seven sections.
    #[test]
    fn the_file_holds_only_her_records() {
        let items = [
            item(7, Section::Requests, "Leaky kitchen faucet"),
            item(7, Section::Quotes, "Example Plumbing: $180"),
            item(7, Section::Consent, "Texts on"),
            item(8, Section::Messages, "Someone else's words"),
        ];
        let theirs = Section::ALL.map(|section| item(8, section, "Someone else's words"));
        let items = [items.as_slice(), theirs.as_slice()].concat();
        let file = download_file(&her(), &items);
        assert!(file.contains("Leaky kitchen faucet") && file.contains("Example Plumbing"));
        assert!(file.contains("\"messages\":[]") && file.contains("Texts on"));
        assert!(!file.contains("Someone else"));
    }

    /// TD-PRIV-15: no business phone, email or web address leaves in the file, and `Debug` of a
    /// held item prints no words.
    #[test]
    fn the_file_holds_no_business_contact_detail() {
        let quote = "Example Plumbing: $180. Call (928) 555-0142 or +1 928.555.0143, \
                     office@plumbing.example, https://plumbing.example or www.plumbing.example";
        let items = [
            item(7, Section::Quotes, quote),
            item(7, Section::Messages, "Text me at 555-0144 tomorrow"),
        ];
        let file = download_file(&her(), &items);
        assert!(file.contains("Example Plumbing: $180. Call [removed] or [removed],"));
        assert!(file.contains("Text me at [removed] tomorrow"));
        for gone in ["555", "@", "http", "www"] {
            assert!(!file.contains(gone), "{gone}");
        }
        assert!(!format!("{:?}", items[0]).contains("Plumbing"));
    }

    /// TD-PRIV-15, SEC-055: received as stored and due 30 days later; a wrong code acts on
    /// nothing, the right one acts once and uses the request's code.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn a_request_waits_for_the_right_code(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let request = open(&pool, DataRequestKind::Delete).await;
        let due = request.received_at + SignedDuration::from_hours(30 * 24);
        assert_eq!(request.due_at(), due);
        let now = request.received_at;
        for wrong in ["654321", "12", "abcdef"] {
            let try_wrong = (request.id, wrong, now);
            let refused = confirm_request(&pool, &FakeVerify, &her(), try_wrong).await;
            assert_eq!(refused, Err(RequestError::WrongCode));
        }
        // L-0270 (D-3295): only the six-digit code spent a try.
        assert_eq!(challenges(&pool).await[0].1, 1);
        assert_eq!(actions(&mut db).await, ["portals.data_delete_requested"]);
        let done = confirm_request(&pool, &FakeVerify, &her(), (request.id, CODE, now)).await;
        assert!(matches!(done, Ok(Acted::Deleted(_))));
        let again = confirm_request(&pool, &FakeVerify, &her(), (request.id, CODE, now)).await;
        assert_eq!(again, Err(RequestError::NoLiveCode));
        let last = actions(&mut db).await;
        assert_eq!(
            last,
            [
                "portals.data_delete_requested",
                "portals.data_delete_confirmed"
            ]
        );
    }

    /// TD-PRIV-15: a right code with no open request of hers (none made, someone else's, or past
    /// its due date) acts on nothing; a copy request gives the copy.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn a_code_without_her_open_request_acts_on_nothing(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let request = open(&pool, DataRequestKind::Copy).await;
        let now = request.received_at;
        let other = OnFile::new(Uuid::from_u128(8), "+19285550101");
        let late = request.due_at() + SignedDuration::from_secs(1);
        let cases = [
            (&her(), request.id + 1, now),
            (&other, request.id, now),
            (&her(), request.id, late),
        ];
        for (who, id, when) in cases {
            let refused = confirm_request(&pool, &FakeVerify, who, (id, CODE, when)).await;
            assert_eq!(refused, Err(RequestError::NoRequest));
        }
        assert_eq!(actions(&mut db).await, ["portals.data_copy_requested"]);
        let copy = confirm_request(&pool, &FakeVerify, &her(), (request.id, CODE, now)).await;
        assert_eq!(copy, Ok(Acted::Copy));
    }

    async fn challenges(pool: &PgPool) -> Vec<(String, i32, bool)> {
        let rows = sqlx::query!(
            r#"SELECT purpose, tries, used_at IS NOT NULL AS "used!" FROM portals.code_challenge ORDER BY id"#
        )
        .fetch_all(pool)
        .await
        .expect("challenges");
        rows.into_iter()
            .map(|r| (r.purpose, r.tries, r.used))
            .collect()
    }

    /// TD-SEC-60 (SEC-055, PRIV-031): a code that passes Verify for her number (a sign-in code)
    /// confirms no request whose own challenge expired or was used; each is refused before
    /// Verify is called.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_sec_60_a_request_needs_its_own_live_challenge(pool: PgPool) {
        let (verify, key) = (Counting::default(), SecretString::from("k".to_owned()));
        let t0 = Timestamp::now();
        let delete = (DataRequestKind::Delete, t0);
        let request = open_request(&pool, (&verify, &key), &her(), delete).await;
        let late = (
            request.expect("open").id,
            CODE,
            t0 + SignedDuration::from_secs(600),
        );
        let refused = confirm_request(&pool, &verify, &her(), late).await;
        assert_eq!(refused, Err(RequestError::NoLiveCode));
        let copy = (DataRequestKind::Copy, t0);
        let request = open_request(&pool, (&verify, &key), &her(), copy).await;
        let right = (request.expect("open").id, CODE, t0);
        let copied = confirm_request(&pool, &verify, &her(), right).await;
        assert_eq!(copied, Ok(Acted::Copy));
        let used = confirm_request(&pool, &verify, &her(), right).await;
        assert_eq!(used, Err(RequestError::NoLiveCode));
        assert_eq!(verify.reached.load(Ordering::SeqCst), 3);
        let rows = [
            ("data_delete".to_owned(), 0, false),
            ("data_copy".to_owned(), 1, true),
        ];
        assert_eq!(challenges(&pool).await, rows);
    }

    /// TD-SEC-60 (SEC-055): a re-send inside the code's life reuses the request's challenge and
    /// gives no more tries; the sixth check is refused before Verify; a re-send after expiry
    /// opens a new challenge, whose right code acts.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_sec_60_a_request_resend_gives_no_more_tries(pool: PgPool) {
        let (verify, key) = (Counting::default(), SecretString::from("k".to_owned()));
        let t0 = Timestamp::now();
        let delete = (DataRequestKind::Delete, t0);
        let id = open_request(&pool, (&verify, &key), &her(), delete)
            .await
            .expect("open")
            .id;
        for n in 0..6 {
            let when = t0 + SignedDuration::from_secs(n * 60);
            let again = resend_request_code(&pool, (&verify, &key), &her(), (id, when)).await;
            assert!(again.is_ok());
            let wrong = confirm_request(&pool, &verify, &her(), (id, "654321", t0)).await;
            let refused = [RequestError::WrongCode, RequestError::NoLiveCode][usize::from(n == 5)];
            assert_eq!(wrong, Err(refused));
        }
        assert_eq!(verify.reached.load(Ordering::SeqCst), 1 + 6 + 5);
        let fresh = t0 + SignedDuration::from_secs(600);
        assert!(
            resend_request_code(&pool, (&verify, &key), &her(), (id, fresh))
                .await
                .is_ok()
        );
        let done = confirm_request(&pool, &verify, &her(), (id, CODE, fresh)).await;
        assert!(matches!(done, Ok(Acted::Deleted(_))));
        let rows = [
            ("data_delete".to_owned(), 5, false),
            ("data_delete".to_owned(), 1, true),
        ];
        assert_eq!(challenges(&pool).await, rows);
    }

    /// TD-SEC-60 (AVAIL-01, D-2349): with Verify hanging, an open, a re-send and a check of a
    /// request leave a pool of one connection free.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_sec_60_request_steps_hold_no_connection_across_verify(pool: PgPool) {
        let one = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_secs(2));
        let one = one
            .connect_with((*pool.connect_options()).clone())
            .await
            .expect("pool");
        let (key, t0, she) = (SecretString::from("k".to_owned()), Timestamp::now(), her());
        let id = open(&one, DataRequestKind::Copy).await.id;
        let hung = Counting {
            hang: true,
            ..Counting::default()
        };
        let delete = (DataRequestKind::Delete, t0);
        let mut steps: [Pin<Box<dyn Future<Output = bool> + '_>>; 3] = [
            Box::pin(async {
                open_request(&one, (&hung, &key), &she, delete)
                    .await
                    .is_ok()
            }),
            Box::pin(async {
                let resent = resend_request_code(&one, (&hung, &key), &she, (id, t0));
                resent.await.is_ok()
            }),
            Box::pin(async {
                confirm_request(&one, &hung, &she, (id, CODE, t0))
                    .await
                    .is_ok()
            }),
        ];
        std::future::poll_fn(|cx| {
            for step in &mut steps {
                assert!(step.as_mut().poll(cx).is_pending(), "a step ended");
            }
            match hung.reached.load(Ordering::SeqCst) {
                3 => Poll::Ready(()),
                _ => Poll::Pending,
            }
        })
        .await;
        let mut db = one
            .acquire()
            .await
            .expect("no connection is held across Verify");
        assert_eq!(actions(&mut db).await.len(), 2);
    }

    /// A fake question: multiple choice with `options`, else free text.
    fn question(id: &str, en: &str, options: Option<&[&str]>) -> Question {
        let options = options.map(|o| o.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        Question {
            id: id.to_owned(),
            en: en.to_owned(),
            es: en.to_owned(),
            options_en: options.clone(),
            options_es: options,
            card_field: false,
            size_band: false,
            band_floor: Vec::new(),
            emergency: false,
            ask_if: None,
        }
    }

    fn set(questions: Vec<Question>) -> QuestionSet {
        QuestionSet {
            version: 1,
            kb_trade: None,
            photos: Vec::new(),
            questions,
        }
    }

    fn answer(question: &str, value: &str) -> JobAnswer {
        JobAnswer {
            question: question.to_owned(),
            value: value.to_owned(),
        }
    }

    /// CON-035, D-5399: a text reads "You texted ..."; every other channel names itself.
    #[test]
    fn td_priv_15_optout_words_name_the_channel() {
        assert_eq!(optout_words(false, "text"), "You texted STOP");
        assert_eq!(optout_words(true, "text"), "You texted START");
        let channels = [
            ("email", "by email"),
            ("email_reply", "by a reply to one of our emails"),
            ("help_form", "through the help form"),
            ("portal", "in your account on our website"),
            ("owner", "by our team when you asked"),
            ("carrier", "by your phone carrier"),
            ("web_chat", "in the web chat"),
            ("fax", "(we have no note of how)"),
        ];
        for (channel, by) in channels {
            assert_eq!(
                optout_words(false, channel),
                format!("Texts turned off {by}")
            );
            assert_eq!(optout_words(true, channel), format!("Texts turned on {by}"));
        }
    }

    /// PRIV-031, D-5399: a stored code reads as the option, "Not sure" or a note; never a guess.
    #[test]
    fn td_priv_15_chosen_reads_the_stored_code() {
        let pick = question("fixture", "Which fixture?", Some(&["Sink", "Toilet"]));
        assert_eq!(chosen(&pick, "2"), "Toilet");
        assert_eq!(chosen(&pick, "not_sure"), "Not sure");
        for code in ["0", "3", "text"] {
            assert_eq!(chosen(&pick, code), "You answered in your own words.");
        }
        let free = question("details", "Anything else?", None);
        assert_eq!(chosen(&free, "1"), "You answered in your own words.");
    }

    /// PRIV-031, D-5399: the set holding most of her answers is used; a question no set holds,
    /// and so the address row, is left out.
    #[test]
    fn td_priv_15_answer_words_use_the_best_set() {
        let empty = QuestionBank {
            version: 1,
            sets: std::collections::BTreeMap::new(),
        };
        assert!(answer_words(&empty, &[answer("fixture", "1")]).is_empty());
        let plumbing = set(vec![
            question(
                "fixture",
                "Which fixture? (pick one)",
                Some(&["Sink", "Toilet"]),
            ),
            question("leak", "Is it leaking?", Some(&["Yes", "No"])),
        ]);
        let roofing = set(vec![question("leak", "Roof leak?", Some(&["Yes"]))]);
        let bank = QuestionBank {
            version: 1,
            sets: [("PLB".to_owned(), plumbing), ("ROF".to_owned(), roofing)].into(),
        };
        let answers = [
            answer("fixture", "1"),
            answer("leak", "not_sure"),
            answer("address", "text"),
        ];
        assert_eq!(
            answer_words(&bank, &answers),
            [
                "Which fixture? Your answer: Sink",
                "Is it leaking? Your answer: Not sure",
            ]
        );
    }
}
