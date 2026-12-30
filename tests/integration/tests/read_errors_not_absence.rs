//! D-7412 (L-0098, L-1476, L-2086, L-2088, L-2121, L-2128, L-2839): the class guard for "a failed
//! read is not an absence". A database, vault or storage read that fails says nothing about what is
//! stored, so production code must not fold its error into the answer that means "nothing there"
//! (an email dropped as having no address, a receipt dropped as naming no business, a text expired
//! as refused, a pick email left unsent): the error goes up and the task or row is tried again.
//!
//! This scans the production source of every app crate (each `src/` file up to its first
//! `#[cfg(test)]`, comments left out) for the shapes that fold an error into absence and fails on
//! any not in [`ALLOWED`], where each kept site says why its fold is safe. A new site either keeps
//! the error or adds an entry with its reason for review. Counts are ceilings, so a fix elsewhere
//! that removes a site never breaks this test.

use std::fs;
use std::path::{Path, PathBuf};

/// The shape `let Ok(..) = read else { continue };`, which skips an item on any error; it is
/// counted by [`count_skips`], not by its text alone.
const SKIP_ON_ERROR: &str = "let-ok-else-continue";

/// A shape that folds a read error into absence, by name and the text that marks it (spaces and
/// line breaks between its tokens are ignored).
const SHAPES: [(&str, &[&str]); 6] = [
    ("ok-flatten", &[".ok()", ".flatten()"]),
    ("ok-question-question", &[".ok()", "?", "?"]),
    ("unwrap-or-none", &[".unwrap_or(", "None", ")"]),
    ("err-to-ok-none", &["Err(_)", "=>", "Ok(None)"]),
    (
        "err-return-ok-none",
        &["Err(_)", "=>", "return", "Ok(None)"],
    ),
    (
        "err-to-no-address",
        &["map_err(", "|_|", "EmailError::NoAddress", ")"],
    ),
];

/// A kept site: the file under `app/`, the shape, at most this many times, and why it is safe.
type Allowed = (&'static str, &'static str, usize, &'static str);

/// Every kept site, each reviewed for D-7412.
const ALLOWED: &[Allowed] = &[
    (
        "server/src/registry_calls.rs",
        "ok-flatten",
        2,
        "two owner-call alert reads (`alert_facts`) where none and a failed read both end the call \
         as OWNER_CALL_FAILED, an error",
    ),
    (
        "server/src/registry_notices.rs",
        "err-to-ok-none",
        1,
        "fee_due: the waiver check's refusals (an empty entity key, the ledger, the no-fee \
         release) after its read errors (join dates, the free-win database) are returned as errors",
    ),
    (
        "server/src/registry_notices.rs",
        "err-return-ok-none",
        1,
        "pick_email: a refused mint (ended window, role without the action, no hold) after the \
         link store's own error is returned as an error",
    ),
    (
        "server/src/owner_signin.rs",
        "ok-flatten",
        1,
        "the audit actor of a refused owner session: unknown on a failed read, and the request is \
         refused either way",
    ),
    (
        "intake/src/order_dispatch/follow_up.rs",
        SKIP_ON_ERROR,
        1,
        "a stored job ID that does not parse as a UUID is skipped; no read fails there",
    ),
    (
        "portals/src/pick_flow/codes.rs",
        "unwrap-or-none",
        1,
        "worded: which channel her last code took only chooses the page's words; a failed read is \
         logged and falls to the words that name no channel (L-3234)",
    ),
    (
        "portals/src/owner_auth.rs",
        SKIP_ON_ERROR,
        1,
        "a stored passkey that does not parse is skipped while the owner's other keys are tried; \
         the read of the keys itself returns its error",
    ),
    (
        "server/src/business_signup/identity.rs",
        "ok-question-question",
        2,
        "the sign-up done page's facts: None (a failed read or no row) shows the failure page, \
         never a page that says nothing is stored",
    ),
];

/// The production source files of every app crate: `app/<crate>/src/**/*.rs`.
fn sources(app: &Path) -> Vec<PathBuf> {
    let mut stack: Vec<PathBuf> = fs::read_dir(app)
        .expect("app folder")
        .map(|e| e.expect("entry").path().join("src"))
        .filter(|p| p.is_dir())
        .collect();
    let mut files = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("source folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// `text` up to its first `#[cfg(test)]`, with `//` comments removed and every space and line
/// break dropped, so a shape split over lines still matches.
fn production_code(text: &str) -> String {
    let code = text.split("#[cfg(test)]").next().unwrap_or_default();
    code.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// How many times `parts`, joined with no spaces, occur in `code`.
fn count(code: &str, parts: &[&str]) -> usize {
    let needle: String = parts
        .concat()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    code.matches(needle.as_str()).count()
}

/// How many `let Ok(..) = .. else { continue` statements `code` holds.
fn count_skips(code: &str) -> usize {
    code.match_indices("letOk(")
        .filter(|(at, _)| {
            let statement = code[*at..].split(';').next().unwrap_or_default();
            statement.contains("else{continue")
        })
        .count()
}

/// Each shape's count in `code`, by name.
fn shape_counts(code: &str) -> Vec<(&'static str, usize)> {
    let mut counts: Vec<(&str, usize)> = SHAPES
        .iter()
        .map(|(shape, parts)| (*shape, count(code, parts)))
        .collect();
    counts.push((SKIP_ON_ERROR, count_skips(code)));
    counts
}

/// The sites over their allowance, as `file: shape found n, allowed m`.
fn over_allowance(app: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for path in sources(app) {
        let rel = path.strip_prefix(app).expect("under app").to_string_lossy();
        let rel = rel.replace('\\', "/");
        let code = production_code(&fs::read_to_string(&path).expect("read source"));
        for (shape, found) in shape_counts(&code) {
            let allowed = ALLOWED
                .iter()
                .find(|(file, kept, _, _)| *file == rel && *kept == shape)
                .map_or(0, |(_, _, n, _)| *n);
            if found > allowed {
                problems.push(format!(
                    "app/{rel}: {shape} found {found}, allowed {allowed}"
                ));
            }
        }
    }
    problems
}

/// No production code folds a read error into an absence beyond the reviewed sites.
#[test]
fn no_read_error_is_folded_into_an_absence() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let problems = over_allowance(&app);
    assert!(
        problems.is_empty(),
        "a read error folded into \"nothing there\" (D-7412): keep the error so the task retries, \
         or add a reviewed entry to ALLOWED:\n{}",
        problems.join("\n")
    );
}

/// The scan sees each shape, split over lines or not, and skips comments and test modules.
#[test]
fn the_scan_finds_each_shape_and_skips_comments_and_tests() {
    let text = "let a = read(db).await.ok()\n    .flatten();\n\
                let b = read(db).await.ok()??;\n\
                let c = x.unwrap_or(None);\n\
                match r { Ok(v) => Ok(Some(v)), Err(_) => Ok(None) }\n\
                match r { Ok(v) => v, Err(_) => return Ok(None) }\n\
                let d = read(db).await.map_err(|_| EmailError::NoAddress)?;\n\
                for id in ids { let Ok(x) = read(db, id).await else {\n continue;\n }; }\n\
                // a comment saying .ok().flatten() is not code\n\
                #[cfg(test)]\nmod tests { fn t() { let e = f().ok().flatten(); } }\n";
    let code = production_code(text);
    let found: Vec<usize> = shape_counts(&code).into_iter().map(|(_, n)| n).collect();
    assert_eq!(found, [1, 1, 1, 1, 1, 1, 1]);
}
