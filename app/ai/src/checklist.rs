//! Records the AI provider's contract terms and each version of the privacy policy.
//!
//! The check in `switch` reads these before it lets the AI run on real data. A record is never
//! edited or deleted: a newer row replaces it, and the database role may only insert. Each record
//! commits with one audit row that names IDs only.
//! Requirements: AI-008, AI-018, SEC-006.

use jiff::Timestamp;
use jiff::civil::Date;
use laftly_adapters::api::WebLink;
use laftly_core::api::{arizona_time, database_failure};
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};
use thiserror::Error;

/// The audit action of a recorded terms row (SEC-006).
const TERMS_ACTION: &str = "ai.provider_terms_recorded";
/// The audit action of a recorded policy version (SEC-006).
const POLICY_ACTION: &str = "ai.privacy_policy_recorded";

/// The provider's commercial API terms as the owner checked them (AI-008). The
/// caller has checked each value against `ai.provider_terms`' constraints (an `https://` URL of
/// at most 300 characters, days 0 to 3,650, cents above 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderTerms {
    /// The terms page's URL.
    pub url: String,
    /// The day the owner read them.
    pub checked_on: Date,
    /// Whether they say API inputs are not used for training.
    pub training_free: bool,
    /// How many days the provider keeps API inputs.
    pub retention_days: i32,
    /// How many days the provider may keep text its safety systems flag.
    pub flagged_retention_days: i32,
    /// The monthly spend limit set in the provider's Console, in cents.
    pub spend_limit_cents: i64,
    /// The expected monthly AI cost, in cents.
    pub expected_monthly_cents: i64,
    /// The day the zero-retention agreement was signed, if it has been.
    pub zero_retention_signed_on: Option<Date>,
}

impl ProviderTerms {
    /// AI-008: require an explicit HTTPS authority and a browser-readable host.
    /// Check syntax only. No provider request is made.
    #[must_use]
    pub fn valid_url(text: &str) -> bool {
        text.len() <= 300
            && !text
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
            && text
                .strip_prefix("https://")
                .is_some_and(|rest| !rest.starts_with('/'))
            && WebLink::read(text).is_some_and(|link| !link.host().is_empty())
    }
}

/// One privacy-policy version (AI-008, AI-018): its version name (`^[0-9a-z][0-9a-z.-]{0,31}$`),
/// the day it takes effect and whether it carries the AI-018 sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyVersion {
    /// The version name, such as `2026-11-23`.
    pub version: String,
    /// The day it takes effect, in Arizona.
    pub effective_on: Date,
    /// Whether it carries the AI-018 wording.
    pub has_ai018_sentence: bool,
}

/// Why a record was not stored. No variant carries a value (PRIV-016).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ChecklistError {
    /// A policy version is already recorded or a terms submission has different contents.
    #[error("this policy version is already recorded")]
    Duplicate,
    /// The terms page has no usable HTTPS link.
    #[error("the terms link is invalid")]
    InvalidUrl,
    /// The terms were checked after today in Arizona (AI-008).
    #[error("the terms check date is in the future")]
    FutureCheckedOn,
    /// The commit result is unknown. Reconcile by submission ID for terms or by policy version.
    #[error("the checklist commit could not be confirmed")]
    CommitUnknown,
    /// The database failed before commit.
    #[error("the ai checklist statement failed")]
    Database,
}

fn store<E>(_: E) -> ChecklistError {
    ChecklistError::Database
}

/// Records `terms` for `owner` with one IDs-only audit row, in one transaction (AI-008, SEC-006).
/// Each call starts a new review. After [`ChecklistError::CommitUnknown`], check the stored
/// review before submitting again. Callers that retry should use [`record_terms_submission`]
/// from the first attempt and retain its submission ID across retries.
///
/// # Errors
///
/// [`ChecklistError::FutureCheckedOn`], [`ChecklistError::InvalidUrl`], [`ChecklistError::Database`] or [`ChecklistError::CommitUnknown`].
pub async fn record_provider_terms(
    db: &mut PgConnection,
    terms: &ProviderTerms,
    owner: Uuid,
) -> Result<(), ChecklistError> {
    record_terms_submission(db, terms, owner, Uuid::new_v4()).await
}

/// Record one review. Replaying the same submission after an uncertain commit
/// must not append another record or make superseded terms current again.
///
/// # Errors
///
/// As [`record_provider_terms`]. [`ChecklistError::Duplicate`] for a reused
/// submission with different terms.
pub async fn record_terms_submission(
    db: &mut PgConnection,
    terms: &ProviderTerms,
    owner: Uuid,
    submission: Uuid,
) -> Result<(), ChecklistError> {
    validate_checked_on(terms.checked_on, Timestamp::now())?;
    if !ProviderTerms::valid_url(&terms.url) {
        return Err(ChecklistError::InvalidUrl);
    }
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(ChecklistError::Database))?;
    let id = sqlx::query_scalar!(
        "INSERT INTO ai.provider_terms (terms_url, checked_on, inputs_not_used_for_training, \
           retention_days, flagged_retention_days, spend_limit_cents, expected_monthly_cents, \
           zero_retention_signed_on, submitted_by, submission_id) \
         VALUES ($1, $2::text::date, $3, $4, $5, $6, $7, $8::text::date, $9, $10) \
         ON CONFLICT (submitted_by, submission_id) DO NOTHING RETURNING id",
        terms.url,
        terms.checked_on.to_string(),
        terms.training_free,
        terms.retention_days,
        terms.flagged_retention_days,
        terms.spend_limit_cents,
        terms.expected_monthly_cents,
        terms.zero_retention_signed_on.map(|d| d.to_string()),
        owner,
        submission,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(ChecklistError::Database))?;
    let Some(id) = id else {
        return confirm_submission(&mut tx, terms, owner, submission).await;
    };
    let subject = Uuid::from_u64_pair(0, id.unsigned_abs());
    audited(&mut tx, (TERMS_ACTION, "ai.provider_terms", subject), owner).await?;
    tx.commit()
        .await
        .map_err(database_failure(ChecklistError::CommitUnknown))
}

/// A separate statement sees the winner after a concurrent insert. The
/// append-only record and its audit row committed together.
async fn confirm_submission(
    db: &mut PgConnection,
    terms: &ProviderTerms,
    owner: Uuid,
    submission: Uuid,
) -> Result<(), ChecklistError> {
    let same = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM ai.provider_terms
           WHERE submitted_by = $1 AND submission_id = $2
           AND terms_url = $3 AND checked_on = $4::text::date
           AND inputs_not_used_for_training = $5 AND retention_days = $6
           AND flagged_retention_days IS NOT DISTINCT FROM $7
           AND spend_limit_cents IS NOT DISTINCT FROM $8
           AND expected_monthly_cents IS NOT DISTINCT FROM $9
           AND zero_retention_signed_on IS NOT DISTINCT FROM $10::text::date) AS "same!""#,
        owner,
        submission,
        terms.url,
        terms.checked_on.to_string(),
        terms.training_free,
        terms.retention_days,
        terms.flagged_retention_days,
        terms.spend_limit_cents,
        terms.expected_monthly_cents,
        terms.zero_retention_signed_on.map(|d| d.to_string()),
    )
    .fetch_one(db)
    .await
    .map_err(database_failure(ChecklistError::Database))?;
    same.then_some(()).ok_or(ChecklistError::Duplicate)
}

/// Records `policy` for `owner` with one IDs-only audit row, in one transaction; a version name
/// already recorded changes nothing (AI-008, AI-018, SEC-006).
///
/// # Errors
///
/// [`ChecklistError::Duplicate`], [`ChecklistError::Database`] or [`ChecklistError::CommitUnknown`].
pub async fn record_policy_version(
    db: &mut PgConnection,
    policy: &PolicyVersion,
    owner: Uuid,
) -> Result<(), ChecklistError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(ChecklistError::Database))?;
    let added = sqlx::query_scalar!(
        "INSERT INTO ai.privacy_policy_version (version, effective_on, has_ai018_sentence) \
         VALUES ($1, $2::text::date, $3) ON CONFLICT (version) DO NOTHING RETURNING version",
        policy.version,
        policy.effective_on.to_string(),
        policy.has_ai018_sentence,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(database_failure(ChecklistError::Database))?;
    if added.is_none() {
        return Err(ChecklistError::Duplicate);
    }
    let what = (POLICY_ACTION, "ai.privacy_policy_version", Uuid::nil());
    audited(&mut tx, what, owner).await?;
    tx.commit()
        .await
        .map_err(database_failure(ChecklistError::CommitUnknown))
}

/// The owner's audit row: the action, subject kind and subject ID only (SEC-006).
async fn audited(
    tx: &mut PgConnection,
    (action, subject_kind, subject_id): (&'static str, &'static str, Uuid),
    owner: Uuid,
) -> Result<(), ChecklistError> {
    let entry = AuditEntry {
        actor: Actor::Owner(owner),
        action,
        subject_kind,
        subject_id,
        change: Change::Action,
    };
    audit(tx, &entry).await.map(drop).map_err(store)
}

/// AI-008: the evidence date may be today in Arizona or any earlier date.
fn validate_checked_on(checked_on: Date, now: Timestamp) -> Result<(), ChecklistError> {
    if checked_on > arizona_time(now).date() {
        return Err(ChecklistError::FutureCheckedOn);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ChecklistError, validate_checked_on};
    use jiff::{Timestamp, civil::Date};

    #[test]
    fn terms_date_rolls_over_at_arizona_midnight() {
        let day: Date = "2026-11-24".parse().expect("day");
        let before: Timestamp = "2026-11-24T06:59:59Z".parse().expect("instant");
        let midnight: Timestamp = "2026-11-24T07:00:00Z".parse().expect("instant");
        assert_eq!(
            validate_checked_on(day, before),
            Err(ChecklistError::FutureCheckedOn)
        );
        assert_eq!(validate_checked_on(day, midnight), Ok(()));
        let later = "2026-11-25T07:00:00Z".parse().expect("later");
        assert_eq!(validate_checked_on(day, later), Ok(()));
    }
}
