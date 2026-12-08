# E2E-ISOLATE: each late journey on its own database and clock (draft, not committed)

Overseer experiment, 2026-12-08, local only (Postgres 16 on 127.0.0.1, shared `CARGO_TARGET_DIR`,
pre-installed headless shell through an untracked `tests/e2e/local.config.ts` that only sets
`launchOptions.executablePath`). Fake data only. Nothing pushed or committed.

## What the runs showed

| Run | Tree | Command | Result |
|---|---|---|---|
| 1 | T222-a9 + main | fresh DB; `npx playwright test --config tests/e2e/local.config.ts --project late --no-deps tests/e2e/j1_full.spec.ts` | PASS, 1.5 min (93 s wall) |
| 2 | T222-a9 + main | same, but 10 hits put on `portals.code_sends_per_ip:ip:127.0.0.1` for this and the next real hour once the table existed | FAIL at step 6 (`step6Pick`, j1_full.ts:501), page shows "We can't place the call right now. Calls stop at night and after a daily limit." |
| 3 | T851-a7 + main | fresh DB; `... --project late --no-deps tests/e2e/j2_full` | PASS, 7.4 min (8.9 min wall incl. rebuild) |
| 4 | origin/main | `scripts/e2e_late.sh` (all late specs) | j1_homeowner PASS 37 s, j3_operator PASS 171 s, j4_outage PASS 107 s |
| 5 | T222-a9 + main | `scripts/e2e_late.sh j1_full.spec.ts` | PASS, 96 s |
| 6 | T222-a9 + main | fresh DB; the Ci command `npx playwright test --config tests/e2e/local.config.ts tests/e2e` (main then late, one DB, one clock) | 291 passed, 2 failed in 9.1 min: j1_full at step 6 with the same "can't place the call" line; j3_operator step 3 ("This pick can't be confirmed anymore. Nothing was charged." instead of "Payment sent..."). `portals.code_sends_per_ip:alerted` had 3 hits for the hour (the limit tripped) |
| 7 | T222-a9 + main | `scripts/e2e_late.sh` (all 4 late specs) | all PASS: j1_full 92 s, j1_homeowner 36 s, j3_operator 165 s, j4_outage 106 s; 404 s total |

Cause of T222 step 6: `route_off_text` (app/portals/src/pick_flow.rs, the tapped call) returns
`CALL_UNAVAILABLE` when `send_admitted` refuses, and `send_admitted` counts `CODE_SENDS_PER_IP`
(10/hour, app/portals/src/limits.rs:34) on `real_now()`. Every `main` spec posts from 127.0.0.1, so
after `main` the bucket for the current real hour is full and j1_full's tapped call is refused.
Run 2 reproduces the exact line by seeding only that bucket; run 1 shows the journey itself is fine.

## The change (isolate.patch.txt)

- `.github/workflows/ci.yml`, E2e job: the journeys step runs `--project main` only; a new step
  (`!cancelled()`) runs `scripts/e2e_late.sh`.
- `scripts/e2e_late.sh [spec ...]` (new): lists the `late` project's files (`--list --reporter=json`,
  so the list stays in playwright.config.ts), and for each: `CREATE DATABASE <db>_late_<n>`, then
  `DATABASE_URL=<that db> npx playwright test --project late --no-deps --output test-results/late-<n> <file>`
  (globalSetup migrates it and makes a new scratch dir, so a new clock and new per-run secrets), then
  drops it. Any failure fails the script after all have run. `E2E_CONFIG` overrides the config.
- `tests/e2e/playwright.config.ts`: comment only.

Workers reproduce Ci with `scripts/e2e_late.sh j1_full.spec.ts` (needs DATABASE_URL to a role that
may create databases, and the askhava_app/askhava_migrator roles, as Ci's roles step makes).

## Cost and follow-ups

- Per journey overhead: one globalSetup (no-op cargo build, `server migrate` on an empty DB, start 4
  processes), about 5-15 s. Late total on main today about 5.3 min; with j1_full (1.5 min) and
  j2_full (7.4 min) about 14 min. The whole suite in one invocation took 9.1 min locally (run 6), so
  main + isolated late is about 20 min locally, inside the job's `timeout-minutes: 30`; check one Ci
  run before trusting that margin.
- The D-5998 workaround in j1_homeowner.spec.ts (deleting `core.rate_limit` rows) becomes
  unnecessary; leave it until this lands, then remove it in its own task.
- Needs a harness task (protected `.github/`), a `docs/decisions.md` entry, Opus review.
