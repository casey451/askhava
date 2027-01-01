//! The worker's text handlers and the outbox sender: masked lines, opt-out follow-ups and card texts.
//!
//! Requirements: CON-016, CON-028, INT-004, TXT-013, TXT-015, TXT-023, TXT-024.

use std::io;
use std::sync::Arc;

use laftly_adapters::api::{TwilioConfig, TwilioMessageReader, TwilioSms};
use laftly_core::api::{Clock, Environment, Registry, Settings};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;

use super::registry_emails::{bad_postal, email_parts};
use super::startup_parts::{vault_from, vault_keys};
use super::{inbound_retry, inbound_text, release_sink};

/// `messaging`'s paused-emergency follow-up, always registered: the 911 message by email when the
/// homeowner has one on file, else the owner's call list. Without the footer postal line or both
/// vault keys (required in test and live) every one goes on the call list (INT-004, TXT-023, TXT-024).
pub(super) fn register_paused_safety(
    registry: &mut Registry,
    settings: &Settings,
    id_secret: &SecretString,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_messaging::api::{OnDomain, PAUSED_SAFETY_KIND, SafetySender, run_paused_safety};
    let safety = match email_parts(settings, pairs)? {
        Some((postal, vault)) => {
            let manage = OnDomain("/h").to_string();
            SafetySender::new((id_secret.clone(), vault), postal, &manage)
                .map_err(|_| bad_postal())?
        }
        None => SafetySender::call_list_only(),
    };
    let safety = Arc::new(safety);
    registry.register(PAUSED_SAFETY_KIND, move |pool, task| {
        run_paused_safety(pool, Arc::clone(&safety), task)
    });
    Ok(())
}

/// The handlers that open a masked line: `picks.line_retry` (`picks::api::retry_line`)
/// and, with both vault keys, `intake.address_in`'s re-release.
pub(super) fn register_masked(
    registry: &mut Registry,
    settings: &Settings,
    (masked, clock): (laftly_adapters::api::MaskedPool, Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let at = Arc::clone(&clock);
    release_sink::register_address_in(registry, settings, (masked.clone(), at), pairs)?;
    registry.register(laftly_picks::api::LINE_RETRY_KIND, move |pool, task| {
        laftly_picks::api::retry_line(pool, masked.clone(), task, clock.now())
    });
    Ok(())
}

/// `intake.opted_out_live_job` ([`laftly_intake::api::run_opted_out_live`]), always registered, so
/// a CANCEL's waiting picks are withdrawn; the CON-028 email's sender only with the footer postal
/// line and both vault keys (required in test and live), else none (CON-028, CON-029).
pub(super) fn register_opted_out_live(
    registry: &mut Registry,
    settings: &Settings,
    id_secret: &SecretString,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_intake::api::{OPTED_OUT_LIVE_KIND, StillOpenSender, run_opted_out_live};
    let sender = match email_parts(settings, pairs)? {
        Some((postal, vault)) => Some(Arc::new(
            StillOpenSender::new(id_secret.clone(), postal, vault).map_err(|_| bad_postal())?,
        )),
        None => None,
    };
    registry.register(OPTED_OUT_LIVE_KIND, move |pool, task| {
        run_opted_out_live(pool, sender.clone(), task)
    });
    Ok(())
}

/// CON-022: `intake`'s daily consent sweep (`intake.consent_sweep`,
/// [`laftly_intake::api::run_consent_sweep_at`]) at the worker's clock, with the vault when both
/// vault keys are set (without them, dev and CI only, no phone is cleared).
pub(super) fn register_consent_sweep(
    registry: &mut Registry,
    settings: &Settings,
    clock: &Arc<dyn Clock>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let vault = vault_from(settings, pairs)?.map(Arc::new);
    let at = Arc::clone(clock);
    registry.register(laftly_intake::api::CONSENT_SWEEP_KIND, move |pool, task| {
        laftly_intake::api::run_consent_sweep_at(pool, vault.clone(), task, at.now())
    });
    Ok(())
}

/// `messaging.optout_followup` ([`laftly_messaging::api::run_optout_followup`]), always registered
/// (TD-OPS-36); its `OptOutEmailSender` is built from `LAFTLY_ID_SECRET`, the footer postal line
/// and both vault keys only when all are set, else none and each run sends nothing and is done (dev
/// and CI) (CON-016, CON-030).
pub(super) fn register_optout_followup(
    registry: &mut Registry,
    settings: &Settings,
    id_secret: &SecretString,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    use laftly_messaging::api::{OPTOUT_FOLLOWUP_KIND, OptOutEmailSender, run_optout_followup};
    let sender = match email_parts(settings, pairs)? {
        Some((postal, vault)) => Some(Arc::new(
            OptOutEmailSender::new(id_secret.clone(), postal, vault).map_err(|_| bad_postal())?,
        )),
        None => None,
    };
    use laftly_messaging::api::{DELIVERY_REFRESH_KIND, run_delivery_refresh};
    use laftly_messaging::api::{SUPPRESSION_RECOVERY_KIND, run_suppression_recovery};
    registry.register(SUPPRESSION_RECOVERY_KIND, run_suppression_recovery);
    registry.register(DELIVERY_REFRESH_KIND, run_delivery_refresh);
    registry.register(OPTOUT_FOLLOWUP_KIND, move |pool, task| {
        run_optout_followup(pool, sender.clone(), task)
    });
    Ok(())
}

/// With both vault keys, `intake`'s card sender on `intake.cards_approved` and
/// `intake.emergency_released`, with the `ID_SECRET` as outbox key and the vault for the cards-out
/// text's send window, on the worker clock (PICK-001); without them (dev and CI) nothing is
/// registered and the events wait, as `vault_from` allows (CARD-025, INT-029, TXT-032).
pub(super) fn register_card_sender(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(vault) = vault_from(settings, pairs)? else {
        return Ok(());
    };
    let number = business_number(settings.business_number())?;
    let keys = laftly_intake::api::CardsOutKeys::new(id_secret.clone(), vault);
    let keys = Arc::new(keys.with_business_number(number));
    let (approved, at) = (Arc::clone(&keys), Arc::clone(clock));
    registry.register(
        laftly_intake::api::CARDS_APPROVED_KIND,
        move |pool, task| {
            laftly_intake::api::run_cards_approved_at(pool, Arc::clone(&approved), task, at.now())
        },
    );
    let at = Arc::clone(clock);
    registry.register(
        laftly_intake::api::EMERGENCY_RELEASED_KIND,
        move |pool, task| {
            laftly_intake::api::run_emergency_released_at(pool, Arc::clone(&keys), task, at.now())
        },
    );
    Ok(())
}

/// The texting client asking Twilio for status callbacks at `LAFTLY_PUBLIC_BASE_URL` plus
/// [`inbound_text::STATUS_PATH`], the URL the status route rebuilds to check the signature; without
/// a public base URL (dev and CI without webhooks) it asks for none (TXT-013, SEC-016).
pub(super) fn with_status_url(settings: &Settings, sms: TwilioSms) -> TwilioSms {
    match settings.public_base_url() {
        Some(base) => sms.with_status_callback(format!("{base}{}", inbound_text::STATUS_PATH)),
        None => sms,
    }
}

/// Registers `messaging.inbound_retry` over the Twilio Messages
/// reader and the vault from both vault keys in `pairs`, with the worker's `ID_SECRET` and clock.
/// Without both vault keys it registers nothing in dev and CI and is an error in
/// test and live.
pub(super) fn register_inbound_retry(
    registry: &mut Registry,
    settings: &Settings,
    (twilio, id_secret, clock): (&TwilioConfig, &SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let (Some(seal), Some(index)) = vault_keys(pairs) else {
        return match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(()),
            Environment::Test | Environment::Live => Err(io::Error::other(
                "the inbound retry needs VAULT_KEY and VAULT_INDEX_KEY",
            )),
        };
    };
    let vault = Vault::new(&seal, &index, settings.database_url()).map_err(io::Error::other)?;
    let reader = TwilioMessageReader::new(twilio).map_err(io::Error::other)?;
    let keys = inbound_retry::RetryKeys {
        id_secret: id_secret.clone(),
        vault,
        intake: laftly_intake::api::rules::Settings::default(),
        clock: Arc::clone(clock),
    };
    inbound_retry::register(registry, Arc::new(reader), Arc::new(keys));
    Ok(())
}

/// The homeowner line's configured number, `LAFTLY_HOMEOWNER_NUMBER` (TXT-022).
pub(super) const HOMEOWNER_NUMBER: &str = "LAFTLY_HOMEOWNER_NUMBER";

/// `messaging`'s outbox sender: the `ID_SECRET` and vault, the Twilio texting
/// client, the configured homeowner number from `pairs`, the footer's postal line when set (else
/// no email copy) and the worker's clock. The number is required in test and live, as the Twilio
/// and postal settings are: unset there the worker refuses to start naming the
/// key, since a line with no sender texts nothing and every CON-009 confirmation would expire
/// unsent; unset in dev and CI the line has no sender and rows wait (TXT-022). The caller
/// adds the business side (`with_business`: [`NoticeChecks`] as the CON-019 gate and
/// `business_text_phone` as the phone reader) and the configured business number; with none,
/// business rows wait. A given-up homeowner text's call-back takes
/// its urgency from `intake` ([`IntakeUrgency`], INT-023, TXT-015).
///
/// # Errors
///
/// A missing number in test or live, a number that is not `+1` and ten digits, or a broken
/// area-code table, named.
pub(super) fn outbox_sender(
    settings: &Settings,
    keys: (SecretString, Vault),
    sms: laftly_adapters::api::TwilioSms,
    (pairs, clock): (&[(String, String)], Arc<dyn laftly_core::api::Clock>),
) -> io::Result<laftly_messaging::api::OutboxSender<laftly_adapters::api::TwilioSms>> {
    use laftly_messaging::api::{MailboxKind, OutboxSender, PostalAddress};
    let number = homeowner_number(settings, pairs)?;
    let postal = settings.postal_address().ok().and_then(|line| {
        PostalAddress::new(line, MailboxKind::PoBox)
            .or_else(|_| PostalAddress::new(line, MailboxKind::PrivateMailbox))
            .ok()
    });
    OutboxSender::new(keys, sms, (number, postal), clock)
        .map(|sender| sender.with_urgency(Arc::new(IntakeUrgency)))
        .map_err(io::Error::other)
}

/// The outbox sender's call-back urgency source (INT-023, TXT-015):
/// `intake::api::contact_urgent`, `Urgent` when her open or latest request counts as urgent; a
/// read error is an error, so the sender holds the row for its retry.
struct IntakeUrgency;

impl laftly_messaging::api::UrgencySource for IntakeUrgency {
    fn urgency<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        contact: Uuid,
        now: jiff::Timestamp,
    ) -> laftly_messaging::api::UrgencyRead<'a> {
        use laftly_messaging::api::{OutboxError, Urgency};
        Box::pin(async move {
            match laftly_intake::api::contact_urgent(conn, contact, now).await {
                Ok(true) => Ok(Urgency::Urgent),
                Ok(false) => Ok(Urgency::NoRush),
                Err(_) => Err(OutboxError::Database),
            }
        })
    }
}

/// TXT-035: the business line's own sending number from the trimmed
/// `LAFTLY_BUSINESS_NUMBER` value `raw` (`Settings::business_number`, or the sign-up's pairs);
/// `None` when unset in every environment, and business texting then counts as off.
///
/// # Errors
///
/// A value that is not `+1` and ten digits, naming the key, never the value.
pub fn business_number(
    raw: Option<&str>,
) -> io::Result<Option<laftly_messaging::api::SendingNumber>> {
    raw.map(|raw| laftly_messaging::api::SendingNumber::parse(raw.trim()))
        .transpose()
        .map_err(|_| io::Error::other("setting LAFTLY_BUSINESS_NUMBER has an invalid value"))
}

/// `LAFTLY_HOMEOWNER_NUMBER` from `pairs` (the last one wins): `None` when unset in dev and CI,
/// an error naming the key when unset in test and live or not `+1` and ten digits. The
/// sender, the drill and the home pages' texting number (WEB-017) read it here.
///
/// # Errors
///
/// The missing or invalid setting, named, never its value.
pub fn homeowner_number(
    settings: &Settings,
    pairs: &[(String, String)],
) -> io::Result<Option<laftly_messaging::api::SendingNumber>> {
    use laftly_messaging::api::SendingNumber;
    match pairs.iter().rev().find(|(k, _)| k == HOMEOWNER_NUMBER) {
        Some((_, raw)) => SendingNumber::parse(raw.trim())
            .map(Some)
            .map_err(|_| io::Error::other("setting LAFTLY_HOMEOWNER_NUMBER has an invalid value")),
        None => match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(None),
            Environment::Test | Environment::Live => Err(io::Error::other(
                "missing required setting LAFTLY_HOMEOWNER_NUMBER",
            )),
        },
    }
}
