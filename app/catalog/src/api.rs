//! The public face of `laftly-catalog`: everything other crates may call (D-481).
//!
//! Load the reviewed catalog file, read a category with its job types, license rule and fee rule,
//! list the categories that are on, test the not-offered kinds, and switch a category as the owner
//! (LIC-001 to LIC-005, AI-017), and read the carrier-restricted word list `quotes` and `ai` screen
//! with (CARD-010, AI-021), and when each listed category was last switched on, [`trades_opened`]
//! (FEE-010, D-195, D-3779), and every stored category with its plural display name and the
//! not-offered names for the site, [`category_list`] (WEB-015, WEB-023, D-3879). No function takes a license class: classes come from the file
//! only.

use laftly_ops::api::Actor;
use sqlx::PgConnection;

use crate::{loader, markets, service};

pub use crate::category_list::{CategoryList, CategoryListing, category_list, category_list_from};
pub use crate::loader::{embedded, normalize, parse};
pub use crate::markets::{
    Centroid, MarketDef, MarketRefused, MarketTown, Markets, TownDef, is_zip, miles_between,
    parse_centroids, parse_markets,
};
pub use crate::models::{Catalog, CatalogError, Category, JobType};
pub use crate::photo_asks::photo_asks;
pub use crate::question_bank::{AskIf, Question, QuestionBank, QuestionSet};
pub use crate::restricted_words::{RESTRICTED_WORDS, restricted_match, same_phrase};
pub use crate::service::{category_names, trades_opened};

/// Parses the catalog file compiled into the build and stores it (LIC-001). Run it at start-up and
/// after the file changes; it is safe to run again and never changes an existing category's switch,
/// so a category the owner turned on or off keeps that state (LIC-002). It also writes the
/// markets, their towns and the ZCTA centroids, never a launch time (INT-048, T248).
///
/// # Errors
///
/// [`CatalogError::Invalid`] or [`CatalogError::Database`].
pub async fn load_embedded(db: &mut PgConnection) -> Result<(), CatalogError> {
    service::load(db, &loader::embedded()?).await?;
    markets::store(db, markets::embedded()?, markets::centroids()?).await
}

/// The reviewed markets file compiled into the build, checked (INT-048).
///
/// # Errors
///
/// [`CatalogError::Invalid`].
pub fn markets() -> Result<&'static Markets, CatalogError> {
    markets::embedded()
}

/// The service-area towns INT-022 checks, read from the markets file, each with its market and
/// state (INT-048, INT-022).
///
/// # Errors
///
/// [`CatalogError::Invalid`].
pub fn service_area_towns() -> Result<Vec<MarketTown>, CatalogError> {
    Ok(markets::embedded()?.towns())
}

/// The town a 5-digit ZIP belongs to, or none (INT-048, D-1521).
///
/// # Errors
///
/// [`CatalogError::Invalid`].
pub fn town_for_zip(zip: &str) -> Result<Option<MarketTown>, CatalogError> {
    Ok(markets::embedded()?.town_for_zip(zip))
}

/// A ZIP's location, its Census ZCTA centroid, or none for a ZIP the reviewed table lacks, such
/// as a PO-box-only or out-of-state ZIP (INT-048, BIZ-058). Never a street address or a geocoder.
///
/// # Errors
///
/// [`CatalogError::Invalid`].
pub fn zip_location(zip: &str) -> Result<Option<Centroid>, CatalogError> {
    Ok(markets::centroids()?.get(zip.trim()).copied())
}

/// The question bank compiled into the build, checked against the compiled-in catalog: every enabled
/// category has a set of 3 to 8 questions in both languages (LIC-040, TD-LIC-24). The compiled-in
/// files are parsed once and shared by every reader (L-1721).
///
/// # Errors
///
/// [`CatalogError::Invalid`].
pub fn question_bank() -> Result<QuestionBank, CatalogError> {
    crate::question_bank::cached_embedded_bank()
}

/// Parses question-bank text against a parsed catalog, refusing a malformed set (LIC-040).
///
/// # Errors
///
/// [`CatalogError::Invalid`].
pub fn parse_question_bank(text: &str, catalog: &Catalog) -> Result<QuestionBank, CatalogError> {
    crate::question_bank::parse_bank(text, catalog)
}

/// Stores an already parsed catalog (LIC-001); see [`load_embedded`].
///
/// # Errors
///
/// [`CatalogError::Database`].
pub async fn load(db: &mut PgConnection, catalog: &Catalog) -> Result<(), CatalogError> {
    service::load(db, catalog).await
}

/// The stored category with this code, or none (LIC-001). A category outside the K2b list is never
/// stored, so it reads as none.
///
/// # Errors
///
/// [`CatalogError::Database`].
pub async fn category(db: &mut PgConnection, code: &str) -> Result<Option<Category>, CatalogError> {
    service::category(db, code).await
}

/// True when the category exists and is switched on; anything else is off (LIC-003, AI-017).
///
/// # Errors
///
/// [`CatalogError::Database`].
pub async fn is_enabled(db: &mut PgConnection, code: &str) -> Result<bool, CatalogError> {
    Ok(service::category(db, code)
        .await?
        .is_some_and(|c| c.enabled))
}

/// The codes of the categories switched on, sorted (LIC-003).
///
/// # Errors
///
/// [`CatalogError::Database`].
pub async fn enabled_categories(db: &mut PgConnection) -> Result<Vec<String>, CatalogError> {
    service::enabled_codes(db).await
}

/// The categories switched on, sorted by code, each with its job type names, sorted; one statement
/// for all of them, as intake asks on every message the AI reads (LIC-003, AI-005, L-2565).
///
/// # Errors
///
/// [`CatalogError::Database`].
pub async fn enabled_job_types(
    db: &mut PgConnection,
) -> Result<Vec<(String, Vec<String>)>, CatalogError> {
    service::enabled_job_types(db).await
}

/// True when `name` is one of the kinds not offered at launch, so intake gives the not-offered
/// reply (LIC-004, TD-LIC-01).
///
/// # Errors
///
/// [`CatalogError::Database`].
pub async fn is_not_offered(db: &mut PgConnection, name: &str) -> Result<bool, CatalogError> {
    service::is_not_offered(db, name).await
}

/// Switches a category on or off and logs the change in the audit log in the same transaction
/// (LIC-002). Returns false, writing nothing, when nothing changed.
///
/// # Errors
///
/// [`CatalogError::OwnerOnly`] unless `actor` is the owner, [`CatalogError::UnknownCategory`],
/// [`CatalogError::NotOffered`] or [`CatalogError::LicenseUnresolved`] when switching on, or
/// [`CatalogError::Database`].
pub async fn set_category_enabled(
    db: &mut PgConnection,
    code: &str,
    on: bool,
    actor: Actor,
) -> Result<bool, CatalogError> {
    service::set_enabled(db, code, on, actor).await
}

/// LIC-002: return the selected codes still enabled, holding their switches until commit.
///
/// # Errors
/// [`CatalogError::Database`] on a failed read or lock.
pub async fn lock_enabled_categories(
    tx: &mut PgConnection,
    codes: &[String],
) -> Result<Vec<String>, CatalogError> {
    service::lock_enabled(tx, codes).await
}

/// LIC-001: whether any stored category of `codes` has a license kind in `kinds`, in one read (a
/// sign-up's trades against the ROC kinds).
///
/// # Errors
/// [`CatalogError::Database`].
pub async fn any_license_kind(
    db: &mut PgConnection,
    codes: &[String],
    kinds: &[&str],
) -> Result<bool, CatalogError> {
    service::any_license_kind(db, codes, kinds).await
}
