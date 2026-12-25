//! The dispatcher of a homeowner's inbound text inside an open request (D-999, D-1199 (4), T241).
//!
//! `server`'s inbound-text route calls [`receive_raw_reply`] (as [`receive_reply`]) last, after
//! `messaging` recorded the text once (TXT-012), the reader scrubbed it, the opt-out check let it
//! through (CON-008) and the HELP reply was queued (CON-018). In an open request a text that is
//! only LIST or LISTA, optionally with a request number, gets `answer_list`'s lines (TXT-031); any
//! other reply first restarts each Intake job's 72-hour no-reply wait at the reply (`hear`,
//! INT-019, D-807). A clear text (no 911-list match, INT-002) then goes to `answer_close`
//! (JOB-019 to JOB-023, D-4051, D-4064): a CLOSE or CERRAR text, a cancel-intent message or a lone
//! open number answering "Close which?" that closes jobs or asks which ends the reply as
//! [`Reply::Closed`]; a mere mention adds the JOB-023 line and goes on. A clear "<number> YES"
//! from her phone (an inbox row whose carrier-recorded sender is her contact, D-6342; web chat
//! never) with a live job picks (`text_pick_reply`, [`Reply::Picked`], PICK-015, D-4727). Everything else goes to `receive_text` as before, so
//! consent and the 911 screen keep their own paths; a text that is not clear never reaches
//! `answer_close` or a pick. The INT-032 "That's 2 jobs" wiring stays D-999's open
//! gap. Before all of that, a check-in answer on one of her Connected jobs goes to
//! `check_in_replies` in the same transaction (JOB-015, D-1840).
//!
//! The name and address (INT-027, INT-002, D-146, D-165, D-3703): [`receive_raw_reply`], the
//! route's entry, also holds the raw text and the vault. While her request's name-and-address
//! question is open (`conversation::name_address_open`), a reply that is not LIST or a CLOSE
//! goes to `take_name_address` with the raw text, never the scrubbed words, the AI or a log; it
//! is screened with `Asked::NameAndAddress` only when [`reads_as_address`] holds (a name and a
//! house number with no 911-list words around the street, D-3705), else as any reply, so a
//! hazard keeps the 911 path; a SAFE is never her answer. Any other reply in an open request that
//! moved on (no 911 text or alarm question opened) and is no close goes last to
//! `order_dispatch::reply_step`, which walks INT-043's order (the ZIP, the trade check, step 11);
//! a first text goes to `order_dispatch::first_text`, which asks the ZIP after the consent text
//! (CON-031, D-4360).
//!
//! The under-18 stop (INT-038, INT-002, D-4064, D-4142): a clear text stating an age under 18 in
//! an open request is stopped (`conversation::stop_if_under_18`) before the close and
//! name-and-address steps; a text that is not clear, or a first text, is stopped after its screen,
//! so a 911 text goes first. Under 13 the stop also clears her vault contact's name and address.
//!
//! After HELP (CON-034, CON-018, OPS-036, INT-002, D-3753, D-4293, D-4344): in an open request a
//! clear reply that no command parser takes (LIST, CLOSE or CERRAR with or without a number, a
//! lone number or ALL, `<n> YES`), states no age under 18 and is no raw answer to her open
//! name-and-address question (D-4346) is checked by `after_help`. Within 24 hours of an auto-answer it opens or joins her
//! help request (`help_follow_up`, one notification); else, within 24 hours of her HELP, a
//! plain-word question (`messaging::api::help_question`, never AI) gets its auto-answer, queued
//! under its own template ID with one `help.auto_answered` audit row (the digest line) and no
//! help request, and any other message opens or joins the help request. A 911-list match keeps
//! today's path, so the safety text goes first.

use jiff::Timestamp;
use laftly_core::api::{IdSecret, brand};
use laftly_jobs::api::quote_token::live_or_issue;
use laftly_jobs::api::{current, job_number};
use laftly_messaging::api::{
    AUTO_ANSWERED_ACTION, CLOSE_ANSWER, COST_ANSWER, HelpAsked, HelpQuestion, JobStanding,
    Language, answered_within, help_question, person_answer, quotes_answer, render,
};
use laftly_ops::api::{Actor, AuditEntry, Change, HelpOpened, audit};
use laftly_picks::api::TextPickDone;
use laftly_picks::api::rules::read_text_pick;
use laftly_privacy::api::{CommonWords, Known, NameMemory, ScrubbedText, Vault, scrub};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::check_in_replies::check_in_reply;
use crate::closing::{Closing, answer_close};
use crate::conversation::{
    Taken, ask_name_address, hear, name_address_open, stop_if_under_18, take_name_address,
};
use crate::emergency::{Check, check, is_safe_reply, names_a_street, names_door_injury};
use crate::handlers::{PageReply, answer_list, help_answered, help_follow_up, list_ask};
use crate::models::{self, IntakeError};
use crate::order_dispatch::{first_text, reply_step, show_card_step};
use crate::routing::{Sink, ToOutbox, ToPage};
use crate::rules::{
    AgeStop, CloseReading, Settings, Then, age_stop, close_reading, language_from_code,
    split_address_for_screen, split_name_address,
};
use crate::safe_again::{after_reply, open_hold};
use crate::service::{
    Asked, Handled, Queued, Screened, TextIn, consent_on_first_reply, receive_answer,
};
use crate::text_pick_reply::text_pick_reply;

/// What [`receive_reply`] did with one inbound text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// A LIST or LISTA text in an open request: the list or which-request texts queued (TXT-031).
    Listed(Vec<Queued>),
    /// Any other text: `receive_text`'s result, after the wait restarted in an open request.
    Handled(Handled),
    /// A check-in answer on this Connected job (JOB-015, JOB-016, D-1840).
    CheckedIn(Uuid),
    /// The answer to her open name-and-address question (INT-027, D-3703): what
    /// `take_name_address` did, and the screen's result, whose texts end with the one ask again
    /// on [`Taken::Again`].
    NameAddress(Taken, Handled),
    /// A CLOSE text, a cancel-intent message or a "Close which?" answer in an open request:
    /// `answer_close` handled a close command or asked "Close which?" (JOB-019 to JOB-022,
    /// D-4051). A command whose selected jobs already ended queues no confirmation.
    Closed(Closing, Option<Queued>),
    /// A clear text in an open request stating an age under 18 (INT-038, D-4142): the request
    /// closed with this INT-038 text, or with none when the consent guard refused it (D-5982),
    /// and under 13 its data and her vault contact's name and address are gone either way. A
    /// stop after a 911-list match or on a first text is a [`Reply::Handled`] whose texts end
    /// with the INT-038 text when it was queued.
    UnderAge(AgeStop, Option<Queued>),
    /// A plain-word question within 24 hours of her HELP (CON-034, D-4344): its auto-answer,
    /// with no help request and no notification.
    HelpAnswered(Queued),
    /// Any other clear, non-command message after HELP, or any one within 24 hours of an
    /// auto-answer: her help request opened or joined (OPS-036, CON-034).
    HelpRequest(HelpOpened),
    /// A "<number> YES" from her own phone in an open request (PICK-015, PICK-031, TERMS-016,
    /// D-4727): `picks::api::text_pick`'s texts and the pick, if any (one terms acceptance).
    Picked(TextPickDone),
}

/// The raw text of a reply and the vault its name-and-address answer is written to (INT-027,
/// D-146). No `Debug`: it holds the raw text.
#[derive(Clone, Copy)]
pub struct RawReply<'a> {
    /// The raw text as it came in, read only by `take_name_address`.
    pub raw: &'a SecretString,
    /// The contact vault.
    pub vault: &'a Vault,
}

/// Handles one inbound homeowner text that `messaging` let through (TXT-031, INT-019, D-999,
/// D-1197, D-1199 (4), JOB-015, D-1840), in one transaction. A check-in answer (DONE, NO,
/// PROBLEM and the rest) on one of her Connected jobs with a check-in due, whether or not a
/// request is open, gives [`Reply::CheckedIn`]: a PROBLEM's scrubbed words are stored before the
/// answer is applied. Otherwise, with an open request: LIST or LISTA (alone or with
/// one request number) answered from a job holding a shown quote gives [`Reply::Listed`], `names`
/// being the businesses' public names; a LIST with no quoted job or whose list `quotes` cannot
/// build (`IntakeError::Quotes`, e.g. a name missing from `names`, D-1310), or any other text
/// that is not an opt-out or a HELP keyword, is heard (each Intake job's no-reply wait restarts
/// at `msg.received_at`) and then handled by `receive_text`. Without one, `receive_text` alone
/// (the consent text first, CON-001).
///
/// # Errors
///
/// As `answer_list` (but `IntakeError::Quotes`), `hear` and `receive_text`; nothing is kept on
/// an error.
pub async fn receive_reply(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (settings, names): (Settings, &[(Uuid, String)]),
) -> Result<Reply, IntakeError> {
    reply_in(db, secret, (msg, None), (settings, names)).await
}

/// As [`receive_reply`], with the raw text and the vault, so an answer to her open
/// name-and-address question goes onto her own vault contact and a reply that reaches step 11
/// asks it once (INT-027, INT-029, INT-002, PRIV-001, D-146, D-165, D-3703). The route's entry.
///
/// # Errors
///
/// As [`receive_reply`], and `take_name_address`'s and `ask_name_address`'s; nothing is kept on
/// an error.
pub async fn receive_raw_reply(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, raw): (&TextIn<'_>, RawReply<'_>),
    (settings, names): (Settings, &[(Uuid, String)]),
) -> Result<Reply, IntakeError> {
    reply_in(db, secret, (msg, Some(raw)), (settings, names)).await
}

/// The one body of [`receive_reply`] and [`receive_raw_reply`], in one transaction. A text that
/// states an age under 18 (INT-038, D-4142) ends the reply with the INT-038 text and no last
/// question: a clear one in an open request as [`Reply::UnderAge`], before the close and
/// name-and-address steps; any other (a 911-list match, or a first text) after `receive_text` or
/// `answer_name_address` screened it, its texts first (INT-002). The check-in step comes first
/// and is skipped for a 911-list match, read as `receive_text` reads it (INT-002, INT-004,
/// D-4293 (5), D-5081): "PROBLEM gas smell again" gets the INT-004 text, the check-in stays due.
async fn reply_in(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, raw): (&TextIn<'_>, Option<RawReply<'_>>),
    (settings, names): (Settings, &[(Uuid, String)]),
) -> Result<Reply, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let answered_elsewhere = msg.inbound.opt_out || msg.inbound.help;
    let open = models::open_conversation(&mut tx, msg.contact).await?;
    let asking = open.filter(|_| !answered_elsewhere);
    let reply = if let Some(id) = asking
        && !lock_reply_request(&mut tx, id).await?
    {
        closed_reply(&mut tx, secret, msg, (id, settings)).await?
    } else {
        dispatch_reply(&mut tx, secret, (msg, raw), (settings, names), open).await?
    };
    let reply = if answered_elsewhere {
        reply
    } else {
        after_reply(&mut tx, secret, msg, (asking, settings), reply).await?
    };
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(reply)
}

/// INT-038, D-6521: carrier dispatch follows the request recheck; chat already holds its row.
async fn dispatch_reply(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, raw): (&TextIn<'_>, Option<RawReply<'_>>),
    (settings, names): (Settings, &[(Uuid, String)]),
    open: Option<Uuid>,
) -> Result<Reply, IntakeError> {
    let answered_elsewhere = msg.inbound.opt_out || msg.inbound.help;
    // INT-002, INT-004, D-5081: a 911-list match goes to the screen, not check-in.
    let check_in =
        !answered_elsewhere && !matches!(check(msg.inbound.words, false), Check::Match(_));
    let first = consent_first(tx, secret, msg, (open, settings), check_in).await?;
    if check_in
        && age_stop(msg.inbound.words).is_none()
        && let Some(job) = check_in_reply(tx, msg).await?
    {
        return Ok(Reply::CheckedIn(job));
    }
    if let Some(conversation) = open.filter(|_| !answered_elsewhere)
        && let Some(reply) = after_help(tx, secret, (msg, raw), (conversation, settings)).await?
    {
        return Ok(with_first(reply, first));
    }
    let (mut step_11, mut mention) = (None, None);
    if let Some(conversation) = open.filter(|_| !answered_elsewhere) {
        let request = (conversation, settings, names);
        let (ended, said) = in_request(tx, secret, (msg, raw), request).await?;
        if let Some(reply) = ended {
            return Ok(with_first(reply, first));
        }
        mention = said;
        step_11 = (!closes(msg.inbound.words)).then_some(conversation);
    }
    let mut handled = receive_answer(tx, secret, msg, settings, Asked::Other).await?;
    handled.texts.extend(mention);
    let spanish_on = settings.spanish_conversations_on;
    let stopped =
        !answered_elsewhere && stop_after(tx, secret, msg, &mut handled, spanish_on).await?;
    if let Some(conversation) = step_11.filter(|_| !stopped && moves_on(&handled)) {
        let at = (conversation, handled.screened);
        let texts = reply_step(tx, secret, msg, at, settings).await?;
        handled.texts.extend(texts);
    } else if open.is_none() && !stopped && !answered_elsewhere {
        first_text(tx, secret, msg, &mut handled, settings).await?;
    }
    Ok(with_first(Reply::Handled(handled), first))
}

/// INT-038, D-6062: serialize with the sender-wide stop before any reply writes. The
/// carrier caller holds this transaction through all reply steps, including consent and HELP.
async fn lock_reply_request(tx: &mut PgConnection, id: Uuid) -> Result<bool, IntakeError> {
    let Some((homeowner, _)) = models::conversation_state(tx, id).await? else {
        return Ok(false);
    };
    models::lock_homeowner(tx, homeowner).await?;
    models::lock_conversation(tx, id).await
}

/// INT-038, D-6521: on a stale carrier request, safety-only starts as a first text;
/// own-age still stops the original request after any needed screen. Other texts
/// reach check-in before being dropped without any intake or consent writes.
async fn closed_reply(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (id, settings): (Uuid, Settings),
) -> Result<Reply, IntakeError> {
    if age_stop(msg.inbound.words).is_none() {
        if matches!(check(msg.inbound.words, false), Check::Match(_)) {
            let mut handled = receive_answer(tx, secret, msg, settings, Asked::Other).await?;
            first_text(tx, secret, msg, &mut handled, settings).await?;
            return Ok(Reply::Handled(handled));
        }
        if let Some(job) = check_in_reply(tx, msg).await? {
            return Ok(Reply::CheckedIn(job));
        }
        return Ok(Reply::Handled(Handled {
            conversation: None,
            texts: Vec::new(),
            then: Then::Nothing,
            screened: Screened::Clear,
        }));
    }
    let mut handled = Handled {
        conversation: None,
        texts: Vec::new(),
        then: Then::Nothing,
        screened: Screened::Clear,
    };
    if !clear(msg.inbound.words) {
        handled = receive_answer(tx, secret, msg, settings, Asked::Other).await?;
    }
    if let Some((stop, queued)) =
        stop_if_under_18(tx, secret, msg, id, settings.spanish_conversations_on).await?
    {
        if handled.screened == Screened::Clear {
            return Ok(Reply::UnderAge(stop, queued));
        }
        handled.texts.extend(queued);
    }
    handled.conversation = None;
    handled.then = Then::Nothing;
    Ok(Reply::Handled(handled))
}

/// D-5893 (CON-001, CON-005, D-5848): a carrier text into an open request with no `sms` record of
/// its own, not an opt-out, HELP or 911-list match (`plain`), gets the consent text and the `sms`
/// record before any reply step can answer it ([`consent_on_first_reply`]), so a LIST, a close or
/// a "<n> YES" as her first text still lets the request be texted.
async fn consent_first(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (open, settings): (Option<Uuid>, Settings),
    plain: bool,
) -> Result<Option<Queued>, IntakeError> {
    match open {
        Some(id) if plain => consent_on_first_reply(tx, secret, msg, (id, settings)).await,
        _ => Ok(None),
    }
}

/// `reply` with consent text `first` ([`consent_first`]) first among the texts it lists; a reply
/// that lists none keeps it only in the outbox, where it was queued first.
fn with_first(reply: Reply, first: Option<Queued>) -> Reply {
    match reply {
        Reply::Listed(mut texts) => {
            texts.splice(0..0, first);
            Reply::Listed(texts)
        }
        Reply::Handled(mut handled) => {
            handled.texts.splice(0..0, first);
            Reply::Handled(handled)
        }
        Reply::NameAddress(taken, mut handled) => {
            handled.texts.splice(0..0, first);
            Reply::NameAddress(taken, handled)
        }
        other => other,
    }
}

/// A text in open request `conversation` that is not an opt-out or HELP (TXT-031, INT-019,
/// INT-038, JOB-019, PICK-015, INT-027, D-4142, D-4727): a LIST answered, the wait restarted, a
/// clear under-18 text stopped, a close by text, a "<number> YES" from her phone (`raw` present
/// and, D-6342, the inbox row's carrier-recorded sender her contact; never ID existence alone)
/// picked (`text_pick_reply`), then the name-and-address answer (a stop after its screen).
/// The first item ends the reply; the second is the JOB-023 line for a reply that goes on.
async fn in_request(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, raw): (&TextIn<'_>, Option<RawReply<'_>>),
    (conversation, settings, names): (Uuid, Settings, &[(Uuid, String)]),
) -> Result<(Option<Reply>, Option<Queued>), IntakeError> {
    let spanish_on = settings.spanish_conversations_on;
    if list_ask(msg.inbound.words).is_some() {
        let queued = listed(tx, secret, msg, (conversation, spanish_on), names).await?;
        if !queued.is_empty() {
            return Ok((Some(Reply::Listed(queued)), None));
        }
    }
    hear(tx, conversation, msg).await?;
    if clear(msg.inbound.words)
        && let Some((stop, queued)) =
            stop_if_under_18(tx, secret, msg, conversation, spanish_on).await?
    {
        return Ok((Some(Reply::UnderAge(stop, queued)), None));
    }
    let (ended, said) = by_text(tx, secret, msg).await?;
    if ended.is_some() {
        return Ok((ended, None));
    }
    if raw.is_some()
        && let Some(done) = text_pick_reply(tx, secret, msg, (conversation, settings)).await?
    {
        return Ok((Some(Reply::Picked(done)), None));
    }
    if !closes(msg.inbound.words)
        && let Some(raw) = raw.filter(|_| list_ask(msg.inbound.words).is_none())
        && name_address_open(tx, msg.contact).await?
    {
        let mut reply = answer_name_address(tx, secret, (msg, raw, said), settings).await?;
        if let Reply::Handled(handled) = &mut reply {
            stop_after(tx, secret, msg, handled, spanish_on).await?;
        }
        return Ok((Some(reply), None));
    }
    Ok((None, said))
}

/// INT-038 after the 911 screen (INT-002, D-4142): when `handled`'s request, the one the text
/// opened or went on, is stopped for a stated age under 18, the INT-038 text joins its texts
/// last if the consent guard let it go (D-5982); true when it stopped, with or without the text.
async fn stop_after(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    handled: &mut Handled,
    spanish_on: bool,
) -> Result<bool, IntakeError> {
    let Some(conversation) = handled.conversation else {
        return Ok(false);
    };
    let stop = stop_if_under_18(tx, secret, msg, conversation, spanish_on).await?;
    let stopped = stop.is_some();
    handled.texts.extend(stop.and_then(|(_, queued)| queued));
    Ok(stopped)
}

/// INT-027, INT-038, D-3705, D-7414: whether her reply to the open name-and-address question is
/// taken as her answer, so the route hands every later step `[removed]` for its scrubbed words
/// (`server`'s `answer_words`) and the 911 screen skips it: raw text `raw` reads as an address
/// ([`reads_as_address`]) and its scrubbed words `scrubbed` state no age under 18 (`age_stop`).
/// A stated age keeps the words, so the INT-038 stop reads them ("I'm 15, 21 Sample Dr"); the
/// age screen therefore reads the same verdict whether or not the reply is taken as her answer.
#[must_use]
pub fn hides_as_address(raw: &str, scrubbed: &str) -> bool {
    reads_as_address(raw) && age_stop(scrubbed).is_none()
}

/// A clear text about closing goes to `answer_close` inside the reply's transaction (JOB-019 to
/// JOB-023, INT-002, D-4051, D-4064). A close command ends the reply even if all selected
/// jobs just ended. On `Closing::Explained` its JOB-023 line (the second item) joins the reply's texts
/// and the text goes on. A text with a 911-list match never goes there: `shows_intent` reads
/// "never mind, I smell gas" as intent, and `receive_text` holds the only 911 screen.
async fn by_text(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
) -> Result<(Option<Reply>, Option<Queued>), IntakeError> {
    if !clear(msg.inbound.words) {
        return Ok((None, None));
    }
    let (closing, text) = answer_close(tx, secret, msg).await?;
    Ok(match closing {
        Closing::Closed(_) | Closing::AlreadyFinal | Closing::Which(_) => {
            (Some(Reply::Closed(closing, text)), None)
        }
        Closing::Explained(_) | Closing::Nothing => (None, text),
    })
}

/// A CLOSE text, a "Close which?" answer or a cancel intent keeps its own path (JOB-019, D-3703).
fn closes(words: &str) -> bool {
    matches!(
        close_reading(words, &[]),
        CloseReading::Close(_) | CloseReading::Intent
    )
}

/// The reply opened no 911 text or alarm question, so intake may go on (INT-004, INT-037).
fn moves_on(handled: &Handled) -> bool {
    matches!(handled.screened, Screened::Clear | Screened::Safe)
}

/// At most this many words after the house number are taken as the street when they can be a
/// street name, as `emergency`'s address strip takes after a house number (D-165, D-982,
/// D-3705, D-7400).
const STREET_WORDS: usize = 3;

/// Whether raw text `raw` reads as her answer to the name-and-address question, so the 911-list
/// screen skips it (INT-002, INT-027, D-165, D-3705, D-7400): a name, then a house number of
/// digits only, the name with no 911-list match, and the street (from the house number on) either
/// with no match once its street address is removed, or at most [`STREET_WORDS`] words after the
/// number that would be stored as her address (`split_name_address`) and can be a street name
/// (`emergency::names_a_street`: "Testa 210 smoke tree"). "Smoke in 2 rooms", "Fire at 12 Sample
/// St", "my garage door fell on my 12 year old" (D-7643), "Testa 12 Sample St gas leak", "Ana 2 gas leak" and "Joe 400 lines down" are not her
/// answer, so they are screened as any reply.
#[must_use]
pub fn reads_as_address(raw: &str) -> bool {
    let Some((name, street)) = split_address_for_screen(raw) else {
        return false;
    };
    let mut words = street.split_whitespace();
    let number = words
        .next()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .is_some_and(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit()));
    let after: Vec<&str> = words.collect();
    let short = after.len() <= STREET_WORDS
        && split_name_address(raw).is_some()
        && names_a_street(&after.join(" "));
    number && !names_door_injury(raw) && clear(&name) && (short || clear(&street))
}

/// No 911-list match and no alarm question in `words` (INT-002, INT-037).
fn clear(words: &str) -> bool {
    check(words, false) == Check::Clear
}

/// The reply to her open name-and-address question (INT-027, INT-002, INT-025, D-146, D-165,
/// D-3703, D-3705): screened with `Asked::NameAndAddress` when [`reads_as_address`] holds, else
/// as any reply, so a hazard keeps its 911 text and ends here. Only a clear reply is her answer:
/// its raw text goes to `take_name_address` (which queues T255's `address_arrived` itself) and
/// [`Taken::Again`] asks once more; [`Taken::Ended`] sends nothing; [`Taken::Stored`] hands off to
/// step 12, `order_dispatch::show_card_step`, whose card text joins the texts (INT-041, D-4880;
/// skipped if not due, error on failure). SAFE after a 911 text repeats the question.
async fn answer_name_address(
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

/// T875's raw address result. The caller does not show a card until T860's regular path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageNameAddress {
    /// None when screening, SAFE or age consumed the turn; otherwise the vault outcome.
    pub taken: Option<Taken>,
    /// The age stop, if any. Under 13 forgets the page session in the same transaction.
    pub age: Option<AgeStop>,
    /// Ordered replies for the authenticated page, no queued homeowner text.
    pub replies: Vec<PageReply>,
}

/// INT-027, INT-038, D-5997: the raw address reply, after command dispatch. Authenticates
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    crate::web_dispatch::lock_page_turn(&mut tx, (session, id), msg.contact).await?;
    if !crate::conversation::name_address_open_for_request(&mut tx, id).await? {
        return Err(IntakeError::UnknownRequest);
    }
    let result = page_address_turn(&mut tx, (session, id), (msg, raw), settings).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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

/// `answer_list` inside a savepoint (D-1310): when `quotes` cannot build the list (a business
/// with no public name in `names`, say) the savepoint is rolled back and nothing is listed, so the
/// text is heard and handled as any other reply instead of being lost.
async fn listed(
    db: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    request: (Uuid, bool),
    names: &[(Uuid, String)],
) -> Result<Vec<Queued>, IntakeError> {
    let mut point = db.begin().await.map_err(|_| IntakeError::Database)?;
    match answer_list(&mut point, secret, msg, request, names).await {
        Ok(queued) => {
            point.commit().await.map_err(|_| IntakeError::Database)?;
            Ok(queued)
        }
        Err(IntakeError::Quotes) => {
            point.rollback().await.map_err(|_| IntakeError::Database)?;
            Ok(Vec::new())
        }
        Err(e) => Err(e),
    }
}

/// CON-034, OPS-036, INT-002, D-4293, D-4344: her reply in open request `conversation` after
/// HELP. A 911-list match, a command, a stated age under 18 (INT-038, D-4142) or a raw reply to
/// her open name-and-address question (INT-027) keeps today's path (`None`, D-4346). Within 24
/// hours of an auto-answer the message opens or joins her help request; else, within 24 hours of
/// her HELP, a plain-word question gets its auto-answer and anything else opens or joins the help
/// request; otherwise `None`.
async fn after_help(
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
    // INT-025, D-7635: SAFE ends the hold of a 911 text after HELP too.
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
    let opened = help_follow_up(tx, (msg.inbox_id, contact), &rescrubbed(words), at).await?;
    Ok(Some(Reply::HelpRequest(opened)))
}

/// A message a command parser takes keeps its path after HELP (D-4293, JOB-021, D-4346): LIST
/// or LISTA, CLOSE or CERRAR alone or with one word, "CLOSE <number>", a lone number or ALL (a
/// possible answer to "Close which?", which `answer_close` decides), and any text pick
/// `read_text_pick` reads ("2 yes please"), so after HELP it still picks (PICK-015, D-5646).
fn command(words: &str) -> bool {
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

/// The already scrubbed `words` as a `ScrubbedText` for `help_follow_up` (PRIV-030): scrubbing
/// scrubbed words again changes nothing a first scrub left.
fn rescrubbed(words: &str) -> ScrubbedText {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(words, &known, &mut NameMemory::default())
}

/// CON-034, WORD-009, D-3882, D-4344: queues `asked`'s answer to her in request `conversation`
/// with its digest audit row; `None` for the quotes or close question with no job to name. The
/// outbox path is guarded (D-5848).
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

/// CON-034, TXT-034, D-5848: the auto-answer to `asked` for a web chat request (the page of chat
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
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let reply = auto_answer(
        &mut tx,
        (secret, &ToPage(session)),
        msg,
        (conversation, spanish_on),
        asked,
    )
    .await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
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
/// none (PICK-010, SEC-037, D-7605).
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
