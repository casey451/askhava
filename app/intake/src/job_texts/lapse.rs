//! Records lapse terms and prepares notices for job changes.
//! Requirements: JOB-027, PICK-008, PICK-016, PICK-035, PICK-045, PICK-046, PICK-047, SEC-037, TXT-003, TXT-031, TXT-040, TXT-042.

use super::*;

/// PICK-046, PICK-016: a queued `pick_lapsed` text listing quotes ends with the
/// Terms line ([`terms_line`], in either language), so it is recorded for the job in `tx`
/// with its outbox row and `picks`' template version, and a "<number> YES" after it picks at once;
/// the no-quote lapse text and every other template record nothing. Recorded at queue time, so a
/// text held for quiet hours counts as sent.
pub(super) async fn record_lapse_terms(
    tx: &mut PgConnection,
    text: &JobText,
    (outbox, body): (Uuid, &str),
    (language, now): (Language, Timestamp),
) -> Result<(), IntakeError> {
    if text.template != PICK_LAPSED_TEMPLATE || !body.ends_with(terms_line(language)) {
        return Ok(());
    }
    let version = template_version(text.template, language, body);
    record_terms_line(tx, (text.job, outbox), &version, now)
        .await
        .map_err(|_| IntakeError::Database)
}

/// The body of `text` in `language`: the template's link, with the job's live token or one
/// issued in `tx` (SEC-037), then PICK-046's [`lapsed_body`] or the template's own [`job_text_body`]; PICK-047's
/// [`moved_body`] has no link.
pub(super) async fn body_of(
    tx: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    language: Language,
    now: Timestamp,
) -> Result<String, IntakeError> {
    if text.template == "page_pick_done" {
        return done_body(tx, text, language, text.template).await;
    }
    if text.template == PICK_MOVED_TEMPLATE {
        return moved_body(tx, text, language).await;
    }
    let page = LINKED_TEMPLATES
        .iter()
        .find_map(|(id, page)| (*id == text.template).then_some(*page));
    let link = match page {
        Some(page) => {
            let token = live_or_issue(&mut *tx, &keys.link, text.job, now)
                .await
                .map_err(|_| IntakeError::Job)?;
            Some(page_link(page, token.as_str()))
        }
        None => None,
    };
    match (text.template == PICK_LAPSED_TEMPLATE, link) {
        (true, Some(link)) => lapsed_body(tx, text, language, (&link, now)).await,
        (_, link) => job_text_body(text, language, link.as_deref()),
    }
}

/// PICK-047: `picks::api::backup_text` in `language` naming the ended pick's business
/// (`business`) and her backup's (the `moved` pick's) by their public names.
async fn moved_body(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
) -> Result<String, IntakeError> {
    let business = id_value(&text.values, "business").ok_or(IntakeError::Template)?;
    let moved = id_value(&text.values, "moved").ok_or(IntakeError::Template)?;
    let backup = pick_business(&mut *tx, moved)
        .await
        .map_err(|_| IntakeError::Database)?;
    let names = public_names(&mut *tx, &[business, backup])
        .await
        .map_err(|_| IntakeError::Database)?;
    let ended = name_or(&names, business, picked_name(language));
    let backup = name_or(&names, backup, backup_name(language));
    Ok(backup_text(ended, backup, language))
}

/// PICK-045, PICK-046, PICK-047: the business she picked, in `language`, when
/// `public_names` leaves its name out: her text still goes and that function's alert is kept.
/// The Spanish is a draft (TXT-003).
const fn picked_name(language: Language) -> &'static str {
    match language {
        Language::En => "The business you picked",
        Language::Es => "El negocio que eligió",
    }
}

/// PICK-047: the same for her backup, inside the sentence (Spanish is a draft).
const fn backup_name(language: Language) -> &'static str {
    match language {
        Language::En => "the other business you chose",
        Language::Es => "el otro negocio que eligió",
    }
}

/// PICK-046, TXT-031: the same for a business still in her quote list (Spanish is a draft).
const fn listed_name(language: Language) -> &'static str {
    match language {
        Language::En => "A business",
        Language::Es => "Un negocio",
    }
}

/// `business`'s name in `names`, else `fallback`.
fn name_or<'a>(names: &'a [(Uuid, String)], business: Uuid, fallback: &'a str) -> &'a str {
    let found = names.iter().find(|(id, _)| *id == business);
    found.map_or(fallback, |(_, name)| name)
}

/// An ID the event carries in `values` under `key` (PICK-046's and PICK-047's `pick` and
/// `business`, PICK-047's `moved`).
pub(super) fn id_value(values: &Value, key: &str) -> Option<Uuid> {
    values[key].as_str().and_then(|v| Uuid::parse_str(v).ok())
}

/// PICK-046, PICK-035, PICK-016: `picks::api::lapse_text` naming the ended
/// business by its public name, with the TXT-031 lines (`quotes::api::list_lines`) of the quotes
/// `picks::api::lapse_plan` leaves her, never the ended business's own nor any business whose
/// pick on the job already ended (`picks::api::ended_businesses`), and `link` her quote page;
/// with none left it is the "we'll text you" text. PICK-008: each pickable page
/// quote is numbered by its business's shown number before `lapse_plan`, so `others` and the
/// lines use the one numbering a "<number> YES" picks by.
pub(super) async fn lapsed_body(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
    (link, now): (&str, Timestamp),
) -> Result<String, IntakeError> {
    let (name, lines) = lapsed_parts(tx, text, language, now).await?;
    Ok(lapse_text(&name, &lines, link, language))
}

/// PICK-046, PICK-035, PICK-008: the ended business's public name and the TXT-031 lines
/// of the quotes left to her, as [`lapsed_body`] describes; the email uses only whether any is left.
pub(super) async fn lapsed_parts(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
    now: Timestamp,
) -> Result<(String, Vec<String>), IntakeError> {
    let business = id_value(&text.values, "business").ok_or(IntakeError::Template)?;
    let page = page_quotes(&mut *tx, text.job)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    let ended = ended_businesses(&mut *tx, text.job)
        .await
        .map_err(|_| IntakeError::Database)?;
    let shown = shown_numbers(&mut *tx, text.job)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    let pickable: Vec<(u32, Uuid)> = shown
        .into_iter()
        .filter(|(_, b)| page.iter().any(|q| q.business == *b && !q.unavailable))
        .collect();
    let ids: Vec<Uuid> = std::iter::once(business)
        .chain(pickable.iter().map(|(_, b)| *b))
        .collect();
    let quotes: Vec<(u32, Uuid)> = pickable
        .into_iter()
        .filter(|(_, b)| !ended.contains(b))
        .collect();
    let others = lapse_plan((now, false), business, &quotes).others;
    let mut names = public_names(&mut *tx, &ids)
        .await
        .map_err(|_| IntakeError::Database)?;
    let name = name_or(&names, business, picked_name(language)).to_owned();
    // `list_lines` refuses a pickable quote with no name.
    for id in ids {
        if names.iter().all(|(named, _)| *named != id) {
            names.push((id, listed_name(language).to_owned()));
        }
    }
    let lines: Vec<String> = list_lines(&mut *tx, text.job, language, &names)
        .await
        .map_err(|_| IntakeError::Quotes)?
        .into_iter()
        .filter(|(n, _)| others.contains(n))
        .map(|(_, line)| line)
        .collect();
    Ok((name, lines))
}

/// The text of `text` in `language` (Spanish only for a Spanish request): `{job}` from the
/// request number, `{quoted}` and `{count}` from the event, `{business}` (the business's public
/// name, JOB-027's texts) from the event, `{link}` from `link` (TXT-040, TXT-042, JOB-027).
///
/// # Errors
///
/// [`IntakeError::Template`] for a value the template needs and the event lacks.
pub fn job_text_body(
    text: &JobText,
    language: Language,
    link: Option<&str>,
) -> Result<String, IntakeError> {
    let number = |key: &str| text.values[key].as_i64().map(|n| n.to_string());
    let owned: Vec<(&str, String)> = ["job", "quoted", "count"]
        .into_iter()
        .filter_map(|key| number(key).map(|n| (key, n)))
        .chain(
            text.values["business"]
                .as_str()
                .filter(|_| text.template != "closed_no_quote_left")
                .map(|b| ("business", b.to_owned())),
        )
        .chain(link.map(|l| ("link", l.to_owned())))
        .collect();
    let values: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
    render(text.template, language, language == Language::Es, &values)
        .map(|t| t.body)
        .map_err(|_| IntakeError::Template)
}

/// PICK-045, PICK-046: use the public name or a generic description, never the event's UUID.
pub(super) async fn event_business_name(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
) -> Result<String, IntakeError> {
    let business = id_value(&text.values, "business").ok_or(IntakeError::Template)?;
    let names = public_names(tx, &[business])
        .await
        .map_err(|_| IntakeError::Database)?;
    Ok(name_or(&names, business, picked_name(language)).to_owned())
}

/// PICK-045: render the selected business's public name, never the event's UUID as text.
async fn done_body(
    tx: &mut PgConnection,
    text: &JobText,
    language: Language,
    template: &str,
) -> Result<String, IntakeError> {
    let name = event_business_name(tx, text, language).await?;
    render(
        template,
        language,
        language == Language::Es,
        &[("business", &name)],
    )
    .map(|t| t.body)
    .map_err(|_| IntakeError::Template)
}

/// PICK-045: hard text refusal only; fence the waiting pick and roll back an unused link.
pub(super) async fn done_by_email(
    db: &mut PgConnection,
    keys: &JobTextKeys,
    text: &JobText,
    (contact, language): (Uuid, &str),
    now: Timestamp,
) -> Result<(), IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    if !due(&mut tx, text).await? {
        return Ok(());
    }
    let pick = id_value(&text.values, "pick").ok_or(IntakeError::Template)?;
    let body = done_body(
        &mut tx,
        text,
        language_from_code(language),
        "page_pick_done_email",
    )
    .await?;
    let link = quote_link(&mut tx, keys, text.job, now).await?;
    let queued = queue_page_pick_done_email(
        &mut tx,
        &keys.outbox,
        (contact, text.job, pick),
        (&body, &link),
    )
    .await
    .map_err(|_| IntakeError::Outbox)?;
    if matches!(queued, Some((_, true))) {
        tx.commit()
            .await
            .map_err(database_failure(IntakeError::Database))?;
    }
    Ok(())
}

/// TD-PICK-54: two pending lapses must each queue their own wording and
/// Terms. Share only the current verified link while its row is locked.
pub(super) async fn pending_lapse_link(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    keys: &JobTextKeys,
    text: &JobText,
) -> Result<Option<String>, IntakeError> {
    if !matches!(
        text.template,
        PICK_LAPSED_TEMPLATE | CHECK_IN_DAY3 | CHECK_IN_DAY14
    ) {
        return Ok(None);
    }
    let pending =
        laftly_messaging::api::pending_job_text(tx, text.job, None, &[PICK_LAPSED_TEMPLATE]);
    if !pending.await.map_err(|_| IntakeError::Outbox)? {
        return Ok(None);
    }
    let token = laftly_jobs::api::quote_token::locked_live(tx, &keys.link, text.job)
        .await
        .map_err(|_| IntakeError::Job)?;
    Ok(token.map(|t| page_link("q", t.as_str())))
}

/// SEC-037: check after issuance and deduplication, before committing.
/// The live token row's lock, or the one-live-token index on a first issue,
/// serializes concurrent senders. A fresh read now sees the winner's outbox row.
/// Roll back this text's outbox rows, and any new token, while the prior one waits.
pub(super) async fn linked_text_waiting(
    tx: &mut PgConnection,
    text: &JobText,
    outbox: Uuid,
    shared_lapse: bool,
) -> Result<bool, IntakeError> {
    let linked = LINKED_TEMPLATES.map(|(template, _)| template);
    if !linked.contains(&text.template) {
        return Ok(false);
    }
    let blocked: Vec<_> = linked
        .into_iter()
        .filter(|template| !shared_lapse || *template != PICK_LAPSED_TEMPLATE)
        .collect();
    laftly_messaging::api::pending_job_text(tx, text.job, Some(outbox), &blocked)
        .await
        .map_err(|_| IntakeError::Outbox)
}

/// Retry the event through its usual version, consent and quiet-hours gates.
/// Eight waits reach the hourly backoff cap. A persistent stall then goes to
/// normal task retry and dead-letter handling instead of spawning holds forever.
pub(super) async fn defer_link(
    db: &mut PgConnection,
    text: &JobText,
    now: Timestamp,
) -> Result<JobTextStep, IntakeError> {
    let mut next = text.clone();
    let values = next.values.as_object_mut().ok_or(IntakeError::Template)?;
    let waits = values
        .get("link_waits")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if waits >= 8 {
        return Err(IntakeError::Outbox);
    }
    let attempt = i32::try_from(waits + 1).map_err(|_| IntakeError::Template)?;
    values.insert("link_waits".to_owned(), json!(attempt));
    hold(db, &next, now + laftly_core::api::backoff(attempt)).await
}
