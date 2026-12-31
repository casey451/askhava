# ${id}: ${title}

Task ${id} (${type}, phase ${phase}, stage ${stage}). Slug: ${slug}.
Branch: `${branch}`
Model: `${model}`, effort ${effort}. Reviewer: `${reviewer_model}` (areas: ${review_areas}).

## Goal

${goal}

${acceptance_section}## Start routine (first, every session)

1. From the repository root, follow this prompt over `CLAUDE.md`'s reading list: it pastes the rules. The runner checked that ${id} matches the next task in `kit/state.json`. Skip the brief, state and `PROGRESS.md`.
2. Smoke test now and at end: start `bash scripts/smoke.sh >/tmp/s.log 2>&1; echo exit=$$? >>/tmp/s.log` using the Bash tool's `run_in_background`; poll using the Bash tool's 600000 ms timeout: `timeout 590 bash -c 'until grep -q ^exit= /tmp/s.log; do sleep 15; done'; tail -5 /tmp/s.log`. Cache: one hour (D-1317). Each poll costs a context reread (D-3530). After two polls without `exit=`, stop it, report and do not hand in; also stop it if leaving early. After step 3, skip the start smoke if `git merge-base --is-ancestor HEAD origin/main && echo on-main` prints `on-main`: the runner verified `main` green before claim and later `main` commits passed `Ci` (D-3058, D-3156). Then the one end smoke also checks for red `main` (End step 1). If the branch has earlier-attempt commits, run start smoke before editing. If `main` is red, stop and report: the only task then is "fix main".
3. Create `${branch}` from the latest `main`; work only there.
4. Load only Scope files. Crate layout: `docs/architecture.md` section 2; code docs: `docs/code-docs.md`.
5. Apply Output discipline from the first command.

## Output discipline

Every turn re-reads earlier tool output; large results cost tokens on every later turn (D-3305). Never omit failure lines to save tokens.

1. For a file over 200 lines (`wc -l`), never `cat` or `Read` it whole. Use `grep -n` with at most `-C` 3, then `sed -n 'A,Bp'` or Read with offset/limit: at most 120 lines, or 250 if one read replaces two. Don't re-read unchanged files or regions; use earlier output.
2. Log build, test and lint output; print only decisive lines. Example: `cargo test -p <crate> >/tmp/t.log 2>&1; echo exit=$$?; grep -nE 'FAILED|panicked|^error|test result' /tmp/t.log | head -n 60; tail -n 15 /tmp/t.log`. Grep each tool's failure markers: cargo/clippy `^error|FAILED|panicked`, pytest `FAILED|ERROR`, tsc `error TS`, npm `ERR!`, playwright `✘|failed`. If needed, read further log line ranges, including failures cut by `head`.
3. Prehand-in: `bash scripts/prehandin.sh >/tmp/p.log 2>&1; echo exit=$$?; tail -n 40 /tmp/p.log` (smoke per Start step 2). Then, in its own Bash call with timeout 600000 ms, Ally: `bash scripts/prehandin.sh --ally >/tmp/a.log 2>&1; echo exit=$$?; tail -n 30 /tmp/a.log`; no changed page path prints `not needed` immediately, otherwise only failed tests (D-3837).
4. Batch foreseeable reads, greps and `wc -l` into one turn, via parallel calls or one Bash call with `;` (D-3530).
5. Run `git diff --stat` before a full diff; diff only needed files.
6. Limit each output to 4,000 characters (D-3444). Read additional log ranges for failures. No running commentary; report once at end.
7. Exception: `git commit` must be plain, alone in its Bash call: never `-q`, redirect or pipe. Its Git `[<branch> <abbrev>]` transcript line is required by `--after` for every commit (D-3728, D-4796).

## Scope

Files you own (change only these, plus the shared paths below):

${owns}

Files you read (do not change). They are pointers: what this task rests on is pasted below, so open a spec file only to follow a cross-reference.

${reads}

Shared paths any task may edit: `docs/architecture.md`, `docs/decisions.md`, `docs/for-casey-review.md`; `app/server/src/main.rs`, `app/server/src/lib.rs`, and the composition: `router.rs`, `router/pages.rs`, `router/parts.rs` (routes), `registry.rs` and the eight `registry_*.rs` files beside it (worker handlers: add registrations alphabetically inside their crate's block, not at end; `docs/code-docs.md` section 9) and `startup_parts.rs`, all in `app/server/src/` (D-7624); each crate's `src/lib.rs` (one `mod` line per new file), `src/api.rs` (one `pub use` per public item defined in your own module; `docs/code-docs.md` section 9), `src/tests/mod.rs` (one `mod` line per new test file), `Cargo.toml` (allowed path dependencies), `CLAUDE.md` (short guide; `docs/code-docs.md` section 2), `NOTES.md` (append one entry per line; union merge, D-3474). Other shared paths: workspace `Cargo.toml`, `Cargo.lock`; `.sqlx/` (from `cargo sqlx prepare --workspace`); `package.json`, `package-lock.json`; each crate's `sqlx.toml` (query-macro type overrides, D-488), `src/status.rs` (own variants and arms), `askama.toml`; `app/messaging/templates/en.json`, `es.json` (only own keys, both languages, D-491); `app/server/src/bin/worker.rs` (register own handler); `app/core/src/settings.rs`, `app/core/src/settings/keys.rs` and `app/core/src/settings/parse.rs` (own typed `LAFTLY_*` keys, the name in `keys.rs`, D-493, D-7621); `tests/a11y/page_states.ts` (new GET pages append a `PAGE_STATES` entry with fake data; never remove/weaken others' entries or checks, D-1772, D-1788); `tests/a11y/fixtures.ts` (only one reasoned `NOT_PAGES` line for a GET route serving no page; nothing else, D-1788, D-4822); `kit/prompts/` (regenerate via `python3 scripts/gen_prompts.py` when changing pasted text); `kit/plan.lock` (rewrite via `python3 scripts/check_plan_lock.py --write` only if the task owns and changes a locked file, with a `docs/decisions.md` entry; `docs/governance.md`). Append new `docs/decisions.md` entries at the END after `main`'s last entry regardless of number; numeric order isn't required (D-1029). Decisions before D-7603 write the old internal name; the code says `laftly` and `LAFTLY_*`.

Size budget: at most ${budget_files} owned files (shared edits don't count and are never a budget plan gap), ${budget_lines} changed lines and ${budget_context}% of the context window (prompt bytes + owned files + reads). Keep PR small.

## What this task rests on

Requirements (each sentence as in `docs/spec/`):

${requirements}

Tests that must pass (full entries from `docs/test-design.md`):

${tests}

Decisions (`docs/decisions.md`: each choice, D-3530; use whole entry only if the choice is ambiguous: `grep -n '^- \*\*D-####\*\* ' docs/decisions.md | cut -c1-4000`, then `-c4001-8000`):

${decisions}

Source lines (exact, cited):

${cites}

Expertise (`docs/brains/`, D-487: review checklist and lines naming this task's requirements; a named gap or conflict is a proposal, not a task rule):

${brains}

Never break any invariant or guarding test under `## Never break` in each changed crate's auto-loaded `CLAUDE.md`. Other crate ownership, rules, recipes and tests are in its line-entry `NOTES.md`: `grep -n '<REQ-ID>' app/<crate>/NOTES.md`; never read it whole (D-3474).

## Run your tests

${run_tests}

## Rules that cannot bend

- Fake data only in code, tests, fixtures, logs and screenshots; no real names, phones, addresses or photos.
- Never paste, print, log, commit or store secrets or keys.
- Never weaken a test to pass. A wrong test changes only through a spec change logged in `docs/decisions.md`.
- Protected paths change only in a `harness` task: `.github/`, `.claude/`, `runner/`, `stand_ins/`, `sources/`, `twin/` or tests not owned. This task is `${type}`. Never alter the locked blueprint (`docs/governance.md` section 1: brief, constitution, spec, test design, task graph, scripts, sections 3 to 6 of `docs/architecture.md`) to pass; report a wrong blueprint. Only when passing requires a forbidden plan change—another task owns a needed file/test (name both), two required test/spec lines contradict (cite both as file:line), or work cannot fit the task's budget—stop, commit nothing further and begin the report with one line `PLAN GAP: <file:line> <owner or contradiction> <the smallest plan change>`; follow with the proving command and output. A hard or large change, a failing test or bug in files you own, or running short of time is not a plan gap: report it as an ordinary failure. At any point, the moment the clean fix needs a file outside your owned and shared paths, stop and report a plan gap (it consumes the attempt, D-2859); never build a workaround in owned files. If the same check is still red after two fix rounds, stop, commit your work, and report an ordinary failure whose first line is `STUCK: <check> <what you tried>`.
- No sign-ups, purchases, outreach, publishing, live messages/charges or production deploys; no live keys, live phone numbers or live Railway project.
- No TODOs, commented-out or unused code; functions under 50 lines.
- Before writing money, privacy or consent code, search for existing helpers and reuse them; list in your hand-in which you reused or why none fit (D-6041).
- Always call the fee "introduction fee". No ranking or endorsement language (`docs/spec/wording.md`: WORD-003, WORD-020). The fee is 7% of the quote, $$25 minimum, $$299 maximum; a monthly service counts 4 months; brand Laftly (D-3347). Brand is data (D-1932): customer-facing code, pages, emails and texts must use `core::api::brand()` for name, short/legal name and domain (template tokens `{brand_short}`, `{brand}`, `{brand_legal}`, `{domain}`), never literals. `tests/docs/test_brand_literals.py` fails on new literals; tests also read expected brand text from the brand file, never hardcode it.
- The owner's newest dated words win; then changes file on *what*, brief on *how*. Nothing covers it: do what a normal customer or business would expect unless a named law, a written vendor rule, physical safety, or protecting someone's money or private details forbids it, and cite which; decide, log both lines and the choice in `docs/decisions.md`, continue.
- For design or behavior changes update `docs/decisions.md`, plus `docs/architecture.md` for design facts (module, table, cross-module call, status, timeout, adapter, pinned version: section 12 first bullet), in the same PR. Add what was built at the end of the crate's `NOTES.md` as build-note lines `- [REQ-IDS or -] (task NNN) text` (NNN = task number; more lines for more facts), under its shared-path rule—not "What T### built" paragraphs in `docs/architecture.md` (`python3 scripts/split_arch_notes.py --check` lists any, D-3620). Find old notes with `grep -n '(task 250)' app/*/NOTES.md docs/build-notes.md`; never read entire file.
- Document for an AI session knowing nothing (`docs/code-docs.md`): `//!` at top of every Rust file, `///` for each public item, requirement IDs on every rule-applying function. For changed/added behavior append one fact per line to crate `NOTES.md`: `- [REQ-IDS or -] (owns|rules|change|tests) text`, at most 400 characters of text; never lengthen another task's line; edit in place any line your change makes false. For a *new* invariant only, add one guarding-test bullet under `## Never break` in crate `CLAUDE.md` (8,192-byte limit; `docs/code-docs.md` section 2, D-3474).

## Definition of done

- `bash scripts/smoke.sh` is green on your branch (one full run; after red fixes use End step 1), then `bash scripts/prehandin.sh` green on committed branch (Ci items smoke skips: change rules versus `main`, PII/secret scans, npm/cargo audits for changes and `Ci` branch coverage for touched crates with floors in `tests/coverage_floor.json`, D-1440), and `bash scripts/prehandin.sh --ally` green (required `Ally` for changes to pages, routes, migrations or a11y suite, D-3837). Red gate refuses hand-in (D-1300).
- ${tests_done}
- For changed Rust: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test` clean; TypeScript: `tsc --strict`, eslint; Python tooling: `ruff check` (where code exists).
- `python3 scripts/check_code_docs.py` shows 0 problems; each requirement listed above occurs in an owned file.
- Customer copy: ${copy_done}
- Only owned and shared paths changed.

## End routine

1. Run "Run your tests" until green; then full smoke once (Start step 2, not after each edit), commit, `bash scripts/prehandin.sh`, and `bash scripts/prehandin.sh --ally` last (Output discipline step 3). All green: `smoke: green`, `prehandin: green`, `prehandin --ally: green`. Runner checks `--quick` at hand-in; a red gate returns work or costs the attempt (D-1300). Runner never calls `--ally`, but `Ally` is required: a `FAIL` line costs the attempt in `Ci`: fix each one on a page or route your change touched (new GET `tests/a11y/page_states.ts` page state, page target or contrast), then use fast loop below, commit and rerun both. A `FAIL` solely on untouched pages/routes: do not fix; begin report `ALLY RED: <failing test>` and its line; hand in. `prehandin --ally: skipped (Ci runs Ally)` due to absent tool, suite not starting or timeout is not a failure: hand in and report it (D-3837). Smoke failures only in untouched files/tests (red `main` or broken environment, D-498): don't fix it: stop, don't hand in, and start report `MAIN RED: <failing test or check>` with output. After *any* fix, fast loop (D-3530): `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (compiles dependent crates), `cargo test -p <crate>` for each touched crate, `cargo test -p laftly-integration --test <file>` for each file in `grep -l 'laftly_<crate>' tests/integration/tests/*.rs` (over 3 files: use full smoke instead), and each failing/named test; then full smoke again before commit/hand-in. Fix rounds (D-3444 hand-off) run full smoke only if their fixes touched more than one crate, since `--after` smokes the head.
2. Customer copy (`scripts/check_ai_smell.py`, the cold read (WORD-028) and the copy panel, WORD-029): ${copy_step}
3. Report changed files, commands run and actual results. Claim no passing check without a tool run in this repository. Before the first hand-in, check each acceptance item and each guard, scanner or parser you changed: a test must fail on the nearest wrong input (boundary value, opposite branch) and no assertion may be unable to fail; add missing tests now, since review allows one fix round.
4. Include brief plain-English `PROGRESS.md` note; runner writes it on `claude/kit-state`.
5. Do not mark this task done. Do not touch `claude/kit-state`. Do not push to `main` and do not force-push. Runner handles fresh-eyes review (above), push, PR and done only after ${checks} green on merged commit.
