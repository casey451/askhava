//! What `main` and `worker` build from the settings before they serve: keys, vault and webhook parts.
//!
//! An error names a key, never its value.
//! Requirements: PICK-046, PRIV-002, PRIV-024, SEC-014, SEC-016, SEC-040.

use std::io;
use std::sync::Arc;

use laftly_adapters::api::{TwilioConfig, TwilioVerify, twilio_clients};
use laftly_core::api::{ClientIpPolicy, Clock, Environment, IdSecret, Settings, SystemClock};
use laftly_intake::api::JobTextKeys;
use laftly_portals::api::PickCodeKeys;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::PgPool;

use super::registry_emails::bad_postal;
use super::registry_texts::homeowner_number;
use super::{inbound_text, inbound_voice};

/// The Confirm route's settings part from `settings` and `pairs` (T261, D-3813, D-3717): the
/// publishable key, the launch date and `LAFTLY_ID_SECRET`, all three or `None` in dev and CI;
/// in the test and live projects a missing one is an error naming its key, so the server does
/// not start without them.
///
/// # Errors
/// A missing key in test or live, named, never a value.
pub fn confirm_settings<I>(
    settings: &Settings,
    pairs: I,
) -> io::Result<Option<(String, jiff::Timestamp, SecretString)>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let secret = pairs
        .into_iter()
        .find(|(k, v)| k == "LAFTLY_ID_SECRET" && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()));
    let key = settings.stripe_publishable_key().map(str::to_owned);
    let missing = match (key, settings.launch_date(), secret) {
        (Some(key), Some(launch), Some(secret)) => return Ok(Some((key, launch, secret))),
        (None, _, _) => "LAFTLY_STRIPE_PUBLISHABLE_KEY",
        (_, None, _) => "LAFTLY_LAUNCH_DATE",
        (_, _, None) => "LAFTLY_ID_SECRET",
    };
    match settings.environment() {
        Environment::Dev | Environment::Ci => Ok(None),
        Environment::Test | Environment::Live => {
            Err(io::Error::other(format!("missing {missing}")))
        }
    }
}

/// The vault's sealing keys, named as in `docs/architecture.md` (PRIV-002, PRIV-024).
pub(super) const VAULT_KEY: &str = "VAULT_KEY";
/// The vault's blind-index keys (PRIV-002).
pub(super) const VAULT_INDEX_KEY: &str = "VAULT_INDEX_KEY";

/// The keys of `intake`'s homeowner job-text sender (D-1302, D-1306): the `ID_SECRET` as the
/// quote-page link key (version 1) and the outbox key, and the vault built from `VAULT_KEY` and
/// `VAULT_INDEX_KEY` in `pairs` (a blank value counts as unset). With neither vault key it is
/// `None` in dev and CI (no sender is registered) and an error in the test and live projects;
/// one key without the other is an error everywhere, never a quiet "no sender". With
/// `LAFTLY_POSTAL_ADDRESS` set the keys carry the footer line PICK-046's email needs (T446).
///
/// # Errors
///
/// A weak `ID_SECRET`, a bad vault key, a half-set pair, no vault keys in the test or live
/// project, or a postal line that is no mailbox; the message names the key, never a value.
pub fn job_text_keys<I>(
    settings: &Settings,
    id_secret: &SecretString,
    pairs: I,
) -> io::Result<Option<JobTextKeys>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let Some(vault) = vault_from(settings, pairs)? else {
        return Ok(None);
    };
    let link = IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let keys = JobTextKeys::new(link, id_secret.clone(), vault);
    Ok(Some(match settings.postal_address() {
        Ok(line) => keys.with_postal(checked_postal(line)?),
        Err(_) => keys,
    }))
}

/// T446 (PICK-046, SEC-028): the footer postal line PICK-046's email needs, a P.O. box or else a
/// private mailbox, as [`email_parts`] reads it; a line that is neither stops the start.
fn checked_postal(line: &str) -> io::Result<laftly_messaging::api::PostalAddress> {
    use laftly_messaging::api::{MailboxKind, PostalAddress};
    PostalAddress::new(line, MailboxKind::PoBox)
        .or_else(|_| PostalAddress::new(line, MailboxKind::PrivateMailbox))
        .map_err(|_| bad_postal())
}

/// The version of the published homeowner Terms (`core::api::homeowner_terms`, TERMS-016).
/// `pub(crate)` so `tests/composition.rs` still finds it when
/// `tests/integration/tests/task_registry.rs` compiles `lib.rs` in place (T327).
pub(crate) fn terms_version() -> String {
    laftly_core::api::homeowner_terms().0.to_owned()
}

/// The page pick's keys (T246, D-1516), built from `settings` and `pairs` as [`job_text_keys`]
/// builds the sender's (D-1302): with both vault keys, the Verify client from
/// `adapters::api::twilio_clients`, the vault, a strong `LAFTLY_ID_SECRET` and the compiled-in
/// homeowner Terms, and the client-IP policy (`LAFTLY_CLIENT_IP_HEADER`, `LAFTLY_PROXIED_HOSTS`)
/// the per-IP code limits read (SEC-014, SEC-040, D-3144), and the homeowner number and Gate C
/// date ([`homeowner_number`], `LAFTLY_LAUNCH_DATE`) that route the code by email or a tapped
/// call while homeowner texting is not live (PICK-029, D-5997); with neither, `None` in dev and CI (the page sends nothing and says so) and an
/// error in the test and live projects; one key without the other is an error everywhere.
///
/// # Errors
///
/// A missing or bad key, named, never its value.
pub fn pick_code_keys<I>(
    settings: &Settings,
    pairs: I,
) -> io::Result<Option<PickCodeKeys<TwilioVerify>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(vault) = vault_from(settings, pairs.clone())? else {
        return Ok(None);
    };
    let id_secret = pairs
        .iter()
        .find(|(k, v)| k == ID_SECRET && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing LAFTLY_ID_SECRET"))?;
    IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let client_ip = ClientIpPolicy::from_pairs(pairs.clone()).map_err(io::Error::other)?;
    let texting = homeowner_number(settings, &pairs)?;
    let twilio = TwilioConfig::from_settings(settings, pairs).map_err(io::Error::other)?;
    let (_, _, verify) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let terms = (terms_version(), laftly_core::api::homeowner_terms().1);
    let keys = PickCodeKeys::new(verify, vault, id_secret, terms);
    Ok(Some(
        keys.with_client_ip(client_ip)
            .with_homeowner_texting(texting, settings.launch_date()),
    ))
}

/// The quote page's update keys (T729, TXT-018, D-5340): the vault from [`vault_from`] and
/// `LAFTLY_ID_SECRET`, checked as the webhooks check it; `None` when either is unset (the update
/// choice then stores nothing).
///
/// # Errors
///
/// [`vault_from`]'s, or a too-short ID secret, named, never its value.
pub fn quote_page_keys<I>(settings: &Settings, pairs: I) -> io::Result<Option<(Vault, IdSecret)>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(vault) = vault_from(settings, pairs.clone())? else {
        return Ok(None);
    };
    let Some((_, secret)) = pairs
        .into_iter()
        .find(|(k, v)| k == ID_SECRET && !v.trim().is_empty())
    else {
        return Ok(None);
    };
    let secret = IdSecret::new(1, SecretString::from(secret.trim().to_owned()));
    Ok(Some((vault, secret.map_err(io::Error::other)?)))
}

/// The vault from `VAULT_KEY` and `VAULT_INDEX_KEY` in `pairs` (D-1302, D-1306): with neither,
/// `None` in dev and CI and an error in the test and live projects; one without the other is an
/// error everywhere.
pub(crate) fn vault_from<I>(settings: &Settings, pairs: I) -> io::Result<Option<Vault>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let (seal, index) = match vault_keys(pairs) {
        (Some(seal), Some(index)) => (seal, index),
        (None, None) => {
            return match settings.environment() {
                Environment::Dev | Environment::Ci => Ok(None),
                Environment::Test | Environment::Live => {
                    Err(io::Error::other("missing VAULT_KEY and VAULT_INDEX_KEY"))
                }
            };
        }
        (Some(_), None) => return Err(io::Error::other("VAULT_KEY set without VAULT_INDEX_KEY")),
        (None, Some(_)) => return Err(io::Error::other("VAULT_INDEX_KEY set without VAULT_KEY")),
    };
    Vault::new(&seal, &index, settings.database_url())
        .map(Some)
        .map_err(io::Error::other)
}

/// The index key start check both binaries run once after building their vault and connecting,
/// before they serve a request or run a task (PRIV-024, CON-035, D-4418, D-4473): `privacy`
/// settles the homeowner-phone index under the configured versions, then `messaging` checks that
/// no opt-out is held under a version the key set lacks. A failure, or a database that cannot be
/// read, logs one line naming versions and a count only and refuses the start, so nothing is
/// texted; the host's health check keeps the previous release serving. No vault: skipped.
///
/// # Errors
///
/// The refusal, naming no digest, contact or key.
pub async fn check_index_keys(pool: &PgPool, vault: Option<&Vault>) -> io::Result<()> {
    let Some(vault) = vault else {
        return Ok(());
    };
    let refuse = |error: String| {
        tracing::error!(%error, "start refused: index key versions (D-4418)");
        io::Error::other(error)
    };
    // The driver's own words can hold the connection's details, so they are dropped (L-1457).
    let unreachable = |_| refuse("the database could not be reached (D-4418)".to_owned());
    let mut conn = pool.acquire().await.map_err(unreachable)?;
    laftly_privacy::api::settle_index_versions(&mut conn, vault)
        .await
        .map_err(|e| refuse(e.to_string()))?;
    laftly_messaging::api::check_suppression_versions(&mut conn, vault)
        .await
        .map_err(|e| refuse(e.to_string()))
}

/// The `ID_SECRET` setting, read here for the webhook routes' outbox keys (SEC-018).
pub(super) const ID_SECRET: &str = "LAFTLY_ID_SECRET";

/// What Twilio's webhook routes need (T241, SEC-016, D-1216), from `settings` and the same
/// `pairs`: with `LAFTLY_PUBLIC_BASE_URL` set, the Twilio auth token ([`TwilioConfig`]), the
/// `ID_SECRET` (checked as `job_text_keys` checks it, `IdSecret::new`) and both vault keys are
/// required, a half-set pair naming the missing key (D-1306); unset, `None` in dev and CI (no
/// routes) and an error in the test and live projects, which Twilio must reach.
///
/// # Errors
///
/// A missing or bad key, named, never its value.
pub fn webhooks<I>(
    settings: &Settings,
    pool: PgPool,
    pairs: I,
) -> io::Result<Option<Arc<inbound_text::Webhooks>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    webhooks_with_clock(settings, pool, pairs, Arc::new(SystemClock))
}

/// [`webhooks`] on `clock` (D-5836): the web binary passes the test-control clock, which the
/// inbound-text, voice, voice-status and call-status routes share through the one `Arc`; the
/// release build's clock is the system clock (SEC-035).
///
/// # Errors
///
/// As [`webhooks`].
pub fn webhooks_with_clock<I>(
    settings: &Settings,
    pool: PgPool,
    pairs: I,
    clock: Arc<dyn Clock>,
) -> io::Result<Option<Arc<inbound_text::Webhooks>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let Some(base) = settings.public_base_url() else {
        return match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(None),
            Environment::Test | Environment::Live => {
                Err(io::Error::other("missing LAFTLY_PUBLIC_BASE_URL"))
            }
        };
    };
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let twilio = TwilioConfig::from_settings(settings, pairs.clone()).map_err(io::Error::other)?;
    let id_secret = pairs
        .iter()
        .find(|(k, v)| k == ID_SECRET && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing LAFTLY_ID_SECRET"))?;
    IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
    let (seal, index) = match vault_keys(pairs) {
        (Some(seal), Some(index)) => (seal, index),
        (None, None) => return Err(io::Error::other("missing VAULT_KEY and VAULT_INDEX_KEY")),
        (Some(_), None) => return Err(io::Error::other("VAULT_KEY set without VAULT_INDEX_KEY")),
        (None, Some(_)) => return Err(io::Error::other("VAULT_INDEX_KEY set without VAULT_KEY")),
    };
    let vault = Vault::new(&seal, &index, settings.database_url()).map_err(io::Error::other)?;
    Ok(Some(Arc::new(inbound_text::Webhooks {
        pool,
        clock,
        public_base: base.to_owned(),
        auth_token: twilio.auth_token().clone(),
        id_secret,
        vault,
        environment: settings.environment(),
        intake: laftly_intake::api::rules::Settings::default(),
    })))
}

/// The voice webhook's state (T262, D-1755): with `webhooks`, the masked pool from the Twilio
/// settings in `pairs` and the PIN wait (`LAFTLY_PIN_WAIT_SECONDS`); `None` without `webhooks`.
///
/// # Errors
///
/// A bad Twilio setting or PIN wait, named, never its value.
pub fn voice_hooks<I>(
    settings: &Settings,
    webhooks: Option<&Arc<inbound_text::Webhooks>>,
    pairs: I,
) -> io::Result<Option<Arc<inbound_voice::VoiceHooks>>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let Some(hooks) = webhooks else {
        return Ok(None);
    };
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let twilio = TwilioConfig::from_settings(settings, pairs.clone()).map_err(io::Error::other)?;
    let wait = laftly_calls::api::PinWait::from_pairs(pairs).map_err(io::Error::other)?;
    Ok(Some(Arc::new(inbound_voice::VoiceHooks {
        hooks: Arc::clone(hooks),
        pool: twilio.pool().clone(),
        wait,
    })))
}

/// `VAULT_KEY` and `VAULT_INDEX_KEY` from `pairs`, each `None` when absent or blank.
pub(super) fn vault_keys<I>(pairs: I) -> (Option<SecretString>, Option<SecretString>)
where
    I: IntoIterator<Item = (String, String)>,
{
    let (mut seal, mut index) = (None, None);
    for (key, value) in pairs.into_iter().filter(|(_, v)| !v.trim().is_empty()) {
        match key.as_str() {
            VAULT_KEY => seal = Some(SecretString::from(value)),
            VAULT_INDEX_KEY => index = Some(SecretString::from(value)),
            _ => {}
        }
    }
    (seal, index)
}
