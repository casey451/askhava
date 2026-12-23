//! The worker's business notices: the send-time checks, the pick email and the business-account events.
//!
//! Requirements: BIZ-033, CON-019, FEE-010, FEE-045, PICK-019, PICK-037.

use std::io;
use std::sync::Arc;

use laftly_core::api::{Clock, Environment, IdSecret, Registry, Settings};
use secrecy::SecretString;
use sqlx::types::Uuid;

use super::registry_emails::{account_mailer, coverage_mailer, register_accepted_quote};
use super::registry_texts::business_number;
use super::startup_parts::vault_from;
use super::{account_directory, email_provider};

/// The composition's send-time checks for a business notice (D-1715, D-1760, D-1828): CON-019's
/// `businesses::api::may_text` read at the send ([`notice_may_text`]), PICK-019's "Accept by" from
/// `picks::api::notice_sent` with the worker's Confirm window ([`accept_by`]), and the pick email
/// ([`pick_email`]); a pick that moved on sends no pick notice, while a failed consent or pick
/// email read is an error, never a refusal or "no email"; the task fails for the queue to retry (D-7403, D-7412).
pub(super) struct NoticeChecks {
    pub(super) confirm: laftly_picks::api::ConfirmSettings,
    pub(super) waiver: PickWaiver,
}

/// PICK-019, PICK-044, D-1503, D-1828, D-7403 (L-1477): the pick notice's "Accept by" from
/// `notice_sent`'s answer for a send at `now`. A started window gives its end; `Ok(None)` is an
/// emergency job, whose notice still goes, with `now` plus PICK-044's 60 clock minutes
/// (`WindowRules::emergency_minutes`); only [`PicksError::MovedOn`] is a pick that moved on
/// (`Ok(None)`: nothing sent); any other error is [`EmailError::Database`], so the notice task fails
/// and is tried again rather than dropped.
///
/// # Errors
/// [`EmailError::Database`] for a failed read or write of the pick or its job.
///
/// [`PicksError::MovedOn`]: laftly_picks::api::PicksError::MovedOn
/// [`EmailError::Database`]: laftly_messaging::api::EmailError::Database
fn accept_by(
    sent: Result<Option<jiff::Timestamp>, laftly_picks::api::PicksError>,
    now: jiff::Timestamp,
) -> Result<Option<jiff::Timestamp>, laftly_messaging::api::EmailError> {
    use laftly_messaging::api::EmailError;
    use laftly_picks::api::{PicksError, WindowRules};
    let emergency = jiff::SignedDuration::from_mins(WindowRules::default().emergency_minutes);
    match sent {
        Ok(Some(due)) => Ok(Some(due)),
        Ok(None) => now
            .checked_add(emergency)
            .map(Some)
            .map_err(|_| EmailError::Database),
        Err(PicksError::MovedOn) => Ok(None),
        Err(_) => Err(EmailError::Database),
    }
}

/// What the pick email's fee check runs `portals::api::decide_at_confirm` with (FEE-010, PICK-037,
/// D-3813, D-6682): `LAFTLY_ID_SECRET` and the launch setting (`None`: no launch window, so no
/// free first win, as at Confirm).
#[derive(Clone)]
pub struct PickWaiver {
    /// The entity-key secret Confirm's waiver check uses.
    pub secret: SecretString,
    /// `LAFTLY_LAUNCH_DATE`.
    pub launch: Option<jiff::Timestamp>,
}

impl PickWaiver {
    /// The worker's waiver settings: `id_secret` and `settings`' launch date.
    #[must_use]
    pub fn from_settings(settings: &Settings, id_secret: &SecretString) -> Self {
        Self {
            secret: id_secret.clone(),
            launch: settings.launch_date(),
        }
    }
}

impl laftly_messaging::api::SendChecks for NoticeChecks {
    async fn may_text(
        &self,
        conn: &mut sqlx::PgConnection,
        business: Uuid,
        phone: Uuid,
    ) -> Result<bool, laftly_messaging::api::EmailError> {
        notice_may_text(conn, business, phone).await
    }

    async fn accept_by(
        &self,
        conn: &mut sqlx::PgConnection,
        pick: Uuid,
        now: jiff::Timestamp,
    ) -> Result<Option<jiff::Timestamp>, laftly_messaging::api::EmailError> {
        accept_by(
            laftly_picks::api::notice_sent(conn, pick, now, self.confirm).await,
            now,
        )
    }

    async fn pick_email(
        &self,
        conn: &mut sqlx::PgConnection,
        ask: laftly_messaging::api::PickEmailAsk,
    ) -> Result<Option<laftly_messaging::api::PickEmail>, laftly_messaging::api::EmailError> {
        pick_email(conn, ask, &self.waiver).await
    }
}

/// CON-019, D-7412 (L-1476, L-2088): whether a business notice may text `phone` of `business`
/// now, by `businesses::api::may_text`. A consent that could not be read is
/// [`EmailError::Database`](laftly_messaging::api::EmailError::Database), never a refusal: the
/// notice task fails for the queue to retry and a queued text is held, not expired or swapped for
/// an email.
///
/// # Errors
/// [`EmailError::Database`](laftly_messaging::api::EmailError::Database) for a failed read.
pub async fn notice_may_text(
    conn: &mut sqlx::PgConnection,
    business: Uuid,
    phone: Uuid,
) -> Result<bool, laftly_messaging::api::EmailError> {
    laftly_businesses::api::may_text(conn, business, phone)
        .await
        .map_err(|_| laftly_messaging::api::EmailError::Database)
}

/// A failed read behind the pick email (D-7412): the notice task fails and is tried again.
const PICK_EMAIL_UNREAD: laftly_messaging::api::EmailError =
    laftly_messaging::api::EmailError::Database;

/// PICK-037, PICK-021, BIZ-043, SEC-025, D-6494, D-7412: the pick email for `ask.mailbox`. The
/// mailbox is bound to its member only through `businesses::api::notice_mailboxes` (a backup gets
/// its member's link; an unmatched mailbox gets none); the Confirm link is minted by
/// `portals::api::mint_action_link` for that pick, business and member, from the send to the
/// "Accept by" end; the fee is the one Confirm would charge now ([`fee_due`]: 0 for a fee-free job
/// type, a free first win or a repeat customer, D-478, D-6682), the town and job type the sent
/// card's. `Ok(None)` (no email, nothing logged) when there is no such fee, card, category or
/// member mailbox, the fee is no tier or the mint is refused (an ended window, a role without the
/// action).
///
/// # Errors
/// [`EmailError::Database`](laftly_messaging::api::EmailError::Database) when a read or the
/// link store failed (L-2086): the notice task fails for the queue to retry, never "no email".
pub async fn pick_email(
    conn: &mut sqlx::PgConnection,
    ask: laftly_messaging::api::PickEmailAsk,
    waiver: &PickWaiver,
) -> Result<Option<laftly_messaging::api::PickEmail>, laftly_messaging::api::EmailError> {
    use laftly_portals::api::{ActionKind, ActionLinkError, ActionTarget, mint_action_link};
    let fee = laftly_payments::api::pick_fee(conn, ask.pick).await;
    let Some(fee) = fee.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(None);
    };
    if fee.business.0 != ask.business {
        return Ok(None);
    }
    let Some((member, job_type, town)) = pick_email_facts(conn, &ask, fee.job).await? else {
        return Ok(None);
    };
    let Some(fee_cents) = fee_due(conn, &fee, ask.pick, waiver).await? else {
        return Ok(None);
    };
    let target = ActionTarget {
        kind: ActionKind::Confirm,
        object: ask.pick,
        member,
        business: ask.business,
    };
    let link = match mint_action_link(conn, target, None, (ask.now, ask.ends)).await {
        Ok(link) => link,
        Err(ActionLinkError::Store(_)) => return Err(PICK_EMAIL_UNREAD),
        Err(_) => return Ok(None),
    };
    Ok(Some(laftly_messaging::api::PickEmail {
        link,
        job_type,
        town,
        fee_cents,
    }))
}

/// The pick email's member, job type and town for `ask.mailbox` (PICK-037, BIZ-043, D-6494):
/// `Ok(None)` for a mailbox that is no member's under "Picks and release" or a job with no sent
/// card or no such category; a failed read is an error (D-7412).
async fn pick_email_facts(
    conn: &mut sqlx::PgConnection,
    ask: &laftly_messaging::api::PickEmailAsk,
    job: Uuid,
) -> Result<Option<(Uuid, String, String)>, laftly_messaging::api::EmailError> {
    use laftly_businesses::api::{NoticePurpose, notice_mailboxes};
    let people = notice_mailboxes(conn, ask.business, NoticePurpose::PicksAndRelease).await;
    let people = people.map_err(|_| PICK_EMAIL_UNREAD)?;
    let Some(member) = people.into_iter().find(|p| p.mailbox == ask.mailbox) else {
        return Ok(None);
    };
    let card = laftly_quotes::api::sent_card(conn, job).await;
    let Some(card) = card.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(None);
    };
    let category = laftly_catalog::api::category(conn, &card.facts.category).await;
    let Some(category) = category.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(None);
    };
    let town = card.card.town().to_owned();
    Ok(Some((member.member, category.name, town)))
}

/// FEE-010 to FEE-013, FEE-045, PICK-037, D-478, D-6682: the fee Confirm would charge for `pick`
/// now: 0 for a fee-free job type, else `portals::api::decide_at_confirm` run in a transaction
/// (a savepoint inside a caller's) that is always rolled back, so nothing is written: 0 for a free
/// first win or a repeat customer, the stored fee otherwise or when another Confirm raced it (as
/// the Confirm page's own check). `Ok(None)` when the stored fee is no tier or the waiver check
/// refused for another reason.
///
/// # Errors
/// [`EmailError::Database`](laftly_messaging::api::EmailError::Database) when the transaction, the
/// homeowner's jobs, the join dates or a free-win read or write failed (D-7412).
async fn fee_due(
    conn: &mut sqlx::PgConnection,
    fee: &laftly_payments::api::StoredPickFee,
    pick: Uuid,
    waiver: &PickWaiver,
) -> Result<Option<u64>, laftly_messaging::api::EmailError> {
    use laftly_payments::api::{FreeWinError, LedgerError};
    use laftly_portals::api::{ConfirmFee, ConfirmWaiverError, ConfirmedPick, decide_at_confirm};
    use sqlx::Connection as _;
    if !fee.charged {
        return Ok(Some(0));
    }
    let Some(picked) = charged_fee(fee.cents) else {
        return Ok(None);
    };
    let mut tx = conn.begin().await.map_err(|_| PICK_EMAIL_UNREAD)?;
    let jobs = her_jobs(&mut tx, fee.job).await?;
    let confirmed = ConfirmedPick {
        pick,
        business: fee.business,
        job: fee.job,
        picked: &picked,
        same_customer_jobs: &jobs,
    };
    let decided = decide_at_confirm(&mut tx, &waiver.secret, confirmed, waiver.launch).await;
    tx.rollback().await.map_err(|_| PICK_EMAIL_UNREAD)?;
    match decided {
        Ok(ConfirmFee::NoFee(_)) => Ok(Some(0)),
        Ok(ConfirmFee::Charge) | Err(ConfirmWaiverError::FreeWin(FreeWinError::Race)) => {
            Ok(Some(fee.cents))
        }
        Err(
            ConfirmWaiverError::JoinDates
            | ConfirmWaiverError::FreeWin(
                FreeWinError::Database | FreeWinError::Ledger(LedgerError::Database),
            ),
        ) => Err(PICK_EMAIL_UNREAD),
        Err(_) => Ok(None),
    }
}

/// FEE-005, D-3717: a stored charged fee of `cents` as the `PickedFee` the waiver check reads,
/// rebuilt through `payments::api::fee_at_pick` with its tier as a flat edit; `None` for no tier.
fn charged_fee(cents: u64) -> Option<laftly_payments::api::PickedFee> {
    use laftly_payments::api::{
        FeeJob, FeeMode, FeeQuote, PeriodJob, RecurringCap, Service, VisitTier, fee_at_pick,
        tier_of_fee,
    };
    let job = PeriodJob {
        job: FeeJob {
            diagnostic_visit: false,
            visit_tier: VisitTier::DEFAULT,
            fee_free: false,
        },
        service: Service::NotRecurring,
        cap: RecurringCap::DEFAULT,
    };
    let tier = Some(tier_of_fee(cents)?);
    fee_at_pick(FeeQuote::Fixed(cents), None, job, FeeMode::Flat, tier).ok()
}

/// FEE-013, D-3719: the jobs of the homeowner of `job` (her vault contact's, through
/// `intake::api::job_homeowner` and `jobs_of_contact`), so the waiver check finds a repeat
/// customer; none when no open request opened the job.
///
/// # Errors
/// [`EmailError::Database`](laftly_messaging::api::EmailError::Database) when a read fails
/// (D-7412).
async fn her_jobs(
    conn: &mut sqlx::PgConnection,
    job: Uuid,
) -> Result<Vec<Uuid>, laftly_messaging::api::EmailError> {
    use laftly_intake::api::{job_homeowner, jobs_of_contact};
    let her = job_homeowner(conn, job).await;
    let Some(her) = her.map_err(|_| PICK_EMAIL_UNREAD)? else {
        return Ok(Vec::new());
    };
    jobs_of_contact(conn, her.contact)
        .await
        .map_err(|_| PICK_EMAIL_UNREAD)
}

/// The business-notice and receipt senders over the footer's postal line (SEC-028, D-1826 (1)),
/// and the pick email's waiver settings (D-6682).
type NoticeSenders = (
    laftly_messaging::api::NoticeSender,
    laftly_messaging::api::ReceiptSender,
    PickWaiver,
);

/// Both senders from `LAFTLY_POSTAL_ADDRESS` (a P.O. box or private mailbox, whichever the line
/// names) and `ID_SECRET` (the email key and the version-1 link key, as [`job_text_keys`]); with no
/// postal setting `None` in dev and CI (nothing registered, so those tasks wait) and an error
/// naming the key in test and live, as [`twilio_config`] (T313, D-3095).
pub(super) fn notice_senders(
    settings: &Settings,
    id_secret: &SecretString,
) -> io::Result<Option<NoticeSenders>> {
    use laftly_messaging::api::{MailboxKind, NoticeSender, PostalAddress, ReceiptSender};
    let postal = match settings.postal_address() {
        Ok(postal) => postal,
        Err(missing) => match settings.environment() {
            Environment::Dev | Environment::Ci => return Ok(None),
            Environment::Test | Environment::Live => return Err(io::Error::other(missing)),
        },
    };
    let kind = match PostalAddress::new(postal, MailboxKind::PoBox) {
        Ok(_) => MailboxKind::PoBox,
        Err(_) => MailboxKind::PrivateMailbox,
    };
    let invalid = |_| io::Error::other("setting LAFTLY_POSTAL_ADDRESS has an invalid value");
    let links = IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let notice = NoticeSender::new((id_secret.clone(), links), postal, kind).map_err(invalid)?;
    let notice = notice.with_business_number(business_number(settings.business_number())?);
    let receipt = ReceiptSender::new(id_secret.clone(), postal, kind).map_err(invalid)?;
    let waiver = PickWaiver::from_settings(settings, id_secret);
    Ok(Some((notice, receipt, waiver)))
}

/// Registers `messaging.business_notice` (`run_business_notice` with [`NoticeChecks`] and the
/// worker's clock: CARD-020, CARD-021, BIZ-019, QH-005, D-2203) and `messaging.charge_receipt`
/// (`run_receipt_email`, FEE-031, D-2287), the two senders [`notice_senders`] built (with the
/// pick email's [`PickWaiver`]).
pub(super) fn register_notice_senders(
    registry: &mut Registry,
    (notice, receipt, waiver): NoticeSenders,
    (clock, confirm): (
        Arc<dyn laftly_core::api::Clock>,
        laftly_picks::api::ConfirmSettings,
    ),
) {
    use laftly_messaging::api::{
        BUSINESS_NOTICE_KIND, NoticeWorker, RECEIPT_EMAIL_KIND, run_business_notice,
        run_receipt_email,
    };
    let worker = Arc::new(NoticeWorker {
        sender: notice,
        checks: NoticeChecks { confirm, waiver },
        clock,
    });
    registry.register(BUSINESS_NOTICE_KIND, move |pool, task| {
        run_business_notice(pool, Arc::clone(&worker), task)
    });
    let receipt = Arc::new(receipt);
    registry.register(RECEIPT_EMAIL_KIND, move |pool, task| {
        run_receipt_email(pool, Arc::clone(&receipt), task)
    });
}

/// The business-account handlers (T490, D-3750, D-3882, D-4293): the complaint box's close
/// (BIZ-029, T083), the end of a "Busy for <n> days" pause at the clock (BIZ-028, T463), a removed member's sessions and links ended (SEC-004, SEC-024, T084), the
/// OPS-041 owner-inbox email of a not-covered request (T215), the welcome and phone-stopped emails
/// (CON-020, BIZ-017, T268), the business account event emails (`NOTICE_KINDS`, T329) and the
/// accepted-quote email ([`register_accepted_quote`]). Every mailer is built from
/// [`email_provider::email_provider`] (one client, one shared daily limit) and reads addresses
/// through [`account_directory::VaultAccountDirectory`]; with no provider or vault (dev and CI
/// without the Resend key) each is `None` as before: those tasks fail with `NO_ACCOUNT_SENDER`
/// and are tried again, so a welcome is never marked sent without its email (D-3186). The
/// coverage notice also needs [`OWNER_INBOX_EMAIL`], whose absence is an error naming the key in
/// test and live.
pub(super) fn register_business_handlers(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_businesses::api::{run_coverage_notice, run_phone_stopped, run_welcome};
    let provider = email_provider::email_provider(settings, pairs.clone())?;
    let vault = vault_from(settings, pairs.clone())?.map(Arc::new);
    let coverage = coverage_mailer(settings, provider.as_ref(), clock, &pairs)?;
    let account = provider.as_ref().zip(vault).map(|(p, vault)| {
        let directory = || account_directory::VaultAccountDirectory::new(Arc::clone(&vault));
        let welcome = Arc::new(account_mailer(p, directory(), clock));
        (
            welcome,
            Arc::new(account_mailer(p, notice_directory(directory()), clock)),
        )
    });
    let (welcome, notices) = account.unzip();
    registry.register(laftly_intake::api::NOT_COVERED_KIND, move |pool, task| {
        run_coverage_notice(pool, coverage.clone(), task)
    });
    register_business_clocked(registry, clock);
    registry.register(
        laftly_businesses::api::MEMBER_REMOVED_KIND,
        laftly_portals::api::run_member_removed,
    );
    let stopped = welcome.clone();
    registry.register(laftly_businesses::api::WELCOME_KIND, move |pool, task| {
        run_welcome(pool, welcome.clone(), task)
    });
    registry.register(
        laftly_businesses::api::PHONE_STOPPED_KIND,
        move |pool, task| run_phone_stopped(pool, stopped.clone(), task),
    );
    for kind in laftly_businesses::api::NOTICE_KINDS {
        let notices = notices.clone();
        registry.register(kind, move |pool, task| {
            laftly_businesses::api::run_notice_email(pool, notices.clone(), task)
        });
    }
    register_accepted_quote(registry, settings, provider.as_ref(), pairs)
}

/// BIZ-029, BIZ-028, D-4196: `businesses`' complaint reply-box close and Busy end, each on the
/// worker clock.
fn register_business_clocked(registry: &mut Registry, clock: &Arc<dyn Clock>) {
    let at = Arc::clone(clock);
    registry.register(
        laftly_businesses::api::BOX_CLOSED_KIND,
        move |pool, task| laftly_businesses::api::run_box_closed_at(pool, task, at.now()),
    );
    let at = Arc::clone(clock);
    registry.register(laftly_businesses::api::BUSY_END_KIND, move |pool, task| {
        laftly_businesses::api::run_busy_end(pool, task, at.now())
    });
}

/// How long the BIZ-033 Approve link in the owner's phone-linked email works (D-3683).
const APPROVE_LINK_LIFE: jiff::SignedDuration = jiff::SignedDuration::from_hours(7 * 24);

/// The business event emails' parts (T329, D-3112, D-3684, T490): each address through
/// [`account_directory::VaultAccountDirectory`] (D-4293); no name, digits or language choice is
/// readable yet (D-3186), so English is used; the Approve link is
/// `portals::api::mint_action_link`'s and the re-test link is the Emergency emails page.
struct PortalNoticeParts(account_directory::VaultAccountDirectory);

impl laftly_businesses::api::NoticeParts for PortalNoticeParts {
    async fn address(
        &self,
        db: &mut sqlx::PgConnection,
        mailbox: Uuid,
    ) -> Result<Option<SecretString>, laftly_core::api::HandlerError> {
        laftly_businesses::api::AccountDirectory::address(&self.0, db, mailbox).await
    }
    async fn spanish(
        &self,
        _: &mut sqlx::PgConnection,
        _: Uuid,
    ) -> Result<bool, laftly_core::api::HandlerError> {
        Ok(false)
    }
    async fn member_name(
        &self,
        _: &mut sqlx::PgConnection,
        _: Uuid,
    ) -> Result<Option<String>, laftly_core::api::HandlerError> {
        Ok(None)
    }
    async fn line_last4(
        &self,
        _: &mut sqlx::PgConnection,
        _: (Uuid, Uuid),
    ) -> Result<Option<String>, laftly_core::api::HandlerError> {
        Ok(None)
    }
    async fn approve_link(
        &self,
        db: &mut sqlx::PgConnection,
        (business, owner, line): (Uuid, Uuid, Uuid),
        now: jiff::Timestamp,
    ) -> Result<SecretString, laftly_core::api::HandlerError> {
        use laftly_portals::api::{ActionKind, ActionTarget, mint_action_link};
        let target = ActionTarget {
            kind: ActionKind::Approve,
            object: line,
            member: owner,
            business,
        };
        let ends = now.saturating_add(APPROVE_LINK_LIFE).unwrap_or(now);
        mint_action_link(db, target, None, (now, ends))
            .await
            .map_err(|_| laftly_core::api::HandlerError("the Approve link could not be made"))
    }
    fn retest_link(&self) -> String {
        let route = laftly_portals::api::EMERGENCY_SWITCH_ROUTE;
        format!("https://{}{route}", laftly_core::api::brand().domain())
    }
    async fn retain_old_mailbox(
        &self,
        db: &mut sqlx::PgConnection,
        mailbox: Uuid,
        now: jiff::Timestamp,
    ) -> Result<(), laftly_core::api::HandlerError> {
        laftly_privacy::api::retain_old_mailbox(db, mailbox, now)
            .await
            .map_err(|_| laftly_core::api::HandlerError("old mailbox retention failed"))
    }
}

/// SEC-024: use the same mailbox directory for notice delivery and retention.
pub fn notice_directory(
    directory: account_directory::VaultAccountDirectory,
) -> impl laftly_businesses::api::NoticeParts {
    PortalNoticeParts(directory)
}
