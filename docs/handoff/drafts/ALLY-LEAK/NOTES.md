# Ally late "journey proof: sentinel leak on database" (helper, 2026-12-10 ~10:30-11:30Z, local only, fake data only)

## Cause (confirmed statically + by measurement; not reproduced end to end: 1 local J2 run passed, expected ~0.5%/phone)
- Failing check: `tests/e2e/journey_proof.ts:160` (`!sevens.some(plain)`), where `sevenForms` (:84-88) includes the bare
  7 digits `phone.slice(5)` (e.g. `5550162`) and `plain` (:159) is an unbounded `text.includes` over the whole pg_dump.
- Chance writer: `ops.offdb_stream` request-log tasks in `core.task.payload`, `{"at": "2026-12-10T10:39:30.074193969Z", ...}`
  (app/ops/src/api.rs:112, 9-digit nanoseconds). One row per HTTP request; ~14-16k rows after Ally main.
- Measured on the local dump after main + J1/J2 (4.4 MB): 49,473 distinct 7-digit windows => p(a given 7-digit
  string appears) = 0.49%; 85% of the windows come from those nanosecond fields (main-only dump: 0.45%, 87%).
  Each fake +192855501xx sentinel scanned with the full-DB dump (J2 paid + no-charge, J4's 3 text homeowners, J1)
  has ~0.5% per run => a few % of Ally runs fail, intermittently, on unrelated PRs. Fits all 3 failures
  (J2 no-charge `+19285550162` twice, J4 textHomeowner once; j4 dump excludes privacy but not core.task).
- Not the leads: no main-project or late row held 928-555-0199/0183 in a 7-digit form; no name/address/10-digit hits
  (scan.py over dumps), "fable" absent from the compacted dump.
- `sevenDigitsAt` (:100-116, D-6873/6876) already catches the bare 7 digits per value on digit boundaries, so the
  unbounded bare form is redundant for real leaks and only adds chance hits.

## Fix (fix.patch)
- journey_proof.ts: drop `phone.slice(5)` from `sevenForms` (separated forms stay plain; bare digits stay bounded).
- journey_proof.spec.ts: new control: a core.task request row with nanoseconds `.555019931` passes; `5550199`,
  `555-0199`, `\t5550199\t`, `x5550199y` planted in the same capture still fail.
- Proof (server-less config, only journey_proof.spec.ts): unfixed 23 pass + new control FAILS; fixed 24 pass
  (the 1 other failure in both is `M04 real per-run scratch`, needs the E2E web server). tsc, eslint clean.
- Owners (kit/tasks.json): journey_proof.ts T955, T413, T703, T958, T961; journey_proof.spec.ts T955, T703, T958.
  Tests path: harness task with a decision entry.

## Local run notes
- Ally main locally: 1613 pass, 3 fail (page_structure /f/{token} feedback sent; local only, not chased).
- Late --no-deps local: J1 keyboard failed at j1_full.ts:581 (stripeCalls undefined; local env, not chased); J2 passed.
- Tools: tools/scan.py (replica of :160), tools/rate.py, tools/chance.py; DIAG.local-only.patch (never commit).
- pgsetup.sh's migrations conflict with the app's own `migrate` (Migration(20)); start the e2e/a11y runs on an empty DB.
