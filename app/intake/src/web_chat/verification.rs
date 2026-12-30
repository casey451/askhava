//! Claims verification sends and checks submitted codes.
//! Requirements: CON-013, CON-025, PRIV-001, PRIV-008, PRIV-032, SEC-014, SEC-055, TXT-002, TXT-038.

use super::*;

/// PRIV-008, TXT-002: the session's first message ID and its language code (never its
/// words), both kept from the first message on.
pub(super) async fn first_message(
    db: &mut PgConnection,
    id: Uuid,
    msg: &ChatIn<'_>,
) -> Result<(), IntakeError> {
    sqlx::query!(
        "UPDATE intake.web_chat_session SET first_message_id = COALESCE(first_message_id, $2), \
         language = CASE WHEN first_message_id IS NULL THEN $3 ELSE language END WHERE id = $1",
        id,
        msg.message_id,
        language_code(wanted_language(msg.words, None))
    )
    .execute(db)
    .await
    .map(|_| ())
    .map_err(dberr(IntakeError::Database))
}

/// CON-025, TXT-038, PRIV-001, SEC-055: the typed `number` goes into the vault (or is found there
/// by its blind index) and gets only the Verify code; the session keeps the contact ID alone. A
/// verified session sends nothing more. The challenge is claimed before Verify ([`claim_send`])
/// and only a successful send of that generation makes it checkable ([`sent`]).
/// The number is read once ([`UsPhone`]); its `+1` and ten digits find or store the contact and
/// are the number the code step texts.
///
/// # Errors
///
/// [`ChatError::BadNumber`], [`ChatError::Vault`], [`ChatError::CodeStep`] or a database error.
pub async fn send_code<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    number: &SecretString,
    now: Timestamp,
) -> Result<bool, ChatError> {
    let claimed = claim_for_send(db, (vault, code), key, number, now).await?;
    let Some((ids, number, idempotency)) = claimed else {
        return Ok(false);
    };
    let sid = code.send_sid(&verify_to(&number), &idempotency).await?;
    Ok(sent(db, ids, sid.as_deref(), now).await?)
}

/// As [`send_code`], for a request handler: the steps before Verify take a connection from `pool`
/// and give it back, and recording the send takes
/// another, so none is held while Verify sends.
///
/// # Errors
///
/// As [`send_code`].
pub async fn send_code_pooled<C: CodeStep>(
    pool: &PgPool,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    number: &SecretString,
    now: Timestamp,
) -> Result<bool, ChatError> {
    let mut db = pool.acquire().await.map_err(dberr(IntakeError::Database))?;
    let claimed = claim_for_send(&mut db, (vault, code), key, number, now).await?;
    drop(db);
    let Some((ids, number, idempotency)) = claimed else {
        return Ok(false);
    };
    let sid = code.send_sid(&verify_to(&number), &idempotency).await?;
    let mut db = pool.acquire().await.map_err(dberr(IntakeError::Database))?;
    Ok(sent(&mut db, ids, sid.as_deref(), now).await?)
}

/// [`send_code`]'s database steps before Verify, on one connection the caller gives back before
/// the send: the session, contact and generation claimed, her number and
/// the send's idempotency label; `None` when nothing is to be sent.
async fn claim_for_send<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    number: &SecretString,
    now: Timestamp,
) -> Result<Option<((Uuid, i32, Uuid), UsPhone, String)>, ChatError> {
    let s = session(db, key).await?;
    if s.age_stopped {
        return Ok(None);
    }
    require_web(db, code).await?;
    if s.conversation.is_some() {
        return Ok(None);
    }
    let number = UsPhone::parse(number.expose_secret()).map_err(|_| ChatError::BadNumber)?;
    let sender = (code, vault, &s, &number);
    admit_send(db, sender, None, now).await?;
    let contact = contact_of(db, vault, &number).await?;
    if opted_out(db, vault, contact, now).await? {
        return Err(ChatError::OptedOut);
    }
    admit_send(db, sender, Some(contact), now).await?;
    let Some(generation) = claim_send(db, s.id, contact, now).await? else {
        return Ok(None);
    };
    let idempotency = format!(
        "web-chat-{}-{generation}-{}",
        s.id.simple(),
        now.as_second()
    );
    require_web(db, code).await?;
    if session(db, key).await?.age_stopped {
        return Ok(None);
    }
    Ok(Some(((s.id, generation, contact), number, idempotency)))
}

/// SEC-055: claims the session's challenge for `contact` before Verify is called, in a
/// short transaction (no lock held across the network). A live challenge (same contact, sent,
/// unused, unexpired at `now`) keeps its generation, expiry and tries; anything else opens a new
/// generation with no send and no proof. While the replaced challenge is unused and its
/// ten minutes run (or nothing was ever sent), the new generation keeps its tries and that expiry
/// as the fence, so switching numbers buys no guess; after expiry or use they reset. `None` once
/// verified or age-stopped.
async fn claim_send(
    db: &mut PgConnection,
    id: Uuid,
    contact: Uuid,
    now: Timestamp,
) -> Result<Option<i32>, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let Some(row) = sqlx::query!(
        "SELECT code_generation, (contact_id = $2 AND code_sent_at IS NOT NULL \
         AND code_used_at IS NULL AND code_expires_at > $3) IS TRUE AS \"live!\", \
         (code_used_at IS NULL AND (code_expires_at IS NULL OR code_expires_at > $3)) \
         AS \"carry!\" \
         FROM intake.web_chat_session WHERE id = $1 AND NOT age_stopped \
         AND conversation_id IS NULL AND verified_at IS NULL FOR UPDATE",
        id,
        contact,
        now.to_sqlx() as _
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(dberr(IntakeError::Database))?
    else {
        return Ok(None);
    };
    let generation = if row.live {
        row.code_generation
    } else {
        sqlx::query_scalar!(
            "UPDATE intake.web_chat_session SET contact_id = $2, code_generation = \
             code_generation + 1, code_sent_at = NULL, code_sid = NULL, code_used_at = NULL, \
             code_expires_at = CASE WHEN $3::boolean THEN code_expires_at END, \
             wrong_tries = CASE WHEN $3 THEN wrong_tries ELSE 0 END \
             WHERE id = $1 RETURNING code_generation",
            id,
            contact,
            row.carry
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(dberr(IntakeError::Database))?
    };
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(Some(generation))
}

/// SEC-055: a successful send completes only its own generation (fenced on
/// generation, contact, unused, not verified, not age-stopped): the first sets `code_sent_at` to
/// `now` and the expiry ten minutes on (replacing a carried fence); a live resend keeps
/// both. `false` for a stale completion.
pub(super) async fn sent(
    db: &mut PgConnection,
    (id, generation, contact): (Uuid, i32, Uuid),
    sid: Option<&str>,
    now: Timestamp,
) -> Result<bool, IntakeError> {
    let expires = now
        .checked_add(CODE_LIFE)
        .map_err(|_| IntakeError::Database)?;
    sqlx::query!(
        "UPDATE intake.web_chat_session SET code_sent_at = COALESCE(code_sent_at, $4), \
         code_expires_at = CASE WHEN code_sent_at IS NULL THEN $5 ELSE code_expires_at END, \
         code_sid = COALESCE($6, code_sid) \
         WHERE id = $1 AND code_generation = $2 AND contact_id = $3 AND code_used_at IS NULL \
         AND NOT age_stopped AND conversation_id IS NULL AND verified_at IS NULL",
        id,
        generation,
        contact,
        now.to_sqlx() as _,
        expires.to_sqlx() as _,
        sid
    )
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .map_err(dberr(IntakeError::Database))
}

/// The number the code step is given, the same `+1` and ten digits the vault indexes.
pub(super) fn verify_to(number: &UsPhone) -> SecretString {
    SecretString::from(number.e164().to_owned())
}

/// PRIV-001, PRIV-032: the vault contact of the typed `number`, stored now when there is none; a
/// contact stored here is marked as typed, so it goes after 48 hours unless a right code or a record
/// keeps it.
async fn contact_of(
    db: &mut PgConnection,
    vault: &Vault,
    number: &UsPhone,
) -> Result<Uuid, ChatError> {
    let vault_err = |e: VaultError| match e {
        VaultError::BadPhone => ChatError::BadNumber,
        _ => ChatError::Vault,
    };
    if let Some(id) = find_by_phone(db, vault, number.e164())
        .await
        .map_err(vault_err)?
    {
        return Ok(id);
    }
    match laftly_privacy::api::store_typed_contact(db, vault, number).await {
        // Another first message from this number stored it since the lookup.
        Err(VaultError::PhoneTaken) => find_by_phone(db, vault, number.e164())
            .await
            .map_err(vault_err)?
            .ok_or(ChatError::Vault),
        stored => stored.map_err(vault_err),
    }
}

/// CON-025, TXT-038, SEC-014: checks the typed `code` for `number`. A missing
/// code, a session with no code sent, or a number whose blind index is not the session's contact
/// is a wrong try with nothing called; the right code opens the request ([`open_verified`]).
///
/// # Errors
///
/// [`ChatError::CodeStep`], [`ChatError::Limit`], [`ChatError::Vault`] or an intake error.
pub async fn check_code<C: CodeStep>(
    db: &mut PgConnection,
    (secret, vault, code): (&SecretString, &Vault, &C),
    key: &SecretString,
    (number, typed): (&SecretString, &str),
    (chat, now): (ChatSettings, Timestamp),
) -> Result<Checked, ChatError> {
    check_code_inner(
        db,
        (secret, vault, code),
        key,
        (number, typed, None),
        (chat, now),
        false,
    )
    .await
    .map(|(done, _)| done)
}

/// Check a page code and replay its untrusted pre-code description only on a fresh open.
/// Missing words ask for the description again; [`check_code`] does not replay. Tests call this:
/// `server` uses [`check_code_replay_pooled`], which holds no connection during Verify.
///
/// # Errors
/// The code check, vault or intake transaction may fail; no partial open is committed.
pub async fn check_code_replay<C: CodeStep>(
    db: &mut PgConnection,
    parts: (&SecretString, &Vault, &C),
    key: &SecretString,
    typed: (&SecretString, &str, Option<&SecretString>),
    at: (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    check_code_inner(db, parts, key, typed, at, true).await
}

async fn check_code_inner<C: CodeStep>(
    db: &mut PgConnection,
    (_secret, vault, code): (&SecretString, &Vault, &C),
    key: &SecretString,
    (number, typed, said): (&SecretString, &str, Option<&SecretString>),
    (chat, now): (ChatSettings, Timestamp),
    replay_page: bool,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let parts = (vault, code);
    let at = (chat, now);
    let (s, to) = match reserve_check(db, parts, key, (number, typed), at).await? {
        Ok(attempt) => attempt,
        Err(done) => return Ok((done, Vec::new())),
    };
    let answer = code.check(&to, typed.trim()).await;
    finish_check(db, parts, key, (s, answer), (said, replay_page), at).await
}

/// As [`check_code_replay`], but with no connection held
/// during Verify. The attempt stays spent even if the handler is cancelled.
///
/// # Errors
/// As [`check_code_replay`], including an intake database error on either checkout.
pub async fn check_code_replay_pooled<C: CodeStep>(
    pool: &PgPool,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    (number, typed, said): (&SecretString, &str, Option<&SecretString>),
    at: (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let parts = (vault, code);
    let mut db = pool.acquire().await.map_err(dberr(IntakeError::Database))?;
    let (s, to) = match reserve_check(&mut db, parts, key, (number, typed), at).await? {
        Ok(attempt) => attempt,
        Err(done) => return Ok((done, Vec::new())),
    };
    drop(db);
    let answer = code.check(&to, typed.trim()).await;
    let mut db = pool.acquire().await.map_err(dberr(IntakeError::Database))?;
    finish_check(&mut db, parts, key, (s, answer), (said, true), at).await
}

/// SEC-055, CON-013: recheck eligibility after Verify, then relock the same generation
/// before opening or replaying anything. A provider failure does not restore the attempt.
/// PRIV-032: the 48 hours start after Verify succeeds. The supplied time predates that call.
async fn finish_check<C: CodeStep>(
    db: &mut PgConnection,
    (vault, code): (&Vault, &C),
    key: &SecretString,
    (s, checked): (Session, Result<bool, ChatError>),
    (said, replay_page): (Option<&SecretString>, bool),
    (chat, now): (ChatSettings, Timestamp),
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    if let (Ok(true), Some(contact)) = (&checked, s.contact) {
        let marked = verify_web_contact(db, contact, now.max(Timestamp::now())).await;
        marked.map_err(|_| ChatError::Vault)?;
    }
    require_web(db, code).await?;
    let accepted = checked?;
    let current = session(db, key).await?;
    if current.age_stopped {
        return Ok((stopped_checked(&current, chat.settings)?, Vec::new()));
    }
    if !accepted {
        return Ok((Checked::Wrong, Vec::new()));
    }
    // CON-013: vault reads refuse a transaction, so read the list again before relocking.
    if opted_out(db, vault, s.contact.ok_or(IntakeError::Database)?, now).await? {
        return Err(ChatError::OptedOut);
    }
    open_checked(db, (vault, code), key, s, (said, replay_page), (chat, now)).await
}
