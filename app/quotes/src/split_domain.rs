//! Whether a piece of a quote's text completes a domain split by white space (PICK-007; D-3019,
//! D-3021, D-7641).
//!
//! `intake`'s folded view asks [`joins`] at each run of white space, so "example\n.com",
//! "example.\ncom" and "example. com" read as the domain they are, while "Pump replaced. Net price
//! below" stays two sentences (L-2987).

use crate::gate::HOST_ENDINGS;

/// Domain endings that are also words a sentence starts with (D-3021).
pub(crate) const WORD_ENDINGS: [&str; 4] = ["net", "us", "co", "info"];
/// The word-like endings D-7641 added; after a full stop they need more proof, since "TV not
/// included" and "CA license" are everyday lines (L-2985).
pub(crate) const ADDED_WORD_ENDINGS: [&str; 7] = ["ai", "tv", "cc", "mx", "ca", "uk", "gov"];

/// PICK-007, D-3019, D-3021, D-7641: whether `piece` joins the end of `out` with no space: a piece
/// that is a lone "." or "." and a letter ("example\n.com"), or one that, with the letters after
/// the last dot of `out`'s last word, spells a domain ending ("example.\ncom", "example.c\nom").
///
/// Right after a full stop an ending that is also a word may start a sentence: one of
/// [`WORD_ENDINGS`] joins there only in lower case, over a line break (`broke`) or as the last
/// word of its sentence (`ends`), and one of [`ADDED_WORD_ENDINGS`] only as that last word or in
/// lower case over a line break (L-2987, L-2985). Only an ending of [`HOST_ENDINGS`] may
/// carry a path or follow a one-letter host. "Pump replaced.\nParts included" stays two words.
pub(crate) fn joins(out: &str, piece: &str, broke: bool, ends: bool) -> bool {
    let mut chars = piece.chars();
    if chars.next() == Some('.') && chars.next().is_none_or(char::is_alphabetic) {
        return true;
    }
    let last = out.rsplit([' ', '\n']).next().unwrap_or_default();
    let Some((host, tail)) = last.rsplit_once('.') else {
        return false;
    };
    let (core, path) = piece
        .split_once('/')
        .map_or((piece, false), |(core, _)| (core, true));
    let core = core.trim_end_matches(|c: char| !c.is_alphanumeric());
    let letters = |s: &str| s.chars().all(|c| c.is_ascii_alphabetic());
    if tail.len() > 2 || !letters(tail) || !letters(core) {
        return false;
    }
    let size = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count();
    let ending = format!("{tail}{core}").to_lowercase();
    let ending = ending.as_str();
    if HOST_ENDINGS.contains(&ending) {
        return size(host) >= 1;
    }
    let lower = !core.starts_with(char::is_uppercase);
    let after_stop = tail.is_empty();
    let joined = (WORD_ENDINGS.contains(&ending) && (!after_stop || lower || broke || ends))
        || (ADDED_WORD_ENDINGS.contains(&ending) && (!after_stop || ends || (broke && lower)));
    joined && !path && size(host.rsplit('.').next().unwrap_or_default()) >= 2
}
