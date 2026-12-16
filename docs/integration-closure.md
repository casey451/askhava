# Integration-closure register

**Status:** started November 6, 2026 (D-1760). **Read by:** `scripts/stage_exit.py` and by every plan-change session.

One row per cross-module handoff: a piece of work one task or decision passed to another module or a later task. This is not a second task graph. Owners are task ids from `kit/tasks.json`; a row is closed only by a plan change that names the merged commit or pull request and the test that proves it. A decision note naming a future task is not closure.

**Rule (T265, D-1760).** A row whose area is `security`, `money` or `privacy` and whose status is not `closed` is judged at stage N only when every owner task it names has a `stage` at or below N in `kit/tasks.json` (the runner re-runs every earlier stage's exit on each claim, so a row may only hold the stage its owners belong to). A judged row fails when it names a task id missing from `kit/tasks.json` or only tasks that are DONE or SKIPPED. A row with no owner (`none`) fails at every stage. A `closed` row with no evidence fails too. Rows of other areas are printed and never fail. When an owner task merges, the overseer's next plan change either closes the row with its evidence or names a new owner.

Columns: **Owner** is one or more task ids separated by commas, or `none`. **Status** is `open`, `tracked` (a non-gating improvement watched by its owner) or `closed`. **Evidence** is `-` until closed.

Each row's Decision or finding column names the decision or audit that added it.

| ID | Handoff | Decision or finding | Producer | Consumer | Area | Owner | Test | Status | Evidence |
|---|---|---|---|---|---|---|---|---|---|
| IC-23 | The AI reading wired into intake: the AI endpoint settings and the real Claude client (T298); the client built once per process and T236's intake caller called from the text and web-chat paths (T299); the wiring meets AI-029 (the inbound-text webhook commits before any AI call, no connection held across the provider call) and adds its tests; the AI writing calls moved to IC-53 (D-2065) | D-990, D-1198, D-2038, D-2065 | ai, adapters | intake, server | ai | T298, T299 | TD-AI-23, TD-AI-24, TD-AI-25 | open | - |
| IC-28 | Worker lease as at-least-once execution: lease loss during a vendor call | audit improvement 2 | core tasks | every vendor effect | reliability | T237, T140 | - | tracked | - |
| IC-29 | Size bounds on trusted vendor responses (`exchange` reads whole bodies) | audit improvement 4 | vendors | adapters | reliability | T131, T132 | - | tracked | - |
| IC-30 | Full journeys under the restrictive app role and the shipped image | audit improvement 6 | deploy | every module | reliability | T140, T121 | - | tracked | - |
| IC-31 | Stale module guides ("not here yet" lines) repaired as work closes | audit improvement 5 | every task | next sessions | docs | T100, T126, T142 | - | tracked | - |
| IC-35 | Lock this register in `kit/plan.lock` (step 1: `LOCKED_FILES` in `scripts/check_plan_lock.py` on `main`; step 2: rewrite the lock) | D-1760 (2), D-1788 | plan changes | Governance check | governance | none | - | tracked | - |
| IC-36 | After T267 merges: drop `tests/a11y/fixtures.ts` from `shared_paths` and `ALLOWED_SHARED` in one plan change (`tests/a11y/page_states.ts` is already shared, D-1788) | D-1788 | T267 | kit/tasks.json, scripts/validate_tasks.py | governance | none | - | tracked | - |
| IC-98 | Opt-out listings re-keyed to the active `VAULT_INDEX_KEY` version before an older one is retired (PRIV-024, CON-035): `record` lists a number only under the versions configured when it opted out, so without a re-keying run a leaked index key version can never be retired | D-4748, D-4418, D-079 | messaging suppression list, privacy vault phones | key rotation (operator), messaging `send_checked` | privacy | T743 | - | open | - |

Closed rows: docs/archive/integration-closure-closed.md
