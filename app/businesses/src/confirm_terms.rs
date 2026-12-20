//! The Confirm page's business-terms record (TERMS-033, TD-TERMS-11; T232, D-493, D-3055).
//!
//! A business accepts the business terms twice over its life: at sign-up
//! (`signup::accept_terms`, channel `business_signup`) and on every Confirm press (here, channel
//! `confirm_page`). [`record_confirm_terms`] stores one append-only row in
//! `businesses.terms_acceptance` with the pick's ID, the confirming person, the version, the
//! SHA256 of the exact published text, the language and the assent line the page shows
//! ([`confirm_assent_line`]), in the caller's transaction (T261 calls it in the press's). The
//! unique index on `pick_id` (migration 0159) makes a second press for the same pick, after a
//! decline or a repeat, store nothing; a page load never calls it, so it stores nothing.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::{BusinessesError, db};

/// The document code of the business terms (TERMS-033).
pub const BUSINESS_TERMS_DOCUMENT: &str = "business_terms";

/// The business terms as the Confirm page showed them (TERMS-033).
#[derive(Debug, Clone, Copy)]
pub struct ConfirmTerms<'a, V = i32> {
    /// The business terms version the page names.
    pub version: V,
    /// The exact published text of that version, stored as its SHA256 digest.
    pub published_text: &'a str,
    /// `en` or `es`: the language the page was shown in.
    pub language: &'a str,
}

/// TERMS-033: the assent line the Confirm page shows beside the terms link, word for word.
#[must_use]
pub fn confirm_assent_line(version: impl std::fmt::Display) -> String {
    format!("You're agreeing to business terms version {version}.")
}

/// TERMS-033, TD-TERMS-11, D-493: stores `person`'s acceptance of `terms` for `pick` of
/// `business`, channel `confirm_page`, at `now`, on `conn` (the caller's transaction). True when
/// a row was stored; false when this pick already has one (a second press stores nothing).
///
/// # Errors
/// [`BusinessesError::Database`] (also for a value the table's checks refuse).
pub async fn record_confirm_terms(
    conn: &mut PgConnection,
    (business, person): (Uuid, Uuid),
    pick: Uuid,
    terms: ConfirmTerms<'_, impl std::fmt::Display>,
    now: Timestamp,
) -> Result<bool, BusinessesError> {
    let sha: String = Sha256::digest(terms.published_text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let stored = sqlx::query!(
        "INSERT INTO businesses.terms_acceptance (business_id, person_id, document, version, \
         text_sha256, language, channel, assent_line, accepted_at, pick_id) \
         VALUES ($1, $2, $3, $4, $5, $6, 'confirm_page', $7, $8, $9) \
         ON CONFLICT (pick_id) WHERE pick_id IS NOT NULL DO NOTHING",
        business,
        person,
        BUSINESS_TERMS_DOCUMENT,
        terms.version.to_string(),
        sha,
        terms.language,
        confirm_assent_line(terms.version),
        now.to_sqlx() as _,
        pick,
    )
    .execute(conn)
    .await;
    Ok(db(stored)?.rows_affected() == 1)
}

/// TERMS-033, TERMS-034: the English source served at `/terms#business-terms`.
const BUSINESS_TEXT: &str = include_str!("../../../docs/legal/business-terms.md");
const PUBLICATIONS: &str = include_str!("../../../docs/legal/published/versions.json");

impl ConfirmTerms<'static, &'static str> {
    /// TERMS-033: resolve the document version independently of the card authorization.
    /// Only a local stand-in preview before the first publication may use the draft.
    #[must_use]
    pub fn served(
        environment: askhava_core::api::Environment,
        mode: askhava_adapters::api::AdapterMode,
    ) -> Option<Self> {
        resolve(
            BUSINESS_TEXT,
            PUBLICATIONS,
            allows_preview(environment, mode),
        )
    }

    /// TERMS-033: bind the submitted form to the full document linked on the served page.
    #[must_use]
    pub fn digest(&self) -> String {
        askhava_core::api::sha256_hex(self.published_text)
    }
}

/// TERMS-034: the published entry must match the linked version and bytes, including
/// line endings. Historical entries stay in the archive but cannot stand in for this one.
fn resolve<'a>(text: &'a str, archive: &str, preview: bool) -> Option<ConfirmTerms<'a, &'a str>> {
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("Version "))?;
    let version = line.split_whitespace().next()?;
    let records: Vec<serde_json::Value> = serde_json::from_str(archive).ok()?;
    let mut business = records
        .iter()
        .filter(|row| row["document"] == "business-terms")
        .peekable();
    if preview && business.peek().is_none() && line.contains("(draft") {
        return Some(ConfirmTerms {
            version,
            published_text: text,
            language: "en",
        });
    }
    let mut matching = business.filter(|row| row["version"] == version);
    let row = matching.next()?;
    if matching.next().is_some()
        || row["text"] != text
        || row["sha256"] != askhava_core::api::sha256_hex(text)
    {
        return None;
    }
    Some(ConfirmTerms {
        version,
        published_text: text,
        language: "en",
    })
}

#[test]
fn confirm_requires_the_exact_registered_version() {
    let text = "Version 1.2\nBusiness terms\n";
    let entry = serde_json::json!({
        "document": "business-terms", "version": "1.2", "text": text,
        "sha256": askhava_core::api::sha256_hex(text)
    });
    let registry = serde_json::json!([entry]).to_string();
    let terms = resolve(text, &registry, false).expect("published version");
    assert_eq!(
        (terms.version, terms.published_text, terms.language),
        ("1.2", text, "en")
    );
    assert!(resolve(text, "[]", false).is_none());
    assert!(resolve("Version 1.2\nOther", &registry, false).is_none());
    assert!(resolve("Version 1.3\nOther", &registry, false).is_none());
    assert!(resolve("Version 0.1 (draft)", &registry, true).is_none());
    assert!(resolve("Version 0.1 (draft)", "[]", false).is_none());
    let mut wrong = entry.clone();
    wrong["sha256"] = "different".into();
    assert!(resolve(text, &serde_json::json!([wrong]).to_string(), false).is_none());
    assert!(resolve(text, &serde_json::json!([entry, entry]).to_string(), false).is_none());
}

/// TERMS-034: pre-publication previews are local to dev or CI stand-ins.
fn allows_preview(
    environment: askhava_core::api::Environment,
    mode: askhava_adapters::api::AdapterMode,
) -> bool {
    use askhava_core::api::Environment;
    matches!(environment, Environment::Dev | Environment::Ci)
        && mode == askhava_adapters::api::AdapterMode::StandIn
}

#[test]
fn only_local_stand_ins_preview_the_draft() {
    use askhava_adapters::api::AdapterMode::{Live, Sandbox, StandIn};
    use askhava_core::api::Environment;
    for env in [
        Environment::Dev,
        Environment::Ci,
        Environment::Test,
        Environment::Live,
    ] {
        assert!(!allows_preview(env, Live));
        assert!(!allows_preview(env, Sandbox));
        assert_eq!(
            allows_preview(env, StandIn),
            matches!(env, Environment::Dev | Environment::Ci)
        );
    }
}
