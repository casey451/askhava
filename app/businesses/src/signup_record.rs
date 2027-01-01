//! Reads a business's own public record during sign-up.
//!
//! [`signup_record`] takes no number from the request. A state-licensed business is read under the
//! number bound when its license matched; a city-listed or pest business under the number its
//! stored names match. That stops one business from reading another's record.
//! It returns the name check, the contacts a code may go to ([`RecordContacts`]) and the masked
//! contact. Nothing from the record is stored or logged.
//! Requirements: BIZ-002, BIZ-016, LIC-008, LIC-010, LIC-011, LIC-048, PRIV-016.

use laftly_adapters::api::LicenseRecords;
use laftly_catalog::api::any_license_kind;
use laftly_licensing::api::{
    ImportError, OwnRecord, RecordList, RecordRead, bound_roc_number, check_license,
    city_match_number, names_agree, normalise_license_number, read_own_record,
    read_own_record_pooled,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection as _, PgConnection, PgPool};

use crate::identity::{Flag, RecordContacts, Step, next_step};
use crate::links::{BusinessNames, business_names};
use crate::models::{self, BusinessesError};
use crate::signup::{MaskedContact, RecordSeen};

/// The catalog license kinds read on the ROC record (LIC-006).
const ROC_KINDS: [&str; 2] = ["roc", "roc_and_state_agency"];

/// A record that was read with at least one usable contact (BIZ-002, BIZ-016). No `Debug`: it
/// holds the record's contacts (PRIV-016).
pub struct RecordFound {
    flag: Option<Flag>,
    contacts: RecordContacts,
    address: Option<SecretString>,
    masked: Option<MaskedContact>,
}

impl RecordFound {
    /// BIZ-016: `Some(Flag::NameMismatch)` for an ROC business whose stored names agree with
    /// neither record name, or that stored no name; none for a city-list business (LIC-011 is
    /// its name match).
    #[must_use]
    pub const fn flag(&self) -> Option<Flag> {
        self.flag
    }

    /// BIZ-002: the record contacts for the identity chain.
    #[must_use]
    pub const fn contacts(&self) -> &RecordContacts {
        &self.contacts
    }

    /// BIZ-026: the record contacts with the full record address.
    #[must_use]
    pub fn seen(&self) -> RecordSeen<'_> {
        RecordSeen {
            contacts: &self.contacts,
            address: self.address.as_ref(),
        }
    }

    /// BIZ-026: the masked contact for the step reached (the stored step, else the first step the
    /// record can take), or the masked landline before any step when the record phone is
    /// one.
    #[must_use]
    pub const fn masked(&self) -> Option<&MaskedContact> {
        self.masked.as_ref()
    }
}

/// What one sign-up record read gave (BIZ-002, BIZ-016, LIC-008).
pub enum SignupRecord {
    /// The record, with at least one usable contact.
    Read(RecordFound),
    /// No record, no single matching city number, or no usable contact: `no_record_contact`.
    NoContact,
    /// The read failed or misread; nothing changes and the business tries again (LIC-008).
    Unreadable,
    /// An ROC business with no number bound by a license check yet: none was typed, or no ROC list
    /// has been imported ([`bind_typed_roc`]).
    Unbound,
}

impl SignupRecord {
    /// BIZ-016: the flag this read sends the sign-up to review with, if any.
    #[must_use]
    pub const fn flag(&self) -> Option<Flag> {
        match self {
            Self::Read(found) => found.flag,
            Self::NoContact => Some(Flag::NoRecordContact),
            Self::Unreadable | Self::Unbound => None,
        }
    }
}

/// BIZ-002, BIZ-016, LIC-008, LIC-010, LIC-011, LIC-048: one read of `business`'s own
/// record through `source`, under the ROC number bound at the license match (an ROC business:
/// one whose sign-up trades include a category licensed by an ROC class) or the city number its
/// stored names match; see [`SignupRecord`].
///
/// # Errors
///
/// [`BusinessesError::UnknownBusiness`] with no sign-up row; [`BusinessesError::Database`].
pub async fn signup_record(
    conn: &mut PgConnection,
    source: &impl LicenseRecords,
    business: Uuid,
) -> Result<SignupRecord, BusinessesError> {
    let target = record_target(conn, business).await?;
    let Some(number) = target.number.as_deref() else {
        return Ok(target.no_number());
    };
    let read = read_own_record(conn, source, target.list, number)
        .await
        .map_err(db)?;
    match read {
        RecordRead::Found(record) => target.complete(conn, &record).await,
        RecordRead::NotFound => Ok(SignupRecord::NoContact),
        RecordRead::Unreadable => Ok(SignupRecord::Unreadable),
    }
}

/// As [`signup_record`], with no checkout of `pool` held during the provider call. A
/// sign-up whose names or number changed meanwhile is [`SignupRecord::Unreadable`]: nothing
/// changes and the business tries again (LIC-008).
///
/// # Errors
///
/// As [`signup_record`]; a connection that cannot be taken is [`BusinessesError::Database`].
pub async fn signup_record_pooled(
    pool: &PgPool,
    source: &impl LicenseRecords,
    business: Uuid,
) -> Result<SignupRecord, BusinessesError> {
    let take = || async {
        pool.acquire()
            .await
            .map_err(laftly_core::api::database_failure(
                BusinessesError::Database,
            ))
    };
    let target = record_target(&mut *take().await?, business).await?;
    let Some(number) = target.number.as_deref() else {
        return Ok(target.no_number());
    };
    let read = read_own_record_pooled(pool, source, target.list, number).await;
    let record = match read.map_err(db)? {
        RecordRead::Found(record) => record,
        RecordRead::NotFound => return Ok(SignupRecord::NoContact),
        RecordRead::Unreadable => return Ok(SignupRecord::Unreadable),
    };
    let mut conn = take().await?;
    if target != record_target(&mut conn, business).await? {
        return Ok(SignupRecord::Unreadable);
    }
    target.complete(&mut conn, &record).await
}

/// Only the stored binding may select a record. Keep the names and number in memory.
#[derive(PartialEq, Eq)]
pub(crate) struct RecordTarget {
    business: Uuid,
    names: Option<BusinessNames>,
    list: RecordList,
    number: Option<String>,
}

pub(crate) async fn record_target(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<RecordTarget, BusinessesError> {
    // A license check can exist for a business with no sign-up.
    let trades = sqlx::query_scalar!(
        "SELECT trades FROM businesses.signup WHERE business_id = $1",
        business,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(laftly_core::api::database_failure(
        BusinessesError::Database,
    ))?
    .ok_or(BusinessesError::UnknownBusiness)?;
    let names = business_names(conn, business).await?;
    let bound = bound_roc_number(conn, business).await.map_err(db)?;
    let (list, number) = if bound.is_some() || is_roc_business(conn, &trades).await? {
        (RecordList::Roc, bound)
    } else {
        (RecordList::City, city_number(conn, names.as_ref()).await?)
    };
    Ok(RecordTarget {
        business,
        names,
        list,
        number,
    })
}

impl RecordTarget {
    /// What a sign-up with no number to read under gives (BIZ-002, LIC-011).
    const fn no_number(&self) -> SignupRecord {
        match self.list {
            RecordList::Roc => SignupRecord::Unbound,
            RecordList::City => SignupRecord::NoContact,
        }
    }

    /// No checkout during the provider call. A worker skips missing
    /// or unreadable records until the next list.
    pub(crate) async fn lookup(
        &self,
        pool: &PgPool,
        source: &impl LicenseRecords,
    ) -> Result<Option<OwnRecord>, BusinessesError> {
        let Some(number) = self.number.as_deref() else {
            return Ok(None);
        };
        let read = read_own_record_pooled(pool, source, self.list, number)
            .await
            .map_err(db)?;
        Ok(match read {
            RecordRead::Found(record) => Some(record),
            RecordRead::NotFound | RecordRead::Unreadable => None,
        })
    }

    pub(crate) async fn complete(
        self,
        conn: &mut PgConnection,
        record: &OwnRecord,
    ) -> Result<SignupRecord, BusinessesError> {
        let mismatch =
            self.list == RecordList::Roc && !stored_names_agree(record, self.names.as_ref());
        found(
            conn,
            self.business,
            record,
            mismatch.then_some(Flag::NameMismatch),
        )
        .await
    }
}

/// LIC-006: whether a sign-up in `trades` is read under an ROC number, so the form must
/// have one.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn needs_roc_number(pool: &PgPool, trades: &[String]) -> Result<bool, BusinessesError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(laftly_core::api::database_failure(
            BusinessesError::Database,
        ))?;
    is_roc_business(&mut conn, trades).await
}

/// LIC-007: keeps `number` with `business`'s sign-up, unbound, for
/// [`bind_typed_roc`]; the caller found no ROC list to check it against.
///
/// # Errors
///
/// [`BusinessesError::Database`], also for a number over 64 characters.
pub async fn keep_typed_roc(
    conn: &mut PgConnection,
    business: Uuid,
    number: &str,
) -> Result<(), BusinessesError> {
    let q = sqlx::query!(
        "UPDATE businesses.signup SET typed_roc_number = $2 WHERE business_id = $1",
        business,
        normalise_license_number(number)
    );
    q.execute(conn)
        .await
        .map(drop)
        .map_err(laftly_core::api::database_failure(
            BusinessesError::Database,
        ))
}

/// LIC-007, BIZ-016: binds the number [`keep_typed_roc`] kept, by the
/// license check the form would have run, once an ROC list exists; before that it changes nothing.
/// Only while no match or identity step rests on another record. The caller must first prove the
/// browser made `business`'s sign-up (SEC-019). Two calls at once record one check.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn bind_typed_roc(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<(), BusinessesError> {
    let mut tx = conn
        .begin()
        .await
        .map_err(laftly_core::api::database_failure(
            BusinessesError::Database,
        ))?;
    let typed = sqlx::query_scalar!(
        "SELECT typed_roc_number AS \"number!\" FROM businesses.signup WHERE business_id = $1 \
         AND typed_roc_number IS NOT NULL AND identity_step IS NULL AND NOT match_passed \
         FOR UPDATE",
        business
    );
    let Some(number) =
        typed
            .fetch_optional(&mut *tx)
            .await
            .map_err(laftly_core::api::database_failure(
                BusinessesError::Database,
            ))?
    else {
        return Ok(());
    };
    match check_license(&mut tx, business, &number).await {
        Ok(_) => {}
        Err(ImportError::NoList) => return Ok(()),
        Err(error) => return Err(db(error)),
    }
    let bound = sqlx::query!(
        "UPDATE businesses.signup SET typed_roc_number = NULL WHERE business_id = $1",
        business
    );
    bound
        .execute(&mut *tx)
        .await
        .map_err(laftly_core::api::database_failure(
            BusinessesError::Database,
        ))?;
    tx.commit()
        .await
        .map_err(laftly_core::api::database_failure(
            BusinessesError::Database,
        ))
}

/// BIZ-016: the ROC number `business` signed up with: the bound one, or the one kept until
/// a list exists.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn signup_roc_number(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<Option<String>, BusinessesError> {
    let bound = bound_roc_number(conn, business).await.map_err(db)?;
    if bound.is_some() {
        return Ok(bound);
    }
    let typed = sqlx::query_scalar!(
        "SELECT typed_roc_number FROM businesses.signup WHERE business_id = $1",
        business
    );
    let typed = typed
        .fetch_optional(conn)
        .await
        .map_err(laftly_core::api::database_failure(
            BusinessesError::Database,
        ))?;
    Ok(typed.flatten())
}

fn db<E>(_: E) -> BusinessesError {
    BusinessesError::Database
}

/// Whether any category the business chose at sign-up is licensed by an ROC class.
async fn is_roc_business(
    conn: &mut PgConnection,
    trades: &[String],
) -> Result<bool, BusinessesError> {
    any_license_kind(conn, trades, &ROC_KINDS).await.map_err(db)
}

/// LIC-011, LIC-048: the city number the stored names and entered number match, if any.
async fn city_number(
    conn: &mut PgConnection,
    names: Option<&BusinessNames>,
) -> Result<Option<String>, BusinessesError> {
    let Some(names) = names else {
        return Ok(None);
    };
    let given = (names.business_name.as_str(), names.trade_name.as_deref());
    let entered = names.city_license_number.as_deref();
    city_match_number(conn, given, entered).await.map_err(db)
}

/// BIZ-016: whether the stored names agree with the record's; no stored name never agrees.
fn stored_names_agree(record: &OwnRecord, names: Option<&BusinessNames>) -> bool {
    names.is_some_and(|n| names_agree(record, &n.business_name, n.trade_name.as_deref()))
}

/// BIZ-002, BIZ-026: the read record as contacts, address and masked contact, or `NoContact`.
async fn found(
    conn: &mut PgConnection,
    business: Uuid,
    record: &OwnRecord,
    flag: Option<Flag>,
) -> Result<SignupRecord, BusinessesError> {
    let address = record.mailing_address();
    let contacts = RecordContacts {
        texting_phone: record.texting_phone().cloned(),
        email: record.email().cloned(),
        has_address: address.is_some(),
    };
    let stored = models::signup_state(conn, business).await?.step;
    let stored = [Step::Text, Step::Email, Step::Letter]
        .into_iter()
        .find(|s| stored.as_deref() == Some(s.code()));
    let Some(first) = next_step(&contacts, None) else {
        return Ok(SignupRecord::NoContact);
    };
    let step = stored.unwrap_or(first);
    let place = (record.town(), record.zip());
    let masked = match (stored, record.landline()) {
        (None, Some(landline)) => Some(MaskedContact::phone(landline, true)),
        _ => MaskedContact::for_step(&contacts, step, place),
    };
    Ok(SignupRecord::Read(RecordFound {
        flag,
        contacts,
        address,
        masked,
    }))
}
