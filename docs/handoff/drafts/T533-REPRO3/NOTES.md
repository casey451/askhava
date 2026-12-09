# T533 attempt-3 repro (helper, 2026-12-09 22:00-22:55Z, local only, nothing pushed or committed outside the worktree)

Tree: `/tmp/claude-0/wt-T533r3` = `refs/keep/T533-a3` (747645058d) + `git merge origin/main` (2766ff83; clean, only a hand-off file). Local commit only.
Env: Postgres 16 (pg_hba 127.0.0.1/::1 trust), `pgsetup.sh`, `CARGO_TARGET_DIR=/tmp/claude-0/target` + `target` symlink,
`cargo build -j 2 -p askhava-server --bins --features askhava-core/test-control`, `npm ci`, `npm run build`, stripe-mock v0.206.0
(GitHub release binary, Ci's tag) on 127.0.0.1:12111, untracked `tests/e2e/local.config.ts` (only `launchOptions.executablePath` =
`/opt/pw-browsers/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell`). Late runs:
`DATABASE_URL=postgres://askhava_ci@127.0.0.1:5432/askhava_ci E2E_CONFIG=tests/e2e/local.config.ts scripts/e2e_late.sh <spec...>`.
Wall-clock start of the runs: about 15:15-15:50 MST. Fake data only.

## Runs

| Run | Tree | Result | First failure |
|---|---|---|---|
| run1 | a3 + main, as is | 7 pass, J1 FAIL, J2 FAIL | J1: `journey proof: missing webLog capture` (journey_proof.ts:227 via spec :408). J2: Confirm shows "This pick can't be confirmed anymore. Nothing was charged." (j2_full.ts:271 via spec :586) |
| run2 | + journey_proof opt-in, spec opts in; DIAG prints | J1 FAIL, J2 FAIL | J1 now passes proveJourney, closingChecks, zeroTexts; fails at `scan()` (spec :51) seen 51 vs navigations 49. J2: same Confirm refusal, DIAG-B below |
| run3 | + J2 before J1; DIAG on scan | J2 FAIL, J1 FAIL | J2 Confirm now passes; J2 fails `expected log activity missing` (spec `logs` :338, postRelease worker capture). J1: scan 51 vs 49; the 2 extra documents are two `GET /b/jobs/1002` answered 401 text/html |
| run4 | + scan counts non-redirect HTML; DIAG on worker tasks | 8 pass, J2 FAIL | J2 worker marker (cause 4). J1 PASS |
| run5 | final spec (DIAG removed) | **9/9 PASS** (2.5m) | |
| run6 | final; `e2e_late.sh j1_j2_web_email.spec.ts j1_full.spec.ts j2_full.spec.ts` | **all 3 PASS** (134 s, 97 s, 450 s) | |
| jp | final; empty DB; `npx playwright test --config tests/e2e/local.config.ts --project=main tests/e2e/journey_proof.spec.ts` | **24/24 PASS** incl. new D-6923 control | |
| static | `npx tsc --noEmit -p .`; `npx eslint` on the 3 changed files | clean | |

Not run: the new control against unpatched journey_proof.ts (must-fail-first; it would not compile, 5th argument), the a11y projects, the
rest of the main project, cargo tests. Only one full pass of the web spec after the fix plus one in run6 (2 passes, both at 15:30-15:45 MST wall).

## Confirmed causes

1. (a) CONFIRMED. `tests/e2e/journey_proof.ts:226-229` (T955's file) requires a preRelease capture of every surface in `SURFACES`, including
   `webLog`; D-6923 says web-and-email journeys have no keyed-web marker, so the spec (which only captures the worker log, `logs()` :338)
   stops at "journey proof: missing webLog capture" (run1, J1). With the opt-in, J1 passes `proveJourney` and the planted controls (run2).
2. (b) CONFIRMED, cause refined: it is not the app-clock age of the check but real time vs app clock. `licensing.license_check.checked_at`
   is `DEFAULT clock_timestamp()` (`migrations/0050_licensing_imports.sql:55`); the inserts (`app/licensing/src/service.rs:311`, `:353`) do
   not set it, so it is the DB's wall clock. Confirm compares it with the app clock minus 24 h (`app/picks/src/confirm.rs:164`,
   `app/licensing/src/service.rs:380`). Run2 DIAG at J2's Confirm: app clock `2026-12-11T00:05:19Z`, wall `2026-12-09T22:19:50Z`,
   checks `2026-12-09 22:18:51 list 2026-12-09 active; 2026-12-09 22:19:05 list 2026-12-10 active`, so the fresh ROC run of D-6927 (d)
   happened (list day 12-10) but its `checked_at` is 25.8 h behind the app clock. J1 had moved the clock ~3 h (J2 start app 01:07Z vs wall
   22:18Z); J2's own `freshRoc` (to next 6 a.m., then 8:30) plus `digestSlot` (to 5 p.m.) did the rest. Run3 (J2 first): at Confirm app
   `2026-12-10T00:05:19Z`, check `2026-12-09 22:22:44` (1.7 h), Confirm accepted.
3. NEW (T533's own): `scanDocuments` (spec :46) counts only status-200 navigations, but the init script reports every rendered document;
   J1's card link `GET /b/jobs/N` renders a 401 HTML sign-in page twice, so seen 51 vs navigations 49 (run3 DIAG). J2's path also renders
   a 401 and a 422 HTML page.
4. NEW (T533's own): the postRelease worker marker is the newest done `messaging.business_notice` task with `payload->>'job'` = the job
   (spec :333). The release notice's payload names the pick, not the job (`{"to":[..],"pick":..,"values":{"job":1001},"template":"release_notice"}`,
   run4 DIAG). J1 passed only because its other-quoter notice carries the job; J2 (one quoter) found only its pre-release card notice
   (task 221, outside the range) and failed. The webProof poll (`count != 0`) was already satisfied by that pre-release notice.

## Patches

- `journey_proof.patch.txt` (against origin/main 2766ff83; T955's files, so a harness task): `proveJourney(fake, run, want, got, options = {})`;
  `options.narrowed` may hold only `"webLog"` (`NARROWABLE`; anything else throws "invalid narrowed surface"); a narrowed surface skips only
  the positive preRelease presence check; every supplied capture is still scanned. Default (no options) unchanged, so SMS journeys still
  need a webLog capture (j1_full, j2_full pass in run6). New control in `journey_proof.spec.ts`: missing webLog fails without opt-in, passes
  with it, a missing workerLog still fails with it, a wider narrowing is refused, a planted phone in a supplied webLog still fails.
- `T533-spec.patch.txt` (against refs/keep/T533-a3; +44 -35, mostly the moved J1 test): `WEB_EMAIL = { narrowed: ["webLog"] }` passed to
  both `proveJourney` calls (webProof and `planted`); J2 test moved before J1 with a comment (cause 2); `scanDocuments` counts every
  main-frame HTML navigation that is not a redirect (`status < 300 || >= 400`; stricter: error pages are now counted and scanned too);
  `ofJob(j)` = tasks whose payload names the job or the pick, used by `logs()`; the webProof poll waits for a done business notice of the
  pick (post-release only). No assertion removed.

## Residuals

- Cause 2's ordering fix is time-of-day dependent. J2 first (fresh clock, first ROC slot within 1 h of start, `app/licensing/src/daily_lists.rs:247-253`,
  retry 1 h) leads real time at Confirm by about (next 5 p.m. digest slot - start) + about 65 min (digest to Confirm in run3 DIAG). Started
  between about 16:00 and 18:05 MST (23:00-01:05Z; the ROC slot or start lands at or after 5 p.m., so the digest move goes to the next day's
  5 p.m.), the lead reaches 24 h and Confirm would be refused again. Arithmetic only, not reproduced (would need a clock-offset hook).
  J1 second passed here (lead about 1-3 h at its start). The robust fix is an app predecessor: the license-check inserts bind `checked_at`
  from the injected clock (same family as D-6925/T692); production has one clock, so no behaviour change. That is outside T533.
- Cause 1's narrowing is D-6923's residual (T958 must add a journey-attributable web-log line).
- J2's HOLD/Away/BUSY/PAUSE: passed within run5/run6 as the spec drives them (whatever links the mail offered); not inspected further.

Follow-up (Fable): the reorder is dropped; a new build task binds `checked_at` to the app clock. `T533-spec.patch.txt` now keeps J1 first (+10 -6, every other change kept); the reordered version is `T533-spec-reordered.patch.txt` (the one run5/run6 passed).
The J1-first variant passed only `npx tsc --noEmit -p .` and eslint; its e2e was NOT run (J2's Confirm fails on the licence clock until that app task lands).
