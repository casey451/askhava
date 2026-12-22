//! INT-043's one intake order for the four text paths, and the steps of it that write the card's
//! facts (T162; INT-043, TXT-041, INT-041, INT-029, PRIV-008, CARD-007; D-446, D-460, D-2330,
//! D-3189).
//!
//! [`order`] is the "Intake order" table of `docs/spec/intake.md` as data: regular, urgent, 911
//! list and night (web chat is T103's, D-491). `conversation::after_questions` reads its steps 9
//! to 11 from here. Step 4 is T251's `zip_step` (INT-049, D-1521).
//!
//! The database steps: [`keep_words`] stores each describing text's words through
//! `quotes::api::keep_description` after scrubbing the already-scrubbed words again (it can only
//! remove more, D-3118); [`answer_narrowing`] stores a trade answer and, in its transaction, the
//! narrowing facts row (a refused row is logged with IDs only and changes nothing, D-2330);
//! [`show_built_card`] builds the step-12 card from her stored words, stores it with `keep_card`
//! and shows it in one transaction; [`choose_with_card`] stores the emergency path's card before
//! `answer_choice` can release the job (INT-029); [`spanish_line`] sends TXT-041's line once;
//! [`ask_last_question`] asks step 11, the name and address, once per request (INT-027, D-3702).
//! [`bank_turn`] is step 8 for `order_dispatch` (T672, D-4360): `BankRun` cannot be rebuilt from
//! rows, so each text replays the job's stored `bank.<question ID>` answers (`bank.<job, 32
//! hex>.<question ID>` for a request's later job, D-5553) AI-off, keyed on the question ID,
//! hears the reply and stores its answer through [`answer_narrowing`]; [`answer_day`] stores the
//! day after "By a certain day" (INT-030, D-4831).
//! No raw words are stored and none go into a log line.

use askhava_ai::api::WriteSources;
use askhava_catalog::api::question_bank;
use askhava_jobs::api::{FactsError, Recorded as Facts, record_job_facts};
use askhava_messaging::api::Language;
use askhava_privacy::api::{CommonWords, Known, NameMemory, ScrubbedText, scrub};
use askhava_quotes::api::{
    CardFacts, CardParts, DEFAULT_MIN_WORDS, JobCard, build_card, description, keep_card,
    keep_description,
};
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::conversation::{
    ADDRESS_CONTACT, Answer, NAME_ADDRESS_ASKED, Recorded, ask_name_address_with, queue_text,
    record_answer,
};
use crate::emergency::{Choice, choice};
use crate::handlers::PageReply;
use crate::models::{self, IntakeError};
use crate::question_bank::{AiTurn, BankRun, BankSettings, Given, Heard, NOT_SURE, Next, Prompt};
use crate::routing::{Sink, ToOutbox, ToPage};
use crate::rules::{Settings, wanted_language};
use crate::service::{Answered, Queued, TextIn, answer_choice};
use crate::summary_step::{Preview, Shown, card_digest, show_card};
use crate::zip_step::strip_zip;

/// TXT-041's fixed Spanish line, "Por ahora seguimos en inglés" (its Spanish stays on, D-492).
pub const SPANISH_NOT_YET_TEMPLATE: &str = "spanish_not_yet";

/// A text path of INT-043's "Intake order" table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path {
    /// No 911-list match, "How soon?" not Today.
    Regular,
    /// "Today, it's urgent" (INT-030 answer 1).
    Urgent,
    /// A 911-list match (INT-002).
    List911,
    /// 8 p.m. to 8 a.m. Arizona, with the night count N of INT-033.
    Night(u32),
}

/// One step of INT-043's order; [`Step::cites`] names the row holding its exact text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// 1: the first text in.
    FirstText,
    /// 2: the 911 check runs first, no match.
    SafetyCheck,
    /// 2: a match, the INT-004 text.
    SafetyText,
    /// 3: the first reply.
    FirstReply,
    /// 4 on the 911 path: SAFE first.
    Safe,
    /// 4: the ZIP and area check.
    Zip,
    /// 5: the trade check and coverage line.
    TradeCheck,
    /// 6: "How soon?".
    HowSoon,
    /// 7 at night: the night count first.
    NightCount,
    /// 7: emergency or regular.
    Choice,
    /// 8: the trade questions.
    TradeQuestions,
    /// 9: photos.
    Photos,
    /// 10: in design categories, look pictures and the concept image.
    Design,
    /// 11: first name and address.
    NameAddress,
    /// 12: the card shown, EDIT or SEND, the auto-send.
    CardShown,
    /// 13: cards out.
    CardsOut,
}

impl Step {
    /// The requirement the table cites for this step's text (INT-043).
    #[must_use]
    pub const fn cites(self) -> &'static str {
        match self {
            Self::FirstText => "CON-005",
            Self::SafetyCheck => "INT-002",
            Self::SafetyText => "INT-004",
            Self::FirstReply => "CON-031",
            Self::Safe => "INT-025",
            Self::Zip => "INT-022",
            Self::TradeCheck => "INT-016",
            Self::HowSoon => "INT-030",
            Self::NightCount => "INT-033",
            Self::Choice => "INT-006",
            Self::TradeQuestions => "INT-039",
            Self::Photos => "INT-044",
            Self::Design => "INT-045",
            Self::NameAddress => "INT-027",
            Self::CardShown => "INT-041",
            Self::CardsOut => "TXT-032",
        }
    }
}

/// INT-043, D-446, D-460: the steps of `path` in the table's order. `emergency` is her Emergency
/// choice; it counts only where the choice is offered (urgent, 911 list, night with N above 0),
/// and then the cards go at once and steps 8 to 11 follow them (INT-029). Step 10 applies only in
/// a design category (`conversation::after_questions`).
#[must_use]
pub fn order(path: Path, emergency: bool) -> Vec<Step> {
    let list = path == Path::List911;
    let mut steps = vec![Step::FirstText];
    steps.push(if list {
        Step::SafetyText
    } else {
        Step::SafetyCheck
    });
    steps.push(Step::FirstReply);
    if list {
        steps.push(Step::Safe);
    }
    steps.extend([Step::Zip, Step::TradeCheck, Step::HowSoon]);
    if let Path::Night(count) = path {
        steps.push(Step::NightCount);
        if count > 0 {
            steps.push(Step::Choice);
        }
    } else if path != Path::Regular {
        steps.push(Step::Choice);
    }
    let after = [
        Step::TradeQuestions,
        Step::Photos,
        Step::Design,
        Step::NameAddress,
    ];
    if emergency && steps.contains(&Step::Choice) {
        steps.push(Step::CardsOut);
        steps.extend(after);
    } else {
        steps.extend(after);
        steps.extend([Step::CardShown, Step::CardsOut]);
    }
    steps
}

/// PRIV-008, INT-041, D-3189, D-3118: stores the words of inbound `message` (a text describing
/// `job` of `request`: the opening text or an EDIT's reply) through `keep_description`, scrubbed
/// once more. `true` when stored, `false` for a repeat.
///
/// # Errors
///
/// [`IntakeError::Quotes`].
pub async fn keep_words(
    db: &mut PgConnection,
    (request, job): (Uuid, Uuid),
    message: Uuid,
    (words, at): (&str, Timestamp),
) -> Result<bool, IntakeError> {
    keep_description(db, (request, job), message, &scrubbed(words), at)
        .await
        .map_err(|_| IntakeError::Quotes)
}

/// `words` through the scrubber with the default common words and no known name (AI-002).
fn scrubbed(words: &str) -> ScrubbedText {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(words, &known, &mut NameMemory::default())
}

/// INT-049, AI-002, AI-028 (D-7601): `words` scrubbed, then with any ZIP cut, in that order: the
/// scrubber finds a street by its house number and a phone by its digits, which the cut may take.
pub(crate) fn without_zip(words: &str) -> String {
    strip_zip(scrubbed(words).as_str())
}

/// INT-029, INT-039, D-2330: stores a trade-question answer and, when it is stored, `job`'s
/// narrowing facts row (`category` and the remaining `candidates`) in the same transaction. A
/// row that does not narrow is refused by `jobs`, logged with the job ID only, and changes
/// nothing; the answer stays.
///
/// # Errors
///
/// [`IntakeError::Job`] for an unknown job or [`IntakeError::Database`]; nothing is kept.
pub async fn answer_narrowing(
    db: &mut PgConnection,
    answer: &Answer<'_>,
    (job, category, candidates): (Uuid, &str, &[String]),
) -> Result<Recorded, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let recorded = record_answer(&mut tx, answer).await?;
    if matches!(recorded, Recorded::Stored(_)) {
        narrow(&mut tx, job, (category, candidates)).await?;
    }
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(recorded)
}

/// D-2330: one narrowing row through `record_job_facts`; `true` when written.
async fn narrow(
    tx: &mut PgConnection,
    job: Uuid,
    (category, candidates): (&str, &[String]),
) -> Result<bool, IntakeError> {
    match record_job_facts(tx, job, category, candidates).await {
        Ok(done) => Ok(done == Facts::Written),
        Err(FactsError::NotFound) => Err(IntakeError::Job),
        Err(FactsError::Database) => Err(IntakeError::Database),
        Err(FactsError::Empty | FactsError::OtherCategory | FactsError::NotASubset) => {
            tracing::warn!(%job, "intake: a job facts row that does not narrow was refused");
            Ok(false)
        }
    }
}

/// The card of one job (INT-041, INT-029).
#[derive(Debug, Clone)]
pub struct CardIn {
    /// The request.
    pub conversation: Uuid,
    /// The job.
    pub job: Uuid,
    /// The card's parts from the stored answers; `description` is replaced by her stored words.
    pub parts: CardParts,
    /// The catalog category code.
    pub category: String,
    /// The remaining candidate job type codes.
    pub candidates: Vec<String>,
}

/// CARD-007, D-3189: builds the card from `quotes::api::description` and stores it with its digest
/// and facts in the caller's transaction.
async fn build_and_keep(
    tx: &mut PgConnection,
    card: &CardIn,
    emergency: bool,
    at: Timestamp,
) -> Result<JobCard, IntakeError> {
    let quotes = |_| IntakeError::Quotes;
    let words = description(tx, card.job).await.map_err(quotes)?;
    let mut parts = card.parts.clone();
    parts.description = words.map(|w| w.text()).unwrap_or_default();
    let built = build_card(&parts, DEFAULT_MIN_WORDS);
    let facts = CardFacts {
        category: card.category.clone(),
        candidates: card.candidates.clone(),
        emergency,
    };
    let ids = (card.conversation, card.job);
    let digest = card_digest(built.text());
    keep_card(tx, ids, &digest, &built, &facts, at)
        .await
        .map_err(quotes)?;
    Ok(built)
}

/// INT-027, INT-029, INT-043, D-238, D-437, D-3702: step 11, just before step 12's
/// [`show_built_card`]. Asks `ask_name_address` once per request, under the homeowner lock: only
/// in an open request with its consent record, no 911 text waiting for SAFE, this request's area
/// check done (a property stored since it opened), and no earlier ask or answer. `None` when
/// nothing is asked.
///
/// # Errors
///
/// `ask_name_address`'s errors or [`IntakeError::Database`]; nothing is kept on an error.
pub async fn ask_last_question(
    db: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    spanish_on: bool,
) -> Result<Option<Queued>, IntakeError> {
    ask_last_with(db, &ToOutbox(secret), request, spanish_on).await
}

/// INT-027: return the once-per-request last question to an authenticated page.
///
/// # Errors
/// As [`ask_last_question`], or a refused page session.
pub async fn ask_last_question_for_page(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
    spanish_on: bool,
) -> Result<Option<PageReply>, IntakeError> {
    ask_last_with(db, &ToPage(session), request, spanish_on).await
}

/// INT-027, INT-043, INT-049: same due check and homeowner lock for both transports.
async fn ask_last_with<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    spanish_on: bool,
) -> Result<Option<S::Out>, IntakeError> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Ok(None);
    };
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    models::lock_homeowner(&mut tx, homeowner).await?;
    let state = models::release_state(&mut tx, conversation).await?;
    if !state.consented || state.waiting_safe || !due_to_ask(&mut tx, conversation).await? {
        return Ok(None);
    }
    let asked = ask_name_address_with(&mut tx, sink, msg, conversation, spanish_on).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(asked)
}

/// Whether request `conversation` reached step 11 and was never asked it: a property of its
/// homeowner stored since the request opened (the area check, INT-049), and no
/// `name_address_asked` or `address_contact` row (INT-027, D-3702).
async fn due_to_ask(db: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.property p WHERE p.homeowner_id = c.homeowner_id
               AND p.created_at >= c.opened_at)
             AND NOT EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
               AND a.question_id IN ($2, $3)) AS "due!"
           FROM intake.conversation c WHERE c.id = $1"#,
        conversation,
        NAME_ADDRESS_ASKED,
        ADDRESS_CONTACT
    )
    .fetch_optional(db)
    .await
    .map(|due| due.unwrap_or(false))
    .map_err(|_| IntakeError::Database)
}

/// INT-041, CARD-007, D-3189: step 12. Builds and stores the card, then `show_card` shows it, in
/// one transaction, so every shown digest has a stored card. When nothing is texted (an emergency
/// job, no consent record, a card already approved) nothing is stored.
///
/// # Errors
///
/// [`IntakeError::Quotes`] or `show_card`'s errors; nothing is kept on an error.
pub async fn show_built_card(
    db: &mut PgConnection,
    secret: &SecretString,
    card: &CardIn,
    (link, wait, at): (&str, SignedDuration, Timestamp),
) -> Result<Shown, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let built = build_and_keep(&mut tx, card, false, at).await?;
    let preview = Preview {
        conversation: card.conversation,
        job: card.job,
        card: &built,
        link,
        wait,
        at,
    };
    let shown = show_card(&mut tx, secret, &preview).await?;
    if matches!(shown, Shown::Texted(_)) {
        tx.commit().await.map_err(|_| IntakeError::Database)?;
    }
    Ok(shown)
}

/// INT-041, D-5997: build and commit the page revision, without marking it shown or
/// starting a timer. The caller supplies the prepared card from the shared refusal check.
///
/// # Errors
/// Refused page session/contact or foreign job, or the card's storage errors.
pub async fn show_built_card_for_page(
    db: &mut PgConnection,
    (session, contact): (Uuid, Uuid),
    card: &CardIn,
    at: Timestamp,
) -> Result<Option<JobCard>, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let id = card.conversation;
    crate::web_dispatch::lock_page_turn(&mut tx, (session, id), contact).await?;
    if !models::request_jobs(&mut tx, id).await?.contains(&card.job) {
        return Err(IntakeError::UnknownRequest);
    }
    let state = models::release_state(&mut tx, id).await?;
    if state.emergency || state.waiting_safe || !state.consented {
        return Ok(None);
    }
    let built = build_and_keep(&mut tx, card, false, at).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(Some(built))
}

/// INT-029, INT-006, D-3189: the reply to the emergency-or-regular question. When it is a choice,
/// the card is built and stored first (the emergency mark only on the Emergency choice), then
/// `answer_choice` stores it and may release the job, all in one transaction.
///
/// # Errors
///
/// [`IntakeError::Quotes`] or `answer_choice`'s errors; nothing is kept on an error.
pub async fn choose_with_card(
    db: &mut PgConnection,
    msg: &TextIn<'_>,
    card: &CardIn,
) -> Result<Answered, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    if let Some(chosen) = choice(msg.inbound.words) {
        let emergency = chosen == Choice::Emergency;
        build_and_keep(&mut tx, card, emergency, msg.received_at).await?;
    }
    let answered = answer_choice(&mut tx, msg, card.conversation).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(answered)
}

/// TXT-041, TXT-039, D-492: while Spanish conversations are off, the request's first message
/// read as Spanish gets the one `spanish_not_yet` text after the first reply (whose sending opened
/// the request); once per request (the outbox key, TXT-011). `None` for any other message.
///
/// # Errors
///
/// [`IntakeError::Template`], [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub async fn spanish_line(
    db: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Option<Queued>, IntakeError> {
    let spanish = wanted_language(msg.inbound.words, msg.inbound.ai_spanish) == Language::Es;
    if settings.spanish_conversations_on || !spanish {
        return Ok(None);
    }
    let first = models::conversation(db, conversation).await?;
    if first.is_none_or(|c| c.first_inbox_id != msg.inbox_id) {
        return Ok(None);
    }
    let (contact, _) = models::recipient(db, conversation)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    let template = (SPANISH_NOT_YET_TEMPLATE, Language::Es);
    let queued = queue_text(db, secret, contact, template, &[conversation], false).await?;
    Ok(Some(queued))
}

/// The code-built template ID of a trade question's text (INT-039): its body is the bank
/// question's own `Prompt::render`, so no registry template holds it.
pub const TRADE_QUESTION_TEMPLATE: &str = "trade_question";
/// The question holding the day after "By a certain day" (INT-030, CARD-007).
pub(crate) const NEEDED_BY: &str = "needed_by";
/// The prefix of a stored trade-question answer's question ID (`bank.<question ID>`).
const BANK: &str = "bank.";
/// The weekdays read from the day answer as (stored code, phrase), English and Spanish (D-4831).
const DAYS: [(&str, &str); 21] = [
    ("mon", "monday"),
    ("mon", "mon"),
    ("mon", "lunes"),
    ("tue", "tuesday"),
    ("tue", "tue"),
    ("tue", "martes"),
    ("wed", "wednesday"),
    ("wed", "wed"),
    ("wed", "miércoles"),
    ("thu", "thursday"),
    ("thu", "thu"),
    ("thu", "jueves"),
    ("fri", "friday"),
    ("fri", "fri"),
    ("fri", "viernes"),
    ("sat", "saturday"),
    ("sat", "sat"),
    ("sat", "sábado"),
    ("sun", "sunday"),
    ("sun", "sun"),
    ("sun", "domingo"),
];

/// INT-030, CARD-007, INT-012, D-4831: stores her reply to the day question as [`NEEDED_BY`]: a
/// weekday's code (`wed`, the card's "Needed by Wed"), else the code `text` (her words stay in
/// the inbox). `false` only for an empty reply: the day is then asked again.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn answer_day(
    db: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    let mut answer = Answer {
        conversation,
        question: NEEDED_BY,
        options: Some(&DAYS),
        words: msg.inbound.words,
        reply: (msg.inbox_id, msg.received_at),
    };
    if record_answer(db, &answer).await? != Recorded::Unclear {
        return Ok(true);
    }
    answer.options = None;
    Ok(matches!(
        record_answer(db, &answer).await?,
        Recorded::Stored(_)
    ))
}

/// What one text did to the request's trade questions (INT-039).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BankTurn {
    /// Send this question: the next one, or the open one again after an unusable reply.
    Ask(Prompt),
    /// A gas (1) or burning (2) smell answer was stored: the caller sends the INT-004 text and
    /// holds the order until SAFE (INT-005).
    Safety(u32),
    /// The set is finished (or `MAX_ASKED` reached).
    Done,
}

/// D-5553: the question-ID prefix of `job`'s trade-question answers in request `conversation`:
/// [`BANK`] for the request's first job (`conversation.job_id`, or none yet), `bank.<job, 32
/// hex>.` for any later job (an INT-032 ALSO or SPLIT reply), so two jobs that both answer a
/// question (`details`) keep their own answer.
async fn bank_prefix(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
) -> Result<String, IntakeError> {
    let first = sqlx::query_scalar!(
        r#"SELECT (job_id IS NULL OR job_id = $2) AS "first!" FROM intake.conversation
           WHERE id = $1"#,
        conversation,
        job
    )
    .fetch_optional(db)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(match first {
        Some(false) => format!("{BANK}{}.", job.simple()),
        _ => BANK.to_owned(),
    })
}

/// CARD-023, INT-039, D-5553: the stored trade-question answers of `job` in request
/// `conversation` as (question ID, choice), oldest first, the `bank.` or `bank.<job hex>.` prefix
/// stripped (the first job's read leaves out every `bank.<hex>.` row). `job_answers` and
/// [`bank_turn`]'s replay both read through here.
pub(crate) async fn job_bank_answers(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
) -> Result<Vec<(String, String)>, IntakeError> {
    let prefix = bank_prefix(db, (conversation, job)).await?;
    let rows = sqlx::query!(
        r#"SELECT substr(question_id, length($2) + 1) AS "id!", choice AS "choice!"
           FROM intake.intake_answer
           WHERE conversation_id = $1 AND starts_with(question_id, $2) AND choice IS NOT NULL
             AND strpos(substr(question_id, length($2) + 1), '.') = 0
           ORDER BY answered_at, id"#,
        conversation,
        prefix
    )
    .fetch_all(db)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(rows.into_iter().map(|r| (r.id, r.choice)).collect())
}

/// INT-039, D-4360: walks `run` AI-off over the `stored` answers, each found by its question ID
/// (never by its place, so a stored AI follow-up the replay cannot ask shifts nothing), and
/// returns the first question with no stored answer.
fn replay(
    run: &mut BankRun<'_>,
    stored: &[(String, String)],
    (words, sources): (&str, &WriteSources<'_>),
) -> Next {
    loop {
        let next = run.next(words, &AiTurn::default(), sources);
        let Next::Ask(prompt) = &next else {
            return next;
        };
        let Some((_, choice)) = stored.iter().find(|(id, _)| *id == prompt.id) else {
            return next;
        };
        let said = if choice == "not_sure" {
            NOT_SURE[0]
        } else {
            choice
        };
        if run.hear(said) == Heard::Again {
            return next;
        }
    }
}

/// INT-039, INT-029, CARD-007, D-4360: one turn of step 8 for `job` of `conversation` in
/// `category` (its set, with the remaining `candidates`; `emergency` asks only the questions
/// marked for it, `spanish` the Spanish wording). The run is rebuilt by [`replay`]; with a `reply`
/// the open question hears it and the answer (the option number, `not_sure` or `text`) is stored
/// under `bank.<question ID>` (the request's first job) or `bank.<job, 32 hex>.<question ID>` (a
/// later job, D-5553) through [`answer_narrowing`]; then the next question is returned.
///
/// # Errors
///
/// [`IntakeError::Catalog`], [`IntakeError::Quotes`] or [`answer_narrowing`]'s errors.
pub(crate) async fn bank_turn(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    (category, candidates, (emergency, spanish)): (&str, &[String], (bool, bool)),
    reply: Option<&TextIn<'_>>,
) -> Result<BankTurn, IntakeError> {
    let bank = question_bank().map_err(|_| IntakeError::Catalog)?;
    let Some(set) = bank.sets.get(category) else {
        return Ok(BankTurn::Done);
    };
    let stored = job_bank_answers(db, (conversation, job)).await?;
    // OPS-040: record the set on opening, never infer a historical version
    // from a reply or from answers left by an earlier build.
    if reply.is_none() && stored.is_empty() {
        askhava_jobs::api::record_question_set(db, job, category, set.version)
            .await
            .map_err(|_| IntakeError::Database)?;
    }
    let kept = description(db, job).await;
    let words = kept.map_err(|_| IntakeError::Quotes)?;
    let words = words.map(|w| w.text()).unwrap_or_default();
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let scrubbed = scrub(&words, &known, &mut NameMemory::default());
    let sources = WriteSources {
        words: &scrubbed,
        answers: &[],
        photo_notes: &[],
        business_names: &[],
    };
    let mut run = BankRun::new(set, spanish, emergency, BankSettings::default());
    let next = replay(&mut run, &stored, (&words, &sources));
    let (Some(msg), Next::Ask(prompt)) = (reply, &next) else {
        return Ok(turn(next));
    };
    let heard = run.hear(msg.inbound.words);
    let Some((_, given)) = run.answers().last().filter(|_| heard != Heard::Again) else {
        return Ok(turn(next));
    };
    let ids = (conversation, job);
    store_given(db, ids, (&prompt.id, *given), (msg, category, candidates)).await?;
    Ok(match (heard, *given) {
        (Heard::Safety911, Given::Option(kind)) => BankTurn::Safety(kind),
        _ => turn(run.next(&words, &AiTurn::default(), &sources)),
    })
}

/// The run's next step as a [`BankTurn`].
fn turn(next: Next) -> BankTurn {
    match next {
        Next::Ask(prompt) => BankTurn::Ask(prompt),
        Next::Done => BankTurn::Done,
    }
}

/// INT-039, INT-012, CARD-007, D-5553: stores the answer `given` to bank question `id` of `job`
/// as its code (the option number, `not_sure` or `text`, never her words), under the job's
/// [`bank_prefix`], through [`answer_narrowing`].
async fn store_given(
    db: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    (id, given): (&str, Given),
    (msg, category, candidates): (&TextIn<'_>, &str, &[String]),
) -> Result<(), IntakeError> {
    let code = match given {
        Given::Option(n) => n.to_string(),
        Given::NotSure => "not_sure".to_owned(),
        Given::Text => "text".to_owned(),
    };
    let words = msg.inbound.words;
    let option = [(code.as_str(), words)];
    let question = format!("{}{id}", bank_prefix(db, (conversation, job)).await?);
    let answer = Answer {
        conversation,
        question: &question,
        options: (given != Given::Text).then_some(&option[..]),
        words,
        reply: (msg.inbox_id, msg.received_at),
    };
    answer_narrowing(db, &answer, (job, category, candidates)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    //! D-5553 (CARD-023, INT-039): a request's later job stores and replays its trade-question
    //! answers under `bank.<job, 32 hex>.<question ID>`, apart from the first job's. Fake data only.

    use askhava_jobs::api::create;
    use askhava_ops::api::Actor;
    use jiff::Timestamp;
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::{BankTurn, bank_turn, job_bank_answers};
    use crate::models::set_first_job;
    use crate::rules::Inbound;
    use crate::service::TextIn;

    const PLUMBING: &str = "plumbing_repair";

    async fn request_with_two_jobs(db: &mut PgConnection) -> (Uuid, Uuid, Uuid) {
        let homeowner = sqlx::query_scalar!(
            "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now()) RETURNING id",
            Uuid::from_u128(0x5553),
        )
        .fetch_one(&mut *db)
        .await
        .expect("homeowner");
        let request = sqlx::query_scalar!(
            "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
             consent_template, consent_sent_at, opened_at) VALUES ($1, 'en', gen_random_uuid(), \
             'consent_first', now(), now()) RETURNING id",
            homeowner,
        )
        .fetch_one(&mut *db)
        .await
        .expect("conversation");
        let mut jobs = [Uuid::nil(); 2];
        for job in &mut jobs {
            let at = Timestamp::now();
            *job = create(db, at, false, Actor::Homeowner(homeowner))
                .await
                .expect("job");
            set_first_job(db, request, *job).await.expect("request job");
        }
        (request, jobs[0], jobs[1])
    }

    async fn ask(db: &mut PgConnection, ids: (Uuid, Uuid), reply: Option<&TextIn<'_>>) -> String {
        let about = (PLUMBING, &[][..], (false, false));
        match bank_turn(db, ids, about, reply).await.expect("turn") {
            BankTurn::Ask(prompt) => prompt.id,
            other => panic!("expected a question, got {other:?}"),
        }
    }

    /// OPS-040: opening the first question captures this job's set even without a reply.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn opening_a_bank_records_the_set_only_for_that_job(pool: PgPool) {
        use askhava_jobs::api::{record_job_facts, report_facts};

        let mut db = pool.acquire().await.expect("db");
        let (request, first, second) = request_with_two_jobs(&mut db).await;
        ask(&mut db, (request, second), None).await;
        for job in [first, second] {
            record_job_facts(&mut db, job, PLUMBING, &["leak".to_owned()])
                .await
                .expect("facts");
        }
        let facts = report_facts(&mut db, &[first, second]).await.expect("read");
        let version = super::question_bank().expect("bank").sets[PLUMBING].version;
        assert_eq!(facts[&first].question_version, None);
        assert_eq!(facts[&second].question_version, Some(i64::from(version)));
    }

    /// D-5553: the second job's reply is stored under its own prefix and replayed for it only.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn a_later_job_stores_and_replays_its_own_bank_answers(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let (request, first, second) = request_with_two_jobs(&mut db).await;
        let opening = ask(&mut db, (request, second), None).await;
        let msg = TextIn {
            inbox_id: Uuid::from_u128(0x1),
            contact: Uuid::from_u128(0x5553),
            inbound: Inbound {
                words: "1",
                opt_out: false,
                help: false,
                emergency: false,
                ai_spanish: None,
            },
            received_at: Timestamp::now(),
        };
        let after = ask(&mut db, (request, second), Some(&msg)).await;
        let stored = sqlx::query_scalar!(
            "SELECT question_id FROM intake.intake_answer WHERE conversation_id = $1 \
             AND question_id LIKE 'bank.%'",
            request,
        )
        .fetch_all(&mut *db)
        .await
        .expect("rows");
        assert_eq!(stored, [format!("bank.{}.{opening}", second.simple())]);
        assert_ne!(after, opening);
        assert_eq!(ask(&mut db, (request, second), None).await, after);
        assert_eq!(ask(&mut db, (request, first), None).await, opening);
        let own = job_bank_answers(&mut db, (request, second))
            .await
            .expect("read");
        assert_eq!(own, [(opening, "1".to_owned())]);
        let none = job_bank_answers(&mut db, (request, first))
            .await
            .expect("read");
        assert!(none.is_empty());
    }
}
