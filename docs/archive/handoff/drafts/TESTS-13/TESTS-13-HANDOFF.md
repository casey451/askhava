# TESTS-13 — pre-claim test delivery

**Disposition: DRAFT / BLOCKED in part; not a green hand-in.** Six complete files at their owned paths, plus this report. Based exclusively on TESTS-13.zip. The two existing helper files are full replacements; no production files, existing specs, CI configuration, or decisions were changed. T851 has no dependency on T222, so its helper module intentionally contains its own journey primitives instead of importing T222's not-yet-owned helper. Fake data only.

## Validation performed

1. Read the three task objects, their pre-claim drafts, TD journey rows, existing journey specs, templates, migration definitions and provider paths.
2. Diffed the T850 replacements against the supplied files: unchanged default SQL and existing session/owner/Stripe paths, optional timestamps added only where named below. The existing `at` still dates job.created_at/status_at/timer_from, pick.picked_at and the already-existing license check behavior.
3. Parsed all six delivered TS files with the installed TypeScript parser: **zero syntax diagnostics**. This is syntax validation, not strict type checking or runtime proof. No Cargo, PostgreSQL/psql or installed repository Playwright dependencies are available in this environment. No Playwright, database probes, lint, CI/Twin/Ally, or production smoke tests were executed. Assertions described below are proposed and unexecuted; no pass count is claimed. The R-39R storage gap deliberately fails the J1 journey before ZIP rather than silently substituting an R-39 business. Other downstream assertions are consequently not exercised until the gap is resolved.

## Test matrix

| Task | Test fn / named step | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T850 | `seedPick` default probe | Existing caller pin | keyed.ts / SQL | original real-time rows; original fee | Transient probe only; no owned spec |
| T850 | `seedPick({at})` | D-5809 legacy contract | keyed.ts / SQL | four lifecycle columns and original license dates; other rows real | old J3 call unchanged |
| T850 | `seedPick({licenseAt,feeAt,factsAt,numberAt})` | D-5836 optional lifecycle times | keyed.ts / SQL | license checked_at and AZ date; fixed_at; facts set_at; job number issued_at exactly supplied | Options independently chosen; no default change |
| T850 | `storeRocList(at)` / `signUp(page, at)` | explicit ROC day, legacy default | j2.ts / SQL | import and agency row same AZ day; second call no-op | probe fresh DB |
| T850 | `openAsOwner`, `confirmToWaiting`, `acceptAuthorization` | fee authorization date | actual shown text and seeded auth helper | accepted_at equals optional instant; same version and text | helper regression, not a real journey authorization |
| T850 | `instantSql` | invalid option control | validation before SQL | offset-less/injection-like input rejected | no new dependency |
| T850 | unchanged T098, T099, J3 | regression | existing specs | pass unchanged | BLOCKED: runtime unavailable |
| T222 | `start` | CON-005/031, INT-002 | signed SMS, actual inbox/conversation | duplicate SID creates one consent and ZIP, no safety, no reply ask | Ordering not provable with same-transaction timestamps; D-2032; heat absence implicit in exact set |
| T222 | `seedHvac`, `step2Zip` | INT-016/017, CARD-001/013, D-6158 | initial fixture business rows, signed ZIP, job facts | exactly two qualifying; hvac_repair/ac_not_cooling | **BLOCKED:** agency class_code max 16 and parser max 16 cannot store named R-39R subclass; no shortened or substituted fixture |
| T222 | `step3Questions`, `picture` | INT-030/039/044 | signed SMS, T915 fixture endpoint, real picture worker, served preview | exact single-question sequence, canonical signed fields, JPEG/no-store, confirmed photo row | BLOCKED before T915; provider deletion still needs explicit proof; photo ask text checked but exact two asks not pinned |
| T222 | `step4Card` | INT-027/041, CARD-001/013, TXT-032 | real card link, SEND, worker | no early cards; exact eligible recipient set, request_out, vault populated | exact card content/no updates and own-or-rent need stronger assertions |
| T222 | `step5Quotes` | PICK-053, TXT-016, WORD-005, A11Y-014 | delivered email -> sign-in -> job page -> quote form, homeowner link | two actual quotes, first free/LIST, two ordered notes and review links, photo shown | verify delivered sign-in code channel/selector; status role checked, explicit live attribute not checked |
| T222 | `step6Pick`, `pickQuote` | PICK-049/016/017/018 | actual review, unchecked control, back, wrong/right Verify | no pick without consent or bad code; actual chosen business, terms, focused result | no SQL-seeded token |
| T222 | `pay`, `replayPayment` | PICK-022/023, SEC-017 | actual pick email -> signed-out action -> card element -> repeated webhook | no prepayment release, one paid release, saved auth, name/address but no phone | **BLOCKED** pick email sender currently lacks Confirm action URL; fee compared with stored positive fee, not an independent diagnostic fee rule |
| T222 | `maskedCall` | CALL-007, TD-BIZ-22/25 | real signed voice and dialed-status callbacks | business/person/50s | BLOCKED if Gather confirmation/PIN required; callback path not executed |
| T222 | `dayThree` | JOB-017, PICK-026 | forward-only clock to actual worker task, DONE twice | day3 text, Done, one feedback, other-quoter notice once | no synthetic status; check task and exact notice timing on worker |
| T222 | `closingChecks` | TD-PRIV-02, OPS-017, TD-BIZ-22/25 | outbox, Stripe fake, ledger, status/audit, DB dump, calls | positive records, unique keys, exact cents, matching status/audit, sentinel absent, no provider call to business | no runtime proof; provider duplicate-email and full log scan incomplete; not a complete privacy audit |
| T851 | `signup` | CON-019, BIZ-002, LIC-006/027 | actual signup and Verify fixture | consent initially unchecked, code to record phone | use T916 declared fake links; check that fixture ROC exists in latest list |
| T851 | `activate` | BIZ-016/052/040/036 | served area and mailbox flow | active, verified, class and license, both links, email-only default, welcome | BLOCKED before T916; served capability selection may be needed; no result rows seeded |
| T851 | `faucet` | INT-043, CARD-020 | signed SMS, real SEND, worker | actual faucet card for the new plumber | draft question choices from question bank; conditional flow not run; shared existing plumbers can affect exact one-business count |
| T851 | `firmQuote` | PICK-007/053/052, TXT-037 | actual card email and form | phone note rejected and zero rows; firm 65000 cents and safe note; no business SMS | welcome before card; confirm no stale sign-in email selection |
| T851 | `pickFirm`, `pickQuote` | PICK-045/049/050 | homeowner quote page and Verify, actual pick email | acknowledgement, Accept by, Can't take it, no unsolicited call, 7500 fee | old J1 result is generic; exact business-named acknowledgement may be blocked on current served copy |
| T851 | `pay`, `replayPayment` | PICK-021/022, SEC-017, FEE-015 | actual signed-out confirm, Stripe and portal | review, $75 (pinned by pickFirm), no early release, one release, auth, no phone | **BLOCKED** no Confirm action URL in current pick email |
| T851 | `statement` | BIZ-015/FEE-030 | served CSV + real ledger | exact header and one charge row incl. real AZ database date, job ID, $75 | fresh business required; no mock CSV |
| T851 | `decline` | T456/T463, HOLD, Away, BUSY, Can't take it | second actual intake/quote/pick, delivered action links | different pick, no release or charge for declined pick | **BLOCKED** missing Hold/Away/BUSY emitted link source; hold/availability persistence checks and decline authorization still incomplete |
| T851 | `closingChecks` | four TD closing invariants, TD-BIZ-22/25 | positive outbox/ledger/audit/vault/calls reads | no duplicate charge, exact ledger, positive status transitions, no prohibited contact data/calls | paid path only; add second-pick audit/provider proof; full logs unavailable |

## Plan gaps and ambiguous lines

- `repo/migrations/0050_licensing_imports.sql:28`: class_code <=16. `repo/app/licensing/src/imports.rs:131`: parser length 16. `repo/docs/catalog/license_map.yaml:88`: R-39R Air Conditioning and Refrigeration is required to qualify; `repo/app/licensing/src/tests/class_map.rs:136`: bare R-39R is unmapped. This is a real prerequisite conflict for T222 step 4, not an excuse to replace it with R-39. Resolve storage and import contract under authorized ownership before the full journey can execute.
- `repo/app/picks/src/handlers.rs:79-109` and `repo/app/messaging/templates/en.json:352-360`: pick notice includes Accept by and the Can't take it path, but no signed Confirm action URL or Hold/Away/BUSY links. T457's spec `tests/e2e/confirm_link_served.spec.ts` seeds a token (not allowed here). The test requires a delivered path and fails clearly if missing. Do not invent or seed those links in the journey. Confirm where these real actions are meant to be emitted or add authorized producer work.
- `repo/stand_ins/server.py:211-218`: T915 fixture mode not present on this snapshot; exact `picture_fixture: true` contract from T915 prompt. `repo/docs/handoff/drafts/T916.md`: declared Google/Yelp fixture URLs, real signup validation/saving not yet landed.
- `repo/docs/test-design.md:77-84` includes two AI reads; T222 goal explicitly parks them (T299, D-5836). No AI case claimed. TD-TXT-15/PICK-029 and variants remain out of scope.
- `repo/docs/test-design.md:75`: no sentinel outside vault. Existing J1 header says no readable keyed binary log; DB dump checks cannot prove process-log absence. Need approved log artifact and authorized released-view exception handling. Provider email uniqueness and exact charge IDs, status transition completeness, real preview media deletion, hold/away/busy persistence and negative provider delivery checks need follow-through after first executable run. Do not claim complete TD coverage from this draft.
- `repo/tests/e2e/j1_homeowner.spec.ts` first texts are in one transaction; consent ordering cannot be derived from timestamps. Need carrier proof where enabled. `repo/tests/e2e/playwright.config.ts:21-26`: shared late clock and ordering; the full specs are already matched. No rewind/retries or config edit.
- `repo/docs/handoff/drafts/T850.md`: independent optional option shape is a design choice. Added licenseAt, feeAt, factsAt, numberAt, and auth optional parameters. Existing `at` also influences the license check in the provided implementation; preserved rather than narrowing to four literal columns. Validation uses explicit offset-bearing ISO timestamps, with default fallback kept exactly. Existing fixtures use `control.now()`; confirm its exact ISO output in the worker.
- `repo/docs/handoff/drafts/T851.md:33-35`: capability, free-first-win and shared fixtures can block a new firm quote. Current signup test is the starting pattern, not proof of the full flow. Check actual eligibility; do not change the signed-up business's job-type ticks or fee row to fake a pass.
- Both new spec files use named Playwright `test.step` blocks because an end-to-end journey must share one actual browser/flow state. They are not independent isolated tests for each vector. T851 duplicates some primitives so it does not depend on an unlisted T222 task. Consolidation should be an explicitly owned follow-up after both claims.

## Worker commands and T850 proof (NOT RUN)

Copy only the files belonging to the currently claimed task. Do not claim all three from one changeset. Run T850 first. In an isolated disposable migrated DB and keyed web harness, use a transient uncommitted spec importing actual `seedPick` and `storeRocList` functions. Call default, legacy `at`, and new options using an offset-bearing ISO instant ten days ahead of `await control.now()`. Read exact returned IDs; compare `created_at/status_at/timer_from/picked_at`, `checked_at`, Arizona list_date, fixed_at, set_at, issued_at with SQL timestamptz/date equality. Check actual session creation/expiry and owner timestamps against real DB before/after. Probe authorization times with the existing helper, verify saved version/text, and verify malformed option refusal before writes. On a fresh DB verify ROC first insert and no-op repeat; remove scratch probe. Save run output in the worker report. Do not add a third T850 owned file.

```sh
npm ci
npm run typecheck
npm run lint
npx playwright test --config tests/e2e/playwright.config.ts j1_homeowner.spec.ts j2_business.spec.ts j3_operator.spec.ts
npx playwright test --config tests/e2e/playwright.config.ts --project=late --no-deps j1_full.spec.ts
npx playwright test --config tests/e2e/playwright.config.ts --project=late --no-deps j2_full.spec.ts
npx playwright test --config tests/e2e/playwright.config.ts
bash scripts/prehandin.sh
bash scripts/prehandin.sh --ally
```

Full-suite run and shared decision updates belong to claim worker. Do not waive a red gate. No production behavior changes supplied.
