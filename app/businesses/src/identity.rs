//! The identity chain and automatic activation (BIZ-002, BIZ-003, BIZ-016, BIZ-020; D-059, D-145,
//! D-281, D-313, D-366).
//!
//! Every code goes to a contact from a public record (the state record, or the city license list
//! for a no-license business), never one the business typed: [`RecordContacts`] holds only what
//! the caller read from `licensing`. The chain is a Twilio Verify text to the record phone when it
//! gets texts, then a Verify email to the record email, then a mailed letter, and never a voice
//! call; with no usable record contact the sign-up waits in needs review. [`settle`] activates
//! only when the code and the license or city-list match pass with no flag; the letter path is
//! not a flag by itself (D-281). Activation also waits while the sign-up email has an
//! unverified [`crate::email_verification`] check (BIZ-040, T196).
//!
//! The identity episode (D-1712, D-1756): each step stores a keyed digest of the destination it
//! last went to; a send to a changed destination raises `identity_attempt`, which joins the
//! Verify idempotency key and the letter code and resets the wrong-code count, so an identical
//! retry keeps its key and a new record phone, email or address gets a new one.

use jiff::Timestamp;
use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_ops::api::Actor;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, PgPool};
use subtle::ConstantTimeEq;

use crate::consent::{ConsentError, request_welcome};
use crate::email_verification::signup_email_waits;
use crate::models::{self, BusinessesError};
use crate::rules::{Checks, Event};
use crate::service::apply;
use crate::signup::{RecordSeen, SignupError};
use crate::status::AccountStatus;

/// The idempotency action of an identity code send (SEC-018).
const SEND_ACTION: &str = "businesses.identity_code";
/// The keyed action the identity letter's six-digit code is derived under.
const LETTER_ACTION: &str = "businesses.identity_letter";
/// The keyed action of a step's destination digest (D-1756).
const DEST_ACTION: &str = "businesses.identity_dest";
/// Wrong identity codes allowed per episode before every check fails (D-1703, D-1756).
pub const IDENTITY_CODE_TRIES: i32 = 5;

/// The record contacts read from the public record (BIZ-002, D-059); never typed by the business.
#[derive(Debug, Default)]
pub struct RecordContacts {
    /// The record phone, only when it can get texts (a landline is left out, D-366).
    pub texting_phone: Option<SecretString>,
    /// The record email.
    pub email: Option<SecretString>,
    /// Whether the record holds a mailing address.
    pub has_address: bool,
}

/// One step of the identity chain, in order (BIZ-002). There is no voice step (BIZ-046).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// A Verify text to the record phone.
    Text,
    /// A Verify email to the record email.
    Email,
    /// A letter to the record address.
    Letter,
}

impl Step {
    /// The stored code in `businesses.signup.identity_step`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Email => "email",
            Self::Letter => "letter",
        }
    }

    pub(crate) fn from_code(code: &str) -> Option<Self> {
        [Self::Text, Self::Email, Self::Letter]
            .into_iter()
            .find(|s| s.code() == code)
    }
}

/// What sends a sign-up to needs review (BIZ-016); the letter path is not one (D-281).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// The record does not match what the business entered.
    RecordMismatch,
    /// The name does not match the record or the city list.
    NameMismatch,
    /// A fraud signal.
    FraudSignal,
    /// No record contact can get a code (BIZ-002, D-059).
    NoRecordContact,
}

impl Flag {
    /// The stored code in `businesses.signup.flag`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::RecordMismatch => "record_mismatch",
            Self::NameMismatch => "name_mismatch",
            Self::FraudSignal => "fraud_signal",
            Self::NoRecordContact => "no_record_contact",
        }
    }
}

/// BIZ-002: the first chain step after `after` that the record can take, or `None` when no
/// record contact is left.
#[must_use]
pub fn next_step(record: &RecordContacts, after: Option<Step>) -> Option<Step> {
    let usable = [
        (Step::Text, record.texting_phone.is_some()),
        (Step::Email, record.email.is_some()),
        (Step::Letter, record.has_address),
    ];
    usable
        .into_iter()
        .find(|(s, ok)| *ok && after.is_none_or(|a| *s > a))
        .map(|(s, _)| s)
}

/// The six-digit code printed on the first episode's identity letter, derived from the business ID
/// under the ID secret, so no code is stored (BIZ-002).
#[must_use]
pub fn letter_code(secret: &SecretString, business: Uuid) -> String {
    episode_letter_code(secret, business, 0)
}

/// The letter code of identity episode `attempt` (BIZ-002, D-1756): a new record address gets a
/// new code; episode 0 is [`letter_code`].
#[must_use]
pub fn episode_letter_code(secret: &SecretString, business: Uuid, attempt: i32) -> String {
    let (id, n) = (business.to_string(), attempt.to_string());
    let parts: &[&str] = if attempt == 0 { &[&id] } else { &[&id, &n] };
    let key = IdempotencyKey::derive(secret, LETTER_ACTION, parts);
    let n = u64::from_str_radix(&key.as_str()[..12], 16).unwrap_or_default();
    format!("{:06}", n % 1_000_000)
}

/// BIZ-002: sends the next code of the chain after the step already tried and records the step,
/// as [`send_code_seen`] with no record address (the letter's episode then never changes).
///
/// # Errors
/// As [`send_code_seen`].
pub async fn send_code(
    db: &mut PgConnection,
    keys: (&impl VerifyAdapter, &SecretString),
    business: Uuid,
    record: &RecordContacts,
    now: Timestamp,
) -> Result<Option<Step>, SignupError> {
    let seen = RecordSeen {
        contacts: record,
        address: None,
    };
    send_code_seen(db, keys, business, seen, now).await
}

/// BIZ-002, D-1756: sends the next code of the chain after the step already tried and records the
/// step, unless a newer send recorded one first (that stored step is then returned). A letter step
/// is recorded for the Lob mailing, which prints [`episode_letter_code`]. With no record contact
/// at all the sign-up is flagged `NoRecordContact`; after the last step nothing more is sent. The
/// Verify key carries the episode, raised only when this step's destination changed. Only a
/// waiting sign-up gets a code (D-1703).
/// # Errors
/// [`SignupError::Verify`] when Verify refuses; [`BusinessesError::Refused`] (in
/// [`SignupError::Businesses`]) for any other status; [`SignupError::Businesses`] otherwise.
pub async fn send_code_seen(
    db: &mut PgConnection,
    (verify, secret): (&impl VerifyAdapter, &SecretString),
    business: Uuid,
    seen: RecordSeen<'_>,
    now: Timestamp,
) -> Result<Option<Step>, SignupError> {
    let next = next_send(db, secret, business, seen, now).await?;
    let NextSend::Send(send) = next else {
        return Ok(None);
    };
    send.verify(verify).await?;
    send.record(db, business).await
}

/// As [`send_code_seen`], taking a connection from `pool` for the steps before the send and
/// another for recording it, so none is held while Verify sends (D-2349, D-3041; L-0054).
///
/// # Errors
/// As [`send_code_seen`]; a connection that cannot be taken is [`SignupError::Businesses`].
pub async fn send_code_pooled(
    pool: &PgPool,
    (verify, secret): (&impl VerifyAdapter, &SecretString),
    business: Uuid,
    seen: RecordSeen<'_>,
    now: Timestamp,
) -> Result<Option<Step>, SignupError> {
    let take = || async { pool.acquire().await.map_err(|_| BusinessesError::Database) };
    let next = next_send(&mut *take().await?, secret, business, seen, now).await?;
    let NextSend::Send(send) = next else {
        return Ok(None);
    };
    send.verify(verify).await?;
    send.record(&mut *take().await?, business).await
}

/// What [`next_send`] found: nothing to send, or the step to send and record.
pub(crate) enum NextSend<'a> {
    /// After the last step, or no record contact at all.
    Nothing,
    /// The step to send.
    Send(ChainSend<'a>),
}

/// One send of the chain: the step tried before, the step now, its episode, where it goes and its
/// Verify key.
pub(crate) struct ChainSend<'a> {
    pub(crate) tried: Option<Step>,
    pub(crate) step: Step,
    pub(crate) attempt: i32,
    to: Option<(&'a SecretString, CodeChannel)>,
    key: IdempotencyKey,
}

impl ChainSend<'_> {
    /// Whether Verify sends this step: a letter is only recorded.
    pub(crate) const fn by_verify(&self) -> bool {
        self.to.is_some()
    }

    /// Verify's send, when the step has a text or email destination, with the adapter's own error.
    pub(crate) async fn send(&self, verify: &impl VerifyAdapter) -> Result<(), AdapterError> {
        let Some((contact, channel)) = self.to else {
            return Ok(());
        };
        let to = contact.expose_secret();
        verify.send_code(&self.key, to, channel).await.map(drop)
    }

    /// As [`Self::send`], for a press the person can repeat.
    async fn verify(&self, verify: &impl VerifyAdapter) -> Result<(), SignupError> {
        self.send(verify).await.map_err(|_| SignupError::Verify)
    }

    /// Records the step sent, unless a newer send recorded one first.
    async fn record(
        &self,
        db: &mut PgConnection,
        business: Uuid,
    ) -> Result<Option<Step>, SignupError> {
        let tried = self.tried.map(Step::code);
        let stored = models::set_step(db, business, tried, self.step.code()).await?;
        Ok(stored.as_deref().and_then(Step::from_code))
    }
}

/// [`send_code_seen`]'s database steps before the send: the waiting check, the step tried, the
/// next step (flagging `NoRecordContact` when there is none at all) and its episode.
pub(crate) async fn next_send<'a>(
    db: &mut PgConnection,
    secret: &SecretString,
    business: Uuid,
    seen: RecordSeen<'a>,
    now: Timestamp,
) -> Result<NextSend<'a>, SignupError> {
    waiting(db, business).await?;
    let tried = models::signup_state(db, business).await?.step;
    let tried = tried.as_deref().and_then(Step::from_code);
    let Some(step) = next_step(seen.contacts, tried) else {
        if tried.is_none() {
            record_match(db, business, None, Some(Flag::NoRecordContact), now).await?;
        }
        return Ok(NextSend::Nothing);
    };
    let record = seen.contacts;
    let to = match step {
        Step::Text => record
            .texting_phone
            .as_ref()
            .map(|p| (p, Some(CodeChannel::Sms))),
        Step::Email => record.email.as_ref().map(|e| (e, Some(CodeChannel::Email))),
        Step::Letter => seen.address.map(|a| (a, None)),
    };
    let id = business.to_string();
    let dest = to.map(|(v, _)| dest_key(secret, &id, step, v));
    let attempt = episode(db, business, step, dest.as_deref()).await?;
    let n = attempt.to_string();
    let parts: &[&str] = if attempt == 0 {
        &[&id, step.code()]
    } else {
        &[&id, step.code(), &n]
    };
    let key = IdempotencyKey::derive(secret, SEND_ACTION, parts);
    let to = to.and_then(|(contact, channel)| channel.map(|c| (contact, c)));
    Ok(NextSend::Send(ChainSend {
        tried,
        step,
        attempt,
        to,
        key,
    }))
}

fn dest_key(secret: &SecretString, id: &str, step: Step, to: &SecretString) -> String {
    let parts = [id, step.code(), to.expose_secret()];
    IdempotencyKey::derive(secret, DEST_ACTION, &parts)
        .as_str()
        .to_owned()
}

/// D-1756: stores the step's destination digest and returns the episode, raised (and the
/// wrong-code count reset) only when the step last went to a different destination. One guarded
/// `UPDATE`, so two concurrent sends to one destination raise it once.
async fn episode(
    db: &mut PgConnection,
    business: Uuid,
    step: Step,
    dest: Option<&str>,
) -> Result<i32, BusinessesError> {
    let q = sqlx::query_scalar!(
        "UPDATE businesses.signup SET \
         identity_attempt = identity_attempt + CASE WHEN COALESCE(CASE $2 WHEN 'text' THEN \
           sent_text_key WHEN 'email' THEN sent_mail_key ELSE sent_letter_key END <> $3, false) \
           THEN 1 ELSE 0 END, \
         code_tries = CASE WHEN COALESCE(CASE $2 WHEN 'text' THEN sent_text_key WHEN 'email' \
           THEN sent_mail_key ELSE sent_letter_key END <> $3, false) THEN 0 ELSE code_tries END, \
         sent_text_key = CASE WHEN $2 = 'text' THEN COALESCE($3, sent_text_key) ELSE sent_text_key END, \
         sent_mail_key = CASE WHEN $2 = 'email' THEN COALESCE($3, sent_mail_key) ELSE sent_mail_key END, \
         sent_letter_key = CASE WHEN $2 = 'letter' THEN COALESCE($3, sent_letter_key) \
           ELSE sent_letter_key END \
         WHERE business_id = $1 RETURNING identity_attempt",
        business,
        step.code(),
        dest
    );
    q.fetch_one(db).await.map_err(|_| BusinessesError::Database)
}

/// BIZ-002, BIZ-016: checks the code entered for the step reached and, when right and the episode
/// and step are unchanged since the check began, marks the code done and settles the status.
/// Returns whether it was taken. Only a waiting sign-up is checked; the letter code is compared in
/// constant time. After [`IDENTITY_CODE_TRIES`] wrong codes in one episode every check is false
/// until a send to a new destination starts the next episode (D-1703, D-1756).
///
/// # Errors
/// [`SignupError::Verify`] when Verify fails; [`BusinessesError::Refused`] (in
/// [`SignupError::Businesses`]) for a status that is not waiting; [`SignupError::Businesses`]
/// otherwise.
pub async fn check_code(
    db: &mut PgConnection,
    (verify, secret): (&impl VerifyAdapter, &SecretString),
    business: Uuid,
    record: &RecordContacts,
    (code, now): (&str, Timestamp),
) -> Result<bool, SignupError> {
    let Some(checking) = Checking::begin(db, business).await? else {
        return Ok(false);
    };
    let right = checking.right((verify, secret), business, record, code);
    Ok(right.await? && checking.taken(db, business, now).await?)
}

/// As [`check_code`], taking a connection from `pool` for the steps before the check and another
/// for recording it, so none is held while Verify checks (D-2349; L-3184).
///
/// # Errors
/// As [`check_code`]; a connection that cannot be taken is [`SignupError::Businesses`].
pub async fn check_code_pooled(
    pool: &PgPool,
    keys: (&impl VerifyAdapter, &SecretString),
    business: Uuid,
    record: &RecordContacts,
    (code, now): (&str, Timestamp),
) -> Result<bool, SignupError> {
    let take = || async { pool.acquire().await.map_err(|_| BusinessesError::Database) };
    let Some(checking) = Checking::begin(&mut *take().await?, business).await? else {
        return Ok(false);
    };
    if !checking.right(keys, business, record, code).await? {
        return Ok(false);
    }
    checking.taken(&mut *take().await?, business, now).await
}

/// One identity code check: the episode it took a try of and the step reached when it began.
struct Checking {
    attempt: i32,
    step: Option<String>,
}

impl Checking {
    /// The steps before the check: the sign-up still waiting and a try taken; `None` with no try
    /// left (D-1703).
    async fn begin(db: &mut PgConnection, business: Uuid) -> Result<Option<Self>, SignupError> {
        waiting(db, business).await?;
        let step = models::signup_state(db, business).await?.step;
        let attempt = take_try(db, business).await?;
        Ok(attempt.map(|attempt| Self { attempt, step }))
    }

    /// Whether `code` is right for the step; no database call.
    async fn right(
        &self,
        (verify, secret): (&impl VerifyAdapter, &SecretString),
        business: Uuid,
        record: &RecordContacts,
        code: &str,
    ) -> Result<bool, SignupError> {
        match self.step.as_deref().and_then(Step::from_code) {
            Some(Step::Text) => check(verify, record.texting_phone.as_ref(), code).await,
            Some(Step::Email) => check(verify, record.email.as_ref(), code).await,
            Some(Step::Letter) => {
                let want = episode_letter_code(secret, business, self.attempt);
                Ok(bool::from(want.as_bytes().ct_eq(code.as_bytes())))
            }
            None => Ok(false),
        }
    }

    /// The code done and the status settled, while the episode and step are unchanged.
    async fn taken(
        &self,
        db: &mut PgConnection,
        business: Uuid,
        now: Timestamp,
    ) -> Result<bool, SignupError> {
        let checked = (self.attempt, self.step.as_deref());
        if !models::set_code_done(db, business, checked).await? {
            return Ok(false);
        }
        settle(db, business, now).await?;
        Ok(true)
    }
}

/// D-1703, D-1756: takes one of the episode's [`IDENTITY_CODE_TRIES`] in one guarded `UPDATE`
/// before the code is checked, so parallel guesses cannot pass the cap; a right code gives it back.
/// Returns the episode, or `None` when no try is left.
async fn take_try(db: &mut PgConnection, business: Uuid) -> Result<Option<i32>, BusinessesError> {
    let q = sqlx::query_scalar!(
        "UPDATE businesses.signup SET code_tries = code_tries + 1 \
         WHERE business_id = $1 AND code_tries < $2 RETURNING identity_attempt",
        business,
        IDENTITY_CODE_TRIES
    );
    q.fetch_optional(db)
        .await
        .map_err(|_| BusinessesError::Database)
}

/// D-1703: refuses a code send or check unless the sign-up is still waiting.
async fn waiting(db: &mut PgConnection, business: Uuid) -> Result<(), SignupError> {
    if models::read(db, business)
        .await?
        .status
        .takes_identity_code()
    {
        Ok(())
    } else {
        Err(BusinessesError::Refused.into())
    }
}

async fn check(
    verify: &impl VerifyAdapter,
    to: Option<&SecretString>,
    code: &str,
) -> Result<bool, SignupError> {
    let Some(to) = to else { return Ok(false) };
    let ok = verify.check_code(to.expose_secret(), code).await;
    ok.map_err(|_| SignupError::Verify)
}

/// BIZ-016, LIC-011: records the license or city-list match (`None` keeps it) and any flag, then
/// settles; a later daily list showing the name activates a pending business with its code, its
/// join date kept.
///
/// # Errors
/// [`SignupError::Businesses`].
pub async fn record_match(
    db: &mut PgConnection,
    business: Uuid,
    passed: Option<bool>,
    flag: Option<Flag>,
    now: Timestamp,
) -> Result<AccountStatus, SignupError> {
    models::set_match(db, business, passed, flag.map(Flag::code)).await?;
    settle(db, business, now).await
}

/// BIZ-003, BIZ-016, BIZ-040, CON-020: moves a pending sign-up by its checks (active with the code
/// and the match and no flag, needs review on a flag) and stamps when it began waiting (BIZ-020).
/// While the sign-up email's check is unverified nothing activates; a flag still moves it to
/// review. An activation queues the welcome ([`request_welcome`]) in the same transaction (T268).
///
/// # Errors
/// [`SignupError::Businesses`].
pub async fn settle(
    db: &mut PgConnection,
    business: Uuid,
    now: Timestamp,
) -> Result<AccountStatus, SignupError> {
    let mut tx = db.begin().await.map_err(|_| BusinessesError::Database)?;
    let checks = models::signup_state(&mut tx, business).await?.checks();
    let held = !checks.flagged && signup_email_waits(&mut tx, business).await?;
    let moved = if held {
        Err(BusinessesError::Refused)
    } else {
        apply(
            &mut tx,
            business,
            Event::Checked(checks),
            Actor::System,
            now,
        )
        .await
    };
    let status = match moved {
        Err(BusinessesError::Refused) => models::read(&mut tx, business).await?.status,
        moved => moved?,
    };
    models::start_review(&mut tx, business, now).await?;
    welcome(&mut tx, business, now).await?;
    tx.commit().await.map_err(|_| BusinessesError::Database)?;
    Ok(status)
}

/// CON-020, D-1715: queues the welcome when `business` is now active (once; a repeat or another
/// status queues nothing), in the caller's transaction.
async fn welcome(tx: &mut PgConnection, business: Uuid, now: Timestamp) -> Result<(), SignupError> {
    request_welcome(tx, business, now).await.map_err(|e| {
        let e = match e {
            ConsentError::Audit => BusinessesError::Audit,
            _ => BusinessesError::Database,
        };
        SignupError::Businesses(e)
    })?;
    Ok(())
}

/// BIZ-003, CON-020: Casey approves a needs-review sign-up; it activates only with the code and
/// the match, and the activation queues the welcome in the same transaction (T268).
///
/// The sign-up email must be verified first (BIZ-040).
///
/// # Errors
/// [`BusinessesError::Refused`] when the code or the match is missing or the email is unverified.
pub async fn approve(
    db: &mut PgConnection,
    business: Uuid,
    (owner, now): (Uuid, Timestamp),
) -> Result<AccountStatus, SignupError> {
    if signup_email_waits(db, business).await? {
        return Err(BusinessesError::Refused.into());
    }
    let mut tx = db.begin().await.map_err(|_| BusinessesError::Database)?;
    let checks: Checks = models::signup_state(&mut tx, business).await?.checks();
    let event = Event::OwnerApproved(checks);
    let status = apply(&mut tx, business, event, Actor::Owner(owner), now).await?;
    welcome(&mut tx, business, now).await?;
    tx.commit().await.map_err(|_| BusinessesError::Database)?;
    Ok(status)
}
