# ChatGPT job PF10A: pre-claim plan-gap audit of T633 and T975

**This job is read-only analysis. Return one Markdown file (see Return).**

## Why this matters

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16; a Cargo workspace, one crate per module under `app/`; Playwright end-to-end tests in TypeScript under `tests/e2e/` and `tests/a11y/`) is built by Claude workers. Each worker gets one task prompt (`kit/prompts/T###.md`) and may change **only the files the prompt lists under "Files you own"**, plus the short list of shared paths the prompt names.

When the work needs a change in a file the task doesn't own, the worker stops with a `PLAN GAP:` report and the attempt (often 8 to 15 million tokens) is wasted. Real examples:

- **T994** added email templates with new placeholders. A test it didn't own, `app/messaging/src/tests/template_registry.rs`, renders every template with a fixed `VALUES` list that lacked them. Blocked after 12M tokens.
- **T545** changed what the web chat queues. A test owned by a later task, `tests/integration/tests/guarded_enqueue.rs:374`, still asserted the old outbox row. Blocked after 14M tokens.

Your job is to find gaps like these **before** the tasks start, so the plan can be fixed first.

## What you have

`repo/` is a snapshot of `main` at commit `b185f734d` (December 7, 2026).

- `app/`, `tests/`, `migrations/`, `Cargo.toml`, `Cargo.lock`;
- `docs/spec/` (requirements), `docs/test-design.md` (TD rows), `docs/architecture.md`, `docs/architecture/`, `docs/code-docs.md`;
- `kit/tasks.json` (every task: `owns`, `deps`, `reads`, `budget`, goal, acceptance);
- `kit/prompts/T633.md` and `kit/prompts/T975.md`, and the drafts their prompts cite under `docs/handoff/drafts/`.

Not included: `docs/decisions.md` (6 MB), `.github/`, `scripts/`, `runner/`, `stand_ins/`, `twin/`. Where a check needs one of these, write **can't tell (not in the snapshot: X)**. All data in it is fake.

## The 2 tasks

1. **T633** (stage 5): browser-tamper test, part 2 (link-token, homeowner and completion forms). Starting patch: `docs/handoff/drafts/IMPL-BJ/T633.patch.txt`. It runs after T548 (part 1), which merged just before this snapshot: `tests/integration/tests/browser_tamper.rs` on main is T548's version, and T633's patch must apply on top of it. Check that it still does, and that the IMPL-BJ patch keeps every T548 assertion.
2. **T975** (stage 6): web chat, atomic identity and code-challenge lifecycle (W01 to W03). Its acceptance copies three test files byte-for-byte from `docs/handoff/drafts/TESTS-WEBCHAT/`. Those drafts were written against an older `main` (3cb8aef); check them against today's code.

Judge each task against the plan as written (its `deps` in `kit/tasks.json`, transitively). Say "depends on T### not yet built" rather than calling a missing future file a gap when a dependency owns it.

## For each task, check

1. **Unowned code the change must touch.** Find every caller of each function, type, enum variant, template key or table column the task adds, removes or changes the meaning of, across `app/` and `tests/`. Any caller in a file the task doesn't own (and isn't a listed shared path) is a gap. New enum variants break exhaustive `match`es; new template placeholders break registry tests; new NOT NULL columns break other crates' inserts and fixtures; new settings keys break config tests.
2. **Unowned tests that assert the old behaviour.** Tests in other files whose assertions become false once the goal is done. Quote the test name and line.
3. **Ordering.** Two tasks owning the same file must be ordered by `deps` (transitively). Also flag a goal relying on code another unfinished task adds without that task in its `deps`, and a migration numbered at or below one from a task that runs earlier (check `migrations/` for the next free number; T975 names `0226`).
4. **Fixtures that can't exist.** A required test whose setup has no path through owned files or public APIs. For T975 especially: do the copied W01 to W03 drafts still compile against today's signatures (function names, struct fields, constructors, test helpers)? List each mismatch with the draft line and the current definition.
5. **Contradictions** between the goal, the acceptance, the cited TD rows and spec sentences, the cited drafts and the current code (a line number or function name the prompt cites that no longer matches).
6. **Rule traps:** raw `sqlx::query*` (non-macro) or a cross-schema query in any `app/` file, tests included (TD-SEC-10 forbids both); a function the task must grow past 50 lines; a needed crate dependency not already in the workspace; the 600-line `budget.lines` (copied test lines excluded per D-6239).
7. **Fake data:** homeowner phone numbers in e2e and a11y specs must be `+192855501xx`; the free numbers are 148 to 150, 153 to 156 and 158 to 159 (others are taken by pending drafts). Street names must be obviously fake (Test, Example). Flag any draft that uses a real-looking street or a taken number.

## Rules for your answer

- **Evidence or nothing:** every gap names `file:line` in this snapshot and quotes the line. If you can't confirm something from the files, write "can't tell" and why. Don't count something as a gap because it "might" happen.
- Ignore style and refactors. Report only what would stop the worker or make a required test fail.
- For each gap give the **smallest plan fix** (for example "T975 also owns `tests/x.rs` solely to change the assertion at :120 from 1 to 0"; "add T906 to T633's deps"; "the prompt's `:787` anchor is now `:812`").
- Severity: **BLOCKER** (the worker must stop), **RED** (a required test fails without an unowned change), **MINOR** (a stale anchor or wording).

## Return

`PF10A.md.txt`:
- a summary table (task, verdict CLEAR / GAPS, count by severity);
- one section per task; each gap as severity, kind (1 to 7), evidence `file:line` plus the quoted line, why it breaks, smallest plan fix;
- for a CLEAR task, one paragraph saying what you checked;
- a final "can't tell" list.

If you run out of room, finish T975 completely before T633.
