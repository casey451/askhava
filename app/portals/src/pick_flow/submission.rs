//! Saves a reviewed quote, its contact choice, terms acceptance and completion notice together.
//!
//! The page checks the code before calling this module. The transaction rechecks the
//! homeowner pause and quote binding under lock. Only a new pick creates a notice.
//! Requirements: PICK-008, PICK-016, PICK-018, PICK-045, PICK-047, PICK-049, PICK-053,
//! CON-029, PRIV-001, PRIV-005, SEC-037, TERMS-016.

use axum::http::StatusCode;
use jiff::Timestamp;
use laftly_core::api::IdSecret;
use laftly_intake::api::{
    JobHomeowner, TermsAcceptance, TermsChannel, job_language, locked_jobs_of, paused_under_lock,
    record_terms_acceptance, replace_quote_links,
};
use laftly_jobs::api::{JobsError, lock_for_quote_change};
use laftly_ops::api::Actor;
use laftly_picks::api::{
    Browser, ChosenTier, ContactChoice, PagePick, PicksError, TierPick, bind_backup, bind_share,
    bound_pick, lock_waiting_picks_on, page_pick_tier, queue_page_pick_done, record_contact_choice,
    share_ticked, waiting_quote,
};
use laftly_privacy::api::{replaces_shared_email, store_shared_email};
use secrecy::SecretString;
use sqlx::types::Uuid;

use super::{Bound, PageLanguage, PickCodeKeys, PickFlow, bound_in, failed};
use crate::quote_page::shown_page;

/// What [`store`] did.
pub(super) enum Stored {
    /// The pick is stored (or the same one kept).
    Done,
    /// Nothing could be picked: rolled back.
    Taken,
    /// The package she chose is no longer on the quote: rolled back, the card again (PICK-053).
    Again,
}

/// One transaction under the homeowner lock (the text pick's, so a CANCEL committing meanwhile is
/// seen: CON-029): the pause re-checked, the page pick, then the terms acceptance with
/// channel `quote_page`, the line shown beside the final Pick and the published Terms (PICK-016,
/// TERMS-016). [`Stored::Taken`] when nothing could be picked (rolled back: the job moved,
/// was paused or the quote went, the shown number no longer maps to the bound business, or this
/// browser never ticked the share box for the quote: PICK-049, PICK-008, PRIV-005); without
/// `tier` the pick is `picks::api::bound_pick`'s; with it `picks::api::page_pick_tier`'s at the
/// list place, then [`still_bound`] re-checked, and a package the quote no
/// longer has is [`Stored::Again`], rolled back (PICK-053);
/// a failed acceptance insert rolls the pick back too. The backup and the share tick the browser
/// sent and her contact choice are bound to the
/// pick, new or kept, in the same transaction.
pub(super) async fn store<V>(
    flow: &PickFlow<V>,
    keys: &PickCodeKeys<V>,
    (job, bound, tier): (Uuid, Bound, Option<&ChosenTier>),
    (owner, asked): (JobHomeowner, &Asked),
) -> Result<Stored, StatusCode> {
    let now = flow.clock.now();
    let mut tx = flow.pool.begin().await.map_err(|_| failed("begin"))?;
    if !share_ticked(&mut tx, (job, bound.business), &asked.browser)
        .await
        .map_err(|_| failed("share"))?
    {
        return Ok(Stored::Taken);
    }
    let paused = paused_under_lock(&mut tx, owner.conversation, job)
        .await
        .map_err(|_| failed("pause"))?;
    let kept = (asked, owner.contact, keys);
    let replaced = replaces_email(&mut tx, kept).await?;
    let picked = store_pick(&mut tx, (job, paused, bound), tier, (owner.contact, now)).await?;
    let (pick, new) = match picked {
        TierPick::Page(PagePick::Picked(pick)) => (pick, true),
        TierPick::Page(PagePick::Same(pick)) => (pick, false),
        TierPick::Choose(_) => return Ok(Stored::Again),
        TierPick::Page(PagePick::Taken) => return Ok(Stored::Taken),
    };
    bind(&mut tx, pick, (kept, replaced), now).await?;
    if new {
        accept_terms(&mut tx, keys, (job, owner.conversation, pick), now).await?;
        queue_page_pick_done(&mut tx, (job, pick, bound.business), now)
            .await
            .map_err(|_| failed("pick done"))?;
    }
    tx.commit().await.map_err(|_| failed("commit"))?;
    Ok(Stored::Done)
}

/// SEC-037: whether the email she shares would replace a different one on file, so
/// [`bind`] must replace her links. If so, her waiting picks and then all her jobs are locked here,
/// before the pick locks its own job: the lock order `jobs`' `quote_token` module states.
async fn replaces_email<V>(
    tx: &mut sqlx::PgConnection,
    (asked, contact, keys): (&Asked, Uuid, &PickCodeKeys<V>),
) -> Result<bool, StatusCode> {
    let Some(email) = &asked.email else {
        return Ok(false);
    };
    let replaced = replaces_shared_email(tx, &keys.vault, contact, email)
        .await
        .map_err(|_| failed("shared email"))?;
    if replaced {
        let jobs = locked_jobs_of(tx, contact)
            .await
            .map_err(|_| failed("her jobs"))?;
        lock_waiting_picks_on(tx, &jobs)
            .await
            .map_err(|_| failed("her picks"))?;
        for job in jobs {
            match lock_for_quote_change(tx, job).await {
                Ok(_) | Err(JobsError::NotFound) => {}
                Err(_) => return Err(failed("job lock")),
            }
        }
    }
    Ok(replaced)
}

/// PICK-045, PICK-053: resolve the final page-pick result before any Done event is queued.
async fn store_pick(
    tx: &mut sqlx::PgConnection,
    (job, paused, bound): (Uuid, bool, Bound),
    tier: Option<&ChosenTier>,
    (contact, now): (Uuid, Timestamp),
) -> Result<TierPick, StatusCode> {
    let actor = Actor::Homeowner(contact);
    let picked = match tier {
        Some(t) => page_pick_tier(&mut *tx, (job, paused), (bound.place, t), actor, now).await,
        None => bound_pick(
            &mut *tx,
            (job, paused),
            (bound.number, bound.business),
            actor,
            now,
        )
        .await
        .map(TierPick::Page),
    };
    match picked {
        Ok(TierPick::Page(PagePick::Picked(_) | PagePick::Same(_)))
            if tier.is_some() && !still_bound(&mut *tx, job, bound).await? =>
        {
            Ok(TierPick::Page(PagePick::Taken))
        }
        Err(PicksError::MovedOn) => Ok(TierPick::Page(PagePick::Taken)),
        Err(_) => Err(failed("pick")),
        Ok(result) => Ok(result),
    }
}

/// PICK-008, PRIV-005: after a package pick at `bound`'s list place, inside its
/// transaction (the job's row lock held), whether shown number `bound.number` still maps to
/// `bound.business` and the waiting pick is that business's; `false` rolls the pick back.
async fn still_bound(
    tx: &mut sqlx::PgConnection,
    job: Uuid,
    bound: Bound,
) -> Result<bool, StatusCode> {
    let quotes = shown_page(tx, job).await.map_err(|_| failed("quotes"))?;
    let business = bound.business.to_string();
    let Some(now) = bound_in(&quotes, bound.number, &business) else {
        return Ok(false);
    };
    let waiting = waiting_quote(tx, job).await.map_err(|_| failed("pick"))?;
    Ok(waiting == Some(now.place))
}

/// The terms acceptance stored with a new page pick of job `job`: channel `quote_page`, the
/// published Terms, and the line shown beside the final Pick in the language the review step
/// read, [`PageLanguage::of`] the request's language (PICK-016, TERMS-016);
/// a failed read rolls the pick back rather than store a line she may not have seen.
async fn accept_terms<V>(
    tx: &mut sqlx::PgConnection,
    keys: &PickCodeKeys<V>,
    (job, conversation, pick): (Uuid, Uuid, Uuid),
    now: jiff::Timestamp,
) -> Result<(), StatusCode> {
    let language = job_language(&mut *tx, job)
        .await
        .map_err(|_| failed("language"))?;
    let (_, lead, link) = PageLanguage::of(language).terms();
    let assent = format!("{lead} {link}");
    let acceptance = TermsAcceptance {
        conversation,
        pick,
        document: "homeowner_terms",
        version: &keys.terms.0,
        published_text: keys.terms.1,
        language,
        channel: TermsChannel::QuotePage,
        assent_line: &assent,
        accepted_at: now,
    };
    record_terms_acceptance(tx, &acceptance)
        .await
        .map_err(|_| failed("terms"))?;
    Ok(())
}

/// What "Finish my pick" asked for besides the pick: the browser (its backup and share tick) and
/// the email she shares, `None` for a masked call (PICK-018). No `Debug`: it carries her email.
pub(super) struct Asked {
    pub(super) browser: Browser,
    pub(super) email: Option<SecretString>,
}

/// PICK-047, PICK-049, PICK-018, PRIV-001: binds the browser's backup and
/// share tick and her contact choice to the pick, new or kept, in the transaction that stores it;
/// a newly stored email choice seals the address into her vault contact `contact`, and nowhere
/// else. A kept pick that already has a choice keeps it, and its vault email too. PICK-046's email
/// and a failed text's copy carry her links to that address, so replacing a different one replaces
/// her live links too (SEC-037); her browser is sent on by `moved_link`.
async fn bind<V>(
    tx: &mut sqlx::PgConnection,
    pick: Uuid,
    ((kept, contact, keys), replaced): ((&Asked, Uuid, &PickCodeKeys<V>), bool),
    now: jiff::Timestamp,
) -> Result<(), StatusCode> {
    bind_backup(tx, pick, &kept.browser, now)
        .await
        .map_err(|_| failed("backup"))?;
    bind_share(tx, pick, &kept.browser, now)
        .await
        .map_err(|_| failed("share"))?;
    let choice = match kept.email {
        Some(_) => ContactChoice::Email,
        None => ContactChoice::Call,
    };
    let stored = record_contact_choice(tx, pick, choice, now)
        .await
        .map_err(|_| failed("contact choice"))?;
    if let (true, Some(email)) = (stored, &kept.email) {
        if replaced {
            let secret = IdSecret::new(1, keys.secret.clone()).map_err(|_| failed("secret"))?;
            replace_quote_links(tx, &secret, (contact, &kept.browser), now)
                .await
                .map_err(|_| failed("quote links"))?;
        }
        store_shared_email(tx, &keys.vault, contact, email)
            .await
            .map_err(|_| failed("shared email"))?;
    }
    Ok(())
}
