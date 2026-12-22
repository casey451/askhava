//! The one walker of INT-043's order on the text paths after the consent text (D-4360, T671).
//!
//! `replies::reply_in` calls it last, inside the reply's transaction, only for a text that nothing
//! earlier ended and that moves on (no 911 text or alarm question opened, INT-004, INT-037).
//! Under `models::lock_homeowner` it reads where the request is from stored rows only ([`Place`]:
//! the `zip` asked rows, the property's `zip_property` link, the `trade_reading` rows,
//! the `trade_check` marker, the request's first job and a 911 text waiting for SAFE), and calls
//! the existing step functions; it never re-implements a step's rule.
//!
//! [`first_text`] stores up to two `trade_reading` rows, opens her first job at once ([`open_job`],
//! property `none`, no INT-009 lookup) when the text names a trade and opens a job (INT-007), keeps
//! its scrubbed words once through `order::keep_words` (PRIV-008), and asks the ZIP after the
//! consent text (CON-031). [`reply_step`] sends nothing for a request T856's guard refuses
//! (`consent_guard::may_queue`, CON-021, D-5848; CON-009) or while a 911 text waits for SAFE (INT-005). SAFE, and a reply that answered an open
//! INT-037 question (its `emergency_beep` row carries the reply's inbox ID), are never a step
//! answer: they go to the open step ([`ask_open_again`]: the ZIP question when never asked, its
//! text again with no row written when asked and her town is not stored, else nothing), so the one
//! ZIP re-ask is neither used nor renewed (D-4441). Any other reply asks the ZIP when it never was,
//! else is read by `zip_step::answer_zip`; once her town is stored the trade check tells the
//! coverage (`routing::apply` for a closed category, else `routing::tell_coverage` with
//! `quotes::api::pair_coverage`'s count). With no trade read, each later reply is the trade
//! answer (the ZIP reply itself too, "86403 my sink leaks"); its job opens through [`open_job`]
//! keyed with her new property, never `begin_job`; a reply naming no trade gets `trade_ask`,
//! asked twice at most, then nothing (D-4441). Step 11 (`order::ask_last_question`, once per request) is called last, only once step 5
//! told the coverage (the `trade_check` marker; D-3702, D-4441), and not in a turn that sent a
//! SPLIT offer ([`offered_now`]): it waits for her next reply, so SPLIT reaches [`second_job`].
//!
//! Steps 6 to 8 (T672, D-4360, D-4822): once step 5 told the coverage, [`open_step`] reads the
//! open step from the stored rows and [`ask_step`] asks it in the same turn (not in a SPLIT
//! offer's): "How soon?" (`service::ask_how_soon`), the day after answer 4, the emergency-or-regular
//! choice (`service::offer_emergency_choice`: at night the INT-033 count first, none offered at N
//! of 0), then the trade questions ([`questions`], `order::bank_turn`) and, when they are done,
//! step 11. Each later reply answers the open step ([`timing_answer`]: `service::answer_how_soon`,
//! `order::answer_day`, `order::choose_with_card` with the card it stores first, INT-029); an
//! unreadable one gets the question again. The choice is due after answer 1, or after any answer
//! but 4 when a 911 text was queued before it (INT-006); a 911 text queued later (a smell answer,
//! [`hold_911`]) holds the order until SAFE, which resumes at the open step ([`ask_open_again`]).
//! An Emergency choice stored before her town is released when the ZIP comes in ([`zip_answer`]).
//! TXT-041's Spanish line follows the first reply ([`first_text`]).
//!
//! Steps 9 and 10 (T675, D-4360, D-5251): when the trade questions are done, [`questions`] hands
//! the turn to `photos::photo_steps` (the photo ask, her YES or REMOVE for each stored photo, the
//! look questions of a `design: true` category), which calls step 11 once they end. A picture
//! text (its `photo_pending` marker, written by the inbound route) never moves them on; the
//! `intake.picture_text` task's photo step does (`picture_text.rs`). Her card carries only the
//! photos she confirmed (`photos::confirmed_photos`, INT-044, CARD-013).
//!
//! INT-032's two jobs (T711, D-4439, corrected by T717, D-4441): a first text whose two
//! `trade_reading` rows opened the first trade's job gets the `two_jobs` text once, right after
//! the first ZIP question in the same turn ([`ask_first_zip`]): at the first text on the clear
//! path, after SAFE or the INT-037 answer on the 911 and alarm paths, never during a SAFE hold.
//! [`second_job`] runs before the step's answer: SPLIT or DIVIDIR (`routing::is_split_reply`)
//! counts only as the first page or carrier reply after the turn that sent a SPLIT offer (its
//! [`SPLIT_OFFER`] marker, written beside the `trade_check` marker) and opens the offer's other
//! trade; ALSO or TAMBIÉN (`matching::starts_second`), never while the name-and-address question
//! is open, in a request whose two `trade_reading` rows came from its first text and whose second
//! trade has no job link yet, opens the second trade's job. Both open through [`open_job`] (ALSO
//! with property `none`, SPLIT keyed with her newest property; no INT-009 lookup, no INT-007 word
//! count), never `begin_job` (which refuses a one-word reply) or `routing::split_request`, answer
//! no step and get the open question again ([`ask_open_again`]); an ALSO's coverage line goes
//! through `routing::tell_coverage` at once when step 5 is done, else right after the first job's.
//! Any other ALSO or SPLIT goes on as any other reply; nothing is sent during a SAFE hold.
//!
//! Step 12 (T673, D-4360, D-4880, D-5039): `replies::answer_name_address` calls
//! [`show_card_step`] once her name and address are stored. It builds the card from her kept words
//! ([`card_in`]) and shows it through `order::show_built_card` (INT-041: the card text when it
//! fits 2 segments, else her page link), which queues the 30-minute `intake.card_timer`. It is
//! skipped, with nothing built, stored or sent, when the request has no job, step 5 never told
//! the coverage, the job was chosen as an emergency (its card went at the choice, INT-029), a 911
//! text waits for SAFE or T856's guard refuses the request; any failure after that is an error. While a
//! card row exists the next reply goes to [`card_answer`] before any other step: a shown card to
//! `summary_step::answer_card` (EDIT or SEND; any other reply sends nothing and the timer goes
//! on), and the reply after EDIT is kept through `order::keep_words` (PRIV-008) and the new card
//! shown. [`ask_open_again`] shows a shown, waiting card again ([`card_again`]).
//! When her name and address were stored during a SAFE hold, so no card was shown, SAFE shows it
//! for the first time ([`card_first`], D-5041); START never does.
//!
//! The trade questions (T716, D-4441, D-4602, D-4777): every keyword pair of the first text (or of
//! a trade answer) is stored as one set of `job_type.<trade>` step markers, codes only
//! ([`store_pairs`]), and step 5, the card and the trade questions read the newest set back
//! ([`stored_pairs`], [`rebuilt`], [`final_pairs`]); "Which fits best?" ([`fit_turn`]) comes
//! before the coverage line when `matching::candidates` calls for it, and the count carries the
//! pairs, each under its own trade's license. A two-word first text naming a trade has its
//! scrubbed words held under the request's own ID until the ZIP's turn keeps them for its job
//! ([`keep_held_words`], D-5400).
//!
//! What the AI reads at step 5 (D-7601; INT-049, AI-028): a first text of more than two words
//! naming no keyword trade is held the same way, any ZIP cut ([`read_first`]). The hand-off holds
//! that description and the reply's words less any ZIP ([`named_trade`]), so a bare ZIP with
//! nothing held makes no call. The hold becomes the job's kept words when the trade answer opens
//! the job (LIC-017 reads them), and `models::close_request` deletes the hold
//! of a request that opened no job.
//!
<<<<<<< HEAD
//! The second opinion (D-7602; INT-013, INT-015, INT-040): with a keyword trade read, step 5 first
//! passes `trade_opinion::gate`, which hands her kept words to the AI once per request and asks the
//! numbered trade question when the AI is sure of another trade, before any job type question,
//! coverage line, card or release.
//!
//! A ZIP reply, a trade answer, a trade question's reply, a "Which fits best?" reply, ALSO or SPLIT is never kept as words
=======
//! A ZIP reply, a trade answer, a "Which fits best?" reply, ALSO or SPLIT is never kept as words
>>>>>>> origin/main
//! (INT-049). No words or ZIP are logged.

use std::collections::BTreeMap;

use askhava_catalog::api::category;
use askhava_core::api::{Claimed, HandlerError, NewTask, arizona, enqueue as enqueue_task};
use askhava_jobs::api::{JobStatus, create, current, job_number};
use askhava_messaging::api::Language;
use askhava_ops::api::Actor;
use askhava_quotes::api::{
    CardFacts, CardParts, Danger, Place as Site, Timing, card_pool, description, pair_coverage,
    purge_job_text,
};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use askhava_messaging::api::render;

use askhava_quotes::api::Coverage;

use crate::consent_guard::{TextKind, may_queue};
use crate::conversation::{ADDRESS_CONTACT, name_address_open, queue_text};
use crate::emergency::{self, Hazard, Urgency};
use crate::handlers::{PageReply, page_reply, queue_body, schedule_no_reply};
use crate::matching::{
    Candidates, FitStep, KeywordReading, PairKind, Reading, candidates, job_types_of,
    keyword_reading, pair_kind, starts_second, stored_job_types_of, trade_label,
};
use crate::models::{self, IntakeError, Warned};
use crate::order::{
    BankTurn, CardIn, NEEDED_BY, TRADE_QUESTION_TEMPLATE, answer_day, bank_turn, choose_with_card,
    keep_words, show_built_card, spanish_line, without_zip,
};
use crate::photos::{PhotoJob, confirmed_photos, photo_steps, picture_request};
use crate::question_bank::starts_now;
use crate::refusal_inputs::move_states;
use crate::replies::quote_link;
use crate::routing::{
    LinkedOutbox, NOT_COVERED_KIND, Outcome, Request, Routing, SPLIT_TEMPLATE, ToPage, apply,
    apply_for_page, apply_job, is_split_reply, route, tell_coverage, tell_coverage_for_page,
    tell_linked_coverage, trade_is_open,
};
use crate::routing_confidence::after_fit;
use crate::rules::{
    JOIN_SHARE_PERCENT, JOIN_WINDOW, SAFETY_TEMPLATE, Settings, Then, follow_up_joins, opens_job,
};
use crate::service::{
    Handled, NEEDED_BY_TEMPLATE, Queued, Screened, TextIn, Trade, answer_how_soon, ask_how_soon,
    offer_emergency_choice, release_emergency, request_language, start_hold, warning,
};
use crate::summary_step::{
    AUTO_SEND_AFTER, CardStep, Shown, answer_card, card_reply, card_timer_step, parse as timer_of,
};
use crate::trade_opinion::{self, Gate};
use crate::zip_step::{
    ZIP_AGAIN_TEMPLATE, ZIP_QUESTION_TEMPLATE, ZipPlace, ZipStep, answer_zip, answer_zip_for_page,
    ask_zip, ask_zip_for_page, read_zip, zip_body,
};

/// One stored candidate: (catalog category ID, job type label) (D-4602).
pub(crate) type Pair = (String, String);

/// The step-marker question holding one trade the keyword reading named (codes only, at most two,
/// first-named first).
pub(crate) const TRADE_READING: &str = "trade_reading";
/// The step-marker question written once the trade check told her the coverage (INT-017).
const TRADE_CHECK: &str = "trade_check";
/// The INT-037 answer row `service::clear_reply` writes, keyed with the answering reply's inbox ID.
const BEEP_ANSWER: &str = "emergency_beep";
/// A first message's trades kept as `trade_reading` rows (INT-032: at most two jobs).
const MAX_TRADES: usize = 2;
/// The INT-032 "That's 2 jobs" text a first message naming two trades gets (T711).
pub(crate) const TWO_JOBS_TEMPLATE: &str = "two_jobs";
/// The step marker written when the trade check sent the SPLIT offer; its choice is the trade
/// SPLIT would open (INT-032, D-1020).
const SPLIT_OFFER: &str = "split_offer";
/// The row `conversation::hear` writes for each reply heard in a request, keyed with its inbox ID.
const HEARD: &str = "heard";
/// The answer row `service::answer_how_soon` writes: the INT-030 urgency code.
const HOW_SOON: &str = "how_soon";
/// The answer row of the INT-006 choice (`service::answer_choice`, or regular at a night count of 0).
pub(crate) const CHOICE: &str = "emergency_choice";
/// The card state `summary_step::answer_card` stores on EDIT: the next reply says what to change.
const CARD_EDIT: &str = "edit";
const CARD_SENT: &str = "sent.";
/// [`run_card_timer_next_at`]'s fixed error sentences.
const TIMER_BAD_PAYLOAD: &str = "bad intake card timer payload";
const TIMER_FAILED: &str = "the intake card timer failed";
/// The prefix of the card state `summary_step::show_card` stores for a shown card.
const CARD_SHOWN: &str = "shown.";
/// The step-marker question prefix of one stored (trade, job type) pair, `job_type.<trade>`, its
/// choice the folded label (D-4602, D-4618).
pub(crate) const JOB_TYPE: &str = "job_type.";
/// INT-040: the clarification wait is separate from the historical confidence marker.
const JOB_UNSURE: &str = "job_unsure";
const WAITING: &str = "waiting";
/// The step marker of "Which fits best?": `asked` at each asking, then `chosen` or `kept`.
pub(crate) const WHICH_FITS: &str = "which_fits";
/// The step marker written at each asking of `trade_ask`.
const TRADE_ASK: &str = "trade_ask";
/// The choice of an asking marker.
pub(crate) const ASKED: &str = "asked";
/// The [`WHICH_FITS`] choice once she chose one job type (INT-014).
pub(crate) const CHOSEN: &str = "chosen";
/// "Which fits best?" with its numbered options (INT-014, T716).
pub const WHICH_FITS_TEMPLATE: &str = "which_fits";
/// The one question asked at step 5 when her words named no trade (D-4441, T716).
pub const TRADE_ASK_TEMPLATE: &str = "trade_ask";

/// Where request `conversation` is in the order, read from its stored rows.
#[derive(Clone)]
pub(crate) struct Place {
    pub(crate) homeowner: Uuid,
    open: bool,
    pub(crate) job: Option<Uuid>,
    zip_asked: bool,
    pub(crate) town: Option<String>,
    pub(crate) zip: Option<String>,
    pub(crate) trades: Vec<String>,
    pub(crate) told: bool,
    waiting_safe: bool,
    pub(crate) job_trades: Vec<String>,
}

/// Reads [`Place`] for `conversation`; `None` for an unknown request. INT-049: a property
/// timestamp alone cannot establish ZIP completion. For requests predating the property
/// link, keep the old lookup only when this request already reached the trade check.
pub(crate) async fn place(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Option<Place>, IntakeError> {
    sqlx::query_as!(
        Place,
        r#"SELECT c.homeowner_id AS homeowner, c.closed_at IS NULL AS "open!", c.job_id AS job,
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
               AND a.question_id = 'zip') AS "zip_asked!",
             p.town AS "town?", p.zip AS "zip?",
             ARRAY(SELECT a.choice FROM intake.intake_answer a WHERE a.conversation_id = c.id
               AND a.question_id = $2 AND a.choice IS NOT NULL
               ORDER BY a.answered_at, a.id) AS "trades!: Vec<String>",
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
               AND a.question_id = $3) AS "told!",
             EXISTS (SELECT 1 FROM intake.emergency_event e WHERE e.conversation_id = c.id
               AND e.text_queued_at IS NOT NULL AND e.safe_at IS NULL) AS "waiting_safe!",
             ARRAY(SELECT split_part(a.question_id, '.', 2) FROM intake.intake_answer a
               WHERE a.conversation_id = c.id AND a.question_id LIKE 'job.%')
               AS "job_trades!: Vec<String>"
           FROM intake.conversation c
           LEFT JOIN LATERAL (SELECT a.choice::uuid AS property_id FROM intake.intake_answer a
             WHERE a.conversation_id = c.id AND a.question_id = 'zip_property'
             ORDER BY a.answered_at DESC, a.id DESC LIMIT 1) z ON true
           LEFT JOIN LATERAL (SELECT q.town, q.zip FROM intake.property q
             WHERE q.homeowner_id = c.homeowner_id AND
               (q.id = z.property_id OR (z.property_id IS NULL AND q.created_at >= c.opened_at
                 AND EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = c.id
                   AND (a.question_id IN ($3, 'trade_ask', 'which_fits')
                     OR a.question_id LIKE 'ai_turn.%'))))
             ORDER BY q.created_at DESC, q.id DESC LIMIT 1) p ON true
           WHERE c.id = $1"#,
        conversation,
        TRADE_READING,
        TRADE_CHECK
    )
    .fetch_optional(db)
    .await
    .map_err(|_| IntakeError::Database)
}

/// Locks the request's homeowner and reads its [`Place`]; `None` for a closed or unknown request.
async fn locked(db: &mut PgConnection, conversation: Uuid) -> Result<Option<Place>, IntakeError> {
    let Some((homeowner, true)) = models::conversation_state(db, conversation).await? else {
        return Ok(None);
    };
    models::lock_homeowner(db, homeowner).await?;
    Ok(place(db, conversation).await?.filter(|p| p.open))
}

/// CON-031, INT-043, PRIV-008, INT-007, INT-009, TXT-041: the first text of a new request, after
/// the consent text (and the 911 text or alarm question), as the module comment says: TXT-041's
/// Spanish line once, then the ZIP question. Its texts join `handled`'s.
///
/// # Errors
///
/// `ask_zip`'s, `keep_words`'s, [`IntakeError::Job`] or [`IntakeError::Database`].
pub(crate) async fn first_text(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    handled: &mut Handled,
    settings: Settings,
) -> Result<(), IntakeError> {
    let Some(conversation) = handled
        .conversation
        .filter(|_| handled.then == Then::FirstQuestion)
    else {
        return Ok(());
    };
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(());
    };
    let emergency = matches!(handled.screened, Screened::Matched(_));
    read_first(tx, (msg, conversation), place.homeowner, emergency).await?;
    let line = spanish_line(tx, secret, (msg, conversation), settings).await?;
    handled.texts.extend(line);
    if handled.screened == Screened::Clear {
        let asked = ask_first_zip(tx, &TextSink(secret), (msg, conversation), settings).await?;
        handled.texts.extend(asked);
    }
    crate::request_wait::schedule(tx, conversation).await?;
    Ok(())
}

/// Transport choice for shared ZIP/trade steps. Neither output changes the other transport.
pub(crate) trait Templated {
    fn template(&self) -> &'static str;
}
impl Templated for Queued {
    fn template(&self) -> &'static str {
        self.template
    }
}
impl Templated for PageReply {
    fn template(&self) -> &'static str {
        self.template
    }
}
pub(crate) trait Seam {
    type Out: Templated;
    const PAGE: bool;
    /// The web chat session of the page sink; `None` for texts (the AI hand-off's scope, D-7308).
    fn page_session(&self) -> Option<Uuid>;
    async fn zip_question(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Self::Out, IntakeError>;
    async fn zip_reply(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<ZipStep<Self::Out>, IntakeError>;
    async fn coverage(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Coverage, Uuid),
        r: &Routing<'_>,
        linked: bool,
    ) -> Result<Option<Self::Out>, IntakeError>;
    async fn apply(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Outcome),
        r: &Routing<'_>,
        linked: Option<Uuid>,
    ) -> Result<Option<Self::Out>, IntakeError>;
    async fn body(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        template: &'static str,
        body: &str,
    ) -> Result<Self::Out, IntakeError>;
    async fn template(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: (&'static str, Language),
        on: bool,
    ) -> Result<Self::Out, IntakeError>;
}
struct TextSink<'a>(&'a SecretString);
struct PageSink(Uuid);
impl Seam for TextSink<'_> {
    type Out = Queued;
    const PAGE: bool = false;
    fn page_session(&self) -> Option<Uuid> {
        None
    }
    async fn zip_question(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Queued, IntakeError> {
        ask_zip(tx, self.0, r, s).await
    }
    async fn zip_reply(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<ZipStep<Queued>, IntakeError> {
        answer_zip(tx, self.0, r, s).await
    }
    async fn coverage(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Coverage, Uuid),
        r: &Routing<'_>,
        linked: bool,
    ) -> Result<Option<Queued>, IntakeError> {
        if linked {
            tell_linked_coverage(tx, self.0, t, r).await
        } else {
            tell_coverage(tx, self.0, t, r).await
        }
    }
    async fn apply(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Outcome),
        r: &Routing<'_>,
        linked: Option<Uuid>,
    ) -> Result<Option<Queued>, IntakeError> {
        if let Some(job) = linked {
            let sink = LinkedOutbox {
                secret: self.0,
                job,
            };
            return apply_job(tx, &sink, (t.0, t.1, job), r).await;
        }
        apply(tx, self.0, t, r).await
    }
    async fn body(
        &self,
        tx: &mut PgConnection,
        (msg, id): (&TextIn<'_>, Uuid),
        template: &'static str,
        body: &str,
    ) -> Result<Queued, IntakeError> {
        queue_body(
            tx,
            self.0,
            (msg.contact, template),
            &[id, msg.inbox_id],
            body,
        )
        .await
    }
    async fn template(
        &self,
        tx: &mut PgConnection,
        (msg, id): (&TextIn<'_>, Uuid),
        t: (&'static str, Language),
        on: bool,
    ) -> Result<Queued, IntakeError> {
        queue_text(tx, self.0, msg.contact, t, &[id, msg.inbox_id], on).await
    }
}
impl Seam for PageSink {
    type Out = PageReply;
    const PAGE: bool = true;
    fn page_session(&self) -> Option<Uuid> {
        Some(self.0)
    }
    async fn zip_question(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<PageReply, IntakeError> {
        ask_zip_for_page(tx, self.0, r, s).await
    }
    async fn zip_reply(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<ZipStep<PageReply>, IntakeError> {
        answer_zip_for_page(tx, self.0, r, s).await
    }
    async fn coverage(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Coverage, Uuid),
        r: &Routing<'_>,
        _linked: bool,
    ) -> Result<Option<PageReply>, IntakeError> {
        tell_coverage_for_page(tx, self.0, t, r).await
    }
    async fn apply(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Outcome),
        r: &Routing<'_>,
        linked: Option<Uuid>,
    ) -> Result<Option<PageReply>, IntakeError> {
        if let Some(job) = linked {
            return apply_job(tx, &ToPage(self.0), (t.0, t.1, job), r).await;
        }
        apply_for_page(tx, self.0, t, r).await
    }
    async fn body(
        &self,
        tx: &mut PgConnection,
        (_, id): (&TextIn<'_>, Uuid),
        template: &'static str,
        body: &str,
    ) -> Result<PageReply, IntakeError> {
        page_reply(tx, (id, self.0), (template, body.to_owned())).await
    }
    async fn template(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: (&'static str, Language),
        on: bool,
    ) -> Result<PageReply, IntakeError> {
        let body = render(t.0, t.1, on, &[])
            .map_err(|_| IntakeError::Template)?
            .body;
        self.body(tx, r, t.0, &body).await
    }
}

/// INT-030, INT-006, INT-039: transport-specific operations of the shared timing walker.
trait TimingSink: Seam {
    async fn soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Self::Out, IntakeError>;
    async fn answer_soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<(Vec<Self::Out>, bool), IntakeError>;
    async fn choice(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<Vec<Self::Out>, IntakeError>;
    async fn hold(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
        kind: u32,
    ) -> Result<Vec<Self::Out>, IntakeError>;
    async fn photos(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        about: PhotoJob<'_>,
        hear: bool,
    ) -> Result<Vec<Self::Out>, IntakeError>;
}
impl TimingSink for TextSink<'_> {
    async fn soon(
        &self,
        tx: &mut PgConnection,
        (msg, id): (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Queued, IntakeError> {
        ask_how_soon(tx, self.0, msg, id, s).await
    }
    async fn answer_soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<(Vec<Queued>, bool), IntakeError> {
        let a = answer_how_soon(tx, self.0, r, t, s).await?;
        Ok((a.texts, a.read.is_some()))
    }
    async fn choice(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<Vec<Queued>, IntakeError> {
        offer_emergency_choice(tx, self.0, r, t, s).await
    }
    async fn hold(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        _: Settings,
        kind: u32,
    ) -> Result<Vec<Queued>, IntakeError> {
        Ok(hold_911(tx, self.0, r, kind).await?.into_iter().collect())
    }
    async fn photos(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        about: PhotoJob<'_>,
        hear: bool,
    ) -> Result<Vec<Queued>, IntakeError> {
        photo_steps(tx, self.0, r, about, hear).await
    }
}
impl TimingSink for PageSink {
    async fn soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<PageReply, IntakeError> {
        crate::service::ask_how_soon_for_page(tx, (self.0, r.1), r.0, s).await
    }
    async fn answer_soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<(Vec<PageReply>, bool), IntakeError> {
        let a = crate::service::answer_how_soon_for_page(tx, (self.0, r.1), r.0, (t, s)).await?;
        Ok((a.replies, a.read.is_some()))
    }
    async fn choice(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<Vec<PageReply>, IntakeError> {
        crate::service::offer_emergency_choice_for_page(tx, (self.0, r.1), r.0, (t, s)).await
    }
    async fn hold(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        _: Settings,
        kind: u32,
    ) -> Result<Vec<PageReply>, IntakeError> {
        Ok(vec![hold_911_for_page(tx, (self.0, r.1), r.0, kind).await?])
    }
    async fn photos(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        about: PhotoJob<'_>,
        hear: bool,
    ) -> Result<Vec<PageReply>, IntakeError> {
        crate::photos::page_photo_steps(tx, self.0, r, about, hear).await
    }
}

/// INT-043: first verified page description; no SMS dispatch.
pub(crate) async fn first_for_page(
    tx: &mut PgConnection,
    session: Uuid,
    r: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    let place = locked(tx, r.1).await?.ok_or(IntakeError::UnknownRequest)?;
    read_first(tx, r, place.homeowner, false).await?;
    let replies = ask_first_zip(tx, &PageSink(session), r, settings).await?;
    crate::request_wait::schedule(tx, r.1).await?;
    Ok(replies)
}

/// INT-043: continue after coverage, or re-show an open question without hearing an answer.
pub(crate) async fn page_steps(
    tx: &mut PgConnection,
    session: Uuid,
    r: (&TextIn<'_>, Uuid),
    settings: Settings,
    again: bool,
) -> Result<Vec<PageReply>, IntakeError> {
    let Some(place) = locked(tx, r.1).await? else {
        return Ok(Vec::new());
    };
    if place.waiting_safe {
        return Ok(Vec::new());
    }
    let sink = PageSink(session);
    let again = again || answered_beep(tx, r).await?;
    if again {
        let mut replies = page_open_again(tx, &sink, r, &place, settings).await?;
        replies.extend(ask_once_told(tx, &sink, r, place.told, settings).await?);
        return Ok(replies);
    }
    if let Some(mut replies) = open_second_reply(tx, &sink, r, &place, settings).await? {
        let now = locked(tx, r.1).await?.ok_or(IntakeError::UnknownRequest)?;
        replies.extend(page_open_again(tx, &sink, r, &now, settings).await?);
        replies.extend(ask_once_told(tx, &sink, r, now.told, settings).await?);
        return Ok(replies);
    }
    if let Some(replies) = secondary_answer(tx, &sink, r, &place, settings).await? {
        return Ok(replies);
    }
    if place.told {
        return timing_answer(tx, &sink, r, &place, settings).await;
    }
    let mut replies = match (place.zip_asked, place.town.as_deref()) {
        (_, Some(town)) => {
            trade_check(
                tx,
                &sink,
                r,
                (&place, (town, place.zip.as_deref())),
                settings,
            )
            .await?
        }
        (false, None) => first_for_page(tx, session, r, settings).await?,
        (true, None) => zip_answer(tx, &sink, r, &place, settings).await?,
    };
    replies.extend(ask_once_told(tx, &sink, r, false, settings).await?);
    Ok(replies)
}

/// INT-043, D-6091, D-7602: the open question for a turn the caller rolls back (LIST, a retried
/// post): [`page_steps`] with `again`, but nothing while the reading of her description has not
/// been taken, so no AI step is handed off or taken in work that is undone.
pub(crate) async fn page_preview(
    tx: &mut PgConnection,
    session: Uuid,
    r: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if let Some(place) = place(tx, r.1).await?
        && place.town.is_some()
        && !place.trades.is_empty()
        && trade_opinion::awaits_reading(tx, r.1, &place).await?
    {
        return Ok(Vec::new());
    }
    page_steps(tx, session, r, settings, true).await
}

/// INT-043, INT-032: asks the open step's question in the turn step 5 told the coverage: nothing
/// when it `was_told` before this turn, is not told yet, or this turn sent a SPLIT offer.
async fn ask_once_told<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    was_told: bool,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    if was_told || offered_now(tx, request).await? {
        return Ok(Vec::new());
    }
    match locked(tx, request.1).await?.filter(|p| p.told) {
        Some(now) => ask_step(tx, sink, request, &now, settings).await,
        None => Ok(Vec::new()),
    }
}

/// Re-ask without treating the command or SAFE as an answer to an open question.
async fn page_open_again(
    tx: &mut PgConnection,
    sink: &PageSink,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<PageReply>, IntakeError> {
    if place.told {
        return ask_step(tx, sink, request, place, settings).await;
    }
    if place.town.is_some() {
        return open_question_again(tx, sink, request, place, settings).await;
    }
    Ok(vec![
        page_zip_again(tx, sink, request, settings, place.zip_asked).await?,
    ])
}

/// INT-049, D-6091: re-show the open ZIP prompt without resetting its single re-ask.
async fn page_zip_again(
    tx: &mut PgConnection,
    sink: &PageSink,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
    asked: bool,
) -> Result<PageReply, IntakeError> {
    if !asked {
        return sink.zip_question(tx, request, settings).await;
    }
    let latest = models::latest_answer(tx, request.1, "zip").await?;
    let template = if latest.as_deref() == Some("again") {
        ZIP_AGAIN_TEMPLATE
    } else {
        ZIP_QUESTION_TEMPLATE
    };
    let language = request_language(tx, request.1).await?;
    let body = zip_body(template, language, settings.spanish_conversations_on);
    sink.body(tx, request, template, &body).await
}

/// Shared first-message trade reading and description persistence. A text of more than two words
/// that names no trade is held under the request's own ID with any ZIP cut, for step 5's reading
/// (INT-007, INT-049, PRIV-008, D-7601).
async fn read_first(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    homeowner: Uuid,
    emergency: bool,
) -> Result<(), IntakeError> {
    let (words, at) = (msg.inbound.words, msg.received_at);
    let reading = keyword_reading(words);
    let trades = &reading.trades;
    for (n, trade) in (0_i64..).zip(trades.iter().take(MAX_TRADES)) {
        let when = at + SignedDuration::from_micros(n);
        models::insert_plain(tx, conversation, (TRADE_READING, trade), when).await?;
    }
    store_pairs(tx, conversation, &reading, at).await?;
    if let Some(trade) = trades.first().filter(|_| opens_job(words, emergency)) {
        let ids = (homeowner, conversation);
        let job = open_job(tx, ids, (trade, None), (emergency, at)).await?;
        keep_words(tx, (conversation, job), msg.inbox_id, (words, at)).await?;
    } else if !trades.is_empty() {
        keep_words(tx, (conversation, conversation), msg.inbox_id, (words, at)).await?;
    } else {
        let held = without_zip(words);
        if opens_job(&held, false) {
            keep_words(tx, (conversation, conversation), msg.inbox_id, (&held, at)).await?;
        }
    }
    Ok(())
}

/// INT-049, INT-032, CON-031, D-4441: the first ZIP question, then, when the request's first text
/// named two trades (two `trade_reading` rows) and opened the first one's job but not yet the
/// second's, the `two_jobs` text right after it, in the same turn; once, as the first ZIP question
/// is asked once.
async fn ask_first_zip<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let mut texts = vec![sink.zip_question(tx, request, settings).await?];
    let Some(place) = place(tx, request.1).await? else {
        return Ok(texts);
    };
    let linked = |t: &String| place.job_trades.contains(t);
    if let [first, second] = place.trades.as_slice()
        && linked(first)
        && !linked(second)
    {
        let pair = (first.as_str(), second.as_str());
        texts.push(tell_two_jobs(tx, sink, request, pair, settings).await?);
    }
    Ok(texts)
}

/// INT-032, TXT-003: queues the `two_jobs` text naming the `(first, second)` trades in the
/// request's language (Spanish only while Spanish conversations are on).
async fn tell_two_jobs<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (first, second): (&str, &str),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let language = request_language(tx, conversation).await?;
    let (first, second) = (trade_label(first), trade_label(second));
    let values = [("trade", first.as_str()), ("business", second.as_str())];
    let spanish_on = settings.spanish_conversations_on;
    let body = render(TWO_JOBS_TEMPLATE, language, spanish_on, &values)
        .map_err(|_| IntakeError::Template)?
        .body;
    let to = (msg.contact, TWO_JOBS_TEMPLATE);
    sink.body(tx, (msg, conversation), to.1, &body).await
}

/// INT-009, INT-019, INT-032: opens a job of request `conversation` for `trade` (its first, or
/// the ALSO or SPLIT second) from `begin_job`'s pieces, keyed with `property` (`none` before the
/// area check and for ALSO) and with no INT-009 lookup and no INT-007 word count, so a new request
/// never joins another request's job (D-4360, D-4439, D-4441).
async fn open_job(
    tx: &mut PgConnection,
    (homeowner, conversation): (Uuid, Uuid),
    (trade, property): (&str, Option<Uuid>),
    (emergency, at): (bool, Timestamp),
) -> Result<Uuid, IntakeError> {
    let job = create(tx, at, emergency, Actor::Homeowner(homeowner))
        .await
        .map_err(|_| IntakeError::Job)?;
    let part = property.map_or_else(
        || "none".to_owned(),
        |p| p.simple().to_string()[..12].to_owned(),
    );
    let kind = format!("job.{trade}.{part}");
    let choice = job.simple().to_string();
    models::insert_plain(tx, conversation, (&kind, &choice), at).await?;
    models::set_first_job(tx, conversation, job).await?;
    schedule_no_reply(tx, (job, conversation)).await?;
    Ok(job)
}

/// INT-043, INT-049, INT-025, INT-037, INT-016, INT-017, INT-027, CON-009, D-3702, D-4441: one
/// reply in open request `conversation` that moved on (`screened` is clear or SAFE), as the module
/// comment says. Returns the texts queued, in order; none for a request `consent_guard::may_queue` refuses (D-5848).
///
/// # Errors
///
/// The step functions' errors, [`IntakeError::Quotes`] or [`IntakeError::Database`].
pub(crate) async fn reply_step(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    (conversation, screened): (Uuid, Screened),
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(Vec::new());
    };
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        crate::request_wait::schedule(tx, conversation).await?;
        return Ok(Vec::new());
    }
    let request = (msg, conversation);
    let mut texts = Vec::new();
    if screened == Screened::Safe || answered_beep(tx, request).await? {
        texts.extend(open_again(tx, secret, request, settings).await?);
        if screened == Screened::Safe && texts.is_empty() {
            texts.extend(card_first(tx, secret, request).await?);
        }
    } else {
        texts.extend(step_answer(tx, secret, request, &place, settings).await?);
    }
    texts.extend(ask_once_told(tx, &TextSink(secret), request, place.told, settings).await?);
    crate::request_wait::schedule(tx, conversation).await?;
    Ok(texts)
}

/// AI-029, INT-005, INT-043, INT-021, CON-009 (T299, D-2065): the handed-off reading step of
/// `msg` in request `conversation`, run by `ai_turn` after the webhook committed, with the pick
/// `ai_turn::read_pick` gives (the AI's) or the keyword reading. Like every entry outside the
/// webhook's transaction, after taking the lock it queues nothing, leaves the hand-off
/// unclaimed and schedules the wait while a 911 text waits for SAFE or T856's guard refuses the
/// request (as [`reply_step`]; after SAFE [`open_question_again`] asks it, D-7288); `None` when it took nothing (also when the hand-off was taken or
/// superseded), else the texts queued: step 5 while it awaits the reading and her town is stored,
/// then the open step as [`reply_step`] asks it.
///
/// # Errors
///
/// The step functions' errors or [`IntakeError::Database`].
pub(crate) async fn ai_answer(
    tx: &mut PgConnection,
    secret: &SecretString,
    msg: &TextIn<'_>,
    conversation: Uuid,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(None);
    };
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        crate::request_wait::schedule(tx, conversation).await?;
        return Ok(None);
    }
    if !crate::ai_turn::claim(tx, conversation, msg).await? {
        return Ok(None);
    }
    let request = (msg, conversation);
    let mut texts = match place.town.as_deref() {
        Some(town) if trade_opinion::awaits_reading(tx, conversation, &place).await? => {
            let reached = (town, place.zip.as_deref());
            trade_check(tx, &TextSink(secret), request, (&place, reached), settings).await?
        }
        _ => Vec::new(),
    };
    texts.extend(ask_once_told(tx, &TextSink(secret), request, place.told, settings).await?);
    crate::request_wait::schedule(tx, conversation).await?;
    Ok(Some(texts))
}

/// AI-029, INT-005, INT-038, INT-043, INT-021 (T1006, D-7308): [`ai_answer`] for a page hand-off
/// of chat `session`, run by `ai_turn::apply_page` on the caller's connection: after the
/// homeowner lock it shows nothing new (`None`, the hand-off left unclaimed) while a 911 text
/// waits for SAFE or when `ai_turn::page_stopped` says the session is age-stopped or opted out,
/// nothing when the hand-off is taken or superseded, else claims it and shows step 5 for the page
/// with the pick `ai_turn::read_pick` gives, then the open step as `page_steps` asks it.
///
/// # Errors
///
/// The step functions' errors, [`IntakeError::Vault`] or [`IntakeError::Database`].
pub(crate) async fn ai_page_answer(
    tx: &mut PgConnection,
    (session, vault): (Uuid, &askhava_privacy::api::Vault),
    msg: &TextIn<'_>,
    conversation: Uuid,
    settings: Settings,
) -> Result<Option<Vec<PageReply>>, IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(None);
    };
    if place.waiting_safe
        || crate::ai_turn::page_stopped(tx, (session, vault), msg, conversation).await?
        || !crate::ai_turn::claim(tx, conversation, msg).await?
    {
        return Ok(None);
    }
    let (sink, request) = (PageSink(session), (msg, conversation));
    let mut replies = match place.town.as_deref() {
        Some(town) if trade_opinion::awaits_reading(tx, conversation, &place).await? => {
            let reached = (town, place.zip.as_deref());
            trade_check(tx, &sink, request, (&place, reached), settings).await?
        }
        _ => Vec::new(),
    };
    replies.extend(ask_once_told(tx, &sink, request, place.told, settings).await?);
    Ok(Some(replies))
}

/// INT-032, D-1020, INT-027, D-4441: whether this reply's turn sent a SPLIT offer (its
/// [`SPLIT_OFFER`] marker carries this reply's time). Step 11 then waits for her next reply, so
/// a SPLIT or DIVIDIR answering the offer reaches [`second_job`], not the name-and-address answer.
async fn offered_now(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
             AND question_id = $2 AND answered_at = $3) AS "offered!""#,
        conversation,
        SPLIT_OFFER,
        msg.received_at.to_sqlx() as _
    )
    .fetch_one(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

/// INT-043, INT-049, INT-032: her clear reply read as the open step's answer: ALSO or SPLIT, the
/// trade check once her town is stored, the first ZIP question, or the ZIP answer.
async fn step_answer(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    if let Some(active) = regular_place(tx, request.1, place).await?
        && let Some(texts) = card_answer(tx, secret, request, &active, settings).await?
    {
        return Ok(texts);
    }
    if let Some(texts) = second_job(tx, secret, request, place, settings).await? {
        return Ok(texts);
    }
    // T723: a clarification turn returns coverage only, never a timing or bank question.
    if let Some(texts) = secondary_answer(tx, &TextSink(secret), request, place, settings).await? {
        return Ok(texts);
    }
    if let Some(texts) = follow_up(tx, secret, request, place, settings).await? {
        return Ok(texts);
    }
    Ok(match (place.zip_asked, place.town.as_deref()) {
        (_, Some(town)) if !place.told => {
            let reached = (town, place.zip.as_deref());
            trade_check(tx, &TextSink(secret), request, (place, reached), settings).await?
        }
        (_, Some(_)) => timing_answer(tx, &TextSink(secret), request, place, settings).await?,
        (false, None) => ask_first_zip(tx, &TextSink(secret), request, settings).await?,
        (true, None) => zip_answer(tx, &TextSink(secret), request, place, settings).await?,
    })
}

/// T723: earlier job's address and card questions have priority over a second job's wait.
async fn secondary_answer<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<S::Out>>, IntakeError> {
    let (msg, id) = request;
    let (Some(first), Some(second), Some(town)) =
        (place.job, place.trades.get(1), place.town.as_deref())
    else {
        return Ok(None);
    };
    if !place.told || !place.job_trades.contains(second) || !waits(tx, id, second).await? {
        return Ok(None);
    }
    if models::latest_answer(tx, id, ADDRESS_CONTACT)
        .await?
        .is_none()
    {
        return Ok(None);
    }
    let state = models::latest_answer(tx, id, &card_question(first)).await?;
    if state
        .as_deref()
        .is_some_and(|s| s == CARD_EDIT || s.starts_with(CARD_SHOWN))
    {
        return Ok(None);
    }
    if state.is_none() && !models::release_state(tx, id).await?.emergency {
        return Ok(None);
    }
    if clarification_picture::<S>(tx, request).await? {
        return Ok(Some(Vec::new()));
    }
    let Some(pairs) = clarify(second, msg.inbound.words) else {
        return Ok(Some(Vec::new()));
    };
    let Some(job) = models::request_jobs(tx, id)
        .await?
        .into_iter()
        .find(|j| *j != first)
    else {
        return Ok(None);
    };
    replace_pairs(tx, id, second, &pairs, msg.received_at).await?;
    let words = kept_words(tx, job).await?;
    let reached = (town, place.zip.as_deref());
    let told = (second.as_str(), job, (words.as_str(), pairs.as_slice()));
    tell(tx, sink, request, told, (reached, settings, false))
        .await
        .map(Some)
}

/// INT-010, INT-043: do not interpret a reply as a follow-up while any linked job
/// still needs its card approved. Final jobs do not keep a question open.
async fn cards_finished(tx: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    for job in models::request_jobs(tx, conversation).await? {
        let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
        if card_sent(state.as_deref()) {
            continue;
        }
        if !current(tx, job)
            .await
            .map_err(|_| IntakeError::Job)?
            .status
            .is_final()
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// INT-010, INT-022, D-5670: the newest job of this request that is not final, its trade and
/// the last prior message. The current inbox row is already in `heard`, so it must not start
/// its own window; a final job (not covered, cancelled, closed early) is never joined.
async fn prior_job(
    tx: &mut PgConnection,
    (conversation, inbox): (Uuid, Uuid),
) -> Result<Option<(Uuid, String, Timestamp)>, IntakeError> {
    let rows = sqlx::query!(
        r#"SELECT a.choice AS "job!", split_part(a.question_id, '.', 2) AS "trade!",
           GREATEST(a.answered_at, COALESCE((SELECT max(h.answered_at)
             FROM intake.intake_answer h WHERE h.conversation_id = a.conversation_id
             AND h.question_id = 'heard' AND h.inbox_id <> $2), a.answered_at)) AS "last!"
           FROM intake.intake_answer a WHERE a.conversation_id = $1
             AND a.question_id LIKE 'job.%' AND a.choice IS NOT NULL
           ORDER BY a.answered_at DESC, a.id DESC"#,
        conversation,
        inbox
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    for row in rows {
        let Ok(job) = Uuid::parse_str(&row.job) else {
            continue;
        };
        let status = current(tx, job).await.map_err(|_| IntakeError::Job)?.status;
        if !status.is_final() {
            return Ok(Some((job, row.trade, row.last.to_jiff())));
        }
    }
    Ok(None)
}

/// INT-010, INT-022, INT-043: decide only clear descriptive follow-ups after the card,
/// using the current text's keyword reading, never an AI or the earlier trade reading.
async fn follow_up(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let (msg, conversation) = request;
    let words = msg.inbound.words;
    let marker = format!("follow_up.{}", msg.inbox_id.simple());
    if models::latest_answer(tx, conversation, &marker)
        .await?
        .is_some()
    {
        return Ok(Some(Vec::new()));
    }
    if !place.told || !opens_job(words, false) || !cards_finished(tx, conversation).await? {
        return Ok(None);
    }
    let prior = prior_job(tx, (conversation, msg.inbox_id)).await?;
    let reading = keyword_reading(words);
    let result = follow_up_action(tx, secret, request, place, prior, settings, &reading).await?;
    let Some((target, texts)) = result else {
        return Ok(None);
    };
    record_follow_up(tx, request, (&marker, target), &reading).await?;
    Ok(Some(texts))
}

/// INT-010: retain words on the request's open job or, with none open or no join, open a job.
async fn follow_up_action(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    prior: Option<(Uuid, String, Timestamp)>,
    settings: Settings,
    reading: &KeywordReading,
) -> Result<Option<(Uuid, Vec<Queued>)>, IntakeError> {
    let (msg, conversation) = request;
    if let Some((job, trade, last)) = prior
        && joins_prior_job(tx, msg, job, (&trade, last), reading).await?
    {
        keep_words(
            tx,
            (conversation, job),
            msg.inbox_id,
            (msg.inbound.words, msg.received_at),
        )
        .await?;
        return Ok(Some((job, Vec::new())));
    }
    let Some(&trade) = reading.trades.first() else {
        return Ok(None);
    };
    open_follow_up(tx, secret, request, (place, trade, reading), settings)
        .await
        .map(Some)
}

/// INT-010: compare the current reading with the stored job description.
async fn joins_prior_job(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    job: Uuid,
    (trade, last): (&str, Timestamp),
    reading: &KeywordReading,
) -> Result<bool, IntakeError> {
    let description = kept_words(tx, job).await?;
    Ok(follow_up_joins(
        last,
        msg.received_at,
        JOIN_WINDOW,
        reading.trades.contains(&trade),
        msg.inbound.words,
        &description,
        JOIN_SHARE_PERCENT,
    ))
}

/// INT-010, PRIV-028: retain codes and the target ID, not raw homeowner text.
async fn record_follow_up(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (marker, target): (&str, Uuid),
    reading: &KeywordReading,
) -> Result<(), IntakeError> {
    for code in &reading.trades {
        models::insert_answer(
            tx,
            (conversation, msg.inbox_id),
            ("follow_up_trade", code),
            msg.received_at,
        )
        .await?;
    }
    models::insert_plain(
        tx,
        conversation,
        (marker, &target.simple().to_string()),
        msg.received_at,
    )
    .await?;
    Ok(())
}

/// INT-010, INT-032, PRIV-008: open a separate job via the walker's own link path and
/// retain the scrubbed describing text on that job; count only its keyword candidates.
async fn open_follow_up(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (place, trade, reading): (&Place, &str, &KeywordReading),
    settings: Settings,
) -> Result<(Uuid, Vec<Queued>), IntakeError> {
    let at = msg.received_at;
    let job = open_job(
        tx,
        (place.homeowner, conversation),
        (trade, None),
        (false, at),
    )
    .await?;
    keep_words(
        tx,
        (conversation, job),
        msg.inbox_id,
        (msg.inbound.words, at),
    )
    .await?;
    let read = Reading {
        trade,
        job_type: None,
    };
    let pairs = candidates(trade, [read, read], reading).job_types;
    let words = kept_words(tx, job).await?;
    let mut texts = Vec::new();
    if let Some(town) = place.town.as_deref() {
        let reached = ((town, place.zip.as_deref()), settings, false);
        let told = (trade, job, (words.as_str(), &pairs[..]));
        texts.extend(tell(tx, &TextSink(secret), (msg, conversation), told, reached).await?);
    }
    if texts.iter().any(|q| {
        matches!(
            q.template,
            crate::routing::COUNT_ONE_TEMPLATE | crate::routing::COUNT_MANY_TEMPLATE
        )
    }) {
        texts.extend(open_again(tx, secret, (msg, conversation), settings).await?);
    }
    Ok((job, texts))
}

/// INT-037, D-361, D-4441: whether this reply answered an open INT-037 question (its
/// `emergency_beep` answer row, written by `service::clear_reply`, carries the reply's inbox ID).
async fn answered_beep(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM intake.intake_answer WHERE conversation_id = $1
             AND question_id = $2 AND inbox_id = $3) AS "answered!""#,
        conversation,
        BEEP_ANSWER,
        msg.inbox_id
    )
    .fetch_one(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

/// INT-049, INT-025, INT-037, CON-009, D-4441: the open question asked again after SAFE, an
/// INT-037 answer (or, for T691, START), as the module comment says: the ZIP question when it was
/// never asked (`ask_zip`), its text again with no row written when it was asked and her town is
/// not stored, so the one re-ask is neither used nor renewed; at step 5 an asked `trade_ask` or
/// "Which fits best?" again, with no row written ([`open_question_again`], INT-014); nothing
/// while a SAFE hold waits, nothing is open, the request is closed or `consent_guard::may_queue` refuses the
/// request (D-5848). A first ZIP
/// question goes through [`ask_first_zip`] (INT-032's `two_jobs` after it, D-4441).
///
/// # Errors
///
/// `ask_zip`'s, [`IntakeError::Outbox`] or [`IntakeError::Database`].
pub(crate) async fn ask_open_again(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    let told = place(tx, request.1).await?.is_some_and(|p| p.told);
    let mut texts = open_again(tx, secret, request, settings).await?;
    texts.extend(ask_once_told(tx, &TextSink(secret), request, told, settings).await?);
    Ok(texts)
}

/// [`ask_open_again`] inside a reply's turn, whose caller ([`reply_step`]) asks the step after a
/// coverage line told here.
async fn open_again(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, request.1).await? else {
        return Ok(Vec::new());
    };
    if place.waiting_safe || !may_queue(tx, request.1, TextKind::Request).await? {
        return Ok(Vec::new());
    }
    let (msg, conversation) = request;
    if place.town.is_some() {
        if !place.told {
            return open_question_again(tx, &TextSink(secret), request, &place, settings).await;
        }
        let mut texts = ask_step(tx, &TextSink(secret), request, &place, settings).await?;
        if texts.is_empty()
            && let Some(active) = regular_place(tx, conversation, &place).await?
        {
            texts.extend(card_again(tx, secret, request, &active).await?);
        }
        return Ok(texts);
    }
    if !place.zip_asked {
        return ask_first_zip(tx, &TextSink(secret), request, settings).await;
    }
    let language = request_language(tx, conversation).await?;
    let template = ZIP_QUESTION_TEMPLATE;
    let body = zip_body(template, language, settings.spanish_conversations_on);
    let subject = [conversation, msg.inbox_id];
    let queued = queue_body(tx, secret, (msg.contact, template), &subject, &body).await?;
    Ok(vec![queued])
}

/// The step-marker question holding `job`'s card state, as `summary_step` writes it (INT-041).
fn card_question(job: Uuid) -> String {
    format!("card.{}", job.simple())
}

/// Only the digest-bearing state written by summary_step::approve is an approval.
fn card_sent(state: Option<&str>) -> bool {
    state
        .and_then(|s| s.strip_prefix(CARD_SENT))
        .is_some_and(|digest| digest.len() == 32 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The first job must finish its own path before another job takes over the order.
async fn first_finished(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
    first: Uuid,
) -> Result<bool, IntakeError> {
    if !models::release_state(tx, conversation).await?.emergency {
        let state = models::latest_answer(tx, conversation, &card_question(first)).await?;
        return Ok(card_sent(state.as_deref()));
    }
    let Some(trade) = place.trades.first() else {
        return Ok(false);
    };
    if models::latest_answer(tx, conversation, ADDRESS_CONTACT)
        .await?
        .is_none()
    {
        return Ok(false);
    }
    crate::photos::stage_complete(tx, conversation, first, trade).await
}

/// Select the next live job only after the first finishes. Its exact link determines the trade.
async fn regular_place(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
) -> Result<Option<Place>, IntakeError> {
    let Some(first) = place.job else {
        return Ok(Some(place.clone()));
    };
    if !first_finished(tx, conversation, place, first).await? {
        return Ok(Some(place.clone()));
    }
    for job in models::request_jobs(tx, conversation).await? {
        if job == first {
            continue;
        }
        let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
        if card_sent(state.as_deref()) {
            continue;
        }
        let Some(trade) = linked_live_trade(tx, conversation, job).await? else {
            continue;
        };
        let mut active = place.clone();
        active.job = Some(job);
        active.trades = vec![trade];
        return Ok(Some(active));
    }
    Ok(None)
}

/// INT-044, D-6605: the job a picture text or the page photo step of request `conversation`
/// binds to now: the job [`regular_place`] makes active (the second live job once the first job's
/// path is done), else `first` (`intake.conversation.job_id`), so a single-job request reads as
/// before.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub(crate) async fn photo_job_of(
    db: &mut PgConnection,
    conversation: Uuid,
    first: Uuid,
) -> Result<Uuid, IntakeError> {
    let Some(place) = place(db, conversation).await? else {
        return Ok(first);
    };
    let active = regular_place(db, conversation, &place).await?;
    Ok(active.and_then(|p| p.job).unwrap_or(first))
}

/// The trade of `job`'s link row (`picture_text::job_trade`), only while the job is still in
/// Intake (`jobs::current`), so a job that left Intake (Not covered, closed) is skipped.
async fn linked_live_trade(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<Option<String>, IntakeError> {
    let row = askhava_jobs::api::current(tx, job).await;
    // Only Intake has the arrow to Closed early (JOB-002), so this reads "still in Intake".
    if !row
        .map_err(|_| IntakeError::Job)?
        .status
        .can_move_to(JobStatus::ClosedEarly)
    {
        return Ok(None);
    }
    crate::picture_text::job_trade(tx, (conversation, job)).await
}

/// Do not let a repeated address turn build a card for an unfinished second job.
async fn active_card_place(
    tx: &mut PgConnection,
    conversation: Uuid,
    original: &Place,
) -> Result<Option<Place>, IntakeError> {
    let Some(active) = regular_place(tx, conversation, original).await? else {
        return Ok(None);
    };
    if active.job != original.job {
        let (Some(job), Some(trade)) = (active.job, active.trades.first()) else {
            return Ok(None);
        };
        if !crate::photos::stage_complete(tx, conversation, job, trade).await? {
            return Ok(None);
        }
    }
    Ok(Some(active))
}

/// Only a completed second job may enter its own regular card review.
pub(crate) async fn show_secondary_card(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    job: Uuid,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, request.1).await? else {
        return Ok(Vec::new());
    };
    if place.job == Some(job)
        || !place.told
        || place.waiting_safe
        || !may_queue(tx, request.1, TextKind::Request).await?
        || models::release_state(tx, request.1).await?.emergency
        || models::latest_answer(tx, request.1, ADDRESS_CONTACT)
            .await?
            .is_none()
        || models::latest_answer(tx, request.1, &card_question(job))
            .await?
            .is_some()
    {
        return Ok(Vec::new());
    }
    let active = regular_place(tx, request.1, &place).await?;
    if active.as_ref().and_then(|p| p.job) != Some(job) {
        return Ok(Vec::new());
    }
    show_regular_card(tx, secret, request, &place).await
}

/// At the existing step-11 callback, an emergency skips regular card review but may ask job two.
async fn emergency_after_address(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    original: &Place,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(active) = regular_place(tx, request.1, original).await? else {
        return Ok(Vec::new());
    };
    let Some(job) = active.job.filter(|j| Some(*j) != original.job) else {
        return Ok(Vec::new());
    };
    if secondary_started(tx, request.1, job).await? {
        return Ok(Vec::new());
    }
    let settings = Settings {
        spanish_conversations_on: askhava_messaging::api::spanish_switch(tx)
            .await
            .map_err(|_| IntakeError::Database)?
            .is_on(),
        ..Settings::default()
    };
    questions(tx, &TextSink(secret), request, original, (settings, false)).await
}

/// INT-041, INT-043, INT-029, CARD-007, PRIV-008, D-4360, D-4880: step 12, as the module comment
/// says: the active job's card built from her kept words and shown, with the wait
/// before it goes out as shown. Empty when the step is skipped.
///
/// # Errors
///
/// `order::show_built_card`'s, [`IntakeError::Job`] or [`IntakeError::Database`]; never swallowed.
pub(crate) async fn show_card_step(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = locked(tx, conversation).await?.filter(|p| p.told) else {
        return Ok(Vec::new());
    };
    let emergency = models::release_state(tx, conversation).await?.emergency;
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        return Ok(Vec::new());
    }
    if emergency {
        return emergency_after_address(tx, secret, (msg, conversation), &place).await;
    }
    show_regular_card(tx, secret, (msg, conversation), &place).await
}

/// Regular-only helper: photo completion cannot re-enter the emergency question walker.
async fn show_regular_card(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    original: &Place,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(place) = active_card_place(tx, conversation, original).await? else {
        return Ok(Vec::new());
    };
    if let Some(told) = refuse_card(tx, &TextSink(secret), (msg, conversation), &place).await? {
        return Ok(told);
    }
    let soon = open_step(tx, conversation).await?.1;
    let Some(card) = card_in(tx, conversation, &place, soon.as_deref()).await? else {
        return Ok(Vec::new());
    };
    let at = msg.received_at;
    let link = quote_link(tx, secret, card.job, at).await?;
    let shown = show_built_card(tx, secret, &card, (&link, AUTO_SEND_AFTER, at)).await?;
    Ok(match shown {
        Shown::Texted(queued) => vec![queued],
        Shown::Emergency | Shown::NotAllowed | Shown::AlreadySent => Vec::new(),
    })
}

/// T875's prepared regular page card or the shared routing refusal; T860 owns presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageCard {
    /// Card revision committed; not yet shown. The job is for the internal T860 handoff.
    Built(Uuid, askhava_quotes::api::JobCard),
    /// The shared routing refusal's reply.
    Replies(Vec<PageReply>),
    /// No regular card is due, or a 911 hold waits for SAFE (INT-004; the page leads with it).
    Skipped,
}

/// INT-041, INT-043: prepare the regular page card after address capture, using the same
/// refusal and card inputs as text. Does not show the card or start its timer (D-5997); during
/// a 911 hold or on an emergency job it builds nothing.
///
/// # Errors
/// Refused page session/contact or card construction and routing errors.
pub async fn show_card_step_for_page(
    db: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
) -> Result<PageCard, IntakeError> {
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let (msg, id) = request;
    crate::web_dispatch::lock_page_turn(&mut tx, (session, id), msg.contact).await?;
    let result = prepare_page_card(&mut tx, session, request).await?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(result)
}

/// INT-041: use T865's page refusal before building, never a text or an emergency card.
async fn prepare_page_card(
    tx: &mut PgConnection,
    session: Uuid,
    request: (&TextIn<'_>, Uuid),
) -> Result<PageCard, IntakeError> {
    let (msg, id) = request;
    let state = models::release_state(tx, id).await?;
    if state.waiting_safe
        || state.emergency
        || models::latest_answer(tx, id, ADDRESS_CONTACT)
            .await?
            .is_none()
    {
        return Ok(PageCard::Skipped);
    }
    let Some(place) = locked(tx, id).await?.filter(|p| p.told) else {
        return Ok(PageCard::Skipped);
    };
    let Some(place) = active_card_place(tx, id, &place).await? else {
        return Ok(PageCard::Skipped);
    };
    if let Some(replies) = refuse_card(tx, &PageSink(session), request, &place).await? {
        return Ok(PageCard::Replies(replies));
    }
    let soon = open_step(tx, id).await?.1;
    let Some(card) = card_in(tx, id, &place, soon.as_deref()).await? else {
        return Ok(PageCard::Skipped);
    };
    let built =
        crate::order::show_built_card_for_page(tx, (session, msg.contact), &card, msg.received_at)
            .await?;
    Ok(built.map_or(PageCard::Skipped, |built| PageCard::Built(card.job, built)))
}

/// INT-041, PRIV-008, D-4360: her reply while the active job has a card row. A shown card
/// takes EDIT or SEND (`summary_step::answer_card`; any other reply sends nothing); after EDIT the
/// reply is kept as her words and the new card shown (a SEND or EDIT word there is not kept).
/// `None` when no card waits (never shown, or already sent), so the reply goes on as before.
async fn card_answer(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let Some(job) = place.job.filter(|_| place.told) else {
        return Ok(None);
    };
    let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
    match state.as_deref() {
        Some(CARD_EDIT) => {
            if card_reply(msg.inbound.words).is_none() {
                let words = (msg.inbound.words, msg.received_at);
                keep_words(tx, (conversation, job), msg.inbox_id, words).await?;
            }
            let shown = show_card_step(tx, secret, (msg, conversation)).await?;
            Ok(Some(shown))
        }
        Some(shown) if shown.starts_with(CARD_SHOWN) => {
            if let Some(told) =
                refuse_card(tx, &TextSink(secret), (msg, conversation), place).await?
            {
                return Ok(Some(told));
            }
            let step = answer_card(tx, secret, msg, (conversation, job)).await?;
            Ok(Some(match step {
                CardStep::Edit(asked) => vec![asked],
                CardStep::Sent => {
                    // SEND is approval, never an answer to the next job's bank.
                    let request = (msg, conversation);
                    let Some(original) = locked(tx, conversation).await? else {
                        return Ok(Some(Vec::new()));
                    };
                    ask_step(tx, &TextSink(secret), request, &original, settings).await?
                }
                CardStep::Nothing => Vec::new(),
            }))
        }
        _ => Ok(None),
    }
}

/// INT-041, INT-025, D-4360: the card shown again for [`ask_open_again`] (after SAFE or START):
/// only a card that is shown and waiting (a new show with its own wait); nothing when none was
/// shown, after EDIT or once it is sent.
async fn card_again(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
) -> Result<Vec<Queued>, IntakeError> {
    let Some(job) = place.job else {
        return Ok(Vec::new());
    };
    let state = models::latest_answer(tx, conversation, &card_question(job)).await?;
    if !state.is_some_and(|s| s.starts_with(CARD_SHOWN)) {
        return Ok(Vec::new());
    }
    show_card_step(tx, secret, (msg, conversation)).await
}

/// INT-041, INT-043, INT-005, D-4360, D-5041: step 12 after SAFE when her name and address were
/// stored while a 911 text waited (the hold skipped [`show_card_step`]): the card shown for the
/// first time, so the job never stalls. Only with an `address_contact` row and no card row of the
/// job; [`show_card_step`]'s own skip rules still hold. Never on START (TD-INT-54).
async fn card_first(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
) -> Result<Vec<Queued>, IntakeError> {
    let Some(job) = locked(tx, conversation).await?.and_then(|p| p.job) else {
        return Ok(Vec::new());
    };
    let stored = models::latest_answer_time(tx, conversation, ADDRESS_CONTACT).await?;
    let carded = models::latest_answer_time(tx, conversation, &card_question(job)).await?;
    if stored.is_none() || carded.is_some() {
        return Ok(Vec::new());
    }
    show_card_step(tx, secret, (msg, conversation)).await
}

/// INT-049, INT-022, INT-029: `answer_zip` on her reply; a stored town releases a job already
/// chosen as an emergency (`service::release_emergency`) and goes straight on to the trade check.
async fn zip_answer<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    Ok(
        match sink.zip_reply(tx, (msg, conversation), settings).await? {
            ZipStep::Stored(ZipPlace::Town { town, .. }) => {
                release_emergency(tx, conversation, msg.received_at).await?;
                let reached = (town.as_str(), read_zip(msg.inbound.words));
                trade_check(tx, sink, (msg, conversation), (place, reached), settings).await?
            }
            ZipStep::OutOfArea(queued) => queued.into_iter().collect(),
            ZipStep::AskedAgain(queued) => vec![queued],
            ZipStep::Stored(_) | ZipStep::Waiting => Vec::new(),
        },
    )
}

<<<<<<< HEAD
/// INT-016, INT-017, INT-009, INT-032, INT-014, INT-013, PRIV-008: step 5 once her town is stored.
/// First, with a trade read, the second opinion on it ([`trade_opinion::gate`], D-7602): handed to
/// the AI turn, asked as the trade question, or settled, perhaps on another trade. Then the
/// request's own first job and trade ([`trade_job`]); "Which fits best?" comes next when the
/// candidates call for it ([`fit_turn`]); then the coverage is told, and an ALSO second job's right
/// after it ([`tell_also`], D-4441); empty when nothing went.
=======
/// INT-016, INT-017, INT-009, INT-032, INT-014, PRIV-008: step 5 once her town is stored. The
/// request's own first job and its first `trade_reading` trade; a short first text that read a
/// trade but opened no job opens it now, keyed with her new property, its held words kept as the
/// job's ([`keep_held_words`], D-5400); with no trade read, this reply is read as the trade answer
/// ([`named_trade`]), else `trade_ask` is asked ([`ask_trade`]). "Which fits best?" comes first
/// when the candidates call for it ([`fit_turn`]); then the coverage is told, and an ALSO second
/// job's right after it ([`tell_also`], D-4441); empty when nothing went.
>>>>>>> origin/main
async fn trade_check<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (place, reached): (&Place, (&str, Option<&str>)),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
<<<<<<< HEAD
=======
    let at = msg.received_at;
    let (trade, job, words) = match (place.trades.first(), place.job) {
        (Some(trade), Some(job)) => (trade.clone(), job, kept_words(tx, job).await?),
        (Some(trade), None) => {
            let property = models::latest_property(tx, place.homeowner).await?;
            let ids = (place.homeowner, conversation);
            let job = open_job(tx, ids, (trade, property), (false, at)).await?;
            (
                trade.clone(),
                job,
                keep_held_words(tx, (conversation, job), at).await?,
            )
        }
        (None, _) => {
            let ids = (place.homeowner, conversation);
            match named_trade(tx, msg, ids, sink.page_session()).await? {
                Named::HandedOff => return Ok(Vec::new()),
                Named::Trade(trade, job, words) => (trade, job, words),
                Named::Nothing => return ask_trade(tx, sink, (msg, conversation), settings).await,
            }
        }
    };
>>>>>>> origin/main
    let request = (msg, conversation);
    let place = &match trade_opinion::gate(tx, sink, request, place, settings).await? {
        Gate::HandedOff => return Ok(Vec::new()),
        Gate::Asked(texts) => return Ok(texts),
        Gate::Go(place) => place,
    };
    let (trade, job, words) = match trade_job(tx, sink, request, place).await? {
        Named::HandedOff => return Ok(Vec::new()),
        Named::Trade(trade, job, words) => (trade, job, words),
        Named::Nothing => return ask_trade(tx, sink, request, settings).await,
    };
    let pairs = if waits(tx, conversation, &trade).await? {
        if clarification_picture::<S>(tx, request).await? {
            return Ok(Vec::new());
        }
        let Some(pairs) = clarify(&trade, msg.inbound.words) else {
            return Ok(Vec::new());
        };
        replace_pairs(tx, conversation, &trade, &pairs, msg.received_at).await?;
        pairs
    } else {
        match fit_turn(tx, sink, request, &trade, settings).await? {
            Fit::Asked(queued) => return Ok(vec![queued]),
            Fit::Go(pairs) => pairs,
        }
    };
    let told = (trade, job, words, pairs);
    finish_trade_check(tx, sink, request, (place, reached), told, settings).await
}

/// INT-016, INT-007, INT-009, PRIV-008: step 5's trade, its job and the words the coverage step
/// reads. A short first text that read a trade but opened no job opens it now, keyed with her new
/// property, its held words kept as the job's ([`keep_held_words`], D-5400); with no trade read,
/// this reply is read as the trade answer ([`named_trade`]), whose trade is her own word or the
/// AI's, so it gets no second opinion (D-7602).
async fn trade_job<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
) -> Result<Named, IntakeError> {
    let at = msg.received_at;
    let ids = (place.homeowner, conversation);
    let Some(trade) = place.trades.first() else {
        let named = named_trade(tx, msg, ids, sink.page_session()).await?;
        if matches!(named, Named::Trade(..)) {
            trade_opinion::named(tx, conversation, at).await?;
        }
        return Ok(named);
    };
    let (job, words) = if let Some(job) = place.job {
        (job, kept_words(tx, job).await?)
    } else {
        let property = models::latest_property(tx, place.homeowner).await?;
        let job = open_job(tx, ids, (trade, property), (false, at)).await?;
        (job, keep_held_words(tx, (conversation, job), at).await?)
    };
    Ok(Named::Trade(trade.clone(), job, words))
}

/// Preserve first-job coverage and the SPLIT offer before checking linked jobs.
async fn finish_trade_check<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (place, reached): (&Place, (&str, Option<&str>)),
    (trade, job, words, pairs): (String, Uuid, String, Vec<Pair>),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let told = (trade.as_str(), job, (words.as_str(), &pairs[..]));
    let mut texts = tell(tx, sink, request, told, (reached, settings, true)).await?;
    let other = place.trades.iter().find(|t| **t != trade);
    if let Some(other) = other.filter(|_| texts.iter().any(|q| q.template() == SPLIT_TEMPLATE)) {
        models::insert_plain(tx, conversation, (SPLIT_OFFER, other), msg.received_at).await?;
    }
    if coverage_paused(&texts)
        || !models::conversation_state(tx, conversation)
            .await?
            .is_some_and(|(_, open)| open)
    {
        return Ok(texts);
    }
    let also = (job, words.as_str());
    let (next, checked) = tell_also(tx, sink, request, (place, also), (reached, settings)).await?;
    let paused = coverage_paused(&next);
    texts.extend(next);
    if !paused {
        texts.extend(tell_remaining(tx, sink, request, (job, checked), (reached, settings)).await?);
    }
    Ok(texts)
}

/// D-6550: a clarification or job offer takes precedence over further coverage.
fn coverage_paused<T: Templated>(texts: &[T]) -> bool {
    texts.iter().any(|q| {
        matches!(
            q.template(),
            JOB_UNSURE | TWO_JOBS_TEMPLATE | SPLIT_TEMPLATE
        )
    })
}

/// INT-032, INT-017, D-4441: after the first job's coverage line, the coverage line of the second
/// job an ALSO opened before step 5 (the request's other job), through `routing::tell_coverage`;
/// nothing when step 5 told nothing (no `trade_check` marker) or no ALSO job is open.
async fn tell_also<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (place, (first, words)): (&Place, (Uuid, &str)),
    (reached, settings): ((&str, Option<&str>), Settings),
) -> Result<(Vec<S::Out>, Option<Uuid>), IntakeError> {
    let Some(second) = place.trades.get(1).filter(|t| place.job_trades.contains(t)) else {
        return Ok((Vec::new(), None));
    };
    let conversation = request.1;
    if models::latest_answer(tx, conversation, TRADE_CHECK)
        .await?
        .is_none()
        || models::latest_answer(tx, conversation, &format!("coverage_done.{second}"))
            .await?
            .is_some()
        || waits(tx, conversation, second).await?
    {
        return Ok((Vec::new(), None));
    }
    for job in models::request_jobs(tx, conversation).await? {
        if job == first || !needs_coverage(tx, conversation, job).await? {
            continue;
        }
        let link = crate::picture_text::job_trade(tx, (conversation, job)).await?;
        if link.is_some_and(|trade| trade == *second) {
            let kept = kept_words(tx, job).await?;
            let words = if kept.is_empty() { words } else { &kept };
            let pairs = rebuilt(second, &stored_pairs(tx, conversation, second).await?).job_types;
            let told = (second.as_str(), job, (words, &pairs[..]));
            let texts = tell(tx, sink, request, told, (reached, settings, false)).await?;
            return Ok((texts, Some(job)));
        }
    }
    Ok((Vec::new(), None))
}

/// INT-017, INT-032: a distinct durable coverage marker for a linked job.
fn coverage_marker(job: Uuid) -> String {
    format!("trade_check.{}", job.simple())
}

/// INT-017: final jobs or jobs already told coverage must not receive another line.
async fn needs_coverage(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<bool, IntakeError> {
    if models::latest_answer(tx, conversation, &coverage_marker(job))
        .await?
        .is_some()
    {
        return Ok(false);
    }
    Ok(!current(tx, job)
        .await
        .map_err(|_| IntakeError::Job)?
        .status
        .is_final())
}

/// INT-017, INT-032: after the existing ALSO line, check any other pre-ZIP job once.
async fn tell_remaining<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (first, checked): (Uuid, Option<Uuid>),
    (reached, settings): ((&str, Option<&str>), Settings),
) -> Result<Vec<S::Out>, IntakeError> {
    let conversation = request.1;
    let mut texts = Vec::new();
    for job in models::request_jobs(tx, conversation).await? {
        if !models::conversation_state(tx, conversation)
            .await?
            .is_some_and(|(_, open)| open)
        {
            break;
        }
        if job == first || Some(job) == checked || !needs_coverage(tx, conversation, job).await? {
            continue;
        }
        let Some(trade) = crate::picture_text::job_trade(tx, (conversation, job)).await? else {
            continue;
        };
        if waits(tx, conversation, &trade).await? {
            continue;
        }
        let words = kept_words(tx, job).await?;
        let pairs = linked_pairs(tx, conversation, &trade, &words).await?;
        let told = (trade.as_str(), job, (words.as_str(), &pairs[..]));
        let next = tell(tx, sink, request, told, (reached, settings, false)).await?;
        let paused = coverage_paused(&next);
        texts.extend(next);
        if paused {
            break;
        }
    }
    Ok(texts)
}

/// CARD-001, LIC-043: use the linked job's own description and its own trade's stored
/// candidates, not a different job's description or candidate labels.
async fn linked_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
    words: &str,
) -> Result<Vec<Pair>, IntakeError> {
    let reading = keyword_reading(words);
    let read = Reading {
        trade,
        job_type: None,
    };
    if !words.is_empty() {
        return Ok(candidates(trade, [read, read], &reading).job_types);
    }
    let pairs = stored_pairs(tx, conversation, trade).await?;
    let own: Vec<_> = pairs.into_iter().filter(|(t, _)| t == trade).collect();
    Ok(rebuilt(trade, &own).job_types)
}

/// INT-032, D-1020, D-4441: SPLIT or ALSO before the step's answer, as the module comment says;
/// `Some` with the texts queued when the reply was taken as one (the step then reads nothing of
/// it), `None` otherwise. No words are kept.
async fn second_job(
    tx: &mut PgConnection,
    secret: &SecretString,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<Queued>>, IntakeError> {
    let Some(mut texts) =
        open_second_reply(tx, &TextSink(secret), request, place, settings).await?
    else {
        return Ok(None);
    };
    texts.extend(open_again(tx, secret, request, settings).await?);
    Ok(Some(texts))
}

/// Shared ALSO/SPLIT transition; the caller re-asks its own transport's open question.
async fn open_second_reply<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Option<Vec<S::Out>>, IntakeError> {
    let (msg, conversation) = request;
    let ids = (place.homeowner, conversation);
    let at = msg.received_at;
    let mut texts = Vec::new();
    if let Some(trade) = split_trade(tx, request, place, S::PAGE).await? {
        let property = models::latest_property(tx, place.homeowner).await?;
        let job = open_job(tx, ids, (&trade, property), (false, at)).await?;
        // A real split offer names a declared second trade. A legacy offer with no reading
        // only opens the job; it must not invent a coverage candidate set.
        if place.trades.contains(&trade) {
            texts.extend(
                tell_opened_second(tx, sink, request, place, (&trade, job), settings).await?,
            );
        }
    } else if let Some(trade) = also_trade(tx, msg, place).await? {
        let job = open_job(tx, ids, (trade, None), (false, at)).await?;
        texts.extend(tell_opened_second(tx, sink, request, place, (trade, job), settings).await?);
    } else {
        return Ok(None);
    }
    Ok(Some(texts))
}

/// A declared second job opened after coverage uses the same path for ALSO and SPLIT.
async fn tell_opened_second<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    (trade, job): (&str, Uuid),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let Some(town) = place.town.as_deref().filter(|_| place.told) else {
        return Ok(Vec::new());
    };
    let words = match place.job {
        Some(first) => kept_words(tx, first).await?,
        None => String::new(),
    };
    let pairs = rebuilt(trade, &stored_pairs(tx, request.1, trade).await?).job_types;
    let told = (trade, job, (words.as_str(), &pairs[..]));
    let reached = ((town, place.zip.as_deref()), settings, false);
    tell(tx, sink, request, told, reached).await
}

/// INT-032, D-1020, D-4441: only the first reply on either channel can accept the offer.
/// A carrier reply has already written its own `heard` row. The page writes its marker
/// after dispatch. Strictly later timestamps exclude the turn that produced the offer.
async fn split_trade(
    tx: &mut PgConnection,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
    page: bool,
) -> Result<Option<String>, IntakeError> {
    if !is_split_reply(msg.inbound.words) {
        return Ok(None);
    }
    let received = msg.received_at.to_sqlx();
    let offered = sqlx::query_scalar!(
        r#"SELECT o.choice AS "choice!" FROM intake.intake_answer o
           WHERE o.conversation_id = $1 AND o.question_id = $2 AND o.choice IS NOT NULL
             AND o.answered_at < $3
             AND ($5 OR EXISTS (SELECT 1 FROM intake.intake_answer h WHERE h.conversation_id = $1
               AND h.question_id = $4 AND h.inbox_id = $6 AND h.answered_at > o.answered_at))
             AND NOT EXISTS (SELECT 1 FROM intake.intake_answer h WHERE h.conversation_id = $1
               AND h.answered_at > o.answered_at
               AND (starts_with(h.question_id, 'page_turn.')
                 OR (h.question_id = $4 AND ($5 OR h.inbox_id IS DISTINCT FROM $6))))
           ORDER BY o.answered_at DESC, o.id DESC LIMIT 1"#,
        conversation,
        SPLIT_OFFER,
        received,
        HEARD,
        page,
        msg.inbox_id
    )
    .fetch_optional(tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(offered.filter(|t| !place.job_trades.contains(t)))
}

/// INT-032, INT-027: the second trade an ALSO or TAMBIÉN reply opens: the request's second
/// `trade_reading` trade when its first one has a job link and the second none, and the
/// name-and-address question is not open; else `None`.
async fn also_trade<'p>(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    place: &'p Place,
) -> Result<Option<&'p str>, IntakeError> {
    let linked = |t: &&String| place.job_trades.contains(t);
    let first_open = place.trades.first().is_some_and(|t| linked(&t));
    let second = place.trades.get(1).filter(|t| first_open && !linked(t));
    let Some(trade) = second.filter(|_| starts_second(msg.inbound.words)) else {
        return Ok(None);
    };
    if name_address_open(tx, msg.contact).await? {
        return Ok(None);
    }
    Ok(Some(trade.as_str()))
}

/// Job `job`'s kept words (its scrubbed description), which the coverage count reads; empty when
/// none were kept.
pub(crate) async fn kept_words(tx: &mut PgConnection, job: Uuid) -> Result<String, IntakeError> {
    let kept = description(tx, job)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    Ok(kept.map(|d| d.text()).unwrap_or_default())
}

/// INT-014, INT-015, D-4441, INT-005 (D-7288): the open step-5 question again with no row
/// written: `trade_ask` once asked while no trade is read, else the trade question
/// ([`trade_opinion::again`]) or "Which fits best?" while asked and not answered; else nothing. An
/// AI-turn hand-off a 911 hold kept pending is claimed here (no later turn or backstop sends it)
/// and its step taken: with no trade read the trade question, never asked, is asked as
/// [`ask_trade`] asks it; with one, step 5 runs as it would have ([`trade_check`], D-7602).
async fn open_question_again<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let conversation = request.1;
    let pending = crate::ai_turn::claim_pending(tx, conversation, request.0.received_at).await?;
    let Some(trade) = place.trades.first() else {
        if asked(tx, conversation, TRADE_ASK).await? == 0 {
            if pending {
                return ask_trade(tx, sink, request, settings).await;
            }
            return Ok(Vec::new());
        }
        return Ok(vec![send_trade_ask(tx, sink, request, settings).await?]);
    };
    if let Some(town) = place.town.as_deref().filter(|_| pending)
        && trade_opinion::awaits_reading(tx, conversation, place).await?
    {
        let reached = (town, place.zip.as_deref());
        return trade_check(tx, sink, request, (place, reached), settings).await;
    }
    if let Some(question) = trade_opinion::again(tx, sink, request, settings).await? {
        return Ok(vec![question]);
    }
    if waits(tx, conversation, trade).await? {
        let label = trade_label(trade);
        let body = render(
            JOB_UNSURE,
            request_language(tx, conversation).await?,
            settings.spanish_conversations_on,
            &[("trade", &label)],
        )
        .map_err(|_| IntakeError::Template)?
        .body;
        return Ok(vec![sink.body(tx, request, JOB_UNSURE, &body).await?]);
    }
    let latest = models::latest_answer(tx, conversation, WHICH_FITS).await?;
    if latest.as_deref() != Some(ASKED) {
        return Ok(Vec::new());
    }
    let found = rebuilt(trade, &stored_pairs(tx, conversation, trade).await?);
    let Some(options) = found.which_fits else {
        return Ok(Vec::new());
    };
    Ok(vec![ask_fit(tx, sink, request, &options, settings).await?])
}

/// How many times step-marker question `question` was asked in `conversation`.
pub(crate) async fn asked(
    tx: &mut PgConnection,
    conversation: Uuid,
    question: &str,
) -> Result<i64, IntakeError> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM intake.intake_answer WHERE conversation_id = $1
             AND question_id = $2 AND choice = $3"#,
        conversation,
        question,
        ASKED
    )
    .fetch_one(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

/// INT-016, INT-015, D-4441: no trade is read and this reply named none: `trade_ask` while it was
/// asked fewer than twice (a [`TRADE_ASK`] marker each time), else nothing and the request waits;
/// each later reply is still read as the trade answer. Never the INT-017 reply for want of a trade.
async fn ask_trade<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    if asked(tx, conversation, TRADE_ASK).await? >= 2 {
        return Ok(Vec::new());
    }
    models::insert_plain(tx, conversation, (TRADE_ASK, ASKED), msg.received_at).await?;
    Ok(vec![send_trade_ask(tx, sink, request, settings).await?])
}

/// D-4441, TXT-003: queues `trade_ask` in the request's language (Spanish only while on).
async fn send_trade_ask<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let template = (
        TRADE_ASK_TEMPLATE,
        request_language(tx, conversation).await?,
    );
    let on = settings.spanish_conversations_on;
    sink.template(tx, (msg, conversation), template, on).await
}

/// INT-014, INT-012, TXT-003: queues "Which fits best?" in the request's language (Spanish only
/// while on), `options` numbered from 1 after it (the job type labels as `matching` reads them
/// back, D-103); writes no row.
async fn ask_fit<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    options: &[String],
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let options: Vec<String> = options
        .iter()
        .map(|o| match o.strip_suffix("_other") {
            Some(t) => format!("other {}", trade_label(t)),
            None => o.clone(),
        })
        .collect();
    send_options(tx, sink, request, (WHICH_FITS_TEMPLATE, &options), settings).await
}

/// INT-012, INT-013, INT-014, TXT-003: queues numbered question `template` in the request's language
/// (Spanish only while on) with `options` numbered from 1 after it; writes no row.
pub(crate) async fn send_options<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    (template, options): (&'static str, &[String]),
    settings: Settings,
) -> Result<S::Out, IntakeError> {
    let language = request_language(tx, request.1).await?;
    let on = settings.spanish_conversations_on;
    let mut body = render(template, language, on, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    for (n, option) in (1..).zip(options) {
        body.push_str(&format!(" {n}) {option}"));
    }
    sink.body(tx, request, template, &body).await
}

/// What step 5 does before the coverage line (INT-014).
enum Fit<T> {
    /// "Which fits best?" was asked; the coverage line waits for her reply.
    Asked(T),
    /// Go on to the coverage line with these candidate pairs.
    Go(Vec<(String, String)>),
}

/// INT-014, INT-015, INT-012, INT-040, D-103, D-105: "Which fits best?" before the coverage line
/// when the stored candidates call for it ([`rebuilt`]): asked once (an `asked` marker), its
/// reply read by `Candidates::fit_step`: a chosen job type is stored as the request's one pair
/// ([`store_pairs`], marker `chosen`), an unusable reply asks once more with the same options in
/// the same order, a second one or "Not sure" keeps every candidate (marker `kept`, or
/// `kept_unsure` when `routing_confidence::after_fit` marks the card, INT-040). Her reply is never
/// kept as words.
async fn fit_turn<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    trade: &str,
    settings: Settings,
) -> Result<Fit<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let latest = models::latest_answer(tx, conversation, WHICH_FITS).await?;
    if latest.as_deref().is_some_and(|l| l != ASKED) {
        return Ok(Fit::Go(final_pairs(tx, conversation, trade).await?));
    }
    let found = rebuilt(trade, &stored_pairs(tx, conversation, trade).await?);
    let Some(options) = found.which_fits.clone() else {
        return Ok(Fit::Go(found.job_types));
    };
    let times = asked(tx, conversation, WHICH_FITS).await?;
    let step = match times {
        0 => FitStep::AskAgain(options),
        n => found.fit_step(msg.inbound.words, u8::try_from(n).unwrap_or(2)),
    };
    let at = msg.received_at;
    let mark = match (&step, after_fit(&step)) {
        (FitStep::AskAgain(options), _) => {
            models::insert_plain(tx, conversation, (WHICH_FITS, ASKED), at).await?;
            let queued = ask_fit(tx, sink, request, options, settings).await?;
            return Ok(Fit::Asked(queued));
        }
        (FitStep::Chosen(_), _) => CHOSEN,
        (_, Some(out)) if out.not_certain => "kept_unsure",
        _ => "kept",
    };
    let (FitStep::Chosen(kept) | FitStep::KeepAll(kept)) = step else {
        return Ok(Fit::Go(found.job_types));
    };
    if mark == CHOSEN {
        replace_pairs(tx, conversation, trade, &kept.job_types, at).await?;
    } else if mark == "kept_unsure" {
        mark_unsure(tx, conversation, trade, at).await?;
    }
    models::insert_plain(tx, conversation, (WHICH_FITS, mark), at).await?;
    Ok(Fit::Go(kept.job_types))
}

/// D-4602: a job type label folded for the `intake_answer.choice` check: lower case, every run
/// of other characters one `_` ("AC not cooling" is `ac_not_cooling`).
pub(crate) fn label_code(label: &str) -> String {
    let mut code = String::new();
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            code.push(c.to_ascii_lowercase());
        } else if !code.ends_with('_') {
            code.push('_');
        }
    }
    code.trim_end_matches('_').to_owned()
}

/// D-4602, D-4618, INT-007, INT-049: stores the keyword pairs of `reading` (its `job_types`,
/// `boundary` and `licensed_only`) as one set at `at`, codes only, never her words.
async fn store_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    reading: &KeywordReading,
    at: Timestamp,
) -> Result<(), IntakeError> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let all = reading.job_types.iter().chain(&reading.boundary);
    for (t, j) in all.chain(&reading.licensed_only) {
        let pair = ((*t).to_owned(), (*j).to_owned());
        if !pairs.contains(&pair) {
            pairs.push(pair);
        }
    }
    write_pairs(tx, conversation, &pairs, at).await
}

/// D-4602: writes `pairs` as `job_type.<trade>` rows, every one at `at` (one set).
pub(crate) async fn write_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    pairs: &[(String, String)],
    at: Timestamp,
) -> Result<(), IntakeError> {
    for (trade, label) in pairs {
        let question = format!("{JOB_TYPE}{trade}");
        models::insert_plain(tx, conversation, (&question, &label_code(label)), at).await?;
    }
    Ok(())
}

/// D-4602: a replacement owns a complete snapshot, including cross-trade boundary pairs.
/// Before any replacement the original T716 partition is the source of the initial candidates.
pub(crate) async fn stored_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Vec<(String, String)>, IntakeError> {
    let rows = match scope_generation(tx, conversation, trade).await? {
        Some(generation) => scoped_rows(tx, conversation, generation).await?,
        None => legacy_rows(tx, conversation, trade).await?,
    };
    decode_pairs(tx, rows).await
}

/// Legacy initial reading: never resurrect an older per-trade row.
async fn legacy_rows(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Vec<Pair>, IntakeError> {
    let rows = sqlx::query!(
        r#"SELECT substr(a.question_id, 10) AS "trade!", a.choice AS "choice!"
           FROM intake.intake_answer a WHERE a.conversation_id = $1 AND a.choice IS NOT NULL
             AND starts_with(a.question_id, $2)
             AND a.answered_at = (SELECT max(b.answered_at) FROM intake.intake_answer b
               WHERE b.conversation_id = $1 AND starts_with(b.question_id, $2))
             AND NOT EXISTS (SELECT 1 FROM intake.intake_answer r WHERE r.conversation_id = $1
               AND r.question_id = $3 AND r.choice = substr(a.question_id, 10) AND r.choice <> $4)
           ORDER BY a.question_id, a.choice"#,
        conversation,
        JOB_TYPE,
        TRADE_READING,
        trade
    )
    .fetch_all(tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(rows.into_iter().map(|r| (r.trade, r.choice)).collect())
}

/// Numeric generations distinguish replacements even when two turns share a timestamp.
async fn scope_generation(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
) -> Result<Option<i64>, IntakeError> {
    let question = format!("job_set.{trade}");
    sqlx::query_scalar!(
        "SELECT max(choice::bigint) FROM intake.intake_answer \
         WHERE conversation_id=$1 AND question_id=$2",
        id,
        question
    )
    .fetch_one(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

async fn scoped_rows(
    tx: &mut PgConnection,
    id: Uuid,
    generation: i64,
) -> Result<Vec<Pair>, IntakeError> {
    let prefix = format!("job_set_pair.{generation}.");
    let rows = sqlx::query!(
        r#"SELECT substr(question_id, length($2)+1) AS "trade!", choice AS "choice!"
           FROM intake.intake_answer
           WHERE conversation_id=$1 AND starts_with(question_id,$2) AND choice IS NOT NULL
           ORDER BY question_id, choice"#,
        id,
        prefix
    )
    .fetch_all(tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(rows.into_iter().map(|r| (r.trade, r.choice)).collect())
}

/// Only known keyword, licensed-only or catalog labels can enter the matching set.
/// Catalog fallback labels are read once per trade in this decode (L-1786, D-4618).
async fn decode_pairs(tx: &mut PgConnection, rows: Vec<Pair>) -> Result<Vec<Pair>, IntakeError> {
    let mut pairs = Vec::new();
    let mut catalog_by_trade = BTreeMap::new();
    for (trade, choice) in rows {
        let Some(label) = decoded_label(tx, &mut catalog_by_trade, &trade, &choice).await? else {
            continue;
        };
        let pair = (trade, label);
        if !pairs.contains(&pair) {
            pairs.push(pair);
        }
    }
    Ok(pairs)
}

/// Compiled-in labels first, then this decode's cached catalog labels for `trade`.
async fn decoded_label(
    tx: &mut PgConnection,
    catalog_by_trade: &mut BTreeMap<String, Vec<String>>,
    trade: &str,
    choice: &str,
) -> Result<Option<String>, IntakeError> {
    let known = stored_job_types_of(trade);
    if let Some(label) = known.into_iter().find(|l| label_code(l) == choice) {
        return Ok(Some(label.to_owned()));
    }
    if !catalog_by_trade.contains_key(trade) {
        catalog_by_trade.insert(trade.to_owned(), catalog_labels(tx, trade).await?);
    }
    Ok(catalog_by_trade
        .get(trade)
        .into_iter()
        .flatten()
        .find(|label| label_code(label) == choice)
        .cloned())
}

/// A scope's generation is allocated under the existing request turn lock. Pair rows and its
/// marker commit together. Question/choice values contain only catalog codes and a counter.
async fn save_scope(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    pairs: &[Pair],
    at: Timestamp,
) -> Result<(), IntakeError> {
    let generation = sqlx::query_scalar!(
        r#"SELECT coalesce(max(choice::bigint),0)+1 AS "generation!" FROM intake.intake_answer
           WHERE conversation_id=$1 AND starts_with(question_id,'job_set.')"#,
        id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    for (candidate, label) in pairs {
        let question = format!("job_set_pair.{generation}.{candidate}");
        models::insert_plain(tx, id, (&question, &label_code(label)), at).await?;
    }
    models::insert_plain(
        tx,
        id,
        (&format!("job_set.{trade}"), &generation.to_string()),
        at,
    )
    .await
}

/// D-4602, D-105, D-102: `trade`'s candidates rebuilt from stored `pairs` by
/// `matching::candidates`, each pair put back where `matching::pair_kind` says the rules put it
/// (licensed-only, license-boundary or plain); a label of `trade` no rule names stands as a
/// reading of it.
fn rebuilt(trade: &str, pairs: &[(String, String)]) -> Candidates {
    let mut kw = KeywordReading::default();
    let mut plain = Vec::new();
    for (t, j) in pairs {
        match pair_kind(t, j) {
            PairKind::LicensedOnly(p) => kw.licensed_only.push(p),
            PairKind::Boundary(p) => {
                kw.job_types.push(p);
                kw.boundary.push(p);
            }
            PairKind::Plain(p) => kw.job_types.push(p),
            PairKind::Unknown if t == trade => plain.push(j.as_str()),
            PairKind::Unknown => {}
        }
    }
    let read = Reading {
        trade,
        job_type: plain.first().copied(),
    };
    let mut found = candidates(trade, [read, read], &kw);
    for label in plain {
        let pair = (trade.to_owned(), label.to_owned());
        if !found.job_types.contains(&pair) {
            found.job_types.push(pair);
        }
    }
    found
}

/// D-5606, CARD-001: the pairs a card send uses for `trade`'s job, read by [`final_pairs`] as
/// the coverage count reads them; `None` when the request stored no (trade, job type) pair, so
/// the send keeps the stored card's facts.
pub(crate) async fn send_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Option<Vec<(String, String)>>, IntakeError> {
    if stored_pairs(tx, conversation, trade).await?.is_empty() {
        return Ok(None);
    }
    Ok(Some(final_pairs(tx, conversation, trade).await?))
}

/// D-4602, INT-014: `trade`'s candidate pairs: the chosen set once "Which fits best?" chose one
/// (`<trade>_other` when the choice was that), else [`rebuilt`]'s.
async fn final_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Vec<(String, String)>, IntakeError> {
    let pairs = stored_pairs(tx, conversation, trade).await?;
    let chosen = models::latest_answer(tx, conversation, WHICH_FITS).await?;
    let unsure = models::latest_answer(tx, conversation, &format!("fit_unsure.{trade}")).await?;
    let scoped = scope_generation(tx, conversation, trade).await?.is_some();
    let final_set = models::latest_answer(tx, conversation, &format!("job_set_final.{trade}"))
        .await?
        .is_some();
    if !pairs.is_empty()
        && (final_set || (!scoped && chosen.as_deref() == Some(CHOSEN)) || unsure.is_some())
    {
        return Ok(pairs);
    }
    Ok(rebuilt(trade, &pairs).job_types)
}

/// D-5400, D-7601, PRIV-008, INT-007: on the turn that opens the request's first `job`, keeps the
/// scrubbed words [`read_first`] held under the request's own ID as the job's description, keyed
/// with the request's first message (scrubbed again, as `order::keep_words` always does), and
/// deletes the held row, in the same transaction. Returns the words; empty when none were held.
async fn keep_held_words(
    tx: &mut PgConnection,
    (conversation, job): (Uuid, Uuid),
    at: Timestamp,
) -> Result<String, IntakeError> {
    let held = kept_words(tx, conversation).await?;
    if held.is_empty() {
        return Ok(held);
    }
    let first = sqlx::query_scalar!(
        "SELECT first_inbox_id FROM intake.conversation WHERE id = $1",
        conversation
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    keep_words(tx, (conversation, job), first, (&held, at)).await?;
    purge_job_text(tx, conversation)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    Ok(held)
}

/// What step 5's reading of a request with no trade came to ([`named_trade`]).
enum Named {
    /// The AI turn takes the step after the commit (AI-029).
    HandedOff,
    /// The trade, its new job and the words the coverage step reads.
    Trade(String, Uuid, String),
    /// No trade was named.
    Nothing,
}

/// AI-029, AI-028, INT-049, LIC-017, PRIV-008 (D-5178, D-7601): step 5 with no trade read. The AI
/// turn gets her held description and this reply, each with any ZIP cut; else the reply is read as
/// the trade answer ([`trade_answer`]). When that opens the job, the held description becomes the
/// job's kept words and the coverage step reads it with the reply, which is still never kept.
async fn named_trade(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    (homeowner, conversation): (Uuid, Uuid),
    session: Option<Uuid>,
) -> Result<Named, IntakeError> {
    let held = kept_words(tx, conversation).await?;
    let text = step_words(&without_zip(&held), &without_zip(msg.inbound.words));
    if crate::ai_turn::hand_off(tx, msg, (conversation, session), &text).await? {
        return Ok(Named::HandedOff);
    }
    let Some((trade, job)) = trade_answer(tx, msg, (homeowner, conversation)).await? else {
        return Ok(Named::Nothing);
    };
    let held = keep_held_words(tx, (conversation, job), msg.received_at).await?;
    let words = step_words(&held, msg.inbound.words);
    Ok(Named::Trade(trade, job, words))
}

/// D-7601: her `held` description and this turn's `reply` as one text: the reply alone when nothing
/// is held or it already holds the description (the AI turn's text does), the description alone
/// when the reply has no letter (a bare ZIP).
fn step_words(held: &str, reply: &str) -> String {
    if held.is_empty() || reply.contains(held) {
        reply.to_owned()
    } else if crate::ai_turn::has_letter(reply) {
        format!("{held} {reply}")
    } else {
        held.to_owned()
    }
}

/// INT-016, INT-043, INT-009, D-4441: her reply read as the trade answer; its first keyword trade
/// opens the request's first job through [`open_job`], keyed with her newest property and with no
/// INT-009 lookup (INT-007 governs a message's own words, not the order opening the job her answer
/// named, so a one-word "plumbing" opens it too), then its `trade_reading` row and its keyword
/// pairs ([`store_pairs`], codes only) are written; her words are never kept (D-4360, D-4441).
/// INT-040, D-105, D-7596: a trade the AI is sure of comes before the keyword one, and its job type
/// joins the stored pairs (`AiPick::pair`); the keyword pairs all stay.
async fn trade_answer(
    tx: &mut PgConnection,
    msg: &TextIn<'_>,
    (homeowner, conversation): (Uuid, Uuid),
) -> Result<Option<(String, Uuid)>, IntakeError> {
    let reading = keyword_reading(msg.inbound.words);
    let ai = crate::ai_turn::read_pick();
    let read = ai.as_ref().map(|pick| pick.trade.as_str());
    let Some(trade) = read.or_else(|| reading.trades.first().copied()) else {
        return Ok(None);
    };
    let at = msg.received_at;
    let property = models::latest_property(tx, homeowner).await?;
    let job = open_job(
        tx,
        (homeowner, conversation),
        (trade, property),
        (false, at),
    )
    .await?;
    models::insert_plain(tx, conversation, (TRADE_READING, trade), at).await?;
    store_pairs(tx, conversation, &reading, at).await?;
    if let Some(pair) = ai.as_ref().and_then(|pick| pick.pair(&reading)) {
        write_pairs(tx, conversation, &[pair], at).await?;
    }
    Ok(Some((trade.to_owned(), job)))
}

/// INT-016, INT-017, LIC-046, D-4441: `job`'s coverage line. For the first job (`first`) a trade
/// in no open category gets the INT-017 reply through `routing::apply`, else the `trade_check`
/// marker is written; a second job keeps its own refusal reason. Otherwise the
/// count, by `quotes::api::pair_coverage` for the stored candidate `pairs` (D-4777), goes through
/// `routing::tell_coverage`. LIC-017, LIC-018 (T776, D-5081): `route` reads `words`, the
/// move reading of `refusal_inputs::move_states` and the candidate job types, so a move leaving
/// Arizona or a property-management request is refused here ([`refuse_card`] checks again later).
async fn tell<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    (trade, job, (words, pairs)): (&str, Uuid, (&str, &[Pair])),
    ((town, zip), settings, first): ((&str, Option<&str>), Settings, bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let normalized = expanded_pairs(tx, trade, pairs).await?;
    let job_types: Vec<&str> = normalized.iter().map(|(_, j)| j.as_str()).collect();
    let area = [town];
    let req = Request {
        town,
        area: &area,
        trade,
        trade_open: trade_is_open(tx, trade).await?,
        words,
        move_states: move_states(words),
        job_types: &job_types,
    };
    let label = trade_label(trade);
    let routing = Routing {
        conversation,
        msg,
        language: request_language(tx, conversation).await?,
        spanish_on: settings.spanish_conversations_on,
        label: &label,
        job_type: None,
    };
    tell_routed(
        tx,
        sink,
        &routing,
        &req,
        (job, pairs, &normalized),
        ((town, zip), first),
    )
    .await
}

/// Route the normalized candidates, then write coverage markers only for an actual answer.
async fn tell_routed<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    routing: &Routing<'_>,
    req: &Request<'_>,
    (job, original, normalized): (Uuid, &[Pair], &[Pair]),
    (reached, first): ((&str, Option<&str>), bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let (conversation, at, trade) = (routing.conversation, routing.msg.received_at, req.trade);
    let (told, split) = match route(req) {
        Outcome::Continue => {
            if normalized != original {
                replace_pairs(tx, conversation, trade, normalized, at).await?;
                mark_unsure(tx, conversation, trade, at).await?;
            }
            let coverage = count(tx, reached, trade, normalized).await?;
            if coverage_waits(tx, routing, req, normalized, reached, &coverage).await? {
                return unsure_reply(tx, sink, routing, req, job).await;
            }
            settle_wait(tx, conversation, trade, at).await?;
            if first {
                models::insert_plain(tx, conversation, (TRADE_CHECK, "told"), at).await?;
            }
            let split = matches!(coverage, Coverage::Split);
            let told = sink
                .coverage(tx, (req, coverage, job), routing, !first)
                .await?;
            (told, split)
        }
        outcome => {
            let linked = (!first).then_some(job);
            let told = sink.apply(tx, (req, outcome), routing, linked).await?;
            if first {
                return Ok(told.into_iter().collect());
            }
            (told, false)
        }
    };
    if told.is_some() && !split {
        let marker = format!("coverage_done.{trade}");
        models::insert_plain(tx, conversation, (&marker, "told"), at).await?;
        models::insert_plain(tx, conversation, (&coverage_marker(job), "told"), at).await?;
    }
    Ok(told.into_iter().collect())
}

/// D-4618: only actual catalog job types, never refused labels.
async fn catalog_labels(tx: &mut PgConnection, trade: &str) -> Result<Vec<String>, IntakeError> {
    #[cfg(test)]
    tests::CATALOG_LABEL_READS.with(|n| n.set(n.get() + 1));
    let stored = category(tx, trade)
        .await
        .map_err(|_| IntakeError::Database)?
        .ok_or(IntakeError::Database)?;
    Ok(stored.job_types.into_iter().map(|j| j.name).collect())
}

/// D-4602: expand the synthetic own-trade candidate; explicitly named pairs remain.
async fn expanded_pairs(
    tx: &mut PgConnection,
    trade: &str,
    pairs: &[Pair],
) -> Result<Vec<Pair>, IntakeError> {
    let placeholder = format!("{trade}_other");
    if !pairs.iter().any(|(t, j)| t == trade && j == &placeholder) {
        return Ok(pairs.to_vec());
    }
    let mut expanded: Vec<Pair> = pairs
        .iter()
        .filter(|(t, j)| t != trade || j != &placeholder)
        .cloned()
        .collect();
    if !expanded.iter().any(|(t, _)| t == trade) {
        let mut labels: Vec<String> = job_types_of(trade).into_iter().map(str::to_owned).collect();
        if labels.is_empty() {
            labels = catalog_labels(tx, trade).await?;
        }
        for label in labels {
            let pair = (trade.to_owned(), label);
            if !expanded.contains(&pair) {
                expanded.push(pair);
            }
        }
    }
    Ok(expanded)
}

/// Keep independent snapshots; also maintain T716's turn-time `job_type.*` projection.
async fn replace_pairs(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    pairs: &[Pair],
    at: Timestamp,
) -> Result<(), IntakeError> {
    let others = sqlx::query_scalar!(
        r#"SELECT DISTINCT choice AS "choice!" FROM intake.intake_answer WHERE conversation_id=$1
           AND question_id=$2 AND choice IS NOT NULL AND choice<>$3"#,
        id,
        TRADE_READING,
        trade
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    let mut set = pairs.to_vec();
    for other in others {
        let other_pairs = stored_pairs(tx, id, &other).await?;
        if scope_generation(tx, id, &other).await?.is_none() {
            save_scope(tx, id, &other, &other_pairs, at).await?;
        }
        for pair in other_pairs {
            if !set.contains(&pair) {
                set.push(pair);
            }
        }
    }
    save_scope(tx, id, trade, pairs, at).await?;
    models::insert_plain(tx, id, (&format!("job_set_final.{trade}"), "yes"), at).await?;
    write_pairs(tx, id, &set, at).await
}

/// Only a pending clarification treats a marked carrier picture as photo-only.
/// Page turns and captions answering other order questions keep their normal path.
pub(crate) async fn clarification_picture<S: Seam>(
    tx: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
) -> Result<bool, IntakeError> {
    if S::PAGE {
        return Ok(false);
    }
    Ok(picture_request(tx, msg.inbox_id)
        .await?
        .is_some_and(|(owner, _)| owner == id))
}

/// INT-019: only a named own-trade job type answers a pending clarification.
fn clarify(trade: &str, words: &str) -> Option<Vec<Pair>> {
    let read = Reading {
        trade,
        job_type: None,
    };
    let mut pairs = candidates(trade, [read, read], &keyword_reading(words)).job_types;
    let placeholder = format!("{trade}_other");
    if !pairs.iter().any(|(t, j)| t == trade && j != &placeholder) {
        return None;
    }
    pairs.retain(|(t, j)| t != trade || j != &placeholder);
    Some(pairs)
}

async fn mark_unsure(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    at: Timestamp,
) -> Result<(), IntakeError> {
    let question = format!("fit_unsure.{trade}");
    if models::latest_answer(tx, id, &question).await?.as_deref() != Some("not_certain") {
        models::insert_plain(tx, id, (&question, "not_certain"), at).await?;
    }
    Ok(())
}

pub(crate) async fn waits(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
) -> Result<bool, IntakeError> {
    Ok(
        models::latest_answer(tx, id, &format!("{JOB_UNSURE}.{trade}"))
            .await?
            .as_deref()
            == Some(WAITING),
    )
}

async fn settle_wait(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    at: Timestamp,
) -> Result<(), IntakeError> {
    if waits(tx, id, trade).await? {
        models::insert_plain(tx, id, (&format!("{JOB_UNSURE}.{trade}"), "resolved"), at).await?;
    }
    Ok(())
}

/// D-5550: a partial eligible pool, not a total refusal, triggers INT-040.
async fn coverage_waits(
    tx: &mut PgConnection,
    routing: &Routing<'_>,
    req: &Request<'_>,
    pairs: &[Pair],
    reached: (&str, Option<&str>),
    coverage: &Coverage,
) -> Result<bool, IntakeError> {
    if !matches!(route(req), Outcome::Continue)
        || !matches!(coverage, Coverage::NotCovered)
        || models::latest_answer(
            tx,
            routing.conversation,
            &format!("fit_unsure.{}", req.trade),
        )
        .await?
        .as_deref()
            != Some("not_certain")
    {
        return Ok(false);
    }
    for pair in pairs.iter().filter(|(t, _)| t == req.trade) {
        let job_types = [pair.1.as_str()];
        let single = Request {
            job_types: &job_types,
            ..*req
        };
        if matches!(route(&single), Outcome::Continue)
            && matches!(count(tx, reached, req.trade, std::slice::from_ref(pair)).await?, Coverage::Send(n) if n > 0)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// INT-040, WORD-028: send via the same guarded text or bound-page transport.
async fn unsure_reply<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    routing: &Routing<'_>,
    req: &Request<'_>,
    job: Uuid,
) -> Result<Vec<S::Out>, IntakeError> {
    let id = routing.conversation;
    let at = routing.msg.received_at;
    if !waits(tx, id, req.trade).await? {
        models::insert_plain(
            tx,
            id,
            (&format!("{JOB_UNSURE}.{}", req.trade), WAITING),
            at,
        )
        .await?;
    }
    unsure_demand(tx, routing, req, job).await?;
    let body = render(
        JOB_UNSURE,
        routing.language,
        routing.spanish_on,
        &[("trade", routing.label)],
    )
    .map_err(|_| IntakeError::Template)?
    .body;
    Ok(vec![
        sink.body(tx, (routing.msg, id), JOB_UNSURE, &body).await?,
    ])
}

/// OPS-041: one durable recruiting-demand row and notice per request/trade, no homeowner details.
async fn unsure_demand(
    tx: &mut PgConnection,
    routing: &Routing<'_>,
    req: &Request<'_>,
    job: Uuid,
) -> Result<(), IntakeError> {
    let id = routing.conversation;
    let at = routing.msg.received_at;
    let key = format!("{NOT_COVERED_KIND}.{id}.{}", req.trade);
    let marker = format!("unsure_demand.{}", req.trade);
    if models::latest_answer(tx, id, &marker).await?.is_some() {
        return Ok(());
    }
    models::insert_plain(tx, id, (&marker, "logged"), at).await?;
    models::insert_demand(tx, id, (req.town, req.trade, None), at).await?;
    let number = job_number(tx, job).await.map_err(|_| IntakeError::Job)?;
    let payload = json!({"conversation": id, "trade": req.trade, "label": routing.label,
        "town": req.town, "number": number, "month_count": demand_month_count(tx, at).await?});
    let mut task = NewTask::new(NOT_COVERED_KIND, payload, at);
    task.dedupe_key = Some(key);
    enqueue_task(tx, &task)
        .await
        .map(drop)
        .map_err(|_| IntakeError::Database)
}

/// OPS-041: distinct requests in the Arizona month through this turn; T704 reuses this helper.
pub(crate) async fn demand_month_count(
    db: &mut PgConnection,
    at: Timestamp,
) -> Result<i64, IntakeError> {
    let first = at.to_zoned(arizona()).date().first_of_month();
    let start = first
        .to_zoned(arizona())
        .map_err(|_| IntakeError::Database)?
        .timestamp();
    let (start, at) = (start.to_sqlx(), at.to_sqlx());
    sqlx::query_scalar!(
        r#"SELECT count(DISTINCT conversation_id) AS "count!" FROM intake.recruiting_demand
           WHERE created_at >= $1 AND created_at <= $2"#,
        start,
        at
    )
    .fetch_one(db)
    .await
    .map_err(|_| IntakeError::Database)
}

/// CARD-001, INT-017, LIC-043, D-4777: the coverage `quotes::api::pair_coverage` counts in
/// `(town, zip)` for `trade`'s stored candidate `pairs`, each under its own trade's license.
async fn count(
    tx: &mut PgConnection,
    (town, zip): (&str, Option<&str>),
    trade: &str,
    pairs: &[(String, String)],
) -> Result<Coverage, IntakeError> {
    pair_coverage(tx, ((town, zip), &facts(trade, pairs)), pairs)
        .await
        .map_err(|_| IntakeError::Quotes)
}

/// CARD-001, D-102, D-4777: the card facts of `trade`'s job: every candidate pair's job type.
fn facts(trade: &str, pairs: &[(String, String)]) -> CardFacts {
    CardFacts {
        category: trade.to_owned(),
        candidates: pairs.iter().map(|(_, j)| j.clone()).collect(),
        emergency: false,
    }
}

/// The open step after step 5, read from the stored rows (INT-043).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// Step 6: "How soon?" has no answer.
    HowSoon,
    /// Step 6, answer 4: the day has no answer.
    Day,
    /// Step 7: the choice is due and not made.
    Choice,
    /// Step 8 and after: the trade questions, then step 11.
    Questions,
}

/// INT-030, INT-006, D-4360: the open step of `conversation` and its "How soon?" code. The choice
/// is due with no `emergency_choice` row after answer 1, or after any answer but 4 when a 911 text
/// was queued before that answer (as `service::answer_how_soon` reads it).
async fn open_step(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<(Open, Option<String>), IntakeError> {
    let r = sqlx::query!(
        r#"SELECT h.choice AS "soon?",
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = $1
               AND a.question_id = $3) AS "day!",
             EXISTS (SELECT 1 FROM intake.intake_answer a WHERE a.conversation_id = $1
               AND a.question_id = $4) AS "chosen!",
             EXISTS (SELECT 1 FROM intake.emergency_event e WHERE e.conversation_id = $1
               AND e.text_queued_at IS NOT NULL AND e.created_at <= h.answered_at) AS "listed!"
           FROM (VALUES (1)) one(n) LEFT JOIN LATERAL (SELECT a.choice, a.answered_at
             FROM intake.intake_answer a WHERE a.conversation_id = $1 AND a.question_id = $2
             ORDER BY a.answered_at DESC, a.id DESC LIMIT 1) h ON true"#,
        conversation,
        HOW_SOON,
        NEEDED_BY,
        CHOICE
    )
    .fetch_one(db)
    .await
    .map_err(|_| IntakeError::Database)?;
    let open = match r.soon.as_deref() {
        None => Open::HowSoon,
        Some(s) if s == Urgency::ByDay.code() && !r.day => Open::Day,
        Some(s) if s == Urgency::ByDay.code() => Open::Questions,
        Some(s) if !r.chosen && (s == Urgency::Today.code() || r.listed) => Open::Choice,
        Some(_) => Open::Questions,
    };
    Ok((open, r.soon))
}

/// INT-043, INT-030, INT-006, INT-033, INT-039, INT-027: asks the open step's question of a
/// request step 5 told the coverage: "How soon?", the day, the choice (the night count first,
/// INT-033; nothing while a SAFE hold waits, INT-005), else the next trade question or step 11.
async fn ask_step<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let (_, conversation) = request;
    let (Some(trade), Some(town)) = (place.trades.first(), place.town.as_deref()) else {
        return Ok(Vec::new());
    };
    let label = trade_label(trade);
    let within = Trade {
        category: trade,
        town,
        label: &label,
    };
    Ok(match open_step(tx, conversation).await?.0 {
        Open::HowSoon => vec![sink.soon(tx, request, settings).await?],
        Open::Day => {
            let template = (
                NEEDED_BY_TEMPLATE,
                request_language(tx, conversation).await?,
            );
            vec![
                sink.template(tx, request, template, settings.spanish_conversations_on)
                    .await?,
            ]
        }
        Open::Choice => sink.choice(tx, request, &within, settings).await?,
        Open::Questions => questions(tx, sink, request, place, (settings, false)).await?,
    })
}

/// INT-015, D-5400: the result of counting a screened, unusable reply.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Miss {
    /// The one permitted re-ask.
    First,
    /// The second distinct miss; apply the step's fallback.
    Second,
    /// A replay or an address miss after the second; do not re-ask.
    Later,
}

/// INT-015, PRIV-008: lock the homeowner and store at most two misses per question.
/// The only values are fixed codes and opaque inbox IDs in the marker keys, never reply words.
pub(crate) async fn count_miss(
    tx: &mut PgConnection,
    (msg, id): (&TextIn<'_>, Uuid),
    question: &str,
) -> Result<Miss, IntakeError> {
    let (homeowner, _) = models::conversation_state(tx, id)
        .await?
        .ok_or(IntakeError::UnknownRequest)?;
    models::lock_homeowner(tx, homeowner).await?;
    let first = format!("{question}_miss_first");
    let second = format!("{question}_miss_second");
    let seen = format!("{question}_miss.{}", msg.inbox_id.simple());
    if models::latest_answer(tx, id, &seen).await?.is_some()
        || models::latest_answer(tx, id, &second).await?.is_some()
    {
        return Ok(Miss::Later);
    }
    let (key, result) = if models::latest_answer(tx, id, &first).await?.is_some() {
        (&second, Miss::Second)
    } else {
        (&first, Miss::First)
    };
    models::insert_plain(tx, id, (key, "miss"), msg.received_at).await?;
    models::insert_plain(tx, id, (&seen, "miss"), msg.received_at).await?;
    Ok(result)
}

/// INT-030, INT-006, D-5400: feed the existing answer handlers their canonical fallback on
/// the second miss. Preserve the original inbox ID and time; no synthetic text is retained.
async fn bounded_answer<'a>(
    tx: &mut PgConnection,
    request: (&TextIn<'a>, Uuid),
    open: Open,
) -> Result<Option<TextIn<'a>>, IntakeError> {
    let (msg, _) = request;
    let (question, fallback, usable) = match open {
        Open::HowSoon => (
            HOW_SOON,
            "not sure",
            emergency::urgency(msg.inbound.words).is_some(),
        ),
        Open::Choice => (CHOICE, "2", emergency::choice(msg.inbound.words).is_some()),
        _ => return Ok(Some(*msg)),
    };
    let mut answer = *msg;
    if !usable {
        match count_miss(tx, request, question).await? {
            Miss::First => {}
            Miss::Second => answer.inbound.words = fallback,
            Miss::Later => return Ok(None),
        }
    }
    Ok(Some(answer))
}

/// INT-043, INT-030, INT-006, INT-029, INT-039: her reply read as the open step's answer after
/// step 5, through the step's own function. An unreadable answer gets the question again; an
/// answer that leaves no question open (2 or 3, the day, the choice, a night count of 0) goes on
/// to the trade questions in the same turn, after the cards on the emergency path.
async fn timing_answer<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    settings: Settings,
) -> Result<Vec<S::Out>, IntakeError> {
    let (_, conversation) = request;
    let (Some(trade), Some(town)) = (place.trades.first(), place.town.as_deref()) else {
        return Ok(Vec::new());
    };
    let label = trade_label(trade);
    let within = Trade {
        category: trade,
        town,
        label: &label,
    };
    let (mut texts, read) = match open_step(tx, conversation).await? {
        (Open::HowSoon, _) => {
            let Some(answer) = bounded_answer(tx, request, Open::HowSoon).await? else {
                return Ok(Vec::new());
            };
            sink.answer_soon(tx, (&answer, conversation), &within, settings)
                .await?
        }
        (Open::Day, _) => (Vec::new(), answer_day(tx, request).await?),
        (Open::Choice, soon) => {
            if let Some(told) = refuse_card(tx, sink, request, place).await? {
                return Ok(told);
            }
            let Some(card) = card_in(tx, conversation, place, soon.as_deref()).await? else {
                return Ok(Vec::new());
            };
            let Some(answer) = bounded_answer(tx, request, Open::Choice).await? else {
                return Ok(Vec::new());
            };
            let answered = choose_with_card(tx, &answer, &card).await?;
            (Vec::new(), answered.read.is_some())
        }
        (Open::Questions, _) => {
            return questions(tx, sink, request, place, (settings, true)).await;
        }
    };
    if !read || open_step(tx, conversation).await?.0 == Open::Questions {
        texts.extend(ask_step(tx, sink, request, place, settings).await?);
    }
    Ok(texts)
}

/// LIC-017, LIC-018, INT-017, D-5081, D-5178: the refusal check again on all the kept words of the
/// request's first job, before its card is built, shown or sent (her EDIT words arrive after
/// [`tell`]): a move leaving Arizona or a property-management request goes through
/// `routing::apply` (the INT-017 reply, the request closed, no recruiting-demand row, D-1008).
/// `Some` with the reply (none when the request was already closed) when refused, so the caller
/// stores, shows and sends no card; `None` when the card may go on.
async fn refuse_card<S: Seam>(
    tx: &mut PgConnection,
    sink: &S,
    (msg, conversation): (&TextIn<'_>, Uuid),
    place: &Place,
) -> Result<Option<Vec<S::Out>>, IntakeError> {
    let (Some(trade), Some(job), Some(town)) =
        (place.trades.first(), place.job, place.town.as_deref())
    else {
        return Ok(None);
    };
    let words = kept_words(tx, job).await?;
    let found = final_pairs(tx, conversation, trade).await?;
    let job_types: Vec<&str> = found.iter().map(|(_, j)| j.as_str()).collect();
    let req = Request {
        town,
        area: &[town],
        trade,
        trade_open: true,
        words: &words,
        move_states: move_states(&words),
        job_types: &job_types,
    };
    let outcome = route(&req);
    if outcome == Outcome::Continue {
        return Ok(None);
    }
    let label = trade_label(trade);
    let routing = Routing {
        conversation,
        msg,
        language: request_language(tx, conversation).await?,
        spanish_on: true,
        label: &label,
        job_type: None,
    };
    let told = sink.apply(tx, (&req, outcome), &routing, None).await?;
    Ok(Some(told.into_iter().collect()))
}

/// INT-029, CARD-007, INT-030: the card `order::choose_with_card` stores before the choice can
/// release the request's first job: its trade's and town's display names (`card_pool`), the
/// stored candidates ([`final_pairs`]), the "How soon?" answer `soon` and, when a 911 text was
/// sent, its situation ([`danger`]); the description is hers.
async fn card_in(
    tx: &mut PgConnection,
    conversation: Uuid,
    place: &Place,
    soon: Option<&str>,
) -> Result<Option<CardIn>, IntakeError> {
    let (Some(trade), Some(job), Some(town)) =
        (place.trades.first(), place.job, place.town.as_deref())
    else {
        return Ok(None);
    };
    let facts = facts(trade, &final_pairs(tx, conversation, trade).await?);
    let reached = (town, place.zip.as_deref());
    let pool = card_pool(tx, (reached, &facts), String::new(), None)
        .await
        .map_err(|_| IntakeError::Quotes)?;
    let timing = match soon {
        Some(s) if s == Urgency::Today.code() => Timing::Today,
        Some(s) if s == Urgency::NoRush.code() => Timing::NoRush,
        Some(s) if s == Urgency::NotSure.code() => Timing::NotSure,
        _ => Timing::NextFewDays,
    };
    let parts = CardParts {
        category: pool.category_name,
        town: pool.town_name,
        place: Site::House,
        description: String::new(),
        answers: Vec::new(),
        timing: Some(timing),
        danger: danger(tx, conversation).await?,
        photos: confirmed_photos(tx, job).await?,
        concept: None,
    };
    Ok(Some(CardIn {
        conversation,
        job,
        parts,
        category: trade.clone(),
        candidates: facts.candidates,
    }))
}

/// CARD-007, INT-004 (D-436, D-4833): the situation of the request's latest 911 text that was
/// sent, for the card's "911 text sent: ..." line; `None` when no 911 text went out.
async fn danger(tx: &mut PgConnection, conversation: Uuid) -> Result<Option<Danger>, IntakeError> {
    let kinds = [
        (Hazard::Gas, Danger::Gas),
        (Hazard::CoAlarm, Danger::CoAlarm),
        (Hazard::SmokeFire, Danger::SmokeOrFire),
        (Hazard::Electrical, Danger::Electrical),
        (Hazard::PowerLine, Danger::PowerLine),
    ];
    let events = models::events(tx, conversation).await?;
    let sent = events.iter().rev().find(|e| e.text_queued_at.is_some());
    Ok(sent.and_then(|e| {
        let kind = kinds.iter().find(|(hazard, _)| hazard.code() == e.matched);
        kind.map(|(_, danger)| *danger)
    }))
}

/// INT-039, INT-029, INT-004, INT-027, INT-044, INT-045: step 8 for the request's first job,
/// through `order::bank_turn` (`hear`: this text answers the open question). Nothing while a job
/// chosen as an emergency is not released (`question_bank::starts_now`). The next question goes as
/// [`TRADE_QUESTION_TEMPLATE`]; a gas or burning smell answer holds the order ([`hold_911`]); when
/// the set is done, steps 9 and 10 (`photos::photo_steps`: the photo ask, her answers to shown
/// photos, the look questions of a design category) and then step 11 (`order::ask_last_question`,
/// once per request; T675, D-4360).
async fn questions<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    place: &Place,
    (settings, hear): (Settings, bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let Some(active) = regular_place(tx, conversation, place).await? else {
        return Ok(Vec::new());
    };
    let (Some(trade), Some(job)) = (active.trades.first(), active.job) else {
        return Ok(Vec::new());
    };
    if waits(tx, conversation, trade).await? {
        return open_question_again(tx, sink, request, &active, settings).await;
    }
    let state = models::release_state(tx, conversation).await?;
    if !starts_now(state.emergency, state.consented && state.property.is_some()) {
        return Ok(Vec::new());
    }
    let secondary = active.job != place.job;
    let started = !secondary || secondary_started(tx, conversation, job).await?;
    let about = PhotoJob {
        trade,
        job,
        spanish_on: settings.spanish_conversations_on,
    };
    let texts = question_turn(
        tx,
        sink,
        request,
        about,
        (settings, state.emergency, secondary, hear && started),
    )
    .await?;
    if !started && !texts.is_empty() {
        let key = secondary_started_key(job);
        models::insert_plain(tx, conversation, (&key, "asked"), msg.received_at).await?;
    }
    Ok(texts)
}

/// A separate marker, not a bank answer: a coverage-only reply cannot answer an unseen question.
fn secondary_started_key(job: Uuid) -> String {
    format!("second_asked.{}", job.simple())
}

async fn secondary_started(
    tx: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
) -> Result<bool, IntakeError> {
    Ok(
        models::latest_answer_time(tx, conversation, &secondary_started_key(job))
            .await?
            .is_some(),
    )
}

/// INT-041, JOB-006, QH-001, R11, R12 (T718, D-4441, D-6581): the `CARD_TIMER_KIND` handler
/// `server` registers on the worker clock in place of `summary_step::run_card_timer_at`. One
/// transaction: the card-timer step runs as a savepoint (it locks the homeowner first, as a reply
/// does), then [`timer_next`] queues the second job's first question from stored rows, so the
/// approval and the question commit together and a rerun queues nothing new.
///
/// # Errors
///
/// A fixed [`HandlerError`] sentence on a bad payload or a failed step.
pub async fn run_card_timer_next_at(
    pool: PgPool,
    secret: SecretString,
    task: Claimed,
    now: Timestamp,
) -> Result<(), HandlerError> {
    let timer = timer_of(&task.payload).ok_or(HandlerError(TIMER_BAD_PAYLOAD))?;
    let failed = |_| HandlerError(TIMER_FAILED);
    let mut tx = pool.begin().await.map_err(failed)?;
    card_timer_step(&mut tx, &timer, now)
        .await
        .map_err(|_| HandlerError(TIMER_FAILED))?;
    if !timer.watch && now >= timer.due {
        timer_next(&mut tx, &secret, timer.conversation, now)
            .await
            .map_err(|_| HandlerError(TIMER_FAILED))?;
    }
    tx.commit().await.map_err(failed)
}

/// INT-039, INT-041, QH-001, JOB-006: after the first job's card is approved (read from its
/// stored `card.<job>` row, not the timer's return), the second live job's first question, once:
/// the `second_asked.<job>` marker (no inbox ID) is written with it, so a rerun or an earlier SEND
/// leaves nothing to do. Not a direct reply: queued without the QH-004 exemption, so the sender
/// holds it to 8 a.m. Its outbox subject is the request and the job (TXT-011's key, R13).
async fn timer_next(
    tx: &mut PgConnection,
    secret: &SecretString,
    conversation: Uuid,
    now: Timestamp,
) -> Result<(), IntakeError> {
    let Some(place) = locked(tx, conversation).await? else {
        return Ok(());
    };
    if place.waiting_safe || !may_queue(tx, conversation, TextKind::Request).await? {
        return Ok(());
    }
    let Some(active) = regular_place(tx, conversation, &place).await? else {
        return Ok(());
    };
    let (Some(trade), Some(job)) = (active.trades.first(), active.job) else {
        return Ok(());
    };
    if active.job == place.job || secondary_started(tx, conversation, job).await? {
        return Ok(());
    }
    let Some((homeowner, _)) = models::recipient(tx, conversation).await? else {
        return Ok(());
    };
    let candidates = facts(trade, &final_pairs(tx, conversation, trade).await?).candidates;
    let switch = askhava_messaging::api::spanish_switch(tx).await;
    let spanish_on = switch.map_err(|_| IntakeError::Database)?.is_on();
    let spanish = spanish_on && request_language(tx, conversation).await? == Language::Es;
    let bank = (trade.as_str(), &candidates[..], (false, spanish));
    let BankTurn::Ask(prompt) = bank_turn(tx, (conversation, job), bank, None).await? else {
        return Ok(());
    };
    let body = format!("{}: {}", trade_label(trade), prompt.render());
    let to = (homeowner, TRADE_QUESTION_TEMPLATE);
    queue_body(tx, secret, to, &[conversation, job], &body).await?;
    let key = secondary_started_key(job);
    models::insert_plain(tx, conversation, (&key, "asked"), now).await
}

async fn question_turn<S: TimingSink>(
    tx: &mut PgConnection,
    sink: &S,
    request: (&TextIn<'_>, Uuid),
    about: PhotoJob<'_>,
    (settings, emergency, secondary, hear): (Settings, bool, bool, bool),
) -> Result<Vec<S::Out>, IntakeError> {
    let (msg, conversation) = request;
    let trade = about.trade;
    let candidates = facts(trade, &final_pairs(tx, conversation, trade).await?).candidates;
    let spanish = about.spanish_on && request_language(tx, conversation).await? == Language::Es;
    let bank = (trade, &candidates[..], (emergency, spanish));
    let turn = bank_turn(tx, (conversation, about.job), bank, hear.then_some(msg)).await?;
    Ok(match turn {
        BankTurn::Ask(prompt) => {
            let mut body = prompt.render();
            if secondary {
                body = format!("{}: {body}", trade_label(trade));
            }
            vec![
                sink.body(tx, request, TRADE_QUESTION_TEMPLATE, &body)
                    .await?,
            ]
        }
        BankTurn::Safety(kind) => sink.hold(tx, request, settings, kind).await?,
        BankTurn::Done => sink.photos(tx, request, about, hear).await?,
    })
}

/// INT-039, INT-004, INT-005: a smell answer of gas (`kind` 1) or burning (2) holds the order as a
/// 911-list match does (`service::start_hold`): the INT-004 text in the request's language (its
/// Spanish stays on) when the consent guard lets a `Request` text go, the SAFE hold keyed with
/// this reply's inbox ID and the `intake.emergency_matched` audit row. A refused text is a value,
/// not an error (D-5997 (b)): the hold and audit are kept with `warned_by` 'none', no text, and
/// the High call-back alert is raised. SAFE then resumes at the next question.
async fn hold_911(
    tx: &mut PgConnection,
    secret: &SecretString,
    (msg, conversation): (&TextIn<'_>, Uuid),
    kind: u32,
) -> Result<Option<Queued>, IntakeError> {
    let warned = warning(tx, conversation, TextKind::Request).await?;
    let queued = if warned == Warned::Text {
        let template = (SAFETY_TEMPLATE, request_language(tx, conversation).await?);
        let subject = [conversation, msg.inbox_id];
        Some(queue_text(tx, secret, msg.contact, template, &subject, true).await?)
    } else {
        None
    };
    let hold = (conversation, msg.inbox_id, msg.contact);
    let matched = smell_hazard(kind).code();
    start_hold(tx, hold, (matched, warned), msg.received_at).await?;
    Ok(queued)
}

/// [`hold_911`] on the web chat page of chat session `session` (INT-039, INT-004, INT-005,
/// TXT-034, D-5989), in the caller's transaction: the INT-004 words in the request's language
/// for the page and the hold stamped `warned_by` 'page'; no outbox or email row.
///
/// # Errors
///
/// [`IntakeError::UnknownRequest`] for another session or a request that is not a web request,
/// [`IntakeError::Database`], [`IntakeError::Template`] or [`IntakeError::Audit`].
pub async fn hold_911_for_page(
    tx: &mut PgConnection,
    (session, conversation): (Uuid, Uuid),
    msg: &TextIn<'_>,
    kind: u32,
) -> Result<PageReply, IntakeError> {
    let language = request_language(tx, conversation).await?;
    let body = render(SAFETY_TEMPLATE, language, true, &[])
        .map_err(|_| IntakeError::Template)?
        .body;
    let reply = page_reply(tx, (conversation, session), (SAFETY_TEMPLATE, body)).await?;
    let hold = (conversation, msg.inbox_id, msg.contact);
    let matched = smell_hazard(kind).code();
    start_hold(tx, hold, (matched, Warned::Page), msg.received_at).await?;
    Ok(reply)
}

/// The 911-list code of a smell answer: gas (1), else burning (smoke or fire).
fn smell_hazard(kind: u32) -> Hazard {
    if kind == 1 {
        Hazard::Gas
    } else {
        Hazard::SmokeFire
    }
}

#[cfg(test)]
mod tests {
    //! D-5997 (b), T873: `hold_911`'s text path on a request whose `Request` text the guard
    //! refuses (no consent record; `reply_step`'s own guard keeps the route from reaching it, so
    //! the case calls it directly). Fake data only.

    use askhava_ops::api::{alert_open, audited};
    use secrecy::SecretString;
    use sqlx::types::Uuid;

    use super::hold_911;
    use super::{decode_pairs, replace_pairs, step_words, stored_pairs};

    thread_local! {
        /// Catalog label reads made by [`super::catalog_labels`] on this test thread (L-1786).
        pub(super) static CATALOG_LABEL_READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    fn pair_rows(rows: &[(&str, &str)]) -> Vec<(String, String)> {
        rows.iter()
            .map(|(trade, choice)| ((*trade).to_owned(), (*choice).to_owned()))
            .collect()
    }

    async fn decoded(db: &mut Db, rows: &[(&str, &str)]) -> (Vec<(String, String)>, u32) {
        CATALOG_LABEL_READS.with(|n| n.set(0));
        let got = decode_pairs(db, pair_rows(rows)).await.expect("decode");
        (got, CATALOG_LABEL_READS.with(std::cell::Cell::get))
    }

    /// TD-INT-22 (INT-049, AI-028, LIC-017, D-7601): her held description and this turn's reply as
    /// one text, neither twice; a reply with no letter outside the scrubber's mark adds nothing.
    #[test]
    fn td_int_22_her_description_and_reply_are_one_text() {
        for (held, reply, text) in [
            ("", "movers", "movers"),
            ("", "", ""),
            ("bees in the wall", "", "bees in the wall"),
            ("bees in the wall", "2 [removed]", "bees in the wall"),
            (
                "bees in the wall",
                "a big nest",
                "bees in the wall a big nest",
            ),
            (
                "bees in the wall",
                "bees in the wall a nest",
                "bees in the wall a nest",
            ),
        ] {
            assert_eq!(step_words(held, reply), text, "{held} + {reply}");
        }
    }

    /// L-1786, D-4618: catalog-only fallback labels decode in stored order, licensed-only labels
    /// stay, and each distinct fallback trade reads the catalog once.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn decode_pairs_reads_catalog_labels_once_per_fallback_trade(mut db: Db) {
        askhava_catalog::api::load_embedded(&mut db)
            .await
            .expect("catalog");
        let compiled_in = [
            ("handyman", "door_repair"),
            ("pool_repair", "gas_pool_heater"),
        ];
        let (compiled, reads) = decoded(&mut db, &compiled_in).await;
        assert_eq!(
            compiled,
            pair_rows(&[
                ("handyman", "door repair"),
                ("pool_repair", "gas pool heater")
            ])
        );
        assert_eq!(reads, 0);

        let fallback = [
            ("pool_repair", "pump_repair"),
            ("pool_repair", "filter_repair"),
            ("pool_repair", "pool_leak"),
            ("pool_repair", "equipment_replacement"),
            ("pool_repair", "gas_pool_heater"),
            ("pool_repair", "pump_repair"),
            ("pool_repair", "not_a_catalog_label"),
            ("pool_cleaning", "weekly_pool_service"),
            ("pool_cleaning", "chemical_balancing"),
            ("handyman", "door_repair"),
        ];
        let (pool, reads) = decoded(&mut db, &fallback).await;
        let expect = [
            ("pool_repair", "pump repair"),
            ("pool_repair", "filter repair"),
            ("pool_repair", "pool leak"),
            ("pool_repair", "equipment replacement"),
            ("pool_repair", "gas pool heater"),
            ("pool_cleaning", "weekly pool service"),
            ("pool_cleaning", "chemical balancing"),
            ("handyman", "door repair"),
        ];
        assert_eq!(pool, pair_rows(&expect));
        assert_eq!(reads, 2);
    }

    /// D-4602, D-105, D-7596: every enabled catalog pair, stored as a code as an AI reading's is,
    /// reads back as itself and is then its trade's one candidate, whatever its label says alone
    /// (the roof's "leak repair" is also plumbing's).
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn every_catalog_pair_stays_its_trades_one_candidate(mut db: Db) {
        askhava_catalog::api::load_embedded(&mut db)
            .await
            .expect("catalog");
        let catalog = askhava_catalog::api::embedded().expect("catalog file");
        for category in catalog.categories.iter().filter(|c| c.enabled) {
            for label in &category.job_types {
                let pair = [(category.id.clone(), label.clone())];
                let code = super::label_code(&label.to_lowercase());
                let (read, _) = decoded(&mut db, &[(&category.id, &code)]).await;
                assert_eq!(read, pair);
                let found = super::rebuilt(&category.id, &read);
                assert_eq!(found.job_types, pair);
                assert_eq!(found.which_fits, None, "{pair:?}");
            }
        }
    }

    /// Same-clock replacements do not resurrect another job's old or boundary candidates.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn scoped_replacements_at_same_time(mut db: Db) {
        let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
        let msg = text(1, "my furnace");
        let id = on_text(&mut db, &secret, &msg, Settings::default())
            .await
            .expect("open")
            .conversation
            .expect("request");
        let at = msg.received_at;
        crate::models::insert_plain(&mut db, id, (super::TRADE_READING, "handyman"), at)
            .await
            .expect("first");
        crate::models::insert_plain(&mut db, id, (super::TRADE_READING, "hvac_repair"), at)
            .await
            .expect("second");
        let first = vec![
            ("handyman".to_owned(), "door repair".to_owned()),
            ("plumbing_repair".to_owned(), "leak repair".to_owned()),
        ];
        let second = vec![("hvac_repair".to_owned(), "AC not cooling".to_owned())];
        let replacement = vec![("handyman".to_owned(), "drywall patch".to_owned())];
        replace_pairs(&mut db, id, "handyman", &first, at)
            .await
            .expect("first set");
        replace_pairs(&mut db, id, "hvac_repair", &second, at)
            .await
            .expect("second set");
        assert_eq!(
            stored_pairs(&mut db, id, "handyman")
                .await
                .expect("unchanged first"),
            first
        );
        replace_pairs(&mut db, id, "handyman", &replacement, at)
            .await
            .expect("replace");
        assert_eq!(
            stored_pairs(&mut db, id, "handyman").await.expect("first"),
            replacement
        );
        assert_eq!(
            stored_pairs(&mut db, id, "hvac_repair")
                .await
                .expect("second"),
            second
        );
    }
    use crate::rules::{Inbound, Settings};
    use crate::service::{TextIn, on_text, safe_hold};

    type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

    fn text(inbox: u128, words: &str) -> TextIn<'_> {
        TextIn {
            inbox_id: Uuid::from_u128(inbox),
            contact: Uuid::from_u128(0x0873_0001),
            inbound: Inbound {
                words,
                opt_out: false,
                help: false,
                emergency: false,
                ai_spanish: None,
            },
            received_at: "2026-11-02T18:00:00Z".parse().expect("time"),
        }
    }

    /// A refused INT-004 text never rolls the hold back: no text, the hold stamped 'none', its
    /// audit row and the High call-back alert on her contact.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn a_refused_smell_text_still_holds(mut db: Db) {
        let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
        let opened = on_text(
            &mut db,
            &secret,
            &text(1, "my furnace"),
            Settings::default(),
        )
        .await;
        let id = opened.expect("open").conversation.expect("request");
        let queued = hold_911(&mut db, &secret, (&text(2, "1"), id), 1).await;
        assert_eq!(queued.expect("held"), None);
        assert!(safe_hold(&mut db, id).await.expect("hold"));
        let got = sqlx::query_scalar!(
            "SELECT matched || ':' || warned_by FROM intake.emergency_event \
             WHERE conversation_id = $1",
            id
        )
        .fetch_all(&mut *db)
        .await
        .expect("events");
        assert_eq!(got, [Some("gas:none".to_owned())]);
        let her = ("privacy.contact", Uuid::from_u128(0x0873_0001));
        let alert = askhava_messaging::api::CALL_BACK_ALERT;
        assert!(alert_open(&mut db, alert, her).await.expect("alert"));
        let matched = ("intake.conversation", id);
        let audit = audited(&mut db, "intake.emergency_matched", matched).await;
        assert!(audit.expect("audit"));
    }
}
