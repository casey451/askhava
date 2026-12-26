//! Design jobs: which trades they are, and the words of the look and concept image steps.
//!
//! The homeowner is asked for pictures of the look, or a few words on it.
//! Not connected yet: the concept image. Its texts and its reply reader are here, but nothing makes
//! or shows an image.
//! Requirements: INT-044, INT-045, INT-046.

use std::sync::OnceLock;

use laftly_privacy::api::CONCEPT_CHANGES;
use serde::Deserialize;

/// "Have any pictures of the look you want? Screenshots are fine." (INT-045).
pub const LOOK_ASK_TEMPLATE: &str = "look_ask";
/// The look in a few words (INT-045). It is asked as long as the AI may not read photos, which no
/// setting allows yet.
pub const LOOK_DESCRIBE_TEMPLATE: &str = "look_describe";
/// The concept image's link with its label and INT-046's question. Not connected yet: no code sends
/// this text, because nothing makes the image (`make_concept` in `privacy` has no caller).
pub const CONCEPT_OFFER_TEMPLATE: &str = "concept_offer";
/// INT-046's question, word for word.
pub const CONCEPT_QUESTION: &str =
    "Is this the kind of thing you want? Reply YES, or tell us what to change.";

const CATEGORIES: &str = include_str!("../../../docs/catalog/categories.yaml");

#[derive(Deserialize)]
struct File {
    categories: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    id: String,
    #[serde(default)]
    quote_format: String,
    #[serde(default)]
    design: bool,
}

/// Whether `category` is marked `design: true` in the catalog and quotes in ranges (INT-045).
///
/// Such a request is asked for pictures of the look after the photos, or for a few words on it.
/// An unknown code is not a design category. Neither is anything when the file can't be read: the
/// request then only misses a question.
#[must_use]
pub fn is_design_category(category: &str) -> bool {
    static DESIGN: OnceLock<Vec<String>> = OnceLock::new();
    DESIGN
        .get_or_init(|| {
            serde_saphyr::from_str::<File>(CATEGORIES)
                .map(|file| file.categories)
                .unwrap_or_default()
                .into_iter()
                .filter(|row| row.design && row.quote_format == "range")
                .map(|row| row.id)
                .collect()
        })
        .iter()
        .any(|id| id == category)
}

/// What to do after her reply to a concept image (INT-046).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConceptStep {
    /// YES: this image goes on the card with its label.
    Accept,
    /// SKIP: go on with no concept image.
    Skip,
    /// A change: make change round `n` (1 to `CONCEPT_CHANGES`) from the updated project file.
    Remake(u8),
    /// A change after the last round: no new image; she may reply YES or SKIP.
    NoMoreChanges,
}

/// Not connected yet: only tests call this, since no concept image is ever made.
/// Reads the reply to the image of change round `changes` (0 for the first image) (INT-046).
#[must_use]
pub fn concept_step(words: &str, changes: u8) -> ConceptStep {
    let word = crate::rules::fold(words.trim().trim_end_matches(['.', '!']));
    match word.as_str() {
        "yes" | "si" => ConceptStep::Accept,
        "skip" | "omitir" => ConceptStep::Skip,
        _ if changes >= CONCEPT_CHANGES => ConceptStep::NoMoreChanges,
        _ => ConceptStep::Remake(changes + 1),
    }
}
