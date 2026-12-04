# TESTS-6 — pre-claim handoff

**Status: uncompiled draft, not a green hand-in.** Source: the supplied TESTS-6 archive only. The generated task prompts (goal line 9, acceptance line 11) override earlier drafts. No production files, templates, existing test assertions, or decisions were changed. Copy only the task's owned paths onto the appropriate claim branch. Do not commit this report to the repo unless explicitly authorized.

## Files

- T920: `tests/e2e/webserver.ts` — full existing file with exactly one added environment property, `ASKHAVA_BUSINESS_NUMBER: "+12025550199"`. Static search found no exact match in the supplied `app/`, `tests/` or `scripts/` tree before the addition. The masked and homeowner settings are untouched. This is a harness configuration change, not a new executable test.
- T749: no test file owned; none created, and neither JSON template is edited in this handoff. The pre-claim scan found only `app/messaging/templates/en.json:132` and `app/messaging/templates/es.json:165`. Recheck on the actual claim base; do not modify existing tests.
- T746: `app/server/tests/job_answers_shown.rs`, `app/server/tests/confirm_press_ended.rs` — both complete new test files with isolated SQLx databases and public fixture APIs. No new query macros, runtime SQL, sleeps, or ignored tests. All fixture contact data are fictional. The adapter callbacks order the end relative to intent creation and confirmation without scheduler races.

## Coverage matrix

TD references below are related existing regression rows, not newly assigned TD rows: all three task entries have empty `tests` arrays.

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T920 | Existing E2E and a11y suites, unchanged | D-6187; sender configured without auto-enabling texting | `keyedEnv` used by server and worker; served owner switch | Fake business number set; texting remains off until owner switches it on; no changed assertions | BLOCKED: full runtime and served check not run; no owned spec for a new test |
| T749 | Existing messaging registry and template scans | D-4748(8), TXT-003, PICK-019 | Both JSON registries and existing suites | Only retired key disappears, bilingual parity preserved, zero references after deletion | No owned test path. Template deletion belongs to worker; current pre-claim references are expected. |
| T746 | `quote_form_shows_own_category_answers_before_a_quote` | CARD-023, PICK-022, D-6117 F1/F3; TD-SEC-44 | Minted Quote link GET, assembled router | Initial form, own category wording, no other job's answer or contact | Plumbing and roof share `leak_where`; distinct option codes; card itself contains no answers |
| T746 | `job_page_shows_first_and_also_answers_without_contact` | CARD-023, PICK-022, TD-CARD-16 | Signed-in `/b/jobs/{number}` | Both jobs own wording, approved card preserved, no contact | Real `begin_job` is the writer shared by first and ALSO path; not full SMS ALSO dispatch |
| T746 | `confirm_page_shows_own_answers_before_card_section` | PICK-022, D-6117 F3/F5 | Real quote/pick, assembled Confirm GET | Own question and answer, description list after review heading, before card controls, no contact | Existing concrete Stripe no-settings fixture exercises card-off placeholder; enabled Card heading vector BLOCKED |
| T746 | `uncarded_business_cannot_read_answers` | TD-CARD-16, SEC-019 | Another signed-in business, job GET | 404, no question/answer/contact | Negative authorization control |
| T746 | `ended_during_create_refunds_late_success_exactly_once` | FEE-021, D-6040(a), TD-FEE-56 | Confirm POST → create callback → committed final job/end_pending → successful confirm | Ended intent, one refund task and one alert, replay no additional charge, job final | Expected red on old implementation; fake injection through generic portal route, not full server assembly |
| T746 | `ended_after_intent_store_refunds_late_success_exactly_once` | FEE-021, TD-FEE-56, opposite order | Confirm POST → intent stored → fake confirm callback ends pick → success | Same invariants | Existing behavior pin; no sleeps |
| T746 | `ended_during_failed_create_has_no_late_refund` | D-6040(a) error/absent-intent path | POST → close → adapter refuses create | No confirm, no refund, no open intent | Error result shape not separately pinned; verifies persisted effects |
| T746 | `open_pick_success_leaves_intent_open_and_no_late_refund` | D-6040(a) negative control | POST success with open pick | Intent not ended, no refund task | Existing behavior pin |
| T746 | `emergency_post_decline_uses_wall_clock` | FEE-020, PICK-044, TD-FEE-24 | POST opens intent and declines, manual clock 22:00 Arizona | Card-fix due 23:00 | Expected red on old implementation |
| T746 | `emergency_get_then_post_decline_uses_wall_clock` | D-6117 F2 | GET opens intent; POST declines same intent | Single create, single confirm, 23:00 deadline | Expected red on old implementation. Direct flag observation is BLOCKED by public reader absence; the deadline checks the flag's effect. |
| T746 | `ordinary_get_then_post_decline_uses_business_clock` | FEE-020, TD-FEE-24 negative control | GET then POST of ordinary job at 22:00 | Due next 09:00, not 23:00 | Business clock open 08:00–20:00, every day, per `app/core/src/clock.rs:120–153` |

## Open gaps, ambiguities and decisions

1. **T746 `kit/prompts/T746.md:9,11` — full assembled router vs fake Stripe.** `app/server/src/release_sink.rs:87` defines `StripeHooks` as `Arc<StripeWebhook<StripePayments, PickReleaser>>`; `app/server/src/lib.rs:124–129,541–551` fixes that concrete type for assembly. The payment file therefore uses the existing generic served handler pattern from `app/server/tests/confirm_route.rs` and `confirm_press_moves.rs`. It drives the real route and production sink but does not prove full composition-root wiring. A generic injection seam or local HTTP Stripe stand-in is needed for strict full-router coverage. No new production seam was invented.
2. **T746 prompt:9 — wording placement.** Earlier sentence says “under the card”; D-6117 F5 and acceptance:11 override it. Draft asserts between “Before you confirm” and the card-off block; exact enabled `Card` heading placement remains unverified. Heading/list structure is checked, but full axe coverage still needs Ally with a populated state. `tests/a11y/page_states.ts` is shared; no change supplied because the brief restricts delivery to owned test paths and no run determined a fixture change was needed.
3. **T746 prompt:9,11 — emergency stored flag.** `payments::card_fix_window` gives the real deadline; `open_intent` stores `emergency` on insert and does not replace it on conflict (`app/payments/src/charge.rs:141–191`). The tests observe both creation paths via subsequent decline. There is no public direct emergency-flag reader used by the supplied server fixtures. Direct per-step flag checks and the 95% branch-coverage measurement on the future `press_end.rs` are not certified. Missing pick and non-Stripe errors remain explicit BLOCKED vectors. Do not claim 95% until coverage is measured.
4. **T746 prompt:9 — free-text/unknown codes.** The supplied draft discusses text placeholders but the authoritative task does not specify exact wording for `text` or unresolved codes. The supplied tests pin the explicitly required multiple-choice wording and privacy. They do not invent a free-text display contract or assert an undocumented placeholder.
5. **T746 prompt:33–64 — size budget.** The two standalone files copy existing fixtures to stay within owned paths and use public APIs, but together exceed the task's 600 changed-line budget even before production changes. Treat this as a PLAN GAP: resolve budget or approve a reusable harness before claim. Do not silently delete assertions or change unowned files to meet the cap. The files are independent pre-claim drafts, not a compliant final patch. Rustfmt may expand their line count further.
6. **T920 prompt:9,11 — “short served check.”** No new test path is owned. Suggested run-log check below; it needs an authorized owner session, the actual keyed binary and an isolated database. No existing spec changed. The fake sender is an arbitrary distinct fictional 202-area-code number; exact number is not prescribed. `+12025550199` had no matching occurrence in the source scan. Recheck against latest main and test both off and on, then restore off or dispose of the isolated DB.
7. **T749 prompt:9,11 — no test path.** The draft notes historical failure of `td_sec_44_the_quote_form_acts_once_and_bounces_a_phone_number` in `docs/handoff/drafts/T749.md`; this snapshot alone cannot establish causation or present green status. Run the prior failure on current main and the candidate without modifying its assertions.
8. **Fixture caveats.** The new files follow existing harnesses, but no compilation or PostgreSQL execution was possible here. The answer tests use real begin-job and record-answer APIs, not the full SMS dispatch. The money fixture computes a 22:00 Arizona instant from the current UTC day and supplies it to the manual clock and sign-in. Verify this with the project DB/clock constraints. A failing status, setup assertion or compile error is a fixture issue until proven otherwise, not evidence the product regression is reproduced.

## Run on the claim base

Rust toolchain (`cargo`, `rustc`, `rustfmt`) and PostgreSQL client were not installed in this environment. No Rust compile, rustfmt, coverage, E2E, a11y, gitleaks, PII scanner or smoke result is claimed. Static checks were limited to owned paths, environment diff, existing-reference searches, API/source inspection, and archive integrity. No external sources used.

```sh
# T746 — copy both new files to the claim base, then format, compile, run and compare red/green.
rustfmt --edition 2024 app/server/tests/job_answers_shown.rs app/server/tests/confirm_press_ended.rs
cargo test -p askhava-server --test job_answers_shown -- --test-threads=2
cargo test -p askhava-server --test confirm_press_ended -- --test-threads=2
cargo test -p askhava-server --test action_links_route --test job_page_route --test confirm_route --test confirm_press_moves
# Then task's coverage, Ci, Twin and Ally gates. Preserve ConfirmFacts struct literal compatibility.

# T749 — BEFORE and AFTER the worker deletes the two members only.
grep -rn business_pick_waiting app tests scripts
cargo test -p askhava-messaging
python3 -m pytest -q tests/docs/test_template_scan.py tests/docs/test_no_phone_numbers_in_templates.py tests/docs/test_campaign.py
cargo test -p askhava-server --test action_links_route td_sec_44_the_quote_form_acts_once_and_bounces_a_phone_number -- --exact
```

T920 run-log procedure: use the existing keyed E2E server and its worker, verify the fake sender is configured in both environments without printing other environment values. Use a freshly stepped-up owner to open `/owner/settings`; the business texting status should be off. Verify the business notices/signup view still has texting off with the number set. POST the actual `/owner/business-texting` form with the correct CSRF and fake provider filing (`to=file`, date, reference, answer, `allowed=yes`, campaign reference). Re-read and confirm filing alone did not turn texting on. POST `to=on`, expect the served success notice and then the business notices/signup view reflecting texting on. POST `to=off` or destroy the test database. Run the full E2E and a11y suites unchanged, gitleaks and PII scan using the repo's gates. If anything changes unexpectedly, report exact spec and line as PLAN GAP rather than editing assertions. This is a proposed manual served check, not an executed result.
