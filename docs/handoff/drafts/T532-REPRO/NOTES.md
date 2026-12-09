# T532 Ally repro (helper, 2026-12-09, local only, nothing pushed)

Tree: /tmp/claude-0/wt-T532repro at bdf638e (PR #1992 head). Env as Ally (a11y.yml): empty askhava_ci DB before each run (webserver.ts migrates), `cargo build -p askhava-server --bins --locked --features askhava-core/test-control`, `npm ci --ignore-scripts && npm run build`, CI=true, untracked tests/a11y/local.config.ts (base config + launchOptions.executablePath = /opt/pw-browsers/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell). Ally needs no stripe-mock (Stripe is the stand-in on :4010).

## Runs (`npx playwright test --config tests/a11y/local.config.ts --project=late --no-deps ...`)

| Run | Files | Result | First failure |
|---|---|---|---|
| a control | j3_keyboard | PASS (3.0m) | none |
| b | j_full_keyboard + j3_keyboard | j_full 3/3 PASS, j3 FAIL | j3.ts:220 paidPick (from step3Refund :226): got "This pick can't be confirmed anymore. Nothing was charged.", identical to Ci |
| c | whole late project (j_full, j3, j4) WITH j3.ts fix | 5/5 PASS (15.4m) | none |
| d | j3_keyboard alone WITH j3.ts fix (fresh clock) | PASS (2.7m) | none |

Full Ally run (main + late) not run (about 40 min of main specs; the main project does not advance the clock, D-3892).

## Cause: CONFIRMED (hypothesis right, mechanism = stale license check, not the window)

DB after run b: j3's seeded pick `picked_at` 2026-12-09 09:38 (DB now()), `status=cancelled`, `end_reason=ineligible`, `ended_at` 2026-12-16 00:03 (app clock, about 6.6 days ahead after J1+J2); its business's only `licensing.license_check.checked_at` = 2026-12-09 09:38.
- tests/e2e/j3.ts:216 `seedPick()` with no `at`, so tests/e2e/keyed.ts:161-162 and ownerSql :142-143 stamp the new business's ROC check at DB `now()`.
- Confirm press re-check: app/portals/src/confirm_moves.rs:122-146 `recheck` -> `verdict` -> app/picks/src/confirm.rs:216 `fresh_active(.., now)` with now = app clock; confirm.rs:158-172 requires a check under 24 h old (DAILY_FRESH) -> `Refusal::License` -> pick ended `ineligible` -> `ChargeOutcome::MovedOn` -> app/portals/src/confirm_pay.rs:344-346 "can't be confirmed anymore".
- Where the clock is left: J1/J2 full advance it days (quiet-hour and digest-slot jumps, j1_full.ts/j2_full.ts advanceClock; the spec's own rocCheckedNow doc, tests/a11y/j_full_keyboard.spec.ts:200-215, already notes the clock is "days past the database's now()"). j4_keyboard survives because j4.ts dates its seeds by the app clock (D-3889).
- Same latent fault in step4FeeMode's `after` pick (j3.ts:321, expects WAITING). The "j2_keyboard" failure the worker saw was not reproduced or investigated (not in the late project).

## Candidate fix (verified by runs c and d): /tmp/claude-0/t532repro-j3fix.patch

tests/e2e/j3.ts only (+3 -3): `seedPick({ at: await j.control.now() })` in paidPick (:216) and step4FeeMode's `before` (:313) and `after` (:321), as step5 already does at :405. j3.ts is NOT T532's file (last touched by T567; shared with the e2e j3_operator journey, where app clock == real time so behaviour is unchanged), so this needs a harness task (or a plan fix giving T532 that file, per the "edits a test an earlier task owns must be harness" rule).
Alternative not verified: reorder LATE in tests/a11y/playwright.config.ts (owned by T536) to put j_full_keyboard last. Nothing in T532's own spec can fix it, since the stale row is seeded inside j3.ts.

Local leftovers (untracked, not deliverables): tests/a11y/local.config.ts, built .js files, `target` symlink. Tracked j3.ts change reverted.

## Note added with D-6979 (plan change)

The patch (`j3fix.patch.txt`) was made on bdf638e, before T970 merged. On main, T970 routes those three seeds through `seedFor(j)` (`tests/e2e/j3.ts:218`, `:317`, `:325`), which already forwards an instant (`:410`, `:486`), so the same fix is `seedFor(j, await j.control.now())` at those three calls. T695 lands it; that form has not been run yet.
