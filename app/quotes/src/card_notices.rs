//! Queues the message that tells a business about a new job card, and counts how many got it.
//!
//! It goes to the owner and every member who handles cards, by email, and by text only to phones
//! that may get one. It holds the card's text and a link to the signed-in page, never a photo or a
//! photo link. No card goes before the welcome email. The "Quote by" time is set when the message
//! is sent, not when it is queued. [`sent_count`] counts the businesses whose message was accepted
//! and did not bounce.
//!
//! Requirements: BIZ-019, BIZ-036, BIZ-037, CARD-005, CARD-019, CARD-020, CON-020, PRIV-027,
//! TXT-036, WORD-002.

use jiff::Timestamp;
use laftly_businesses::api::{NoticePurpose, business_statement, may_get_cards, notice_recipients};
use laftly_core::api::{NewTask, brand, enqueue};
use laftly_messaging::api::{BUSINESS_NOTICE_KIND, JOB_CARD_TEMPLATE, card_notices_accepted};
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{self, QuotesError};

/// The signed-in job page a card email links to, on the brand's domain; the job number follows
/// (PRIV-027).
#[must_use]
pub fn job_page_prefix() -> String {
    format!("https://{}/b/jobs/", brand().domain())
}

/// PICK-001, CARD-020: the quote window's length; `messaging` writes "Quote by" as the
/// send time plus this, so a card held to 8 a.m. (QH-005) counts from 8 a.m.
pub const QUOTE_HOURS: i64 = 24;

/// What one card notice says (CARD-020): no homeowner name, address, contact or photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardNotice<'a> {
    /// The job's request number.
    pub number: i64,
    /// The category's plain name, as in the subject.
    pub category: &'a str,
    /// The town.
    pub town: &'a str,
    /// The stored card text sent to this business (`JobCard::text_for`).
    pub card: &'a str,
}

/// The payload of one business's card notice (CARD-020, PRIV-027); public for its test.
#[must_use]
pub fn card_payload(
    (job, business): (Uuid, Uuid),
    notice: &CardNotice<'_>,
    (to, texts): (&[Uuid], &[Value]),
) -> Value {
    json!({
        "template": JOB_CARD_TEMPLATE,
        "business": business, "job": job, "to": to, "texts": texts,
        "values": {"trade": notice.category, "town": notice.town, "job": notice.number,
                   "quote_hours": QUOTE_HOURS},
        "card": notice.card, "statement": business_statement(),
        "page": format!("{}{}", job_page_prefix(), notice.number),
    })
}

/// CARD-020, BIZ-037, CON-020: queues `business`'s card notice for `job` at `now`, once
/// per job and business; `false` when the business may not get cards yet or has nobody to send to.
/// `business_texting_on` is the business-texting switch (TXT-035).
///
/// # Errors
/// [`QuotesError::Database`].
pub async fn queue_card_notice(
    tx: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    notice: &CardNotice<'_>,
    (business_texting_on, now): (bool, Timestamp),
) -> Result<bool, QuotesError> {
    if !may_get_cards(tx, business)
        .await
        .map_err(|_| QuotesError::Database)?
    {
        return Ok(false);
    }
    let people = notice_recipients(tx, business, NoticePurpose::Cards, business_texting_on)
        .await
        .map_err(|_| QuotesError::Database)?;
    if people.is_empty() {
        return Ok(false);
    }
    let to: Vec<Uuid> = people
        .iter()
        .filter(|p| p.email)
        .map(|p| p.mailbox)
        .collect();
    let texts: Vec<Value> = people
        .iter()
        .flat_map(|p| {
            p.phones
                .iter()
                .map(|ph| json!({"mailbox": p.mailbox, "phone": ph}))
        })
        .collect();
    let payload = card_payload((job, business), notice, (&to, &texts));
    let mut task = NewTask::new(BUSINESS_NOTICE_KIND, payload, now);
    task.dedupe_key = Some(format!("{BUSINESS_NOTICE_KIND}.card.{job}.{business}"));
    enqueue(tx, &task)
        .await
        .map_err(|_| QuotesError::Database)?;
    Ok(true)
}

/// CARD-019, TD-TXT-22: how many of `job`'s card holders had their card notice accepted and not
/// every one hard-bounced; the cards-out text's N and the job page's count.
///
/// # Errors
/// [`QuotesError::Database`].
pub async fn sent_count(db: &mut PgConnection, job: Uuid) -> Result<u32, QuotesError> {
    let holders = models::card_holders(db, job).await?;
    card_notices_accepted(db, job, &holders)
        .await
        .map_err(|_| QuotesError::Database)
}
