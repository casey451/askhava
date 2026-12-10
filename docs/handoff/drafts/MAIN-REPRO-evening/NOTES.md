# MAIN-REPRO-evening: main's late failures after ~23:45Z (helper, 2026-12-10 01:25-04:00Z, local only)

Tree: `/tmp/claude-0/wt-mainrepro` = detached `origin/main` 215005ff (left clean; untracked local configs, `target` symlink, built .js only).
Env: T533-REPRO3 recipe (Postgres 16, `pgsetup.sh`, shared target, `npm ci && npm run build`, stripe-mock :12111, untracked
`tests/e2e/local.config.ts`; `tests/a11y/local.config.ts` = base + executablePath, and for runs 6+ the browser's env without
`LD_PRELOAD`/`FAKETIME*`). Wall clock at the start was 18:23 MST, already past the failing hours, so the evening was replayed
with libfaketime 0.9.10 (installed locally): `LD_PRELOAD=.../libfaketime.so.1 FAKETIME=<-secs> FAKETIME_DONT_FAKE_MONOTONIC=1`
on the test tree, and the same `LD_PRELOAD/FAKETIME` lines in `/etc/postgresql/16/main/environment` (restored after; backup
`pg-environment.orig`), so DB, app and test share one shifted wall clock as on Ci. Fake data only.

## Runs

| Run | Tree | Fake wall (MST) | Command | Result |
|---|---|---|---|---|
| 1 | main | 17:28 | `DATABASE_URL=postgres://askhava_ci@127.0.0.1:5432/askhava_ci E2E_CONFIG=tests/e2e/local.config.ts scripts/e2e_late.sh j1_full.spec.ts` (FAKETIME=-3600) | FAIL, `expected email absent after 20 drain runs`, j1_full.ts:373 via step5Quotes :475, identical to Ci |
| 2 | main + DIAG in `mail()` | 17:30 | same | FAIL, same; DIAG below |
| 3 | main + `j1_full-cardDay.patch.txt` | 17:33 | same | **PASS** (3.3m) |
| 4 | main + DIAG scan | 18:20 | `run_a11y.sh <log> tests/a11y/j4_keyboard.spec.ts` (= `CI=true npx playwright test --config tests/a11y/local.config.ts --project=late --no-deps ...`), browser faked | PASS (13.8m; faked browser is slow) |
| 5 | main + DIAG scan | 17:50 | `run_a11y.sh <log>` (whole late project), browser faked | J1 keyboard FAIL (same digest error, test-results error-context); J2 killed by 25-min timeout (faked browser too slow); aborted |
| 6 | main + cardDay patch + DIAG scan | 17:50 | same, browser NOT faked | web-chat, **J1 keyboard PASS**, **J2 keyboard (paid + no-charge closing proof) PASS**, j3 PASS, j4 FAIL at j4.ts:359 `setup: the first press opens the intent` (declined expected, got sent); no real sentinel DIAG hit |
| 7 | main + cardDay patch | real 20:40 | `scripts/e2e_late.sh j1_full.spec.ts j1_full_variants.spec.ts` | j1_full PASS (1.5m); j1_full_variants `pipe burst` FAIL (`not_covered` vs `coverage`, spec :197); the other 2 PASS |
| static | cardDay patch | | `npx tsc --noEmit -p .`; `npx eslint tests/e2e/j1_full.ts` | clean |

## Cause 1 (E2e late j1_full): CONFIRMED, test-side, time-of-day

Run 2 DIAG at the failure: app now `2026-12-11T00:21:27Z`; both job cards `sent_at 2026-12-10 01:00:07Z` (18:00 MST, the ROC slot);
open-cards run due 02:00Z ran at app 00:02Z next day (17:02 MST, the 5 p.m. slot); emails to the quoter: only the card and a sign-in link.
- `seedHvac` (tests/e2e/j1_full.ts:235-242) runs `importRoc` (:218-232), which moves the clock to the next hourly ROC slot
  (app/licensing/src/daily_lists.rs:247-253, grid of `retry_every` 1 h), and step4's SEND sends the cards at about that time.
- `digestSlot` (j1_full.ts:424-429) then jumps to just after the next 5 p.m. MST, the default and only slot of a fixture member
  (app/businesses/src/open_cards_times.rs:4, FivePm).
- The run lists only cards with at least `MIN_LEFT` = 1 h left (app/messaging/src/open_cards_digest.rs:16) in a 24 h window
  (app/quotes/src/intake.rs:42, open_cards.rs:35-37). A card sent between 17:00 and about 18:01 MST has under 1 h left at the next
  day's 17:01, so no open-cards email is ever stored and `mail()` (j1_full.ts:365-375) gives up after 20 drains.
- Failing window: test start about 16:00-18:00 MST (23:00-01:00Z), matching Ci (fail 23:53Z, 00:45Z; pass ~21:00Z). The app is right (CARD-022).
- J2 already guards this with `cardDay` (tests/e2e/j2_full.ts:101-112, T851); J1 lacks it. The same helper also breaks Ally's J1
  keyboard (j_full_keyboard.spec.ts:260 calls `j1.seedHvac`) when J1 starts in the window (run 5).

Fix: `j1_full-cardDay.patch.txt` (tests/e2e/j1_full.ts +11): J2's rule, from 16:00 MST move to the next 8:30 a.m. before `importRoc`.
Owner: j1_full.ts is T222/T970's file, so a harness task (or a plan fix giving it to a task). Residual: moving to 8:30 widens the app-ahead-of-DB
gap by up to ~16 h; with the D-7021 license-clock bug a later Confirm could still be refused at some start minutes until T709 lands
(runs 3 and 6 passed at 17:33/17:50).

## Ci's j2_full failure on T969 (23:55Z)

`#confirm-status` "This pick can't be confirmed anymore. Nothing was charged." at j2_full.ts:271: the known D-7021/D-7032 license-clock
signature (J2's own `cardDay` jumps to 8:30 next morning from a 16:55 start). Not chased; T709.

## Cause 2 (Ally late "sentinel leak on database"): NOT reproduced

- Run 6 (late project, `--no-deps`, fake 17:50, with the J1 fix) passed J2's paid and no-charge closing proofs and j3; j4 failed earlier
  at j4.ts:359 (Stripe-outage setup), not at closingChecks; under faketime, so whether that is an artifact is unknown.
- Ci's dump differs from any local run: Ally runs `main` and `late` in ONE database, so `pg_dump` (j4.ts:505, whole DB minus privacy;
  j2_full.ts:553, whole DB) also holds the a11y main project's ~1600 tests' rows; `--no-deps` drops them. The scan's 7-digit forms
  match anywhere (journey_proof.ts:85-88, `plain`, :160). The leaking value and table are still unknown.
- Leads, unverified: j_full_keyboard.spec.ts:145 types "Call 928-555-0199" (j4's chat homeowner is +19285550199 when 195-199 are free,
  j4.ts:218-219); j2_full.ts:463 types "Call 928-555-0183". Both are refused notes; check whether any table keeps them.
- Next step: the whole Ally run (main + late, no `--no-deps`) at a fake 17:50 with the browser unfaked (~40 min), DIAG patch
  `DIAG-journey_proof.local-only.txt` (prints form and context, skips planted captures); never commit it.

## Other evening fault seen (not chased)

Run 7: `j1_full_variants.spec.ts:301` pipe burst at real 20:40 MST got `not_covered` (spec :197). It does not call `seedHvac` (so the
patch does not touch it); it seeds its candidate at the start clock and `start` then moves to 8:30 next day. Likely another start-after-20:00
case (licence list/check age); Ci passed it at 17:47 MST.

## Files

- `j1_full-cardDay.patch.txt`: the fix, against origin/main 215005ff.
- `DIAG-journey_proof.local-only.txt`: local diagnostics only.
- `run_a11y.sh`: the Ally late wrapper used (FAKE=<secs>).
- `logs/`: Ci logs (jobs 148794729608, 148794667423, 148766526938) and runs 1-7.

Local state: Postgres stopped and its environment file restored, stripe-mock and all servers stopped, worktree clean.
