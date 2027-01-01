//! Handles list requests, urgent replies, callbacks and help requests.
//! Requirements: BIZ-032, CARD-008, CON-034, INT-023, INT-027, INT-037, OPS-032, OPS-036, PICK-015, PICK-016, PRIV-026, PRIV-030, TXT-031.

use super::*;

/// Answers a LIST or LISTA text in request `conversation` (TXT-031): with one job
/// holding quotes (or the one named), `quotes`' LIST texts, one queued row per page, each recorded
/// as a sent Terms line for the job (PICK-016); with more, the which-request text, which
/// records nothing. `names` are the businesses' public names, which `quotes` needs and the
/// composition supplies. Not a LIST text, or no job with quotes: nothing.
///
/// # Errors
///
/// [`IntakeError::Quotes`], [`IntakeError::Job`], [`IntakeError::Template`],
/// [`IntakeError::Outbox`], [`IntakeError::UnknownRequest`] or [`IntakeError::Database`].
pub async fn answer_list(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (conversation, spanish_on): (Uuid, bool),
    names: &[(Uuid, String)],
) -> Result<Vec<Queued>, IntakeError> {
    let Some(ask) = list_ask(msg.inbound.words) else {
        return Ok(Vec::new());
    };
    let jobs = quoted_jobs(db, conversation, ask.job).await?;
    let Some(&(job, number)) = jobs.first() else {
        return Ok(Vec::new());
    };
    let row = models::conversation(db, conversation).await?;
    let code = row.ok_or(IntakeError::UnknownRequest)?.language;
    let wanted = if ask.spanish {
        Language::Es
    } else {
        language_from_code(&code)
    };
    let reader = Reader { wanted, spanish_on };
    let number = number.to_string();
    let (template, bodies) = if jobs.len() > 1 {
        let which = which_job_text(reader, &number).map_err(|_| IntakeError::Template)?;
        ("quote_list_which", vec![which])
    } else {
        let pages = list_texts(db, (job, &number), reader, names).await;
        ("quote_list", pages.map_err(|_| IntakeError::Quotes)?)
    };
    let mut queued = Vec::new();
    for (page, body) in (0_u128..).zip(&bodies) {
        let subject = [conversation, msg.inbox_id, Uuid::from_u128(page)];
        let row = queue_body(db, secret, (msg.contact, template), &subject, body).await?;
        if template == "quote_list" {
            record_list_terms(db, (job, row.outbox_id), body, msg.received_at).await?;
        }
        queued.push(row);
    }
    Ok(queued)
}

/// PICK-016, PICK-015, TXT-031: records a queued LIST page, which ends with the Terms line,
/// for `job` in the sender's transaction, with its outbox row and `picks`' template version, so a
/// later "<number> YES" picks at once; a body ending with no Terms line records nothing.
async fn record_list_terms(
    db: &mut PgConnection,
    (job, outbox): (Uuid, Uuid),
    body: &str,
    at: Timestamp,
) -> Result<(), IntakeError> {
    let Some(language) = [Language::En, Language::Es]
        .into_iter()
        .find(|l| body.ends_with(terms_line(*l)))
    else {
        return Ok(());
    };
    let version = template_version("quote_list", language, body);
    record_terms_line(db, (job, outbox), &version, at)
        .await
        .map_err(|_| IntakeError::Database)
}

/// TXT-031: page LIST copy. A single quoted job requires the ID secret;
/// without it, refuse rather than mint a token from a session or job ID.
/// `true` means no quoted job and the dispatcher should re-show the open question.
pub(crate) async fn answer_list_for_page(
    db: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    ask: ListAsk,
    spanish_on: bool,
    secret: Option<&SecretString>,
    at: Timestamp,
) -> Result<(PageReply, bool), IntakeError> {
    let jobs = quoted_jobs(db, id, ask.job).await?;
    let wanted = if ask.spanish {
        Language::Es
    } else {
        crate::service::request_language(db, id).await?
    };
    let (template, body, none) = match jobs.as_slice() {
        [] => {
            let body = render("web_list_none", wanted, spanish_on, &[])
                .map_err(|_| IntakeError::Template)?
                .body;
            ("web_list_none", body, true)
        }
        [(job, _)] => {
            let secret = secret.ok_or(IntakeError::Quotes)?;
            let link = crate::replies::quote_link(db, secret, *job, at).await?;
            let body = render("web_list_link", wanted, spanish_on, &[("link", &link)])
                .map_err(|_| IntakeError::Template)?
                .body;
            ("web_list_link", body, false)
        }
        [(_, number), ..] => {
            let reader = Reader { wanted, spanish_on };
            let body =
                which_job_text(reader, &number.to_string()).map_err(|_| IntakeError::Template)?;
            ("quote_list_which", body, false)
        }
    };
    Ok((page_reply(db, (id, session), (template, body)).await?, none))
}

/// INT-027: page LIST must not take the raw address or write a new question marker.
pub(crate) async fn list_question_again(
    db: &mut PgConnection,
    (session, id): (Uuid, Uuid),
    msg: &TextIn<'_>,
    settings: crate::rules::Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if models::release_state(db, id).await?.waiting_safe {
        return Ok(Vec::new());
    }
    if crate::conversation::name_address_open_for_request(db, id).await? {
        let template = crate::rules::NAME_ADDRESS_TEMPLATE;
        let language = crate::service::request_language(db, id).await?;
        let body = render(template, language, settings.spanish_conversations_on, &[])
            .map_err(|_| IntakeError::Template)?
            .body;
        return Ok(vec![page_reply(db, (id, session), (template, body)).await?]);
    }
    crate::order_dispatch::page_preview(db, session, (msg, id), settings).await
}

/// The request's jobs with a shown quote, with their numbers; only number `wanted` when given.
async fn quoted_jobs(
    db: &mut PgConnection,
    conversation: Uuid,
    wanted: Option<i64>,
) -> Result<Vec<(Uuid, i64)>, IntakeError> {
    let mut found = Vec::new();
    for job in models::request_jobs(db, conversation).await? {
        let number = job_number(db, job).await.map_err(|_| IntakeError::Job)?;
        let shown = shown_quotes(db, job)
            .await
            .map_err(|_| IntakeError::Quotes)?;
        if !shown.is_empty() && wanted.is_none_or(|n| n == number) {
            found.push((job, number));
        }
    }
    Ok(found)
}

/// True when a request counts as urgent for INT-023: the job was marked emergency, "How soon?"
/// was answered Today, or it is not answered yet and the request had a 911-list keyword.
#[must_use]
pub fn counts_urgent(how_soon: Option<&str>, emergency_keyword: bool, emergency_job: bool) -> bool {
    emergency_job || how_soon == Some("today") || (how_soon.is_none() && emergency_keyword)
}

/// When a call-back to a homeowner reachable by neither text nor email is due (INT-023):
/// within [`HEAR_BACK_WITHIN`] of the request when urgent, else within `days` days (the setting,
/// default [`CALL_BACK_DAYS`]).
#[must_use]
pub fn call_back_due(requested_at: Timestamp, urgent: bool, days: i64) -> Timestamp {
    if urgent {
        requested_at + HEAR_BACK_WITHIN
    } else {
        requested_at + SignedDuration::from_hours(24 * days)
    }
}

/// The `ops` alert kind of a call-back due within [`HEAR_BACK_WITHIN`]: an item of the owner's
/// OPS-032 daytime push (INT-023).
pub const CALL_BACK_URGENT_ALERT: &str = "intake.call_back_urgent";
/// The `ops` alert kind of a call-back due within the setting's days (INT-023).
pub const CALL_BACK_ALERT: &str = "intake.call_back";
/// The `intake_answer` question that records a request's call-back, choice `urgent` or `regular`.
pub(crate) const CALL_BACK_QUESTION: &str = "call_back";

/// A call-back alert queued for the owner (INT-023).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallBack {
    /// Due within 24 hours ([`counts_urgent`]).
    pub urgent: bool,
    /// When the call-back is due ([`call_back_due`]).
    pub due: Timestamp,
    /// False when an earlier call queued it already and nothing new was raised.
    pub raised: bool,
}

/// Three failed sends have a separate alert in `messaging`. Closed requests raise nothing.
/// Queues the call-back alert to the owner for request `conversation`, asked at `requested_at`,
/// whose homeowner can be reached by neither text nor email (INT-023): urgency read
/// from the request (emergency choice, "How soon?" Today, or a 911-list match before "How soon?"),
/// one `ops` alert ([`CALL_BACK_URGENT_ALERT`] or [`CALL_BACK_ALERT`], severity normal, the
/// request by ID only) and one `call_back` answer row, in one transaction. Safe to call twice: the
/// homeowner row is locked and a second call raises nothing. `days` is the setting (default
/// [`CALL_BACK_DAYS`]; TD-TXT-05).
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`], [`IntakeError::Alert`] or [`IntakeError::Database`].
pub async fn queue_call_back(
    db: &mut PgConnection,
    conversation: Uuid,
    requested_at: Timestamp,
    days: i64,
) -> Result<CallBack, IntakeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let (homeowner, _) = models::conversation_state(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    let open = models::lock_conversation(&mut tx, conversation).await?;
    let earlier = models::latest_answer(&mut tx, conversation, CALL_BACK_QUESTION).await?;
    let urgent = match earlier.as_deref() {
        Some(code) => code == "urgent",
        None => request_urgent(&mut tx, conversation).await?,
    };
    let due = call_back_due(requested_at, urgent, days);
    let raised = open && earlier.is_none();
    if raised {
        let kind = if urgent {
            CALL_BACK_URGENT_ALERT
        } else {
            CALL_BACK_ALERT
        };
        let alert = NewAlert {
            kind,
            severity: Severity::Normal,
            subject: Some(("intake.conversation", conversation)),
        };
        raise_alert(&mut tx, &alert)
            .await
            .map_err(|_| IntakeError::Alert)?;
        let code = if urgent { "urgent" } else { "regular" };
        models::insert_plain(
            &mut tx,
            conversation,
            (CALL_BACK_QUESTION, code),
            requested_at,
        )
        .await?;
    }
    tx.commit()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    Ok(CallBack {
        urgent,
        due,
        raised,
    })
}

/// [`counts_urgent`] on what request `conversation` stored: its "How soon?" answer, a 911-list
/// match (any emergency event but an INT-037 beep question) and the emergency choice.
pub(crate) async fn request_urgent(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<bool, IntakeError> {
    let how_soon = models::latest_answer(db, conversation, "how_soon").await?;
    let choice = models::latest_answer(db, conversation, "emergency_choice").await?;
    let keyword = models::keyword_event(db, conversation).await?;
    Ok(counts_urgent(
        how_soon.as_deref(),
        keyword,
        choice.as_deref() == Some("emergency"),
    ))
}

/// OPS-036: a help request is due this long after it opens, or [`HEAR_BACK_WITHIN`] when
/// her job is urgent or an emergency.
pub const HELP_DUE: SignedDuration = SignedDuration::from_hours(48);
/// The line kept and shown for a business's "Ask about a charge", whose own words are not carried
/// (BIZ-032).
pub const CHARGE_QUESTION: &str = "The business tapped Ask about a charge for this job.";
const HELP_FAILED: HandlerError = HandlerError("the help request could not be opened");

/// The facts of a job a help notification shows (OPS-036).
pub(crate) struct JobFields {
    pub(super) job: Uuid,
    pub(super) number: i64,
    pub(super) status: JobStatus,
    pub(super) trade: Option<String>,
    pub(super) town: Option<String>,
    pub(super) urgent: bool,
    pub(super) list_line: Option<String>,
}

/// OPS-036: her newest job in her open request with its status, number, trade, town,
/// urgency and first LIST line (no business names); `None` with no open request or job.
pub(crate) async fn job_fields(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Option<JobFields>, IntakeError> {
    let row = sqlx::query!(
        "SELECT a.conversation_id, a.choice, split_part(a.question_id, '.', 2) AS \"trade!\", \
         (SELECT p.town FROM intake.property p WHERE p.homeowner_id = h.id \
          AND left(replace(p.id::text, '-', ''), 12) = split_part(a.question_id, '.', 3) \
          LIMIT 1) AS town \
         FROM intake.intake_answer a JOIN intake.conversation c ON c.id = a.conversation_id \
         JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE h.contact_id = $1 AND c.closed_at IS NULL AND a.question_id LIKE 'job.%' \
         ORDER BY a.answered_at DESC LIMIT 1",
        contact
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let Some(row) = row else { return Ok(None) };
    let Some(job) = row.choice.and_then(|c| Uuid::parse_str(&c).ok()) else {
        return Ok(None);
    };
    let mut fields = charge_job(db, job).await?;
    fields.urgent = fields.urgent || request_urgent(db, row.conversation_id).await?;
    // OPS-036: an optional quote read must not abort the inbound HELP transaction.
    // Roll back just this savepoint on failure so the owner still gets the notice.
    let mut read = db
        .begin()
        .await
        .map_err(database_failure(IntakeError::Database))?;
    match help_quote_summary(&mut read, job).await {
        Ok(summary) => {
            read.commit()
                .await
                .map_err(database_failure(IntakeError::Database))?;
            fields.list_line = Some(summary);
        }
        Err(_) => read
            .rollback()
            .await
            .map_err(database_failure(IntakeError::Database))?,
    }
    (fields.trade, fields.town) = (Some(row.trade), row.town);
    Ok(Some(fields))
}

/// A job's number, status and emergency flag, with no trade, town or LIST line yet.
async fn charge_job(db: &mut PgConnection, job: Uuid) -> Result<JobFields, IntakeError> {
    let row = current(db, job).await.map_err(|_| IntakeError::Job)?;
    let number = job_number(db, job).await.map_err(|_| IntakeError::Job)?;
    Ok(JobFields {
        job,
        number,
        status: row.status,
        trade: None,
        town: None,
        urgent: row.emergency,
        list_line: None,
    })
}

/// One help message on its way to `ops`: who, its inbox ID (the `privacy.message_body` key), its
/// scrubbed words, its job's fields and the number the notification shows.
struct HelpIn<'a> {
    pub(super) asker: Asker,
    pub(super) inbox: Uuid,
    pub(super) words: &'a ScrubbedText,
    pub(super) fields: Option<JobFields>,
    pub(super) number: String,
}

/// OPS-036, PRIV-030: opens or joins the request in `ops`, keeps the words in
/// `privacy.message_body` under the job or the request's own ID, and for a request notified now
/// queues the one notification with the words through the CARD-008 gate.
async fn open_help(
    db: &mut PgConnection,
    help: HelpIn<'_>,
    at: Timestamp,
) -> Result<HelpOpened, IntakeError> {
    let urgent = help.fields.as_ref().is_some_and(|f| f.urgent);
    let due = at + if urgent { HEAR_BACK_WITHIN } else { HELP_DUE };
    let key = (help.inbox, at, due);
    let opened = open_help_request(db, help.asker, key, HelpLimits::default())
        .await
        .map_err(|_| IntakeError::Alert)?;
    let job = help.fields.as_ref().map_or(opened.request(), |f| f.job);
    keep_problem_words(db, help.inbox, job, help.words, false)
        .await
        .map_err(|_| IntakeError::Vault)?;
    let HelpOpened::Opened {
        request,
        notify: true,
    } = opened
    else {
        return Ok(opened);
    };
    let last = last_text(db, help.asker).await;
    let f = help.fields;
    let notice = HelpNotice {
        request,
        asker: help.asker.code().to_owned(),
        number: help.number,
        status: f.as_ref().map(|f| f.status.code().to_owned()),
        trade: f.as_ref().and_then(|f| f.trade.clone()),
        town: f.as_ref().and_then(|f| f.town.clone()),
        urgent,
        list_line: f.and_then(|f| f.list_line),
        message: final_gate(help.words.as_str()),
        last_text: last.map_err(|_| IntakeError::Outbox)?,
        due: due.as_second(),
    };
    queue_help_notice(db, &notice, at)
        .await
        .map_err(|_| IntakeError::Outbox)?;
    Ok(opened)
}

/// CON-034: records her HELP keyword at `at`; no request and no notification.
///
/// # Errors
///
/// [`IntakeError::Alert`] when `ops` cannot record it.
pub async fn note_help(
    db: &mut PgConnection,
    contact: Uuid,
    at: Timestamp,
) -> Result<(), IntakeError> {
    record_help_keyword(db, contact, at)
        .await
        .map_err(|_| IntakeError::Alert)
}

/// CON-034: whether her number's HELP was answered within the 24 hours before `at`
/// (`receive_reply` checks this before a follow-up).
///
/// # Errors
///
/// [`IntakeError::Alert`] when `ops` cannot be read.
pub async fn help_answered(
    db: &mut PgConnection,
    contact: Uuid,
    at: Timestamp,
) -> Result<bool, IntakeError> {
    help_keyword_recent(db, contact, at)
        .await
        .map_err(|_| IntakeError::Alert)
}

/// OPS-036: her follow-up after HELP that is not a plain-word question (inbox row `inbox`,
/// scrubbed `words`) opens or joins her help request, with her newest open job's fields.
///
/// # Errors
///
/// [`IntakeError::Database`], `Job`, `Alert`, `Vault` or `Outbox`.
pub async fn help_follow_up(
    db: &mut PgConnection,
    (inbox, contact): (Uuid, Uuid),
    words: &ScrubbedText,
    at: Timestamp,
) -> Result<HelpOpened, IntakeError> {
    let fields = job_fields(db, contact).await?;
    let number = fields
        .as_ref()
        .map_or_else(|| "with no open job".to_owned(), |f| f.number.to_string());
    let asker = Asker::Homeowner(contact);
    let help = HelpIn {
        asker,
        inbox,
        words,
        fields,
        number,
    };
    open_help(db, help, at).await
}

/// The short reference a business's notification shows in place of a job number.
fn business_number(business: Uuid) -> String {
    let hex = business.simple().to_string();
    format!("B-{}", &hex[..8])
}

/// OPS-036: a business text that is not a command ("why was I charged?", "cargo
/// incorrecto") opens or joins the business's help request at once.
///
/// # Errors
///
/// [`IntakeError::Alert`], `Vault` or `Outbox`.
pub async fn business_help(
    db: &mut PgConnection,
    (inbox, business): (Uuid, Uuid),
    words: &ScrubbedText,
    at: Timestamp,
) -> Result<HelpOpened, IntakeError> {
    let asker = Asker::Business(business);
    let number = business_number(business);
    let help = HelpIn {
        asker,
        inbox,
        words,
        fields: None,
        number,
    };
    open_help(db, help, at).await
}

/// OPS-036, PRIV-026: a help email `privacy::api::read_inbound_email` read (the route
/// hands it here) opens a request; a sender that failed SPF, DKIM or DMARC may only opt out, so
/// it opens nothing (`None`).
///
/// # Errors
///
/// [`IntakeError::Database`], `Alert`, `Vault` or `Outbox`.
pub async fn receive_help_email(
    db: &mut PgConnection,
    email: &InboundEmail,
    at: Timestamp,
) -> Result<Option<HelpOpened>, IntakeError> {
    if email.standing != Standing::Authenticated {
        return Ok(None);
    }
    let inbox = sqlx::query_scalar!("SELECT gen_random_uuid() AS \"id!\"")
        .fetch_one(&mut *db)
        .await
        .map_err(database_failure(IntakeError::Database))?;
    let help = HelpIn {
        asker: Asker::Email,
        inbox,
        words: &email.text,
        fields: None,
        number: "help email".to_owned(),
    };
    open_help(db, help, at).await.map(Some)
}

/// BIZ-032, OPS-036: the `portals::api::HELP_REQUEST_KIND` handler: a business's "Ask
/// about a charge" opens one help request with [`CHARGE_QUESTION`], its job's number and status,
/// keyed by the charge so a rerun joins rather than opens a second.
///
/// # Errors
///
/// [`HandlerError`] for a bad payload or any failed step (the transaction rolls back).
pub async fn run_help_request_opened(
    pool: PgPool,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let id = |k: &str| {
        task.payload
            .get(k)
            .and_then(Value::as_str)
            .and_then(|v| Uuid::parse_str(v).ok())
    };
    let (Some(business), Some(charge), Some(job)) = (id("business"), id("charge"), id("job"))
    else {
        return Err(HandlerError("bad help request payload"));
    };
    let mut tx = pool.begin().await.map_err(|_| HELP_FAILED)?;
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let words = scrub(CHARGE_QUESTION, &known, &mut NameMemory::default());
    let fields = charge_job(&mut tx, job).await.map_err(|_| HELP_FAILED)?;
    let number = fields.number.to_string();
    let asker = Asker::Business(business);
    let help = HelpIn {
        asker,
        inbox: charge,
        words: &words,
        fields: Some(fields),
        number,
    };
    open_help(&mut tx, help, now)
        .await
        .map_err(|_| HELP_FAILED)?;
    tx.commit().await.map_err(|_| HELP_FAILED)
}
