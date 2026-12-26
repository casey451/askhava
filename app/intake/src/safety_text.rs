//! The one INT-004 911 text (INT-004, D-436).
//!
//! A 911-list match (INT-002, T039's stem matcher) gets exactly one safety text: the fixed
//! `emergency_911` template, in English or Spanish, sent within 5 minutes at any hour. Nothing
//! here holds a local phone number, a utility, 211 or any other safety, heat or health advice:
//! the safety-contacts file of D-350 is withdrawn (D-436), so this module loads no file and the
//! only number a homeowner is ever given is 911. `tests/docs/test_no_phone_numbers_in_templates.py`
//! fails the build on any other number in a template or page.
//!
//! [`crate::rules::plan`] puts the text first (before the consent text, D-008); this module gives
//! its words, its quiet-hours kind and its deadline to the code that queues and sends it.

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::{Channel, Kind, Language, Outgoing, render};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::emergency::{Hazard, quem_word, strip_addresses};
use crate::models::{self, IntakeError};
use crate::rules::{SAFETY_TEMPLATE, fold, language_code, language_from_code, wanted_language};

/// How long after the homeowner's message the INT-004 text may take to go, at any hour (INT-004).
pub const SAFETY_WITHIN: SignedDuration = SignedDuration::from_mins(5);

/// The stored row that keeps the language of a warning shown on the page (`en` or `es`, D-7628).
const SAFETY_LANGUAGE: &str = "safety_language";
/// Spanish 911-list stems (INT-002, D-7628), folded: a word that starts with one.
const HAZARD_ES_STEMS: &[&str] = &[
    "huel", "olor", "fuga", "silb", "sise", "chifl", "incendi", "chisp", "atrapad", "lastim",
    "desmay", "aplast",
];
/// Spanish 911-list words, folded and whole. `escape`, `sale`, `gas`, `detector` and `pita` are left
/// out: they are English words too ([`HAZARD_ES_PHRASES`] reads the first two beside gas).
const HAZARD_ES: &[&str] = &[
    "propano",
    "humo",
    "fuego",
    "llamas",
    "podrido",
    "suena",
    "sonando",
    "alarma",
    "caido",
    "escapa",
    "escapando",
    "herido",
    "herida",
    "heridos",
    "sangrando",
    "inconsciente",
    "encerrado",
    "encerrada",
    "atorado",
    "atorada",
    "respira",
    "ambulancia",
    "ahogando",
    "electrocuto",
    "electrocutado",
    "electrocutada",
    "sangre",
    "encima",
    "cayo",
    "mueve",
    "sacar",
    "aplastando",
    "descarga",
    "cabeza",
    "hijo",
    "hija",
    "esposo",
    "esposa",
    "abuelo",
    "abuela",
    "vecino",
    "vecina",
    "debajo",
    "perro",
    "gato",
    "pierna",
    "brazo",
    "alacran",
    "atropellaron",
];
/// INT-002's Spanish phrases of words that are English apart.
const HAZARD_ES_PHRASES: &[&str] = &["escape de gas", "sale gas"];
/// English 911-list stems, and whole words of an English report: beside one, a lone Spanish word is
/// a name ("gas smell at Fuego restaurant") or the writer mixes both, and English stays.
const ENGLISH_STEMS: &[&str] = &[
    "leak", "hiss", "whistl", "smell", "stink", "fume", "smok", "flame", "burn", "spark", "rotten",
    "sulfur", "sulphur",
];
const ENGLISH: &[&str] = &[
    "fire", "odor", "odour", "alarm", "line", "wire", "going", "sounding", "ringing", "loud",
    "down", "the", "is", "at",
];

/// The language of the INT-004 text only (D-7628): Spanish when the conversation is `stored` as
/// Spanish, when the message reads as Spanish ([`wanted_language`], D-065), or when it has one
/// Spanish 911-list word and no English one, since "huele a gas" is too short for D-065's two
/// words. Street addresses are taken out first, as the 911 list does, so "Smoketree Ave" is not
/// "smoke". Every other text keeps D-065's rule.
#[must_use]
pub fn safety_language(
    words: &str,
    ai_spanish: Option<bool>,
    stored: Option<Language>,
) -> Language {
    if stored == Some(Language::Es) || wanted_language(words, ai_spanish) == Language::Es {
        return Language::Es;
    }
    let folded = fold(&strip_addresses(words));
    let any = |found: &dyn Fn(&str) -> bool| folded.split(' ').any(found);
    if any(&|w| ENGLISH.contains(&w) || ENGLISH_STEMS.iter().any(|s| w.starts_with(s))) {
        return Language::En;
    }
    let padded = format!(" {folded} ");
    let phrase = |p: &&str| padded.contains(&format!(" {p} "));
    let stem = |w: &str| HAZARD_ES_STEMS.iter().any(|s| w.starts_with(s));
    if HAZARD_ES_PHRASES.iter().any(phrase)
        || any(&|w| HAZARD_ES.contains(&w) || stem(w) || quem_word(w))
    {
        Language::Es
    } else {
        Language::En
    }
}

/// Request `id`'s language, `None` when there is no such request: a 911 text never fails for want
/// of a language (INT-004).
pub(crate) async fn stored_language(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<Language>, IntakeError> {
    let row = models::conversation(db, id).await?;
    Ok(row.map(|row| language_from_code(&row.language)))
}

/// The language the page repeats request `id`'s INT-004 warning in: the shown warning's when it was
/// kept ([`keep_page_language`]), else the request's (D-7628).
pub(crate) async fn page_warning_language(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Language, IntakeError> {
    if let Some(code) = models::latest_answer(db, id, SAFETY_LANGUAGE).await? {
        return Ok(language_from_code(&code));
    }
    Ok(stored_language(db, id).await?.unwrap_or(Language::En))
}

/// The template of the INT-004 text request `id`'s hold still waits on, so the page repeats the words
/// it showed (D-7690).
pub(crate) async fn waiting_template(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<&'static str, IntakeError> {
    let events = models::events(db, id).await?;
    let mut waiting = events.iter().rev();
    let held = waiting.find(|e| e.text_queued_at.is_some() && e.safe_at.is_none());
    Ok(event_template(held))
}

/// The template of the 911 text sent for `event`; the general one when there is none.
fn event_template(event: Option<&models::EmergencyEventRow>) -> &'static str {
    event
        .and_then(|e| Hazard::from_code(&e.matched))
        .map_or(SAFETY_TEMPLATE, Hazard::template)
}

/// The template of the INT-004 text that inbound text `inbox` of vault contact `contact` got in her
/// open request, for the words read to the owner before the bridged call (OPS-028, D-7690); the
/// general one when no request holds it.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn safety_template_of(
    db: &mut PgConnection,
    contact: Uuid,
    inbox: Uuid,
) -> Result<&'static str, IntakeError> {
    let Some(id) = models::open_conversation(db, contact).await? else {
        return Ok(SAFETY_TEMPLATE);
    };
    let events = models::events(db, id).await?;
    Ok(event_template(events.iter().find(|e| e.inbox_id == inbox)))
}

/// The language of the open request of the homeowner with vault contact `contact`, if she has one,
/// for the 911 follow-up while her line is paused (INT-004, TXT-023, D-7628).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn open_request_language(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Option<Language>, IntakeError> {
    match models::open_conversation(db, contact).await? {
        Some(id) => stored_language(db, id).await,
        None => Ok(None),
    }
}

/// Keeps `language`, which the INT-004 warning is shown in on request `id`'s page now, when the page
/// would repeat it in another one until SAFE (`web_dispatch::finish`, D-7628).
pub(crate) async fn keep_page_language(
    db: &mut PgConnection,
    id: Uuid,
    language: Language,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if page_warning_language(db, id).await? == language {
        return Ok(());
    }
    models::insert_plain(db, id, (SAFETY_LANGUAGE, language_code(language)), at).await
}

/// The INT-004 text in `language`, exactly as its template holds it (INT-004, D-436). The Spanish
/// template is marked to stay on, so a Spanish-language match gets the Spanish text even while
/// Spanish conversations are off (TXT-039, D-492).
///
/// # Errors
///
/// [`IntakeError::Template`] if the compiled-in templates are broken.
pub fn safety_text(language: Language) -> Result<String, IntakeError> {
    render(SAFETY_TEMPLATE, language, false, &[])
        .map(|text| text.body)
        .map_err(|_| IntakeError::Template)
}

/// The quiet-hours view of the INT-004 text to `phone` (`+1` number): kind
/// [`Kind::Safety911`], which QH-004 lets through at any hour, so the text is never held for the
/// morning (INT-004).
#[must_use]
pub fn safety_outgoing(phone: &str) -> Outgoing<'_> {
    Outgoing {
        phone,
        kind: Kind::Safety911,
        channel: Channel::Text,
        emergency_job: true,
        after_hours_business: false,
        emergency_emails: false,
    }
}

/// Whether a safety text sent at `sent_at` for a message received at `received_at` went within
/// [`SAFETY_WITHIN`] (INT-004); a late or not-yet-sent text is the caller's to alert on.
#[must_use]
pub fn sent_in_time(received_at: Timestamp, sent_at: Timestamp) -> bool {
    let took = sent_at.duration_since(received_at);
    took >= SignedDuration::ZERO && took <= SAFETY_WITHIN
}
