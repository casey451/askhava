//! The worker's email handlers and the mailers with their footer postal line.
//!
//! Requirements: CARD-022, OPS-035, OPS-038, OPS-041, SEC-025, SEC-028, TXT-018.

use std::io;
use std::sync::Arc;

use laftly_core::api::{Clock, Environment, Registry, Settings};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;

use super::registry_calls::register_unreachable_step;
use super::startup_parts::vault_from;
use super::{digest_email, email_due, email_provider};

/// The OPS-035 alert address key, a secret never logged.
const ALERT_EMAIL: &str = "LAFTLY_ALERT_EMAIL";

/// `messaging`'s every-minute alert push and hourly checks, and OPS-036's HELP notification email,
/// always registered. The sender is built from [`email_provider::email_provider`] and
/// [`ALERT_EMAIL`], sending as `EmailTo::Business` to that address; with no provider or no address
/// in dev and Ci it is `None` and sends nothing, and a missing address in test and live is an error
/// naming the key, never its value (OPS-029, OPS-032, OPS-035, SEC-051).
pub(super) fn register_alert_emails(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_messaging::api::{
        AlertEmailSender, EmailLimits, HelpSender, register_alert_emails, register_help_notices,
    };
    let address = pairs
        .iter()
        .find(|(k, v)| k == ALERT_EMAIL && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let daily = pairs
        .iter()
        .find(|(k, _)| k == "LAFTLY_EMAIL_DAILY_LIMIT")
        .and_then(|(_, v)| v.trim().parse::<u32>().ok())
        .unwrap_or(100);
    let provider = email_provider::email_provider(settings, pairs)?;
    let sender = match (provider, address) {
        (Some(p), Some(address)) => {
            let limits = EmailLimits::new(daily, p.monthly_limit())
                .ok_or_else(|| io::Error::other("invalid LAFTLY_EMAIL_DAILY_LIMIT"))?;
            let help = HelpSender::new(
                (p.secret().clone(), p.client().clone()),
                p.postal(),
                p.daily_limit(),
                address.clone(),
            );
            let built = AlertEmailSender::new(
                (p.secret().clone(), p.client().clone()),
                p.postal(),
                p.daily_limit(),
                (address, limits),
            );
            let help = Arc::new(help.map_err(|_| bad_postal())?);
            Some((Arc::new(built.map_err(|_| bad_postal())?), help))
        }
        (_, None) if !matches!(settings.environment(), Environment::Dev | Environment::Ci) => {
            return Err(io::Error::other(format!("missing {ALERT_EMAIL}")));
        }
        _ => None,
    };
    let (sender, help) = sender.unzip();
    register_alert_emails(registry, sender, clock);
    register_help_notices(registry, help, clock);
    Ok(())
}

/// The footer postal line with its mailbox kind (a P.O. box when it reads as one, else a private
/// mailbox) and the vault, for the opt-out emails' senders (CON-028, CON-030); `None`
/// unless `LAFTLY_POSTAL_ADDRESS` and both vault keys are set.
pub(super) fn email_parts(
    settings: &Settings,
    pairs: Vec<(String, String)>,
) -> io::Result<Option<((&str, laftly_messaging::api::MailboxKind), Vault)>> {
    use laftly_messaging::api::{MailboxKind, PostalAddress};
    let vault = vault_from(settings, pairs)?;
    Ok(match (settings.postal_address(), vault) {
        (Ok(postal), Some(vault)) => {
            let kind = match PostalAddress::new(postal, MailboxKind::PoBox) {
                Ok(_) => MailboxKind::PoBox,
                Err(_) => MailboxKind::PrivateMailbox,
            };
            Some(((postal, kind), vault))
        }
        _ => None,
    })
}

/// The start error for a postal line a sender refuses, naming the key, never its value.
pub(super) fn bad_postal() -> io::Error {
    io::Error::other("setting LAFTLY_POSTAL_ADDRESS has an invalid value")
}

/// Registers `picks.unreachable_step`, `picks.fraud_warning` and `picks.dispute_opened`, and the two
/// card emails to businesses (missed cards, open cards). All are always registered. Their parts are
/// the worker's Stripe client ([`stripe_client`]: unset in dev and CI, required in test and live),
/// `ID_SECRET`, the vault and the footer postal line when set. A step that needs a missing part
/// fails, is retried, and ends as a dead letter with its alert (FEE-022, FEE-050, FEE-052, TXT-030).
pub(super) fn register_unreachable(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    stripe: Option<laftly_adapters::api::StripePayments>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_messaging::api::{MailboxKind, PostalAddress};
    use laftly_picks::api::{StepParts, run_dispute_opened, run_fraud_warning};
    let postal = settings.postal_address().ok().and_then(|line| {
        PostalAddress::new(line, MailboxKind::PoBox)
            .or_else(|_| PostalAddress::new(line, MailboxKind::PrivateMailbox))
            .ok()
    });
    register_missed_cards(registry, (id_secret, clock), postal.clone());
    register_open_cards(registry, (id_secret, clock), postal.clone());
    let parts = Arc::new(StepParts {
        stripe,
        secret: id_secret.clone(),
        vault: vault_from(settings, pairs)?,
        postal,
    });
    register_unreachable_step(registry, Arc::clone(&parts), Arc::clone(clock));
    let (cancel_parts, cancel_clock) = (Arc::clone(&parts), Arc::clone(clock));
    registry.register(laftly_picks::api::CANCEL_REFUND_KIND, move |pool, task| {
        laftly_picks::api::run_cancel_refund(
            pool,
            Arc::clone(&cancel_parts),
            task,
            cancel_clock.now(),
        )
    });
    let (dispute_parts, dispute_clock) = (Arc::clone(&parts), Arc::clone(clock));
    registry.register(
        laftly_payments::api::DISPUTE_OPENED_KIND,
        move |pool, task| {
            run_dispute_opened(pool, Arc::clone(&dispute_parts), task, dispute_clock.now())
        },
    );
    let fraud_clock = Arc::clone(clock);
    registry.register(
        laftly_payments::api::FRAUD_WARNING_KIND,
        move |pool, task| run_fraud_warning(pool, Arc::clone(&parts), task, fraud_clock.now()),
    );
    Ok(())
}

/// Registers `picks.missed_cards_email`, the daily run that on the first of the month queues the
/// missed-cards email to each due owner, at the worker clock's now, with `MissedSettings`' default
/// limits (BIZ-044, OPS-038). Its inbox-steps link is the business help page
/// (`portals::api::GET_HELP_ROUTE`) and its backup link the address page
/// (`portals::api::ADDRESS_CHANGE_ROUTE`). Without the footer postal line a run queues only the
/// next one.
fn register_missed_cards(
    registry: &mut Registry,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    postal: Option<laftly_messaging::api::PostalAddress>,
) {
    use laftly_messaging::api::{MissedSettings, OnDomain};
    use laftly_picks::api::{MISSED_CARDS_EMAIL_KIND, MissedCardsParts, run_missed_cards_email};
    use laftly_portals::api::{ADDRESS_CHANGE_ROUTE, GET_HELP_ROUTE};
    let parts = Arc::new(MissedCardsParts {
        secret: id_secret.clone(),
        postal,
        settings: MissedSettings::default(),
        fix_link: OnDomain(GET_HELP_ROUTE).to_string(),
        backup_link: OnDomain(ADDRESS_CHANGE_ROUTE).to_string(),
    });
    let clock = Arc::clone(clock);
    registry.register(MISSED_CARDS_EMAIL_KIND, move |pool, task| {
        run_missed_cards_email(pool, Arc::clone(&parts), task, clock.now())
    });
}

/// `picks.open_cards_email`, the hourly open-cards email run at the worker clock's now, always
/// registered; without the footer postal line (dev and CI) a run queues only the next one
/// (CARD-022, BIZ-038, OPS-038).
fn register_open_cards(
    registry: &mut Registry,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    postal: Option<laftly_messaging::api::PostalAddress>,
) {
    use laftly_picks::api::{OPEN_CARDS_EMAIL_KIND, OpenCardsParts, run_open_cards_email};
    let parts = Arc::new(OpenCardsParts {
        secret: id_secret.clone(),
        postal,
        links: PortalDigestLinks,
    });
    let clock = Arc::clone(clock);
    registry.register(OPEN_CARDS_EMAIL_KIND, move |pool, task| {
        run_open_cards_email(pool, Arc::clone(&parts), task, clock.now())
    });
}

/// The open-cards email's signed Quote and Confirm links (BIZ-038, SEC-025):
/// `portals::api::mint_action_link`'s, each for one person and one job or pick, working only
/// until that card's quote window or that pick's Confirm window ends.
struct PortalDigestLinks;

impl laftly_picks::api::OpenCardsLinks for PortalDigestLinks {
    async fn link(
        &self,
        db: &mut sqlx::PgConnection,
        (business, member): (Uuid, Uuid),
        to: laftly_picks::api::DigestLink,
        now_ends: (jiff::Timestamp, jiff::Timestamp),
    ) -> Result<SecretString, laftly_core::api::HandlerError> {
        use laftly_picks::api::DigestLink;
        use laftly_portals::api::{ActionKind, ActionTarget, mint_action_link};
        let (kind, object) = match to {
            DigestLink::Quote(job) => (ActionKind::Quote, job),
            DigestLink::Confirm(pick) => (ActionKind::Confirm, pick),
        };
        let target = ActionTarget {
            kind,
            object,
            member,
            business,
        };
        mint_action_link(db, target, None, now_ends)
            .await
            .map_err(|_| laftly_core::api::HandlerError("the email link could not be made"))
    }
}

/// The coverage notice's owner-inbox address key, a secret never logged (OPS-041).
const OWNER_INBOX_EMAIL: &str = "LAFTLY_OWNER_INBOX_EMAIL";

/// `messaging.email_due`, always registered: with the provider and the vault the drain sends queued
/// emails, its business addresses through [`email_due::NoticeAddresses`] and its coverage rows to
/// [`OWNER_INBOX_EMAIL`]; without either (dev and CI without the Resend key) a run does nothing and
/// queues no next run. It also registers the weekly digest check ([`digest_email::register`],
/// OPS-030) (SEC-025, OPS-038).
pub(super) fn register_email_due(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_messaging::api::{EmailDrain, register_email_due};
    digest_email::register(registry, settings, clock, pairs.clone())?;
    let provider = email_provider::email_provider(settings, pairs.clone())?;
    let vault = vault_from(settings, pairs.clone())?.map(Arc::new);
    let inbox = pairs
        .iter()
        .find(|(k, v)| k == OWNER_INBOX_EMAIL && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let drain = provider.zip(vault).map(|(p, vault)| {
        let resolver = email_due::NoticeAddresses::new(Arc::clone(&vault), inbox);
        let keys = (p.secret().clone(), p.client().clone(), p.daily_limit());
        Arc::new(EmailDrain::new(keys, (vault, resolver), Arc::clone(clock)))
    });
    register_email_due(registry, drain);
    Ok(())
}

/// Whether the worker has what `messaging.email_due` sends with (the email
/// provider and the vault), so its first run is queued at start only then.
///
/// # Errors
///
/// A bad email provider or vault setting, named, never its value.
pub fn email_drain_ready<I>(settings: &Settings, pairs: I) -> io::Result<bool>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let provider = email_provider::email_provider(settings, pairs.clone())?;
    Ok(provider.is_some() && vault_from(settings, pairs)?.is_some())
}

/// Sets the update emails' footer postal line from the email provider's settings once the provider
/// and the vault are both set, so a homeowner who chose email gets her updates by email; otherwise
/// they stay text. Returns whether it was set (TXT-018, SEC-028).
///
/// # Errors
///
/// A bad email provider or vault setting, named, never its value.
pub fn set_update_footer_from<I>(settings: &Settings, pairs: I) -> io::Result<bool>
where
    I: IntoIterator<Item = (String, String)>,
{
    let postal = data_link_postal(settings, pairs)?;
    Ok(postal.is_some_and(laftly_messaging::api::set_update_footer))
}

/// The footer postal line of the data-request link email, the update emails' own
/// ([`set_update_footer_from`]'s rule); `None` while those stay text, and then a listed number's
/// portal request gets no link (PRIV-031, SEC-028).
///
/// # Errors
///
/// A bad email provider or vault setting, named, never its value.
pub fn data_link_postal<I>(
    settings: &Settings,
    pairs: I,
) -> io::Result<Option<laftly_messaging::api::PostalAddress>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(provider) = email_provider::email_provider(settings, pairs.clone())? else {
        return Ok(None);
    };
    if vault_from(settings, pairs)?.is_none() {
        return Ok(None);
    }
    let (postal, kind) = provider.postal();
    let postal =
        laftly_messaging::api::PostalAddress::new(postal, kind).map_err(io::Error::other)?;
    Ok(Some(postal))
}

/// An account mailer over provider `p`'s client, email key, postal line and shared daily limit,
/// reading addresses through `directory` (SEC-025, OPS-038).
pub(super) fn account_mailer<D>(
    p: &email_provider::EmailProvider,
    directory: D,
    clock: &Arc<dyn Clock>,
) -> laftly_businesses::api::AccountMailer<laftly_adapters::api::ResendEmail, D> {
    let (postal, kind) = p.postal();
    laftly_businesses::api::AccountMailer {
        secret: p.secret().clone(),
        postal: (postal.to_owned(), kind),
        provider: p.client().clone(),
        limit: p.daily_limit(),
        directory,
        clock: Arc::clone(clock),
    }
}

/// OPS-041: the not-covered email's mailer over `provider` and [`OWNER_INBOX_EMAIL`];
/// `None` without either in dev and CI, and a missing address in test and live is an error naming
/// the key, never its value.
pub(super) fn coverage_mailer(
    settings: &Settings,
    provider: Option<&email_provider::EmailProvider>,
    clock: &Arc<dyn Clock>,
    pairs: &[(String, String)],
) -> io::Result<
    Option<Arc<laftly_businesses::api::CoverageMailer<laftly_adapters::api::ResendEmail>>>,
> {
    let inbox = pairs
        .iter()
        .find(|(k, v)| k == OWNER_INBOX_EMAIL && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let dev_or_ci = matches!(settings.environment(), Environment::Dev | Environment::Ci);
    if inbox.is_none() && !dev_or_ci {
        return Err(io::Error::other(format!("missing {OWNER_INBOX_EMAIL}")));
    }
    Ok(provider.zip(inbox).map(|(p, owner_inbox)| {
        let (postal, kind) = p.postal();
        Arc::new(laftly_businesses::api::CoverageMailer {
            secret: p.secret().clone(),
            postal: (postal.to_owned(), kind),
            provider: p.client().clone(),
            limit: p.daily_limit(),
            owner_inbox,
            clock: Arc::clone(clock),
        })
    }))
}

/// `intake`'s accepted-quote email after a Confirm (PICK-042), its sender
/// built from `provider`'s email key and postal line and the vault; with no provider or vault (dev
/// and CI) each task ends done with nothing sent.
pub(super) fn register_accepted_quote(
    registry: &mut Registry,
    settings: &Settings,
    provider: Option<&email_provider::EmailProvider>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let sender = match (provider, vault_from(settings, pairs)?) {
        (Some(p), Some(vault)) => {
            let built = laftly_messaging::api::AcceptedQuoteSender::new(
                p.secret().clone(),
                p.postal(),
                vault,
            );
            Some(Arc::new(built.map_err(|_| bad_postal())?))
        }
        _ => None,
    };
    registry.register(laftly_picks::api::ACCEPTED_QUOTE_KIND, move |pool, task| {
        laftly_intake::api::run_accepted_quote(pool, sender.clone(), task)
    });
    Ok(())
}
