//! Sends each approved or released job card to the businesses, once.
//!
//! Businesses must get exactly the card the homeowner approved, so the card comes from the stored
//! copy and is refused if it changed. One transaction marks it sent, records the businesses and
//! queues their notices, so a retry sends nothing twice. Nothing goes without a consent record, or
//! while a 911 text waits for SAFE.
//! Requirements: CARD-001, CARD-016, CARD-019, CARD-020, CARD-021, CARD-024, CARD-025, CON-020,
//! INT-005, INT-029, INT-041, JOB-008, QH-005, TXT-032.

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_core::api::{Claimed, Guarded, HandlerError, NewTask, enqueue};
use laftly_jobs::api::{JobStatus, job_number, lock_for_quote_change, move_to, record_job_facts};
use laftly_messaging::api::{
    CARDS_OUT_WEB_EMAIL, SendWindow, SendingNumber, UpdateChannel, cards_out_email_ready,
    held_until, load_lines, queue_cards_out_email, render, send_window, spanish_switch,
    update_channel,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::{Vault, update_status};
use laftly_quotes::api::{
    CardLines, CardNotice, CardPool, CardsOut, Pool, Reader, Recipient, SLOW_AT_MOST, StoredCard,
    band_floor_cents, card_holders, card_pool_at, cards_out_text, description, mark_card_sent,
    pair_pool_at, queue_card_notice, queue_emergency_card, send_job_cards_in_reach, sent_card,
    stored_card, unsent_cards,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::handlers::queue_body;
use crate::models::{self, IntakeError};
use crate::order_dispatch::send_pairs;
use crate::rules::language_from_code;
use crate::service::{
    EMERGENCY_RELEASED_KIND, Queued, card_allowed, how_soon, may_text_request, safe_hold,
};
use crate::summary_step::{CARDS_APPROVED_KIND, approved_card};

/// TXT-032's template ID, the cards-out text's first sentence.
pub const CARDS_OUT_TEMPLATE: &str = "request_out";
/// The key of the same notice for a request made only in the web chat (TXT-032). Such a request has
/// no consent for texts, so the notice is stored for the chat page to show, in the transaction
/// that sends the cards.
pub const CARDS_OUT_WEB_TEMPLATE: &str = "cards_out_web";
/// The "How soon?" code of "Today, it's urgent" (INT-030). The cards-out text then has extra lines,
/// so an urgent homeowner knows what to do while waiting (TXT-032).
const TODAY: &str = "today";
// A failed task's error is stored and shown to the owner, so these two fixed sentences are all a
// failure says. They never quote the payload, the card or a database error, which could hold a
// homeowner's words.
const BAD_PAYLOAD: &str = "bad intake card sender payload";
const FAILED: &str = "the intake card sender failed";
/// INT-005: how long a card event held by a 911 text waiting for SAFE waits before it runs
/// again; it repeats until SAFE comes or the job leaves Intake (INT-019's close ends it).
pub const HOLD_RECHECK: SignedDuration = SignedDuration::from_mins(5);

/// What the sender needs and never logs: the outbox key and the vault `messaging` reads her number
/// from for the send window (SEC-018, PRIV-004).
pub struct CardsOutKeys {
    outbox: SecretString,
    vault: Vault,
    business: Option<SendingNumber>,
}

impl CardsOutKeys {
    /// The `ID_SECRET` as outbox key and the vault.
    #[must_use]
    pub fn new(outbox: SecretString, vault: Vault) -> Self {
        Self {
            outbox,
            vault,
            business: None,
        }
    }

    /// TXT-035: the keys with the configured business sending `number`; with none (the
    /// default) business texting counts as off and every card notice goes by email (BIZ-036).
    #[must_use]
    pub fn with_business_number(mut self, number: Option<SendingNumber>) -> Self {
        self.business = number;
        self
    }
}

/// What one run of the sender did (CARD-025).
///
/// A run goes in this order:
/// 1. The gates, on every path and every retry. No consent record sends nothing
///    ([`CardsSent::Stopped`]). A 911 text waiting for SAFE sends nothing yet
///    ([`CardsSent::Held`]), and the same event runs again [`HOLD_RECHECK`] later (INT-005).
/// 2. The card comes from `quotes`' stored copy and is never rebuilt here. An approved card goes
///    only while [`approved_card`] still holds for it, so a card that changed since is
///    [`CardsSent::Refused`] (CARD-007). An emergency card is found by its emergency mark, so a
///    regular card still waiting for approval never goes out this way (INT-029). No stored card,
///    or no town, is an error: nothing is sent and the task retries.
/// 3. One transaction does all of this, or none of it:
///    - locks the job's row. A job in Intake moves to Open, one in Open or No quotes yet goes on
///      (a rerun), and any other status is [`CardsSent::Stopped`] (JOB-008);
///    - marks the card sent;
///    - picks the businesses. When the request stored trade and job type pairs, those pairs are
///      used, so the businesses that get the card are exactly the ones the homeowner's coverage
///      text counted (CARD-001, CARD-016). The property's ZIP gives the distance to each
///      business; without a ZIP they match by town only (CARD-024);
///    - records one card per business. A repeat records nothing;
///    - writes the job's first facts row, with exactly the stored category and job types;
///    - queues each new card's notice. A regular one waits for quiet hours in `messaging`, and
///      its 24 hours start when it is really sent. An emergency one goes at once (QH-005).
/// 4. After the commit, the homeowner's "your request is out" text is queued, once per job. In
///    quiet hours it waits in the outbox (TXT-032).
///
/// A rerun after the commit finds the card already sent and only queues a text that a failed
/// run left out, so the homeowner hears once and no business is told twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardsSent {
    /// Sent: the businesses newly carded by this run and the TXT-032 text, if one was queued.
    Sent {
        /// The new recipients (none on a repeat).
        recipients: Vec<Recipient>,
        /// The cards-out text queued now, if any.
        text: Option<Queued>,
    },
    /// The card differs from the approved or previously sent one (CARD-007): nothing is sent.
    Refused,
    /// A 911 text of the request waits for SAFE (INT-005): nothing is sent; the handler queues the
    /// event again [`HOLD_RECHECK`] later.
    Held,
    /// No consent record (CON-007), or the job's status takes no cards (JOB-008: cancelled,
    /// closed, not covered or past the first quote): nothing is sent and the task is done.
    Stopped,
}

/// The `intake.cards_approved` handler at the wall clock, for tests: `server` registers
/// [`run_cards_approved_at`], whose clock a test can set.
///
/// # Errors
///
/// As [`run_cards_approved_at`].
pub async fn run_cards_approved(
    pool: PgPool,
    keys: Arc<CardsOutKeys>,
    task: Claimed,
) -> Result<(), HandlerError> {
    run_cards_approved_at(pool, keys, task, Timestamp::now()).await
}

/// The `intake.cards_approved` handler `server` registers on the worker clock (PICK-001,
/// INT-005): [`send_approved`] at `now`, which stamps each card's `sent_at` (the start of
/// its 24-hour quote window) and times a held run's recheck.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed send, so the task retries.
pub async fn run_cards_approved_at(
    pool: PgPool,
    keys: Arc<CardsOutKeys>,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let id = |key: &str| {
        task.payload[key]
            .as_str()
            .and_then(|v| v.parse::<Uuid>().ok())
    };
    let digest = task.payload["card"].as_str().map(str::to_owned);
    let (Some(conversation), Some(job), Some(digest)) = (id("conversation"), id("job"), digest)
    else {
        return Err(HandlerError(BAD_PAYLOAD));
    };
    let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
    let sent = send_approved(&mut db, &keys, (conversation, job, &digest), now).await;
    settle(&mut db, (CARDS_APPROVED_KIND, &task), sent, now).await
}

/// The `intake.emergency_released` handler at the wall clock (INT-029), for tests: `server`
/// registers [`run_emergency_released_at`]. A payload with a `job` sends that job's card; one
/// without sends the request's first unsent emergency card.
///
/// # Errors
///
/// As [`run_emergency_released_at`].
pub async fn run_emergency_released(
    pool: PgPool,
    keys: Arc<CardsOutKeys>,
    task: Claimed,
) -> Result<(), HandlerError> {
    run_emergency_released_at(pool, keys, task, Timestamp::now()).await
}

/// The `intake.emergency_released` handler `server` registers on the worker clock (INT-005,
/// INT-029, PICK-001): the cards' `sent_at` and a held run's recheck are timed at `now`.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed send, so the task retries.
pub async fn run_emergency_released_at(
    pool: PgPool,
    keys: Arc<CardsOutKeys>,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let id = |key: &str| {
        task.payload[key]
            .as_str()
            .and_then(|v| v.parse::<Uuid>().ok())
    };
    let conversation = id("conversation").ok_or(HandlerError(BAD_PAYLOAD))?;
    let job = match task.payload.get("job") {
        None => None,
        Some(_) => Some(id("job").ok_or(HandlerError(BAD_PAYLOAD))?),
    };
    let mut db = pool.acquire().await.map_err(|_| HandlerError(FAILED))?;
    let sent = match job {
        Some(job) => send_emergency_job(&mut db, &keys, (conversation, job), now).await,
        None => send_emergency(&mut db, &keys, conversation, now).await,
    };
    settle(&mut db, (EMERGENCY_RELEASED_KIND, &task), sent, now).await
}

/// INT-005: a held run queues `kind` with the same payload [`HOLD_RECHECK`] from `now`,
/// keyed by `task`'s row ID (a second run of the same task queues nothing more); an error fails
/// the task so it retries; anything else finishes it.
async fn settle(
    db: &mut PgConnection,
    (kind, task): (&'static str, &Claimed),
    sent: Result<CardsSent, IntakeError>,
    now: Timestamp,
) -> Result<(), HandlerError> {
    match sent {
        Ok(CardsSent::Held) => {
            let mut again = NewTask::new(kind, task.payload.clone(), now + HOLD_RECHECK);
            again.dedupe_key = Some(format!("{kind}:after:{}", task.id));
            enqueue(db, &again)
                .await
                .map(|_| ())
                .map_err(|_| HandlerError(FAILED))
        }
        Ok(_) => Ok(()),
        Err(_) => Err(HandlerError(FAILED)),
    }
}

/// CON-007, INT-005: `Some` when request `conversation` may not get cards now: no consent record
/// ([`CardsSent::Stopped`]) or a 911 text waiting for SAFE ([`CardsSent::Held`]).
async fn gate(db: &mut PgConnection, conversation: Uuid) -> Result<Option<CardsSent>, IntakeError> {
    if !card_allowed(db, conversation).await? {
        return Ok(Some(CardsSent::Stopped));
    }
    Ok(safe_hold(db, conversation)
        .await?
        .then_some(CardsSent::Held))
}

/// CARD-025, INT-041, CARD-007: sends job `job`'s card approved under `digest` in request
/// `conversation`, only while `approved_card` holds for it and the gates pass ([`CardsSent`]).
/// Safe to run twice. Call it outside a transaction (the vault read).
///
/// # Errors
///
/// [`IntakeError::NoStoredCard`] when no stored card has the digest; otherwise as [`send_stored`].
pub async fn send_approved(
    db: &mut PgConnection,
    keys: &CardsOutKeys,
    (conversation, job, digest): (Uuid, Uuid, &str),
    now: Timestamp,
) -> Result<CardsSent, IntakeError> {
    if let Some(stop) = gate(db, conversation).await? {
        return Ok(stop);
    }
    let stored = stored_card(db, job, digest)
        .await
        .map_err(|_| IntakeError::Quotes)?
        .ok_or(IntakeError::NoStoredCard)?;
    if !approved_card(db, (conversation, job), &stored.card).await? {
        return Ok(CardsSent::Refused);
    }
    send_stored(db, keys, (conversation, &stored), now).await
}

/// INT-029, CARD-021, CARD-025: sends at once the first unsent stored card of request
/// `conversation` that carries the emergency mark, the gates passing; a regular job's card is never
/// sent here. With none unsent it reruns the request's sent emergency card, which records nothing
/// new and sends the TXT-032 text a failed run left unsent, once.
///
/// # Errors
///
/// [`IntakeError::NoStoredCard`] when no emergency card is stored; otherwise as [`send_stored`].
pub async fn send_emergency(
    db: &mut PgConnection,
    keys: &CardsOutKeys,
    conversation: Uuid,
    now: Timestamp,
) -> Result<CardsSent, IntakeError> {
    if let Some(stop) = gate(db, conversation).await? {
        return Ok(stop);
    }
    let stored = emergency_card(db, conversation, None).await?;
    send_stored(db, keys, (conversation, &stored), now).await
}

/// INT-029, CARD-021: as [`send_emergency`], for job `job` of request `conversation`
/// only: its unsent stored card carrying the emergency mark, else its sent one (a rerun records
/// nothing new). A SPLIT's second emergency job gets its own event and so its own card.
///
/// # Errors
///
/// [`IntakeError::NoStoredCard`] when the job has no emergency card; otherwise as [`send_stored`].
pub async fn send_emergency_job(
    db: &mut PgConnection,
    keys: &CardsOutKeys,
    (conversation, job): (Uuid, Uuid),
    now: Timestamp,
) -> Result<CardsSent, IntakeError> {
    if let Some(stop) = gate(db, conversation).await? {
        return Ok(stop);
    }
    let stored = emergency_card(db, conversation, Some(job)).await?;
    send_stored(db, keys, (conversation, &stored), now).await
}

/// INT-029: the jobs of request `conversation` with a stored emergency card, sent or not,
/// in ID order; each gets its own `intake.emergency_released` event.
///
/// # Errors
///
/// [`IntakeError::Quotes`] or [`IntakeError::Database`].
pub(crate) async fn emergency_jobs(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<Uuid>, IntakeError> {
    let quotes = |_| IntakeError::Quotes;
    let unsent = unsent_cards(db, conversation).await.map_err(quotes)?;
    let mut jobs: std::collections::BTreeSet<Uuid> = unsent
        .into_iter()
        .filter(|c| c.facts.emergency)
        .map(|c| c.job)
        .collect();
    for job in models::request_jobs(db, conversation).await? {
        let sent = sent_card(db, job).await.map_err(quotes)?;
        if sent.is_some_and(|c| c.facts.emergency && c.request == conversation) {
            jobs.insert(job);
        }
    }
    Ok(jobs.into_iter().collect())
}

/// The first unsent emergency card of `conversation` (of job `only` when given), else its first
/// sent one.
async fn emergency_card(
    db: &mut PgConnection,
    conversation: Uuid,
    only: Option<Uuid>,
) -> Result<StoredCard, IntakeError> {
    let quotes = |_| IntakeError::Quotes;
    let wanted = |job: Uuid| only.is_none_or(|o| o == job);
    let unsent = unsent_cards(db, conversation).await.map_err(quotes)?;
    if let Some(card) = unsent
        .into_iter()
        .find(|c| c.facts.emergency && wanted(c.job))
    {
        return Ok(card);
    }
    let jobs = models::request_jobs(db, conversation).await?;
    for job in jobs.into_iter().filter(|j| wanted(*j)) {
        let sent = sent_card(db, job).await.map_err(quotes)?;
        if let Some(card) = sent.filter(|c| c.facts.emergency && c.request == conversation) {
            return Ok(card);
        }
    }
    Err(IntakeError::NoStoredCard)
}

/// The send itself, then the TXT-032 text (steps 3 and 4 of [`CardsSent`]).
///
/// # Errors
///
/// [`IntakeError::NoStoredCard`] with no town or eligible card, [`IntakeError::Quotes`] for a
/// match, stamp or notice failure, [`IntakeError::Job`] for facts or number, and text errors.
async fn send_stored(
    db: &mut PgConnection,
    keys: &CardsOutKeys,
    (conversation, stored): (Uuid, &StoredCard),
    now: Timestamp,
) -> Result<CardsSent, IntakeError> {
    let (town, zip) = property_place(db, conversation).await?;
    let band = models::latest_answer(db, conversation, &band_question(stored.job)).await?;
    let text = description(db, stored.job)
        .await
        .map_err(|_| IntakeError::Quotes)?
        .map(|d| d.text())
        .unwrap_or_default();
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    if let Some(stop) = stops(&mut tx, (conversation, stored.job), now).await? {
        return Ok(stop);
    }
    let floor = band.as_deref().and_then(band_floor_cents);
    let pool = matched_pool(
        &mut tx,
        (conversation, stored),
        (&town, zip.as_deref()),
        (text, floor),
        now,
    )
    .await?;
    // A replay must match the card that opened the original quote window.
    if !stamp_or_replay(&mut tx, stored, now).await? {
        return Ok(CardsSent::Refused);
    }
    let new = send_matched_cards(&mut tx, stored, &pool, now).await?;
    let parts = (&pool, keys.business.clone());
    let count = notices(&mut tx, (conversation, stored), parts, &new, now).await?;
    save_page_notice(&mut tx, (conversation, stored), count, now).await?;
    if !new.is_empty() {
        web_cards_email(&mut tx, keys, (conversation, stored), (&pool, count), now).await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let text = cards_out(db, keys, (conversation, stored), (&pool, count), now).await?;
    Ok(CardsSent::Sent {
        recipients: new,
        text,
    })
}

/// CARD-001, CARD-016: match the same stored trade and job-type pairs.
async fn matched_pool(
    tx: &mut PgConnection,
    (conversation, stored): (Uuid, &StoredCard),
    (town, zip): (&str, Option<&str>),
    (text, floor): (String, Option<u64>),
    now: Timestamp,
) -> Result<CardPool, IntakeError> {
    let pairs = send_pairs(tx, conversation, stored.facts.category.as_str()).await?;
    let place = ((town, zip), &stored.facts);
    match pairs {
        Some(pairs) => pair_pool_at(tx, place, (text, floor), &pairs, now).await,
        None => card_pool_at(tx, place, text, floor, now).await,
    }
    .map_err(|_| IntakeError::Quotes)
}

/// CARD-001: record the selected businesses, then the stored job facts.
async fn send_matched_cards(
    tx: &mut PgConnection,
    stored: &StoredCard,
    pool: &CardPool,
    now: Timestamp,
) -> Result<Vec<Recipient>, IntakeError> {
    let chosen = Pool {
        businesses: &pool.businesses,
        pauses: &pool.pauses,
    };
    let matched = (&pool.job, &chosen, &pool.reach);
    let new = send_job_cards_in_reach(tx, pool.map, stored.job, matched, now)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    record_job_facts(
        tx,
        stored.job,
        &stored.facts.category,
        &stored.facts.candidates,
    )
    .await
    .map_err(|_| IntakeError::Job)?;
    Ok(new)
}

/// TXT-032, TXT-034, TXT-018: queue the web-only cards-out email with the card transaction.
/// The savepoint reverses the link issue if no email is created (ineligible or deduplicated).
async fn web_cards_email(
    tx: &mut PgConnection,
    keys: &CardsOutKeys,
    (conversation, stored): (Uuid, &StoredCard),
    (pool, count): (&CardPool, u32),
    now: Timestamp,
) -> Result<(), IntakeError> {
    let consent = models::consent_records(tx, conversation).await?;
    if !consent.iter().any(|c| c.channel == "web_chat")
        || consent.iter().any(|c| c.channel == "sms")
    {
        return Ok(());
    }
    let (contact, language) = models::recipient(tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    if !cards_out_email_ready(tx, contact)
        .await
        .map_err(|_| IntakeError::Outbox)?
    {
        return Ok(());
    }
    let body = web_email_body(tx, stored.job, (pool, count), &language).await?;
    let mut sp = tx
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let link = crate::replies::quote_link(&mut sp, &keys.outbox, stored.job, now).await?;
    let queued =
        queue_cards_out_email(&mut sp, &keys.outbox, (contact, stored.job), (&body, &link))
            .await
            .map_err(|_| IntakeError::Outbox)?;
    if queued.is_some_and(|(_, created)| created) {
        sp.commit()
            .await
            .map_err(database_failure(IntakeError::Database))?;
    } else {
        sp.rollback()
            .await
            .map_err(database_failure(IntakeError::Database))?;
    }
    Ok(())
}

/// TXT-032: render the email using the same job number, count and trade as the worker.
async fn web_email_body(
    tx: &mut PgConnection,
    job: Uuid,
    (pool, count): (&CardPool, u32),
    language: &str,
) -> Result<String, IntakeError> {
    let number = job_number(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let count = count.to_string();
    let values = [
        ("job", number.as_str()),
        ("count", count.as_str()),
        ("trade", pool.category_name.as_str()),
    ];
    let body = render(
        CARDS_OUT_WEB_EMAIL,
        language_from_code(language),
        spanish_switch(tx)
            .await
            .map_err(|_| IntakeError::Database)?
            .is_on(),
        &values,
    )
    .map_err(|_| IntakeError::Template)?;
    Ok(body.body)
}

/// CARD-001, CARD-024: keep the release property's ID even for a later ZIP in town.
///
/// # Errors
/// [`IntakeError::NoStoredCard`] with no property town.
async fn property_place(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<(String, Option<String>), IntakeError> {
    let property = models::release_state(db, conversation)
        .await?
        .property
        .ok_or(IntakeError::NoStoredCard)?;
    let town = models::property_town(db, property)
        .await?
        .ok_or(IntakeError::NoStoredCard)?;
    let zip = property_zip(db, property, &town).await?;
    Ok((town, zip))
}

/// CARD-024, INT-049: town-only matching for a legacy property with no ZIP.
pub(crate) async fn property_zip(
    db: &mut PgConnection,
    property: Uuid,
    town: &str,
) -> Result<Option<String>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT p.zip
         FROM intake.property p
         WHERE p.id = $1 AND p.town = $2",
        property,
        town
    )
    .fetch_optional(db)
    .await
    .map(Option::flatten)
    .map_err(database_failure(IntakeError::Database))
}

/// JOB-008: locks job `job`'s row in the caller's transaction, then the guarded move
/// from Intake to Open (its cards go now; under the lock it applies only to a job in Intake);
/// Open and No quotes yet go on (a rerun or retry), any other status takes no cards.
async fn takes_cards(
    tx: &mut PgConnection,
    job: Uuid,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    let status = lock_for_quote_change(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?;
    let arrow = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(tx, job, arrow, now, Actor::System)
        .await
        .map_err(|_| IntakeError::Job)?;
    Ok(matches!(moved, Guarded::Applied(())) || status.takes_late_cards())
}

/// The `intake_answer` question that holds the low end of the job's size or budget (BIZ-049).
fn band_question(job: Uuid) -> String {
    format!("band.{}", job.simple())
}

/// CARD-019, CARD-020, CARD-021: queues each new recipient's notice with the card text sent to
/// it; returns N, the job's card holders. TXT-035, BIZ-036: business texting is
/// on only while the stored switch is on and `business` (the configured number) is set; a failed
/// switch read is [`IntakeError::Database`], so the task is retried, never counted as off.
async fn notices(
    tx: &mut PgConnection,
    (conversation, stored): (Uuid, &StoredCard),
    (pool, business): (&CardPool, Option<SendingNumber>),
    new: &[Recipient],
    now: Timestamp,
) -> Result<u32, IntakeError> {
    let quotes = |_| IntakeError::Quotes;
    let line = load_lines(tx, (None, business)).await;
    let line = line.map_err(|_| IntakeError::Database)?.business;
    let texting_on = line.texting_on && line.number.is_some();
    let holders = card_holders(tx, stored.job).await.map_err(quotes)?;
    let count = u32::try_from(holders.len()).map_err(|_| IntakeError::Quotes)?;
    let number = job_number(tx, stored.job)
        .await
        .map_err(|_| IntakeError::Job)?;
    let (_, language) = models::recipient(tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let lines = CardLines {
        sent_to: count,
        prefers_spanish: language == "es",
        fee_free: pool.fee_free,
    };
    let ids: Vec<Uuid> = new.iter().map(|r| r.business).collect();
    let known = laftly_businesses::api::businesses(tx, &ids)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    for r in new {
        let business = known.get(&r.business).ok_or(IntakeError::Quotes)?;
        let speaks = business.speaks_spanish;
        let card = stored.card.text_for(&lines, speaks);
        let notice = CardNotice {
            number,
            category: &pool.category_name,
            town: &pool.town_name,
            card: &card,
        };
        let pair = (stored.job, r.business);
        if stored.facts.emergency {
            queue_emergency_card(tx, pair, &notice, now).await
        } else {
            queue_card_notice(tx, pair, &notice, (texting_on, now)).await
        }
        .map_err(quotes)?;
    }
    Ok(count)
}

/// TXT-032, CON-021, QH-001: the cards-out text, once per job, when at least one business holds
/// the card, the homeowner consented and her number may be texted.
async fn cards_out(
    db: &mut PgConnection,
    keys: &CardsOutKeys,
    (conversation, stored): (Uuid, &StoredCard),
    (pool, count): (&CardPool, u32),
    now: Timestamp,
) -> Result<Option<Queued>, IntakeError> {
    let Some((contact, language)) = models::recipient(db, conversation).await? else {
        return Err(IntakeError::UnknownRequest);
    };
    if !may_text_request(db, conversation).await? {
        return Ok(None);
    }
    let window = send_window(db, &keys.vault, contact, now)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    if window == SendWindow::NotTextable {
        crate::quote_callback::check(db, &keys.vault, (conversation, contact), now).await?;
    }
    if count == 0 || !matches!(window, SendWindow::Now | SendWindow::Hold { .. }) {
        return Ok(None);
    }
    let number = job_number(db, stored.job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let out = CardsOut {
        job: &number,
        count,
        trade: &pool.category_name,
        held_until: (!stored.facts.emergency).then(|| held_until(now)).flatten(),
        today: how_soon(db, conversation).await?.as_deref() == Some(TODAY),
        slow_at_most: SLOW_AT_MOST,
    };
    let reader = Reader {
        wanted: language_from_code(&language),
        spanish_on: spanish_switch(db)
            .await
            .map_err(|_| IntakeError::Database)?
            .is_on(),
    };
    let body = cards_out_text(reader, &out, &[]).map_err(|_| IntakeError::Template)?;
    let to = (contact, CARDS_OUT_TEMPLATE);
    Ok(Some(
        queue_body(db, &keys.outbox, to, &[stored.job], &body).await?,
    ))
}

/// TXT-032: snapshot the original count and update channel in the
/// recipients' transaction, independent of the SMS send window and without opening an address.
async fn save_page_notice(
    tx: &mut PgConnection,
    (conversation, stored): (Uuid, &StoredCard),
    count: u32,
    now: Timestamp,
) -> Result<(), IntakeError> {
    if count == 0 || may_text_request(tx, conversation).await? {
        return Ok(());
    }
    if !models::consent_records(tx, conversation)
        .await?
        .iter()
        .any(|r| r.channel == "web_chat")
    {
        return Ok(());
    }
    let (contact, _) = models::recipient(tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let channel = update_channel(tx, contact)
        .await
        .map_err(|_| IntakeError::Database)?;
    let email = matches!(channel, UpdateChannel::Email | UpdateChannel::Both)
        && update_status(tx, contact)
            .await
            .map_err(|_| IntakeError::Vault)?
            .is_some_and(|s| !s.bounced);
    let held = (!stored.facts.emergency).then(|| held_until(now)).flatten();
    sqlx::query!(
        "INSERT INTO intake.page_notice (job, kind, count, held_until, mail_on_file, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (job, kind) DO NOTHING",
        stored.job,
        CARDS_OUT_WEB_TEMPLATE,
        i64::from(count),
        held.map(|t| t.to_sqlx()) as _,
        email,
        now.to_sqlx() as _
    )
    .execute(tx)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    Ok(())
}

/// INT-005, JOB-008: why the send stops, in its transaction. Request
/// `conversation`'s row is locked and the SAFE hold read again under it: a 911 text's hold takes the
/// same lock (`start_hold`), so one that lands after [`gate`] read none holds the cards here
/// ([`CardsSent::Held`]) and never goes out beside them. Then [`takes_cards`] for job `job`.
async fn stops(
    tx: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    now: Timestamp,
) -> Result<Option<CardsSent>, IntakeError> {
    models::lock_conversation(tx, conversation).await?;
    if safe_hold(tx, conversation).await? {
        return Ok(Some(CardsSent::Held));
    }
    let takes = takes_cards(tx, job, now).await?;
    Ok((!takes).then_some(CardsSent::Stopped))
}

/// CARD-007, CARD-023: a worker clock earlier than `recorded_at` cannot
/// stamp a first send. Retry without committing the job transition or any notices.
/// Only the identical stored card may supply new recipients on a replay.
async fn stamp_or_replay(
    tx: &mut PgConnection,
    stored: &StoredCard,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    let quotes = |_| IntakeError::Quotes;
    if mark_card_sent(tx, stored.job, &stored.digest, now)
        .await
        .map_err(quotes)?
    {
        return Ok(true);
    }
    let sent = sent_card(tx, stored.job)
        .await
        .map_err(quotes)?
        .ok_or(IntakeError::NoStoredCard)?;
    Ok(sent == *stored)
}
