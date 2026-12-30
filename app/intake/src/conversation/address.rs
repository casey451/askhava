//! Collects the homeowner's name and address and applies retention rules.
//! Requirements: CON-001, CON-007, CON-021, INT-002, INT-020, INT-027, INT-043, PRIV-001, PRIV-007, TXT-011.

use super::*;

/// Asks the name-and-address question (INT-027): the last intake question, only once the
/// ZIP and area check made a property row; `None` before that. It carries the who-sees-it line
/// and asks nothing about renting or owning. The transaction that queues it also stores
/// one [`NAME_ADDRESS_ASKED`] row (no words, the ask's time), which opens the question for
/// [`name_address_open`].
///
/// # Errors
///
/// [`IntakeError::Template`], [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub async fn ask_name_address(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<Option<Queued>, IntakeError> {
    ask_name_address_with(
        db,
        &crate::routing::ToOutbox(secret),
        msg,
        conversation,
        spanish_on,
    )
    .await
}

/// INT-027: return a name/address re-ask to the verified page; mark each successful ask.
/// Dispatch authenticates the session and contact before calling.
///
/// # Errors
/// As [`ask_name_address`], or [`IntakeError::UnknownRequest`].
pub async fn ask_name_address_for_page(
    db: &mut PgConnection,
    session: Uuid,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<Option<PageReply>, IntakeError> {
    ask_name_address_with(
        db,
        &crate::routing::ToPage(session),
        msg,
        conversation,
        spanish_on,
    )
    .await
}

/// INT-027, INT-043: shared marker and transport selection, in one transaction.
pub(crate) async fn ask_name_address_with<S: crate::routing::Sink>(
    db: &mut PgConnection,
    sink: &S,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Kept<S::Out> {
    kept(name_address_steps(db, sink, msg, conversation, spanish_on).await)
}

/// INT-027, INT-043: render the ask, hand it to `sink`, mark it asked and commit.
async fn name_address_steps<S: crate::routing::Sink>(
    db: &mut PgConnection,
    sink: &S,
    msg: &TextIn<'_>,
    conversation: Uuid,
    spanish_on: bool,
) -> Result<S::Out, Halt> {
    let (mut tx, language) = open_name_address(db, msg, conversation).await?;
    let subject = [conversation, msg.inbox_id];
    let body = render(NAME_ADDRESS_TEMPLATE, language, spanish_on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    let ask = sink
        .deliver(
            &mut tx,
            (conversation, msg.contact),
            (NAME_ADDRESS_TEMPLATE, &subject, body),
        )
        .await?;
    let asked = (NAME_ADDRESS_ASKED, "asked");
    models::insert_plain(&mut tx, conversation, asked, msg.received_at).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(ask)
}

/// INT-027, INT-043: `Skip` unless the request is open and, under the homeowner lock, the ask is
/// due ([`name_address_due`]); otherwise the open transaction and the request's language.
async fn open_name_address<'c>(
    db: &'c mut PgConnection,
    msg: &TextIn<'_>,
    conversation: Uuid,
) -> Result<(sqlx::Transaction<'c, sqlx::Postgres>, Language), Halt> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Err(Halt::Skip);
    };
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    if !name_address_due(&mut tx, (conversation, homeowner), msg.contact).await? {
        return Err(Halt::Skip);
    }
    let language = crate::service::request_language(&mut tx, conversation).await?;
    Ok((tx, language))
}

/// INT-027, INT-043: under the homeowner lock, whether the name-and-address ask is due: the
/// sender is the request's homeowner (else [`IntakeError::UnknownRequest`]), the request is
/// still open and the area check made a property row.
async fn name_address_due(
    tx: &mut PgConnection,
    (conversation, homeowner): (Uuid, Uuid),
    contact: Uuid,
) -> Result<bool, IntakeError> {
    same_recipient(tx, conversation, contact).await?;
    let state = models::conversation_state(tx, conversation).await?;
    let area = models::latest_property(tx, homeowner).await?;
    Ok(matches!((state, area), (Some((_, true)), Some(_))))
}

/// Whether the open request of vault contact `contact` waits for her name-and-address answer
/// (INT-027, INT-002): its latest [`NAME_ADDRESS_ASKED`] row is newer than its
/// latest `address_contact` answer. Reads only `intake` rows, no words; `false` with no open
/// request or no ask.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn name_address_open(db: &mut PgConnection, contact: Uuid) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.conversation c
             JOIN intake.homeowner h ON h.id = c.homeowner_id
             WHERE h.contact_id = $1 AND c.closed_at IS NULL
             AND (SELECT max(a.answered_at) FROM intake.intake_answer a
                  WHERE a.conversation_id = c.id AND a.question_id = $2)
               > COALESCE((SELECT max(a.answered_at) FROM intake.intake_answer a
                  WHERE a.conversation_id = c.id AND a.question_id = $3),
                  '-infinity'::timestamptz)) AS "open!""#,
        contact,
        NAME_ADDRESS_ASKED,
        ADDRESS_CONTACT
    )
    .fetch_one(db)
    .await
    .map_err(dberr(IntakeError::Database))
}

/// INT-027: the open address question of this exact request, not another of her requests.
pub(crate) async fn name_address_open_for_request(
    db: &mut PgConnection,
    request: Uuid,
) -> Result<bool, IntakeError> {
    let asked = models::latest_answer_time(db, request, NAME_ADDRESS_ASKED).await?;
    let answered = models::latest_answer_time(db, request, ADDRESS_CONTACT).await?;
    Ok(models::asked_since_answer(asked, answered))
}

/// What [`take_name_address`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// Written onto the homeowner's own vault contact, this ID.
    Stored(Uuid),
    /// No street number was given: ask again.
    Again,
    /// The request is closed, or the retention purge treats it as ended (PRIV-007): nothing
    /// written, so a purged contact is never refilled.
    Ended,
}

/// How long after a request's job became final, or a jobless request's latest answer, the
/// retention purge clears her contact: the purge's private `CONTACT_DAYS` in `purge.rs`
/// (PRIV-007). Keep the two equal.
const PURGE_AFTER_DAYS: i64 = 180;

/// Writes the raw name-and-address answer onto the homeowner's own vault contact, the one
/// `models::recipient` names, never a second contact (INT-027, PRIV-001, PRIV-007),
/// and records that contact's ID as the `address_contact` answer. One transaction:
/// the homeowner row first (lock (2) of the retention lock order, which the contact purge holds
/// while it decides), then only for an open request the purge cannot yet have cleared (see
/// [`within_retention`]), `privacy::api::set_name_address` (lock (3)). Before commit, any pick
/// of the request whose release waited for the address gets its `intake.address_in` event
/// ([`address_arrived`]). The words never reach the AI, the scrubber's output or a log. Pass the
/// raw text, not the scrubbed words.
///
/// # Errors
///
/// [`IntakeError::Vault`], [`IntakeError::Job`], [`IntakeError::UnknownRequest`] or
/// [`IntakeError::Database`]; nothing kept.
pub async fn take_name_address(
    db: &mut PgConnection,
    vault: &Vault,
    (conversation, inbox): (Uuid, Uuid),
    raw: &SecretString,
    at: Timestamp,
) -> Result<Taken, IntakeError> {
    use secrecy::ExposeSecret;
    let Some((name, address)) = split_name_address(raw.expose_secret()) else {
        return Ok(Taken::Again);
    };
    let Some((homeowner, _)) = models::conversation_state(db, conversation).await? else {
        return Err(IntakeError::UnknownRequest);
    };
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    if !within_retention(&mut tx, conversation, at).await? {
        return Ok(Taken::Ended);
    }
    let (contact, _) = models::recipient(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let (name, address) = (SecretString::from(name), SecretString::from(address));
    set_name_address(&mut tx, vault, contact, &name, &address)
        .await
        .map_err(|_| IntakeError::Vault)?;
    let hex = contact.simple().to_string();
    models::insert_answer(&mut tx, (conversation, inbox), (ADDRESS_CONTACT, &hex), at).await?;
    address_arrived(&mut tx, conversation, at).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(Taken::Stored(contact))
}

/// True while the retention purge cannot yet have cleared the request's contact (PRIV-007):
/// the request is open, and either one of its jobs is not final
/// (`JobStatus::targets` not empty) or became final less than [`PURGE_AFTER_DAYS`] before the
/// check instant, or it has no job and its latest answer (else its opening) is that recent. The
/// check instant is the later of `at` and database wall time after the homeowner lock.
/// Transaction time can predate a purge that held the lock first.
async fn within_retention(
    db: &mut PgConnection,
    conversation: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    let row = sqlx::query!(
        r#"SELECT c.closed_at IS NULL AS "open!", clock_timestamp() AS "now!",
             GREATEST(c.opened_at, (SELECT max(a.answered_at) FROM intake.intake_answer a
               WHERE a.conversation_id = c.id)) AS "last!"
           FROM intake.conversation c WHERE c.id = $1"#,
        conversation
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(dberr(IntakeError::Database))?
    .ok_or(IntakeError::UnknownRequest)?;
    if !row.open {
        return Ok(false);
    }
    let since = at.max(row.now.to_jiff()) - SignedDuration::from_hours(PURGE_AFTER_DAYS * 24);
    let jobs = models::request_jobs(db, conversation).await?;
    if jobs.is_empty() {
        return Ok(row.last.to_jiff() > since);
    }
    for job in jobs {
        let found = current(db, job).await.map_err(|_| IntakeError::Job)?;
        if !found.status.targets().is_empty() || found.status_at > since {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Renders one text to `recipient` under `subject` (TXT-011) and queues it through
/// `handlers::queue_body`, so the guard decides it (CON-021, CON-007).
///
/// # Errors
///
/// [`IntakeError::Template`], or `queue_body`'s.
pub(crate) async fn queue_text(
    db: &mut PgConnection,
    secret: &SecretString,
    recipient: Uuid,
    (template, language): (&'static str, Language),
    subject: &[Uuid],
    spanish_on: bool,
) -> Result<Queued, IntakeError> {
    let body = render(template, language, spanish_on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    queue_body(db, secret, (recipient, template), subject, &body).await
}

/// The CON-001 reply to a business owner's message, with the sign-up link (INT-020).
pub const BUSINESS_SIGNUP_TEMPLATE: &str = "business_signup_reply";

/// The phrases that show a business wants to join, folded (apostrophes dropped, accents plain).
const BUSINESS_PHRASES: &[&str] = &[
    "get on your list",
    "put me on your list",
    "add me to your list",
    "im a contractor",
    "i am a contractor",
    "we are a contractor",
    "send me jobs",
    "send me leads",
    "send us jobs",
    "send us leads",
    "looking for leads",
    "looking for more work",
    "list my business",
    "add my business",
    "sign up my business",
    "join your network",
    "become a provider",
    // Keep appointment questions on the homeowner path.
    "can i work for you",
    "can we work for you",
    "could i work for you",
    "could we work for you",
    "i can work for you",
    "we can work for you",
    "i want to work for you",
    "we want to work for you",
    "id like to work for you",
    "wed like to work for you",
    "i would like to work for you",
    "we would like to work for you",
    "soy contratista",
    "somos contratistas",
    "mandame trabajos",
    "registrar mi negocio",
];

/// What may stand between a negation and the business phrase it refuses ("don't WANT TO get on your
/// list"), longest first. A bare "you" is not here: "why don't you send me jobs" asks for them.
const REFUSAL_LINKS: &[&str] = &[
    "want you to",
    "need you to",
    "want to",
    "need to",
    "please",
    "ever",
    "quiero",
    "necesito",
];

/// Whether scrubbed `words` come from a business that wants to join, by the phrase list alone, as
/// whole words. "I need a contractor" does not, and neither does a phrase the writer refuses
/// ([`refused_phrase`]) (INT-020, CON-001).
#[must_use]
pub fn shows_business_intent(words: &str) -> bool {
    let owned = reply_words::fold_words(words);
    let all: Vec<&str> = owned.iter().map(String::as_str).collect();
    let said = reply_words::bare(&all);
    let places: Vec<usize> = (0..all.len())
        .filter(|&i| all[i] != reply_words::CLAUSE)
        .collect();
    let meant =
        |p: &str| reply_words::starts_of(&said, p).any(|i| !refused_phrase(&all[..places[i]], p));
    said == ["work", "for", "you"] || BUSINESS_PHRASES.iter().any(|p| meant(p))
}

/// Whether the words `before` a business phrase refuse it: a negation in the same clause, right
/// before it or before one of [`REFUSAL_LINKS`] ("don't put me on your list"). "I can't
/// get on your list" asks for help, and a bare "no" refuses only a Spanish phrase, since "no im a
/// contractor" answers a question.
fn refused_phrase(before: &[&str], phrase: &str) -> bool {
    let link = REFUSAL_LINKS.iter().find_map(|link| {
        let head = before.len().checked_sub(link.split(' ').count())?;
        before[head..]
            .iter()
            .copied()
            .eq(link.split(' '))
            .then_some(head)
    });
    let spanish = ["soy ", "somos ", "mandame ", "registrar "]
        .iter()
        .any(|start| phrase.starts_with(start));
    let last = before[..link.unwrap_or(before.len())].last();
    last.is_some_and(|w| match *w {
        "cant" | "cannot" => false,
        "no" => spanish,
        w => reply_words::NEGATIONS.contains(&w),
    })
}
