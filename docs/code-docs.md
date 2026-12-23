# Code documentation standard (for AI maintainers)

Laftly's code is written, changed and fixed by AI sessions, so it has to explain itself to a session that has never seen it. A fresh session must be able to answer three questions from the repository alone, without guessing: *where does this rule live*, *what must I not break*, and *how do I check my change*. This file sets the standard; `scripts/check_code_docs.py` enforces the parts a script can check, and runs in `Ci` through the pytest step (D-473).

## 1. Where a fresh session starts

1. `CLAUDE.md` at the root: the rules and the reading order.
2. `AGENTS.md` (map); `docs/README.md` once T141 writes it.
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

The first lines of every `.rs` file under `app/` and `tests/` are `//!` comments. They say what the file does, why it exists, and the requirement IDs it implements or tests. In a new file, or one a task rewrites, line 1 of the `//!` header is one plain sentence of at most 100 characters with no IDs; IDs go on a `Requirements:` or `Decisions:` line; no task history. Example:

```rust
//! Introduction fee by job size.
//! Requirements: FEE-001, FEE-033, FEE-039, FEE-043.
//!
//! Turns a quote into its fee tier. Ongoing service counts 4 months of the monthly
//! price and never pays more than $75. The tier is fixed at the pick; nothing here talks to Stripe.
```

## 4. Every public item has a doc comment

- The workspace lints deny `missing_docs` and turn on clippy's `missing_errors_doc` and `missing_panics_doc` (T009), so a public item with no `///` comment fails `Ci`.
- A function that applies a business rule names the requirement IDs in its doc comment, so a search for `FEE-039` finds the code, the test and the spec line.
- Comments say *why*. Names say *what*. No comment restates the code.
- A number that comes from the spec (a fee, a timer, a limit) lives in the catalog or settings, never as a bare literal in logic, and its comment names the requirement.
- Laftly is national-ready (D-1515): new code takes market-specific values (the towns, the licensing and identity sources, the quiet-hours and business-clock time zone, tax treatment, a launch date) from data (`docs/catalog/markets.yaml` and the catalog tables, or settings), never as a literal Lake Havasu City or Arizona value, except where a requirement line names one (for example JOB-007, LIC-011, QH-001, FEE-046), and such a literal's comment names that requirement.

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
