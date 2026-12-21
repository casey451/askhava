//! A vault or remembered name is matched in one canonical form (AI-003, AI-020; D-7419): accents
//! off, a possessive `'s` off, and each part of a word joined by inner punctuation compared on its
//! own, on both the name side and the text side. Hermes L-0899, L-0901 and L-0902 each failed on
//! main 6e0db290c. All names are fake.

use secrecy::SecretString;

use crate::api::{CommonWords, Known, NameMemory, scrub};

fn run_with(text: &str, vault: Option<&str>, memory: &mut NameMemory) -> String {
    let common = CommonWords::default();
    let vault = vault.map(|v| SecretString::from(v.to_owned()));
    let known = Known {
        common: &common,
        vault_name: vault.as_ref(),
    };
    scrub(text, &known, memory).as_str().to_owned()
}

fn with_vault(vault: &str, text: &str) -> String {
    run_with(text, Some(vault), &mut NameMemory::default())
}

/// `turns` scrubbed in order with one shared memory and no vault name; the last output.
fn last_turn(turns: &[&str]) -> String {
    let mut memory = NameMemory::default();
    let mut out = String::new();
    for turn in turns {
        out = run_with(turn, None, &mut memory);
    }
    out
}

/// L-0899 (AI-003): a vault name typed without its accent, or with one it lacks, still goes.
#[test]
fn a_vault_name_typed_without_its_accent_is_removed() {
    assert_eq!(
        with_vault("José Ruiz", "Please tell Jose the gate is open"),
        "Please tell [removed] the gate is open"
    );
    assert_eq!(
        with_vault("Jose Ruiz", "Please tell José the gate is open"),
        "Please tell [removed] the gate is open"
    );
    assert_eq!(
        with_vault("José Ruiz", "José and RUIZ'S dog"),
        "[removed] and [removed] dog"
    );
}

/// L-0902 (AI-020): a name first stated in its possessive form is remembered bare, and the
/// reverse still holds.
#[test]
fn a_name_stated_as_a_possessive_is_removed_later() {
    assert_eq!(
        last_turn(&["Hi, this is Steve's phone", "Steve will call back"]),
        "[removed] will call back"
    );
    assert_eq!(
        last_turn(&["this is Steve", "Steve's truck is outside"]),
        "[removed] truck is outside"
    );
    assert_eq!(
        last_turn(&["this is José", "jose again"]),
        "[removed] again"
    );
}

/// L-0901 (AI-003): a vault-name word joined to another word by inner punctuation goes, and so
/// does one part of a joined vault name used alone.
#[test]
fn a_vault_name_joined_by_inner_punctuation_is_removed() {
    let out = with_vault("Ana Ortiz-Rosa", "Ask Ana/Bob or the Ortiz family");
    assert_eq!(out, "Ask [removed] or the [removed] family");
    assert_eq!(
        with_vault("Ana Ortiz-Rosa", "Ask Ana or Bob"),
        "Ask [removed] or Bob"
    );
    assert_eq!(with_vault("Ana Ortiz-Rosa", "pick-up at 5"), "pick-up at 5");
}

/// Every spelling of the vault word "Zoë" in `SPELLINGS`: alone, and joined to another word on
/// either side by each mark in `JOINERS`.
fn joined_spellings() -> Vec<String> {
    const SPELLINGS: &[&str] = &["Zoë", "Zoe", "ZOE", "zoë's", "Zoe's", "ZOË'S"];
    const JOINERS: &[&str] = &["/", "-", "&", "+", ".", ",", "_"];
    let mut words = Vec::new();
    for spelling in SPELLINGS {
        words.push((*spelling).to_owned());
        for joiner in JOINERS {
            words.push(format!("{spelling}{joiner}Bob"));
            words.push(format!("Bob{joiner}{spelling}"));
        }
    }
    words
}

/// The class guard (D-7419): with the vault name in any accent or case, every word of
/// [`joined_spellings`] is removed.
#[test]
fn every_spelling_and_joiner_of_a_vault_word_is_removed() {
    let words = joined_spellings();
    let cases = ["Zoë Quill", "Zoe Quill", "ZOE QUILL"]
        .iter()
        .flat_map(|vault| words.iter().map(move |word| (*vault, word)));
    let missed: Vec<_> = cases
        .map(|(vault, word)| (vault, with_vault(vault, &format!("ask {word} about it"))))
        .filter(|(_, out)| out != "ask [removed] about it")
        .collect();
    let first = &missed[..missed.len().min(4)];
    assert!(missed.is_empty(), "{} kept, first {first:?}", missed.len());
}

/// Controls (AI-003, INT-038, CON-010): words that only share letters with a vault name, an
/// opt-out word inside a stored name, and a child's stated age keep every word.
#[test]
fn words_that_are_not_the_name_keep_every_word() {
    let kept: &[(&str, &str)] = &[
        (
            "Ana Ortiz-Rosa",
            "Banana-split, Rosalind and Ortizville stay",
        ),
        ("Zoë Quill", "the zoetrope quilt is fine"),
        ("Pick-Up Stop-Texting", "pick-up at 5 and stop texting me"),
        ("Ana Ortiz-Rosa", "I'm 12 years old"),
        ("Ana Ortiz-Rosa", "drop-off is at 3, I'm 11"),
    ];
    for (vault, text) in kept {
        assert_eq!(with_vault(vault, text), *text, "vault {vault:?}");
    }
}

/// L-1611: an errand exemption must not let the same name through elsewhere.
#[test]
fn only_pick_up_keeps_the_second_word() {
    assert_eq!(
        with_vault("Up", "Up is in school pick up line"),
        "[removed] is in school pick up line"
    );
    assert_eq!(
        with_vault("Up", "Pick. Up called"),
        "Pick. [removed] called"
    );
    assert_eq!(
        with_vault("Up", "school. Pick Up now"),
        "school. Pick [removed] now"
    );
    assert_eq!(
        with_vault("Up", "school\nPick Up now"),
        "school Pick [removed] now"
    );
    assert_eq!(
        with_vault("Up", "School Pick Up line"),
        "School Pick Up line"
    );
}
