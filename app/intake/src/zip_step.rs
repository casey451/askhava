//! The ZIP and area check, step 4 of the intake order (INT-049, INT-048, INT-022, INT-019,
//! PRIV-028; D-1521, T251).
//!
//! [`ask_zip`] texts `zip_question` (English or Spanish, draft copy for the copy panel, WORD-028)
//! and records that it asked. The two texts are fixed here ([`zip_body`]), as the photo texts
//! are, until the template files can take new keys without a done test's list changing (D-3179,
//! D-2871). [`answer_zip`] reads the reply: one 5-digit ZIP ([`read_zip`]) that
//! `catalog::api::town_for_zip` maps to a service-area town (a reviewed extra ZIP with no centroid
//! included; its job then has no location and cards match by towns only) is stored on the
//! property with that town ([`ZipStep::Stored`]); a ZIP in the reviewed Arizona centroid table that
//! belongs to no service-area town closes the request through `routing::apply`'s out-of-area close
//! ([`ZipStep::OutOfArea`]); any other reply (no ZIP, two ZIPs, a well-formed ZIP Ask Hava does not
//! know) is asked once more with `zip_again` ([`ZipStep::AskedAgain`]) and after that waited on
//! ([`ZipStep::Waiting`]): nothing closes, INT-019's no-reply wait still applies.
//!
//! The ZIP is stored only in `intake.property` (with the vault contact ID and the town, never an
//! address). It goes into no AI call, card, log line, audit value or error. `order_dispatch`
//! calls this step on the text paths (T671, D-4360).
//!
//! The page variants ([`ask_zip_for_page`], [`answer_zip_for_page`]) open one transaction and run
//! `page_request_check` before the step: the request is locked (and refused when closed or
//! missing), `handlers::page_reply`'s web-request check is called for the chat session, and the
//! sender must be the request's homeowner contact; a refusal is [`IntakeError::UnknownRequest`]
//! and nothing is kept (T893; D-6038, D-6039, D-6089).

use askhava_catalog::api::{town_for_zip, zip_location};
use askhava_core::api::brand;
use askhava_messaging::api::Language;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::handlers::{PageReply, page_reply};
use crate::models::{self, IntakeError};
use crate::routing::{Outcome, Request, Routing, Sink, ToOutbox, ToPage, apply_with};
use crate::rules::Settings;
use crate::service::{Queued, TextIn, request_language};

/// INT-049: the ZIP question's template ID.
pub const ZIP_QUESTION_TEMPLATE: &str = "zip_question";
/// INT-049: the one re-ask's template ID (from the twin's re-ask line).
pub const ZIP_AGAIN_TEMPLATE: &str = "zip_again";
/// The English and draft Spanish words of each ZIP text after the opening, as (template ID,
/// English, Spanish): the cold read's and the copy panel's wording (WORD-028, WORD-029, D-3179).
const TEXTS: [(&str, &str, &str); 2] = [
    (
        ZIP_QUESTION_TEMPLATE,
        "What's the ZIP code where the work is? We use it to find businesses that serve your area.",
        "¿Cuál es el código postal de donde es el trabajo? Lo usamos para encontrar negocios que atienden su zona.",
    ),
    (
        ZIP_AGAIN_TEMPLATE,
        "Sorry, we didn't catch a ZIP code. Just the 5 numbers, like 86403.",
        "Perdón, no entendimos el código postal. Solo los 5 números, por ejemplo 86403.",
    ),
];
/// The `intake_answer` question ID that records the asks: `asked`, then `again`; never the ZIP.
const ZIP_ASKS: &str = "zip";
/// The town code `routing::apply` is given for an out-of-area ZIP: it has no service-area town,
/// and an out-of-area close writes no demand row, so this code is checked and never stored.
const NO_TOWN: &str = "out_of_area";

/// How many digits a ZIP has (INT-049).
const ZIP_DIGITS: usize = 5;

/// Where a ZIP lies (INT-048, INT-049).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZipPlace {
    /// A service-area town's ZIP: the town code and whether the ZIP has a centroid location.
    Town {
        /// The catalog town code.
        town: String,
        /// The ZIP has a reviewed centroid; a reviewed extra ZIP has none.
        located: bool,
    },
    /// In the reviewed Arizona centroid table but in no service-area town (INT-022).
    OutOfArea,
    /// Not a ZIP Ask Hava knows.
    Unknown,
}

/// What [`answer_zip`] did (INT-049); `R` is the reply type: [`Queued`] for the text path,
/// [`PageReply`] for [`answer_zip_for_page`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZipStep<R = Queued> {
    /// The ZIP and its town are stored on the property; the trade check follows.
    Stored(ZipPlace),
    /// The request closed early as out of area, with the INT-022 reply (none if already closed).
    OutOfArea(Option<R>),
    /// The reply was unusable; the ZIP question was asked once more.
    AskedAgain(R),
    /// The reply was unusable again; nothing is sent and nothing closes (INT-019's wait applies).
    Waiting,
}

/// INT-049: the one 5-digit ZIP in `words`, or `None` for none or more than one. A ZIP is five
/// digits standing alone (a ZIP+4's first five count); a longer digit run is not one.
#[must_use]
pub fn read_zip(words: &str) -> Option<&str> {
    let mut found = words
        .split(|c: char| !c.is_ascii_digit())
        .filter(|run| run.len() == 5);
    let first = found.next()?;
    found.all(|other| other == first).then_some(first)
}

/// INT-049, AI-028: `words` with no ZIP, on the scrubber's normalized copy (`unify_text`, so
/// full-width digits read as digits). A word holding a run of exactly five digits goes whole
/// ("86403-1234", "AZ86403", a model number too), and so do digit words in a row that make
/// exactly five digits ("86 403", "8 6 4 0 3"). A price with a dollar sign stays ("$12500",
/// "$ 12500"); a bare five-digit amount goes, since it cannot be told from a ZIP. Not caught: a ZIP
/// in words, one joined by dashes or dots inside ("86-403"), or a spaced one beside another
/// number ("86 403 3 rooms"). Call it on scrubbed words only: the scrubber needs the house number
/// this cuts (`order::without_zip`, D-7601).
#[must_use]
pub(crate) fn strip_zip(words: &str) -> String {
    let text = askhava_core::api::unify_text(words);
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let priced = |i: usize| i > 0 && tokens[i - 1].ends_with('$');
    let mut cut: Vec<bool> = (0..tokens.len())
        .map(|i| holds_zip(tokens[i], priced(i)))
        .collect();
    let mut start = 0;
    while start < tokens.len() {
        let (len, digits) = digit_group(&tokens[start..]);
        if digits == ZIP_DIGITS && !priced(start) {
            cut[start..start + len].fill(true);
        }
        start += len.max(1);
    }
    let kept = tokens.iter().zip(cut).filter(|(_, gone)| !gone);
    kept.map(|(token, _)| *token).collect::<Vec<_>>().join(" ")
}

/// Whether `token` holds a run of exactly five digits that no dollar sign makes a price; `priced`
/// when the word before it ends in one.
fn holds_zip(token: &str, priced: bool) -> bool {
    let mut dollar = priced;
    let mut rest = token;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == ZIP_DIGITS && !dollar {
            return true;
        }
        let after = &rest[digits..];
        let next = after
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(after.len());
        dollar = after[..next].ends_with('$');
        rest = &after[next..];
    }
    false
}

/// The words at the start of `tokens` that are each fewer than five digits and nothing else but
/// punctuation around the group ("(86 403)."): how many, and their digits in all.
fn digit_group(tokens: &[&str]) -> (usize, usize) {
    let (mut len, mut digits) = (0, 0);
    for token in tokens {
        let open = token.trim_start_matches(|c: char| c.is_ascii_punctuation() && c != '$');
        let core = open.trim_end_matches(|c: char| c.is_ascii_punctuation());
        let small = (1..ZIP_DIGITS).contains(&core.len());
        let plain = small && core.bytes().all(|b| b.is_ascii_digit());
        if !plain || (len > 0 && open.len() < token.len()) {
            break;
        }
        (len, digits) = (len + 1, digits + core.len());
        if core.len() < open.len() {
            break;
        }
    }
    (len, digits)
}

/// INT-048, INT-049, INT-022: where `zip` lies in the compiled-in markets and centroid table.
///
/// # Errors
///
/// [`IntakeError::Catalog`] if the compiled-in market data cannot be read.
pub fn place_zip(zip: &str) -> Result<ZipPlace, IntakeError> {
    let located = zip_location(zip)
        .map_err(|_| IntakeError::Catalog)?
        .is_some();
    Ok(match town_for_zip(zip).map_err(|_| IntakeError::Catalog)? {
        Some(town) => ZipPlace::Town {
            town: town.code,
            located,
        },
        None if located => ZipPlace::OutOfArea,
        None => ZipPlace::Unknown,
    })
}

/// INT-049: texts the ZIP question in the request's language and records that it was asked.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`], [`IntakeError::Outbox`] or [`IntakeError::Database`]; nothing
/// is kept on an error.
pub async fn ask_zip(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Queued, IntakeError> {
    ask_zip_with(db, &ToOutbox(secret), (msg, conversation), settings).await
}

/// [`ask_zip`] for a web chat request (TXT-034, CON-005, D-5848): the question is returned for the
/// page of chat session `session` and nothing is queued; the `asked` marker is written as for a
/// text.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] for a request that is not session `session`'s open web request
/// or a sender who is not its homeowner contact, or [`IntakeError::Database`]; nothing is kept on
/// an error.
pub async fn ask_zip_for_page(
    db: &mut PgConnection,
    session: Uuid,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<PageReply, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    page_request_check(&mut tx, session, (msg, conversation)).await?;
    let page = ask_zip_with(&mut tx, &ToPage(session), (msg, conversation), settings).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(page)
}

/// [`ask_zip`] with the question handed to `sink`.
async fn ask_zip_with<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let queued = ask(
        &mut tx,
        sink,
        (msg, conversation),
        settings,
        ZIP_QUESTION_TEMPLATE,
    )
    .await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(queued)
}

/// INT-049, INT-022, INT-019, PRIV-028: takes the homeowner's reply to the ZIP question, as the
/// module comment says. A stored property holds the vault contact ID, the town and the ZIP.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`], [`IntakeError::Catalog`], [`IntakeError::Template`],
/// [`IntakeError::Outbox`], [`IntakeError::Job`], [`IntakeError::Audit`] or
/// [`IntakeError::Database`]; nothing is kept on an error.
pub async fn answer_zip(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<ZipStep, IntakeError> {
    answer_zip_with(db, &ToOutbox(secret), (msg, conversation), settings).await
}

/// [`answer_zip`] for a web chat request (TXT-034, CON-005, D-5848): the out-of-area reply and the
/// ZIP question asked again are returned for the page of chat session `session` and nothing is
/// queued; the property, the close, the marker and the audit are as for a text.
///
/// # Errors
///
/// As [`answer_zip`] (without the outbox); [`IntakeError::UnknownRequest`] for a request that is
/// not session `session`'s open web request or a sender who is not its homeowner contact, with
/// no property, marker, close or audit row kept.
pub async fn answer_zip_for_page(
    db: &mut PgConnection,
    session: Uuid,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<ZipStep<PageReply>, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    page_request_check(&mut tx, session, (msg, conversation)).await?;
    let step = answer_zip_with(&mut tx, &ToPage(session), (msg, conversation), settings).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(step)
}

/// TXT-034, CON-005, CON-021 (D-6038, D-6039): the page path's check, run in `tx` before any page
/// ZIP effect. Lock the homeowner before the request as in web dispatch and job opening.
/// Refuse a closed or missing request, call `page_reply`'s web-request check for
/// chat session `session` and refuse a sender who is not the request's
/// homeowner contact; every refusal is [`IntakeError::UnknownRequest`].
async fn page_request_check(
    tx: &mut PgConnection,
    session: Uuid,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<(), IntakeError> {
    if !models::lock_homeowner_request(tx, conversation).await? {
        return Err(IntakeError::UnknownRequest);
    }
    page_reply(
        tx,
        (conversation, session),
        (ZIP_QUESTION_TEMPLATE, String::new()),
    )
    .await?;
    if models::recipient(tx, conversation).await?.map(|r| r.0) != Some(msg.contact) {
        return Err(IntakeError::UnknownRequest);
    }
    Ok(())
}

/// [`answer_zip`] with the replies handed to `sink`.
async fn answer_zip_with<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<ZipStep<S::Out>, IntakeError> {
    let place = match read_zip(msg.inbound.words) {
        Some(zip) => (zip, place_zip(zip)?),
        None => ("", ZipPlace::Unknown),
    };
    match place {
        (zip, ZipPlace::Town { town, located }) => {
            store(db, (msg, conversation), (&town, zip)).await?;
            Ok(ZipStep::Stored(ZipPlace::Town { town, located }))
        }
        (_, ZipPlace::OutOfArea) => close(db, sink, (msg, conversation), settings).await,
        (_, ZipPlace::Unknown) => again(db, sink, (msg, conversation), settings).await,
    }
}

/// INT-049, PRIV-028: store the property and link only its ID to this request under the
/// homeowner lock. A prior request's ZIP can arrive while this one waits for verification.
async fn store(
    db: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (town, zip): (&str, &str),
) -> Result<(), IntakeError> {
    let (homeowner, _) = models::conversation_state(db, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    let ids = (homeowner, msg.contact);
    let at = msg.received_at;
    let property = models::insert_property(&mut tx, ids, (town, zip), at).await?;
    let id = property.simple().to_string();
    models::insert_plain(&mut tx, conversation, ("zip_property", &id), at).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)
}

/// INT-022: the out-of-area close, with its reply in the request's language.
async fn close<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<ZipStep<S::Out>, IntakeError> {
    let language = request_language(db, conversation).await?;
    let req = Request {
        town: NO_TOWN,
        area: &[],
        trade: "",
        trade_open: false,
        words: "",
        move_states: None,
        job_types: &[],
    };
    let routing = Routing {
        conversation,
        msg,
        language,
        spanish_on: settings.spanish_conversations_on,
        label: "",
        job_type: None,
    };
    let queued = apply_with(db, sink, (&req, Outcome::OutOfArea), &routing).await?;
    Ok(ZipStep::OutOfArea(queued))
}

/// INT-049, INT-019: asks once more after the first ask, then waits.
async fn again<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<ZipStep<S::Out>, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let (homeowner, _) = models::conversation_state(&mut tx, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    // A delayed reply can put the retry marker earlier than the original ask.
    let may_retry = sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM intake.intake_answer
                           WHERE conversation_id = $1 AND question_id = $2 AND choice = 'asked')
               AND NOT EXISTS (SELECT 1 FROM intake.intake_answer
                               WHERE conversation_id = $1 AND question_id = $2 AND choice = 'again'))
                  AS "may_retry!""#,
        conversation,
        ZIP_ASKS
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    if !may_retry {
        return Ok(ZipStep::Waiting);
    }
    let queued = ask(
        &mut tx,
        sink,
        (msg, conversation),
        settings,
        ZIP_AGAIN_TEMPLATE,
    )
    .await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(ZipStep::AskedAgain(queued))
}

/// Queues `template` to the sender and records the ask (`asked` or `again`) in `tx`, as a step
/// marker with no inbox ID (D-4360).
async fn ask<S: Sink>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
    template: &'static str,
) -> Result<S::Out, IntakeError> {
    let language = request_language(tx, conversation).await?;
    let body = zip_body(template, language, settings.spanish_conversations_on);
    let subject = [conversation, msg.inbox_id];
    let to = (template, subject.as_slice(), body);
    let queued = sink.deliver(tx, (conversation, msg.contact), to).await?;
    let choice = if template == ZIP_QUESTION_TEMPLATE {
        "asked"
    } else {
        "again"
    };
    // A step marker carries no inbox ID, so a text's inbox-keyed rows stay its answers (D-4360).
    models::insert_plain(tx, conversation, (ZIP_ASKS, choice), msg.received_at).await?;
    Ok(queued)
}

/// INT-049, WORD-008, TXT-039: the whole text of ZIP text `template` ([`ZIP_QUESTION_TEMPLATE`] or
/// [`ZIP_AGAIN_TEMPLATE`]) in `language` (Spanish only while Spanish conversations are on),
/// opening with the brand's short name; empty words for any other ID.
#[must_use]
pub fn zip_body(template: &str, language: Language, spanish_on: bool) -> String {
    let spanish = language == Language::Es && spanish_on;
    let words = TEXTS
        .iter()
        .find(|(id, _, _)| *id == template)
        .map_or("", |(_, en, es)| if spanish { es } else { en });
    let opening = if spanish {
        brand().es().short_name()
    } else {
        brand().short_name()
    };
    format!("{opening}: {words}")
}
