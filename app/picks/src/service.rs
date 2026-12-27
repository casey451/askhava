//! Takes a homeowner's pick, on the quote page or by text, and fixes the fee.
//!
//! [`text_pick`] runs inside `intake`'s transaction. [`page_pick`] shares its core, [`place`],
//! which ends any waiting pick, moves the job and stores the new pick with its fee. Verify is
//! called after the transaction commits, never inside one. [`send_page_code`] reads the phone
//! itself, so `portals` never sees it.
//! The fee comes from the chosen quote and the job's latest facts. Unsettled facts refuse a normal
//! pick; an emergency pick is priced on default facts with one High alert ([`FEE_FACTS_ALERT`]).
//! Never break: a package pick stores the package and its fee, a package that has since changed
//! stores nothing, and a text can't pick a package.
//! `tests/integration/tests/tier_and_visit_pick.rs` guards this.
//! Requirements: CON-029, PICK-013 to PICK-016, PICK-031, PICK-032, PICK-036, PICK-053, PICK-055.

// How a pick is stored. The Verify caps and clock are checked, and the send or try recorded, in a
// short transaction of their own. The pick itself is one transaction: end the waiting pick, move
// the job, read the chosen quote again under the job's lock, and store the pick with its fee.
// A quote with packages is priced on the one the homeowner chose. A text can't name a package, so
// it gets a link to the quote page instead (`PACKAGE_TEMPLATE`). A price per visit is priced on
// its stored schedule.
// The business's notices are queued as tasks that hold IDs only, and other files send them.
// The text pick. `plan_text_pick` decides what a "<number> YES" does: send the Terms line first,
// ask which request is meant, replace a waiting pick, store the pick, or answer with the status.
// When a homeowner texts CANCEL, `intake` calls `withdraw_paused`, which withdraws the waiting
// pick.
// The page's code. The phone is read from the vault here, by the server's own lookup, and only the
// contact's ID is stored with the code. Verify is an outside call, so it always waits until the
// short transaction has committed. A refused send never reaches it.

use std::sync::OnceLock;

use crate::email_code::{conversation_address, destination_mac};
use hmac::Mac;
use jiff::Timestamp;
use jiff::tz::{TimeZone, offset};
use laftly_adapters::api::{CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_core::api::database_failure as dberr;
use laftly_core::api::{Guarded, IdSecret, NewTask, brand, enqueue as enqueue_task};
use laftly_jobs::api::quote_token::live_or_issue;
use laftly_jobs::api::{current, job_facts, job_number, lock_for_quote_change, move_to};
use laftly_messaging::api::{
    Exemption, Language, NewText, Relation, enqueue, enqueue_exempt, render,
};
use laftly_ops::api::{Actor, AuditEntry, Change, NewAlert, Severity, audit, raise_alert};
use laftly_payments::api::{
    BusinessId, FeeQuote, JobCodes, JobFeeFacts, Period as FeePeriod, PeriodJob, PickedFee,
    fee_at_pick, fee_terms_in_force, fix_fee_at_pick, resolve_fee_facts,
};
use laftly_privacy::api::{Vault, read_for_pick_code};
use laftly_quotes::api::{
    Period, Price, VisitSchedule, page_quotes, quoted_prices, shown_numbers, visit_schedule_of,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};

use crate::models::{self, PicksError};
use crate::press_end::close_intent;
use crate::rules::{
    CODE_TRIES, COOLDOWN, CodeState, CodeVia, JobView, Plan, SendAsk, SendRefused, Stage,
    code_state, parse_code, plan_text_pick, read_text_pick, send_allowed, tries_carried,
};
use crate::status::{pick_move, stage};

/// "Reply <n> YES again to pick." with the share sentence and the Terms line (PICK-016, PICK-031).
pub const TERMS_TEMPLATE: &str = "text_pick_terms";
/// Which request? With the share sentence and the Terms line (PICK-031).
pub const WHICH_TEMPLATE: &str = "text_pick_which";
/// The reply to a pick (PICK-045's words).
pub const DONE_TEMPLATE: &str = "text_pick_done";
/// No pickable quote has that number.
pub const NO_QUOTE_TEMPLATE: &str = "text_pick_no_quote";
/// A text pick of a tiers quote: nothing is picked; choose the package on her quote page, whose
/// `{link}` this carries (PICK-053, PICK-015).
pub const PACKAGE_TEMPLATE: &str = "text_pick_package";
/// The business confirmed; how to close (PICK-032).
pub const CONFIRMED_TEMPLATE: &str = "text_pick_confirmed";
/// A request still waiting for quotes (PICK-036).
pub const WAITING_TEMPLATE: &str = "text_pick_waiting";
/// No open request (PICK-036).
pub const NONE_TEMPLATE: &str = "text_pick_none";
/// The pick-notice event: payload `pick`, `job`, `business`; it goes at once (PICK-031).
pub const PICK_MADE_KIND: &str = "picks.pick_made";
/// FEE-005: the High alert of an emergency pick priced on default facts; its subject is
/// the pick (`picks.pick`), from which the job and its number follow; no homeowner detail.
pub const FEE_FACTS_ALERT: &str = "picks.fee_facts_unsettled";
/// The withdrawal-notice event for the business: payload `pick`, `job`, `business`, `reason`
/// (`replaced`, PICK-032; `paused`, CON-029).
pub const PICK_WITHDRAWN_KIND: &str = "picks.pick_withdrawn";
/// The High alert when the global daily Verify count passes the threshold (PICK-055).
pub const VERIFY_CAP_ALERT: &str = "picks.verify_daily_cap";

/// The last line of every text that offers a text pick, by language, on the brand's domain
/// (PICK-016). Built once from `core::api::brand()`, which every binary installs
/// at start-up before anything renders, so the line is the same for the process's life.
#[must_use]
pub fn terms_line(language: Language) -> &'static str {
    static LINES: OnceLock<[String; 2]> = OnceLock::new();
    let [en, es] = LINES.get_or_init(|| {
        let domain = brand().domain();
        [
            format!("By picking, you agree to the Terms: {domain}/terms"),
            format!("Al elegir, usted acepta los Términos: {domain}/terms"),
        ]
    });
    match language {
        Language::En => en,
        Language::Es => es,
    }
}

/// One inbound "<number> YES" text as `intake` passes it on (IDs and scrubbed words only).
#[derive(Debug, Clone, Copy)]
pub struct TextPickIn<'a> {
    /// The sender's vault contact, to whom replies go.
    pub contact: Uuid,
    /// The inbound text (`messaging.inbox`), logged with a text pick.
    pub inbox: Uuid,
    /// The scrubbed words.
    pub words: &'a str,
    /// The homeowner's live jobs, each with whether it is paused by the homeowner (CON-029).
    pub jobs: &'a [(Uuid, bool)],
    /// The request's language and whether Spanish conversations are on.
    pub language: (Language, bool),
    /// The homeowner, for the audit rows.
    pub actor: Actor,
    /// When it arrived.
    pub at: Timestamp,
}

/// What [`text_pick`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPickDone {
    /// The plan it carried out.
    pub plan: Plan,
    /// The pick now waiting for Confirm, for the terms acceptance (TERMS-016, TERMS-033).
    pub pick: Option<Uuid>,
    /// The `messaging.outbox` rows queued, in order.
    pub texts: Vec<Uuid>,
}

/// Handles a "<number> YES" text inside the caller's transaction (PICK-015, PICK-016, PICK-031,
/// PICK-032, PICK-036, CON-029). `None` when the words are not a text pick.
///
/// # Errors
///
/// [`PicksError::MovedOn`] when the job moved under the pick (roll back and do nothing), else
/// [`PicksError::Job`], [`PicksError::Quotes`], [`PicksError::Template`], [`PicksError::Outbox`],
/// [`PicksError::Audit`] or [`PicksError::Database`].
pub async fn text_pick(
    tx: &mut PgConnection,
    secret: &SecretString,
    input: &TextPickIn<'_>,
) -> Result<Option<TextPickDone>, PicksError> {
    let Some(read) = read_text_pick(input.words) else {
        return Ok(None);
    };
    let mut views = Vec::with_capacity(input.jobs.len());
    for &(job, paused) in input.jobs {
        views.push(view(tx, job, paused).await?);
    }
    views.sort_by_key(|v| v.number);
    let plan = plan_text_pick(read, &views);
    let mut out = Out {
        secret,
        input,
        job: match &plan {
            Plan::Terms(job)
            | Plan::NoQuote(job)
            | Plan::Pick(job)
            | Plan::Replace(job)
            | Plan::Same(job) => Some(*job),
            Plan::Which(_) | Plan::Paused(_) | Plan::Status => None,
        },
        texts: Vec::new(),
    };
    let pick = match &plan {
        Plan::Which(numbers) => which(tx, &mut out, numbers, &views).await?,
        Plan::Paused(_) => None,
        Plan::Terms(job) => terms_first(tx, &mut out, view_of(&views, *job)?, read.quote).await?,
        Plan::NoQuote(job) => {
            let values = [
                ("quoted", read.quote.to_string()),
                ("job", view_of(&views, *job)?.number.to_string()),
            ];
            out.say(tx, NO_QUOTE_TEMPLATE, &[*job, input.inbox], &values)
                .await?;
            None
        }
        Plan::Pick(job) | Plan::Replace(job) | Plan::Same(job) => {
            pick_quote(tx, &mut out, view_of(&views, *job)?, read.quote).await?
        }
        Plan::Status => status_reply(tx, &mut out, &views).await?,
    };
    Ok(Some(TextPickDone {
        plan,
        pick,
        texts: out.texts,
    }))
}

/// The texts of one text pick being handled.
struct Out<'a, 'b> {
    secret: &'a SecretString,
    input: &'a TextPickIn<'b>,
    /// The job this reply concerns. A request for clarification has no single job.
    job: Option<Uuid>,
    texts: Vec<Uuid>,
}

impl Out<'_, '_> {
    /// Renders and queues one text to the homeowner; returns its outbox row and template version.
    async fn say(
        &mut self,
        tx: &mut PgConnection,
        template: &'static str,
        subject: &[Uuid],
        values: &[(&str, String)],
    ) -> Result<(Uuid, String), PicksError> {
        let (id, version, _) = self.queue(tx, template, subject, values).await?;
        Ok((id, version))
    }

    /// [`Self::say`], also answering whether this call created the outbox row (`false`: the same
    /// text was already queued, a reprocessed inbound).
    async fn queue(
        &mut self,
        tx: &mut PgConnection,
        template: &'static str,
        subject: &[Uuid],
        values: &[(&str, String)],
    ) -> Result<(Uuid, String, bool), PicksError> {
        let (language, spanish_on) = self.input.language;
        let pairs: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let text =
            render(template, language, spanish_on, &pairs).map_err(|_| PicksError::Template)?;
        let new = NewText {
            template_id: template,
            subject,
            recipient: self.input.contact,
            relation: Relation::OpenRequest,
            body: &text.body,
        };
        // Only the job this text is about can let it go through at night.
        let emergency = match self.job {
            Some(job) => {
                current(tx, job)
                    .await
                    .map_err(|_| PicksError::Job)?
                    .emergency
            }
            None => false,
        };
        let queued = if emergency {
            enqueue_exempt(tx, self.secret, &new, Exemption::EmergencyJob).await
        } else {
            enqueue(tx, self.secret, &new).await
        };
        let (id, created) = queued.map_err(|_| PicksError::Outbox)?;
        self.texts.push(id);
        Ok((
            id,
            template_version(template, text.language, &text.body),
            created,
        ))
    }
}

/// The template version of a sent text, `<template>:<en|es>:<12 hex>`: template, language and the
/// first 12 hex digits of the SHA256 of the exact words, so any wording change is a new version
/// (PICK-016). Every sender recording the Terms line ([`record_terms_line`]) uses it.
#[must_use]
pub fn template_version(template: &str, language: Language, body: &str) -> String {
    let hash: String = Sha256::digest(body.as_bytes())
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect();
    let code = match language {
        Language::En => "en",
        Language::Es => "es",
    };
    format!("{template}:{code}:{hash}")
}

/// One channel's numbering of a job's quotes: at index `n - 1`, the business shown as number `n`
/// and whether it can be picked now; `None` for a number no quote holds.
type Numbering = Vec<Option<(Uuid, bool)>>;

/// The quote page's numbering: a quote's place in `quotes::api::page_quotes`' arrival order
/// (PICK-008). It can change, unlike the texts' numbering below.
async fn page_numbering(tx: &mut PgConnection, job: Uuid) -> Result<Numbering, PicksError> {
    let quotes = page_quotes(tx, job).await.map_err(|_| PicksError::Quotes)?;
    Ok(quotes
        .iter()
        .map(|q| Some((q.business, !q.unavailable)))
        .collect())
}

/// PICK-008, PICK-016: the texts' numbering, the shown number every LIST and lapse
/// text gives a quote (`quotes::api::shown_numbers`), which never changes; a number is pickable
/// while its quote is on the page and available (confirmed, not withdrawn, not marked).
async fn shown_numbering(tx: &mut PgConnection, job: Uuid) -> Result<Numbering, PicksError> {
    let shown = shown_numbers(tx, job)
        .await
        .map_err(|_| PicksError::Quotes)?;
    let page = page_numbering(tx, job).await?;
    let mut out: Numbering = Vec::new();
    for (number, business) in shown {
        let at = usize::try_from(number).ok().and_then(|n| n.checked_sub(1));
        let at = at.ok_or(PicksError::Quotes)?;
        if out.len() <= at {
            out.resize(at + 1, None);
        }
        let open = page.contains(&Some((business, true)));
        out[at] = Some((business, open));
    }
    Ok(out)
}

/// The business `numbering` gives number `quote`, if any.
fn business_at(numbering: &[Option<(Uuid, bool)>], quote: usize) -> Option<Uuid> {
    let at = quote.checked_sub(1)?;
    numbering.get(at).copied().flatten().map(|(b, _)| b)
}

/// PICK-008: the business a text's "<quote> YES" names on `job`, by its shown number.
pub(crate) async fn shown_business(
    tx: &mut PgConnection,
    job: Uuid,
    quote: usize,
) -> Result<Option<Uuid>, PicksError> {
    Ok(business_at(&shown_numbering(tx, job).await?, quote))
}

/// One job as a text pick's plan sees it, numbered by shown number.
pub(crate) async fn view(
    tx: &mut PgConnection,
    job: Uuid,
    paused: bool,
) -> Result<JobView, PicksError> {
    let numbering = shown_numbering(tx, job).await?;
    view_in(tx, (job, paused), &numbering).await
}

/// One job as the plan sees it in `numbering`: stage, number, quotes, waiting pick and Terms line.
/// The waiting pick's number is its business's number in `numbering`, never the stored
/// `quote_number` (which is a place on the page and can change).
async fn view_in(
    tx: &mut PgConnection,
    (job, paused): (Uuid, bool),
    numbering: &[Option<(Uuid, bool)>],
) -> Result<JobView, PicksError> {
    let status = current(tx, job).await.map_err(|_| PicksError::Job)?.status;
    let number = job_number(tx, job).await.map_err(|_| PicksError::Job)?;
    let waiting = models::waiting_pick(tx, job).await?;
    let waiting = waiting.and_then(|(_, _, business)| {
        let at = numbering
            .iter()
            .position(|q| q.is_some_and(|(b, _)| b == business))?;
        Some(at + 1)
    });
    Ok(JobView {
        job,
        number,
        stage: stage(status),
        paused,
        terms_sent: models::terms_sent(tx, job).await?,
        quotes: numbering
            .iter()
            .map(|q| q.is_some_and(|(_, open)| open))
            .collect(),
        waiting,
    })
}

/// The view of `job` among `views`; `None` when it is not there, never another job's view
/// (PICK-015, TD-PICK-53).
pub(crate) fn find(views: &[JobView], job: Uuid) -> Option<&JobView> {
    views.iter().find(|v| v.job == job)
}

/// [`find`] for a caller: a missing view is [`PicksError::Job`], never another job's.
fn view_of(views: &[JobView], job: Uuid) -> Result<&JobView, PicksError> {
    find(views, job).ok_or(PicksError::Job)
}

/// The request numbers as words, "1042, 1043 and 1044" ("y" in Spanish), as "Close which?" lists
/// them.
fn joined(numbers: &[i64], language: Language) -> String {
    let words: Vec<String> = numbers.iter().map(i64::to_string).collect();
    let and = match language {
        Language::En => " and ",
        Language::Es => " y ",
    };
    match words.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{}{and}{last}", rest.join(", ")),
        _ => words.concat(),
    }
}

/// Asks which request, listing every request number that takes a pick and giving the first as the
/// example (`{job}` is the list, `{number}` the example; numbered as for CLOSE); the text
/// ends with the Terms line, recorded for each listed job.
async fn which(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    numbers: &[i64],
    views: &[JobView],
) -> Result<Option<Uuid>, PicksError> {
    let first = numbers.first().map_or_else(String::new, i64::to_string);
    let values = [
        ("job", joined(numbers, out.input.language.0)),
        ("number", first),
    ];
    let (outbox, version) = out
        .say(tx, WHICH_TEMPLATE, &[out.input.inbox], &values)
        .await?;
    for v in views.iter().filter(|v| numbers.contains(&v.number)) {
        models::insert_terms_line(tx, (v.job, outbox), &version, out.input.at).await?;
    }
    Ok(None)
}

/// No Terms line was sent for the job: send it with "Reply <n> YES again to pick." and record
/// it; nothing is picked (PICK-016).
async fn terms_first(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<Option<Uuid>, PicksError> {
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
    ];
    let subject = [job.job, out.input.inbox];
    let (outbox, version) = out.say(tx, TERMS_TEMPLATE, &subject, &values).await?;
    models::insert_terms_line(tx, (job.job, outbox), &version, out.input.at).await?;
    Ok(None)
}

/// Picks quote `quote` of `job` by text (PICK-015, PICK-031, PICK-032), `quote` its shown number
/// (PICK-008): a waiting pick of the business that number names (compared by business,
/// never by stored number) is the same quote; the same quote again only
/// repeats the reply; another quote is [`place`]d, but a tiers quote, whose package a text cannot
/// name, stores nothing and gets [`package_reply`] (PICK-053). A waiting pick that is no
/// longer waiting when it is ended (the business confirmed it meanwhile) is
/// [`PicksError::MovedOn`]: the caller rolls back and no second pick is made.
async fn pick_quote(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<Option<Uuid>, PicksError> {
    let input = out.input;
    let Some(business) = shown_business(tx, job.job, quote).await? else {
        return no_quote(tx, out, job, quote).await;
    };
    let waiting = models::waiting_pick(tx, job.job).await?;
    let pick = match waiting {
        Some((id, _, b)) if b == business => id,
        _ if matches!(
            quote_price(tx, job.job, business).await?,
            Some(Price::Tiers(_))
        ) =>
        {
            package_reply(tx, out, job, quote).await?;
            return Ok(None);
        }
        _ => {
            let by = (input.actor, input.at);
            let chosen = (business, None);
            let placed = place(tx, (job, waiting), chosen, by, Some(input.inbox)).await?;
            let Some(pick) = placed else {
                return no_quote(tx, out, job, quote).await;
            };
            pick
        }
    };
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
    ];
    out.say(tx, DONE_TEMPLATE, &[pick], &values).await?;
    Ok(Some(pick))
}

/// PICK-008: the no-such-quote reply for a quote withdrawn or made unavailable while the
/// text pick waited on the job's lock; nothing was picked.
async fn no_quote(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<Option<Uuid>, PicksError> {
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
    ];
    out.say(tx, NO_QUOTE_TEMPLATE, &[job.job, out.input.inbox], &values)
        .await?;
    Ok(None)
}

/// PICK-053, PICK-010, SEC-037: queues [`PACKAGE_TEMPLATE`] with her quote-page
/// link `https://<domain>/q/<token>`. The token is `jobs`' live one for
/// the job, or a new one when it has none, with `IdSecret` version 1 over the `ID_SECRET`
/// the text pick has, as the composition keys every link token; it is never logged. The savepoint
/// is rolled back when the outbox row was already there (a reprocessed inbound).
async fn package_reply(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    job: &JobView,
    quote: usize,
) -> Result<(), PicksError> {
    let key = IdSecret::new(1, out.secret.clone()).map_err(|_| PicksError::Job)?;
    let mut point = tx.begin().await.map_err(dberr(PicksError::Database))?;
    let token = live_or_issue(&mut point, &key, job.job, out.input.at)
        .await
        .map_err(|_| PicksError::Job)?;
    let values = [
        ("quoted", quote.to_string()),
        ("job", job.number.to_string()),
        (
            "link",
            format!("https://{}/q/{}", brand().domain(), token.as_str()),
        ),
    ];
    let subject = [job.job, out.input.inbox];
    let (_, _, created) = out
        .queue(&mut point, PACKAGE_TEMPLATE, &subject, &values)
        .await?;
    let ended = if created {
        point.commit().await
    } else {
        point.rollback().await
    };
    ended.map_err(dberr(PicksError::Database))
}

/// The stored price of `business`'s quote on `job`; none when it is withdrawn or its price does
/// not read back.
async fn quote_price(
    tx: &mut PgConnection,
    job: Uuid,
    business: Uuid,
) -> Result<Option<Price>, PicksError> {
    let prices = quoted_prices(tx, job)
        .await
        .map_err(|_| PicksError::Quotes)?;
    Ok(prices
        .into_iter()
        .find(|q| q.business == business && !q.withdrawn)
        .and_then(|q| q.price))
}

/// The pick core both channels use (PICK-015, PICK-032, PICK-045): ends the `waiting`
/// pick of `job` as `replaced` with its business's withdrawal notice, moves the job from Quotes
/// ready to Awaiting confirm (a job already there stays, so the Confirm window does not restart),
/// and stores the new pick of `business`'s quote with its audit row and pick notice; `inbox` is the text
/// pick's inbound text, `None` on the page (channel `page`); `tier` is the package chosen on a
/// tiers quote. The fee is fixed with the pick (`new_pick`); no free win or
/// release here. All of it runs in a savepoint: when `new_pick` finds the quote withdrawn or
/// unavailable after the move it is rolled back and `None` is answered (PICK-008).
async fn place(
    tx: &mut PgConnection,
    view: (&JobView, Option<(Uuid, i32, Uuid)>),
    quote: (Uuid, Option<&ChosenTier>),
    by: (Actor, Timestamp),
    inbox: Option<Uuid>,
) -> Result<Option<Uuid>, PicksError> {
    let mut point = tx.begin().await.map_err(dberr(PicksError::Database))?;
    let pick = moved_pick(&mut point, view, quote, by, inbox).await?;
    let ended = if pick.is_some() {
        point.commit().await
    } else {
        point.rollback().await
    };
    ended.map_err(dberr(PicksError::Database))?;
    Ok(pick)
}

/// [`place`]'s steps inside its savepoint: the waiting pick's end first (the pick row before
/// the job row, as `cant_take_job` and the `backup_choice` callers lock them, so the two orders
/// never deadlock), then the job's row lock (`jobs::api::lock_for_quote_change`, so a quote
/// withdrawal holding it commits before the pick's re-read, even with no move),
/// the job's move and the pick.
async fn moved_pick(
    tx: &mut PgConnection,
    (job, waiting): (&JobView, Option<(Uuid, i32, Uuid)>),
    quote: (Uuid, Option<&ChosenTier>),
    (actor, at): (Actor, Timestamp),
    inbox: Option<Uuid>,
) -> Result<Option<Uuid>, PicksError> {
    if let Some((old, _, business)) = waiting
        && !end(tx, (job.job, old, business), "replaced", (actor, at)).await?
    {
        return Err(PicksError::MovedOn);
    }
    lock_for_quote_change(tx, job.job)
        .await
        .map_err(|_| PicksError::Job)?;
    if let Some(arrow) = pick_move(job.stage) {
        let moved = move_to(tx, job.job, arrow, at, actor).await;
        if !matches!(moved, Ok(Guarded::Applied(()))) {
            return Err(moved.map_or(PicksError::Job, |_| PicksError::MovedOn));
        }
    }
    new_pick(tx, (job.job, quote, inbox), (actor, at)).await
}

/// Stores the pick with the fee fixed from its chosen quote (FEE-005) and, on a tiers quote,
/// its chosen package (PICK-053), its audit row and the pick-notice event. A quote whose fee
/// can't be fixed (a tiers quote with no or a stale package, a per-visit price with no
/// schedule), or a non-emergency job whose facts are unsettled, is [`PicksError::Quotes`] and
/// nothing is stored; the caller rolls its transaction back. An emergency pick on default
/// facts raises one [`FEE_FACTS_ALERT`]. PICK-008, PRIV-005: under the job's row lock
/// ([`moved_pick`] takes it) it re-reads the quote after the move, so a withdrawal committed
/// after the caller's check is seen; a quote now withdrawn or unavailable stores nothing and
/// is `None`. The pick is bound to `business`, never to a list place: it stores the page place
/// that business holds now as `quote_number`, and a business no longer on the page stores
/// nothing.
async fn new_pick(
    tx: &mut PgConnection,
    (job, (business, tier), inbox): (Uuid, (Uuid, Option<&ChosenTier>), Option<Uuid>),
    (actor, at): (Actor, Timestamp),
) -> Result<Option<Uuid>, PicksError> {
    let page = page_numbering(tx, job).await?;
    let Some(place) = page
        .iter()
        .position(|q| q.is_some_and(|(b, _)| b == business))
    else {
        return Ok(None);
    };
    if page[place] != Some((business, true)) {
        return Ok(None);
    }
    let number = i32::try_from(place + 1).map_err(|_| PicksError::Quotes)?;
    let (fee, unsettled) = picked_fee(tx, (job, business), tier).await?;
    let row = (job, business, number, inbox);
    let pick = models::insert_pick(tx, row, at).await?;
    if let Some(tier) = tier {
        store_tier(tx, pick, tier).await?;
    }
    fix_fee_at_pick(tx, pick, BusinessId(business), job, &fee, at)
        .await
        .map_err(|_| PicksError::Database)?;
    if unsettled {
        facts_alert(tx, pick).await?;
    }
    pick_audit(tx, actor, "picks.picked", pick).await?;
    let payload = serde_json::json!({ "pick": pick, "job": job, "business": business });
    event(tx, PICK_MADE_KIND, pick, payload, at).await?;
    Ok(Some(pick))
}

/// PICK-053: writes the chosen package's index, name and price on `pick`, in the pick's
/// transaction (migration 0179).
async fn store_tier(
    tx: &mut PgConnection,
    pick: Uuid,
    tier: &ChosenTier,
) -> Result<(), PicksError> {
    let index = i16::try_from(tier.index).map_err(|_| PicksError::Quotes)?;
    let cents = i64::try_from(tier.cents).map_err(|_| PicksError::Quotes)?;
    sqlx::query!(
        "UPDATE picks.pick SET tier_index = $2, tier_name = $3, tier_cents = $4 WHERE id = $1",
        pick,
        index,
        tier.name,
        cents,
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(dberr(PicksError::Database))
}

/// FEE-005, FEE-007, FEE-045, REC-010: the introduction
/// fee by job size of `business`'s chosen quote on `job` (its package `tier` on a tiers quote),
/// from its amounts, period and visit schedule and the job's facts under the fee terms in force,
/// through `quotes::api`, `jobs::api` and `payments::api` only; `true` with it when an emergency
/// job's unsettled facts were replaced by the defaults.
async fn picked_fee(
    tx: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    tier: Option<&ChosenTier>,
) -> Result<(PickedFee, bool), PicksError> {
    let prices = quoted_prices(tx, job)
        .await
        .map_err(|_| PicksError::Quotes)?;
    let price = prices
        .into_iter()
        .find(|q| q.business == business && !q.withdrawn)
        .and_then(|q| q.price)
        .ok_or(PicksError::Quotes)?;
    let schedule = visit_schedule_of(tx, (job, business))
        .await
        .map_err(|_| PicksError::Quotes)?;
    let (facts, unsettled) = job_fee_facts(tx, job).await?;
    let (chosen, period, facts) =
        fee_inputs(&price, (tier, schedule), facts).ok_or(PicksError::Quotes)?;
    let terms = fee_terms_in_force(tx)
        .await
        .map_err(|_| PicksError::Database)?;
    fee_at_pick(chosen, period, facts, terms.mode(), None)
        .map(|fee| (fee, unsettled))
        .map_err(|_| PicksError::Quotes)
}

/// FEE-004, FEE-045: `job`'s fee facts from its latest stored codes, resolved by
/// `payments`; `true` with them when they were unsettled (no row, an unknown code, candidates
/// outside the category) on an emergency job, which takes [`JobFeeFacts::EMERGENCY_DEFAULT`].
/// Unsettled facts on any other job are [`PicksError::Quotes`] (fail closed).
async fn job_fee_facts(
    tx: &mut PgConnection,
    job: Uuid,
) -> Result<(JobFeeFacts, bool), PicksError> {
    let row = job_facts(tx, job).await.map_err(|_| PicksError::Database)?;
    let codes = row.as_ref().map(|r| JobCodes {
        category: &r.category,
        job_types: &r.job_types,
    });
    let resolved = resolve_fee_facts(tx, codes)
        .await
        .map_err(|_| PicksError::Database)?;
    if let Some(facts) = resolved {
        return Ok((facts, false));
    }
    let emergency = current(tx, job)
        .await
        .map_err(|_| PicksError::Job)?
        .emergency;
    if emergency {
        Ok((JobFeeFacts::EMERGENCY_DEFAULT, true))
    } else {
        Err(PicksError::Quotes)
    }
}

/// FEE-005: raises the High [`FEE_FACTS_ALERT`] about `pick`, by ID only, so the owner can
/// check the fee stored on default facts before the business confirms.
async fn facts_alert(tx: &mut PgConnection, pick: Uuid) -> Result<(), PicksError> {
    let alert = NewAlert {
        kind: FEE_FACTS_ALERT,
        severity: Severity::High,
        subject: Some(("picks.pick", pick)),
    };
    raise_alert(tx, &alert)
        .await
        .map(|_| ())
        .map_err(|_| PicksError::Audit)
}

/// FEE-004, FEE-005: the fee inputs a stored price and the job's `facts`
/// give: the quote, its period and the job as the fee sees it (`JobFeeFacts::period_job`: one-time
/// when every candidate is, else a period quote is a recurring job type and any other one-time;
/// the $75 recurring cap, no flat-mode edit). A tiers quote is priced on the chosen package `tier`
/// and a per-visit price on its visit `schedule` (REC-010); with no package, a
/// stale one (another name in that place) or no schedule there is no fee: none.
pub(crate) fn fee_inputs(
    price: &Price,
    (tier, schedule): (Option<&ChosenTier>, Option<VisitSchedule>),
    facts: JobFeeFacts,
) -> Option<(FeeQuote, Option<FeePeriod>, PeriodJob)> {
    let (chosen, period) = match price {
        Price::Firm(cents) => (FeeQuote::Fixed(*cents), None),
        Price::Range { low, high, .. } => (
            FeeQuote::Range {
                low: *low,
                high: *high,
            },
            None,
        ),
        Price::Hourly { rate, hours } => (
            FeeQuote::Hourly {
                rate: *rate,
                hours: *hours,
            },
            None,
        ),
        Price::VisitFee(fee) => (FeeQuote::DiagnosticVisit { visit_fee: *fee }, None),
        Price::Monthly { cents, period, .. } => (
            FeeQuote::Fixed(*cents),
            Some(fee_period(*period, schedule)?),
        ),
        Price::Tiers(tiers) => (FeeQuote::Fixed(tier?.price_in(tiers)?), None),
    };
    let diagnostic_visit = matches!(
        chosen,
        FeeQuote::DiagnosticVisit { .. } | FeeQuote::Hourly { hours: None, .. }
    );
    Some((
        chosen,
        period,
        facts.period_job(diagnostic_visit, period.is_some()),
    ))
}

/// REC-002, REC-010: the fee period of a stored quote period; a per-visit price takes its
/// visit `schedule`'s (weekly visits are weekly, 52 / 12 a month), and has none without one.
#[must_use]
pub const fn fee_period(period: Period, schedule: Option<VisitSchedule>) -> Option<FeePeriod> {
    match (period, schedule) {
        (Period::Visit, Some(VisitSchedule::Weekly)) | (Period::Week, _) => Some(FeePeriod::Weekly),
        (Period::Visit, Some(VisitSchedule::EveryTwoWeeks)) => Some(FeePeriod::EveryTwoWeeks),
        (Period::Visit, Some(VisitSchedule::Monthly)) | (Period::Month, _) => {
            Some(FeePeriod::Monthly)
        }
        (Period::Visit, Some(VisitSchedule::Quarterly)) | (Period::Quarter, _) => {
            Some(FeePeriod::Quarterly)
        }
        (Period::Visit, Some(VisitSchedule::Yearly)) | (Period::Year, _) => Some(FeePeriod::Yearly),
        (Period::Visit, None) => None,
    }
}

/// The quote number of the pick on `job` waiting for Confirm, if any: the page checks it before
/// sending a code, so picking that quote again sends none (PICK-032). It is the page place
/// the waiting pick's business holds now, compared by business (PICK-008).
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn waiting_quote(db: &mut PgConnection, job: Uuid) -> Result<Option<usize>, PicksError> {
    let numbering = page_numbering(db, job).await?;
    Ok(models::waiting_pick(db, job)
        .await?
        .and_then(|(_, _, business)| {
            let at = numbering
                .iter()
                .position(|q| q.is_some_and(|(b, _)| b == business))?;
            Some(at + 1)
        }))
}

/// What [`page_pick`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagePick {
    /// The new pick, now waiting for Confirm (PICK-045).
    Picked(Uuid),
    /// That quote already is the waiting pick: nothing new was stored.
    Same(Uuid),
    /// No pick can be taken: the job no longer takes one (from Payment pending on, or before
    /// Quotes ready), the homeowner paused it (CON-029), or the quote is not on the page or no
    /// longer available.
    Taken,
}

/// The page pick of quote `quote` on `job` (its homeowner pause passed by the caller), inside the
/// caller's transaction (PICK-012, PICK-032, PICK-045, CON-029): picked, the same quote
/// again, or taken, as [`PagePick`] says. A re-pick while one waits ends it as `replaced` with
/// its withdrawal notice and does not restart the Confirm window. The pick is stored with
/// channel `page` and no inbound text; nothing irreversible happens before Confirm.
///
/// # Errors
///
/// [`PicksError::MovedOn`] when the job or the waiting pick moved under it (roll back), else
/// [`PicksError::Job`], [`PicksError::Quotes`], [`PicksError::Audit`] or
/// [`PicksError::Database`].
pub async fn page_pick(
    tx: &mut PgConnection,
    (job, paused): (Uuid, bool),
    quote: usize,
    actor: Actor,
    at: Timestamp,
) -> Result<PagePick, PicksError> {
    pick_on_page(tx, (job, paused), (quote, None), (actor, at)).await
}

/// [`page_pick`] with the package `tier` chosen on a tiers quote (`None` for any other quote):
/// a waiting pick of the same quote (and, when one is named, the same package at the same name
/// and price) is [`PagePick::Same`]; the same quote with another package replaces it.
async fn pick_on_page(
    tx: &mut PgConnection,
    (job, paused): (Uuid, bool),
    (quote, tier): (usize, Option<&ChosenTier>),
    (actor, at): (Actor, Timestamp),
) -> Result<PagePick, PicksError> {
    let numbering = page_numbering(tx, job).await?;
    let Some((view, business)) = open_view(tx, (job, paused), quote, &numbering).await? else {
        return Ok(PagePick::Taken);
    };
    bound_place(tx, (&view, business, tier), (actor, at)).await
}

/// PICK-008, PICK-032: picks `business`'s quote on `view`'s job. A waiting pick
/// of the same business (and, when one is named, the same package) is [`PagePick::Same`], compared
/// by business, never by the stored number; anything else is [`place`]d.
async fn bound_place(
    tx: &mut PgConnection,
    (view, business, tier): (&JobView, Uuid, Option<&ChosenTier>),
    (actor, at): (Actor, Timestamp),
) -> Result<PagePick, PicksError> {
    let waiting = models::waiting_pick(tx, view.job).await?;
    if let Some((id, _, b)) = waiting
        && b == business
        && (tier.is_none() || stored_tier(tx, id).await?.as_ref() == tier)
    {
        return Ok(PagePick::Same(id));
    }
    let placed = place(tx, (view, waiting), (business, tier), (actor, at), None).await?;
    Ok(placed.map_or(PagePick::Taken, PagePick::Picked))
}

/// PICK-008, PICK-016, PRIV-005, TERMS-016: the business-bound pick of shown number `quote` on
/// `job`, `business` the business that number was shown for (from the LIST or lapse text, or a
/// form carrying it): [`PagePick::Taken`] when that number no longer maps to that business or
/// can't be picked now, so nothing is stored, notified or charged for another business;
/// otherwise as [`page_pick`] (channel `page`, the stored number the business's place on the
/// page now).
///
/// # Errors
///
/// As [`page_pick`].
pub async fn bound_pick(
    tx: &mut PgConnection,
    (job, paused): (Uuid, bool),
    (quote, business): (usize, Uuid),
    actor: Actor,
    at: Timestamp,
) -> Result<PagePick, PicksError> {
    let numbering = shown_numbering(tx, job).await?;
    let Some((view, shown)) = open_view(tx, (job, paused), quote, &numbering).await? else {
        return Ok(PagePick::Taken);
    };
    if shown != business {
        return Ok(PagePick::Taken);
    }
    bound_place(tx, (&view, business, None), (actor, at)).await
}

/// PICK-012, PICK-045, CON-029: `job`'s view in `numbering` and the business of number `quote`
/// when it can be picked now (not paused, the quote open, the status taking a pick); `None` is
/// [`PagePick::Taken`].
async fn open_view(
    tx: &mut PgConnection,
    (job, paused): (Uuid, bool),
    quote: usize,
    numbering: &[Option<(Uuid, bool)>],
) -> Result<Option<(JobView, Uuid)>, PicksError> {
    let status = current(tx, job).await.map_err(|_| PicksError::Job)?.status;
    let open = quote
        .checked_sub(1)
        .and_then(|i| numbering.get(i).copied().flatten());
    let Some((business, true)) = open else {
        return Ok(None);
    };
    if paused || !status.takes_pick() {
        return Ok(None);
    }
    let view = view_in(tx, (job, paused), numbering).await?;
    Ok(Some((view, business)))
}

/// The package stored on `pick`, if any (migration 0179).
pub(crate) async fn stored_tier(
    tx: &mut PgConnection,
    pick: Uuid,
) -> Result<Option<ChosenTier>, PicksError> {
    let row = sqlx::query!(
        "SELECT tier_index, tier_name, tier_cents FROM picks.pick WHERE id = $1",
        pick
    )
    .fetch_one(tx)
    .await
    .map_err(dberr(PicksError::Database))?;
    Ok(match (row.tier_index, row.tier_name, row.tier_cents) {
        (Some(index), Some(name), Some(cents)) => Some(ChosenTier {
            index: usize::try_from(index).map_err(|_| PicksError::Database)?,
            name,
            cents: u64::try_from(cents).map_err(|_| PicksError::Database)?,
        }),
        _ => None,
    })
}

/// The package the homeowner chose on a tiers quote's page (PICK-053): its place
/// on the quote (0 for the first), its name and its price as the page showed them, so any edit
/// since (a rename or a new price) is caught and no fee is fixed on a price she never saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenTier {
    /// The package's place on the quote, 0 for the first.
    pub index: usize,
    /// The package's name as the page showed it.
    pub name: String,
    /// The package's price in cents as the page showed it.
    pub cents: u64,
}

impl ChosenTier {
    /// The price of this package among `tiers`; none when that place holds another name, another
    /// price or none (the quote was edited since the page showed it).
    fn price_in(&self, tiers: &[(String, u64)]) -> Option<u64> {
        tiers
            .get(self.index)
            .filter(|(name, cents)| *name == self.name && *cents == self.cents)
            .map(|(_, cents)| *cents)
    }
}

/// What [`page_pick_tier`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TierPick {
    /// The pick was taken, the same or refused as for [`page_pick`].
    Page(PagePick),
    /// The tiers quote no longer has that package at that name and price: nothing was stored;
    /// show these package names, in order, to choose again.
    Choose(Vec<String>),
}

/// The page pick of package `tier` of tiers quote `quote` on `job`, inside the caller's
/// transaction (PICK-012, PICK-053, PICK-038, FEE-001): the fee is fixed from
/// that package's price and the package is stored on the pick in the same transaction. A paused
/// job, a closed quote or a job not taking a pick is [`PagePick::Taken`] first; a package the
/// quote no longer has in that place at that name and price stores nothing and answers
/// [`TierPick::Choose`] with the quote's packages; a quote that is not a tiers quote is
/// [`page_pick`]. The quote page calls it; a pick of any other quote may stay [`page_pick`].
///
/// # Errors
///
/// As [`page_pick`].
pub async fn page_pick_tier(
    tx: &mut PgConnection,
    (job, paused): (Uuid, bool),
    (quote, tier): (usize, &ChosenTier),
    actor: Actor,
    at: Timestamp,
) -> Result<TierPick, PicksError> {
    let numbering = page_numbering(tx, job).await?;
    let Some((_, business)) = open_view(tx, (job, paused), quote, &numbering).await? else {
        return Ok(TierPick::Page(PagePick::Taken));
    };
    let chosen = match quote_price(tx, job, business).await? {
        Some(Price::Tiers(tiers)) if tier.price_in(&tiers).is_none() => {
            return Ok(TierPick::Choose(
                tiers.into_iter().map(|(n, _)| n).collect(),
            ));
        }
        Some(Price::Tiers(_)) => Some(tier),
        _ => None,
    };
    pick_on_page(tx, (job, paused), (quote, chosen), (actor, at))
        .await
        .map(TierPick::Page)
}

/// Cancels a waiting pick with `reason` and enqueues the business's withdrawal notice; after this
/// the business can no longer confirm it (PICK-032, CON-029). A pick no longer waiting (the
/// business confirmed it meanwhile) is left as it is and `false` returned, so no notice goes.
async fn end(
    tx: &mut PgConnection,
    (job, pick, business): (Uuid, Uuid, Uuid),
    reason: &'static str,
    (actor, at): (Actor, Timestamp),
) -> Result<bool, PicksError> {
    if !models::end_pick(tx, pick, reason, at).await? {
        return Ok(false);
    }
    close_intent(tx, pick, at).await?;
    pick_audit(tx, actor, "picks.withdrawn", pick).await?;
    let payload = serde_json::json!({
        "pick": pick, "job": job, "business": business, "reason": reason,
    });
    event(tx, PICK_WITHDRAWN_KIND, pick, payload, at).await?;
    Ok(true)
}

/// Withdraws the pick waiting for Confirm on each of `jobs`, paused by the homeowner's CANCEL, and
/// enqueues each business's notice; no job status changes and timers keep running (CON-029).
/// Returns the withdrawn picks. `intake::on_opt_out` calls it in its transaction.
///
/// # Errors
///
/// [`PicksError::Database`] or [`PicksError::Audit`].
pub async fn withdraw_paused(
    tx: &mut PgConnection,
    jobs: &[Uuid],
    actor: Actor,
    at: Timestamp,
) -> Result<Vec<Uuid>, PicksError> {
    let mut withdrawn = Vec::new();
    for &job in jobs {
        if let Some((pick, _, business)) = models::waiting_pick(tx, job).await?
            && end(tx, (job, pick, business), "paused", (actor, at)).await?
        {
            withdrawn.push(pick);
        }
    }
    Ok(withdrawn)
}

/// Where each open request stands (PICK-032, PICK-036): a confirmed pick gets the confirmed line
/// with how to close, a request still waiting for quotes says so, none open says that.
async fn status_reply(
    tx: &mut PgConnection,
    out: &mut Out<'_, '_>,
    views: &[JobView],
) -> Result<Option<Uuid>, PicksError> {
    let inbox = out.input.inbox;
    let mut said = false;
    for v in views {
        let template = match v.stage {
            Stage::Collecting => WAITING_TEMPLATE,
            Stage::Accepted => CONFIRMED_TEMPLATE,
            Stage::Ready | Stage::Waiting | Stage::Final => continue,
        };
        let values = [("job", v.number.to_string())];
        out.job = Some(v.job);
        out.say(tx, template, &[v.job, inbox], &values).await?;
        said = true;
    }
    if !said {
        out.say(tx, NONE_TEMPLATE, &[inbox], &[]).await?;
    }
    Ok(None)
}

async fn event(
    tx: &mut PgConnection,
    kind: &'static str,
    pick: Uuid,
    payload: serde_json::Value,
    at: Timestamp,
) -> Result<(), PicksError> {
    let mut task = NewTask::new(kind, payload, at);
    task.dedupe_key = Some(format!("{kind}.{pick}"));
    enqueue_task(tx, &task)
        .await
        .map_err(|_| PicksError::Database)?;
    Ok(())
}

/// One audit row about a pick (JOB-005, PRIV-028: IDs only).
async fn pick_audit(
    tx: &mut PgConnection,
    actor: Actor,
    action: &'static str,
    pick: Uuid,
) -> Result<(), PicksError> {
    let entry = AuditEntry {
        actor,
        action,
        subject_kind: "picks.pick",
        subject_id: pick,
        change: Change::Action,
    };
    audit(tx, &entry)
        .await
        .map(|_| ())
        .map_err(|_| PicksError::Audit)
}

/// Used only by tests. Whether a text ending with the Terms line was sent for `job` (PICK-016,
/// PICK-030).
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn terms_line_sent(db: &mut PgConnection, job: Uuid) -> Result<bool, PicksError> {
    models::terms_sent(db, job).await
}

/// Records a queued text ending with the Terms line for `job`: the outbox row, the template
/// version ([`template_version`]) and the time (PICK-016). `intake`'s LIST sender
/// calls it for each `quote_list` page and its job-text sender for a `pick_lapsed` text listing
/// quotes, each in its own transaction.
///
/// # Errors
///
/// [`PicksError::Database`].
pub async fn record_terms_line(
    db: &mut PgConnection,
    (job, outbox): (Uuid, Uuid),
    version: &str,
    at: Timestamp,
) -> Result<(), PicksError> {
    models::insert_terms_line(db, (job, outbox), version, at).await
}

/// Where a pick-code send or check is about: the job, the homeowner's vault contact and the
/// destination number the caller read for her own session (never stored or logged).
pub struct CodeTo<'a> {
    /// The job being picked on.
    pub job: Uuid,
    /// Her vault contact ID: the per-number caps count by it (PICK-055, PRIV-002).
    pub contact: Uuid,
    /// The destination number, E.164.
    pub to: &'a SecretString,
}

/// What [`send_code`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeSent {
    /// Verify accepted the send.
    Sent,
    /// Nothing was sent (PICK-013, PICK-055).
    Refused(SendRefused),
}

/// The Arizona time zone (no daylight saving).
fn arizona() -> TimeZone {
    TimeZone::fixed(offset(-7))
}

/// Sends a 6-digit pick code by Verify (PICK-013, PICK-055): a text, or a voice call only
/// when `ask.via` is her tap. The cooldown, then the caps of [`send_allowed`] are checked and the
/// send recorded, keeping a live code's wrong tries ([`tries_carried`]), in one short transaction,
/// under the contact's lock and then the Arizona day's, so the global cap holds under
/// concurrency; a global cap hit raises one High alert per Arizona day. Verify is called after the
/// commit, under a key derived from the send's row (SEC-018).
///
/// # Errors
///
/// [`PicksError::Verify`] when Verify fails (the send still counts), [`PicksError::Database`] or
/// [`PicksError::Audit`].
pub async fn send_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, secret): (&V, &SecretString),
    to: &CodeTo<'_>,
    ask: SendAsk,
    (at, threshold): (Timestamp, i64),
) -> Result<CodeSent, PicksError> {
    let local = at.to_zoned(arizona());
    let day = local.date();
    let since = day
        .to_zoned(arizona())
        .map_err(|_| PicksError::Database)?
        .timestamp();
    let mut tx = pool.begin().await.map_err(dberr(PicksError::Database))?;
    models::lock_contact(&mut tx, to.contact).await?;
    let ids = (to.job, to.contact);
    let latest = models::latest_code(&mut tx, ids).await?;
    let tries = match tries_carried(latest.as_ref().map(|code| &code.1), at) {
        Ok(tries) => tries,
        Err(refused) => return Ok(CodeSent::Refused(refused)),
    };
    lock_verify_day(&mut tx, &day.to_string()).await?;
    let counts = models::send_counts(&mut tx, ids, since).await?;
    let ask = SendAsk {
        local_hour: local.hour(),
        ..ask
    };
    if let Err(refused) = send_allowed(ask, counts, threshold) {
        if refused == SendRefused::GlobalCap
            && models::cap_hit(&mut tx, &day.to_string(), at).await?
        {
            cap_alert(&mut tx).await?;
        }
        tx.commit().await.map_err(dberr(PicksError::Database))?;
        return Ok(CodeSent::Refused(refused));
    }
    let (channel, stored) = match ask.via {
        CodeVia::Text => (CodeChannel::Sms, "sms"),
        CodeVia::CallTapped => (CodeChannel::Call, "call"),
    };
    let row =
        models::insert_code(&mut tx, ids, (Uuid::new_v4(), stored, None), (at, tries)).await?;
    tx.commit().await.map_err(dberr(PicksError::Database))?;
    let key = IdempotencyKey::derive(secret, "verify.send", &[&row.to_string()]);
    verify
        .send_code(&key, to.to.expose_secret(), channel)
        .await
        .map_err(|_| PicksError::Verify)?;
    Ok(CodeSent::Sent)
}

/// Serializes every code send of one Arizona day, keyed to `day` (`YYYY-MM-DD`), so the global
/// daily count read by `send_counts` and the send recorded after it cannot interleave with another
/// contact's: the global cap holds under concurrency (PICK-055). Transaction-level, so it
/// is released at the commit, before Verify is called; taken after the contact's lock, always in
/// that order.
pub(crate) async fn lock_verify_day(tx: &mut PgConnection, day: &str) -> Result<(), PicksError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('picks.verify_day:' || $1::text, 55))",
        day
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(dberr(PicksError::Database))
}

pub(crate) async fn cap_alert(tx: &mut PgConnection) -> Result<(), PicksError> {
    let alert = NewAlert {
        kind: VERIFY_CAP_ALERT,
        severity: Severity::High,
        subject: None,
    };
    raise_alert(tx, &alert)
        .await
        .map(|_| ())
        .map_err(|_| PicksError::Audit)
}

/// What [`check_code`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    /// The code passed: the page may take the pick.
    Accepted,
    /// Wrong; `left` tries remain.
    Wrong {
        /// Tries remaining.
        left: i32,
    },
    /// The code is 10 minutes old or more, or the cooldown ended: send a new one.
    Expired,
    /// Five wrong tries: wait until this instant.
    CoolingDown(Timestamp),
    /// Not six digits; no try counted (PICK-014).
    Malformed,
    /// No code was sent for this job and number, or it was already used.
    NoCode,
}

/// Checks a typed, pasted or autofilled code (PICK-013, PICK-014): the try is
/// counted in a short locked transaction before Verify is asked, so concurrent tries never pass 5;
/// the fifth wrong try starts the 15-minute cooldown.
///
/// # Errors
///
/// [`PicksError::Verify`] or [`PicksError::Database`].
pub async fn check_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, secret): (&V, &SecretString),
    to: &CodeTo<'_>,
    input: &str,
    at: Timestamp,
) -> Result<CodeCheck, PicksError> {
    check_bound_code(pool, (verify, secret), to, (input, at), (false, None)).await
}

/// PICK-029: validate the delivery binding under the contact/attempt lock.
pub(crate) async fn check_bound_code<V: VerifyAdapter>(
    pool: &PgPool,
    (verify, secret): (&V, &SecretString),
    to: &CodeTo<'_>,
    (input, at): (&str, Timestamp),
    (email, expected): (bool, Option<Uuid>),
) -> Result<CodeCheck, PicksError> {
    let Some(code) = parse_code(input) else {
        return Ok(CodeCheck::Malformed);
    };
    let mut tx = pool.begin().await.map_err(dberr(PicksError::Database))?;
    models::lock_contact(&mut tx, to.contact).await?;
    let Some((id, row, channel, digest)) =
        models::latest_code(&mut tx, (to.job, to.contact)).await?
    else {
        return Ok(CodeCheck::NoCode);
    };
    if expected.is_some_and(|expected| expected != id)
        || !destination_matches(secret, id, to.to, email, &channel, digest.as_deref())
    {
        return Ok(CodeCheck::NoCode);
    }
    match code_state(&row, at) {
        CodeState::Open { .. } => {}
        CodeState::Expired => return Ok(CodeCheck::Expired),
        CodeState::CoolingDown { until } => return Ok(CodeCheck::CoolingDown(until)),
        CodeState::Used => return Ok(CodeCheck::NoCode),
    }
    let tries = models::count_try(&mut tx, id, at).await?;
    tx.commit().await.map_err(dberr(PicksError::Database))?;
    let valid = verify
        .check_code(to.to.expose_secret(), code.digits())
        .await
        .map_err(|_| PicksError::Verify)?;
    if valid {
        let mut db = pool.acquire().await.map_err(dberr(PicksError::Database))?;
        models::mark_verified(&mut db, id, at).await?;
        return Ok(CodeCheck::Accepted);
    }
    let left = CODE_TRIES - tries;
    Ok(if left > 0 {
        CodeCheck::Wrong { left }
    } else {
        CodeCheck::CoolingDown(at + COOLDOWN)
    })
}

/// PICK-029: an email cannot be checked as a phone code or at another address.
fn destination_matches(
    secret: &SecretString,
    id: Uuid,
    to: &SecretString,
    email: bool,
    channel: &str,
    digest: Option<&[u8]>,
) -> bool {
    match (email, channel, digest) {
        (true, "email", Some(digest)) => {
            destination_mac(secret, id, to).verify_slice(digest).is_ok()
        }
        (false, "sms" | "call", None) => true,
        _ => false,
    }
}

/// The page code's keys: the Verify client, the vault the phone is read from and the secret its
/// idempotency keys are derived under (PICK-013, SEC-018).
pub struct PageCodeKeys<'a, V> {
    /// The Verify client (stand-in, sandbox or live by its base URL).
    pub verify: &'a V,
    /// The vault; only `picks` reads the phone, through `read_for_pick_code`.
    pub vault: &'a Vault,
    /// The `ID_SECRET`, for the send's idempotency key.
    pub secret: &'a SecretString,
}

/// Her phone from the vault under `picks`' pick-code grant (one audited, counted read; PRIV-003).
/// Any failure is [`PicksError::Database`], with no value in it (PRIV-016).
async fn phone_of(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
) -> Result<SecretString, PicksError> {
    read_for_pick_code(db, vault, contact)
        .await
        .ok()
        .and_then(|details| details.phone)
        .ok_or(PicksError::Database)
}

/// Sends the page pick's code to the vaulted phone of the job's homeowner `contact` (PICK-013,
/// PICK-055, PRIV-003): reads the phone with [`read_for_pick_code`] on a connection
/// outside any transaction, then runs [`send_code`] (cooldown, caps, the High alert). The phone is
/// never returned, logged or put in an error.
///
/// # Errors
///
/// As [`send_code`]; a failed vault read is [`PicksError::Database`].
pub async fn send_page_code<V: VerifyAdapter>(
    pool: &PgPool,
    keys: &PageCodeKeys<'_, V>,
    (job, contact): (Uuid, Uuid),
    ask: SendAsk,
    when: (Timestamp, i64),
) -> Result<CodeSent, PicksError> {
    let mut db = pool.acquire().await.map_err(dberr(PicksError::Database))?;
    let phone = phone_of(&mut db, keys.vault, contact).await?;
    drop(db);
    let to = CodeTo {
        job,
        contact,
        to: &phone,
    };
    send_code(pool, (keys.verify, keys.secret), &to, ask, when).await
}

/// PICK-029: the last attempt's delivery channel, for page copy only, not authorization.
///
/// # Errors
/// A failed query returns a picks database error.
pub async fn page_code_channel(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
) -> Result<Option<CodeChannel>, PicksError> {
    Ok(models::latest_code(db, ids)
        .await?
        .map(|(_, _, channel, _)| match channel.as_str() {
            "email" => CodeChannel::Email,
            "call" => CodeChannel::Call,
            _ => CodeChannel::Sms,
        }))
}

/// Checks the page pick's code typed for job `job` against the phone of `contact` (PICK-013,
/// PICK-014): a malformed code is [`CodeCheck::Malformed`] at once, with no vault read
/// and no try counted; otherwise the phone is read with [`read_for_pick_code`] and [`check_code`]
/// runs. The phone is never returned, logged or put in an error.
///
/// # Errors
///
/// As [`check_code`]; a failed vault read is [`PicksError::Database`].
pub async fn check_page_code<V: VerifyAdapter>(
    pool: &PgPool,
    keys: &PageCodeKeys<'_, V>,
    (job, contact): (Uuid, Uuid),
    input: &str,
    at: Timestamp,
) -> Result<CodeCheck, PicksError> {
    if parse_code(input).is_none() {
        return Ok(CodeCheck::Malformed);
    }
    let mut db = pool.acquire().await.map_err(dberr(PicksError::Database))?;
    let Some((id, _, channel, _)) = models::latest_code(&mut db, (job, contact)).await? else {
        return Ok(CodeCheck::NoCode);
    };
    let email = channel == "email";
    let destination = if email {
        let Some(address) = conversation_address(&mut db, keys, contact).await? else {
            return Ok(CodeCheck::NoCode);
        };
        address.0
    } else {
        phone_of(&mut db, keys.vault, contact).await?
    };
    drop(db);
    let to = CodeTo {
        job,
        contact,
        to: &destination,
    };
    check_bound_code(
        pool,
        (keys.verify, keys.secret),
        &to,
        (input, at),
        (email, Some(id)),
    )
    .await
}

/// PICK-045: queue the Done event for a new served page pick, in the caller's transaction.
/// Emergency jobs get no Done event; the payload carries only IDs and the current version.
///
/// # Errors
/// [`PicksError::Job`] or [`PicksError::Database`]; the caller rolls back the pick.
pub async fn queue_page_pick_done(
    tx: &mut PgConnection,
    (job, pick, business): (Uuid, Uuid, Uuid),
    at: Timestamp,
) -> Result<(), PicksError> {
    let row = current(tx, job).await.map_err(|_| PicksError::Job)?;
    if row.emergency {
        return Ok(());
    }
    let kind = laftly_jobs::api::TEXT_KIND;
    let template = "page_pick_done";
    let payload = serde_json::json!({"job": job, "version": row.version,
        "template": template, "values": {"pick": pick, "business": business}});
    let mut task = NewTask::new(kind, payload, at);
    task.dedupe_key = Some(format!("{kind}.{pick}.{template}"));
    enqueue_task(tx, &task)
        .await
        .map_err(|_| PicksError::Database)
        .map(drop)
}

/// PICK-045: lock the event's waiting pick before any job lock, and verify its binding.
///
/// # Errors
/// [`PicksError::Database`] on a failed read.
pub async fn page_pick_done_waiting(
    tx: &mut PgConnection,
    (job, pick, business): (Uuid, Uuid, Uuid),
) -> Result<bool, PicksError> {
    Ok(models::lock_waiting(tx, pick).await? == Some((job, business)))
}
