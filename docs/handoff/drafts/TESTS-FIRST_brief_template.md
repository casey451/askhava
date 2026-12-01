# TESTS-{N}: write the test files for {TASKS} ahead of their claims (Laftly)

## Background
Laftly is a Rust service (Axum, SQLx, PostgreSQL 16; one crate per module under `repo/app/`). Claude builds it task by task from `repo/kit/tasks.json`; each task's prompt is `repo/kit/prompts/T###.md`, and its pre-claim draft (if any) is `repo/docs/handoff/drafts/T###.md`. To make each Opus worker's attempt shorter and safer, you write the task's **test files** ahead. The worker then checks them, runs them, and makes them pass. `example/` shows a delivered job and its run results; match that quality.

## The job
For each task in {TASKS}: write the **complete test file(s) at the exact test paths in its `owns`**. The tests must assert what the task's goal, acceptance and TD rows (`repo/docs/test-design.md`) require.
- One test per requirement or vector, named after it.
- Positive and negative controls.
- Pins for behaviour that must not change.
- **Edits to an existing owned test file:** give the full new file, keep every existing test unchanged, and add new tests at the end.
- **Driving the real path:** use the real path (routes, services, the database) exactly as existing tests in the same crate or folder do: harness, fixtures, stand-ins, clock, `#[sqlx::test(migrator = ...)]`, and `#[path]` includes.
- **No new private functions:** only public APIs existing tests use. A vector that needs a seam the task must add is written as far as possible and marked `// BLOCKED: <reason>` (never `#[ignore]`).
- **Races:** use barriers or observed database locks, never sleeps, and test both orders.
- **Fake data only:** names like Zelda, "12 Test St", +1928555 then 01xx, `@example.invalid`. No plaintext contact values in assertion messages.
- **Style:** rustfmt; functions under 50 lines; `//!` header naming the task, TD rows, decisions and "fake data only"; `///` on every function.

## Output
1. Every file, complete, at its path, attached in one zip.
2. A table with columns task | test fn | requirement or vector | path driven | expected | notes (BLOCKED reasons, assumptions).
3. Anything ambiguous in the task text, with the line.

## Rules
Use only this package; say "can't tell" rather than guess; don't change non-test files.

## Hard rules learned from earlier batches (sqlx 0.9)
- `sqlx::query`, `query_scalar` and `query_as` take only `&'static str`. Never build SQL with `format!`, `.replace` or concatenation; fixed literals with `$1`, `$2` binds only. A helper taking SQL takes `sql: &'static str`.
- Never use `sqlx::AssertSqlSafe` (the repo forbids it).
- A fault-injection trigger that needs a value reads it from a small table the test creates; the trigger function itself is a fixed string.
