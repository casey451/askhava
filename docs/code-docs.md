# Code documentation standard (for AI maintainers)

Laftly's code is written, changed and fixed by AI sessions, so it has to explain itself to a session that has never seen it. A fresh session must be able to answer three questions from the repository alone, without guessing: *where does this rule live*, *what must I not break*, and *how do I check my change*. This file sets the standard; `scripts/check_code_docs.py` enforces the parts a script can check, and runs in `Ci` through the pytest step (D-473).

## 1. Where a fresh session starts

1. `CLAUDE.md` at the root: the rules and the reading order.
2. `AGENTS.md`: the map.
3. `docs/architecture.md`: the modules, what each owns, and the dependency rules.
4. The crate's own `CLAUDE.md` (section 2) for the module it is changing, and the lines of its `NOTES.md` that name the requirement IDs at hand.
5. The spec file for the requirement (`docs/spec/*.md`), found by its ID.

## 2. Every crate has a short `CLAUDE.md` and a greppable `NOTES.md`

Claude Code loads a crate's `CLAUDE.md` into every session that reads a file in the crate, so it stays small and the detail sits beside it, read by grep (D-3474). Both are shared paths.

- **`CLAUDE.md`**: at most 8,192 bytes and 120 lines, headings in this order: `## Purpose` (a sentence or two), `## Never break` (one bullet per invariant, each with its guarding test, for example "the homeowner's phone never leaves the vault: `tests/security/tests/vault_readers.rs`"; a long one may end "More: `(never N)` in NOTES.md.") and `## Detail` (the pointer to `NOTES.md`). It loads on its own, so the prompt only points to it.
- **`NOTES.md`**: everything else (owned tables, files and public functions; each requirement ID with the function that applies it; change recipes; tests and test-design IDs; decision IDs behind anything surprising). Line 1 is a `# ` title; every other line is one entry, `- [REQ-IDS or -] (section) text`, the section one of `purpose`, `owns`, `rules`, `never N`, `change`, `tests`, or `task NNN` for a task's build note (what task NNN built, once a "What T### built" paragraph in `docs/architecture.md`, D-3620; `grep -n '(task 250)' app/*/NOTES.md docs/build-notes.md`), the text at most 400 characters, the line at most 600. Grep it (`grep -n 'FEE-039' app/payments/NOTES.md`); never read it whole.

A task that adds or changes behavior adds one `NOTES.md` line per new fact at its end, and a `## Never break` bullet only for a new invariant. It never lengthens or joins another task's line, and edits a line only when its change makes that line false. `.gitattributes` union-merges `app/*/NOTES.md`, so two tasks that append both keep their lines. `NOTES.md` is a shared path (T437, `CRATE_NOTES` in `runner/verify.py`), so a task's new entry lines go there, never at the end of the crate's `CLAUDE.md`; the brand-literal guard skips both files. `python3 scripts/split_crate_doc.py --sweep app/<crate>` moves any entry line still left under a guide's `## Detail` paragraph; `--verify <ref>` checks every word of the old file survived.

**Trim when alone (D-5080).** A task that writes a crate whose `CLAUDE.md` is over 7,392 bytes on `main` when the task starts (before its first edit) trims it to at most 5,500 bytes in the same pull request. It moves, never deletes: the detail of the oldest `## Never break` bullets goes to `NOTES.md` as `(never N)` lines, and each bullet keeps its invariant, its guarding test and ends "More: `(never N)` in NOTES.md." The words move unchanged; `python3 scripts/split_crate_doc.py --verify origin/main app/<crate>` must exit 0, and the hand-in quotes it. A task claimed over 7,392 bytes was claimed with no other task in that crate and none can join it (`runner/lanes.py` `crate_limit`), so this is the one case where the task in flight may condense; a task that sees the file pass 7,392 bytes only later, after merging `main`, does not trim, and the next paragraph's rule holds unchanged. `scripts/check_pr_change.py` rule 6 checks this on task branches: it fails a branch whose crate guide was over 7,392 bytes at the claim base and is over 5,500 now.

Except for the trim above, condensing or restructuring either file (joining entries, reordering, rewording lines it does not own, as D-3304 and D-3308 did) is a separate change, made only while no task that writes that crate is in flight (IN_PROGRESS or MERGE_PENDING in `kit/state.json` on `claude/kit-state`); a rewrite under a running task's edits forces a resync (D-3386, D-3444).

## 3. Every Rust file opens with a module comment

The first lines of every `.rs` file under `app/` and `tests/` are `//!` comments; `scripts/check_code_docs.py` fails a file without one. Sections 3 and 4 hold for new files and every comment a change touches. The script also fails on a build code, the owner's first name or the name of an AI tool or model in a comment or a page template (the list below, D-7695). It can't judge the rest: some older item comments still open with a row of IDs, so bring those up to standard when you change the code under them.

**The header is at most 12 lines.** Line 1 is one plain sentence of at most 100 characters, with no IDs, saying what the file does. Then comes why it exists and the one thing not to break. The last line is `Requirements:` with the IDs, and nothing else.

Good:

```rust
//! Works out the introduction fee from the size of the job.
//!
//! Every business pays one of three fixed amounts, never a percentage, so the fee can be shown
//! before anyone agrees to it. Ongoing service counts as 4 months of its monthly price.
//! Keep this file pure: nothing here may talk to Stripe or the database.
//! Requirements: FEE-001, FEE-002, FEE-008, REC-002.
```

Bad (codes before the point, and a diary of who built it):

```rust
//! Introduction fee by job size for a chosen quote (FEE-001 to FEE-008, FEE-039,
//! FEE-043 to FEE-045, REC-001 to REC-006, REC-010, D-009, D-033, D-399, D-403).
//! T060: [`fee_at_pick`] fixes the fee at the pick from the chosen quote alone.
```

**What no comment under `app/*/src` (test files aside) or in a page template may hold:**

- a decision, bug or task code (`D-`, `L-` or `T` and a number): write the reason in words;
- a date, or what the code used to do: git holds the history;
- the name of the owner, or of an AI tool, model or review robot. People are "the owner", "the homeowner", "the business", and "they". "Claude" stays only where it names the AI service the product itself calls.

**Requirement IDs stay** (`FEE-016`). A file never names fewer different requirement IDs than before: `rg FEE-016` must keep finding the code, and the check in section 5 depends on it. Test files keep their requirement and `TD-` IDs. Migration headers and `NOTES.md` have their own form (sections 6 and 2).

## 4. Every public item has a doc comment

The workspace lints deny `missing_docs` and turn on clippy's `missing_errors_doc` and `missing_panics_doc`, so a public item with no `///` comment fails `Ci`.

**An item's comment** is one or two plain sentences: what the caller gets, and what would surprise them. A function that applies a business rule ends with the requirement IDs in parentheses.

```rust
// Good
/// Handles one reply inside an open request and returns the texts it queued, in order.
/// Returns none when this person may not be texted right now (INT-037, INT-043, CON-009).

// Bad: ten codes before the first word, then "as the module comment says"
/// INT-043, INT-049, INT-025, INT-037, INT-016, INT-017, INT-027, CON-009, D-3702, D-4441: one
/// reply in open request `conversation` that moved on, as the module comment says.
```

**A comment inside a function** says why. Names say what. No comment restates the code.

```rust
// Good
// Not `close_on_drop`: over TLS that waits for the stalled server to say goodbye, up to 5 seconds,
// and the pool's place is taken meanwhile.

// Bad: opens with a bug number that a reader has nowhere to look up
// L-3419: AI-only settings wait until a credential enables the client.
```

**Code that nothing calls yet** starts its comment with "Not connected yet:" and says what is missing. It points to `docs/status.md`, where the feature is listed, and never names a task. Whoever connects it removes the words and the line on that page.

```rust
// Good
/// Not connected yet: nothing calls this, so the after-hours tick stays on (see `docs/status.md`).
/// Suspends a business's after-hours emails when it ignored too many night cards (BIZ-007).

// Bad: reads as if it already happens
/// BIZ-007, D-362: suspends the tick after [`missed_in_a_row`] and queues the owner's email.
```

**Several values of one type travel in a named struct, never a tuple.** Two IDs in a tuple can be swapped, and the compiler can't tell. Older functions still take tuples; new ones don't.

```rust
// Good: the call site says which ID is which
pub(crate) struct Parties { pub(crate) business: Uuid, pub(crate) job: Uuid }
pub(crate) async fn announce_end(tx: &mut PgConnection, pick: Uuid, parties: Parties, ...)

// Bad
pub(crate) async fn announce_end(tx: &mut PgConnection, pick: Uuid, (business, job): (Uuid, Uuid), ...)
```

**Numbers and places come from data:**

- A number from the spec (a fee, a timer, a limit) lives in the catalog or settings, never as a bare literal in logic, and its comment names the requirement.
- Laftly is built to open in other places. New code reads market values (the towns, the licensing and identity sources, the time zone for quiet hours and the business clock, tax treatment, a launch date) from data: `docs/catalog/markets.yaml` and the catalog tables, or settings. It never holds a literal Lake Havasu City or Arizona value, except where a requirement line names one (for example JOB-007, LIC-011, QH-001, FEE-046), and that literal's comment names the requirement (D-1515).

## 5. Every requirement can be traced

- Every requirement ID mentioned in code or a crate `CLAUDE.md` or `NOTES.md` must exist in `docs/spec/`.
- Once every file a build task owns exists, each requirement listed for that task in `kit/tasks.json` must be named somewhere in those files. That keeps spec, code and tests joined up as the build goes.
- Tests already carry their test-design IDs (`docs/test-design.md`, rule 2).

## 6. Migrations and scripts

- Every SQL file in `migrations/` starts with a `--` comment saying what it changes and why, with requirement IDs.
- Every Python script in `scripts/` starts with a docstring saying what it checks and how to run it.

## 7. Decisions stay findable

A change of behavior goes in `docs/decisions.md` (question, choice, reason, source line) in the same pull request, and in `docs/architecture.md` when it changes the design (its section 12); what the task built goes in its crate's `NOTES.md` as `(task NNN)` lines, never as a paragraph in `docs/architecture.md` (D-3620). A crate's `NOTES.md` links to the decision IDs behind anything surprising, so a later session doesn't "fix" a deliberate choice. A new entry states the choice in its first sentence and stays under 1,500 characters; detail goes in the PR or the task report.

## 8. Checked at the end by a session that knows nothing

Before "Finished", T171 runs a cold-start drill: a fresh session given only the repository makes three typical changes on a throwaway branch and records every place it had to guess. Each gap is fixed in the docs before the build is called finished.

## 9. Code files every task adds to stay append-only

As in section 2, a shared file merges by itself only when each task adds whole lines of its own (D-3474).

- `src/api.rs` holds its `//!` comment and one-line `pub use` and `pub mod` re-exports. No per-task changelog paragraph there (put it in `NOTES.md` or the working module's `//!`), and no new definition: define it in its own module and re-export it, one line each, also when a goal says "add it to `api.rs`". Existing paragraphs and definitions stay.
- In `app/server/src/registry.rs` and the `registry_*.rs` files (D-7624), a new worker-task registration goes in its crate's block, in alphabetical order of its kind constant (a new crate's block among the others by crate name), never just at the end of `register_handlers` or `worker_registry`; more than one `registry.register` statement goes in a `register_<name>` function in the task's own module, called from one line. Existing registrations stay.
- A new `app/server/src` module that serves HTTP is named `<thing>_routes.rs`.

## 10. Writing standard for upkeep documents (D-3856)

- Say a fact once, in the shortest clear form, where its reader looks first: nothing left out, nothing wordy for no reason. Link, don't repeat: point to the one place that holds a fact (a file, a requirement or decision ID) instead of copying it.
- Keep IDs and cited lines stable: an ID is never renumbered, and a line another file cites as `path:N` keeps its number and text. Respect the size budgets T514 adds.
- A plan names lines in plain text, never as a backticked `path:N` (D-6770). Each tagged `(never N)` entry keeps its own line.
- A compaction map (`docs/reviews/doc-maps/`; its schema is the docstring of `scripts/check_doc_compaction.py`) names every crate `CLAUDE.md` the compaction changes. The acceptance command is `python3 scripts/check_doc_compaction.py --map <map> --base $(git merge-base origin/main HEAD)`; `Ci` runs the check on every map a change adds or edits.
- A new citation names an ID (requirement, decision, `TD-`) or a heading, plus a few words of what it says. Write `path:N` only for `sources/` and in a spec line's Source part (`scripts/trace_spec.py` needs it there).

## 11. Database errors

Handle expected results such as an already recorded request first. When converting an unexpected SQLx error, use `.map_err(database_failure(the_existing_error))` from `laftly_core::api`. Keep the code and call site. Never log database messages, details, row values or SQL. The source check catches ignored SQLx error parameters. Review closures and generic helpers separately.
