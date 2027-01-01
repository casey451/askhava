//! Processes inbound events, retries and emergency messages.
//! Requirements: CALL-019, CALL-022, CON-008, CON-015, CON-018, CON-030, CON-031, INT-002, INT-003, INT-004, INT-019, INT-027, INT-038, OPS-003, PRIV-001, PRIV-016, PRIV-026, PRIV-028, QH-001, SEC-014, SEC-015, TXT-012, TXT-021, TXT-023, TXT-024, TXT-031, TXT-039, TXT-043, WEB-007.

use super::*;

/// Counts a 911-list first text's new request in the all-numbers limit after its delivery
/// committed, on its own pool connection, through `intake::api::count_emergency_request`, which
/// raises the High alert past the limit and never refuses, within [`EMERGENCY_COUNT_LIMIT`]. A
/// counter or alert error, or the limit passing (`Timeout`, the count dropped), is logged (its
/// variant only: no phone, no body) and swallowed, so the 911 text, the request and the route's
/// answer are as they were (SEC-015, INT-002, INT-004).
pub(super) async fn count_emergency(h: &Webhooks, now: Timestamp) {
    let counted =
        tokio::time::timeout(EMERGENCY_COUNT_LIMIT, count_emergency_request(&h.pool, now));
    let error = match counted.await {
        Ok(Ok(())) => return,
        Ok(Err(e)) => variant(&e),
        Err(_) => "Timeout".to_owned(),
    };
    tracing::warn!(
        error,
        "emergency request count failed; the emergency was handled"
    );
}

/// One inbound text, from the repeat check to the alert.
///
/// The inbox row is stored first, so a text Twilio sends twice stops here (TXT-012). Then [`handle`]
/// runs the steps. When a module error stops them, the owner's alert is raised and one retry is
/// queued in this same transaction, so a text is never lost without a trace. A failure for a
/// listed sender is alerted and not retried.
///
/// A homeowner's text whose read failed on a vault value still runs the opt-out and HELP steps, on a
/// read that knows no names, and only then stops with `Halt::Failed` (PRIV-026, CON-008, CON-018).
pub(super) async fn text(
    h: &Webhooks,
    db: &mut PgConnection,
    hook: &VerifiedWebhook,
    now: Timestamp,
) -> Step<After> {
    let inbox_id = receive_locked(h, db, hook, now)
        .await
        .map_err(inbox_halt)?
        .ok_or(Halt::Ends("repeat"))?;
    let fields = Fields {
        from: field(hook, "From"),
        to: field(hook, "To"),
        body: field(hook, "Body").unwrap_or_default(),
        provider: ProviderKeyword::from_opt_out_type(field(hook, "OptOutType")),
    };
    let media = media(hook);
    let at = (inbox_id, now, h.clock.real_now());
    let done = handle(&h.ctx(), db, (&fields, &media), at, Reach::All).await;
    match &done {
        Err(Halt::Failed(step, _)) => {
            failure_alert(db, inbox_id, step).await?;
            queue_retry(db, (inbox_id, fields.provider, &media.sids), now).await?;
        }
        Err(Halt::Settled(step, _)) => failure_alert(db, inbox_id, step).await?,
        _ => {}
    }
    done
}

/// TXT-012: one [`RETRY_KIND`] task for inbox row `inbox_id`, due after the first
/// wait, in the delivery's transaction; its payload is the row ID and the webhook's `OptOutType`
/// code (no body text) and its dedupe key [`retry_key`] `(inbox_id, 1)`, so a row is
/// queued once. An insert error is `Halt::Database`.
async fn queue_retry(
    db: &mut PgConnection,
    inbox: (Uuid, ProviderKeyword, &[String]),
    now: Timestamp,
) -> Step<()> {
    queue_try(db, inbox, (1, now + RETRY_WAITS[0]))
        .await
        .map(|_| ())
}

/// CON-030: a retry's payload: the inbox row ID, Twilio's `OptOutType`
/// (`STOP` or `START`) and, for a picture text, its media SIDs (see [`retry_payload_with`]).
#[must_use]
pub fn retry_payload(
    inbox_id: Uuid,
    provider: ProviderKeyword,
    media: &[String],
) -> serde_json::Value {
    retry_payload_with(inbox_id, provider, media)
}

/// Queues try `n` of inbox row `inbox_id` at `at`; true when it was new.
async fn queue_try(
    db: &mut PgConnection,
    (inbox_id, provider, media): (Uuid, ProviderKeyword, &[String]),
    (n, at): (usize, Timestamp),
) -> Step<bool> {
    let mut task = NewTask::new(RETRY_KIND, retry_payload(inbox_id, provider, media), at);
    task.max_attempts = RETRY_CLAIMS;
    task.dedupe_key = Some(retry_key(inbox_id, n));
    enqueue_task(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| Halt::Database)
}

/// The dedupe key of try `n` (1 to 3) of inbox row `inbox_id`; try 1 is the route's.
#[must_use]
pub fn retry_key(inbox_id: Uuid, n: usize) -> String {
    if n == 1 {
        format!("{RETRY_KIND}:{inbox_id}")
    } else {
        format!("{RETRY_KIND}:{inbox_id}:{n}")
    }
}

/// After a failed try, queues the next one (try 2 after 30 minutes, try 3 after 2 hours
/// from `now`, its payload as [`retry_payload`]), the first whose dedupe key is free; false when
/// try 3 already exists, so the last failure adds nothing and the route's alert stays the record.
///
/// # Errors
///
/// [`Rerun::Database`] on an insert error.
#[allow(
    dead_code,
    reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not"
)]
pub async fn queue_next_try(
    db: &mut PgConnection,
    inbox: (Uuid, ProviderKeyword, &[String]),
    now: Timestamp,
) -> Result<bool, Rerun> {
    for n in 2..=RETRY_WAITS.len() {
        let queued = queue_try(db, inbox, (n, now + RETRY_WAITS[n - 1])).await;
        match queued {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(_) => return Err(Rerun::Database),
        }
    }
    Ok(false)
}

/// Queues the night-held run of inbox row `inbox_id` at `until`, the next instant QH-001
/// opens, once per row; false when it was queued before.
///
/// # Errors
///
/// [`Rerun::Database`] on an insert error.
#[allow(
    dead_code,
    reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not"
)]
pub async fn queue_held(
    db: &mut PgConnection,
    (inbox_id, provider, media): (Uuid, ProviderKeyword, &[String]),
    until: Timestamp,
) -> Result<bool, Rerun> {
    let mut task = NewTask::new(RETRY_KIND, retry_payload(inbox_id, provider, media), until);
    task.max_attempts = RETRY_CLAIMS;
    task.dedupe_key = Some(format!("{RETRY_KIND}:{inbox_id}:held"));
    enqueue_task(db, &task)
        .await
        .map(|id| id.is_some())
        .map_err(|_| Rerun::Database)
}

/// The steps after the inbox insert for inbox row `inbox_id`, run again by the retry from Twilio's
/// copy of the body, in the caller's transaction (TXT-012, CON-008, CON-018).
///
/// `reach` other than [`Reach::All`] stops after the opt-out and HELP steps. Nothing here stores or
/// logs the body; no alert is raised (the route's own stays the record).
///
/// Every step is safe to run twice:
///
/// - The sender's lookup and stored contact are keyed by the phone, and reads only add audit rows.
/// - An opt-out that was already taken writes nothing more.
/// - The HELP reply, the business's automatic reply, the emergency alert and the safety call are
///   each keyed by the inbox row, so none goes out twice.
/// - The new-request count and the homeowner's step share one savepoint, so a step that failed
///   leaves no count behind (SEC-014). A retry never adds to the all-numbers count (SEC-015).
#[allow(
    dead_code,
    reason = "only inbound_retry calls it; the test crates that compile this file by #[path] do not"
)]
pub(crate) async fn rerun(
    ctx: &Ctx<'_>,
    db: &mut PgConnection,
    fields: &Fields<'_>,
    (inbox_id, now, reach, media): (Uuid, Timestamp, Reach, &Media),
) -> Rerun {
    let at = (inbox_id, now, now);
    match handle(ctx, db, (fields, media), at, reach).await {
        Err(Halt::Ends(STOPPED)) => Rerun::Stopped,
        Ok(_) | Err(Halt::Ends(_)) => Rerun::Done,
        Err(Halt::Failed(step, error)) => Rerun::Failed(step, error, true),
        Err(Halt::Settled(step, error)) => Rerun::Failed(step, error, false),
        Err(Halt::Database) => Rerun::Database,
    }
}

/// Raises the alert for a text stopped by a module error (TXT-012).
///
/// After the repeat check (`Halt::Failed`) such a text is answered 200, so Twilio never resends it,
/// and its body is not kept. One High [`FAILED_ALERT`] about its inbox row, with one system audit
/// row (subject the alert, field the failed step's code name), lets the owner see it and ask the
/// sender to write again. Both commit in the delivery's transaction; a resend stops at the repeat
/// check and raises none. Neither holds a body, phone, address or error text (PRIV-016, PRIV-028).
/// A write that fails is `Halt::Database`: the delivery rolls back and Twilio resends, so no
/// failure is left unseen.
async fn failure_alert(db: &mut PgConnection, inbox_id: Uuid, step: &'static str) -> Step<()> {
    let alert = NewAlert {
        kind: FAILED_ALERT,
        severity: Severity::High,
        subject: Some(("messaging.inbox", inbox_id)),
    };
    let id = raise_alert(db, &alert).await.map_err(|_| Halt::Database)?;
    let entry = AuditEntry {
        actor: Actor::System,
        action: FAILED_ALERT,
        subject_kind: "ops.alert",
        subject_id: id,
        change: Change::Field(step),
    };
    audit(db, &entry).await.map_err(|_| Halt::Database)?;
    Ok(())
}

/// The steps after the repeat check for inbox row `inbox_id`, in this order:
///
/// 1. The stored safety-call and Spanish switches are read for this message ([`switched`]).
/// 2. The sender is looked up by a digest of the number: a linked business phone, else a homeowner
///    ([`sender`]). A staff phone that waits for the owner's approval counts as an unknown number.
/// 3. The opt-out verdict is taken on the raw body. Only the verdict goes on from here.
/// 4. The body is read with contact details removed ([`read`]). A homeowner's own name and the names
///    they gave before are removed too.
/// 5. An opt-out, or HELP, is handled and ends the text ([`screen`]).
/// 6. A business's text goes to no homeowner path. `LINK` and 4 digits goes only to `calls` and is
///    never answered; any other may get the one automatic reply and joins the business's help
///    request ([`auto_reply`]).
/// 7. A homeowner's emergency text while texting is paused raises the critical alert, turns the
///    site's banner on and asks for the owner's follow-up ([`paused_emergency`]).
/// 8. Everything else goes to the homeowner's request, or opens one ([`intake`]).
///
/// The raw body leaves this file only inside a `SecretString`, for the answer to the
/// name-and-address question. A picture text keeps only Twilio's IDs for its photos ([`media`]): the
/// fetch runs in its own task, so no outside call is made while this transaction is open.
///
/// An answer that reads as an address is not screened for 911 words,
/// unless it states an age under 18.
///
/// `reach` stops a retry after step 5. `now` is business time, and `real` the instant the
/// new-request limit counts at (SEC-014).
pub(super) async fn handle(
    ctx: &Ctx<'_>,
    db: &mut PgConnection,
    (fields, media): (&Fields<'_>, &Media),
    (inbox_id, now, real): (Uuid, Timestamp, Timestamp),
    reach: Reach,
) -> Step<After> {
    let (from, to) = match (fields.from, fields.to) {
        (Some(from), Some(to)) => (from, to),
        _ => return Err(Halt::Ends("no_number")),
    };
    let h = &switched(ctx, db).await?;
    let (contact, relation) = sender(db, h.vault, from).await?;
    let raw_opt_out = detect_opt_out(fields.body);
    let (read, unread) = read(h, db, fields.body, (contact, relation)).await?;
    let answer = address_answer(db, (contact, relation), (fields.body, read.text.as_str())).await?;
    let words = answer_words(read.text.as_str(), answer);
    let emergency = matches!(check(words, answer), Check::Match(_));
    let msg = InboundText {
        inbox_id,
        contact,
        relation,
        phone: from,
        text: words,
        provider: fields.provider,
        emergency,
    };
    let resubscribed = screen(h, db, (&msg, raw_opt_out), (to, now)).await?;
    if reach == Reach::Screen || (reach == Reach::Night && !emergency) {
        return Err(Halt::Ends(STOPPED));
    }
    if relation == Relation::Business {
        if let Some(pin) = link_pin(words) {
            return link(h, db, (contact, from), pin, now)
                .await
                .map(|()| After::Nothing);
        }
        return auto_reply(h, db, (&msg, &read.text), now)
            .await
            .map(|()| After::Nothing);
    }
    paused_emergency(h, db, &msg, (to, now), false).await?;
    if let Some(error) = unread {
        return Err(Halt::Failed("vault", error));
    }
    let text = (&msg, &read, fields.body, media);
    intake(h, db, text, (resubscribed, now, real)).await
}

/// `ctx` with `safety_call_on` read from the stored owner-portal switch
/// (`calls::api::safety_switch`) for each message, so the consent text carries CALL-022's call
/// sentence and a 911-list message during a suspension asks for the safety call from the moment the
/// switch is on and never before. TXT-039, TXT-043: `spanish_conversations_on` is read the same way
/// from `messaging::api::spanish_switch`, so a change is honoured from the next text; the retry
/// runs this through [`rerun`] too. A failed read is `Halt::Database`: the delivery rolls back and
/// Twilio sends it again (CALL-019, CALL-022, CON-031, TXT-024).
pub(super) async fn switched<'a>(ctx: &Ctx<'a>, db: &mut PgConnection) -> Step<Ctx<'a>> {
    let on = safety_switch(db).await.map_err(|_| Halt::Database)?.is_on();
    let spanish = spanish_switch(db).await.map_err(|_| Halt::Database)?;
    Ok(Ctx {
        id_secret: ctx.id_secret,
        vault: ctx.vault,
        intake: IntakeSettings {
            safety_call_on: on,
            spanish_conversations_on: spanish.is_on(),
        },
    })
}

/// The scrubbed words every step after the read gets (INT-027, PRIV-001): for her answer
/// to the name-and-address question only [`REMOVED`], since the scrubber keeps a first name it
/// has not seen yet; her raw text reaches `take_name_address` alone.
#[must_use]
pub fn answer_words(scrubbed: &str, address_answer: bool) -> &str {
    if address_answer { REMOVED } else { scrubbed }
}

/// Whether a homeowner's text (a [`Said`]) answers her open name-and-address question, so no
/// 911-list screen reads it (INT-002, INT-027, INT-038).
pub(super) async fn address_answer(
    db: &mut PgConnection,
    from: (Uuid, Relation),
    t: Said<'_>,
) -> Step<bool> {
    if from.1 != Relation::OpenRequest || !hides_as_address(t.0, t.1) {
        return Ok(false);
    }
    name_address_open(db, from.0).await.map_err(intake_halt)
}

/// Asks for the paused line's 911 follow-up in `safety_language`'s language (TXT-023, INT-004).
async fn paused_follow_up(
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    now: Timestamp,
) -> Step<()> {
    let stored = open_request_language(db, msg.contact)
        .await
        .map_err(intake_halt)?;
    let language = safety_language(msg.text, None, stored);
    let template = match check(msg.text, false) {
        Check::Match(hazard) => hazard.template(),
        Check::BeepQuestion | Check::Clear => SAFETY_TEMPLATE,
    };
    let text = (template, language);
    queue_paused_safety(db, (msg.contact, msg.inbox_id), text, now)
        .await
        .map_err(mode_halt)
}

/// A homeowner's emergency text while her line is paused (switched off, suspended, restored and
/// waiting for the owner, or the `ops` `texting` or `all` pause on, which `send_on_line` also
/// obeys; the line's number is the `To` she texted, so a `To` that is no +1 number counts as
/// paused). Once per inbox message (`raise_emergency`'s claim; a resent delivery does nothing
/// more): the critical alert (none for an `opted_out` number, whose alert is optout's), the banner
/// on, the INT-004 email or call-list follow-up, and intake's safety call only when the plan keeps
/// it. An open line or no 911-list match changes nothing here (TXT-021 to TXT-024, INT-004,
/// WEB-007, CALL-019).
pub(super) async fn paused_emergency(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    (to, now): (&str, Timestamp),
    opted_out: bool,
) -> Step<()> {
    if !msg.emergency || msg.relation == Relation::Business {
        return Ok(());
    }
    let mut line = load_lines(db, (SendingNumber::parse(to).ok(), None))
        .await
        .map_err(mode_halt)?
        .homeowner;
    line.texting_on &= !owner_paused(db).await?;
    let facts = EmergencyFacts {
        matched: true,
        call_trigger: safety_call_trigger(msg.text),
        arrived_at: now,
        has_email: false,
        opted_out,
        safety_switch_on: h.intake.safety_call_on,
    };
    let Some(plan) = emergency_plan(&line, &facts) else {
        return Ok(());
    };
    let pair = (msg.contact, msg.inbox_id);
    let Some(raised) = raise_emergency(db, (&plan, &line), pair)
        .await
        .map_err(ops_halt)?
    else {
        return Ok(());
    };
    if plan.banner_on {
        let cause = BannerBy::System("messaging.inbox", msg.inbox_id);
        show_banner(db, cause, now).await.map_err(ops_halt)?;
    }
    paused_follow_up(db, msg, now).await?;
    let Some(alert) = raised.alert else {
        return Ok(());
    };
    let ask = SafetyCallAsk {
        contact: msg.contact,
        message: msg.inbox_id,
        arrived_at: now,
        alert,
    };
    enqueue_safety_call(db, msg.text, ask, raised.voice_call)
        .await
        .map(|_| ())
        .map_err(intake_halt)
}

/// Whether the owner's `ops` `texting` or `all` pause is on (OPS-003, TXT-021), which closes every
/// line as `send_on_line` does.
async fn owner_paused(db: &mut PgConnection) -> Step<bool> {
    for switch in [Switch::Texting, Switch::All] {
        if is_paused(db, switch).await.map_err(ops_halt)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Hands a homeowner's scrubbed text, and her raw text for the name-and-address answer only, to
/// `intake::api::receive_raw_reply` (TXT-031, INT-019, INT-027).
/// With an open request, a LIST text gets its quoted businesses' public names read now
/// ([`list_names`]); with none, SEC-014's new-request limit is counted first ([`admitted`]),
/// except for a START that just took her number off the opt-out list (`resubscribed`, CON-015)
/// and a 911-list text, which is never refused or counted here, so the INT-002 safety text always
/// runs; a 911-list text that opened her first request is counted toward the all-numbers limit
/// only after the delivery commits ([`count_emergency`], SEC-015) (INT-002, INT-003).
/// The count and `receive_raw_reply` share one
/// savepoint, rolled back on a module error, so a text that fails here and is retried is counted
/// once (SEC-014).
pub(super) async fn intake(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    text: (&InboundText<'_>, &Read, &str, &Media),
    at: (bool, Timestamp, Timestamp),
) -> Step<After> {
    let mut savepoint = db.begin().await.map_err(database_failure(Halt::Database))?;
    let done = intake_steps(h, &mut savepoint, text, at).await;
    match done {
        Err(Halt::Failed(..) | Halt::Settled(..)) => savepoint
            .rollback()
            .await
            .map_err(database_failure(Halt::Database))?,
        Err(Halt::Database) => {}
        Ok(_) | Err(Halt::Ends(_)) => savepoint
            .commit()
            .await
            .map_err(database_failure(Halt::Database))?,
    }
    done
}
