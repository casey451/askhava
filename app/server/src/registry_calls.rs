//! The worker's call handlers: the safety call, the owner's calls, "who's calling" and unreachable steps.
//!
//! Requirements: CALL-019, CALL-022, OPS-028, OPS-035, QH-004, TXT-027, TXT-030.

use std::io;
use std::sync::Arc;

use laftly_adapters::api::{TwilioConfig, twilio_clients};
use laftly_core::api::{Clock, Environment, Registry, Settings};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;

use super::startup_parts::vault_from;

/// T590 (TXT-030, TXT-039, D-4052 item B22): `picks.unreachable_step` through
/// `picks::api::run_unreachable_step_consented` with [`job_language`], so the missed-call text and
/// its email copy go in her request's language, and (T693, CON-005, D-6926) [`job_sms`], so a
/// request without its own `sms` consent record gets no missed-call text.
pub(super) fn register_unreachable_step(
    registry: &mut Registry,
    parts: Arc<laftly_picks::api::StepParts<laftly_adapters::api::StripePayments>>,
    clock: Arc<dyn Clock>,
) {
    registry.register(
        laftly_picks::api::UNREACHABLE_STEP_KIND,
        move |pool, task| {
            let parts = Arc::clone(&parts);
            laftly_picks::api::run_unreachable_step_consented(
                pool,
                parts,
                (job_language, job_sms),
                task,
                clock.now(),
            )
        },
    );
}

/// What the `calls.safety_call` handler dials with (CALL-019, CALL-022, D-3134): the Twilio voice
/// client and masked pool of the Twilio settings, `LAFTLY_MAIN_NUMBER`, the `ID_SECRET`, the
/// public base URL, the vault (both vault keys) and the worker clock; none of it is read while
/// the stored switch is off.
struct SafetyParts {
    voice: laftly_adapters::api::TwilioVoice,
    pool: laftly_adapters::api::MaskedPool,
    main: Option<String>,
    secret: SecretString,
    public_base: Option<String>,
    vault: Option<Vault>,
    clock: Arc<dyn Clock>,
}

const SAFETY_FAILED: laftly_core::api::HandlerError =
    laftly_core::api::HandlerError("the safety call step failed");

/// The `calls.safety_call` handler (CALL-019, CALL-022, D-1705, D-3134, D-3890): reads the stored
/// owner-portal switch first (`calls::api::safety_switch`, on every run, so a change after start
/// is honoured by the next task, T407); off (the default) or with no main number set, no call is
/// placed and the task completes. On, it dials from the first pool number that is not the main
/// number through `calls::api::place_safety_call`, which re-checks the switch, the 30 minutes,
/// the calling number and the suppression list and dials at most once per alert; a missing
/// public base URL or vault, or no pool number other than the main number, fails the task, never
/// dials.
async fn run_safety_call(
    pool: PgPool,
    parts: Arc<SafetyParts>,
    task: laftly_core::api::Claimed,
) -> Result<(), laftly_core::api::HandlerError> {
    use laftly_calls::api::{SafetyCall, SafetyDialer, place_safety_call, safety_switch};
    let call = SafetyCall::from_payload(&task.payload).ok_or(laftly_core::api::HandlerError(
        "safety call payload is malformed",
    ))?;
    let mut db = pool.acquire().await.map_err(|_| SAFETY_FAILED)?;
    let switch = safety_switch(&mut db).await.map_err(|_| SAFETY_FAILED)?;
    drop(db);
    let p = &*parts;
    let (true, Some(main)) = (switch.is_on(), &p.main) else {
        return Ok(());
    };
    let (Some(public_base), Some(vault)) = (&p.public_base, &p.vault) else {
        return Err(SAFETY_FAILED);
    };
    let numbers = p.pool.numbers();
    let from = numbers
        .iter()
        .find(|n| n.as_str() != main)
        .ok_or(SAFETY_FAILED)?;
    let dialer = SafetyDialer {
        voice: &p.voice,
        from,
        main,
        switch,
        secret: &p.secret,
        public_base,
    };
    place_safety_call(&pool, vault, &dialer, &call, p.clock.as_ref())
        .await
        .map(|_| ())
        .map_err(|_| SAFETY_FAILED)
}

/// What both owner calls dial with (OPS-028, OPS-035, D-3890): the Twilio voice client, the first
/// pool number that is not the main number, `LAFTLY_OWNER_PHONE`, the `ID_SECRET`, the public base
/// URL and the vault (the bridge's read of her phone).
struct OwnerCallParts {
    voice: laftly_adapters::api::TwilioVoice,
    from: Option<laftly_adapters::api::PoolNumber>,
    owner_phone: Option<SecretString>,
    secret: SecretString,
    public_base: Option<String>,
    vault: Option<Vault>,
}

impl OwnerCallParts {
    /// The dialer, or `None` (fail closed, nothing dialled) when Casey's phone, a pool number
    /// other than the main number or the public base URL is missing.
    fn dialer(
        &self,
    ) -> Option<laftly_calls::api::OwnerDialer<'_, laftly_adapters::api::TwilioVoice>> {
        Some(laftly_calls::api::OwnerDialer {
            voice: &self.voice,
            secret: &self.secret,
            owner_phone: self.owner_phone.as_ref()?,
            from: self.from.as_ref()?,
            public_base: self.public_base.as_deref()?,
        })
    }
}

const OWNER_CALL_FAILED: laftly_core::api::HandlerError =
    laftly_core::api::HandlerError("the owner call step failed");

/// OPS-035, D-7650: the High alert about a critical alert whose automated call never got through.
const OWNER_ALERT_FAILED: &str = "calls.owner_alert_failed";

/// T484 (OPS-028, OPS-035, D-3880, D-3890): registers `calls.owner_alert_call` (T204 queues it per
/// critical alert) and `calls.owner_bridge` (the owner portal's press) beside the safety call. In
/// test and live the dialer must be complete. In dev and CI both handlers register
/// but a run without a known alternate, owner phone or callback origin dials nothing.
pub(super) fn register_owner_calls(
    registry: &mut Registry,
    settings: &Settings,
    (twilio, id_secret): (&TwilioConfig, &SecretString),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let owner_phone = settings.owner_phone().cloned();
    let from = settings
        .main_number()
        .and_then(|main| twilio.pool().numbers().iter().find(|n| n.as_str() != main));
    if matches!(
        settings.environment(),
        Environment::Test | Environment::Live
    ) {
        require_owner_dialer(settings, from.is_some())?;
    }
    let (_, voice, _) = twilio_clients(twilio).map_err(io::Error::other)?;
    let parts = Arc::new(OwnerCallParts {
        voice,
        from: from.cloned(),
        owner_phone,
        secret: id_secret.clone(),
        public_base: settings.public_base_url().map(str::to_owned),
        vault: vault_from(settings, pairs)?,
    });
    let bridge = Arc::clone(&parts);
    registry.register(
        laftly_messaging::api::OWNER_ALERT_CALL_KIND,
        move |pool, task| run_owner_alert_call(pool, Arc::clone(&parts), task),
    );
    registry.register(laftly_calls::api::OWNER_BRIDGE_KIND, move |pool, task| {
        run_owner_bridge(pool, Arc::clone(&bridge), task)
    });
    Ok(())
}

/// A task payload's ID field `key`.
fn payload_id(task: &laftly_core::api::Claimed, key: &str) -> Option<Uuid> {
    task.payload.get(key)?.as_str()?.parse().ok()
}

/// OPS-035 (D-3890): the job number of `contact`'s newest job (the highest number), `None` when she
/// has none or no contact is known. The numbers are read in one statement however many jobs she has
/// (Hermes L-1470, D-7664).
async fn newest_job_number(
    db: &mut sqlx::PgConnection,
    contact: Option<Uuid>,
) -> Result<Option<i64>, laftly_core::api::HandlerError> {
    let Some(contact) = contact else {
        return Ok(None);
    };
    let jobs = laftly_intake::api::jobs_of_contact(db, contact)
        .await
        .map_err(|_| OWNER_CALL_FAILED)?;
    let numbers = laftly_jobs::api::job_numbers(db, &jobs)
        .await
        .map_err(|_| OWNER_CALL_FAILED)?;
    Ok(numbers.into_values().max())
}

/// `calls.owner_alert_call` (OPS-035, D-3880, D-3890): one say-only call to Casey naming the alert
/// kind and her newest job number, at any hour and whatever the texting number's state. A rerun would
/// be a second real call, so `calls` counts the dials: after an unknown outcome one more, then every
/// run fails without a dial, so an alert call nobody confirmed ends as a dead letter with a High
/// alert of its own, never as done (D-7650). No owner phone: fails, no dial.
async fn run_owner_alert_call(
    pool: PgPool,
    parts: Arc<OwnerCallParts>,
    task: laftly_core::api::Claimed,
) -> Result<(), laftly_core::api::HandlerError> {
    let alert = payload_id(&task, "alert").ok_or(OWNER_CALL_FAILED)?;
    let called = call_owner(&pool, &parts, alert).await;
    if called.is_err() && task.attempts >= laftly_core::api::DEFAULT_MAX_ATTEMPTS {
        alert_never_called(&pool, alert).await;
    }
    called
}

/// One run's call about `alert`.
async fn call_owner(
    pool: &PgPool,
    parts: &OwnerCallParts,
    alert: Uuid,
) -> Result<(), laftly_core::api::HandlerError> {
    let dialer = parts.dialer().ok_or(OWNER_CALL_FAILED)?;
    let mut db = pool.acquire().await.map_err(|_| OWNER_CALL_FAILED)?;
    let facts = laftly_calls::api::alert_facts(&mut db, alert).await;
    let (kind, contact) = facts.ok().flatten().ok_or(OWNER_CALL_FAILED)?;
    let job = newest_job_number(&mut db, contact).await?;
    drop(db);
    laftly_calls::api::place_owner_alert_call(pool, &dialer, alert, (&kind, job))
        .await
        .map(drop)
        .map_err(|_| OWNER_CALL_FAILED)
}

/// OPS-035, D-7650: the last run failed, so nothing confirmed the call about `alert`: one High
/// [`OWNER_ALERT_FAILED`] naming that alert, beside the dead letter's own, which is raised only once
/// a day for all tasks of a kind. A failure to store it is logged; the dead letter stands.
async fn alert_never_called(pool: &PgPool, alert: Uuid) {
    let raised = match pool.acquire().await {
        Ok(mut db) => laftly_ops::api::raise_alert_once(
            &mut db,
            OWNER_ALERT_FAILED,
            laftly_ops::api::Severity::High,
            ("ops.alert", alert),
        )
        .await
        .is_ok(),
        Err(_) => false,
    };
    if !raised {
        tracing::error!("alert about an unconfirmed owner call could not be stored");
    }
}

/// `calls.owner_bridge` (OPS-028, D-3753, D-3890): one press of "Call from the" brand "number":
/// rings Casey and bridges him to the alert's homeowner with the INT-004 words read first. A rerun
/// never dials after an unknown outcome, since it would ring them both again: that is logged and the
/// task is done, since Casey pressed it himself, knows whether his phone rang and can press again
/// (D-7650). No owner phone, vault or known contact: fails, no dial.
async fn run_owner_bridge(
    pool: PgPool,
    parts: Arc<OwnerCallParts>,
    task: laftly_core::api::Claimed,
) -> Result<(), laftly_core::api::HandlerError> {
    let ids = payload_id(&task, "alert").zip(payload_id(&task, "press"));
    let (alert, press) = ids.ok_or(OWNER_CALL_FAILED)?;
    let (Some(dialer), Some(vault)) = (parts.dialer(), parts.vault.as_ref()) else {
        return Err(OWNER_CALL_FAILED);
    };
    let mut db = pool.acquire().await.map_err(|_| OWNER_CALL_FAILED)?;
    let facts = laftly_calls::api::alert_facts(&mut db, alert).await;
    let (_, contact) = facts.ok().flatten().ok_or(OWNER_CALL_FAILED)?;
    let contact = contact.ok_or(OWNER_CALL_FAILED)?;
    let words = safety_words(&mut db, alert, contact).await?;
    drop(db);
    let ids = (alert, press, contact);
    match laftly_calls::api::bridge_owner(&pool, vault, &dialer, ids, &words).await {
        Ok(_) => Ok(()),
        Err(laftly_calls::api::VoiceError::Unconfirmed) => {
            tracing::warn!("owner bridge call never confirmed; not dialled again");
            Ok(())
        }
        Err(_) => Err(OWNER_CALL_FAILED),
    }
}

/// The English INT-004 words of the text behind `alert`, from homeowner contact `contact`: a person
/// hurt or trapped has words of their own (D-7690).
async fn safety_words(
    db: &mut sqlx::PgConnection,
    alert: Uuid,
    contact: Uuid,
) -> Result<String, laftly_core::api::HandlerError> {
    let subject = laftly_ops::api::alert_subject(db, alert)
        .await
        .map_err(|_| OWNER_CALL_FAILED)?;
    let inbox = subject
        .and_then(|s| s.subject_id)
        .ok_or(OWNER_CALL_FAILED)?;
    let template = laftly_intake::api::safety_template_of(db, contact, inbox)
        .await
        .map_err(|_| OWNER_CALL_FAILED)?;
    let english = laftly_messaging::api::Language::En;
    laftly_messaging::api::render(template, english, false, &[])
        .map(|text| text.body)
        .map_err(|_| OWNER_CALL_FAILED)
}

/// T590 (TXT-039, D-4052 item B22): the `calls::api::JobLanguage` the call texts read her language
/// through: `intake::api::job_language` (Spanish only for a Spanish request with Spanish
/// conversations on); `None` on a failed read, which the texts send in English.
fn job_language(
    db: &mut sqlx::PgConnection,
    job: Uuid,
) -> std::pin::Pin<
    Box<dyn std::future::Future<Output = Option<laftly_messaging::api::Language>> + Send + '_>,
> {
    Box::pin(async move { laftly_intake::api::job_language(db, job).await.ok() })
}

/// T693 (CON-005, CON-021, D-5848, D-6926): the `calls::api::JobSms` the call texts read her
/// consent through: `intake::api::job_sms_consented` (the request's own `sms` record); `None` on
/// a failed read, which fails the task (fail closed).
fn job_sms(
    db: &mut sqlx::PgConnection,
    job: Uuid,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<bool>> + Send + '_>> {
    Box::pin(async move { laftly_intake::api::job_sms_consented(db, job).await.ok() })
}

/// T318 (TXT-027, QH-004, D-1687): with both vault keys, `calls.whos_calling`
/// (`calls::api::run_whos_calling_consented`, T590: in her request's language through
/// [`job_language`]; T693: only for a request with its own `sms` record through [`job_sms`])
/// with the `ID_SECRET` as outbox key and the vault for her send window; without them (dev and
/// CI) nothing is registered and the tasks wait, as `vault_from` allows.
pub(super) fn register_whos_calling(
    registry: &mut Registry,
    settings: &Settings,
    (id_secret, clock): (&SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(vault) = vault_from(settings, pairs)? else {
        return Ok(());
    };
    let keys = Arc::new((vault, id_secret.clone()));
    let clock = Arc::clone(clock);
    registry.register(laftly_calls::api::WHOS_CALLING_KIND, move |pool, task| {
        let (keys, now) = (Arc::clone(&keys), clock.now());
        async move {
            let keys_ref = (&keys.0, &keys.1);
            use laftly_calls::api::{CallRelease, JobLanguage, JobSms};
            let sources: (JobLanguage, JobSms, CallRelease) =
                (job_language, job_sms, |db, call| {
                    Box::pin(laftly_picks::api::calling_release(db, call))
                });
            laftly_calls::api::run_whos_calling_consented(pool, keys_ref, sources, task, now).await
        }
    });
    Ok(())
}

/// T330 (CALL-019, CALL-022, D-2288, D-3134): registers `calls.safety_call` inside the Twilio
/// settings branch, over the same settings as `picks.line_retry`, with [`SafetyParts`] built once;
/// the switch is not captured (`calls::api::safety_switch` is read on each run, T407). T571
/// (CON-035, D-4051): beside it `calls.safety_key_retry` over the same parts' vault and clock.
pub(super) fn register_safety_call(
    registry: &mut Registry,
    settings: &Settings,
    (twilio, id_secret, clock): (&TwilioConfig, &SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let (_, voice, _) = twilio_clients(twilio).map_err(io::Error::other)?;
    let parts = Arc::new(SafetyParts {
        voice,
        pool: twilio.pool().clone(),
        main: settings.main_number().map(str::to_owned),
        secret: id_secret.clone(),
        public_base: settings.public_base_url().map(str::to_owned),
        vault: vault_from(settings, pairs)?,
        clock: Arc::clone(clock),
    });
    let retry = Arc::clone(&parts);
    registry.register(laftly_calls::api::SAFETY_CALL_KIND, move |pool, task| {
        run_safety_call(pool, Arc::clone(&parts), task)
    });
    registry.register(
        laftly_calls::api::SAFETY_KEY_RETRY_KIND,
        move |pool, task| {
            let parts = Arc::clone(&retry);
            async move {
                let now = parts.clock.now();
                laftly_calls::api::run_safety_key_retry(pool, parts.vault.as_ref(), task, now).await
            }
        },
    );
    Ok(())
}

/// L-1472, OPS-028, OPS-035: name only the setting that prevents both calls.
/// Settings already validates phone and callback formats when present.
fn require_owner_dialer(settings: &Settings, alternate: bool) -> io::Result<()> {
    if settings.owner_phone().is_none() {
        return Err(io::Error::other("missing setting LAFTLY_OWNER_PHONE"));
    }
    if settings.public_base_url().is_none() {
        return Err(io::Error::other("missing setting LAFTLY_PUBLIC_BASE_URL"));
    }
    if settings.main_number().is_none() {
        return Err(io::Error::other("missing setting LAFTLY_MAIN_NUMBER"));
    }
    if !alternate {
        return Err(io::Error::other(
            "LAFTLY_MASKED_NUMBERS needs a number other than LAFTLY_MAIN_NUMBER",
        ));
    }
    Ok(())
}
