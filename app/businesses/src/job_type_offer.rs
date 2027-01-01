//! Loads the job types a business can choose at signup and in its portal.
//!
//! Only the shipped catalog and class map are cached. Read names and license coverage for
//! this business on each request. Both save paths recheck eligibility under the business lock.
//! Requirements: BIZ-004, BIZ-049, BIZ-050, LIC-006, LIC-011, LIC-043.

use jiff::Timestamp;
use laftly_licensing::api::CityRecord;
use laftly_ops::api::Actor;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::capability::{
    CapabilityAnswers, CapabilitySaved, TradeOffer, offer_for, save_capability, save_job_types,
};
use crate::holding::Known;
use crate::license_reapply::shipped;
use crate::links::business_names;
use crate::models::BusinessesError;
use crate::rules::JobTypeChoice;
use crate::status::AccountStatus;

/// Missing names mean a pending city match. A failed read must stop the operation.
async fn city_record(
    db: &mut PgConnection,
    business: Uuid,
) -> Result<Option<CityRecord>, BusinessesError> {
    Ok(business_names(db, business).await?.map(|n| CityRecord {
        business_name: n.business_name,
        trade_name: n.trade_name,
        owner_name: None,
        license_number: n.city_license_number,
    }))
}

fn known(city: Option<&CityRecord>) -> Known<'_> {
    Known {
        roc_license: None,
        city_names: city,
    }
}

/// A checklist tied to the business and city match used to read it.
pub struct JobTypeOffer {
    /// Covered choices before applying the business's recurring preference.
    pub trades: Vec<TradeOffer>,
    business: Uuid,
    city: Option<CityRecord>,
}

impl JobTypeOffer {
    /// Load this business's current checklist using the same catalog as license rechecks.
    ///
    /// # Errors
    /// Returns the underlying catalog, license or database error.
    pub async fn load(db: &mut PgConnection, business: Uuid) -> Result<Self, BusinessesError> {
        let city = city_record(db, business).await?;
        let trades = offer_for(db, business, known(city.as_ref()), shipped()?).await?;
        Ok(Self {
            trades,
            business,
            city,
        })
    }

    /// Save the owner's signup answers against the business used to render the checklist.
    ///
    /// # Errors
    /// Returns the capability validation or storage error, including a changed offer.
    pub async fn save_signup(
        &self,
        db: &mut PgConnection,
        answers: &CapabilityAnswers,
        now: Timestamp,
    ) -> Result<CapabilitySaved, BusinessesError> {
        save_capability(
            db,
            self.business,
            known(self.city.as_ref()),
            answers,
            (Actor::Business(self.business), now),
        )
        .await
    }
}

/// Refresh the portal's city match before validating and saving the submitted choices.
///
/// # Errors
/// Returns the underlying eligibility or storage error. An uncovered choice saves nothing.
pub async fn save_current_job_types(
    db: &mut PgConnection,
    business: Uuid,
    ticks: &[JobTypeChoice],
    now: Timestamp,
) -> Result<AccountStatus, BusinessesError> {
    let city = city_record(db, business).await?;
    save_job_types(
        db,
        business,
        known(city.as_ref()),
        shipped()?,
        ticks,
        (Actor::Business(business), now),
    )
    .await
}
