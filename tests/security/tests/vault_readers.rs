//! T880; TD-PRIV-01, TD-SEC-25; D-5996: additional regression vectors; fake data only.
//!
//! Only the readers of `docs/architecture.md` section 8 name the vault's plaintext reads (TD-PRIV-01, TD-SEC-25; PRIV-004, SEC-046).
//!
//! Scans every Rust file under `app/` (comments and string literals removed) for the `privacy::api`
//! plaintext read functions and fails when one is named outside the crates D-093 lets read:
//! `read_contact` by `messaging` and `calls`, `read_for_release` by `picks` (with a `ReleaseProof`,
//! SEC-030), `read_for_pick_code` by `picks` alone (the page pick's code, TD-PICK-46, D-1516),
//! `read_released` by `picks` alone (the business portal's released view, TD-PICK-48, D-1739),
//! `read_own_contact` and `read_for_owner` by `portals` (with a session proof, SEC-046),
//! `read_conversation_for_pick_code` by `picks`, `read_own_conversation_email` by `portals` and
//! `read_conversation_for_send` by `messaging` (the conversation-address reads, D-6452, D-6778), and no
//! business-realm file of `portals` (its path or a session type naming `business`) naming any of
//! them. `quotes` names none: it reads card photos only (PRIV-004). The compile-fail proof that business code cannot build a session proof
//! is T223's trybuild case; a homeowner session reading only its own record is the in-crate test
//! in `app/privacy/src/api.rs`. Each rule is proved on a planted source.

use std::fs;
use std::path::{Path, PathBuf};

/// Each read function and the crates that may name it besides `privacy` (D-093, D-491).
const READERS: [(&str, &[&str]); 9] = [
    ("read_contact", &["messaging", "calls"]),
    ("read_for_release", &["picks"]),
    ("read_for_pick_code", &["picks"]),
    ("read_released", &["picks"]),
    ("read_own_contact", &["portals"]),
    ("read_for_owner", &["portals"]),
    ("read_conversation_for_pick_code", &["picks"]),
    ("read_own_conversation_email", &["portals"]),
    ("read_conversation_for_send", &["messaging"]),
];

/// The one file outside a reader's crates that may name it, a test of the key rotation that shows
/// her address still opens under the new key (L-3274).
const NAMED_IN: (&str, &str) = (
    "app/server/tests/rotate_keys_command.rs",
    "read_conversation_for_send",
);

/// `src` with comments (`//` and nested `/* */`) dropped and the bodies of string literals (plain,
/// byte, C and raw `r#"…"#`) and character literals blanked, so a mention in prose or data never
/// counts and a `'"'` never opens a string (D-753).
fn code_only(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < chars.len() {
        let skip = match (chars[i], chars.get(i + 1)) {
            ('/', Some('/')) => line_comment(&chars, i),
            ('/', Some('*')) => block_comment(&chars, i),
            ('"', _) => quoted(&chars, i, '"'),
            ('r', Some('"' | '#')) if raw_prefix(&chars, i) => raw_string(&chars, i),
            ('\'', _) => char_literal(&chars, i),
            _ => None,
        };
        match skip {
            Some(end) => {
                out.push(' ');
                i = end;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

fn ident_before(chars: &[char], at: usize) -> bool {
    at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_')
}

/// Whether the `r` at `at` opens a raw string: alone, or after a lone `b` or `c` prefix.
fn raw_prefix(chars: &[char], at: usize) -> bool {
    !ident_before(chars, at) || (matches!(chars[at - 1], 'b' | 'c') && !ident_before(chars, at - 1))
}

/// The end of the `//` comment at `at` (its newline is kept).
fn line_comment(chars: &[char], at: usize) -> Option<usize> {
    Some(
        (at..chars.len())
            .find(|&j| chars[j] == '\n')
            .unwrap_or(chars.len()),
    )
}

/// The end of the block comment at `at`, nesting as Rust does.
fn block_comment(chars: &[char], at: usize) -> Option<usize> {
    let (mut depth, mut j) = (0_usize, at);
    while j + 1 < chars.len() {
        match (chars[j], chars[j + 1]) {
            ('/', '*') => (depth, j) = (depth + 1, j + 2),
            ('*', '/') if depth == 1 => return Some(j + 2),
            ('*', '/') => (depth, j) = (depth - 1, j + 2),
            _ => j += 1,
        }
    }
    Some(chars.len())
}

/// The end of the literal opened by `quote` at `at`, past escapes.
fn quoted(chars: &[char], at: usize, quote: char) -> Option<usize> {
    let mut j = at + 1;
    while j < chars.len() {
        match chars[j] {
            '\\' => j += 2,
            c if c == quote => return Some(j + 1),
            _ => j += 1,
        }
    }
    Some(chars.len())
}

/// The end of the raw string `r#…#"…"#…#` at `at`, or `None` when `r` starts an identifier.
fn raw_string(chars: &[char], at: usize) -> Option<usize> {
    let hashes = chars[at + 1..].iter().take_while(|&&c| c == '#').count();
    if chars.get(at + 1 + hashes) != Some(&'"') {
        return None;
    }
    let close: Vec<char> = std::iter::once('"')
        .chain(std::iter::repeat_n('#', hashes))
        .collect();
    let body = at + 2 + hashes;
    let found = (body..chars.len()).find(|&j| chars[j..].starts_with(&close));
    Some(found.map_or(chars.len(), |j| j + close.len()))
}

/// The end of the character literal at `at`, or `None` for a lifetime or label (`'a`).
fn char_literal(chars: &[char], at: usize) -> Option<usize> {
    match (chars.get(at + 1), chars.get(at + 2)) {
        (Some('\\'), _) => quoted(chars, at, '\''),
        (Some(_), Some('\'')) => Some(at + 3),
        _ => None,
    }
}

/// True when `word` appears in `code` as a whole identifier.
fn names(code: &str, word: &str) -> bool {
    code.match_indices(word).any(|(at, _)| {
        let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let before = code[..at].chars().next_back().is_some_and(ident);
        let after = code[at + word.len()..].chars().next().is_some_and(ident);
        !before && !after
    })
}

/// Whether `code` names an identifier holding both `business` and `session` in any case (a
/// business-realm session type or extractor), so a business route outside a `business` file is
/// still in the business realm (SEC-046, D-753).
fn business_session(code: &str) -> bool {
    code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map(str::to_lowercase)
        .any(|w| w.contains("business") && w.contains("session"))
}

/// The findings for one file of crate `krate` at `rel` (PRIV-004, SEC-046).
fn check_file(krate: &str, rel: &str, src: &str) -> Vec<String> {
    let code = code_only(src);
    let business = krate == "portals" && (rel.contains("business") || business_session(&code));
    READERS
        .iter()
        .filter(|(word, _)| names(&code, word) && (rel, *word) != NAMED_IN)
        .filter(|(_, allowed)| krate != "privacy" && (business || !allowed.contains(&krate)))
        .map(|(word, _)| format!("{rel}: `{word}` named outside its readers"))
        .collect()
}

fn rs_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            rs_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// TD-PRIV-01, TD-SEC-25: no crate outside D-093's readers, and no business-realm route, names a
/// `privacy::api` plaintext read.
#[test]
fn only_the_listed_readers_name_the_plaintext_reads() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    rs_files(&root.join("app"), &mut files);
    let mut findings = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(&root)
            .expect("under the root")
            .to_string_lossy()
            .into_owned();
        let krate = rel.split('/').nth(1).unwrap_or_default().to_owned();
        let src = fs::read_to_string(path).expect("readable source");
        findings.extend(check_file(&krate, &rel, &src));
    }
    assert!(
        files.iter().any(|p| p.ends_with("app/privacy/src/api.rs")),
        "the scan reached privacy"
    );
    assert_eq!(findings, Vec::<String>::new());
}

/// The scan itself: each planted violation gives exactly its finding; allowed and hidden mentions
/// give none.
#[test]
fn the_reader_scan_catches_each_planted_violation() {
    let call = "fn f() { laftly_privacy::api::read_contact(db, v, a, id, &[]); }";
    let cases: [(&str, &str, &str, usize); 9] = [
        ("messaging", "app/messaging/src/service.rs", call, 0),
        ("calls", "app/calls/src/service.rs", call, 0),
        ("jobs", "app/jobs/src/service.rs", call, 1),
        (
            "quotes",
            "app/quotes/src/card.rs",
            "use x::read_for_release;",
            1,
        ),
        (
            "picks",
            "app/picks/src/release.rs",
            "read_for_release(db, v, &p, id, &[])",
            0,
        ),
        (
            "portals",
            "app/portals/src/homeowner.rs",
            "read_own_contact(db, v, &p, &[])",
            0,
        ),
        (
            "portals",
            "app/portals/src/business_routes.rs",
            "read_for_owner(db, v, x, id, &[])",
            1,
        ),
        (
            "jobs",
            "app/jobs/src/a.rs",
            "// read_contact\nlet s = \"read_contact \\\" x\"; my_read_contact();",
            0,
        ),
        ("privacy", "app/privacy/src/api.rs", call, 0),
    ];
    for (krate, rel, src, want) in cases {
        assert_eq!(check_file(krate, rel, src).len(), want, "{rel}: {src}");
    }
}

/// TD-PICK-46 (PICK-013, PRIV-003, D-1516): only `picks` may name `read_for_pick_code`; the quote
/// page's flow in `portals`, which must never see the number, is caught.
#[test]
fn td_pick_46_only_picks_reads_the_phone_for_the_page_code() {
    let call = "read_for_pick_code(db, v, id)";
    let cases = [
        ("picks", "app/picks/src/service.rs", 0),
        ("portals", "app/portals/src/pick_flow.rs", 1),
        ("messaging", "app/messaging/src/send_window.rs", 1),
    ];
    for (krate, rel, want) in cases {
        assert_eq!(check_file(krate, rel, call).len(), want, "{rel}");
    }
}

/// TD-PICK-48 (PICK-024, PRIV-004, SEC-046, D-1739): only `picks` may name `read_released`; the
/// business portal asks `picks::api::released_view` and never names it, nor does any other crate.
#[test]
fn td_pick_48_only_picks_names_the_released_view_read() {
    let call = "read_released(db, v, &proof, (pick, contact), &[])";
    let cases = [
        ("picks", "app/picks/src/released_view.rs", 0),
        ("portals", "app/portals/src/job_release.rs", 1),
        ("portals", "app/portals/src/business_auth.rs", 1),
        ("businesses", "app/businesses/src/team.rs", 1),
        ("messaging", "app/messaging/src/service.rs", 1),
        ("privacy", "app/privacy/src/api.rs", 0),
    ];
    for (krate, rel, want) in cases {
        assert_eq!(check_file(krate, rel, call).len(), want, "{rel}");
    }
}

/// D-753: the scan sees past character literals, nested block comments and raw strings, and treats
/// a `portals` file naming a business session as business realm whatever its path.
#[test]
fn the_reader_scan_reads_literals_comments_and_business_sessions() {
    let cases: [(&str, &str, &str, usize); 6] = [
        (
            "jobs",
            "app/jobs/src/b.rs",
            "let q = '\"'; read_contact(db, v, a, id, &[]);",
            1,
        ),
        (
            "jobs",
            "app/jobs/src/c.rs",
            "let e = '\\''; let l: &'static str = x; read_contact();",
            1,
        ),
        (
            "jobs",
            "app/jobs/src/d.rs",
            "/* read_contact /* nested */ read_contact */ let s = r#\"read_contact \" x\"#; br\"read_contact\"; br#\"read_contact\"#;",
            0,
        ),
        (
            "jobs",
            "app/jobs/src/e.rs",
            "/* a */ let s = r#\"\"#; read_contact();",
            1,
        ),
        (
            "portals",
            "app/portals/src/confirm_pay.rs",
            "async fn f(s: BusinessSession) { read_for_owner(db, v, x, id, &[]); }",
            1,
        ),
        (
            "portals",
            "app/portals/src/owner_portal.rs",
            "async fn f(s: OwnerSession) { read_for_owner(db, v, x, id, &[]); }",
            0,
        ),
    ];
    for (krate, rel, src, want) in cases {
        assert_eq!(check_file(krate, rel, src).len(), want, "{rel}: {src}");
    }
}

/// T880, TD-PRIV-01 and TD-SEC-25: only picks may name the conversation-address code reader.
#[test]
fn conversation_pick_reader_is_restricted_to_picks() {
    let call = "use laftly_privacy::api::read_conversation_for_pick_code;";
    for (krate, rel, want) in [
        ("picks", "app/picks/src/code.rs", 0),
        ("portals", "app/portals/src/owner.rs", 1),
        ("messaging", "app/messaging/src/code.rs", 1),
        ("jobs", "app/jobs/src/code.rs", 1),
        ("privacy", "app/privacy/src/api.rs", 0),
    ] {
        assert_eq!(check_file(krate, rel, call).len(), want, "{rel}");
    }
}

/// T880, TD-PRIV-01 and TD-SEC-25: only homeowner portals may name the own-address reader.
#[test]
fn own_conversation_reader_is_restricted_to_homeowner_portals() {
    let call = "use laftly_privacy::api::read_own_conversation_email;";
    for (krate, rel, want) in [
        ("portals", "app/portals/src/owner.rs", 0),
        ("portals", "app/portals/src/business_routes.rs", 1),
        ("picks", "app/picks/src/code.rs", 1),
        ("intake", "app/intake/src/code.rs", 1),
        ("privacy", "app/privacy/src/api.rs", 0),
    ] {
        assert_eq!(check_file(krate, rel, call).len(), want, "{rel}");
    }
    let business = "fn f(s: BusinessSession) { read_own_conversation_email(); }";
    assert_eq!(
        check_file("portals", "app/portals/src/other.rs", business).len(),
        1
    );
}

/// T880: comments, strings and longer identifiers do not trigger the new reader rules.
#[test]
fn conversation_reader_scan_ignores_hidden_mentions() {
    let src = r#"// read_conversation_for_pick_code
        let s = "read_own_conversation_email";
        my_read_conversation_for_pick_code(); read_own_conversation_email_extra();"#;
    assert!(check_file("jobs", "app/jobs/src/other.rs", src).is_empty());
}

/// PRIV-004, SEC-046 (L-3274): only messaging, whose sends it exists for, may name the
/// conversation-address send reader, and one named test file reads through it after a rotation.
#[test]
fn conversation_send_reader_is_restricted_to_messaging() {
    let call = "read_conversation_for_send(db, vault, contact).await";
    for (krate, rel, want) in [
        ("messaging", "app/messaging/src/email/delivery.rs", 0),
        ("portals", "app/portals/src/owner.rs", 1),
        ("portals", "app/portals/src/business_routes.rs", 1),
        ("picks", "app/picks/src/code.rs", 1),
        ("server", "app/server/src/rotate_keys.rs", 1),
        ("server", "app/server/tests/other.rs", 1),
        ("server", "app/server/tests/rotate_keys_command.rs", 0),
        ("privacy", "app/privacy/src/api.rs", 0),
    ] {
        assert_eq!(check_file(krate, rel, call).len(), want, "{rel}");
    }
    let other = "read_contact(db, v, a, id, &[])";
    let rel = "app/server/tests/rotate_keys_command.rs";
    assert_eq!(check_file("server", rel, other).len(), 1);
}
