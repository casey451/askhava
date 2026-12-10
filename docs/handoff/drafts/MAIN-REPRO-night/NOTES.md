# NIGHT-REPRO: j1_full_variants "pipe burst" not_covered at night (helper, 2026-12-10 07:01-07:25Z = 00:01-00:25 MST, local only)

Tree: `/tmp/claude-0/wt-night` = detached origin/main 4b4ff50 (left clean; untracked local.config.ts and the built .js only; `target` symlink removed).
Env: T533-REPRO3 recipe (Postgres 16 trust, pgsetup.sh, shared target, npm ci + build). stripe-mock not started (the e2e uses the stand-in Stripe on :4010; running the
downloaded binary was refused by the permission classifier; not needed for this spec). Fake data only.

## Runs (`E2E_CONFIG=tests/e2e/local.config.ts scripts/e2e_late.sh j1_full_variants.spec.ts`)

| Run | Tree | Start (app clock) | Result |
|---|---|---|---|
| run1 | main + DIAG | real 00:06 MST | 3/3 PASS (start date = post-`daytime` date) |
| run2 | main + DIAG + local clock move to 21:00 MST before pipe burst's seed | 21:00 MST | pipe burst FAIL `not_covered` vs `coverage` at :197, exactly as Ci; AC died PASS; Spanish PASS |
| run3 | fix + clock move for both urgent cases | 21:00 MST | both urgent PASS; Spanish FAIL ledger (artifact, below) |
| run4 | fix + clock move for pipe burst only | 21:00 MST | both urgent PASS; Spanish FAIL ledger (artifact) |
| run5 | fix.patch only | real 00:15 MST | **3/3 PASS** |
| run6 | run4 + ledger DIAG | 21:00 MST | urgent PASS; Spanish ledger DIAG below |
| static | fix.patch | | `npx tsc --noEmit -p .` clean; `npx eslint tests/e2e/j1_full_variants.spec.ts` clean |

## Cause (CONFIRMED, test-side)

- `candidate()` (spec :170-187) inserts the first ROC `list_import` dated the Arizona calendar day of the start clock, and puts the candidate's licence on it.
- `start()` calls `daytime()` (j1_full.ts:149-153): from 20:00-07:59 it jumps to the next 8:30 a.m. From 20:00-23:59 that is the NEXT day.
- The queued `licensing.daily_lists` task (first hourly slot) then runs and records the fixture ROC list for `list_day` = Arizona day of the latest 6 a.m.
  (app/licensing/src/daily_lists.rs:237-242, D-3416), a new list dated the next day that lacks the candidate's licence (run2 DIAG: imports roc 12-10 and 12-11;
  candidate's agency_record only on 12-10; its daily check `not_listed` on 12-11).
- Coverage: `pair_coverage` (app/quotes/src/card_pool.rs:163-182, INT-017/INT-032, any-age freshness) -> `one_business` -> `holding` -> `holder_for`
  (app/licensing/src/holder.rs:224-243) -> `active_classes` (holder.rs:245-258, D-2743) reads classes only from the latest ROC list by list_date -> none ->
  `Coverage::NotCovered` (app/quotes/src/rules.rs:158-196) -> template `not_covered`.
- Case 2 passes because its candidate attaches to the newest list (`li` CTE, ORDER BY list_date DESC), which is by then the next day's list. Daytime starts never move the date;
  00:00-07:59 starts move within the same day, so the daily run's list_day equals the candidate's date and the import dedupes (UNIQUE source,list_date).
- Failing window: spec start 20:00-23:59 MST (03:00-06:59Z). Matches Ci 05:55Z and 06:00Z, local 20:40 MST; passes at 17:47 and 00:06 MST.
- The app is right (LIC-007: the latest list decides).

## Fix

`fix.patch` (tests/e2e/j1_full_variants.spec.ts, +5 -1): `await daytime(control)` before `candidate(...)`, so the candidate is seeded on the day `start` would move to
(start's own daytime is then a no-op). Owner: T852 (`owns` tests/e2e/j1_full_variants.spec.ts), so a harness task or a plan fix giving it to a task.
T709 (claude/task/T709-license-check-app-clock) does NOT fix this: it only stamps `license_check.checked_at` from the app clock; `active_classes` still reads only the latest list.

## Residual seen only under the forced clock (not Ci)

Runs 3, 4 and 6: Spanish `closingChecks` j1_full.ts:900 ledger `charge:2500` vs stand-in `charge:2500,processing-fee:102`. Run6 DIAG: the reconcile ran at app 2026-12-17T15:30Z,
DB/real clock 2026-12-10 07:19Z; it reads charges created since now less LOOKBACK 7 d (app/payments/src/reconcile.rs:41-43, :95). The stand-in charge was made on the real clock,
7 d 8 h behind, so it falls outside the window. That happens because my forced 21:00 start left the app clock about 32 h ahead of the database. On Ci at night the gap is about 9.5-12.5 h, so the total stays under 7 d and Spanish passed on Ci at 05:55Z.
Run2 passed Spanish under the same forced start, which this does not explain. It is the same family as D-7021 (the app clock against the real clock). Margin on Ci is only about 4-7 h.
