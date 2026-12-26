# TESTS-16 — T532, T852, T853

**Disposition: PARTIAL DRAFT / HOLD FOR PREREQUISITES.** Three complete owned-path draft files, 11 named test cases (2 + 3 + 6), no edits to existing specs or other repository files. Sources: the uploaded snapshot, `kit/prompts/T532.md:9`, `T852.md:9-11`, `T853.md:9-11`, `docs/test-design.md:75-95`, and `docs/handoff/drafts/TESTS-13` helper drafts. The helpers are not present on this snapshot's main. The test files import the drafted names; do not import any spec. The syntax check is not a typecheck or runtime check.

## Coverage table

| Task | Test fn / case | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T532 | A11Y-005 A11Y-021 J1 full keyboard-only | J1 core, all web controls, focus visibility/order, no trap, axe at three widths | T222 shared steps and keyboard Driver | Core journey, positive closing proof | BLOCKED: TESTS-13 j1_full.ts:112-120 R-39R class exceeds storage; radio navigation ruling below. |
| T532 | A11Y-005 A11Y-021 J2 full keyboard-only | J2 signup, quote, pick, Confirm, decline, closing | T851 shared steps, keyed worker | No mouse, one signup, all accessible | BLOCKED: TESTS-13 j2_full.ts:377-400 missing action links and paid-only closing helper. Declined path lacks independent four closing checks. |
| T852 | TXT-002 TXT-039 Spanish homeowner | Served switch on/restore, Spanish consent, ZIP, coverage, how soon | Owner settings; signed SMS; queued outbox | Positive localized copy and early audit, no charge | BLOCKED: full Spanish journey not delivered; j1_full.ts:137-188 English-only expected text and no locale seam. Explicit failure after checked slice. |
| T852 | D-436 pipe burst | No 911 or heat text, real ZIP and urgent choice | Signed SMS, licensed initial business fixture, outbox | emergency_choice, no emergency_event; creation audit and no charge | Candidate matching and exact short phrase not run. |
| T852 | D-436 AC died, 92 inside | Same urgent path HVAC | Signed SMS, outbox | Urgent choice not safety; positive creation audit | Same fixture validation pending. |
| T853 | TXT-035 TXT-036 both channels | Business card/pick email and SMS, approved sender, no contact | Served owner settings, actual faucet, quote/pick, fake carrier | Business sender +12025550199; unique IDs; no charge | T920 prerequisite; sender and owner form not run. Initial business preference is fixture, not claimed as served channel choice. |
| T853 | PICK-037 misses initial email | One business-hour reminder, confirmation from reminder | Persisted task due, clock forward, delivered reminder and actual link | New reminder, paid Confirm and closing | BLOCKED if reminder has no Confirm link (reminder_run.rs / handlers.rs:108-112); paid Confirm requires real auth path. |
| T853 | PICK-046 lapse and 1 YES | Expiry, alternate quote list, repick | Served single quote/pick, clock to stored due | Expired pick, no release or fee; then repick | BLOCKED after expiry: drafted faucet() asserts one candidate and pickQuote() assumes exactly one pick. Two actual quotes and SMS list/1 YES still missing; explicit failure. |
| T853 | LIC-019 W26 handyman $1,000 | Boundary refusal and $999.99 positive control | Initial handyman + city-list fixture; actual faucet card and quote form | Refusal under-limit text, zero quote; lower quote accepted | BLOCKED: business_actions.html:96-181 lacks certification control; action_links.rs:486/1443 reads certified. |
| T853 | FEE-012 W24 free first win | Early join, real Confirm and $75 waived | Actual card/quote/pick/Confirm, ledger and provider | free-first-win:0, waived 7500, no charge | BLOCKED if no real served authorization (payments/service.rs:344); never seed it. |
| T853 | FEE-010 after day 90 | Late join vs free win | Real paid Confirm and ledger | One 7500 charge and no free-win row | Date assumption matches existing j2 tests; verify launch and trade dates. |

The table has eleven cases (including two separate fee vectors). Each is registered by Playwright; two loops expand into separate tests. No test is ignored.

## Ambiguities and pre-claim blockers

- T532 prompt line 9: original wording restricts to Tab, Shift+Tab, Enter and Space; shared quote radio groups require arrow keys to reach a non-selected radio, as existing `j3_keyboard.spec.ts:116-121` demonstrates. Strict Driver does not silently use arrows. It fails if the requested radio is unreachable. Prefilled input replacement also needs a ruling (ordinary text-edit keys vs navigation-only restriction). Existing helper `statement` uses an API GET, not a keyboard download; actual keyboard statement link coverage needs the helper owner. Stripe frame manual per A11Y-022, no fake coverage claim. The keyboard focus scan is adapted from stage-4 checks, with route+heading per page state; repeated same-heading states need review.
- T532 prompt line 9 later D-5836 explicitly narrows to the two cores; variant web pages are shared, web-chat keyboard belongs to T533. No duplicate variant journeys or additional signups. T532 draft includes second decline journey but does not claim its full closing proof.
- T852 prompt line 11 D-6187 permits creation audit positive for urgent vectors, so they stop after the urgent choice. T852 Spanish full journey remains blocked on locale-aware T222 steps, and the synthetic switch review must only run in a test environment. No actual professional/provider approval asserted. Owner switches restored via served controls; filing/audit records remain, intentionally not deleted.
- T853 prompt line 9 and acceptance line 11: T920's sender is a prerequisite; configured sender value from its draft. Existing T851 helper is email-only and its `firmQuote` asserts zero business texts, so variant quote/pick uses exported lower-level steps. Seeded sign-up/approval records are initial fixtures, not evidence of signup. `storeRocList(at)` follows T850 draft; it may not refresh an already-stale latest ROC list. Initial fixture names, phone reuse across prior specs, exact matched business count, and seeded owner identity sign-in must be verified on the full suite. No `seedPick`, authorization insert, fake status or lifecycle writes.
- T853 `PICK-046` alternative quote list and signed `1 YES` are not implemented, because the draft helper cannot drive multiple quotes/repicks; add a narrow helper seam before claim. Reminder uses persisted scheduled time; the exact one-hour pin covers a daytime window and requires a separate crossing-quiet-hours calculation if that situation occurs. No clock rewind or retries. Confirm links are known missing in TESTS-13 drafts (handlers.rs:109); the test fails instead of fabricating a link.
- J1/J2 closing proof is database/outbox/provider scoped, not log-complete. `pg_dump` checks phone/address sentinels but not a generic first name in persisted data; lack of accessible web/worker logs is a documented BLOCKED item. The provider list asserts `has_more=false` rather than treating a truncated list as complete. J1 urgent has no pick/intent; provider matching is therefore vacuous for those pick IDs, and no job-specific provider metadata is available independently. Verify complete provider baseline if required. Shared paid closing checks also inherit TESTS-13's limits.
- Exact application state and runtime coverage cannot be verified from syntax check. This is not merge-ready, not a claim that all acceptance criteria are covered. Worker must fix prerequisites and run full type/lint and served journeys, not weaken assertions or delete BLOCKED tests.

## Verification and installation

Copy only `tests/` into the checkout after prerequisite tasks land. Check drafts against actual helper exports; run `npx tsc --noEmit` and `npx eslint tests/a11y/j_full_keyboard.spec.ts tests/e2e/j1_full_variants.spec.ts tests/e2e/j2_full_variants.spec.ts`. Iterate with:

```sh
npx playwright test --config tests/a11y/playwright.config.ts --project late --no-deps j_full_keyboard.spec.ts
npx playwright test --config tests/e2e/playwright.config.ts --project late --no-deps j1_full_variants.spec.ts j2_full_variants.spec.ts
```

Then run full Ci/Twin/Ally suites without `--no-deps`. No repository decisions edits included (BRIEF forbids non-test changes; worker owns decision updates). `run-results-on-main.txt` records actual checks here; none of the three test suites ran here.
