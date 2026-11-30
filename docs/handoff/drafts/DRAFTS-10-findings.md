# DRAFTS-10 — three-pass pre-claim findings

Snapshot: supplied repository identified by the brief as main a066a0ff. All three supplied task prompts match their repo/kit/prompts counterpart byte-for-byte. No repository changes made. These are implementation drafts, not completed implementations or test results.

## Review passes

1. **Contract and ownership:** compared prompts, task records, dependencies, scope, shared files, budgets, controlling decisions and source anchors. T850 has existing T847 `at`; T857's actual page sink is present. T862 and T864 interfaces are not in this snapshot. T873's D-6101 acceptance is stricter than the earlier narrative.
2. **Behavior and adversarial cases:** traced all named seed functions and clocks, both homeowner download paths, guard entry paths, timing transitions, emergency event insert/read/release, page sink authorization, alert savepoints, queue registration and existing test assertions. Found the T873 no-consent legacy fixture conflict and identified additional failure/edge cases to test.
3. **Cross-check and proof quality:** rechecked disputed fixture against exact guard and call path, confirmed old ownership, checked migration NULL semantics, inbox identity amendment, test commands and coverage floors, compared page sink draft against implemented API, and validated source anchors in all delivered files. No runtime compilation or database test claims.

| ID | Task | Severity | Evidence path:line | Smallest fix |
|---|---|---|---|---|
| T850-01 | T850 | trap | tests/e2e/keyed.ts:135; tests/e2e/keyed.ts:139 | Retain original four-column `at`; use separate explicit options for new timestamps. |
| T850-02 | T850 | trap | migrations/0155_payments_fee_terms_pick_fee.sql:11; tests/e2e/keyed.ts:154; tests/e2e/j2.ts:136 | Terms singleton has no timestamp; date fee-fixed and authorization rows, not terms. |
| T850-03 | T850 | trap | tests/e2e/j2.ts:31; tests/e2e/keyed.ts:127 | Preserve old current_date vs Arizona now semantics; explicit Arizona date for list/check; use fresh DB for proof of first-only list insert. |
| T850-04 | T850 | trap | tests/e2e/keyed.ts:83; tests/e2e/j2.ts:187; tests/e2e/playwright.config.ts:11 | Keep session/Stripe real time, J3 late dependency; avoid resetting or advancing shared clock for probe. |
| T870-01 | T870 | trap | app/server/src/homeowner_portal.rs:648; app/server/src/homeowner_portal.rs:845 | Forward existing proof through both GET and successful copy-code POST; preserve old helper for other routes. |
| T870-02 | T870 | trap | kit/tasks.json:57009; docs/handoff/drafts/T862.md:295; app/privacy/src/api.rs:317 | Confirm actual T862 proof-bound reader after dependency; no raw SQL/decrypt or alternate contact email fallback. |
| T870-03 | T870 | trap | app/server/src/homeowner_portal.rs:550; docs/handoff/drafts/T862.md:295 | Read contact singleton once outside request loop; test multiple requests and none. |
| T870-04 | T870 | trap | app/portals/src/data_download.rs:487; app/portals/src/data_download.rs:506; app/portals/src/data_download.rs:765 | Preserve seven keys, existing mask and Debug redaction; fixed errors, truthful item timestamp. |
| T873-01 | T873 | PLAN GAP | app/intake/src/tests/emergency.rs:494; app/intake/src/tests/emergency.rs:516; app/intake/src/service.rs:112; app/intake/src/service.rs:220; app/intake/src/consent_guard.rs:66; tasks/T873.md:11; docs/decisions.md:3091 | Mid-request no-record fixture requires INT-004 text but latest acceptance requires Request guard refusal. Authorize narrow fixture setup correction (T039/T420/T758 own or held grants to test file) to use actual consent-recording entry, keep assertions; separately test no-record refusal. Recheck after dependencies before claim. |
| T873-02 | T873 | trap | app/intake/src/service.rs:230; app/intake/src/service.rs:422; app/intake/src/service.rs:569; docs/decisions.md:3091 | Thread explicit origin; CarrierSafety only from first_text_in/open_request, Request otherwise. Preserve first carrier text order, legacy chat exemption. |
| T873-03 | T873 | trap | app/intake/src/models.rs:478; app/intake/src/models.rs:530; migrations/0053_intake_tables.sql:74 | Explicit NULL parity plus enum check, backfill text rows; keep one hold field and active-only page_warned. |
| T873-04 | T873 | trap | app/ops/src/api.rs:379; app/core/src/tasks.rs:180; docs/decisions.md:3042; docs/decisions.md:3091 | Savepoint around alert, hold+audit+retry commit, dedupe/payload by inbox ID, real production handler and fault/replay test. |
| T873-05 | T873 | trap | app/intake/src/service.rs:504; app/intake/src/order_dispatch.rs:1571; app/intake/src/handlers.rs:472; app/intake/src/order.rs:442 | Cover beep and bank, no SMS/email for page, reuse actual session-gated page sink and existing day parsing; T858 owns wiring. |
| T873-06 | T873 | trap | app/intake/src/models.rs:488; app/intake/src/models.rs:615; app/intake/src/service.rs:583 | Prevent repeated/concurrent active holds and duplicate audits; keep hold and release checks coherent, test replay and cleared marker. |
| T873-07 | T873 | note | kit/tasks.json:57128 | Tight 550-line budget and prerequisite-dependent wiring; measure before claiming plan gap; do not expand owned paths. |

## Verdicts

- **T850 — ready with notes.** No confirmed ownership blocker. Verify option shapes at claim and run unchanged journeys plus explicit DB proof.
- **T870 — ready with notes.** Conditional on actual T862 API. Both download endpoints must be covered. Do not implement an unowned privacy workaround.
- **T873 — hold.** The old fixture conflict is demonstrable from the supplied source; no test execution to confirm behavior after prerequisites. Obtain explicit plan resolution and recheck on actual claim branch. The included design remains usable after resolution.

## Verification and limitations

- Three static review passes; no Rust/SQLx/Playwright tests run. Container has Node/npm but no Cargo or psql on PATH and no node_modules; the archive has no Git metadata to authenticate the claimed SHA. Existing tests were read, not executed. Prerequisite-only interfaces and future tests are marked conditional/unrun.
- Anchor checker verifies every explicit repo-relative path:line in the delivered drafts and this report exists within file length; manually checked substantive anchors during source tracing. New files are named without imaginary line numbers. No claim that review is exhaustive or code is green.
- No need to modify repository code to use these drafts. Worker still follows goal/acceptance and normal start, smoke, hand-in and review gates. User did not specify exact timestamp option names or export item label/timestamp convention; drafts propose conservative choices and mark them explicitly.
