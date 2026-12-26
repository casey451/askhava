# Grok job GROK-PF6: pre-claim plan-gap audit of 18 late-stage tasks

## Why this matters

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16; a Cargo workspace, one crate per module under `app/`) is built by Claude workers. Each worker gets one task prompt (`kit/prompts/T###.md`) and may change **only the files the prompt lists under "Files you own"**, plus a short list of shared paths the prompt names.

When the work needs a change in a file the task doesn't own, the worker stops with a `PLAN GAP:` report, and that attempt (often 8–15 million tokens) is wasted. Examples from this week:

- **T994** added email templates with new placeholders (`job_type`, `town`, `fee`). A test it didn't own, `app/messaging/src/tests/template_registry.rs`, renders every template with a fixed `VALUES` list that lacked them. Blocked after 12M tokens.
- **T545** changed what the web chat queues. A test owned by a later task, `tests/integration/tests/guarded_enqueue.rs:374`, still asserted the old outbox row. Blocked after 14M tokens.

Your job is to find gaps like these **before** the tasks start, so the plan can be fixed first.

## What you have

`repo/` is a snapshot of branch `claude/plan-grok-pf5a` (commit `cb6c29c`, December 6, 2026: `main` plus plan PR #1884), including `docs/build-readiness.md` and `docs/governance.md`:

- `app/`, `tests/`, `migrations/`, `Cargo.toml`;
- `docs/spec/` (requirements), `docs/test-design.md` (TD rows), `docs/architecture*`, `docs/code-docs.md`;
- `kit/tasks.json` (every task: `owns`, `deps`, `reads`, `budget`, goal, acceptance);
- `kit/prompts/T###.md` for the 30 tasks below, and the drafts their prompts cite, under `docs/handoff/drafts/`.

All data in it is fake.

## The 18 tasks

T126, T235, T159, T395, T141, T142, T136, T242, T237, T238, T239, T171, T140, T511, T507, T508, T512, T552

These are the stage-5 cleanup (T126), the end of stage 6 (money war game, launch checklist, Gate C preconditions, handover pack, stage-6 cleanup, the Railway journey run, the war games and their review, the cold-start drill, the final audit) and the docs-compaction tasks. Many depend on tasks not done yet; judge each against the plan as written (its `deps` in `kit/tasks.json`), and say "depends on T### not yet built" rather than calling a missing future file a gap when a dependency owns it. For the docs-compaction tasks, check especially that no cited `path:N` line elsewhere in the tree would move (T499's rule, now limited to the files the map names), and that their size targets are reachable.

## For each task, check

1. **Unowned code the change must touch.** Read the goal and acceptance, then find every caller of each function, type, enum variant, template key or table column the task adds, removes or changes the signature or meaning of. Search the whole `app/` and `tests/` tree.
   - Any caller in a file the task doesn't own (and that isn't a listed shared path) is a gap.
   - New enum variants break exhaustive `match`es elsewhere.
   - New template placeholders break registry tests that render every template.
   - New NOT NULL columns break other crates' inserts and test fixtures.
   - New required settings keys break config tests.
2. **Unowned tests that assert the old behaviour.** Find tests in other files whose assertions will become false once the task's goal is done: outbox counts, page text, row counts, error variants, status codes, "N tests pass" fixtures. Quote the test name and line.
3. **Ordering.** Two tasks owning the same file must be ordered by `deps` (transitively). Also flag:
   - a task whose goal relies on code another task in this list adds, but which isn't in its `deps`;
   - a migration numbered at or below one from a task that runs earlier.
4. **Fixtures that can't exist.** A test the prompt requires whose setup needs something the codebase has no path to create through owned files or public APIs. Examples: no eligible business for a ZIP; a template that doesn't exist; a fake adapter mode that isn't implemented.
5. **Contradictions** between the goal, the acceptance, the cited TD rows and spec sentences, the cited drafts, and the current code (a line number or function name the prompt cites that no longer matches).
6. **Rule traps:**
   - raw `sqlx::query*` or a cross-schema query in any `app/` file, tests included (forbidden);
   - a function the task must grow past 50 lines;
   - a needed new crate dependency not already in the workspace.

## Rules for your answer

- **Evidence or nothing:** every gap names `file:line` in this snapshot and quotes the relevant line(s). If you can't confirm something from the files, write "can't tell" and why. Don't guess, and don't count something as a gap because it "might" happen.
- Ignore style opinions and refactors. Report only things that would stop the worker or make a required test fail.
- For each gap, give the **smallest plan fix**, for example:
  - "T851 also owns `tests/x.rs` solely to change the assertion at :120 from 1 to 0";
  - "add T906 to T222's deps";
  - "the prompt's `:787` anchor is now `:812`".
- Severity:
  - **BLOCKER**: the worker must stop.
  - **RED**: a required test fails without an unowned change.
  - **MINOR**: a stale anchor or wording.
- Fake data only in anything you write.

## Return

1. `GROK-PF6.md`:
   - a summary table (task, verdict CLEAR / GAPS, count by severity);
   - then one section per task with gaps, each gap as: severity, kind (1–6 above), evidence `file:line` plus the quoted line, why it breaks, smallest plan fix;
   - for a CLEAR task, one line saying what you checked.
2. Optional: `GROK-PF6-crosscheck.md` for anything that spans several tasks (two tasks both changing the same behaviour, a shared fixture several tasks need).

Take your time; thoroughness matters more than speed. If you run out of room, finish tasks in list order completely rather than skimming all 18; the first ten matter most.
