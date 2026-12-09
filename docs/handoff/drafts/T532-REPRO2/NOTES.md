# T532 Ally J1 "intake_reminder" failure: repro notes (helper, 2026-12-09, local only, nothing pushed)

Tree: /tmp/claude-0/wt-T532r2 at refs/keep/T532-a4 (ff275b2). Env as in Ally (empty askhava_ci DB, test-control build, npm ci + build, CI=true, local.config.ts with the Chromium path). Local-only hooks in tests/e2e/webserver.ts (now reverted; saved as /tmp/claude-0/wt-T532r2-repro-hooks.patch): LOCAL_CLOCK_AT (start offset in the clock file), LOCAL_SLEEP (wait after start-up), LOCAL_STORE_ROC (j2.ts storeRocList's exact SQL with a given day).

## Runs (late project, --no-deps, j_full_keyboard.spec.ts)

| Run | Conditions | Result |
|---|---|---|
| 1 | empty DB, real clock (08:29 MST) | web-chat + J1 PASS |
| 2 | app clock 07:58 MST, ROC slot 08:00 runs before J1 (08:01) | PASS |
| 4 | main + late (J1 only), app clock 07:48 MST like Ci | PASS (j2_keyboard seeded Dec 9 UTC, app day Dec 10, so no clash) |
| 5, 6 | as run 2 plus the j2 one-row ROC list on the app's day | FAIL x2, identical to Ci (extra intake_reminder at j1_full.ts:145 from step2Zip) |
| 7 | as run 5, with the spec fix | PASS |
| 8 | as run 5, with the fix, whole file (web-chat, J1, J2) | 3/3 PASS (12.2m) |

## Cause: CONFIRMED. A main-project ROC seed, a skipped import, then a one-day clock jump after J1's request exists

1. Main project, j2_keyboard.spec.ts (14:52Z in Ci, before the worker's first ROC slot) calls tests/e2e/j2.ts:31-37 `storeRocList()`. With no ROC list yet it stores a one-row list (ROC100001 only) dated DB `current_date`, Dec 9.
2. The worker's 08:00 MST run (worker started 07:48, first slot app/licensing/src/daily_lists.rs:279-283) has list day Dec 9. The import hits `ON CONFLICT (source, list_date) DO NOTHING` (app/licensing/src/service.rs:150-156) and records nothing, then queues the next run for 06:00 the next day (daily_lists.rs:552-563).
3. J1, j1_full.ts: `start()` (:162) opens the request at 08:01:18, and its INT-019 reminder is due at 08:01:18 the next day (app/intake/src/handlers.rs:150-158, `texting_window(timer_from + 24h)`). Then `seedHvac` -> `importRoc` (:212-224): `importedDay()` is empty (the latest ROC day, Dec 9, has no ROC222392), so the clock jumps to the 06:00 Dec 10 run. Then `daytime()` (:149-153, D-6849) moves it to 08:30 Dec 10, past the reminder. The worker queues intake_reminder, and step2Zip's `say` sees it.
Hypothesis (b) is right in a narrower form. The failure needs j2's seed to take the worker's first list day, and J1 to start between 08:00 and 08:30 Arizona. That explains Ci at 08:01 MST, and why the 08:40Z run and the worker's --no-deps runs passed (no j2 seed). Hypothesis (a) is ruled out: no other test uses +19285550160, and the reminder is J1's own.

## Fix verified (runs 7, 8): T532's own file only

/tmp/claude-0/wt-T532r2-fix.patch, tests/a11y/j_full_keyboard.spec.ts (+3): `await j1.importRoc(control);` before `j1.start(...)` in the J1 test. The jump now lands before the request exists, and seedHvac's own importRoc does nothing. tsc --noEmit and eslint are clean. T532 owns this file.
Root-cause alternatives, not tried, both owned by other tasks so they would need a harness task: j1_full.ts `start()` calls `importRoc` before opening the request (j1_full.ts, which the e2e journeys share), or j2.ts `storeRocList` stops claiming the worker's list day. The same shape may affect the E2e job's j1/j2 journeys (not checked).
