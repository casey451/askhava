//! The AI turn of a homeowner's text (AI-029, AI-023, AI-028, AI-008, INT-021; T299, D-2065).
//!
//! The dispatcher (`order_dispatch`) runs inside the webhook's transaction, so it never awaits the
//! AI. The inbound route wraps its transaction in [`handing_off`]; when a text reaches the step
//! that reads the request (step 5: her trade answer, or the one second opinion on a keyword trade,
//! D-7602; the only step that makes an AI call as the code stands), [`hand_off`] writes an `ai_turn.<inbox>` marker (`waiting`), holds the scrubbed
//! text to read under the inbox ID (`quotes.job_description`, purged at every turn, taken or not;
//! her description and this reply, never a ZIP, INT-049, D-7601) and queues one
//! [`AI_TURN_KIND`] backstop task for [`BACKSTOP_AFTER`] later, all in that transaction, and sends
//! nothing. After the commit the route runs [`run_ai_turn`]: the reading through
//! `service::read_message` (no connection held while the AI answers, AI-029; no call before the
//! consent text and the area check, AI-028; the AI-008 switch, the AI-021 cap and the AI-023
//! budget inside it), then, in a new transaction, `order_dispatch::ai_answer` takes the step: the
//! reading's [`AiPick`] when it came back current with a trade it is sure of (INT-040, D-7596), or
//! fairly sure of, which only the second opinion's question uses (D-7614), else the keyword reading (the AI-off path at once, INT-021). A process stopped between the commit and the turn loses nothing: the backstop
//! ([`run_ai_turn_at`]) runs the AI-off path, since the 3-second reply budget is long gone when it
//! runs. The marker is claimed once (`taken`) under the homeowner lock, so the route and the
//! backstop never both send; a newer hand-off in the same request supersedes an older one.
//! While a 911 text waits for SAFE the turn and the backstop send nothing and leave the marker
//! waiting (INT-005, D-7288); the SAFE path then claims it ([`claim_pending`]) and asks the trade
//! question once, so a turn or backstop after it takes nothing.
//! Outside [`handing_off`] (the retry's rerun, the intake tests) nothing is handed off and the
//! step runs on the AI-off path inline, as before.
//!
//! The web chat page (T1006, D-7308): the page turn wraps its transaction in
//! [`page_handing_off`]; the same step for the page sink writes the marker, holds the words and
//! queues a backstop carrying the session, and shows nothing from that step. After the commit
//! the caller reads with [`read_page`] (`web_chat: Some(session)`: no call for an unverified
//! code, AI-021) and, on its own connection after `web_chat::lock_chat_page`, applies with
//! [`apply_page`], which shows nothing new while a 911 text waits for SAFE, for an age-stopped or
//! opted-out session, or once the marker is taken or superseded. A page backstop shows and sends
//! nothing: it purges the held words and leaves the marker waiting. Once it is [`overdue`], the same
//! `POST` again ([`overdue_page`]), LIST and, with a keyword trade read, her next message take the
//! step on the AI-off path (D-7602); with none read, her next message is read as the trade answer (a
//! new hand-off supersedes the old marker). SAFE's [`claim_pending`] asks the trade question once. Each scope hands off only its own sink.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_ai::api::{AiConfig, IntakeReading, Transport, open_trades};
use laftly_core::api::{
    Claimed, Environment, HandlerError, NewTask, Registry, enqueue as enqueue_task,
};
use laftly_messaging::api::{listing_key, still_unlisted};
use laftly_privacy::api::{CommonWords, Known, NameMemory, REMOVED, Vault, phone_digests, scrub};
use laftly_quotes::api::{description, purge_job_text};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::handlers::PageReply;
use crate::matching::KeywordReading;
use crate::models::{self, IntakeError};
use crate::order::keep_words;
use crate::routing_confidence::{ASK_CONFIDENCE, HIGH_CONFIDENCE};
use crate::rules::{Inbound, Settings};
use crate::service::{MessageCall, MessageReading, Queued, TextIn, read_message};

/// The backstop task's kind: the AI turn of one handed-off text (AI-029, D-2065).
pub const AI_TURN_KIND: &str = "intake.ai_turn";
/// When the backstop runs after the text came: well past the AI-023 reply budget (at most 5
/// seconds), so it always takes the AI-off path at once (INT-021).
pub const BACKSTOP_AFTER: SignedDuration = SignedDuration::from_secs(30);
/// The marker question prefix; the marker's choice is [`WAITING`], then [`TAKEN`] once claimed.
const MARKER: &str = "ai_turn.";
const WAITING: &str = "waiting";
const TAKEN: &str = "taken";
const BAD_PAYLOAD: &str = "bad intake AI turn payload";
const FAILED: &str = "the intake AI turn failed";

/// The future one AI reading returns.
pub type ReadingFuture<'a> =
    Pin<Box<dyn Future<Output = Result<MessageReading, IntakeError>> + Send + 'a>>;

/// The AI client a process builds once at start-up and shares by reference (AI-021, AI-023,
/// AI-024, D-2065): one reading of one message through `service::read_message`.
pub trait AiReader: Send + Sync {
    /// Reads `msg` in `environment` (the AI-008 gate), holding no connection while the AI answers.
    fn read<'a>(
        &'a self,
        pool: &'a PgPool,
        environment: Environment,
        msg: &'a MessageCall<'a>,
    ) -> ReadingFuture<'a>;
}

/// An [`AiReader`] over one transport and its settings (AI-023, AI-024).
#[derive(Debug)]
pub struct TurnClient<T> {
    transport: T,
    config: AiConfig,
}

impl<T> TurnClient<T> {
    /// The client over `transport` with `config` (the reply budget, model and daily cap).
    pub fn new(transport: T, config: AiConfig) -> Self {
        Self { transport, config }
    }
}

impl<T: Transport + Send + Sync> AiReader for TurnClient<T> {
    fn read<'a>(
        &'a self,
        pool: &'a PgPool,
        environment: Environment,
        msg: &'a MessageCall<'a>,
    ) -> ReadingFuture<'a> {
        Box::pin(read_message(
            pool,
            (&self.transport, &self.config, environment),
            msg,
        ))
    }
}

/// The shared client handle (one per process).
pub type SharedAi = Arc<dyn AiReader>;

/// One handed-off message: its request, inbox or page message row, sender, arrival and, for the
/// web chat page, its chat session (IDs and a time only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandOff {
    conversation: Uuid,
    message: Uuid,
    contact: Uuid,
    received_at: Timestamp,
    session: Option<Uuid>,
}

impl HandOff {
    fn payload(&self) -> serde_json::Value {
        let mut payload = json!({
            "conversation": self.conversation,
            "message": self.message,
            "contact": self.contact,
            "received_at": self.received_at.to_string(),
        });
        if let Some(session) = self.session {
            payload["session"] = json!(session);
        }
        payload
    }

    fn parse(payload: &serde_json::Value) -> Option<Self> {
        let id = |k: &str| payload[k].as_str().and_then(|v| Uuid::parse_str(v).ok());
        let session = match &payload["session"] {
            serde_json::Value::Null => None,
            _ => Some(id("session")?),
        };
        Some(Self {
            conversation: id("conversation")?,
            message: id("message")?,
            contact: id("contact")?,
            received_at: payload["received_at"].as_str()?.parse().ok()?,
            session,
        })
    }
}

/// What an AI reading contributes to the step (AI-010, INT-040, D-7596, D-7614): catalog names only.
/// The trade is kept from [`ASK_CONFIDENCE`], which may ask her about it; only a `sure` one, from
/// [`HIGH_CONFIDENCE`], acts alone or brings a job type, itself at least [`HIGH_CONFIDENCE`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiPick {
    /// The category code the AI read.
    pub trade: String,
    /// The job type of `trade` it read, lower-case; `None` when it was not sure, which leaves
    /// every job type of the trade open.
    pub job_type: Option<String>,
    /// Whether the trade's confidence is at least [`HIGH_CONFIDENCE`]; if not, it is only offered.
    pub sure: bool,
}

impl AiPick {
    /// INT-040, D-7614: the pick in `reading`, or `None` when its trade confidence is under
    /// [`ASK_CONFIDENCE`]: the step then runs on the AI-off path, as for no reading (INT-021).
    fn of(reading: IntakeReading) -> Option<Self> {
        Self::graded(
            (reading.trade, reading.trade_confidence),
            (reading.job_type, reading.job_type_confidence),
        )
    }

    /// [`Self::of`] over the (trade, confidence) and (job type, confidence) read.
    pub(crate) fn graded(
        (trade, trade_confidence): (String, f64),
        (job_type, job_confidence): (String, f64),
    ) -> Option<Self> {
        let sure = trade_confidence >= HIGH_CONFIDENCE;
        let job_sure = sure && job_confidence >= HIGH_CONFIDENCE;
        (trade_confidence >= ASK_CONFIDENCE).then(|| Self {
            trade,
            job_type: job_sure.then_some(job_type),
            sure,
        })
    }

    /// D-102, D-105, D-7596: the (trade, job type) pair this pick adds beside the pairs of the
    /// `keywords` reading of the same reply: none when it was not sure of the job type or the
    /// keywords already name a job type of that trade. It only adds, so a keyword
    /// license-boundary pair always stays a candidate.
    pub(crate) fn pair(&self, keywords: &KeywordReading) -> Option<(String, String)> {
        let job_type = self.job_type.as_ref()?;
        let mut named = keywords.job_types.iter().chain(&keywords.licensed_only);
        let already = named.any(|(trade, _)| *trade == self.trade);
        (!already).then(|| (self.trade.clone(), job_type.clone()))
    }
}

/// What the current task is doing with the AI step.
enum Turn {
    /// A turn's transaction: hand the step off, keeping the hand-off here; `true` for the web
    /// chat page's scope ([`page_handing_off`]), which hands off only the page sink's step.
    Hand(Mutex<Option<HandOff>>, bool),
    /// The turn applying a reading: what it read, `None` on the AI-off path.
    Read(Option<AiPick>),
}

tokio::task_local! {
    static TURN: Turn;
}

/// Runs `work` (the webhook's transaction) with the AI step handed off rather than run inline
/// (AI-029); returns its output and the text handed off, if one was.
pub fn handing_off<F: Future>(work: F) -> impl Future<Output = (F::Output, Option<HandOff>)> {
    scoped(false, work)
}

/// AI-029, D-7308: runs `work` (the web chat page turn's transaction) with the page sink's AI
/// step handed off rather than run inline; returns its output and the message handed off, if one
/// was. The caller reads it with [`read_page`] after the commit and applies it with
/// [`apply_page`].
pub fn page_handing_off<F: Future>(work: F) -> impl Future<Output = (F::Output, Option<HandOff>)> {
    scoped(true, work)
}

/// The hand-off scope of [`handing_off`] and [`page_handing_off`], returned unawaited so it adds
/// no future layer around the caller's work.
fn scoped<F: Future>(page: bool, work: F) -> impl Future<Output = (F::Output, Option<HandOff>)> {
    TURN.scope(Turn::Hand(Mutex::new(None), page), async {
        let out = work.await;
        let hand = TURN.with(|turn| match turn {
            Turn::Hand(cell, _) => cell.lock().ok().and_then(|mut h| h.take()),
            Turn::Read(_) => None,
        });
        (out, hand)
    })
}

/// What the AI read for the step being applied, if any (AI-010). No read happens here:
/// `try_with` fails only outside an AI turn's scope, where nothing was read (D-7412).
pub(crate) fn read_pick() -> Option<AiPick> {
    TURN.try_with(|turn| match turn {
        Turn::Read(pick) => pick.clone(),
        Turn::Hand(..) => None,
    })
    .unwrap_or_default()
}

/// Whether `text` holds a letter once the scrubber's [`REMOVED`] marks are taken out.
pub(crate) fn has_letter(text: &str) -> bool {
    text.replace(REMOVED, " ").chars().any(char::is_alphabetic)
}

fn marker(message: Uuid) -> String {
    format!("{MARKER}{}", message.simple())
}

/// AI-029, PRIV-008, R11: inside [`handing_off`] (text, `session` `None`) or
/// [`page_handing_off`] (page, `session` the chat session), hands `msg`'s reading step off as the
/// module comment says and returns `true`; elsewhere, in the other sink's scope, or when `text`
/// has nothing to read (no letter outside the scrubber's mark), returns `false` and writes nothing.
/// `text` is all the AI is given and what the step then reads as her words; the caller cuts any
/// ZIP from it (`order::without_zip`; INT-049, AI-028, D-7601).
///
/// # Errors
///
/// [`IntakeError::Database`] or `keep_words`'s error.
pub(crate) async fn hand_off(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    (conversation, session): (Uuid, Option<Uuid>),
    text: &str,
) -> Result<bool, IntakeError> {
    let ours = TURN
        .try_with(|t| matches!(t, Turn::Hand(_, page) if *page == session.is_some()))
        .unwrap_or(false);
    if !ours || !has_letter(text) {
        return Ok(false);
    }
    let (message, at) = (msg.inbox_id, msg.received_at);
    models::insert_plain(tx, conversation, (&marker(message), WAITING), at).await?;
    keep_words(tx, (conversation, message), message, (text, at)).await?;
    let hand = HandOff {
        conversation,
        message,
        contact: msg.contact,
        received_at: at,
        session,
    };
    let mut task = NewTask::new(AI_TURN_KIND, hand.payload(), at + BACKSTOP_AFTER);
    task.dedupe_key = Some(format!("{AI_TURN_KIND}:{}", message.simple()));
    enqueue_task(tx, &task)
        .await
        .map_err(|_| IntakeError::Database)?;
    TURN.with(|turn| {
        if let Turn::Hand(cell, _) = turn
            && let Ok(mut slot) = cell.lock()
        {
            *slot = Some(hand);
        }
    });
    Ok(true)
}

/// AI-029, JOB-006: claims `msg`'s hand-off once, under the homeowner lock the caller holds: only
/// while its marker waits, is not taken and no newer hand-off in the request supersedes it.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn claim(
    tx: &mut PgConnection,
    conversation: Uuid,
    msg: &TextIn<'_>,
) -> Result<bool, IntakeError> {
    let key = marker(msg.inbox_id);
    let free = sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
               AND question_id = $2 AND choice = $3)
             AND NOT EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
               AND question_id = $2 AND choice = $4)
             AND NOT EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
               AND question_id LIKE 'ai_turn.%' AND choice = $3 AND answered_at > $5))
             AS "free!""#,
        conversation,
        key,
        WAITING,
        TAKEN,
        msg.received_at.to_sqlx() as _
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    if free {
        models::insert_plain(tx, conversation, (&key, TAKEN), msg.received_at).await?;
    }
    Ok(free)
}

/// AI-029, D-7602: when the newest hand-off of `conversation` still pending (waiting, not taken) was
/// made; `None` when none is.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn pending_since(
    tx: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<Timestamp>, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT max(w.answered_at) FROM intake.intake_answer w
            WHERE w.conversation_id = $1 AND w.question_id LIKE 'ai_turn.%' AND w.choice = $2
              AND NOT EXISTS (SELECT 1 FROM intake.intake_answer t
                WHERE t.conversation_id = $1 AND t.question_id = w.question_id
                  AND t.choice = $3)"#,
        conversation,
        WAITING,
        TAKEN
    )
    .fetch_one(tx)
    .await
    .map(|at| at.map(|at| at.to_jiff()))
    .map_err(|_| IntakeError::Database)
}

/// AI-029, INT-021, D-7602: whether a hand-off made at `since` is overdue at `now`: past its
/// backstop, so no reading of it is still out and the step is taken on the AI-off path.
pub(crate) fn overdue(since: Timestamp, now: Timestamp) -> bool {
    now >= since + BACKSTOP_AFTER
}

/// INT-021, INT-043, D-7602: the hand-off of page message `msg` of request `conversation` when it
/// still waits and is [`overdue`] at the message's time, for a repeated `POST`: the process stopped
/// between the page's two phases, so [`apply_page`] with no pick shows the step.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn overdue_page(
    tx: &mut PgConnection,
    (conversation, session): (Uuid, Uuid),
    msg: &TextIn<'_>,
) -> Result<Option<HandOff>, IntakeError> {
    let since = models::latest_answer_time(tx, conversation, &marker(msg.inbox_id)).await?;
    let since = since.filter(|since| overdue(*since, msg.received_at));
    Ok(since.map(|received_at| HandOff {
        conversation,
        message: msg.inbox_id,
        contact: msg.contact,
        received_at,
        session: Some(session),
    }))
}

/// AI-029, INT-005, JOB-006 (D-7288): claims every hand-off of `conversation` still pending (its
/// marker waiting and not taken) at `at`, under the homeowner lock the caller holds, so a turn or
/// backstop that runs later takes nothing, and purges the held words of every hand-off it claims
/// (PRIV-008, D-7308); `true` when one was pending. The SAFE path calls it to ask the step a 911
/// hold kept pending, once.
///
/// # Errors
///
/// [`IntakeError::Database`] or [`IntakeError::Quotes`].
pub(crate) async fn claim_pending(
    tx: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let claimed = sqlx::query_scalar!(
        r#"INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at)
           SELECT DISTINCT w.conversation_id, w.question_id, $3, $4::timestamptz
             FROM intake.intake_answer w
            WHERE w.conversation_id = $1 AND w.question_id LIKE 'ai_turn.%' AND w.choice = $2
              AND NOT EXISTS (SELECT 1 FROM intake.intake_answer t
                WHERE t.conversation_id = $1 AND t.question_id = w.question_id
                  AND t.choice = $3)
           RETURNING question_id"#,
        conversation,
        WAITING,
        TAKEN,
        at.to_sqlx() as _
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    purge_claimed(tx, &claimed).await?;
    Ok(!claimed.is_empty())
}

/// PRIV-008: purges the held words of each claimed marker `keys` names.
async fn purge_claimed(tx: &mut PgConnection, keys: &[String]) -> Result<(), IntakeError> {
    for key in keys {
        if let Some(message) = key
            .strip_prefix(MARKER)
            .and_then(|m| Uuid::parse_str(m).ok())
        {
            purge_job_text(tx, message)
                .await
                .map_err(|_| IntakeError::Quotes)?;
        }
    }
    Ok(())
}

/// INT-038, CON-009, CON-013 (D-7308): whether the page hand-off `msg` of request `conversation`
/// may show nothing new: chat `session` is gone, age-stopped or no longer this contact's and
/// request's, or her number is on the suppression list (or its listing key cannot be built, as
/// during a key rotation). Under the homeowner lock the caller holds; the number's opt-out lock is
/// taken after it, as the page opt-out takes it.
///
/// # Errors
///
/// [`IntakeError::Database`] or [`IntakeError::Vault`].
pub(crate) async fn page_stopped(
    tx: &mut PgConnection,
    (session, vault): (Uuid, &Vault),
    msg: &TextIn<'_>,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    let live = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.web_chat_session WHERE id = $1
             AND NOT age_stopped AND contact_id = $2 AND conversation_id = $3) AS "live!""#,
        session,
        msg.contact,
        conversation
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    if !live {
        return Ok(true);
    }
    let digests = phone_digests(tx, msg.contact)
        .await
        .map_err(|_| IntakeError::Vault)?;
    let Some(key) = listing_key(vault, &digests) else {
        return Ok(true);
    };
    let unlisted = still_unlisted(tx, &key)
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(!unlisted)
}

/// Her held scrubbed words for the handed-off `message` (PRIV-008).
async fn held_words(db: &mut PgConnection, message: Uuid) -> Result<String, IntakeError> {
    let kept = description(db, message)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    Ok(kept.map(|d| d.text()).unwrap_or_default())
}

/// AI-004, AI-028, AI-029, AI-023: the reading of the handed-off message; its [`AiPick`] when
/// it came back sure of a trade for a step still current, else `None` (the AI-off path, INT-021). The words and the open
/// trades are read on one short connection, released before the AI is awaited.
async fn read(
    pool: &PgPool,
    (ai, environment): (&dyn AiReader, Environment),
    hand: &HandOff,
) -> Result<Option<AiPick>, IntakeError> {
    let mut db = pool.acquire().await.map_err(|_| IntakeError::Database)?;
    let words = held_words(&mut db, hand.message).await?;
    let open = open_trades(&mut db)
        .await
        .map_err(|_| IntakeError::Database)?;
    drop(db);
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let text = scrub(&words, &known, &mut NameMemory::default());
    let call = MessageCall {
        conversation: hand.conversation,
        message: hand.message,
        received_at: hand.received_at,
        web_chat: hand.session,
        text: &text,
        open: &open,
    };
    Ok(match ai.read(pool, environment, &call).await? {
        MessageReading::Current(reading) => AiPick::of(reading),
        MessageReading::NotYet | MessageReading::AiOff(_) | MessageReading::Discarded => None,
    })
}

/// INT-043, INT-021, R11: takes the handed-off step in one transaction with `pick` (the AI's, or
/// `None` for the AI-off path) and purges the held words on every outcome (PRIV-008, D-7274): taken,
/// superseded, already taken, held by a 911 hold or refused; a later backstop then reads no words.
async fn apply(
    pool: &PgPool,
    secret: &SecretString,
    hand: &HandOff,
    (pick, settings): (Option<AiPick>, Settings),
) -> Result<Vec<Queued>, IntakeError> {
    let mut tx = pool.begin().await.map_err(|_| IntakeError::Database)?;
    let words = held_words(&mut tx, hand.message).await?;
    let msg = hand.message_in(&words);
    let step = crate::order_dispatch::ai_answer(&mut tx, secret, &msg, hand.conversation, settings);
    let texts = TURN.scope(Turn::Read(pick), step).await?;
    purge_job_text(&mut tx, hand.message)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(texts.unwrap_or_default())
}

impl HandOff {
    /// The handed-off message as the step reads it: the held `words` (her description and this
    /// reply), no keyword flags.
    fn message_in<'w>(&self, words: &'w str) -> TextIn<'w> {
        TextIn {
            inbox_id: self.message,
            contact: self.contact,
            inbound: Inbound {
                words,
                opt_out: false,
                help: false,
                emergency: false,
                ai_spanish: None,
            },
            received_at: self.received_at,
        }
    }
}

/// AI-004, AI-021, AI-028, AI-029, AI-023 (D-7308): the reading of a page hand-off of chat
/// `session`, awaited with no connection held: `read_message` with `web_chat: Some(session)`, so
/// an unverified code and a request before its consent record and area check make no call; the
/// pick when it came back current and sure, else `None` (the AI-off path, INT-021). A hand-off that is
/// not this session's page hand-off reads nothing.
///
/// # Errors
///
/// [`IntakeError::Database`] or the reading's error.
pub async fn read_page(
    pool: &PgPool,
    (ai, environment): (&dyn AiReader, Environment),
    session: Uuid,
    hand: &HandOff,
) -> Result<Option<AiPick>, IntakeError> {
    if hand.session != Some(session) {
        return Ok(None);
    }
    read(pool, (ai, environment), hand).await
}

/// INT-005, INT-021, INT-038, INT-043, PRIV-008, AI-029 (D-7308): applies a page hand-off of chat
/// `session` on the caller's connection, after `web_chat::lock_chat_page` returned `Some` (this
/// takes no chat lock), with `pick` from [`read_page`] (`None`: the fixed bank question). `None`
/// when nothing new is shown: a 911 text waits for SAFE, the session is age-stopped or opted out
/// ([`page_stopped`]), the request is closed, or the marker is taken or superseded; else the page
/// replies of the step. The held words are purged on every outcome.
///
/// # Errors
///
/// [`IntakeError::Database`], [`IntakeError::Quotes`] or a step's error.
pub async fn apply_page(
    tx: &mut PgConnection,
    (session, vault): (Uuid, &Vault),
    hand: &HandOff,
    (pick, settings): (Option<AiPick>, Settings),
) -> Result<Option<Vec<PageReply>>, IntakeError> {
    let words = held_words(tx, hand.message).await?;
    let replies = if hand.session == Some(session) {
        let msg = hand.message_in(&words);
        let step = crate::order_dispatch::ai_page_answer(
            tx,
            (session, vault),
            &msg,
            hand.conversation,
            settings,
        );
        TURN.scope(Turn::Read(pick), step).await?
    } else {
        None
    };
    purge_job_text(tx, hand.message)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    Ok(replies)
}

/// AI-029, AI-023, AI-028, AI-008, INT-021, INT-043 (D-2065): the AI turn of a handed-off text,
/// run by the route after its transaction committed: the reading through `ai` (none: the AI-off
/// path, no request made), then the step it leads to. Returns the texts queued. A page hand-off
/// (D-7308, D-7460) is refused: no call, nothing queued; its backstop purges the words.
///
/// # Errors
///
/// [`IntakeError::Database`] or a step's error; the backstop then takes the step.
pub async fn run_ai_turn(
    pool: &PgPool,
    secret: &SecretString,
    (ai, environment): (Option<&dyn AiReader>, Environment),
    hand: HandOff,
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    if hand.session.is_some() {
        return Ok(Vec::new());
    }
    let pick = match ai {
        Some(ai) => read(pool, (ai, environment), &hand).await?,
        None => None,
    };
    apply(pool, secret, &hand, (pick, settings)).await
}

/// AI-029, INT-021, JOB-006 (D-2065): the [`AI_TURN_KIND`] backstop: the handed-off step on the
/// AI-off path at once (its reply budget is spent), or nothing when the route or the SAFE path
/// already took it or a 911 hold keeps it pending (INT-005, D-7288). A page hand-off's backstop
/// (D-7308) shows and sends nothing: it purges the held words (PRIV-008) and leaves the marker
/// waiting.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed step.
pub async fn run_ai_turn_at(
    pool: PgPool,
    secret: SecretString,
    task: Claimed,
) -> Result<(), HandlerError> {
    let hand = HandOff::parse(&task.payload).ok_or(HandlerError(BAD_PAYLOAD))?;
    if hand.session.is_some() {
        let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
        return purge_job_text(&mut db, hand.message)
            .await
            .map(|_| ())
            .map_err(|_| HandlerError(FAILED));
    }
    let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
    let switch = laftly_messaging::api::spanish_switch(&mut db).await;
    drop(db);
    let settings = Settings {
        spanish_conversations_on: switch.map_err(|_| HandlerError(FAILED))?.is_on(),
        safety_call_on: false,
    };
    apply(&pool, &secret, &hand, (None, settings))
        .await
        .map(|_| ())
        .map_err(|_| HandlerError(FAILED))
}

/// Registers the [`AI_TURN_KIND`] backstop (AI-029, D-2065).
pub fn register_ai_turn(registry: &mut Registry, secret: &SecretString) {
    let secret = secret.clone();
    registry.register(AI_TURN_KIND, move |pool, task| {
        run_ai_turn_at(pool, secret.clone(), task)
    });
}
