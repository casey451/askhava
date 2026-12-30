//! Sends and checks pick codes and queues the completion notice.
//! Requirements: PICK-013, PICK-014, PICK-029, PICK-045, PICK-055, PRIV-002, PRIV-003, PRIV-016, SEC-018.

use super::*;

/// Where a pick-code send or check is about: the job, the homeowner's vault contact and the
/// destination number the caller read for her own session (never stored or logged).
pub struct CodeTo<'a> {
    /// The job being picked on.
    pub job: Uuid,
    /// Her vault contact ID: the per-number caps count by it (PICK-055, PRIV-002).
    pub contact: Uuid,
    /// The destination number, E.164.
    pub to: &'a SecretString,
}

/// What [`send_code`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeSent {
    /// Verify accepted the send.
    Sent,
    /// Nothing was sent (PICK-013, PICK-055).
    Refused(SendRefused),
}

/// The Arizona time zone (no daylight saving).
fn arizona() -> TimeZone {
    TimeZone::fixed(offset(-7))
}

/// Sends a 6-digit pick code by Verify (PICK-013, PICK-055): a text, or a voice call only
/// when `ask.via` is her tap. The cooldown, then the caps of [`send_allowed`] are checked and the
/// send recorded, keeping a live code's wrong tries ([`tries_carried`]), in one short transaction,
/// under the contact's lock and then the Arizona day's, so the global cap holds under
/// concurrency; a global cap hit raises one High alert per Arizona day. Verify is called after the
/// commit, under a key derived from the send's row (SEC-018).
///
/// # Errors
///
/// [`PicksError::Verify`] when Verify fails (the send still counts), [`PicksError::Database`] or
/// [`PicksError::Audit`].
pub async fn send_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, secret): (&V, &SecretString),
    to: &CodeTo<'_>,
    ask: SendAsk,
    (at, threshold): (Timestamp, i64),
) -> Result<CodeSent, PicksError> {
    let local = at.to_zoned(arizona());
    let day = local.date();
    let since = day
        .to_zoned(arizona())
        .map_err(|_| PicksError::Database)?
        .timestamp();
    let mut tx = pool.begin().await.map_err(dberr(PicksError::Database))?;
    models::lock_contact(&mut tx, to.contact).await?;
    let ids = (to.job, to.contact);
    let latest = models::latest_code(&mut tx, ids).await?;
    let tries = match tries_carried(latest.as_ref().map(|code| &code.1), at) {
        Ok(tries) => tries,
        Err(refused) => return Ok(CodeSent::Refused(refused)),
    };
    lock_verify_day(&mut tx, &day.to_string()).await?;
    let counts = models::send_counts(&mut tx, ids, since).await?;
    let ask = SendAsk {
        local_hour: local.hour(),
        ..ask
    };
    if let Err(refused) = send_allowed(ask, counts, threshold) {
        if refused == SendRefused::GlobalCap
            && models::cap_hit(&mut tx, &day.to_string(), at).await?
        {
            cap_alert(&mut tx).await?;
        }
        tx.commit().await.map_err(dberr(PicksError::Database))?;
        return Ok(CodeSent::Refused(refused));
    }
    let (channel, stored) = match ask.via {
        CodeVia::Text => (CodeChannel::Sms, "sms"),
        CodeVia::CallTapped => (CodeChannel::Call, "call"),
    };
    let row =
        models::insert_code(&mut tx, ids, (Uuid::new_v4(), stored, None), (at, tries)).await?;
    tx.commit().await.map_err(dberr(PicksError::Database))?;
    let key = IdempotencyKey::derive(secret, "verify.send", &[&row.to_string()]);
    verify
        .send_code(&key, to.to.expose_secret(), channel)
        .await
        .map_err(|_| PicksError::Verify)?;
    Ok(CodeSent::Sent)
}

/// Serializes every code send of one Arizona day, keyed to `day` (`YYYY-MM-DD`), so the global
/// daily count read by `send_counts` and the send recorded after it cannot interleave with another
/// contact's: the global cap holds under concurrency (PICK-055). Transaction-level, so it
/// is released at the commit, before Verify is called; taken after the contact's lock, always in
/// that order.
pub(crate) async fn lock_verify_day(tx: &mut PgConnection, day: &str) -> Result<(), PicksError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('picks.verify_day:' || $1::text, 55))",
        day
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(dberr(PicksError::Database))
}

pub(crate) async fn cap_alert(tx: &mut PgConnection) -> Result<(), PicksError> {
    let alert = NewAlert {
        kind: VERIFY_CAP_ALERT,
        severity: Severity::High,
        subject: None,
    };
    raise_alert(tx, &alert)
        .await
        .map(|_| ())
        .map_err(|_| PicksError::Audit)
}

/// What [`check_code`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    /// The code passed: the page may take the pick.
    Accepted,
    /// Wrong; `left` tries remain.
    Wrong {
        /// Tries remaining.
        left: i32,
    },
    /// The code is 10 minutes old or more, or the cooldown ended: send a new one.
    Expired,
    /// Five wrong tries: wait until this instant.
    CoolingDown(Timestamp),
    /// Not six digits; no try counted (PICK-014).
    Malformed,
    /// No code was sent for this job and number, or it was already used.
    NoCode,
}

/// Checks a typed, pasted or autofilled code (PICK-013, PICK-014): the try is
/// counted in a short locked transaction before Verify is asked, so concurrent tries never pass 5;
/// the fifth wrong try starts the 15-minute cooldown.
///
/// # Errors
///
/// [`PicksError::Verify`] or [`PicksError::Database`].
pub async fn check_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, secret): (&V, &SecretString),
    to: &CodeTo<'_>,
    input: &str,
    at: Timestamp,
) -> Result<CodeCheck, PicksError> {
    check_bound_code(pool, (verify, secret), to, (input, at), (false, None)).await
}

/// PICK-029: validate the delivery binding under the contact/attempt lock.
pub(crate) async fn check_bound_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, secret): (&V, &SecretString),
    to: &CodeTo<'_>,
    (input, at): (&str, Timestamp),
    (email, expected): (bool, Option<Uuid>),
) -> Result<CodeCheck, PicksError> {
    let Some(code) = parse_code(input) else {
        return Ok(CodeCheck::Malformed);
    };
    let mut tx = pool.begin().await.map_err(dberr(PicksError::Database))?;
    models::lock_contact(&mut tx, to.contact).await?;
    let Some((id, row, channel, digest)) =
        models::latest_code(&mut tx, (to.job, to.contact)).await?
    else {
        return Ok(CodeCheck::NoCode);
    };
    if expected.is_some_and(|expected| expected != id)
        || !destination_matches(secret, id, to.to, email, &channel, digest.as_deref())
    {
        return Ok(CodeCheck::NoCode);
    }
    match code_state(&row, at) {
        CodeState::Open { .. } => {}
        CodeState::Expired => return Ok(CodeCheck::Expired),
        CodeState::CoolingDown { until } => return Ok(CodeCheck::CoolingDown(until)),
        CodeState::Used => return Ok(CodeCheck::NoCode),
    }
    let tries = models::count_try(&mut tx, id, at).await?;
    tx.commit().await.map_err(dberr(PicksError::Database))?;
    let valid = verify
        .check_code(to.to.expose_secret(), code.digits())
        .await
        .map_err(|_| PicksError::Verify)?;
    if valid {
        let mut db = pool.acquire().await.map_err(dberr(PicksError::Database))?;
        models::mark_verified(&mut db, id, at).await?;
        return Ok(CodeCheck::Accepted);
    }
    let left = CODE_TRIES - tries;
    Ok(if left > 0 {
        CodeCheck::Wrong { left }
    } else {
        CodeCheck::CoolingDown(at + COOLDOWN)
    })
}

/// PICK-029: an email cannot be checked as a phone code or at another address.
fn destination_matches(
    secret: &SecretString,
    id: Uuid,
    to: &SecretString,
    email: bool,
    channel: &str,
    digest: Option<&[u8]>,
) -> bool {
    match (email, channel, digest) {
        (true, "email", Some(digest)) => {
            destination_mac(secret, id, to).verify_slice(digest).is_ok()
        }
        (false, "sms" | "call", None) => true,
        _ => false,
    }
}

/// The page code's keys: the Verify client, the vault the phone is read from and the secret its
/// idempotency keys are derived under (PICK-013, SEC-018).
pub struct PageCodeKeys<'a, V> {
    /// The Verify client (stand-in, sandbox or live by its base URL).
    pub verify: &'a V,
    /// The vault; only `picks` reads the phone, through `read_for_pick_code`.
    pub vault: &'a Vault,
    /// The `ID_SECRET`, for the send's idempotency key.
    pub secret: &'a SecretString,
}

/// Her phone from the vault under `picks`' pick-code grant (one audited, counted read; PRIV-003).
/// Any failure is [`PicksError::Database`], with no value in it (PRIV-016).
async fn phone_of(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<SecretString, PicksError> {
    read_for_pick_code(db, vault, contact)
        .await
        .ok()
        .and_then(|details| details.phone)
        .ok_or(PicksError::Database)
}

/// Sends the page pick's code to the vaulted phone of the job's homeowner `contact` (PICK-013,
/// PICK-055, PRIV-003): reads the phone with [`read_for_pick_code`] on a connection
/// outside any transaction, then runs [`send_code`] (cooldown, caps, the High alert). The phone is
/// never returned, logged or put in an error.
///
/// # Errors
///
/// As [`send_code`]; a failed vault read is [`PicksError::Database`].
pub async fn send_page_code<V: VerifyAdapter>(
    pool: &PgPool,
    keys: &PageCodeKeys<'_, V>,
    (job, contact): (Uuid, Uuid),
    ask: SendAsk,
    when: (Timestamp, i64),
) -> Result<CodeSent, PicksError> {
    let mut db = pool.acquire().await.map_err(dberr(PicksError::Database))?;
    let phone = phone_of(&mut db, keys.vault, contact).await?;
    drop(db);
    let to = CodeTo {
        job,
        contact,
        to: &phone,
    };
    send_code(pool, (keys.verify, keys.secret), &to, ask, when).await
}

/// PICK-029: the last attempt's delivery channel, for page copy only, not authorization.
///
/// # Errors
/// A failed query returns a picks database error.
pub async fn page_code_channel(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
) -> Result<Option<CodeChannel>, PicksError> {
    Ok(models::latest_code(db, ids)
        .await?
        .map(|(_, _, channel, _)| match channel.as_str() {
            "email" => CodeChannel::Email,
            "call" => CodeChannel::Call,
            _ => CodeChannel::Sms,
        }))
}

/// Checks the page pick's code typed for job `job` against the phone of `contact` (PICK-013,
/// PICK-014): a malformed code is [`CodeCheck::Malformed`] at once, with no vault read
/// and no try counted; otherwise the phone is read with [`read_for_pick_code`] and [`check_code`]
/// runs. The phone is never returned, logged or put in an error.
///
/// # Errors
///
/// As [`check_code`]; a failed vault read is [`PicksError::Database`].
pub async fn check_page_code<V: VerifyAdapter>(
    pool: &PgPool,
    keys: &PageCodeKeys<'_, V>,
    (job, contact): (Uuid, Uuid),
    input: &str,
    at: Timestamp,
) -> Result<CodeCheck, PicksError> {
    if parse_code(input).is_none() {
        return Ok(CodeCheck::Malformed);
    }
    let mut db = pool.acquire().await.map_err(dberr(PicksError::Database))?;
    let Some((id, _, channel, _)) = models::latest_code(&mut db, (job, contact)).await? else {
        return Ok(CodeCheck::NoCode);
    };
    let email = channel == "email";
    let destination = if email {
        let Some(address) = conversation_address(&mut db, keys, contact).await? else {
            return Ok(CodeCheck::NoCode);
        };
        address.0
    } else {
        phone_of(&mut db, keys.vault, contact).await?
    };
    drop(db);
    let to = CodeTo {
        job,
        contact,
        to: &destination,
    };
    check_bound_code(
        pool,
        (keys.verify, keys.secret),
        &to,
        (input, at),
        (email, Some(id)),
    )
    .await
}

/// PICK-045: queue the Done event for a new served page pick, in the caller's transaction.
/// Emergency jobs get no Done event; the payload carries only IDs and the current version.
///
/// # Errors
/// [`PicksError::Job`] or [`PicksError::Database`]; the caller rolls back the pick.
pub async fn queue_page_pick_done(
    tx: &mut PgConnection,
    (job, pick, business): (Uuid, Uuid, Uuid),
    at: Timestamp,
) -> Result<(), PicksError> {
    let row = current(tx, job).await.map_err(|_| PicksError::Job)?;
    if row.emergency {
        return Ok(());
    }
    let kind = laftly_jobs::api::TEXT_KIND;
    let template = "page_pick_done";
    let payload = serde_json::json!({"job": job, "version": row.version,
        "template": template, "values": {"pick": pick, "business": business}});
    let mut task = NewTask::new(kind, payload, at);
    task.dedupe_key = Some(format!("{kind}.{pick}.{template}"));
    enqueue_task(tx, &task)
        .await
        .map_err(|_| PicksError::Database)
        .map(drop)
}

/// PICK-045: lock the event's waiting pick before any job lock, and verify its binding.
///
/// # Errors
/// [`PicksError::Database`] on a failed read.
pub async fn page_pick_done_waiting(
    tx: &mut PgConnection,
    (job, pick, business): (Uuid, Uuid, Uuid),
) -> Result<bool, PicksError> {
    Ok(models::lock_waiting(tx, pick).await? == Some((job, business)))
}
