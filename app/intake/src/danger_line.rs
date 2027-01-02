//! The tree-on-a-power-line matcher and its one fixed line (INT-002).
//!
//! A tree, branch, limb, palm or frond together with a power line, wire or cable gets "Stay away
//! from the line and anything touching it. Call 911 now.", only when the message is not already
//! on the 911 list: a downed or sparking line keeps the INT-004 text. It holds no request and
//! opens no emergency record. Nothing sends it yet: the business and homeowner paths call
//! [`danger_line`] and [`danger_line_body`]. The AI never sends it.
//! Requirements: INT-002.

use laftly_core::api::brand;
use laftly_messaging::api::Language;

use crate::emergency::{Check, NOT_POWER_LINE, check, strip_addresses};
use crate::rules::fold;

/// The template ID of the tree-on-a-line text (INT-002).
pub const DANGER_LINE_TEMPLATE: &str = "danger_line";
/// The tree-on-a-line text: template ID, English, draft Spanish; the brand's short name opens it.
const TEXT: (&str, &str, &str) = (
    DANGER_LINE_TEMPLATE,
    "Stay away from the line and anything touching it. Call 911 now.",
    "Aléjese del cable de luz y de lo que lo toque. Llame al 911 ahora.",
);
/// The tree words, whole and folded.
const TREE_WORDS: &[&str] = &[
    "tree", "trees", "branch", "branches", "limb", "limbs", "palm", "palms", "frond", "fronds",
];
/// The line words, whole and folded: one word or a run of words.
const LINE_WORDS: &[&str] = &[
    "power line",
    "power lines",
    "powerline",
    "powerlines",
    "electric line",
    "electric lines",
    "electrical wire",
    "electrical wires",
    "wire",
    "wires",
    "cable",
    "cables",
];
/// Cables that are no power line, removed with the 911 list's phone and internet lines.
const NOT_LINE: &[&str] = &[
    "cable tv",
    "cables tv",
    "tv cable",
    "tv cables",
    "internet cable",
    "internet cables",
    "phone cable",
    "phone cables",
    "telephone cable",
    "telephone cables",
    "fiber cable",
    "fiber cables",
];

/// Whether the message names a tree touching a power line and is not on the 911 list (INT-002):
/// a `TREE_WORDS` word and a `LINE_WORDS` word or phrase, whole words, after street addresses and
/// the phone, internet, fiber and TV lines and cables are taken out. "Palm Dr" is a street, never
/// a palm.
#[must_use]
pub fn danger_line(words: &str) -> bool {
    if check(words, false) != Check::Clear {
        return false;
    }
    let mut padded = format!(" {} ", fold(&strip_addresses(words)));
    for phrase in NOT_POWER_LINE.iter().chain(NOT_LINE) {
        let cut = format!(" {phrase} ");
        while padded.contains(&cut) {
            padded = padded.replace(&cut, " ");
        }
    }
    let has = |list: &[&str]| list.iter().any(|w| padded.contains(&format!(" {w} ")));
    has(TREE_WORDS) && has(LINE_WORDS)
}

/// INT-002, TXT-039: the whole tree-on-a-line text in `language` (Spanish only while Spanish
/// conversations are on), opening with the brand's short name.
#[must_use]
pub fn danger_line_body(language: Language, spanish_on: bool) -> String {
    let (_, english, spanish) = TEXT;
    if language == Language::Es && spanish_on {
        format!("{}: {spanish}", brand().es().short_name())
    } else {
        format!("{}: {english}", brand().short_name())
    }
}
