# Audit A: app clock vs real clock in the late journeys (helper, 2026-12-10, local only, nothing pushed or committed)

Tree read: detached worktree `/tmp/claude-0/wt-auditA` = origin/main b61f99f. Assumes T709 lands as D-7021 (B) says: the daily
list run (`check_once`, `recheck_paused`) and `record_lookup` stamp `license_check.checked_at` from the app clock; `business_signup`'s
`check_license` keeps `DEFAULT clock_timestamp()`. Arizona = UTC-7. Fake data only.

## What runs late, and on which clock

- E2e (`scripts/e2e_late.sh`, D-6860): each late spec alone, on a new database and a fresh clock that starts at real time:
  `j1_full`, `j1_full_variants`, `j1_homeowner`, `j2_full`, `j2_full_variants`, `j3_operator`, `j4_outage` (no `sentinel*` or
  `j1_j2_web_email` spec on main yet).
- Ally (`.github/workflows/a11y.yml:181`): `main` then `late` in ONE database and ONE forward-only clock: `j_full_keyboard`
  (web chat, J1, J2), then `j3_keyboard`, then `j4_keyboard`. The app clock leads real time by days after J1.
- Test clock (offset file, `app/core/src/test_control.rs`): worker, intake, licensing, picks Confirm, messaging.
  System clock: the business portal (`app/server/src/business_portal.rs:187`), owner door, Stripe webhook tolerance.
- Facts that decide the licence class: the e2e licence source is the fixture directory (`tests/e2e/webserver.ts:136`), which has no
  `lookup/` folder, so the live lookup is always Unknown and records no row (`app/licensing/src/handlers.rs:231-242`);
  `check_at_pick` is not called by the pick flow (only exported). So Confirm (`app/picks/src/confirm.rs:158-172`, 24 h by the app
  clock) rests only on seeded checks, the daily run and `business_signup`'s check.

## Table

| Spec (helpers) | Clock moves | Failing wall-clock window | Evidence | Status | Fix / owner |
|---|---|---|---|---|---|
| a11y `j_full_keyboard` J2 and e2e `j2_full` `statement()` (CSV month) | J1's days of moves, then signup `daytime`, `cardDay`, `digestSlot` | Hypothesis: real Arizona date in the last ~L days of a month (L = app lead) | `ledger_entry.recorded_at` DB default (`app/payments/src/ledger.rs:306`, `migrations/0090_payments_ledger.sql:21`) vs `this_month(portal.clock.now())` (`app/server/src/business_portal.rs:357-369`) | **Ruled out by run**: the business portal's clock is `SystemClock` (`business_portal.rs:187`), the same clock as the DB. Run A: app clock moved to 2027-01-01T16:00Z, ledger row 2026-12-10T00:34Z, statement at app 2027-01-02T00:03Z, J2 statement PASSED (`runA.log`) | none |
| e2e `j2_full` (J2 alone, fresh clock) Confirm | `daytime` (signup), `cardDay`, `digestSlot`, `nextMorning` (decline) | Before T709: start 16:00-17:00 AZ (the 6 a.m. re-check is DB-dated, older than 17:01 the previous app day). After T709: none | signup check DB-dated (`app/server/src/business_signup.rs:1465`, `app/licensing/src/service.rs:311`); Confirm `confirm.rs:164` | After T709: safe by arithmetic. Near miss: a start at 20:00-20:10 AZ jumps to 8:30 the next day before signup and no daily run falls between signup and Confirm, so the only check is the signup one, about 21 h old at Confirm (3 h margin) | none now; T709's residual. Any new J2-like step that adds over 3 h between signup and Confirm on that path would fail |
| a11y `j_full_keyboard` J2 Confirm | J1's ~5 days, then as above | Before T709: `rocCheckedNow` made at 16:00-17:01 app time, `cardDay` to the next 8:30, Confirm at 17:01 next day (over 24 h; the 6 a.m. re-check is DB-dated). After T709: none | `tests/a11y/j_full_keyboard.spec.ts:206-215`, `j2_full.ts:108-112` | T709 covers it (the 6 a.m. run then dates its check by the app clock) | none |
| e2e `j1_full`, `j1_full_variants` (Spanish), a11y J1 Confirm | `importRoc`, `daytime`, `digestSlot`, `heldUpdate` (to 8 a.m.), `reminderLink` | Before T709: seedHvac at 17:00-20:00 app pushes Confirm past seed + 24 h with only DB-dated re-checks. After T709: none | `j1_full.ts:268` (seed at app clock), `:425-429`, `:444-455`, `:603-617` | T709 covers it: every span over 24 h crosses a 6 a.m. run | none |
| `j2_full_variants` (all) | `seedTime` (8:00-16:00), `digestSlot`, reminder | none found | seed at app `at` (`:69-70`); Confirm same day (PICK-037 reminder 18:0x, `:336-345`) | not reproduced, arithmetic | none |
| `j3_operator`, a11y `j3_keyboard` | +24 h safe mode, minute ticks | none left | T695's `seedFor(j, now)` (`j3.ts:218,317,325,410`); alert at app clock (`:335-339`) | fixed by T695 (D-6995) | none |
| `j4_outage`, a11y `j4_keyboard` | `sendingHours` (to 9:00-17:00), 10-min ticks, +4 h, +25 h | none found | `seedCooling` app-dated (`j4.ts:142`); `seedPick({ at })` (`:390`); step-up on wall clock (`:74-80`, owner door is system clock) | not reproduced, arithmetic | none |
| `j1_homeowner` | one move to 8:30 a.m. when quiet | none found | seeds app-dated (`:155`); visit date uses `Date.now()` (`:185`) but no date rule checks it | not reproduced | none |
| D-7015 class (24 h INT-019 reminder) | `importRoc` / `daytime` before cards | none left | e2e `j1_full.spec.ts` seeds before `start`; a11y J1 imports first (`j_full_keyboard.spec.ts:261`); J2 `faucet` moves the clock before `start` | fixed by T699 | none |

## Latent (no current failure; for T709's reviewer and later late journeys)

1. After T709 the 6 a.m. run writes an app-dated `not_listed` check for the random ROC numbers that `j1_homeowner`
   (`:139-156`) and `j4.ts seedCooling` (`:128-142`) add to their seeded list; once the clock crosses 6 a.m. that row is the latest,
   so those businesses get no further cards. Today no step sends them a card after such a crossing (the STOP variant reseeds;
   J4's +25 h is after its cards). A later step that does would fail. Before T709 the same row existed DB-dated.
2. `ops.alert.raised_at` is a DB default (`app/ops/src/service.rs:104`) but read against app-clock windows: the health push delay
   (`app/ops/src/alerts.rs:481`), daytime pushes (`:608`) and the digest window (`app/ops/src/digest_rows.rs:50`). With the clock
   days ahead a health alert is pushed at once. No late spec asserts these timings; not reproduced.
3. `business_signup`'s check stays DB-dated after T709 (see row 2). A seeded `license_check` must always set `checked_at` from
   `control.now()`; every late seed on main already does (`j1_full.ts:268`, `j1_full_variants.spec.ts:184`, `j1_homeowner.spec.ts:155`,
   `j2_full_variants.spec.ts:70`, `j4.ts:142`, `keyed.ts:142` via `seedPick({ at })`, `j_full_keyboard.spec.ts:213`).
   `intake_order_paths.spec.ts:58` is main-project.

## Run (the only one)

In `/tmp/claude-0/wt-T533r3` (built, npm ready; its app and migrations equal origin/main b61f99f, `git diff --stat 2766ff83 HEAD -- app
migrations` is empty), a scratch spec (`zz_audit_month.spec.ts.txt`, removed from that tree afterwards) moves the app clock to
`AUDIT_TARGET`, then runs J2 as `j_full_keyboard` does (with `rocCheckedNow`) through `statement()`:

```
DATABASE_URL=postgres://askhava_ci@127.0.0.1:5432/audit_a AUDIT_TARGET=2027-01-01T16:00:00Z CI=true \
  npx playwright test --config tests/e2e/local.config.ts --project main --reporter list tests/e2e/zz_audit_month.spec.ts
```

Result: 1 passed (5.4 m). Wall clock 2026-12-10 00:28Z (17:28 AZ). Postgres 16 and stripe-mock were started for it and stopped after.

Not run: any e2e or a11y late spec as Ci runs it, anything with T709 applied, faketime (not installed; the clock-offset scratch spec
was enough), the pre-T709 windows in rows 2-4 (arithmetic only; T709 makes them moot).

## Patches

None. No confirmed or highly likely bug was found outside T709's scope, so no fix is proposed.
