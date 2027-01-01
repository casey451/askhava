//! Backup, restore and the Stripe webhook replay: the worker's handlers and `server replay`.
//!
//! Requirements: OPS-013, OPS-018, OPS-019, PRIV-024, PRIV-029.

use std::io;
use std::sync::Arc;

use laftly_adapters::api::{LocalStorage, twilio_clients};
use laftly_core::api::{Clock, Environment, Registry, Settings};
use secrecy::SecretString;
use sqlx::PgPool;

use super::registry::twilio_config;
use super::registry_texts::homeowner_number;
use super::release_sink;
use super::startup_parts::vault_from;

/// Register export and restore on the same clock as the other worker handlers.
pub(super) fn register_recovery(
    registry: &mut Registry,
    settings: &Settings,
    photos: &Arc<LocalStorage>,
    id_secret: &SecretString,
    clock: &Arc<dyn Clock>,
) -> io::Result<()> {
    let export = (Arc::clone(photos), id_secret.clone(), Arc::clone(clock));
    laftly_recovery::api::register_export(registry, settings, export).map_err(io::Error::other)?;
    laftly_recovery::api::register_restore(registry, settings, Arc::clone(clock))
        .map_err(|error| restore_start_error(settings, error))
}

/// Name the missing worker setting without formatting the configured URLs.
pub(crate) fn restore_start_error(
    settings: &Settings,
    error: laftly_recovery::api::RestoreError,
) -> io::Error {
    if error == laftly_recovery::api::RestoreError::Settings {
        if let Err(missing) = settings.backup_database_url() {
            return io::Error::other(missing);
        }
        if let Err(missing) = settings.restore_admin_url() {
            return io::Error::other(missing);
        }
    }
    io::Error::other(error)
}

/// The worker's one Stripe client, the Stripe webhook's ([`stripe_hooks`]); `None` in dev and CI
/// without the webhook secret.
///
/// # Errors
/// A missing or bad Stripe setting in test or live, named, never its value.
pub(super) fn stripe_client(
    settings: &Settings,
    pairs: &[(String, String)],
) -> io::Result<Option<laftly_adapters::api::StripePayments>> {
    Ok(stripe_hooks(settings, pairs)?.map(|h| h.stripe.clone()))
}

/// `server replay <plain-dump-file> <export-object-name> <backup-time>` (OPS-013, OPS-018,
/// OPS-019): restores the operator's already-decrypted `pg_dump -Fc` file into the
/// fresh database behind `LAFTLY_MIGRATION_DATABASE_URL` and replays there from Twilio's sent log
/// and Stripe's charge list (`recovery::api::run_drill`), waiting while a vendor is unreachable,
/// then prints the counts. The object is fetched and `age -d` run by the operator, with the key
/// off this host (PRIV-024, PRIV-029). `backup-time` is the export's RFC 3339 instant.
///
/// # Errors
///
/// A wrong argument, a missing Twilio, Stripe, vault or homeowner-number setting (named, never a
/// value), or the drill's own error.
pub async fn replay_drill(
    settings: &Settings,
    pairs: Vec<(String, String)>,
    args: &[String],
) -> io::Result<()> {
    use laftly_messaging::api::{LaunchChannel, Line, Lines};
    use laftly_recovery::api::{Drill, ReplaySources, Retry, run_drill};
    let usage = "usage: server replay <plain-dump-file> <export-object-name> <backup-time>";
    let [dump, object, since] = args else {
        return Err(io::Error::other(usage));
    };
    let charges_since: jiff::Timestamp = since.parse().map_err(|_| io::Error::other(usage))?;
    let url = settings
        .migration_database_url()
        .map_err(io::Error::other)?;
    let missing = |what: &str| io::Error::other(format!("server replay needs the {what} settings"));
    let twilio = twilio_config(settings, pairs.clone())?.ok_or_else(|| missing("Twilio"))?;
    let (sms, _, _) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let stripe = stripe_hooks(settings, &pairs)?.ok_or_else(|| missing("Stripe"))?;
    let number = homeowner_number(settings, &pairs)?;
    let from = ReplaySources {
        sms: &sms,
        stripe: &stripe.stripe,
        vault: &vault_from(settings, pairs)?.ok_or_else(|| missing("vault"))?,
        lines: &Lines {
            homeowner: Line::at_launch(LaunchChannel::Sms, number),
            business: Line::at_launch(LaunchChannel::Sms, None),
        },
        charges_since,
        retry: Retry::STANDARD,
    };
    let drill = Drill::new(dump.into(), object, url.clone(), Retry::STANDARD);
    let drill = drill.map_err(io::Error::other)?;
    let done = run_drill(&drill, &from, jiff::Timestamp::now()).await;
    let done = done.map_err(io::Error::other)?;
    let replay = done.replay;
    let out = format!(
        "Drill recorded after {} replay round(s): {} texts marked sent, {} left to send, \
         {} charges booked, {} already booked (any an earlier round booked are counted here), \
         {} listed for the owner\n",
        done.rounds,
        replay.texts_marked,
        replay.texts_unsent,
        replay.charges_booked,
        replay.charges_already,
        replay.items.len()
    );
    io::Write::write_all(&mut io::stdout(), out.as_bytes())
}

/// The worker's Stripe webhook state (`release_sink::stripe_webhook`, read when
/// [`stripe_wanted`]): its one Stripe client, shared by `picks`' steps and [`payment_jobs`],
/// and the held-release task's client, account and releaser;
/// `None` in dev and CI without the webhook secret.
///
/// # Errors
/// A missing or bad Stripe setting in test or live, named, never its value.
pub(super) fn stripe_hooks(
    settings: &Settings,
    pairs: &[(String, String)],
) -> io::Result<Option<release_sink::StripeHooks>> {
    use secrecy::ExposeSecret;
    if !stripe_wanted(settings, pairs) {
        return Ok(None);
    }
    let lazy = PgPool::connect_lazy(settings.database_url().expose_secret())
        .map_err(|_| io::Error::other("setting LAFTLY_DATABASE_URL has an invalid value"))?;
    release_sink::stripe_webhook(settings, lazy, pairs.to_vec())
}

/// Whether the Stripe webhook's settings are read for the worker: in test and live always (they
/// are required there), elsewhere only when its signing secret is set.
fn stripe_wanted(settings: &Settings, pairs: &[(String, String)]) -> bool {
    let set = pairs
        .iter()
        .any(|(k, v)| k == release_sink::WEBHOOK_SECRET && !v.trim().is_empty());
    set || matches!(
        settings.environment(),
        Environment::Test | Environment::Live
    )
}
