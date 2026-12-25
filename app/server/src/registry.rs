//! The worker's task registry: every `core.task` handler, registered once by kind.
//!
//! [`worker_registry`] is the production worker's whole registry; [`register_handlers`] is the part
//! that needs no vendor. The groups are in the `registry_*` files (D-481, D-2285).
//! Requirements: SEC-029.

use std::io;
use std::sync::Arc;

use laftly_adapters::api::{
    LocalStorage, StorageAdapter, StorageList, TwilioConfig, twilio_clients,
};
use laftly_core::api::{Clock, Environment, Registry, Settings};
use laftly_intake::api::JobTextKeys;
use secrecy::SecretString;

use super::registry_calls::{register_owner_calls, register_safety_call, register_whos_calling};
use super::registry_emails::{register_alert_emails, register_email_due, register_unreachable};
use super::registry_licensing::{
    register_daily_lists, register_license_reapply, register_record_resume,
};
use super::registry_notices::{
    NoticeChecks, PickWaiver, notice_senders, register_business_handlers, register_notice_senders,
};
use super::registry_pictures::register_picture_text;
use super::registry_purges::register_purge_handlers;
use super::registry_recovery::{register_recovery, stripe_hooks};
use super::registry_texts::{
    business_number, outbox_sender, register_card_sender, register_consent_sweep,
    register_inbound_retry, register_masked, register_opted_out_live, register_optout_followup,
    register_paused_safety, with_status_url,
};
use super::startup_parts::vault_from;
use super::{
    business_leave_routes, business_text_phone, health_watch, healthz, no_handler_alert,
    offdb_stream, payment_jobs, release_hold, release_minter, release_sink, vendor_alerts,
    watch_checks,
};

/// `intake`'s no-reply reminder and close (INT-019), a business's "Ask about a charge" help request
/// (OPS-036, T151) and the emergency address asked again on `picks.address_needed` (INT-029,
/// T255), the first and last with the `ID_SECRET` as outbox key, all three on the worker clock
/// (D-4310); and the High call-back alert of a refused INT-004 text raised again (TXT-023, T873,
/// D-6101).
fn register_intake_asks(registry: &mut Registry, id_secret: &SecretString, clock: &Arc<dyn Clock>) {
    let (secret, at) = (id_secret.clone(), Arc::clone(clock));
    registry.register(laftly_intake::api::NO_REPLY_KIND, move |pool, task| {
        laftly_intake::api::run_no_reply_at(pool, secret.clone(), task, at.now())
    });
    let help_clock = Arc::clone(clock);
    registry.register(laftly_portals::api::HELP_REQUEST_KIND, move |pool, task| {
        laftly_intake::api::run_help_request_opened(pool, task, help_clock.now())
    });
    let (asked, at) = (id_secret.clone(), Arc::clone(clock));
    registry.register(laftly_picks::api::ADDRESS_NEEDED_KIND, move |pool, task| {
        laftly_intake::api::run_address_needed_at(pool, asked.clone(), task, at.now())
    });
    registry.register(
        laftly_intake::api::SAFETY_CALL_BACK_KIND,
        laftly_intake::api::run_safety_call_back,
    );
}

/// `intake`'s card timers: the text card's approval auto-send and its next-job continuation
/// (INT-041, T718) and the page card's timer, started only by a render (INT-041, T860), both on
/// the worker clock (D-4310).
fn register_card_timers(registry: &mut Registry, id_secret: &SecretString, clock: &Arc<dyn Clock>) {
    let (secret, at) = (id_secret.clone(), Arc::clone(clock));
    registry.register(laftly_intake::api::CARD_TIMER_KIND, move |pool, task| {
        laftly_intake::api::run_card_timer_next_at(pool, secret.clone(), task, at.now())
    });
    let page_clock = Arc::clone(clock);
    registry.register(
        laftly_intake::api::PAGE_CARD_TIMER_KIND,
        move |pool, task| laftly_intake::api::run_page_card_timer_at(pool, task, page_clock.now()),
    );
}

/// Every module's `core.task` handlers, one `register` call per kind (D-481, D-491). The worker
/// runs what it returns; tests hold it in a `OnceLock`. A kind with no handler is failed with
/// `NO_HANDLER` and dead-lettered after its attempts (JOB-006). `stream` is the off-database
/// stream writer and its nightly check (OPS-011, PRIV-029, D-734); `jobs` runs the job status
/// timers (JOB-003, JOB-006); `quotes` the every-window-ended check (TXT-042, JOB-025); `intake` the
/// no-reply reminder and close (INT-019), the card approval auto-send (INT-041), the emergency
/// address asked again on `picks.address_needed` (INT-029, T255); `picks` the FEE-020
/// card-fix notice on `payments`' event (D-492) and the ended pick's next quote on
/// `payments.pick_ended` (FEE-018, FEE-041, PICK-046, T328, on the stream's clock), and with `confirm` (read once from
/// `LAFTLY_PICK_CONFIRM_WINDOW_MINUTES`) the pick notice (PICK-037, D-1503) and the Confirm
/// window's end (PICK-019); `intake` the accepted-quote email after a Confirm, still with no sender
/// although the footer postal setting now exists, so it sends nothing until a follow-up builds
/// one (PICK-042, D-3077, D-3098 (2)); `ops` the safe-mode check (OPS-001, T487); `payments` the pause watch that stops and resumes
/// the payment timers with the charging pause (FEE-038, D-1427); and, with
/// `texts` ([`job_text_keys`]), the homeowner job texts `jobs` and `picks` queue (JOB-010 to
/// JOB-012, TXT-042, PICK-046, D-1030 (A)) on the stream's clock. It takes the release mint first, through [`release_minter`], so a second
/// minter stops the start rather than a payment (SEC-030, D-488).
#[must_use]
pub fn register_handlers<S>(
    stream: Arc<offdb_stream::OffDbStream<S>>,
    texts: Option<Arc<JobTextKeys>>,
    confirm: laftly_picks::api::ConfirmSettings,
) -> Registry
where
    S: StorageAdapter + StorageList + Send + Sync + 'static,
{
    release_minter();
    let clock = Arc::clone(&stream.clock);
    let mut registry = Registry::new();
    register_intake_asks(&mut registry, &stream.id_secret, &clock);
    laftly_intake::api::register_request_wait(
        &mut registry,
        &stream.id_secret,
        texts.clone(),
        &clock,
    );
    register_card_timers(&mut registry, &stream.id_secret, &clock);
    laftly_intake::api::register_ai_turn(&mut registry, &stream.id_secret);
    offdb_stream::register(&mut registry, stream);
    registry.register(laftly_jobs::api::TIMER_KIND, laftly_jobs::api::run_timer);
    registry.register(
        laftly_jobs::api::CHECK_IN_KIND,
        laftly_jobs::api::run_check_in,
    );
    register_request_counts(&mut registry, Arc::clone(&clock));
    register_safe_mode(&mut registry, Arc::clone(&clock));
    register_late_cards(&mut registry, Arc::clone(&clock));
    registry.register(
        laftly_quotes::api::WINDOWS_KIND,
        laftly_quotes::api::run_windows_end,
    );
    registry.register(
        laftly_payments::api::CARD_FIX_KIND,
        laftly_picks::api::run_card_fix_notice,
    );
    registry.register(
        laftly_payments::api::RECEIPT_KIND,
        laftly_picks::api::run_receipt_notice,
    );
    let ended_clock = Arc::clone(&clock);
    registry.register(laftly_payments::api::PICK_ENDED_KIND, move |pool, task| {
        let now = ended_clock.now();
        laftly_picks::api::run_pick_ended(pool, task, now)
    });
    register_pick_notices(&mut registry, confirm, Arc::clone(&clock));
    let pause_clock = Arc::clone(&clock);
    registry.register(laftly_payments::api::PAUSE_KIND, move |pool, _task| {
        let now = pause_clock.now();
        async move { laftly_payments::api::run_pause_watch(&pool, now).await }
    });
    register_purge_handlers(&mut registry, &clock);
    if let Some(keys) = texts {
        register_job_texts(&mut registry, &keys, &clock);
    }
    registry
}

/// `quotes`' late cards on `businesses.became_eligible` (CARD-018, CARD-020, T677, D-4360) on
/// the worker's clock.
fn register_late_cards(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(
        laftly_businesses::api::BECAME_ELIGIBLE_KIND,
        move |pool, task| {
            let now = clock.now();
            laftly_quotes::api::run_became_eligible(pool, task, now)
        },
    );
}

/// `intake`'s homeowner job texts (`jobs.homeowner_text`, D-1030 (A)) and quote-count update
/// texts (`quotes.count_update`, TXT-017, T583) on the worker's clock.
fn register_job_texts(registry: &mut Registry, keys: &Arc<JobTextKeys>, clock: &Arc<dyn Clock>) {
    let (text_keys, text_clock) = (Arc::clone(keys), Arc::clone(clock));
    registry.register(laftly_jobs::api::TEXT_KIND, move |pool, task| {
        let now = text_clock.now();
        laftly_intake::api::run_job_text_at(pool, Arc::clone(&text_keys), task, now)
    });
    let (update_keys, update_clock) = (Arc::clone(keys), Arc::clone(clock));
    registry.register(laftly_quotes::api::COUNT_UPDATE_KIND, move |pool, task| {
        let now = update_clock.now();
        laftly_intake::api::run_quote_update_at(pool, Arc::clone(&update_keys), task, now)
    });
}

/// Registers `picks.held_success` (`picks::api::HELD_SUCCESS_KIND`, T408's held-release payload)
/// to T408's `run_held_release`, so a held success the Payment pending wait found is re-fetched,
/// checked and released once (PICK-022, OPS-024, T663, D-4349); with no Stripe settings a run is a
/// handler error, as the held release's is.
fn register_held_success(registry: &mut Registry, hooks: Option<release_sink::StripeHooks>) {
    registry.register(laftly_picks::api::HELD_SUCCESS_KIND, move |pool, task| {
        let hooks = hooks.clone();
        async move {
            let hooks = hooks.ok_or(laftly_core::api::HandlerError(
                "no Stripe settings for a held success",
            ))?;
            release_hold::run_held_release(&pool, &hooks, &task.payload).await
        }
    });
}

/// `picks`' notices to the business: the pick notice with the worker's Confirm window and its end
/// (PICK-019, PICK-037, T063), the window's end and its lapse on the worker clock (PICK-046,
/// PICK-047, T491, D-3882), the Confirm reminders' run (PICK-037, PICK-044, T682, D-4361), the
/// Payment pending wait's end on the worker clock (JOB-014, T663,
/// D-4349), "This job is no longer active." on a final move (PICK-026, T681, D-4361) and the
/// withdrawn-pick notice (PICK-032, CON-029, T330).
fn register_pick_notices(
    registry: &mut Registry,
    confirm: laftly_picks::api::ConfirmSettings,
    clock: Arc<dyn Clock>,
) {
    registry.register(laftly_picks::api::PICK_MADE_KIND, move |pool, task| {
        laftly_picks::api::run_pick_notice(pool, confirm, task)
    });
    let ends_clock = Arc::clone(&clock);
    registry.register(laftly_picks::api::CONFIRM_ENDS_KIND, move |pool, task| {
        let now = ends_clock.now();
        laftly_picks::api::run_confirm_ends_at(pool, task, now)
    });
    let remind_clock = Arc::clone(&clock);
    let kind = laftly_picks::api::CONFIRM_REMINDER_KIND;
    registry.register(kind, move |pool, task| {
        let (rules, now) = (
            laftly_picks::api::WindowRules::default(),
            remind_clock.now(),
        );
        laftly_picks::api::run_confirm_reminder_at(pool, rules, task, now)
    });
    registry.register(
        laftly_jobs::api::PAYMENT_RETURNED_KIND,
        move |pool, task| {
            let now = clock.now();
            laftly_picks::api::run_payment_returned(pool, task, now)
        },
    );
    registry.register(
        laftly_jobs::api::FINAL_STATUS_KIND,
        laftly_picks::api::run_final_status,
    );
    registry.register(
        laftly_picks::api::PICK_WITHDRAWN_KIND,
        laftly_picks::api::run_pick_withdrawn,
    );
}

/// Registers `jobs`' hourly request count (`jobs.request_counts`) on the worker clock: it reports
/// each trade's requests this month to `ops` for the coverage alert (OPS-006, T105, D-3844).
fn register_request_counts(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(laftly_jobs::api::REQUEST_COUNTS_KIND, move |pool, _task| {
        let now = clock.now();
        async move { laftly_jobs::api::run_request_counts(&pool, now).await }
    });
}

/// Registers `ops`' safe-mode check (`ops.safe_mode_check`) on the worker clock: each minute it
/// turns safe mode on or off from the pushed High alerts (OPS-001, OPS-023, T487, D-3878).
fn register_safe_mode(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(laftly_ops::api::SAFE_MODE_KIND, move |pool, _task| {
        let now = clock.now();
        async move { laftly_ops::api::run_safe_mode_check(&pool, now).await }
    });
}

/// Registers `jobs`' daily timer backstop (`jobs.timer_backstop`) on the worker clock: it revives
/// a non-final job's dead or missing timer (JOB-003, JOB-006, OPS-004, PRIV-007, T366, D-2640).
fn register_timer_backstop(registry: &mut Registry, clock: Arc<dyn Clock>) {
    registry.register(laftly_jobs::api::BACKSTOP_KIND, move |pool, _task| {
        let now = clock.now();
        async move { laftly_jobs::api::run_backstop(&pool, now).await }
    });
}

/// The production worker's whole registry (T327, D-2285): [`register_handlers`], then what only
/// the worker adds: `privacy`'s sealed photo delete over the stream's store (PRIV-009, T276),
/// `messaging`'s paused-emergency follow-up on the call list (TXT-023, T279), with the footer
/// postal setting (required in test and live) `messaging`'s business notices and charge receipts
/// ([`register_notice_senders`], T313), the hourly
/// dead-letter check ([`no_handler_alert`], OPS-004), `jobs`' daily timer backstop
/// ([`register_timer_backstop`], T366), `businesses`' daily license-map re-apply and
/// deliverability re-test run ([`register_license_reapply`], T372, T686), `licensing`'s daily ROC and city list run
/// ([`register_daily_lists`], T371), `businesses`' record resume ([`register_record_resume`], T690) and, with the Twilio settings in `pairs`
/// (required in test and live, D-1688), `messaging`'s day-31 body delete (PRIV-027), `picks`'
/// masked-line retry (CALL-001), the safety voice call ([`register_safety_call`], T330, D-3134)
/// and, with the vault keys too, `messaging`'s outbox sender
/// (`messaging.send_due`, [`outbox_sender`], T356, D-2628); with both vault keys, `intake`'s card
/// sender ([`register_card_sender`], T251); `intake`'s opt-out event
/// ([`register_opted_out_live`], T330); and `messaging`'s opt-out follow-up emails
/// ([`register_optout_followup`], T357); and the seven Stripe `payments` jobs over the same Stripe
/// client ([`payment_jobs`], T433). `worker.rs` runs it and `tests/integration/tests/task_registry.rs`
/// checks every queued kind against it (TD-OPS-36).
///
/// # Errors
///
/// A missing or bad Twilio or postal-address setting or a missing `LAFTLY_DB_VOLUME_BYTES`
/// (`watch_checks`, T525) in test or live, a postal address that is not
/// a P.O. box or private mailbox, or a Twilio client that cannot be built, named, never its value.
pub fn worker_registry<I>(
    settings: &Settings,
    stream: offdb_stream::OffDbStream<LocalStorage>,
    (texts, confirm): (Option<Arc<JobTextKeys>>, laftly_picks::api::ConfirmSettings),
    pairs: I,
) -> io::Result<Registry>
where
    I: IntoIterator<Item = (String, String)>,
{
    let (clock, stream) = (Arc::clone(&stream.clock), Arc::new(stream));
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let (photos, id_secret) = (Arc::new(stream.storage.clone()), stream.id_secret.clone());
    let senders = notice_senders(settings, &id_secret)?;
    let mut registry = register_handlers(Arc::clone(&stream), texts, confirm);
    if let Some(senders) = senders {
        register_notice_senders(&mut registry, senders, (Arc::clone(&clock), confirm));
    }
    laftly_privacy::api::register_photo_deletes(
        &mut registry,
        Arc::clone(&photos),
        id_secret.clone(),
        Arc::clone(&clock),
    );
    register_alert_emails(&mut registry, settings, &clock, pairs.clone())?;
    register_business_handlers(&mut registry, settings, &clock, pairs.clone())?;
    register_email_due(&mut registry, settings, &clock, pairs.clone())?;
    register_paused_safety(&mut registry);
    register_alert_checks(&mut registry, settings, &stream, pairs.clone())?;
    watch_checks::register(&mut registry, settings, &clock)?;
    register_timer_backstop(&mut registry, Arc::clone(&clock));
    register_license_reapply(&mut registry, Arc::clone(&clock));
    register_daily_lists(&mut registry, settings, Arc::clone(&clock), pairs.clone())?;
    register_record_resume(&mut registry, settings, (&id_secret, &clock), pairs.clone())?;
    register_card_sender(&mut registry, settings, (&id_secret, &clock), pairs.clone())?;
    register_consent_sweep(&mut registry, settings, &clock, pairs.clone())?;
    register_opted_out_live(&mut registry, settings, &id_secret, pairs.clone())?;
    register_optout_followup(&mut registry, settings, &id_secret, pairs.clone())?;
    let hooks = stripe_hooks(settings, &pairs)?;
    let stripe = hooks.as_ref().map(|h| h.stripe.clone());
    register_held_success(&mut registry, hooks.clone());
    release_hold::register_held_release(&mut registry, hooks);
    let parts = (&id_secret, &clock);
    register_unreachable(
        &mut registry,
        settings,
        parts,
        stripe.clone(),
        pairs.clone(),
    )?;
    let detach = business_leave_routes::card_detach(settings, pairs.clone())?;
    business_leave_routes::register_detach(&mut registry, detach);
    payment_jobs::register(&mut registry, stripe, id_secret.clone(), Arc::clone(&clock));
    register_recovery(&mut registry, settings, &photos, &id_secret, &clock)?;
    register_whos_calling(&mut registry, settings, (&id_secret, &clock), pairs.clone())?;
    let twilio = (id_secret, clock, confirm, photos);
    register_twilio_handlers(&mut registry, settings, twilio, pairs)?;
    Ok(registry)
}

/// The handlers that need the Twilio settings: the inbound retry, the safety call, the two owner
/// calls (T484), `intake`'s picture texts over the photo storage `photos` (T675,
/// [`register_picture_text`]), the outbox
/// sender (with both vault keys), the body deletes and the masked-line handlers. With no Twilio
/// settings (dev and CI only) none is registered.
fn register_twilio_handlers(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock, confirm, photos): (
        SecretString,
        Arc<dyn Clock>,
        laftly_picks::api::ConfirmSettings,
        Arc<LocalStorage>,
    ),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(twilio) = twilio_config(settings, pairs.clone())? else {
        return Ok(());
    };
    register_inbound_retry(
        registry,
        settings,
        (&twilio, &id_secret, &clock),
        pairs.clone(),
    )?;
    register_safety_call(
        registry,
        settings,
        (&twilio, &id_secret, &clock),
        pairs.clone(),
    )?;
    register_owner_calls(registry, settings, (&twilio, &id_secret), pairs.clone())?;
    let (sms, _, _) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let sms = with_status_url(settings, sms);
    let pictures = (photos, &id_secret, &clock);
    register_picture_text(registry, (&twilio, sms.clone()), pictures, pairs.clone())?;
    let vaults = (
        vault_from(settings, pairs.clone())?,
        vault_from(settings, pairs.clone())?,
    );
    if let (Some(vault), Some(phones)) = vaults {
        let keys = (id_secret.clone(), vault);
        let sender = outbox_sender(settings, keys, sms.clone(), (&pairs, Arc::clone(&clock)))?;
        let waiver = PickWaiver::from_settings(settings, &id_secret);
        let gate = NoticeChecks { confirm, waiver };
        let phones = business_text_phone::BusinessTextPhone::new(phones);
        let number = business_number(settings.business_number())?;
        let sender = sender.with_business((gate, phones), number);
        laftly_messaging::api::register_send_due(registry, Arc::new(sender));
    }
    let (sms, scan_clock) = (Arc::new(sms), Arc::clone(&clock));
    laftly_messaging::api::register_body_deletes(registry, sms, id_secret, scan_clock);
    let masked = (twilio.pool().clone(), clock);
    register_masked(registry, settings, masked, pairs)?;
    Ok(())
}

/// The Twilio settings the masked-line retry (its pool, CALL-001, CALL-017, D-1688) and the day-31
/// body delete (PRIV-027) use; without them `None` in dev and CI (no handler, so those tasks wait)
/// and an error in the test and live projects.
pub(super) fn twilio_config<I>(settings: &Settings, pairs: I) -> io::Result<Option<TwilioConfig>>
where
    I: IntoIterator<Item = (String, String)>,
{
    match TwilioConfig::from_settings(settings, pairs) {
        Ok(config) => Ok(Some(config)),
        Err(error) => match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(None),
            Environment::Test | Environment::Live => Err(io::Error::other(error)),
        },
    }
}

/// The 5-minute health check ([`health_watch`], T624, D-4280) with its `/healthz` limits from
/// `pairs`, the hourly dead-letter check ([`no_handler_alert`]) and the 5-minute
/// Stripe-or-webhook-errors check ([`vendor_alerts`], T518, D-3877); all raise only in test and
/// live (OPS-004).
///
/// # Errors
///
/// A bad health-limit setting in `pairs`, named, never its value.
fn register_alert_checks(
    registry: &mut Registry,
    settings: &Settings,
    stream: &Arc<offdb_stream::OffDbStream<LocalStorage>>,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let limits = healthz::HealthLimits::from_pairs(pairs)?;
    health_watch::register(registry, settings.environment(), limits, Arc::clone(stream));
    no_handler_alert::register(registry, settings.environment(), Arc::clone(&stream.clock));
    vendor_alerts::register(registry, settings.environment(), Arc::clone(&stream.clock));
    Ok(())
}
