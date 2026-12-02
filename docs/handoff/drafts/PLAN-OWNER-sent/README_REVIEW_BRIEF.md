# PLAN-OWNER: turn the confirmed CR-OWNER findings into exact plan edits (Laftly)

Read this whole file first and follow it exactly.

## Background

Laftly is a Rust home-services introduction service built by AI workers from a locked plan (`repo/kit/tasks.json`, prompts `repo/kit/prompts/`, rulings `repo/docs/decisions.md`). All data is fake. Your CR-OWNER review found O01 to O07 in the owner portal (`input/21d8f114-CR-OWNER-findings.md`). Your TESTS-OWNER tests were run on main by the overseer: **all seven files compiled; 14 controls green and 17 reds, every red failing on its safe-behaviour assertion** (`input/to-run-results-on-main.txt`; the test files are under `input/tests/` at their repo paths). So O01 to O07 are confirmed.

`repo/` is main plus pending plan change D-6334 (T966 to T972). Task ids T975 to T981 are reserved for the web-chat fixes (`example/` shows that plan and Fable's rulings on it: those fixes went to **stage 6** as Gate C blockers, because stage 5 must finish by Dec 3 and nothing is live before Gate C).

## Your job

Produce plan edits that fix O01 to O07, like the web-chat plan in `example/`:

- New fix tasks starting at **T982**, grouped by the code they change (at most 10 files / 600 lines for build, 14 / 800 for harness; goal at most 5,500 characters). Each owns the code to change plus its `owner_o0N_*.rs` test file; the test is copied in from `docs/handoff/drafts/TESTS-OWNER/<file>.txt` (the overseer files them there) as an acceptance pointer; never weaken an assertion; "run the copied tests unchanged before the fix and record the reds".
- Default placement: **stage 6, phase 2** (like the web-chat fixes), ordered after every open task that owns the same files and before T237 (Gate C). Say in a question if any finding must be stage 5 instead.
- A migration needs a number by serial position (`repo/scripts/validate_tasks.py` `serial_order`); planned numbers up to 0237 are taken or reserved (web-chat fixes 0226 to 0228, later stage-6 owners 0229 to 0237; see `example/`); give a renumber list if needed, or avoid a migration.
- Use decision number **D-XXXX** (the overseer assigns it).
- Real policy choices go in a questions file, at most 4, each with evidence, options and your recommendation (for example O07: what counts as an intentional digest acknowledgement; O05: what date rule makes provider terms valid; O02: idempotency key source).

## Output

`PLAN-OWNER-edits.json`, `PLAN-OWNER-new-tasks.json` (full entries in the exact shape of existing tasks), `PLAN-OWNER-renumber.json` (if needed), `PLAN-OWNER-questions.md`, `D-XXXX.md`, `CHECKS.md` (per task: owns, files/lines, goal chars, deps; then `python scripts/validate_tasks.py` output on a copy of `repo/` with your edits applied and a temporary decision number, or say you couldn't run it).

## Rules

Use only the package; "can't tell" instead of guessing; never cite `app/server/src/lib.rs`, `main.rs` or `tests/a11y/page_states.ts` by line; never weaken a test or narrow a privacy, money or consent proof.
