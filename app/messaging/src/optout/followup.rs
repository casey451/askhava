//! Queues follow-up work for opted-out numbers.
//! Requirements: CON-013, CON-014, CON-016, CON-022, CON-028, CON-030, CON-035, JOB-005, PRIV-002, PRIV-024, SEC-018, TXT-039.

use super::*;

/// CON-014: either both writes commit, or the caller can defer suppression separately.
pub(super) async fn block_and_list(
    db: &mut PgConnection,
    id: Uuid,
    digests: service::Digests<'_>,
    now: Timestamp,
) -> Result<(), OutboxError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(OutboxError::Database))?;
    lock_number(&mut tx, digests).await?;
    record_locked(
        &mut tx,
        digests,
        (RevokeChannel::Carrier, CARRIER_REFUSAL, None),
        now,
    )
    .await?;
    models::block(&mut tx, id).await?;
    tx.commit()
        .await
        .map_err(database_failure(OutboxError::Database))
}

/// CON-028: whether inbox row `inbox` is the text whose opt-out put `phone` on the list
/// it is on now, so a repeat STOP from a listed number (`Outcome::OptedOut` with nothing added)
/// is told apart from the opt-out that listed it, and its caller sends no second "still open"
/// email. A resend of that same text still answers `true`.
///
/// # Errors
///
/// [`OutboxError::BadPhone`] or [`OutboxError::Database`].
pub async fn listed_by(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &str,
    inbox: Uuid,
) -> Result<bool, OutboxError> {
    let digests = digests(vault, phone)?;
    let Some(listing) = models::listing(db, &digests).await? else {
        return Ok(false);
    };
    sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM messaging.optout_event WHERE id = $1 AND inbox_id = $2) \
         AS \"listed!\"",
        listing.event,
        inbox
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(OutboxError::Database))
}

/// The digests of `phone` under the homeowner-phone index key, one per key version, active first,
/// so a number matches during a rotation (PRIV-024).
pub(crate) fn digests(vault: &Vault, phone: &str) -> Result<Vec<(u16, [u8; 32])>, OutboxError> {
    let phone = normalize_phone(phone).map_err(|_| OutboxError::BadPhone)?;
    let digests = vault.blind_index(IndexPurpose::HomeownerPhone, &phone);
    if digests.is_empty() {
        return Err(OutboxError::Database);
    }
    Ok(digests)
}

/// Takes the per-number opt-out lock inside the caller's transaction, held to its commit: one
/// transaction-scoped advisory lock (seed 4418, used by no other lock) per distinct digest of
/// `digests`, in ascending byte order, so two transactions locking one number take its keys in the
/// same order (CON-022, CON-035).
pub(crate) async fn lock_number(
    tx: &mut PgConnection,
    digests: &[(u16, [u8; 32])],
) -> Result<(), OutboxError> {
    let mut keys: Vec<[u8; 32]> = digests.iter().map(|(_, digest)| *digest).collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended(encode($1::bytea, 'hex'), 4418))",
            &key[..]
        )
        .execute(&mut *tx)
        .await
        .map_err(database_failure(OutboxError::Database))?;
    }
    Ok(())
}

/// A number's homeowner-phone digests, one per configured `VAULT_INDEX_KEY` version: the key the
/// consent sweep re-checks the suppression list by before it clears a vault phone (CON-022,
/// CON-035). Built only by [`listing_key`]; `Debug` prints the versions, never a
/// digest (PRIV-002).
pub struct ListingKey {
    pub(super) digests: Vec<(u16, [u8; 32])>,
}

impl std::fmt::Debug for ListingKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let versions: Vec<u16> = self.digests.iter().map(|(v, _)| *v).collect();
        f.debug_struct("ListingKey")
            .field("versions", &versions)
            .finish_non_exhaustive()
    }
}

/// The [`ListingKey`] of a contact whose homeowner-phone digests, as `privacy.contact_index` holds
/// them, are `indexed`: `Some` only when it holds one digest under every version
/// `vault.index_versions()` lists, the key then being exactly those, the set `digests` computes
/// from the number; `None` when a configured version's digest is missing (a rotation not yet run
/// for it) or two differ under one version, and the sweep keeps the phone that run. Pure: no
/// database, no vault plaintext read (CON-022, CON-035, PRIV-024).
#[must_use]
pub fn listing_key(vault: &Vault, indexed: &[(u16, [u8; 32])]) -> Option<ListingKey> {
    let digests = vault
        .index_versions()
        .into_iter()
        .map(|version| {
            let mut held = indexed.iter().filter(|(v, _)| *v == version);
            let (_, digest) = *held.next()?;
            held.all(|(_, d)| *d == digest).then_some((version, digest))
        })
        .collect::<Option<Vec<_>>>()?;
    (!digests.is_empty()).then_some(ListingKey { digests })
}

/// Whether the number with `key` is still off the suppression list, so the consent sweep may clear
/// its vault phone (CON-022, CON-035). It first takes the number's opt-out lock,
/// held to the caller's commit, then, in a later statement, reads whether the number has a row
/// under any of the key's digests or any row is held under a version outside the key's (refused
/// at start by `check_suppression_versions`; kept as a defense); `true` only when neither holds.
/// Call it inside a READ COMMITTED transaction, as that transaction's first statement, holding no
/// other lock, and make no outside call in that transaction: the read's snapshot is then taken
/// after the lock is granted and sees every opt-out committed before it. Not closed: an
/// opt-out whose number was resolved before this transaction and whose writer waits on this lock
/// commits after the clear, listed by digest and refused every text, with no vault phone behind it.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn still_unlisted(tx: &mut PgConnection, key: &ListingKey) -> Result<bool, OutboxError> {
    lock_number(tx, &key.digests).await?;
    let versions: Vec<i16> = key
        .digests
        .iter()
        .map(|(v, _)| i16::try_from(*v).map_err(|_| OutboxError::Database))
        .collect::<Result<_, _>>()?;
    let hashes: Vec<Vec<u8>> = key.digests.iter().map(|(_, d)| d.to_vec()).collect();
    let held = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM messaging.suppression s \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON s.index_version = k.v AND s.digest = k.h) \
         OR EXISTS (SELECT 1 FROM messaging.suppression_recovery p \
         JOIN UNNEST($1::smallint[], $2::bytea[]) AS k (v, h) \
         ON p.index_version = k.v AND p.digest = k.h WHERE NOT p.lifted) \
         OR EXISTS (SELECT 1 FROM messaging.suppression \
         WHERE index_version <> ALL ($1::smallint[])) AS \"held!\"",
        &versions,
        &hashes
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database_failure(OutboxError::Database))?;
    Ok(!held)
}

/// The `core.task` kind of an inbound opt-out's email follow-up (CON-016, CON-030):
/// payload `{"inbox", "contact", "language", "follow_up"}`, IDs and codes only.
pub const OPTOUT_FOLLOWUP_KIND: &str = "messaging.optout_followup";

/// Which email an inbound opt-out text is followed up with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowUp {
    /// CON-030: the opt-out was recorded while texting was off or suspended; confirm by email.
    Confirmation,
    /// CON-016: a listed homeowner wrote again without START.
    WroteAgain,
}

impl FollowUp {
    /// The payload code.
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Confirmation => "confirmation",
            Self::WroteAgain => "wrote_again",
        }
    }
}

/// CON-016, CON-030, JOB-005, SEC-018: queues one [`OPTOUT_FOLLOWUP_KIND`] task in the
/// caller's (the delivery's) transaction for homeowner `contact`'s inbox row `inbox`, in
/// `language` (the caller's choice: a Spanish opt-out phrase's confirmation, else TXT-039),
/// deduped per inbox row and follow-up; `true` when new. No address, phone or body in it.
///
/// # Errors
///
/// [`OutboxError::Database`].
pub async fn queue_optout_followup(
    db: &mut PgConnection,
    (inbox, contact, language): (Uuid, Uuid, Language),
    follow_up: FollowUp,
    now: Timestamp,
) -> Result<bool, OutboxError> {
    let code = if language == Language::Es { "es" } else { "en" };
    let payload = serde_json::json!({
        "inbox": inbox, "contact": contact, "language": code, "follow_up": follow_up.code(),
    });
    let mut task = NewTask::new(OPTOUT_FOLLOWUP_KIND, payload, now);
    task.dedupe_key = Some(format!(
        "{OPTOUT_FOLLOWUP_KIND}:{inbox}:{}",
        follow_up.code()
    ));
    enqueue_task(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| OutboxError::Database)
}

/// The [`OPTOUT_FOLLOWUP_KIND`] handler (CON-016, CON-030). Without a sender (no
/// footer postal line or vault keys: dev and CI) it sends nothing and is done. Else, at the inbox
/// row's arrival: a confirmation finds the opt-out event the text recorded (`inbox_id`, migration
/// 0128) and calls `queue_optout_confirmation_email`; a wrote-again calls
/// `queue_optout_wrote_again`. Her email is read only through the vault inside those functions,
/// never logged or put in a payload. Safe to run twice: both are keyed.
///
/// # Errors
///
/// A fixed sentence for a malformed payload or a failed step (the queue tries again).
pub async fn run_optout_followup(
    pool: PgPool,
    sender: Option<Arc<OptOutEmailSender>>,
    task: Claimed,
) -> Result<(), HandlerError> {
    const FAILED: HandlerError = HandlerError("opt-out follow-up could not be stored");
    let id = |k: &str| {
        task.payload[k]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
    };
    let follow_up = match task.payload["follow_up"].as_str() {
        Some("confirmation") => FollowUp::Confirmation,
        Some("wrote_again") => FollowUp::WroteAgain,
        _ => return Err(HandlerError("opt-out follow-up is malformed")),
    };
    let (Some(inbox), Some(contact)) = (id("inbox"), id("contact")) else {
        return Err(HandlerError("opt-out follow-up is malformed"));
    };
    let language = match task.payload["language"].as_str() {
        Some("es") => Language::Es,
        _ => Language::En,
    };
    let Some(sender) = sender else {
        return Ok(());
    };
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let Some((event, at)) = optout_event_of(&mut db, inbox).await? else {
        return Ok(());
    };
    let her = (contact, language);
    match (follow_up, event) {
        (FollowUp::Confirmation, Some(event)) => {
            queue_optout_confirmation_email(&mut db, &sender, her, event, at)
                .await
                .map(|_| ())
        }
        (FollowUp::Confirmation, None) => Ok(()),
        (FollowUp::WroteAgain, _) => queue_optout_wrote_again(&mut db, &sender, her, inbox, at)
            .await
            .map(|_| ()),
    }
    .map_err(|_| FAILED)
}

/// Inbox row `inbox`'s arrival time, which every follow-up is dated by, and the opt-out event it
/// recorded (none for a wrote-again text); `None` when the row is unknown (nothing to do).
async fn optout_event_of(
    db: &mut PgConnection,
    inbox: Uuid,
) -> Result<Option<(Option<Uuid>, Timestamp)>, HandlerError> {
    let row = sqlx::query!(
        r#"SELECT i.received_at, e.id AS "event?" FROM messaging.inbox i
           LEFT JOIN messaging.optout_event e ON e.inbox_id = i.id AND e.action = 'opt_out'
           WHERE i.id = $1 ORDER BY e.effective_at LIMIT 1"#,
        inbox
    )
    .fetch_optional(db)
    .await
    .map_err(|_| HandlerError("opt-out follow-up could not be read"))?;
    Ok(row.map(|r| (r.event, jiff_sqlx::Timestamp::to_jiff(r.received_at))))
}

/// Used only by tests: the worker checks and sends in one step. Checks suppression and sends at the
/// caller's time (CON-013, CON-035). The caller checks quiet hours. The worker also supplies a live
/// handoff check.
///
/// # Errors
///
/// Returns the suppression, recipient, storage or carrier error from [`service::send`].
pub async fn send_checked(
    db: &mut PgConnection,
    (secret, carrier, vault): (&SecretString, &(impl SmsAdapter + Sync), &Vault),
    id: Uuid,
    (to, from): (To<'_>, &str),
    now: Timestamp,
) -> Result<Option<SentText>, OutboxError> {
    let at = crate::outbox_sender::Dispatch::Fixed(now);
    send_checked_at(db, (secret, carrier, vault), id, (to, from), at).await
}
