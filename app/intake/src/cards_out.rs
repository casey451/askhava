//! The card sender: every approved or released job card goes out once (T251; CARD-025, CARD-001,
//! CARD-019, CARD-020, CARD-021, INT-029, INT-041, TXT-032, QH-005, CON-020; D-1521, D-2203,
//! D-2330, D-2708, D-3189).
//!
//! Every fact comes from `quotes`' job-text store (T411): the card, its category, its remaining
//! candidate job types and its emergency mark (`StoredCard`), and the scrubbed description. On
//! `intake.cards_approved` ([`send_approved`]) the card is `quotes::api::stored_card` for the
//! approved digest, sent only while `approved_card` holds (a changed card is
//! [`CardsSent::Refused`]); on `intake.emergency_released` ([`send_emergency`]) it is the first
//! of `quotes::api::unsent_cards` carrying the emergency mark, never a regular job's card waiting
//! in its approval window; once that card is sent, a rerun takes the request's sent emergency card
//! again, so a retry after the commit still sends TXT-032 once (D-3182). Since T747 (D-4748, closing
//! D-3189's one-release gap) the event names its job ([`send_emergency_job`]): each emergency job
//! of a request is released and sent once, a SPLIT's two included; an event queued before T747
//! carries no `job` and keeps the request-wide behaviour. No stored card (or no town) is [`IntakeError::NoStoredCard`]: nothing is
//! sent and the task fails, so it retries.
//!
//! Gates first, on both paths and every retry (D-3182): no consent record (`card_allowed`) sends
//! nothing ([`CardsSent::Stopped`]); a 911 text waiting for SAFE (`safe_hold`, INT-005) sends
//! nothing ([`CardsSent::Held`]) and the handler queues the same event again [`HOLD_RECHECK`] later.
//! In the transaction the job's row is locked first (`jobs::api::lock_for_quote_change`): a job in
//! Intake moves to Open (JOB-008, `move_to`), Open and No quotes yet go on (a rerun), and any other
//! status (a job cancelled by CLOSE, closed, not covered) sends nothing ([`CardsSent::Stopped`]).
//!
//! One transaction marks the card sent, builds the pool (`quotes::api::card_pool_at`, the job's own
//! town from `intake.property`, the band floor from the `band.<job>` answer T162 stores), records
//! one card per selected business (`send_job_cards`, `ON CONFLICT DO NOTHING`, so a repeat records
//! nothing), writes the job's first facts row (`jobs::api::record_job_facts`: exactly the stored
//! category and candidates) and queues each new card's notice: `queue_card_notice` (held whole
//! by quiet hours in `messaging`, its 24 hours from the actual send) or, on the emergency path,
//! `queue_emergency_card`. After the commit the homeowner's TXT-032 text goes through the steps
//! T240's job texts use: `may_text_request`, `messaging::api::send_window` (opt-out, quiet hours: a held
//! row waits in the outbox, whose sender holds it to the window) and one outbox row per job.
//!
//! T249 (CARD-024, D-1519, D-1521): the pool also gets the ZIP of the same `intake.property` row,
//! so `card_pool_at` fills the job's location and each business's reach, and the cards go through
//! `send_job_cards_in_reach`; a property with no stored ZIP matches by towns only.
//!
//! T716 (D-5606, CARD-001, CARD-016): a job whose request stored (trade, job type) pairs is sent
//! through `quotes::api::pair_pool_at` with the pairs the coverage count used
//! (`order_dispatch::send_pairs`), so the businesses carded are exactly those counted; a job with
//! no stored pair keeps `card_pool_at` with the stored card's facts.

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::{Claimed, Guarded, HandlerError, NewTask, enqueue};
use laftly_jobs::api::{JobStatus, job_number, lock_for_quote_change, move_to, record_job_facts};
use laftly_messaging::api::{
    CARDS_OUT_WEB_EMAIL, SendWindow, SendingNumber, UpdateChannel, cards_out_email_ready,
    held_until, load_lines, queue_cards_out_email, render, send_window, update_channel,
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
/// TXT-032: durable web-only cards-out notice kind.
pub const CARDS_OUT_WEB_TEMPLATE: &str = "cards_out_web";
/// The "How soon?" code of "Today, it's urgent" (INT-030), for TXT-032's extra lines.
const TODAY: &str = "today";
const BAD_PAYLOAD: &str = "bad intake card sender payload";
const FAILED: &str = "the intake card sender failed";
/// INT-005, D-3182: how long a card event held by a 911 text waiting for SAFE waits before it runs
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

    /// TXT-035, D-3882: the keys with the configured business sending `number`; with none (the
    /// default) business texting counts as off and every card notice goes by email (BIZ-036).
    #[must_use]
    pub fn with_business_number(mut self, number: Option<SendingNumber>) -> Self {
        self.business = number;
        self
    }
}

/// What one run of the sender did (CARD-025).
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

/// The `intake.cards_approved` handler: [`run_cards_approved_at`] at the wall clock.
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
/// INT-005, D-4196): [`send_approved`] at `now`, which stamps each card's `sent_at` (the start of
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

/// The `intake.emergency_released` handler `server` registers (INT-029, D-4748): with a `job` in
/// the payload [`send_emergency_job`], without one (an event queued before T747)
/// [`send_emergency`]: [`run_emergency_released_at`] at the wall clock.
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
/// INT-029, PICK-001, D-4196): the cards' `sent_at` and a held run's recheck are timed at `now`.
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

/// INT-005, D-3182: a held run queues `kind` with the same payload [`HOLD_RECHECK`] from `now`,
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
/// `conversation`, only while `approved_card` holds for it and the gates pass (module comment).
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
/// new and sends the TXT-032 text a failed run left unsent, once (D-3182).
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

/// INT-029, CARD-021, D-4748: as [`send_emergency`], for job `job` of request `conversation`
/// only: its unsent stored card carrying the emergency mark, else its sent one (a rerun records
/// nothing new, D-3182). A SPLIT's second emergency job gets its own event and so its own card.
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

/// INT-029, D-4748: the jobs of request `conversation` with a stored emergency card, sent or not,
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
/// sent one (D-3182, D-4748).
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

/// The send itself, then the TXT-032 text (module comment).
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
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
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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
    let mut sp = tx.begin().await.map_err(|_| IntakeError::Database)?;
    let link = crate::replies::quote_link(&mut sp, &keys.outbox, stored.job, now).await?;
    let queued =
        queue_cards_out_email(&mut sp, &keys.outbox, (contact, stored.job), (&body, &link))
            .await
            .map_err(|_| IntakeError::Outbox)?;
    if queued.is_some_and(|(_, created)| created) {
        sp.commit().await.map_err(|_| IntakeError::Database)?;
    } else {
        sp.rollback().await.map_err(|_| IntakeError::Database)?;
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
        true,
        &values,
    )
    .map_err(|_| IntakeError::Template)?;
    Ok(body.body)
}

/// CARD-001, CARD-024, D-1521: keep the release property's ID even for a later ZIP in town.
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
    .map_err(|_| IntakeError::Database)
}

/// JOB-008, D-3182: locks job `job`'s row in the caller's transaction, then the guarded move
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

/// The `intake_answer` question T162 stores the size or budget band floor under (BIZ-049).
fn band_question(job: Uuid) -> String {
    format!("band.{}", job.simple())
}

/// CARD-019, CARD-020, CARD-021: queues each new recipient's notice with the card text sent to
/// it; returns N, the job's card holders. TXT-035, BIZ-036, D-3881, D-3882: business texting is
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
    if count == 0 || !may_text_request(db, conversation).await? {
        return Ok(None);
    }
    let window = send_window(db, &keys.vault, contact, now)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    if !matches!(window, SendWindow::Now | SendWindow::Hold { .. }) {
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
        spanish_on: true,
    };
    let body = cards_out_text(reader, &out, &[]).map_err(|_| IntakeError::Template)?;
    let to = (contact, CARDS_OUT_TEMPLATE);
    Ok(Some(
        queue_body(db, &keys.outbox, to, &[stored.job], &body).await?,
    ))
}

/// TXT-032, D-5989, D-6037: snapshot the original count and update channel in the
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
    .map_err(|_| IntakeError::Database)?;
    Ok(())
}

/// INT-005, JOB-008 (Hermes L-1621): why the send stops, in its transaction. Request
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

/// CARD-007, CARD-023, L-1622: a worker clock earlier than `recorded_at` cannot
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
