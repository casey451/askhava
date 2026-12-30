//! Dispatches intake turns, media messages and help requests.
//! Requirements: AI-002, AI-003, AI-020, CON-001, CON-008, CON-009, CON-010, CON-013, CON-015, CON-016, CON-018, CON-028, CON-029, CON-030, CON-034, CON-035, INT-002, INT-026, INT-027, INT-038, INT-044, OPS-036, PICK-030, PICK-041, PRIV-026, SEC-014, SEC-015, SEC-032, SEC-041, TXT-031.

use super::*;

/// The read of her open request, the count and `receive_raw_reply`, inside [`intake`]'s savepoint.
/// A provider START (`OptOutType=START`) with an open request restarts it with the consent text
/// and ends (CON-001, CON-015): decided from the keyword, not only from `resubscribed`, so a
/// retry of a START whose lift already committed is still never heard as an answer.
/// A 911-list text with no open request before, not a resubscribing START, that opened one is
/// [`After::CountEmergency`] (SEC-015).
pub(super) async fn intake_steps(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (msg, read, body, media): (&InboundText<'_>, &Read, &str, &Media),
    (resubscribed, now, real): (bool, Timestamp, Timestamp),
) -> Step<After> {
    let inbound = Inbound {
        words: msg.text,
        opt_out: read.flags.opt_out,
        help: read.flags.help,
        emergency: msg.emergency,
        ai_spanish: None,
    };
    let reply = TextIn {
        inbox_id: msg.inbox_id,
        contact: msg.contact,
        inbound,
        received_at: now,
    };
    if resubscribed || msg.provider == ProviderKeyword::Start {
        let start = on_start(db, h.id_secret, &reply, h.intake).await;
        if start.map_err(intake_halt)? != StartResult::NoRequest {
            return Err(Halt::Ends("start_handled"));
        }
    }
    let open = open_request_jobs(db, msg.contact)
        .await
        .map_err(intake_halt)?;
    let names = match &open {
        Some(jobs) if list_ask(msg.text).is_some() => list_names(db, jobs).await?,
        Some(_) => Vec::new(),
        None if resubscribed || msg.emergency => Vec::new(),
        None => {
            admitted(db, msg.contact, real).await?;
            Vec::new()
        }
    };
    let raw = SecretString::from(body.to_owned());
    let raw = RawReply {
        raw: &raw,
        vault: h.vault,
    };
    let picture = (msg, media, now);
    let heard = (&reply, raw, names.as_slice());
    let replied = picture_reply(h, db, heard, (picture, open.is_some())).await?;
    let first = open.is_none() && msg.emergency && !resubscribed;
    Ok(if first && opened(&replied) {
        After::CountEmergency(real)
    } else {
        After::Nothing
    })
}

/// `receive_raw_reply` with a picture text's marker before it (an open request) or after it (a
/// request the text opened), and its `intake.picture_text` task queued after it.
async fn picture_reply(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (reply, raw, names): (&TextIn<'_>, RawReply<'_>, &[(Uuid, String)]),
    (picture, was_open): ((&InboundText<'_>, &Media, Timestamp), bool),
) -> Step<Reply> {
    if was_open {
        mark_picture(db, picture).await?;
    }
    let replied = receive_raw_reply(db, h.id_secret, (reply, raw), (h.intake, names))
        .await
        .map_err(intake_halt)?;
    if !was_open {
        mark_picture(db, picture).await?;
    }
    queue_followups(db, picture, was_open, &replied).await?;
    Ok(replied)
}

/// A homeowner picture text's Twilio SIDs, from the delivery or a retry payload (INT-044, SEC-041).
#[derive(Default)]
pub(crate) struct Media {
    /// The delivery's `MessageSid`.
    pub(super) message: String,
    /// The media SIDs kept, at most `intake::api::MAX_PICTURES`.
    pub(super) sids: Vec<String>,
}

/// The `/2010-04-01/Accounts/` prefix of every media URL taken: Twilio's API host only (SEC-041).
const TWILIO_MEDIA: &str = "https://api.twilio.com/2010-04-01/Accounts/";

/// The first `NumMedia` `MediaUrl<n>` of a delivery, at most `MAX_PICTURES`, each kept as its media
/// SID only when the URL is exactly a Twilio media URL of this message ([`media_sid`]); any other
/// URL is refused here and never fetched. No URL is kept (INT-044, SEC-041).
pub(super) fn media(hook: &VerifiedWebhook) -> Media {
    let message = field(hook, "MessageSid").unwrap_or_default();
    if !(is_sid(message, "MM") || is_sid(message, "SM")) {
        return Media::default();
    }
    let count = field(hook, "NumMedia").and_then(|n| n.trim().parse::<usize>().ok());
    let sids = (0..count.unwrap_or(0).min(MAX_PICTURES))
        .filter_map(|n| field(hook, &format!("MediaUrl{n}")))
        .filter_map(|url| media_sid(url, message))
        .collect();
    Media {
        message: message.to_owned(),
        sids,
    }
}

/// The media SID of `url` when it is `https://api.twilio.com/2010-04-01/Accounts/{AC}/Messages/
/// {message}/Media/{ME}` and nothing else (SEC-041, SEC-032).
fn media_sid(url: &str, message: &str) -> Option<String> {
    let rest = url.strip_prefix(TWILIO_MEDIA)?;
    let (account, rest) = rest.split_once("/Messages/")?;
    let (sent, sid) = rest.split_once("/Media/")?;
    (is_sid(account, "AC") && sent == message && is_sid(sid, "ME")).then(|| sid.to_owned())
}

/// Whether `sid` is a Twilio SID: `prefix` and 32 hex digits.
pub(super) fn is_sid(sid: &str, prefix: &str) -> bool {
    sid.len() == 34 && sid.starts_with(prefix) && sid.bytes().skip(2).all(|b| b.is_ascii_hexdigit())
}

/// A homeowner's text as `(raw, scrubbed)` for `address_answer` (INT-002, INT-027, INT-038):
/// it hides as her name-and-address answer only when `hides_as_address` holds (it reads
/// as an address and states no age under 18), and then later steps get only [`REMOVED`]; a stated
/// age keeps her words for the INT-038 stop.
pub(super) type Said<'a> = (&'a str, &'a str);

/// INT-044: marks a homeowner picture text in her open request
/// (`intake::api::note_picture_text`), in the delivery's transaction, so its body never moves
/// steps 9 and 10 on; nothing for a text with no media taken.
async fn mark_picture(
    db: &mut PgConnection,
    (msg, media, now): (&InboundText<'_>, &Media, Timestamp),
) -> Step<()> {
    if media.sids.is_empty() {
        return Ok(());
    }
    let marked = note_picture_text(db, msg.contact, msg.inbox_id, now).await;
    marked.map(|_| ()).map_err(intake_halt)
}

/// INT-044: queues the one `intake.picture_text` task of a homeowner picture text
/// in the delivery's transaction (payload: the inbox ID and the Twilio SIDs only); the fetch and
/// the provider delete run in that task, never here.
pub(super) async fn queue_picture(
    db: &mut PgConnection,
    (msg, media, now): (&InboundText<'_>, &Media, Timestamp),
) -> Step<()> {
    if media.sids.is_empty() {
        return Ok(());
    }
    let sids: Vec<&str> = media.sids.iter().map(String::as_str).collect();
    let queued = queue_picture_text(db, msg.inbox_id, (&media.message, &sids), now).await;
    queued.map(|_| ()).map_err(intake_halt)
}

/// Whether `receive_raw_reply` handled the text in a request.
pub(super) fn opened(replied: &Reply) -> bool {
    matches!(
        replied,
        Reply::Handled(Handled {
            conversation: Some(_),
            ..
        })
    )
}

/// The new-request limit for a homeowner with no open request, keyed by her vault contact (no IP:
/// Twilio posts the text), counted on the delivery's transaction as its last step before
/// `receive_raw_reply`, so a rolled-back delivery counts nothing and nothing waits on the network
/// while the shared hourly row is held. A refused text ends here (200, its inbox row kept, so
/// Twilio's resend is a repeat): it opens nothing and is answered by nothing; its alert (one per
/// window, no body or phone) is `intake`'s. A counter or alert error is a database error, so the
/// delivery rolls back and Twilio resends it. `now` is the route's `real_now()` (a test-control
/// advance never opens a new window; a worker rerun passes its `now()`) (SEC-014, SEC-015).
pub(super) async fn admitted(db: &mut PgConnection, contact: Uuid, now: Timestamp) -> Step<()> {
    match admit_new_request(&mut *db, (contact, None), now).await {
        Ok(Admission::Admitted) => Ok(()),
        Ok(Admission::Refused(_)) => Err(Halt::Ends("limited")),
        Err(LimitError::Counter | LimitError::Alert) => Err(Halt::Database),
    }
}

/// The public names, read now through `businesses::api::public_names`, of every business that
/// quoted one of `jobs`, for the LIST reply; a business with no usable name is left out, so
/// `receive_raw_reply` keeps its own wording for one it can't name (TXT-031, PICK-041).
pub(super) async fn list_names(db: &mut PgConnection, jobs: &[Uuid]) -> Step<Vec<(Uuid, String)>> {
    if jobs.is_empty() {
        return Ok(Vec::new());
    }
    // LIST needs the names across the request, without reloading the
    // full price breakdown for each job. The quotes reader keeps the
    // same ordered set of businesses even when a quote was withdrawn.
    let quoted = confirmed_businesses(db, jobs).await.map_err(quotes_halt)?;
    public_names(db, &quoted).await.map_err(businesses_halt)
}

/// The opt-out check, then the HELP reply (CON-008, CON-013, CON-016, CON-018): an opt-out ends
/// the text; a listed number's text ends with no HELP reply; a
/// HELP text ends after its reply. `to` is the Laftly number Twilio delivered to; the HELP
/// settings are built from it only for a HELP, INFO or AYUDA text (`keyword`), so a bad `To`
/// never stops any other text. A text that carries on answers whether it was the
/// provider's START that just took the number off the list (`Outcome::Resubscribed`).
/// `raw_opt_out` is the opt-out verdict on her text before the scrub, the only thing of the raw
/// text passed on (`messaging::api::on_received_read`), so a hidden character the scrub drops or
/// her address answer never hides a revocation (CON-010, CON-035).
pub(super) async fn screen(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    (msg, raw_opt_out): (&InboundText<'_>, Option<Detected>),
    (to, now): (&str, Timestamp),
) -> Step<bool> {
    let keys = (h.id_secret, h.vault);
    let outcome = on_received_read(db, keys, (msg, raw_opt_out), now)
        .await
        .map_err(outbox_halt)?;
    let listed = match outcome {
        Outcome::OptedOut { email, .. } => {
            if msg.relation == Relation::Business {
                phone_stopped(db, msg.contact, msg.inbox_id, now)
                    .await
                    .map_err(|e| settled(consent_halt(e)))?;
            } else {
                homeowner_opted_out(db, (h.vault, msg), (email, raw_opt_out), now)
                    .await
                    .map_err(settled)?;
            }
            paused_emergency(h, db, msg, (to, now), true)
                .await
                .map_err(settled)?;
            return Err(Halt::Ends("opted_out"));
        }
        Outcome::Suppressed { .. } => {
            paused_emergency(h, db, msg, (to, now), true)
                .await
                .map_err(settled)?;
            if msg.relation != Relation::Business && keyword(msg.text).is_none() {
                wrote_again(h, db, msg, now).await?;
            }
            true
        }
        Outcome::Resubscribed | Outcome::Open => false,
    };
    help(h, db, msg, (to, listed, now)).await?;
    Ok(outcome == Outcome::Resubscribed)
}

/// A listed homeowner's text that is not HELP (CON-016, CON-013, PICK-030):
/// the wrote-again follow-up (an email or the digest, never a text) is queued for every such text;
/// one with no provider keyword and no 911-list match (the paused-emergency path is the caller's)
/// that reads as "<number> YES" also goes to `intake::api::answer_opted_out_pick`, which may store
/// a pick with channel `page` and queues no text. A module error is `Halt::Settled`;
/// the delivery then ends as `suppressed`.
async fn wrote_again(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    now: Timestamp,
) -> Step<()> {
    let language = match wanted_language(msg.text, None) {
        Language::Es if h.intake.spanish_conversations_on => Language::Es,
        _ => Language::En,
    };
    let her = (msg.inbox_id, msg.contact, language);
    queue_optout_followup(db, her, FollowUp::WroteAgain, now)
        .await
        .map_err(|e| settled(outbox_halt(e)))?;
    let plain = msg.provider == ProviderKeyword::None && !msg.emergency;
    if plain && read_text_pick(msg.text).is_some() {
        answer_opted_out_pick(db, msg.contact, msg.text, now)
            .await
            .map_err(|e| settled(intake_halt(e)))?;
    }
    Ok(())
}

/// A homeowner's opt-out (CON-028, CON-029, CON-030), in the delivery's
/// transaction: with `email` (texting off, suspended or paused, so no text confirmed it) one
/// confirmation follow-up task, in Spanish for a Spanish opt-out (CON-009, read from the raw
/// verdict `raw_opt_out` first); then
/// `intake::api::on_opt_out`, which pauses her live jobs on a sole CANCEL (withdrawing a waiting
/// pick) and queues `intake.opted_out_live_job` for the handler, when this text is the one
/// that listed her (`messaging::api::listed_by`); a text from a number listed earlier (a repeat
/// STOP, or after a portal or safety-call opt-out) goes to `pause_on_repeat_cancel`, which still
/// pauses on a sole CANCEL but queues no second "still open" email (CON-028, CON-029).
async fn homeowner_opted_out(
    db: &mut PgConnection,
    (vault, msg): (&Vault, &InboundText<'_>),
    (email, raw_opt_out): (bool, Option<Detected>),
    now: Timestamp,
) -> Step<()> {
    if email {
        let detected = raw_opt_out.or_else(|| detect_opt_out(msg.text));
        let spanish = detected.is_some_and(Detected::spanish);
        let language = if spanish { Language::Es } else { Language::En };
        let her = (msg.inbox_id, msg.contact, language);
        queue_optout_followup(db, her, FollowUp::Confirmation, now)
            .await
            .map_err(outbox_halt)?;
    }
    let first = listed_by(db, vault, msg.phone, msg.inbox_id)
        .await
        .map_err(outbox_halt)?;
    let inbound = Inbound {
        words: msg.text,
        opt_out: true,
        help: false,
        emergency: msg.emergency,
        ai_spanish: None,
    };
    let opt_out = TextIn {
        inbox_id: msg.inbox_id,
        contact: msg.contact,
        inbound,
        received_at: now,
    };
    if first {
        on_opt_out(db, &opt_out).await.map_err(intake_halt)?;
    } else {
        pause_on_repeat_cancel(db, &opt_out)
            .await
            .map_err(intake_halt)?;
    }
    Ok(())
}

/// The HELP reply (CON-018) and the listed number's end (CON-016); a module error for a
/// listed sender is `Halt::Settled`, never retried. A homeowner's answered HELP also has
/// its time recorded by `intake::api::note_help`, so her next message is checked against CON-034
/// first; a bare HELP opens no help request and tells the owner nothing (OPS-036).
pub(super) async fn help(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    msg: &InboundText<'_>,
    (to, listed, now): (&str, bool, Timestamp),
) -> Step<()> {
    let keep = |e: Halt| if listed { settled(e) } else { e };
    let replied = if keyword(msg.text).is_some() {
        let help = HelpSettings::new(HELP_TIMES, None, (None, to))
            .map_err(|e| keep(Halt::Failed("help_settings", variant(&e))))?;
        reply_to_help(db, h.id_secret, msg, &help)
            .await
            .map_err(|e| keep(outbox_halt(e)))?
    } else {
        None
    };
    if replied.is_some() && msg.relation != Relation::Business {
        note_help(db, msg.contact, now)
            .await
            .map_err(|e| keep(intake_halt(e)))?;
    }
    match (replied, listed) {
        (Some(_), _) => Err(Halt::Ends("help")),
        (None, true) => Err(Halt::Ends("suppressed")),
        (None, false) => Ok(()),
    }
}

/// A module error for a listed sender: alerted, not retried.
fn settled(e: Halt) -> Halt {
    match e {
        Halt::Failed(step, error) => Halt::Settled(step, error),
        other => other,
    }
}

/// The reader over the raw text: the sole-word flags and the scrubbed words (PRIV-026, AI-002).
/// A homeowner's text is scrubbed with her vault name and the names she stated in earlier texts,
/// inside this delivery's transaction, so a resent delivery is read and audited again (AI-003,
/// AI-020); a business phone's text with an empty context. The emergency flag is
/// `intake`'s own screen of the scrubbed words (INT-002, INT-026).
///
/// A vault database or audit failure is `Halt::Database` (500, the delivery rolls back and Twilio
/// resends). Any other vault error (a value that will not open, a contact not found) falls back to
/// the empty-context read, so an opt-out or HELP still runs (CON-008, CON-018), and returns the
/// error's variant name so the text stops before `intake` and the AI (AI-003).
pub(super) async fn read(
    h: &Ctx<'_>,
    db: &mut PgConnection,
    raw: &str,
    (contact, relation): (Uuid, Relation),
) -> Step<(Read, Option<String>)> {
    let opt_out: Vec<&str> = PROVIDER_OPT_OUT_WORDS
        .iter()
        .chain(&APP_OPT_OUT_WORDS)
        .copied()
        .collect();
    let words = InboundWords {
        emergency: &[],
        opt_out: &opt_out,
        help: &HELP_WORDS,
        start: &RESUBSCRIBE_WORDS,
    };
    if relation == Relation::Business {
        return Ok((plain_read(raw, &words), None));
    }
    match read_inbound_for(db, h.vault, contact, raw, &words).await {
        Ok(read) => Ok((read, None)),
        Err(e @ (VaultError::Database | VaultError::Audit)) => Err(vault_halt(e)),
        Err(e) => Ok((plain_read(raw, &words), Some(variant(&e)))),
    }
}

/// `raw` read with an empty context: no vault name, no stated names (PRIV-026).
fn plain_read(raw: &str, words: &InboundWords<'_>) -> Read {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    read_inbound(raw, words, &known, &mut NameMemory::default())
}
