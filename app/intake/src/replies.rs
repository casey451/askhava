//! Decides what a homeowner's text means inside an open request, and who handles it.
//!
//! The inbound-text route calls it last, after opt-out and HELP. The order matters: a check-in
//! answer, a follow-up to HELP, LIST, the age stop, CLOSE, the "<number> YES" pick, the open
//! name-and-address question, then the next intake step. A message on the 911 list skips the others
//! and gets the 911 text first. A raw name or address goes to the vault, never to the AI or a log.
//! Requirements: CON-008, CON-018, CON-031, CON-034, INT-002, INT-019, INT-027, INT-032, INT-038,
//! INT-043, JOB-015, JOB-019 to JOB-023, OPS-036, PICK-015, TXT-012, TXT-031.

use jiff::Timestamp;
use laftly_core::api::database_failure as dberr;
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
use laftly_privacy::api::Vault;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::check_in_replies::check_in_reply;
use crate::closing::{Closing, answer_close};
use crate::conversation::{
    Taken, ask_name_address, hear, name_address_open, stop_if_under_18, take_name_address,
};
use crate::emergency::{Check, check, is_safe_reply, names_person_hurt};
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
///
/// A text is tried in this order, and the first match ends it:
/// 1. A message on the 911 list skips every step but the screen, so the 911 text goes first. The
///    same words are never a check-in answer, a close or a pick (INT-002).
/// 2. An answer to a check-in on a Connected job, with or without an open request (JOB-015).
/// 3. After HELP: a plain-word question gets its fixed answer, and any other message that no
///    command below takes goes to the owner as a help request (CON-034, OPS-036). HELP never
///    calls the AI.
/// 4. LIST or LISTA, with or without a request number (TXT-031).
/// 5. A stated age under 18 (INT-038). From here on the reply also restarts the 72-hour wait of
///    each job still in Intake (INT-019).
/// 6. CLOSE or CERRAR, a wish to cancel, or the answer to "Close which?" (JOB-019 to JOB-023). A
///    mere mention of cancelling only adds the line that says how to close, and goes on.
/// 7. "<number> YES" from the homeowner's own phone, for a job with quotes (PICK-015).
/// 8. The answer to the open name-and-address question. It is read from the raw text and goes to
///    the vault, never to the AI or a log (INT-027).
/// 9. Anything else goes through the 911 screen and the consent text, then to
///    `order_dispatch::reply_step` for the open intake step, or to `first_text` when it opened the
///    request (INT-043, CON-031).
///
/// The order puts safety first, and then the readers that need an exact form before the steps that
/// take any words. "1042" after "Close which?" is a close, and "2 YES" after HELP is still a pick.
/// Put a new command before step 8, or an open question takes it as its answer. Every step that
/// ends the reply is one variant below.
///
/// Before any of this, `messaging` has recorded the text once, the reader has scrubbed it, and an
/// opt-out or HELP was already answered (TXT-012, CON-008, CON-018).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// A LIST or LISTA text in an open request: the list or which-request texts queued (TXT-031).
    Listed(Vec<Queued>),
    /// Any other text: `receive_text`'s result, after the wait restarted in an open request.
    Handled(Handled),
    /// A check-in answer on this Connected job (JOB-015, JOB-016).
    CheckedIn(Uuid),
    /// The answer to her open name-and-address question (INT-027): what
    /// `take_name_address` did, and the screen's result, whose texts end with the one ask again
    /// on [`Taken::Again`].
    NameAddress(Taken, Handled),
    /// A CLOSE text, a cancel-intent message or a "Close which?" answer in an open request:
    /// `answer_close` handled a close command or asked "Close which?" (JOB-019 to JOB-022).
    /// A command whose selected jobs already ended queues no confirmation.
    Closed(Closing, Option<Queued>),
    /// A clear text in an open request stating an age under 18 (INT-038): the request
    /// closed with this INT-038 text, or with none when the consent guard refused it,
    /// and under 13 its data and her vault contact's name and address are gone either way. A
    /// stop after a 911-list match or on a first text is a [`Reply::Handled`] whose texts end
    /// with the INT-038 text when it was queued.
    UnderAge(AgeStop, Option<Queued>),
    /// A plain-word question within 24 hours of her HELP (CON-034): its auto-answer,
    /// with no help request and no notification.
    HelpAnswered(Queued),
    /// Any other clear, non-command message after HELP, or any one within 24 hours of an
    /// auto-answer: her help request opened or joined (OPS-036, CON-034).
    HelpRequest(HelpOpened),
    /// A "<number> YES" from her own phone in an open request (PICK-015, PICK-031, TERMS-016):
    /// `picks::api::text_pick`'s texts and the pick, if any (one terms acceptance).
    Picked(TextPickDone),
}

/// The raw text of a reply and the vault its name-and-address answer is written to (INT-027).
/// No `Debug`: it holds the raw text.
///
/// The raw text is needed because the scrubber takes names and addresses out of the words every
/// other step reads. While the name-and-address question is open, a reply with a name and a
/// house number, and no 911 word around the street, is screened as an address, so "100 Smoketree
/// Ave" is not smoke. Any other reply is screened as usual, and SAFE is never read as an answer.
#[derive(Clone, Copy)]
pub struct RawReply<'a> {
    /// The raw text as it came in, read only by `take_name_address`.
    pub raw: &'a SecretString,
    /// The contact vault.
    pub vault: &'a Vault,
}

/// [`receive_raw_reply`] without the raw text, for tests: `server` calls that one.
///
/// Handles one inbound homeowner text that `messaging` let through (TXT-031, INT-019,
/// JOB-015), in one transaction, in the order [`Reply`] gives. A check-in answer (DONE, NO,
/// PROBLEM and the rest) on one of her Connected jobs with a check-in due, whether or not a
/// request is open, gives [`Reply::CheckedIn`]: a PROBLEM's scrubbed words are stored before the
/// answer is applied. Otherwise, with an open request: LIST or LISTA (alone or with
/// one request number) answered from a job holding a shown quote gives [`Reply::Listed`], `names`
/// being the businesses' public names; a LIST with no quoted job or whose list `quotes` cannot
/// build (`IntakeError::Quotes`, e.g. a name missing from `names`), or any other text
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
/// asks it once (INT-027, INT-029, INT-002, PRIV-001). The inbound-text route calls this.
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

/// The one body of [`receive_reply`] and [`receive_raw_reply`], in one transaction. On an error
/// nothing is kept and the delivery fails, so the provider sends the text again. No step here may
/// act outside that transaction: a resend would do it twice. A text that
/// states an age under 18 (INT-038) ends the reply with the INT-038 text and no last
/// question: a clear one in an open request as [`Reply::UnderAge`], before the close and
/// name-and-address steps; any other (a 911-list match, or a first text) after `receive_text` or
/// `answer_name_address` screened it, its texts first (INT-002). The check-in step comes first
/// and is skipped for a 911-list match, read as `receive_text` reads it (INT-002, INT-004):
/// "PROBLEM gas smell again" gets the INT-004 text, the check-in stays due.
async fn reply_in(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, raw): (&TextIn<'_>, Option<RawReply<'_>>),
    (settings, names): (Settings, &[(Uuid, String)]),
) -> Result<Reply, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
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
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(reply)
}

/// INT-038: carrier dispatch follows the request recheck; chat already holds its row.
async fn dispatch_reply(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, raw): (&TextIn<'_>, Option<RawReply<'_>>),
    (settings, names): (Settings, &[(Uuid, String)]),
    open: Option<Uuid>,
) -> Result<Reply, IntakeError> {
    let answered_elsewhere = msg.inbound.opt_out || msg.inbound.help;
    // INT-002, INT-004: a 911-list match goes to the screen, not check-in.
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
        let texts = if handled.then == Then::DiscloseThenAsk {
            crate::reply_disclosure::answer(tx, secret, (msg, conversation), settings).await?
        } else {
            reply_step(tx, secret, msg, at, settings).await?
        };
        handled.texts.extend(texts);
    } else if open.is_none() && !stopped && !answered_elsewhere {
        first_text(tx, secret, msg, &mut handled, settings).await?;
    }
    Ok(with_first(Reply::Handled(handled), first))
}

/// INT-038: serialize with the sender-wide stop before any reply writes. The
/// carrier caller holds this transaction through all reply steps, including consent and HELP.
async fn lock_reply_request(tx: &mut PgConnection, id: Uuid) -> Result<bool, IntakeError> {
    let Some((homeowner, _)) = models::conversation_state(tx, id).await? else {
        return Ok(false);
    };
    models::lock_homeowner(tx, homeowner).await?;
    models::lock_conversation(tx, id).await
}

/// INT-038: on a stale carrier request, safety-only starts as a first text;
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

/// CON-001, CON-005: a carrier text into an open request with no `sms` record of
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
/// INT-038, JOB-019, PICK-015, INT-027): a LIST answered, the wait restarted, a
/// clear under-18 text stopped, a close by text, a "<number> YES" from her phone (`raw` present
/// and, the inbox row's carrier-recorded sender her contact; never ID existence alone)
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
    let raw = raw.filter(|_| !crate::rules::asks_who(msg.inbound.words));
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
    if raw.is_some()
        && said.is_none()
        && clear(msg.inbound.words)
        && let Some(reply) =
            crate::no_quotes::answer(tx, secret, (msg, conversation), settings).await?
    {
        return Ok((Some(reply), None));
    }
    Ok((None, said))
}

/// INT-038 after the 911 screen (INT-002): when `handled`'s request, the one the text
/// opened or went on, is stopped for a stated age under 18, the INT-038 text joins its texts
/// last if the consent guard let it go; true when it stopped, with or without the text.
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

/// INT-027, INT-038: the route hands later steps `[removed]` for an address
/// except when the age screen must read the words ("I'm 15, 21 Sample Dr").
/// A complete CLOSE command is not a name followed by a house number.
#[must_use]
pub fn hides_as_address(raw: &str, scrubbed: &str) -> bool {
    reads_as_address(raw)
        && age_stop(scrubbed).is_none()
        && !matches!(close_reading(scrubbed, &[]), CloseReading::Close(_))
}

/// A clear text about closing goes to `answer_close` inside the reply's transaction (JOB-019 to
/// JOB-023, INT-002). A close command ends the reply even if all selected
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
        Closing::Closed(_) | Closing::AlreadyFinal | Closing::Withdrew | Closing::Which(_) => {
            (Some(Reply::Closed(closing, text)), None)
        }
        Closing::Explained(_) | Closing::Nothing => (None, text),
    })
}

/// A CLOSE text, a "Close which?" answer or a cancel intent keeps its own path (JOB-019).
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

/// Whether raw text `raw` reads as her answer to the name-and-address question, so the 911-list
/// screen skips it (INT-002, INT-027): a name, then a house number of digits only, the name with
/// no 911-list match, and the street (from the house number on) either with no match once its
/// street address is removed, or a real street name with a smoke word that would be stored as her
/// address (`split_name_address`, `street_words::names_smoke_street`: "Testa 210 smoke tree").
/// "Joe 400 smoke everywhere", "Smoke in 2 rooms", "Fire at 12 Sample St", "it fell on my 12 year
/// old", "Testa 12 Sample St gas leak" and "Joe 400 lines down" are not her answer, so they are
/// screened as any reply.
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
    let listed = split_name_address(raw).is_some()
        && crate::street_words::names_smoke_street(&after.join(" "));
    number && !names_person_hurt(raw) && clear(&name) && (listed || clear(&street))
}

/// No 911-list match and no alarm question in `words` (INT-002, INT-037).
fn clear(words: &str) -> bool {
    check(words, false) == Check::Clear
}

mod answers;
pub use answers::{PageNameAddress, answer_name_address_for_page, auto_answer_for_page};
use answers::{after_help, answer_name_address, listed};
pub(crate) use answers::{command, quote_link};
