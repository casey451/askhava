//! Which functions of `privacy` open a sealed value (PRIV-003, PRIV-004, SEC-047; D-7623).
//!
//! PRIV-003 counts as a read only plaintext handed to a reader, so an in-crate comparison may open
//! a value with no audit row. That holds only while the list is known: this scan of
//! `app/privacy/src` fails on a new caller of any opener until it is listed here (audited) or
//! added to PRIV-003's exceptions by a decision. Proved on a planted source.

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
/// Open a value, write no row and hand no plaintext to any reader (PRIV-003, D-7623).
const NOT_READS: [(&str, &str); 4] = [
    ("conversation_email.rs", "keep"),
    ("scrub_context.rs", "stated_names"),
    ("update_email.rs", "replaces_shared_email"),
    ("update_email.rs", "replaces_update_address"),
];

/// The openers of an email, a stated name or a typed address.
const NAMED: [&str; 3] = ["open_email", "open_stated", "open_address"];
/// The openers beneath and beside them.
const INNER: [&str; 5] = [
    ".open(",
    "open_at(",
    "open_row(",
    "open_business(",
    "open_as_row(",
];
/// Every caller of [`INNER`]: the wrappers in `vault.rs`, and functions whose own read or rotation
/// writes the audit row.
const INNER_CALLERS: [(&str, &str); 14] = [
    ("business_contacts.rs", "open_one"),
    ("business_contacts.rs", "reseal"),
    ("photos.rs", "open_as_row"),
    ("photos.rs", "open_link"),
    ("photos.rs", "reseal_photo"),
    ("vault.rs", "open"),
    ("vault.rs", "open_address"),
    ("vault.rs", "open_business"),
    ("vault.rs", "open_email"),
    ("vault.rs", "open_stated"),
    ("vault/owner_totp.rs", "open_owner_totp"),
    ("vault/reads.rs", "open_row"),
    ("vault/reads.rs", "read_audited"),
    ("vault/rotation.rs", "rotate_batch"),
];

/// The name declared by a `fn` line, in any visibility.
fn declared(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    words.find(|w| *w == "fn")?;
    words.next()?.split(['(', '<']).next()
}

/// The functions of `src` that call one of `calls`; comment lines are skipped, and so is the
/// opener's own declaration, but not a call on another function's `fn` line.
fn openers(src: &str, calls: &[&str]) -> BTreeSet<String> {
    let (mut inside, mut found) = (String::new(), BTreeSet::new());
    for line in src.lines().filter(|l| !l.trim_start().starts_with("//")) {
        let mut rest = line;
        if let Some(name) = declared(line) {
            name.clone_into(&mut inside);
            rest = line.split_once(name).map_or("", |(_, after)| after);
        }
        if calls.iter().any(|call| rest.contains(call)) {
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

/// Every `(file, function)` of `privacy` that calls one of `calls`.
fn found(calls: &[&str]) -> BTreeSet<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/privacy/src");
    let mut found = BTreeSet::new();
    for path in sources(&root) {
        let file = path.strip_prefix(&root).expect("under root");
        let file = file.to_str().expect("utf-8").to_owned();
        let src = fs::read_to_string(&path).expect("source");
        found.extend(openers(&src, calls).into_iter().map(|f| (file.clone(), f)));
    }
    found
}

/// `list` in the shape [`found`] returns.
fn listed<'a>(list: impl Iterator<Item = &'a (&'a str, &'a str)>) -> BTreeSet<(String, String)> {
    list.map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
        .collect()
}

#[test]
fn priv_003_only_listed_functions_open_an_email_or_stated_name() {
    let want = listed(AUDITED.iter().chain(&NOT_READS));
    assert_eq!(found(&NAMED), want);
}

#[test]
fn priv_003_only_listed_functions_call_the_inner_openers() {
    assert_eq!(found(&INNER), listed(INNER_CALLERS.iter()));
}

#[test]
fn priv_004_the_openers_stay_inside_privacy() {
    let vault = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/privacy/src/vault.rs");
    let src = fs::read_to_string(vault).expect("source");
    for opener in NAMED {
        assert!(
            src.contains(&format!("    pub(crate) fn {opener}(")),
            "{opener}"
        );
    }
}

/// L-0393: the owner's authenticator secret is public to `portals`' sign-in alone; every other file
/// under `app/` that opens one fails here.
#[test]
fn only_the_owner_sign_in_opens_the_authenticator_secret() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let mut callers = BTreeSet::new();
    for module in fs::read_dir(&app).expect("app") {
        let src = module.expect("module").path().join("src");
        for path in sources(&src) {
            let text = fs::read_to_string(&path).expect("source");
            if !openers(&text, &["open_owner_totp("]).is_empty() {
                let file = path.strip_prefix(&app).expect("under app");
                callers.insert(file.to_str().expect("utf-8").to_owned());
            }
        }
    }
    let only = BTreeSet::from(["portals/src/owner_totp.rs".to_owned()]);
    assert_eq!(callers, only);
}

#[test]
fn a_planted_opener_is_found_and_a_comment_is_not() {
    let src = "pub async fn leak(v: &Vault) {\n    // v.open_email(a)\n    v\n        .open_stated(id, &s)\n}\nfn fine() {\n    // v.open_email(a)\n}\n";
    assert_eq!(openers(src, &NAMED), BTreeSet::from(["leak".to_owned()]));
    let one_line = "fn leak(v: &Vault) -> X { v.open_stated(a, b) }\n";
    assert_eq!(
        openers(one_line, &NAMED),
        BTreeSet::from(["leak".to_owned()])
    );
    let own = "pub(crate) fn open_stated(&self) -> X {\n    self.open_at(p)\n}\n";
    assert!(openers(own, &NAMED).is_empty());
    assert_eq!(
        openers(own, &INNER),
        BTreeSet::from(["open_stated".to_owned()])
    );
}
