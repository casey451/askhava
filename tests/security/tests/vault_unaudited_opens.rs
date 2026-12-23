//! Which functions of `privacy` open a sealed email or stated name (PRIV-003, PRIV-004, SEC-047; D-7623).
//!
//! PRIV-003 counts as a read only plaintext handed to a reader, so an in-crate comparison may open
//! a value with no audit row. That holds only while the list is known: this scan of
//! `app/privacy/src` fails on a new caller of `open_email` or `open_stated` until it is listed here
//! (audited) or added to PRIV-003's exceptions by a decision. Proved on a planted source.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Open a value and write its audit row: the two address readers and the key rotation.
const AUDITED: [(&str, &str); 4] = [
    ("conversation_email.rs", "open"),
    ("update_email.rs", "read_update_address"),
    ("vault/rotation.rs", "rotate_one_stated"),
    ("vault/rotation.rs", "reseal_email"),
];
/// Open a value, write no row and return no plaintext to any reader (PRIV-003, D-7623).
const NOT_READS: [(&str, &str); 4] = [
    ("conversation_email.rs", "keep"),
    ("scrub_context.rs", "stated_names"),
    ("update_email.rs", "replaces_shared_email"),
    ("update_email.rs", "replaces_update_address"),
];

/// The name declared by a `fn` line, in any visibility.
fn declared(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    words.find(|w| *w == "fn")?;
    words.next()?.split(['(', '<']).next()
}

/// The functions of `src` that call `open_email` or `open_stated`; comment lines are skipped.
fn openers(src: &str) -> BTreeSet<String> {
    let (mut inside, mut found) = (String::new(), BTreeSet::new());
    for line in src.lines().filter(|l| !l.trim_start().starts_with("//")) {
        if let Some(name) = declared(line) {
            name.clone_into(&mut inside);
        } else if line.contains("open_email") || line.contains("open_stated") {
            found.insert(inside.clone());
        }
    }
    found
}

/// Every Rust file under `dir`, the in-crate tests left out.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).expect("readable folder") {
        let path = entry.expect("entry").path();
        if path.is_dir() && !path.ends_with("tests") {
            files.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    files
}

#[test]
fn priv_003_only_listed_functions_open_an_email_or_stated_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/privacy/src");
    let mut found = BTreeSet::new();
    for path in sources(&root) {
        let file = path.strip_prefix(&root).expect("under root");
        let file = file.to_str().expect("utf-8").to_owned();
        let src = fs::read_to_string(&path).expect("source");
        found.extend(openers(&src).into_iter().map(|f| (file.clone(), f)));
    }
    let listed: BTreeSet<_> = (AUDITED.iter().chain(&NOT_READS))
        .map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
        .collect();
    assert_eq!(found, listed);
}

#[test]
fn priv_004_the_two_openers_stay_inside_privacy() {
    let vault = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/privacy/src/vault.rs");
    let src = fs::read_to_string(vault).expect("source");
    for opener in ["open_email", "open_stated"] {
        assert!(
            src.contains(&format!("    pub(crate) fn {opener}(")),
            "{opener}"
        );
    }
}

#[test]
fn a_planted_opener_is_found_and_a_comment_is_not() {
    let src = "pub async fn leak(v: &Vault) {\n    // v.open_email(a)\n    v\n        .open_stated(id, &s)\n}\nfn fine() {\n    // v.open_email(a)\n}\n";
    assert_eq!(openers(src), BTreeSet::from(["leak".to_owned()]));
}
