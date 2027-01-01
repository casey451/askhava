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

mod fees;
pub(crate) use fees::fee_inputs;
pub use fees::{PagePick, fee_period, waiting_quote};
use fees::{pick_quote, place, quote_price, terms_first};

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

mod verification;
pub use verification::{
    CodeCheck, CodeSent, CodeTo, PageCodeKeys, check_code, check_page_code, page_code_channel,
    page_pick_done_waiting, queue_page_pick_done, send_code, send_page_code,
};
pub(crate) use verification::{cap_alert, check_bound_code, lock_verify_day};
