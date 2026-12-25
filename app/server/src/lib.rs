//! The composition root both binaries share (`docs/architecture.md` section 2; SEC-029, D-481).
//!
//! `server` (the `web` process) and `worker` call only what is here: the TLS
//! provider every outside connection uses, the settings and logging start-up,
//! the router, and the shutdown signal. A module's routes go in `router.rs` ([`build_router`]) or
//! `router/pages.rs`, its task handlers in `registry.rs` ([`register_handlers`],
//! [`worker_registry`]) or the `registry_*` file of its kind, and what is built from the settings in
//! `startup_parts.rs` (D-7624); nothing else in the app knows about HTTP status codes or process
//! signals.

use std::io;
use std::sync::OnceLock;

use laftly_core::api::{Brand, LogGuard, Settings, init_logging, install_brand};
use laftly_payments::api::Minter;
use laftly_privacy::api::SessionMint;
use tokio::signal::unix::{SignalKind, signal};

pub mod account_directory;
pub mod action_links;
pub mod address_changes;
pub mod ai_client;
pub mod business_contacts;
pub mod business_guarded_changes;
pub mod business_leave_routes;
pub mod business_portal;
pub mod business_settings_routes;
pub mod business_signin;
pub mod business_signup;
pub mod business_step_up;
pub mod business_text_phone;
pub mod call_status;
pub mod cant_take_route;
pub mod catalog_start;
mod chat_code_limits;
pub mod chat_codes;
pub mod checkin;
mod code_provider_log;
mod code_reply_floor;
pub mod digest_email;
pub mod email_due;
pub mod email_provider;
mod env_pairs;
mod form_body;
pub mod health_watch;
pub mod healthz;
pub mod help_forms;
pub mod homeowner_portal;
pub mod inbound_retry;
pub mod inbound_text;
pub mod inbound_voice;
pub mod job_answers;
pub mod job_page_route;
pub mod liveness;
pub mod no_handler_alert;
pub mod offdb_stream;
pub mod owner_ai_routes;
pub mod owner_factors;
pub mod owner_portal;
pub mod owner_reports;
pub mod owner_signin;
pub mod owner_tools;
pub mod payment_jobs;
pub mod phone_approval;
pub mod picture_media;
mod registry;
mod registry_calls;
mod registry_emails;
mod registry_licensing;
mod registry_notices;
mod registry_pictures;
mod registry_purges;
mod registry_recovery;
mod registry_texts;
pub mod release_hold;
pub mod release_sink;
pub mod request_timeout;
pub mod rotate_keys;
mod router;
pub mod short_lived_purge;
mod startup_parts;
pub mod static_files;
pub mod text_consent;
pub mod typed_contact_purge;
pub mod vendor_alerts;
pub mod voice_status;
pub mod watch_checks;
pub mod webhook_refusals;

/// The public names of the files below, at the crate root where `main` and `worker` look.
#[allow(
    unused_imports,
    reason = "integration tests compile this file in place as a private module, and none uses every name"
)]
pub use self::{
    env_pairs::env_pairs,
    registry::{register_handlers, worker_registry},
    registry_emails::{data_link_postal, email_drain_ready, set_update_footer_from},
    registry_notices::{PickWaiver, notice_directory, notice_may_text, pick_email},
    registry_purges::alert_if_last,
    registry_recovery::replay_drill,
    registry_texts::{business_number, homeowner_number},
    router::{Hooks, RouterParts, build_router, build_router_with_clock},
    startup_parts::{
        check_index_keys, confirm_settings, job_text_keys, pick_code_keys, quote_page_keys,
        voice_hooks, webhooks, webhooks_with_clock,
    },
};
use registry_recovery::stripe_client;
use request_timeout::RequestTimeout;
use startup_parts::ID_SECRET;
pub(crate) use startup_parts::vault_from;
use static_files::StaticRoot;

/// Installs rustls' aws-lc-rs provider as the process default, so sqlx and
/// reqwest share one TLS provider (D-481, D-488). Call it first in `main`.
///
/// # Errors
///
/// Fails if a provider is already installed in this process, which means
/// something ran before `main` set it up.
pub fn install_crypto_provider() -> io::Result<()> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| io::Error::other("a rustls crypto provider is already installed"))
}

/// Checks and installs the compiled-in brand file before anything renders (WORD-001, D-1932),
/// then reads the settings from [`env_pairs`] and starts the JSON log
/// and Sentry, so a bad configuration stops the process before it serves or
/// claims anything (SEC-002, SEC-036, PRIV-016, PRIV-017). Hold the guard
/// for the life of `main`. Unrelated non-Unicode environment entries are ignored.
///
/// # Errors
///
/// A bad brand field (the error names the field), or any settings or logging error; its message
/// names a key, never a value.
pub fn start_up() -> io::Result<(Settings, LogGuard)> {
    let brand = Brand::embedded().map_err(io::Error::other)?;
    install_brand(brand).map_err(io::Error::other)?;
    let pairs = env_pairs()?;
    let settings = Settings::from_pairs(pairs.clone()).map_err(io::Error::other)?;
    laftly_businesses::api::SignupSettings::from_pairs(pairs).map_err(io::Error::other)?;
    let guard = init_logging(&settings).map_err(io::Error::other)?;
    Ok((settings, guard))
}

/// `payments`' release minter, made from `privacy`'s mint the first time it is asked for, so the
/// mint is taken once per process however often the composition is built; the Stripe webhook route
/// (T224) hands it verified events (SEC-030, D-488, D-1477).
pub fn release_minter() -> &'static Minter {
    static MINTER: OnceLock<Minter> = OnceLock::new();
    MINTER.get_or_init(|| Minter::new(laftly_privacy::api::release_mint()))
}

/// `privacy`'s session mint, taken the first time it is asked for, so it is taken once per process
/// however often the composition is built and every server test file shares it; the business
/// session extractor makes its `BusinessSessionProof` with it for `picks`' released view (SEC-046,
/// D-488, D-1739).
pub fn session_minter() -> &'static SessionMint {
    static MINT: OnceLock<SessionMint> = OnceLock::new();
    MINT.get_or_init(laftly_privacy::api::session_mint)
}

/// Registers SIGINT and SIGTERM now and returns a future that finishes on the
/// first of them, so the web server drains and the worker stops claiming
/// before the host's grace period ends (a container stop sends SIGTERM; D-491).
///
/// # Errors
///
/// Fails if the operating system refuses a signal handler. Must be called
/// inside the Tokio runtime.
pub fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}

#[cfg(test)]
mod tests;
