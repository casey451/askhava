//! Screens replies and handles matches, pauses and warnings.
//! Requirements: CALL-019, CALL-022, CON-005, CON-021, CON-035, INT-002, INT-004, INT-005, INT-025, INT-037, JOB-005, OPS-003, PRIV-028, TXT-011, TXT-021, TXT-023, TXT-024, TXT-034, WEB-007.

use super::*;

/// Renders one reply to the message's sender in request `conversation` under the subject
/// `[conversation, inbox]` (TXT-011): queued as a text, or for the page through
/// `handlers::page_reply`, which shows it only on this session's web request.
pub(super) async fn say(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    text: (&'static str, Language),
    values: &[(&str, &str)],
) -> Result<Said, IntakeError> {
    let subject = [conversation, step.msg.inbox_id];
    let Out::Page(session) = step.out else {
        return Ok(Said::Text(queue(tx, step, text, &subject, values).await?));
    };
    let body = render(
        text.0,
        text.1,
        step.settings.spanish_conversations_on,
        values,
    )
    .map_err(|_| IntakeError::Template)?
    .body;
    let ids = (conversation, session);
    Ok(Said::Page(page_reply(tx, ids, (text.0, body)).await?))
}

/// The queued texts of `said`, in order.
pub(super) fn queued(said: Vec<Said>) -> Vec<Queued> {
    said.into_iter()
        .filter_map(|s| match s {
            Said::Text(q) => Some(q),
            Said::Page(_) => None,
        })
        .collect()
}

/// The page replies of `said`, in order.
pub(super) fn shown(said: Vec<Said>) -> Vec<PageReply> {
    said.into_iter()
        .filter_map(|s| match s {
            Said::Page(p) => Some(p),
            Said::Text(_) => None,
        })
        .collect()
}

/// Records a 911-list match that starts a SAFE hold (INT-004, INT-005): the event, stamped now
/// with how the INT-004 warning went (`warned`), and its audit row (JOB-005, IDs only);
/// a hold whose text the guard refused (`Warned::None`) also raises the call-back alert.
pub(super) async fn record_match(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    hazard: Hazard,
    warned: Warned,
) -> Result<Screened, IntakeError> {
    let msg = step.msg;
    let hold = (conversation, msg.inbox_id, msg.contact);
    start_hold(tx, hold, (hazard.code(), warned), msg.received_at).await?;
    Ok(Screened::Matched(hazard))
}

/// INT-004, INT-005, TXT-023: starts the SAFE hold of inbound text
/// `inbox` in `conversation`: the event stamped at `at` with `warned`, the
/// `intake.emergency_matched` audit row and, for `Warned::None`, the High call-back alert on her
/// contact ([`call_back`]); `order_dispatch`'s gas or burning answer shares it.
pub(crate) async fn start_hold(
    tx: &mut PgConnection,
    (conversation, inbox, contact): (Uuid, Uuid, Uuid),
    (matched, warned): (&str, Warned),
    at: Timestamp,
) -> Result<(), IntakeError> {
    hold_event(tx, (conversation, inbox), matched, (at, warned)).await?;
    audit_action(tx, Actor::System, "intake.emergency_matched", conversation).await?;
    if warned == Warned::None {
        crate::safety_callback::call_back(tx, (contact, inbox), at).await?;
    }
    Ok(())
}

/// Asks the INT-037 question in the request's language (as a text or on the page) and records
/// that it was asked (the `beep_question` event, no hold).
pub(super) async fn ask_beep(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    conversation: Uuid,
    language: Language,
    said: &mut Vec<Said>,
) -> Result<Screened, IntakeError> {
    said.push(say(tx, step, conversation, (BEEP_TEMPLATE, language), &[]).await?);
    let at = step.msg.received_at;
    let ids = (conversation, step.msg.inbox_id);
    models::insert_event(tx, ids, BEEP_EVENT, None, at).await?;
    Ok(Screened::BeepAsked)
}

/// Screens a reply in open request `id` (INT-002, INT-025, INT-037): a 911-list match issues the
/// INT-004 warning (in the message's language; its Spanish stays on); a beeping alarm gets the
/// INT-037 question; the safe reply ends a waiting SAFE hold; the answer to an open INT-037
/// question is stored, and answer 2 issues the INT-004 warning and holds the cards.
pub(super) async fn screen_reply(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
    then: Then,
) -> Result<Handled, IntakeError> {
    let (screened, said) = screen(tx, step, id).await?;
    Ok(handled(Some(id), queued(said), then, screened))
}

/// [`screen_reply`]'s screen, whichever way its replies go.
pub(super) async fn screen(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
) -> Result<(Screened, Vec<Said>), IntakeError> {
    let mut said = Vec::new();
    let screened = match step.check {
        Check::Match(hazard) => match_reply(tx, step, id, hazard, &mut said).await?,
        Check::BeepQuestion => {
            let row = models::conversation(tx, id)
                .await?
                .ok_or(IntakeError::Database)?;
            let language = language_from_code(&row.language);
            ask_beep(tx, step, id, language, &mut said).await?
        }
        Check::Clear => clear_reply(tx, step, id, &mut said).await?,
    };
    Ok((screened, said))
}

/// A reply with no 911-list words: the safe reply while a 911 text waits for it (INT-025), or the
/// answer to an open INT-037 question.
async fn clear_reply(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
    said: &mut Vec<Said>,
) -> Result<Screened, IntakeError> {
    let msg = step.msg;
    if is_safe_reply(msg.inbound.words) && models::mark_safe(tx, id, msg.received_at).await? {
        crate::safe_again::expire_asks(tx, id).await?;
        audit_action(tx, Actor::System, "intake.safe_reply", id).await?;
        return Ok(Screened::Safe);
    }
    if !beep_open(tx, id).await? {
        return Ok(Screened::Clear);
    }
    let alarm = beep_is_alarm(msg.inbound.words);
    let answer = (BEEP_QUESTION, if alarm { "alarm" } else { "chirp" });
    models::insert_answer(tx, (id, msg.inbox_id), answer, msg.received_at).await?;
    if !alarm {
        return Ok(Screened::Clear);
    }
    match_reply(tx, step, id, Hazard::CoAlarm, said).await
}

/// A 911-list match in a reply (INT-004, INT-005): the INT-004 warning goes once per hold,
/// so while an earlier one still waits for SAFE (by text, on the page or refused) the match is
/// recorded unstamped and the hold stays ("we're safe outside but still smell gas" keeps the cards
/// held and gets nothing more), except that gas, fire and the like after the person-hurt text alone
/// still get the general text; otherwise the warning goes and the new hold is recorded. On the
/// page it is shown (`warned_by` 'page'); a text first asks the guard with the step's kind,
/// and a refusal is a value, not an error: the hold, its audit row and the
/// call-back alert are kept with `warned_by` 'none' and no text.
async fn match_reply(
    tx: &mut PgConnection,
    step: &Step<'_, '_>,
    id: Uuid,
    hazard: Hazard,
    said: &mut Vec<Said>,
) -> Result<Screened, IntakeError> {
    let waiting = models::release_state(tx, id).await?.waiting_safe;
    if waiting && !needs_general_text(tx, id, hazard).await? {
        let at = step.msg.received_at;
        crate::quote_callback::hazard(tx, (id, step.msg.inbox_id), hazard.code(), None, at).await?;
        return Ok(Screened::Matched(hazard));
    }
    let warned = match step.out {
        Out::Page(_) => Warned::Page,
        Out::Text => warning(tx, id, step.safety).await?,
    };
    if warned != Warned::None {
        let msg = &step.msg.inbound;
        let stored = stored_language(tx, id).await?;
        let language = safety_language(msg.words, msg.ai_spanish, stored);
        if warned == Warned::Page {
            keep_page_language(tx, id, language, step.msg.received_at).await?;
        }
        said.push(say(tx, step, id, (hazard.template(), language), &[]).await?);
    }
    record_match(tx, step, id, hazard, warned).await
}

/// INT-004: whether `hazard` needs the general text though request `id` waits for SAFE: the
/// hold has only sent the person-hurt text, which does not say to get everyone out.
async fn needs_general_text(
    tx: &mut PgConnection,
    id: Uuid,
    hazard: Hazard,
) -> Result<bool, IntakeError> {
    let events = models::events(tx, id).await?;
    let told = events
        .iter()
        .filter(|e| e.text_queued_at.is_some() && e.safe_at.is_none())
        .any(|e| e.matched != Hazard::PersonHurt.code());
    Ok(hazard != Hazard::PersonHurt && !told)
}

/// The guard's answer for an INT-004 text of `kind` in request `id` (CON-021):
/// `Warned::Text` when it may be queued, `Warned::None` on `NoConsent`; other errors are kept.
pub(crate) async fn warning(
    tx: &mut PgConnection,
    id: Uuid,
    kind: TextKind,
) -> Result<Warned, IntakeError> {
    match request_text(tx, Some(id), kind).await {
        Ok(Delivery::Outbox) => Ok(Warned::Text),
        Err(IntakeError::NoConsent) => Ok(Warned::None),
        Err(e) => Err(e),
    }
}

/// What the page screen did with one page turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageScreened {
    /// What the 911-list screen did.
    pub screened: Screened,
    /// The replies for the page, in order; never an outbox or email row.
    pub replies: Vec<PageReply>,
}

/// The 911-list screen of a web chat page turn in web request `conversation` of chat session
/// `session` (INT-002, INT-004, INT-005, INT-025, INT-037, TXT-034): every
/// `Check` outcome as a text reply gets it, its words shown on the page. A match starts the SAFE
/// hold stamped `warned_by` 'page' with the INT-004 words, in this transaction, and no outbox or
/// email row (a match while a hold waits records an unstamped event and shows nothing more); a
/// beeping alarm gets the INT-037 question, whose answer 2 holds as a match does and 1 or any
/// other answer goes on; SAFE ends the hold. `asked` as for [`receive_answer`]. A 911-list match
/// while the homeowner line is paused also gets, in this transaction, what a text gets
/// ([`paused_page_emergency`], TXT-024, WEB-007).
///
/// # Errors
///
/// As [`ask_how_soon_for_page`], or [`IntakeError::Alert`] when `ops` cannot record the paused
/// emergency; nothing is kept on an error.
pub async fn screen_for_page(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    (msg, asked): (&TextIn<'_>, Asked),
    settings: Settings,
) -> Result<PageScreened, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    page_ok(&mut tx, (session, conversation)).await?;
    let none = SecretString::from(String::new());
    let step = Step {
        check: emergency::check(msg.inbound.words, asked == Asked::NameAndAddress),
        ..page_step(&none, msg, settings, session)
    };
    let (screened, said) = screen(&mut tx, &step, conversation).await?;
    if matches!(step.check, Check::Match(_)) {
        paused_page_emergency(&mut tx, conversation, msg, settings).await?;
    }
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(PageScreened {
        screened,
        replies: shown(said),
    })
}

/// TXT-024, WEB-007, INT-004, CALL-019, CALL-022: a web chat page message `msg`
/// that matched the 911 list while the homeowner line is paused ([`paused_line`]) gets, in the
/// caller's transaction, what `server`'s `paused_emergency` gives a text: `messaging`'s
/// `emergency_plan`, `raise_emergency` (one critical `messaging.paused_emergency` alert, claimed
/// once per page message, so a replayed turn raises nothing more), the banner on by
/// `BannerBy::System`, the INT-004 email or call-list follow-up (`queue_paused_safety`) and the
/// safety call only when the plan keeps it. The page cannot read her number's listing inside this
/// transaction (`send_window` reads the vault outside one), so `opted_out` is false here and the
/// call's own `automated_call_gate` refuses a listed number before dialing (CON-035). An
/// open line changes nothing.
async fn paused_page_emergency(
    tx: &mut PgConnection,
    conversation: Uuid,
    msg: &TextIn<'_>,
    settings: Settings,
) -> Result<(), IntakeError> {
    let Some(line) = paused_line(tx).await? else {
        return Ok(());
    };
    let words = msg.inbound.words;
    let facts = EmergencyFacts {
        matched: true,
        call_trigger: safety_call_trigger(words),
        arrived_at: msg.received_at,
        has_email: false,
        opted_out: false,
        safety_switch_on: settings.safety_call_on,
    };
    let Some(plan) = emergency_plan(&line, &facts) else {
        return Ok(());
    };
    let pair = (msg.contact, msg.inbox_id);
    let alert = |_| IntakeError::Alert;
    let Some(raised) = raise_emergency(tx, (&plan, &line), pair)
        .await
        .map_err(alert)?
    else {
        return Ok(());
    };
    if plan.banner_on {
        let cause = BannerBy::System(PAGE_MESSAGE_SUBJECT, msg.inbox_id);
        show_banner(tx, cause, msg.received_at)
            .await
            .map_err(alert)?;
    }
    let stored = stored_language(tx, conversation).await?;
    let language = safety_language(words, None, stored);
    let text = (check_template(emergency::check(words, false)), language);
    queue_paused_safety(tx, pair, text, msg.received_at)
        .await
        .map_err(|_| IntakeError::Database)?;
    let Some(alert) = raised.alert else {
        return Ok(());
    };
    let ask = SafetyCallAsk {
        contact: msg.contact,
        message: msg.inbox_id,
        arrived_at: msg.received_at,
        alert,
    };
    enqueue_safety_call(tx, words, ask, raised.voice_call)
        .await
        .map(|_| ())
}

/// TXT-021, TXT-024, OPS-003: the homeowner line when it is paused (switched off, suspended,
/// restored and waiting for the owner, or the `ops` `texting` or `all` pause on), else `None`. A
/// page message has no `To` number, so only the switch, the number's state and the pause decide.
async fn paused_line(tx: &mut PgConnection) -> Result<Option<Line>, IntakeError> {
    let mut line = load_lines(tx, (None, None))
        .await
        .map_err(|_| IntakeError::Database)?
        .homeowner;
    for switch in [Switch::Texting, Switch::All] {
        line.texting_on &= !is_paused(tx, switch)
            .await
            .map_err(|_| IntakeError::Alert)?;
    }
    Ok((!line.texting_on || line.state.paused()).then_some(line))
}

/// Whether web request `conversation` has a SAFE hold whose INT-004 warning was shown on the page
/// and still waits for SAFE (`warned_by` 'page'). Every page reply then starts with the
/// INT-004 words.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn page_warned(db: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    models::page_warned(db, conversation).await
}

/// Refuses a page step for any request but chat session `session`'s web request, before
/// anything is kept: `handlers::page_reply`'s check, its reply unused.
pub(super) async fn page_ok(
    db: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
) -> Result<(), IntakeError> {
    let ids = (conversation, session);
    page_reply(db, ids, (SAFETY_TEMPLATE, String::new()))
        .await
        .map(|_| ())
}

/// Whether the newest INT-037 question asked in `id` is not yet answered: a second beeping-alarm
/// text asks again, and the reply after that ask is its answer though an earlier ask's answer is
/// stored.
async fn beep_open(tx: &mut PgConnection, id: Uuid) -> Result<bool, IntakeError> {
    let asked = models::events(tx, id)
        .await?
        .iter()
        .filter(|e| e.matched == BEEP_EVENT)
        .map(|e| e.created_at)
        .max();
    let answered = models::latest_answer_time(tx, id, BEEP_QUESTION).await?;
    Ok(models::asked_since_answer(asked, answered))
}

/// The consent-text version (CON-005): template, language and the first 12 hex digits of the
/// SHA256 of the exact text sent, so any wording change is a new version.
pub(crate) fn consent_version(template: &str, language: Language, body: &str) -> String {
    version_from_digest(template, language, &sha256_hex(body))
}

pub(super) fn version_from_digest(template: &str, language: Language, hash: &str) -> String {
    format!("{template}:{}:{}", language_code(language), &hash[..12])
}

/// The consent template and language of a plan that sends the consent text.
pub(super) fn consent_of(decided: &Plan) -> (&'static str, Language) {
    decided
        .texts
        .iter()
        .find_map(|s| match *s {
            Send::Consent { template, language } => Some((template, language)),
            Send::Safety(_) => None,
        })
        .unwrap_or((CONSENT_TEMPLATE, Language::En))
}

/// One audit row about request `conversation` (JOB-005, PRIV-028: IDs only).
pub(crate) async fn audit_action(
    tx: &mut PgConnection,
    actor: Actor,
    action: &'static str,
    conversation: Uuid,
) -> Result<(), IntakeError> {
    let entry = AuditEntry {
        actor,
        action,
        subject_kind: "intake.conversation",
        subject_id: conversation,
        change: Change::Action,
    };
    audit(tx, &entry)
        .await
        .map(|_| ())
        .map_err(|_| IntakeError::Audit)
}
