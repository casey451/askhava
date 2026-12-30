//! Handles address answers, request commands and quote links.
//! Requirements: CON-034, INT-002, INT-025, INT-027, INT-038, INT-041, JOB-021, OPS-036, PICK-010, PICK-015, SEC-037, TXT-034, WORD-009.

use super::*;

/// The reply to her open name-and-address question (INT-027, INT-002, INT-025):
/// screened with `Asked::NameAndAddress` when [`reads_as_address`] holds, else
/// as any reply, so a hazard keeps its 911 text and ends here. Only a clear reply is her answer:
/// its raw text goes to `take_name_address` (which queues `address_arrived` itself) and
/// [`Taken::Again`] asks once more; [`Taken::Ended`] sends nothing; [`Taken::Stored`] hands off to
/// step 12, `order_dispatch::show_card_step`, whose card text joins the texts (INT-041;
/// skipped if not due, error on failure). SAFE after a 911 text repeats the question.
pub(super) async fn answer_name_address(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, raw, mention): (&TextIn<'_>, RawReply<'_>, Option<Queued>),
    settings: Settings,
) -> Result<Reply, IntakeError> {
    let asked = if reads_as_address(raw.raw.expose_secret()) {
        Asked::NameAndAddress
    } else {
        Asked::Other
    };
    let mut handled = receive_answer(tx, secret, msg, settings, asked).await?;
    handled.texts.extend(mention);
    let Some(conversation) = handled.conversation else {
        return Ok(Reply::Handled(handled));
    };
    let spanish_on = settings.spanish_conversations_on;
    match handled.screened {
        Screened::Clear => {}
        Screened::Safe => {
            let again = ask_name_address(tx, secret, msg, conversation, spanish_on).await?;
            handled.texts.extend(again);
            return Ok(Reply::Handled(handled));
        }
        Screened::Matched(_) | Screened::BeepAsked => return Ok(Reply::Handled(handled)),
    }
    let (taken, again) = take_and_reask(
        tx,
        &ToOutbox(secret),
        (msg, raw),
        (conversation, spanish_on),
    )
    .await?;
    handled.texts.extend(again);
    if matches!(taken, Taken::Stored(_)) {
        let shown = show_card_step(tx, secret, (msg, conversation)).await?;
        handled.texts.extend(shown);
    }
    Ok(Reply::NameAddress(taken, handled))
}

/// INT-027: take the raw answer and handle the first miss once for both transports.
async fn take_and_reask<S: Sink>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, raw): (&TextIn<'_>, RawReply<'_>),
    (conversation, spanish_on): (Uuid, bool),
) -> Result<(Taken, Option<S::Out>), IntakeError> {
    let ids = (conversation, msg.inbox_id);
    let taken = take_name_address(tx, raw.vault, ids, raw.raw, msg.received_at).await?;
    let again = if taken == Taken::Again
        && !models::release_state(tx, conversation).await?.waiting_safe
        && crate::order_dispatch::count_miss(tx, (msg, conversation), "name_address").await?
            == crate::order_dispatch::Miss::First
    {
        crate::conversation::ask_name_address_with(tx, sink, msg, conversation, spanish_on).await?
    } else {
        None
    };
    Ok((taken, again))
}

/// The raw address result. The caller does not show a card until the regular path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageNameAddress {
    /// None when screening, SAFE or age consumed the turn; otherwise the vault outcome.
    pub taken: Option<Taken>,
    /// The age stop, if any. Under 13 forgets the page session in the same transaction.
    pub age: Option<AgeStop>,
    /// Ordered replies for the authenticated page, no queued homeowner text.
    pub replies: Vec<PageReply>,
}

/// INT-027, INT-038: the raw address reply, after command dispatch. Authenticates
/// the exact request and keeps raw words in the vault path, never the question bank.
///
/// # Errors
/// Refused page session/contact or address question not open, or screen/vault errors.
pub async fn answer_name_address_for_page(
    db: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    (msg, raw): (&TextIn<'_>, RawReply<'_>),
    settings: Settings,
) -> Result<PageNameAddress, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    crate::web_dispatch::lock_page_turn(&mut tx, (session, id), msg.contact).await?;
    if !crate::conversation::name_address_open_for_request(&mut tx, id).await? {
        return Err(IntakeError::UnknownRequest);
    }
    let result = page_address_turn(&mut tx, (session, id), (msg, raw), settings).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(result)
}

/// INT-002, INT-038: raw address classification, safety and age before the vault write.
async fn page_address_turn(
    tx: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    (msg, raw): (&TextIn<'_>, RawReply<'_>),
    settings: Settings,
) -> Result<PageNameAddress, IntakeError> {
    let asked = if reads_as_address(raw.raw.expose_secret()) {
        Asked::NameAndAddress
    } else {
        Asked::Other
    };
    let screen = crate::service::screen_for_page(tx, (session, id), (msg, asked), settings).await?;
    let mut replies = screen.replies;
    let on = settings.spanish_conversations_on;
    if let Some(stop) = age_stop(msg.inbound.words) {
        replies = crate::web_dispatch::finish(tx, (id, session), replies, settings).await?;
        crate::web_chat::bar_for_stop(tx, session, stop).await?;
        if let Some((stop, page)) =
            crate::conversation::stop_if_under_18_for_page(tx, session, msg, id, on).await?
        {
            replies.extend(page);
            return Ok(PageNameAddress {
                taken: None,
                age: Some(stop),
                replies,
            });
        }
    }
    let taken = match screen.screened {
        Screened::Safe => {
            replies.extend(
                crate::conversation::ask_name_address_for_page(tx, session, msg, id, on).await?,
            );
            None
        }
        Screened::Clear if !models::release_state(tx, id).await?.waiting_safe => {
            let (taken, again) = take_and_reask(tx, &ToPage(session), (msg, raw), (id, on)).await?;
            replies.extend(again);
            Some(taken)
        }
        _ => None,
    };
    let replies = crate::web_dispatch::finish(tx, (id, session), replies, settings).await?;
    Ok(PageNameAddress {
        taken,
        age: None,
        replies,
    })
}

/// `answer_list` inside a savepoint: when `quotes` cannot build the list (a business
/// with no public name in `names`, say) the savepoint is rolled back and nothing is listed, so the
/// text is heard and handled as any other reply instead of being lost.
pub(super) async fn listed(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    request: (Uuid, bool),
    names: &[(Uuid, String)],
) -> Result<Vec<Queued>, IntakeError> {
    let mut point = db.begin().await.map_err(dberr(IntakeError::Database))?;
    match answer_list(&mut point, secret, msg, request, names).await {
        Ok(queued) => {
            point.commit().await.map_err(dberr(IntakeError::Database))?;
            Ok(queued)
        }
        Err(IntakeError::Quotes) => {
            point
                .rollback()
                .await
                .map_err(dberr(IntakeError::Database))?;
            Ok(Vec::new())
        }
        Err(e) => Err(e),
    }
}

/// CON-034, OPS-036, INT-002: her reply in open request `conversation` after
/// HELP. A 911-list match, a command, a stated age under 18 (INT-038) or a raw reply to
/// her open name-and-address question (INT-027) keeps today's path (`None`). Within 24
/// hours of an auto-answer the message opens or joins her help request; else, within 24 hours of
/// her HELP, a plain-word question gets its auto-answer and anything else opens or joins the help
/// request; otherwise `None`.
pub(super) async fn after_help(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, raw): (&TextIn<'_>, Option<RawReply<'_>>),
    (conversation, settings): (Uuid, Settings),
) -> Result<Option<Reply>, IntakeError> {
    let words = msg.inbound.words;
    if !clear(words) || command(words) || age_stop(words).is_some() {
        return Ok(None);
    }
    if raw.is_some() && name_address_open(tx, msg.contact).await? {
        return Ok(None);
    }
    // INT-025: SAFE ends the hold of a 911 text after HELP too.
    if is_safe_reply(words) && open_hold(tx, conversation).await?.is_some() {
        return Ok(None);
    }
    let (contact, at) = (msg.contact, msg.received_at);
    let answered = answered_within(tx, contact, at)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    if !answered && !help_answered(tx, contact, at).await? {
        return Ok(None);
    }
    hear(tx, conversation, msg).await?;
    if let Some(asked) = help_question(words).filter(|_| !answered) {
        let request = (conversation, settings.spanish_conversations_on);
        if let Some(queued) =
            auto_answer(tx, (secret, &ToOutbox(secret)), msg, request, asked).await?
        {
            return Ok(Some(Reply::HelpAnswered(queued)));
        }
    }
    let opened = help_follow_up(
        tx,
        (msg.inbox_id, contact),
        &crate::order::scrubbed(words),
        at,
    )
    .await?;
    Ok(Some(Reply::HelpRequest(opened)))
}

/// A message a command parser takes keeps its path after HELP (JOB-021): LIST
/// or LISTA, CLOSE or CERRAR alone or with one word, "CLOSE <number>", a lone number or ALL (a
/// possible answer to "Close which?", which `answer_close` decides), and any text pick
/// `read_text_pick` reads ("2 yes please"), so after HELP it still picks (PICK-015).
pub(crate) fn command(words: &str) -> bool {
    let lone = words.trim().trim_matches(|c: char| !c.is_alphanumeric());
    let asked = [lone.parse::<i64>().unwrap_or(0)];
    if list_ask(words).is_some() || matches!(close_reading(words, &asked), CloseReading::Close(_)) {
        return true;
    }
    let lower = words.to_lowercase();
    let tokens: Vec<&str> = lower
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|t| !t.is_empty())
        .collect();
    let number = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    match tokens.as_slice() {
        ["close" | "cerrar"] | ["close" | "cerrar", _] => true,
        [n, "yes" | "si" | "sí"] => number(n),
        _ => read_text_pick(words).is_some(),
    }
}

/// CON-034, WORD-009: queues `asked`'s answer to her in request `conversation`
/// with its digest audit row; `None` for the quotes or close question with no job to name. The
/// outbox path is guarded.
async fn auto_answer<S: Sink>(
    tx: &mut PgConnection,
    (secret, sink): (&SecretString, &S),
    msg: &TextIn<'_>,
    (conversation, spanish_on): (Uuid, bool),
    asked: HelpAsked,
) -> Result<Option<S::Out>, IntakeError> {
    let language = answer_language(tx, conversation, asked, spanish_on).await?;
    let job = newest_job(tx, conversation).await?;
    let filled = |id: &str, values: &[(&str, &str)]| {
        render(id, language, spanish_on, values)
            .map(|t| t.body)
            .map_err(|_| IntakeError::Template)
    };
    let body = match (asked.question, job) {
        (HelpQuestion::Cost, _) => filled(COST_ANSWER, &[])?,
        (HelpQuestion::Person, _) => person_answer(language),
        (HelpQuestion::Close, Some((_, n))) => filled(CLOSE_ANSWER, &[("job", &n.to_string())])?,
        (HelpQuestion::Quotes, Some((job, n))) => {
            let status = current(tx, job).await.map_err(|_| IntakeError::Job)?.status;
            let link = quote_link(tx, secret, job, msg.received_at).await?;
            quotes_answer(n, standing(status.code()), &link, language)
        }
        (HelpQuestion::Close | HelpQuestion::Quotes, None) => return Ok(None),
    };
    let to = (msg.contact, asked.question.template_id());
    let subject = [conversation, msg.inbox_id];
    let queued = sink
        .deliver(tx, (conversation, msg.contact), (to.1, &subject, body))
        .await?;
    let entry = AuditEntry {
        actor: Actor::System,
        action: AUTO_ANSWERED_ACTION,
        subject_kind: "messaging.inbox",
        subject_id: msg.inbox_id,
        change: Change::Action,
    };
    audit(tx, &entry).await.map_err(|_| IntakeError::Audit)?;
    Ok(Some(queued))
}

/// CON-034, TXT-034: the auto-answer to `asked` for a web chat request (the page of chat
/// session `session`; `secret` signs the quote link), with its digest audit row once; nothing is
/// queued. `None` for the quotes or close question with no job to name.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] for a request that is not session `session`'s web request, or
/// as the text path ([`IntakeError::Template`], [`IntakeError::Job`], [`IntakeError::Audit`],
/// [`IntakeError::Database`]); nothing is kept on an error.
pub async fn auto_answer_for_page(
    db: &mut PgConnection,
    (secret, session): (&SecretString, Uuid),
    msg: &TextIn<'_>,
    (conversation, spanish_on): (Uuid, bool),
    asked: HelpAsked,
) -> Result<Option<PageReply>, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let reply = auto_answer(
        &mut tx,
        (secret, &ToPage(session)),
        msg,
        (conversation, spanish_on),
        asked,
    )
    .await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(reply)
}

/// The answer's language: Spanish for a Spanish word or a Spanish request, while Spanish is on.
async fn answer_language(
    tx: &mut PgConnection,
    conversation: Uuid,
    asked: HelpAsked,
    spanish_on: bool,
) -> Result<Language, IntakeError> {
    let row = models::conversation(tx, conversation).await?;
    let code = row.ok_or(IntakeError::UnknownRequest)?.language;
    let spanish = asked.spanish || language_from_code(&code) == Language::Es;
    Ok(if spanish && spanish_on {
        Language::Es
    } else {
        Language::En
    })
}

/// The request's job with the highest number, with its number (her newest job).
async fn newest_job(
    tx: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<(Uuid, i64)>, IntakeError> {
    let mut newest = None;
    for job in models::request_jobs(tx, conversation).await? {
        let number = job_number(tx, job).await.map_err(|_| IntakeError::Job)?;
        if newest.is_none_or(|(_, n)| number > n) {
            newest = Some((job, number));
        }
    }
    Ok(newest)
}

/// Her quote page `https://<domain>/q/<token>` with the job's live token, or one issued now when it has
/// none (PICK-010, SEC-037).
pub(crate) async fn quote_link(
    tx: &mut PgConnection,
    secret: &SecretString,
    job: Uuid,
    at: Timestamp,
) -> Result<String, IntakeError> {
    let key = IdSecret::new(1, secret.clone()).map_err(|_| IntakeError::Job)?;
    let token = live_or_issue(tx, &key, job, at)
        .await
        .map_err(|_| IntakeError::Job)?;
    Ok(format!("https://{}/q/{}", brand().domain(), token.as_str()))
}

/// Each job status code (`jobs::api::JobStatus::code`) with how the quotes answer words it
/// (CON-034); a code missing here reads as [`JobStanding::Waiting`].
const STANDINGS: [(&str, JobStanding); 11] = [
    ("intake", JobStanding::Intake),
    ("no_quotes_yet", JobStanding::Waiting),
    ("quotes_ready", JobStanding::QuotesReady),
    ("awaiting_confirm", JobStanding::Confirming),
    ("payment_pending", JobStanding::Confirming),
    ("connected", JobStanding::Connected),
    ("done", JobStanding::Connected),
    ("closed", JobStanding::Closed),
    ("closed_early", JobStanding::Closed),
    ("cancelled", JobStanding::Closed),
    ("not_covered", JobStanding::NotCovered),
];

/// Her job's status code as the quotes answer words it (CON-034).
fn standing(code: &str) -> JobStanding {
    STANDINGS
        .iter()
        .find(|(c, _)| *c == code)
        .map_or(JobStanding::Waiting, |&(_, s)| s)
}
