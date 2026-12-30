//! Renders page replies and replays stored turns safely.
//! Requirements: AI-029, INT-002, INT-004, INT-005, INT-027, INT-038, INT-041, INT-043, INT-050, JOB-006, PRIV-008, TXT-031, TXT-032.

use super::*;

/// INT-041: build the full card, never the SMS fallback link.
async fn card_page_reply(
    tx: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    job: Uuid,
    card: &JobCard,
    settings: Settings,
) -> Result<PageReply, IntakeError> {
    let number = laftly_jobs::api::job_number(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let language = request_language(tx, id).await?;
    let unit = if language == Language::Es && settings.spanish_conversations_on {
        "minutos"
    } else {
        "minutes"
    };
    let wait = format!("{} {unit}", AUTO_SEND_AFTER.as_mins());
    let values = [("job", number.as_str()), ("time", wait.as_str())];
    let body = render(
        CARD_SHOWN_TEMPLATE,
        language,
        settings.spanish_conversations_on,
        &values,
    )
    .map_err(|_| IntakeError::Template)?
    .body
    .replacen(CARD_SLOT, card.text(), 1);
    page_reply(tx, (id, session), (CARD_SHOWN_TEMPLATE, body)).await
}

/// INT-041: only a current, shown and still unsent revision is eligible for replay.
pub(super) async fn current_card_reply(
    tx: &mut PgConnection,
    ids: (Uuid, Uuid),
    settings: Settings,
) -> Result<Option<PageReply>, IntakeError> {
    if models::release_state(tx, ids.1).await?.waiting_safe {
        return Ok(None);
    }
    for card in unsent_cards(tx, ids.1)
        .await
        .map_err(|_| IntakeError::Quotes)?
    {
        let (_, state) = summary_step::state(tx, ids.1, card.job).await?;
        if summary_step::shown_digest(&state) == Some(card.digest.as_str()) && !card.facts.emergency
        {
            return Ok(Some(
                card_page_reply(tx, ids, card.job, &card.card, settings).await?,
            ));
        }
    }
    Ok(None)
}

/// INT-041: consume the stored outcome; the render transaction owns the subsequent show.
async fn prepare_page_reply(
    tx: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    effects: &mut RenderEffects<'_>,
) -> Result<Vec<PageReply>, IntakeError> {
    match show_card_step_for_page(tx, session, request).await? {
        PageCard::Built(job, card) => {
            let reply = card_page_reply(tx, (session, request.1), job, &card, settings).await?;
            effects.card = Some((job, summary_step::card_digest(card.text())));
            Ok(vec![reply])
        }
        PageCard::Replies(replies) => Ok(replies),
        PageCard::Skipped => Ok(Vec::new()),
    }
}

/// INT-041: EDIT keeps scrubbed new words; SEND/EDIT command words never become job text.
async fn page_card_answer(
    tx: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    effects: &mut RenderEffects<'_>,
) -> Result<Option<Vec<PageReply>>, IntakeError> {
    let (msg, id) = request;
    for card in unsent_cards(tx, id)
        .await
        .map_err(|_| IntakeError::Quotes)?
    {
        if card.facts.emergency {
            continue;
        }
        let (_, state) = summary_step::state(tx, id, card.job).await?;
        if state == "edit" {
            if summary_step::card_reply(msg.inbound.words).is_none()
                && !msg.inbound.opt_out
                && !msg.inbound.help
            {
                crate::order::keep_words(
                    tx,
                    (id, card.job),
                    msg.inbox_id,
                    (msg.inbound.words, msg.received_at),
                )
                .await?;
                return Ok(Some(
                    prepare_page_reply(tx, session, request, settings, effects).await?,
                ));
            }
            return Ok(Some(Vec::new()));
        }
        if summary_step::shown_digest(&state) == Some(card.digest.as_str()) {
            let replies =
                summary_step::answer_page_card(tx, (session, id, card.job), msg, settings).await?;
            return Ok(Some(replies));
        }
    }
    Ok(None)
}

/// TXT-032: pending notices are selected by request job ownership, never by carried history.
pub(super) async fn append_notices(
    tx: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    secret: &SecretString,
    now: Timestamp,
    (replies, effects): (&mut Vec<PageReply>, &mut RenderEffects<'_>),
    settings: Settings,
) -> Result<(), IntakeError> {
    page_reply(tx, (id, session), (CARDS_OUT_WEB_TEMPLATE, String::new())).await?;
    for job in models::request_jobs(tx, id).await? {
        if let Some(body) = caller_notice::body(tx, (id, job), settings, now).await? {
            replies.push(page_reply(tx, (id, session), (WEB_CALL_NOTICE, body)).await?);
        }
        let row = sqlx::query!(
            "SELECT count, held_until, mail_on_file FROM intake.page_notice \
             WHERE job = $1 AND kind = 'cards_out_web' AND shown_at IS NULL FOR UPDATE",
            job
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(dberr(IntakeError::Database))?;
        let Some(row) = row else {
            continue;
        };
        let card = sent_card(tx, job)
            .await
            .map_err(|_| IntakeError::Quotes)?
            .ok_or(IntakeError::NoStoredCard)?;
        if card.request != id {
            return Err(IntakeError::UnknownRequest);
        }
        let count = u32::try_from(row.count).map_err(|_| IntakeError::Quotes)?;
        let snapshot = (count, row.held_until.map(|t| t.to_jiff()), row.mail_on_file);
        let body = page_notice_body(
            tx,
            (id, job),
            &card.facts.category,
            snapshot,
            (secret, now),
            settings,
        )
        .await?;
        replies.push(page_reply(tx, (id, session), (CARDS_OUT_WEB_TEMPLATE, body)).await?);
        effects.notices.push(job);
    }
    Ok(())
}

/// TXT-032: use stored count/channel and the existing SMS held/urgent/slow suffixes, not its
/// text-update promise. Both followups use registered templates.
async fn page_notice_body(
    tx: &mut PgConnection,
    (id, job): (Uuid, Uuid),
    category: &str,
    (count, held_until, email): (u32, Option<Timestamp>, bool),
    (secret, now): (&SecretString, Timestamp),
    settings: Settings,
) -> Result<String, IntakeError> {
    let language = request_language(tx, id).await?;
    let on = settings.spanish_conversations_on;
    let number = laftly_jobs::api::job_number(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .to_string();
    let trade = crate::matching::trade_label(category);
    let n = count.to_string();
    let base = [
        ("job", number.as_str()),
        ("count", n.as_str()),
        ("trade", trade.as_str()),
    ];
    let reader = Reader {
        wanted: language,
        spanish_on: on,
    };
    let web = render_page_notice(tx, job, email, (secret, now), (language, on), &base).await?;
    let sms = render(CARDS_OUT_TEMPLATE, language, on, &base)
        .map_err(|_| IntakeError::Template)?
        .body;
    let out = CardsOut {
        job: &number,
        count,
        trade: &trade,
        held_until,
        today: crate::service::how_soon(tx, id).await?.as_deref() == Some("today"),
        slow_at_most: SLOW_AT_MOST,
    };
    let all = cards_out_text(reader, &out, &[]).map_err(|_| IntakeError::Template)?;
    let suffix = all.strip_prefix(&sms).ok_or(IntakeError::Template)?;
    Ok(format!("{web}{suffix}"))
}

/// TXT-032: render the email promise or an actual quote-page link.
async fn render_page_notice(
    tx: &mut PgConnection,
    job: Uuid,
    email: bool,
    (secret, now): (&SecretString, Timestamp),
    (language, on): (Language, bool),
    base: &[(&str, &str)],
) -> Result<String, IntakeError> {
    let rendered = if email {
        render("cards_out_web_page_email", language, on, base)
    } else {
        let link = crate::replies::quote_link(tx, secret, job, now).await?;
        let mut values = base.to_vec();
        values.push(("link", link.as_str()));
        render(CARDS_OUT_WEB_TEMPLATE, language, on, &values)
    };
    Ok(rendered.map_err(|_| IntakeError::Template)?.body)
}

/// Where a posted page message stands before its turn runs (AI-029, INT-043).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageRetry {
    /// Not seen before: the turn runs, its AI step handed off.
    New,
    /// Its AI hand-off waits (committed, not yet applied): a retried `POST` between the two
    /// phases, which makes no call, applies nothing and re-runs no step.
    Waiting,
    /// Already applied: the retry re-renders the current question with no hand-off.
    Applied,
}

/// AI-029, INT-043, JOB-006: where page message `message` of request `conversation`
/// stands, read under the page lock the caller holds: its `ai_turn` marker's latest choice still
/// `waiting`, not `taken` ([`PageRetry::Waiting`]), else its applied marker ([`PageRetry::Applied`]), else new.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn page_retry(
    db: &mut PgConnection,
    conversation: Uuid,
    message: Uuid,
) -> Result<PageRetry, IntakeError> {
    let marker = format!("ai_turn.{}", message.simple());
    let waiting = models::latest_answer(db, conversation, &marker).await?;
    Ok(if waiting.as_deref() == Some("waiting") {
        PageRetry::Waiting
    } else if applied(db, conversation, message).await? {
        PageRetry::Applied
    } else {
        PageRetry::New
    })
}

/// INT-043: a durable marker per applied message, not a stored reply.
fn turn_marker(message: Uuid) -> String {
    format!("page_turn.{}", message.simple())
}

/// INT-043: identify retries, including older applied messages, before interpreting words.
async fn applied(
    db: &mut PgConnection,
    conversation: Uuid,
    message: Uuid,
) -> Result<bool, IntakeError> {
    Ok(
        models::latest_answer(db, conversation, &turn_marker(message))
            .await?
            .is_some(),
    )
}

/// INT-004, INT-005: prefix all replies while the page warning awaits SAFE.
pub(crate) async fn finish(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    mut replies: Vec<PageReply>,
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if models::page_warned(db, ids.0).await?
        && !replies
            .first()
            .is_some_and(|r| is_safety_template(r.template))
    {
        let template = crate::safety_text::waiting_template(db, ids.0).await?;
        let language = crate::safety_text::page_warning_language(db, ids.0).await?;
        let body = render(template, language, settings.spanish_conversations_on, &[])
            .map_err(|_| IntakeError::Template)?
            .body;
        replies.insert(0, page_reply(db, ids, (template, body)).await?);
    }
    Ok(replies)
}

/// Render the current question, never apply the retry (`page_preview`).
pub(super) async fn retry_page(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let again = page_preview(db, session, request, settings).await?;
    finish(db, (request.1, session), again, settings).await
}

/// INT-043, INT-038: a turn's screening, answer and page markers commit together.
pub(super) async fn dispatch_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    mut prepared: Option<(RawReply<'_>, &mut RenderEffects<'_>)>,
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if applied(db, id, msg.inbox_id).await? {
        if prepared.is_some()
            && let Some(card) = current_card_reply(db, (session, id), settings).await?
        {
            return finish(db, (id, session), vec![card], settings).await;
        }
        return retry_page(db, session, request, settings).await;
    }
    let opt_out = prepared
        .as_ref()
        .map_or(msg.inbound.words, |(raw, _)| raw.raw.expose_secret());
    if let Some(how) = laftly_messaging::api::detect_opt_out(opt_out) {
        let choice = Choice {
            ids: (session, id),
            msg,
            raw: None,
            number: None,
            settings,
        };
        choice.close(db).await?;
        let replies = choice.opt_out(db, how).await?;
        mark_applied(db, request).await?;
        return finish(db, (id, session), replies, settings).await;
    }
    if let Some((raw, effects)) = prepared.as_mut()
        && crate::conversation::name_address_open_for_request(db, id).await?
        && crate::handlers::list_ask(msg.inbound.words).is_none()
        && !commands::interrupts_address(db, request, raw.raw.expose_secret()).await?
    {
        return raw_address_turn(db, session, request, *raw, settings, effects).await;
    }
    let screen = screen_for_page(db, (session, id), (msg, Asked::Other), settings).await?;
    dispatch_screened(
        db,
        session,
        request,
        settings,
        secret,
        (screen.screened, screen.replies, prepared),
    )
    .await
}

/// INT-043, INT-038: finish the screened turn, including age-stop and replay markers.
async fn dispatch_screened(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    (screened, mut replies, prepared): (
        Screened,
        Vec<PageReply>,
        Option<(RawReply<'_>, &mut RenderEffects<'_>)>,
    ),
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if let Some(stop) = age_stop(msg.inbound.words) {
        Choice {
            ids: (session, id),
            msg,
            raw: None,
            number: None,
            settings,
        }
        .close(db)
        .await?;
        replies = finish(db, (id, session), replies, settings).await?;
        crate::web_chat::bar_for_stop(db, session, stop).await?;
        if let Some((_, page)) = crate::conversation::stop_if_under_18_for_page(
            db,
            session,
            msg,
            id,
            settings.spanish_conversations_on,
        )
        .await?
        {
            replies.extend(page);
            return Ok(replies);
        }
    }
    if screened == Screened::Clear
        && !models::release_state(db, id).await?.waiting_safe
        && commands::answer(db, session, request, settings, secret, &mut replies).await?
    {
        mark_applied(db, request).await?;
        return finish(db, (id, session), replies, settings).await;
    }
    if !matches!(screened, Screened::Matched(_) | Screened::BeepAsked) {
        replies.extend(
            answer_page_steps(db, session, request, settings, secret, (screened, prepared)).await?,
        );
    }
    mark_applied(db, request).await?;
    finish(db, (id, session), replies, settings).await
}

async fn mark_applied(
    db: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
) -> Result<(), IntakeError> {
    if models::lock_conversation(db, id).await? {
        models::insert_answer(
            db,
            (id, msg.inbox_id),
            (&turn_marker(msg.inbox_id), "yes"),
            msg.received_at,
        )
        .await?;
    }
    Ok(())
}

/// INT-027, INT-002: raw address classification must precede the generic alarm screen.
async fn raw_address_turn(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    raw: RawReply<'_>,
    settings: Settings,
    effects: &mut RenderEffects<'_>,
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    let outcome =
        crate::replies::answer_name_address_for_page(db, (session, id), (msg, raw), settings)
            .await?;
    let mut replies = outcome.replies;
    if outcome.age.is_some() {
        return Ok(replies);
    }
    if matches!(outcome.taken, Some(crate::conversation::Taken::Stored(_))) {
        replies.extend(prepare_page_reply(db, session, request, settings, effects).await?);
        if effects.card.is_some() || models::release_state(db, id).await?.emergency {
            let choice = Choice {
                ids: (session, id),
                msg,
                raw: None,
                number: None,
                settings,
            };
            replies.extend(choice.ask(db).await?);
        }
    }
    mark_applied(db, request).await?;
    finish(db, (id, session), replies, settings).await
}

/// INT-050: step 11a settles a clear, non-HELP, non-opt-out reply while open; an answer is
/// followed by the current card revision through `current_card_reply` (no timer touched).
/// `None` hands the reply on to the card and question handlers unchanged.
async fn update_choice_answer(
    db: &mut PgConnection,
    session: Uuid,
    (msg, id): (&TextIn<'_>, Uuid),
    settings: Settings,
    prepared: &Option<(RawReply<'_>, &mut RenderEffects<'_>)>,
) -> Result<Option<Vec<PageReply>>, IntakeError> {
    if msg.inbound.help || msg.inbound.opt_out {
        return Ok(None);
    }
    let (raw, number) = prepared
        .as_ref()
        .map_or((None, None), |(raw, effects)| (Some(*raw), effects.number));
    let choice = Choice {
        ids: (session, id),
        msg,
        raw,
        number,
        settings,
    };
    let Some(mut replies) = choice.answer(db).await? else {
        return Ok(None);
    };
    replies.extend(current_card_reply(db, (session, id), settings).await?);
    Ok(Some(replies))
}

/// TXT-031: LIST precedes question parsing, including while waiting for SAFE.
async fn answer_page_steps(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    secret: Option<&SecretString>,
    (screened, prepared): (Screened, Option<(RawReply<'_>, &mut RenderEffects<'_>)>),
) -> Result<Vec<PageReply>, IntakeError> {
    let (msg, id) = request;
    if let Some(ask) = crate::handlers::list_ask(msg.inbound.words) {
        return list_page_answer(db, (session, id), (msg, ask), settings, secret).await;
    }
    if models::release_state(db, id).await?.waiting_safe {
        return Ok(Vec::new());
    }
    if screened == Screened::Clear
        && let Some(replies) =
            update_choice_answer(db, session, request, settings, &prepared).await?
    {
        return Ok(replies);
    }
    if let Some((_, effects)) = prepared {
        if screened == Screened::Safe {
            if let Some(card) = current_card_reply(db, (session, id), settings).await? {
                return Ok(vec![card]);
            }
        } else if let Some(replies) =
            page_card_answer(db, session, request, settings, effects).await?
        {
            return Ok(replies);
        }
    }
    page_steps(db, session, request, settings, screened == Screened::Safe).await
}

/// TXT-031: LIST with no matches re-shows the existing question.
async fn list_page_answer(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    (msg, ask): (&TextIn<'_>, crate::handlers::ListAsk),
    settings: Settings,
    secret: Option<&SecretString>,
) -> Result<Vec<PageReply>, IntakeError> {
    let (reply, none) = crate::handlers::answer_list_for_page(
        db,
        ids,
        ask,
        settings.spanish_conversations_on,
        secret,
        msg.received_at,
    )
    .await?;
    let mut replies = vec![reply];
    if none {
        replies.extend(crate::handlers::list_question_again(db, ids, msg, settings).await?);
    }
    Ok(replies)
}

pub(crate) enum Replay {
    Page(Vec<PageReply>),
    Age(AgeStop),
}
const NO_WORDS: InboundWords<'static> = InboundWords {
    emergency: &[],
    opt_out: &[],
    help: &[],
    start: &[],
};

/// INT-002, INT-038, PRIV-008: the outer opening transaction owns all writes, including the vault scrub.
pub(crate) async fn replay(
    tx: &mut PgConnection,
    (vault, session, contact): (&Vault, Uuid, Uuid),
    (conversation, first): (Uuid, Uuid),
    (raw, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let ids = (conversation, session);
    if matches!(check(raw, false), Check::Match(_)) {
        return replay_safety(
            tx,
            session,
            (contact, conversation, first),
            (raw, now),
            settings,
        )
        .await;
    }
    if raw.trim().is_empty() {
        return reply(tx, ids, WEB_DESCRIBE_AGAIN_TEMPLATE, raw, settings).await;
    }
    let mut sp = tx.begin().await.map_err(dberr(IntakeError::Database))?;
    let words = match read_inbound_for(&mut sp, vault, contact, raw, &NO_WORDS).await {
        Ok(read) => read.text.as_str().to_owned(),
        Err(VaultError::Database | VaultError::Audit) => return Err(ChatError::Vault),
        Err(_) => String::new(),
    };
    if let Some(stop) = age_stop(&words) {
        sp.rollback().await.map_err(dberr(IntakeError::Database))?;
        return Ok(Replay::Age(stop));
    }
    let safety = matches!(check(&words, false), Check::Match(_));
    if safety || words.trim().is_empty() {
        sp.rollback().await.map_err(dberr(IntakeError::Database))?;
        if safety {
            return replay_safety(
                tx,
                session,
                (contact, conversation, first),
                (&words, now),
                settings,
            )
            .await;
        }
        return reply(tx, ids, WEB_DESCRIBE_AGAIN_TEMPLATE, raw, settings).await;
    }
    sp.commit().await.map_err(dberr(IntakeError::Database))?;
    replay_first(
        tx,
        session,
        (contact, conversation, first),
        (&words, now),
        settings,
    )
    .await
}

/// INT-043, PRIV-008: dispatch only the scrubbed, age-checked description.
async fn replay_first(
    tx: &mut PgConnection,
    session: Uuid,
    (contact, conversation, first): (Uuid, Uuid, Uuid),
    (words, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: first,
        contact,
        inbound,
        received_at: now,
    };
    Ok(Replay::Page(
        first_for_page(tx, session, (&msg, conversation), settings).await?,
    ))
}

pub(super) async fn reply(
    tx: &mut PgConnection,
    ids: (Uuid, Uuid),
    template: &'static str,
    raw: &str,
    settings: Settings,
) -> Result<Replay, ChatError> {
    let language = wanted_language(raw, None);
    // Page-only words, English and Spanish. The chat page shows them.
    let body = if template == WEB_DESCRIBE_AGAIN_TEMPLATE {
        if language == Language::Es && settings.spanish_conversations_on {
            "Su código funcionó. No pudimos usar lo que escribió antes. Por favor, cuéntenos otra vez \
             qué trabajo necesita en el cuadro de abajo.".to_owned()
        } else {
            "Your code worked. We couldn't use what you typed before it. Please tell us about the \
             job again in the box below."
                .to_owned()
        }
    } else {
        render(template, language, settings.spanish_conversations_on, &[])
            .map_err(|_| IntakeError::Template)?
            .body
    };
    Ok(Replay::Page(vec![
        page_reply(tx, ids, (template, body)).await?,
    ]))
}

/// INT-004, PRIV-008: record a replay warning without retaining the raw description.
async fn replay_safety(
    tx: &mut PgConnection,
    session: Uuid,
    (contact, id, first): (Uuid, Uuid, Uuid),
    (words, now): (&str, Timestamp),
    settings: Settings,
) -> Result<Replay, ChatError> {
    let inbound = Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    };
    let msg = TextIn {
        inbox_id: first,
        contact,
        inbound,
        received_at: now,
    };
    let replies = screen_for_page(tx, (session, id), (&msg, Asked::Other), settings)
        .await?
        .replies;
    Ok(Replay::Page(
        finish(tx, (id, session), replies, settings).await?,
    ))
}
