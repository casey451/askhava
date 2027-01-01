# TESTS-GATEC2 — T942 / T953 test handoff

**Status: source-reviewed, not executed.** Both standalone Rust integration test targets are provided. Install both `.rs` files in `app/server/tests/`. Do not change product code before recording the red/green results on unchanged main. No production files are modified. Fake data only.

## T942 / Q02: root cause and exact change

The supplied run log reports three ROC failures during setup, not at the intended security assertions. The code establishes the cause: the original fixture always constructs `Price::Firm(cents)` (input `qjcl_q02_current_eligibility.rs.txt:507–509`), then silently returns false when `parse_quote` rejects that form (`:513–530`). For `hvac_repair / AC not cooling` the real quote format is `diagnostic_visit`, not firm (`repo/docs/catalog/categories.yaml:96–113`; the loader embeds this exact file at `app/catalog/src/loader.rs:15`). `app/quotes/src/quote_rules.rs:40–65` reads the stored job facts, catalog job type and issued card; `app/quotes/src/formats.rs:23–32` chooses the actual format. `app/quotes/src/intake.rs:367` calls `format_of`, which maps `Price::Firm` to `Format::Firm` and `Price::VisitFee` to `Format::DiagnosticVisit`, rejecting mismatches with `Bounce::WrongFormat` (`:546–565`). The fixture never reaches `submit_quote_with_facts` in those failed HVAC controls.

The exact repair is to pass `rules.format` into `form` and construct `Price::VisitFee(cents)` for `Format::DiagnosticVisit`, leaving the existing firm path intact. No Q02 assertions, license seeds, card construction, amounts, answers, timestamps, or test vectors have been changed. Plumbing `drain clearing` explicitly overrides the category's diagnostic format to firm (`docs/catalog/categories.yaml:74–94`); one-time termites also use firm (`:254–272` and `formats.rs:28–30`). HVAC's set visit tier stays $25 (`categories.yaml:106`, `payments/src/rules.rs:330–347`, `picks/src/service.rs:748–763`), so the existing fake's 2500-cent fee is appropriate.

### Why the other setup conditions are not the cause

- The input card builder reads the real holder, and `carded` asserts the real rules exist before attempting the quote. `licensing/src/service.rs:291–320` persists the ROC number and Active check; `licensing/src/holder.rs:224–253` uses that stored number to look up all active classes. Both initial R-39 and R-37 are seeded, and removal explicitly retains R-37. No invented credential or eligibility bypass is needed.
- The original fixture opens the job and sends the card at current time before submitting; `intake.rs:640–660` checks the card, 24-hour window, job status and edit restrictions. These are reached only after successful parsing. `quote_facts.rs:40–48` forwards a non-Saved result without writing facts; its five answers are not a separate gate (`:4–10`).
- The current Confirm verdict checks account and ROC freshness but not current per-job class coverage (`portals/src/confirm_moves.rs:75–106`, `picks/src/confirm.rs:203–219`). A fresh Active check for retained plumbing alone is therefore expected to allow the HVAC Confirm on main, which is exactly the red vector T942 should address. This is a prediction until the repaired fixture is executed.

## T953 / D-6305 (1): deterministic GET/create interleaving

The test uses the authenticated served Confirm router and security headers from the supplied Q02/`confirm_press_moves.rs` harness, with the same `PaymentsAdapter`, `IntentStripe`, `ApprovalSecret`, `StripeWebhook` and real `PickReleaser` pattern also demonstrated in `safe_mode_release_once.rs:233–275`. It uses a one-time pest quote because the previous run demonstrates the pest positive control is green; no ROC fixture issue can mask this independent finding.

The GET takes its waiting-pick lock, stamps the opening, then commits before `card_section` (`portals/src/confirm_pay.rs:1352–1364`). `card_section` calls `ensure_customer` and `open_intent` (`:1446–1476`). In `payments/src/charge.rs:151–189`, `open_intent` drops the DB connection before calling the provider and inserts the intent only after receiving the ID; there is no post-create finality check. The PICK-050 waiting-pick end commits via `picks/src/cant_take.rs:81–95,141–165`. The resulting late intent can remain open locally even though no charge should be possible.

The race uses a test-owned PostgreSQL transaction-scoped advisory lock (bigint key `9536305`, database-local). The fake create counts its entry and blocks on that lock before returning the newly created ID. The test observes the actual **ungranted** lock in `pg_locks`, verifies no open intent is recorded, commits a real `cant_take` end, verifies the pick is no longer waiting and the job returned to Quotes ready, then releases the lock. The real GET resumes. No sleeps; bounded timeouts fail explicitly if the barrier is never reached or the interleaving deadlocks. The red assertion checks `payments.pick_intent.ended_at` rather than merely counting calls; it separately checks no reserved charge attempt, no provider confirm, and no client-secret marker in the GET response.

The subsequent POST and auto-confirm tests each open a real intent, end the pick through the public API, then call the actual respective entry point. The off-session test seeds a saved card, Stripe written answer and owner tick *before* page pick; a positive control with the same setup verifies the tick is actually chargeable while live. The fake counts all confirms and off-session confirms separately. Fixed SQL literals and bound pick IDs only.

### BLOCKED — provider-side cancellation and retry proof

`payments/src/charge.rs:67–84` defines `IntentStripe` with create and confirm only. T953 explicitly requires a new idempotent provider-cancel seam and persisted retry obligation if cancellation is uncertain. Neither exists in this snapshot. The test contains `// BLOCKED:` at the missing assertion. The local row cleanup regression is runnable in principle against the current interface; **a passing local assertion is not evidence of remote Stripe cancellation**. After the product seam is added, extend the fake to track individual remote intent states, cancel calls and cancel idempotency keys; assert the raced intent is canceled or otherwise nonusable, live intents are not canceled, repeated cleanup is idempotent, ambiguous cancellation creates a durable retry, and charging/succeeded intents retain reconciliation. Do not substitute a fake cancel call that the production path never invokes. Do not mark T953 complete based on this handoff alone.

## Test matrix — predictions, not newly observed runs

| Test fn | Vector | Path driven | Predicted on unchanged main | Notes |
|---|---|---|---|---|
| `q02_paused_pest_cannot_submit` | Paused agency attestation after card | `quote_rules` → `parse_quote` → `submit_quote_with_facts` → `page_quotes` | RED | Prior run already demonstrated red. |
| `q02_paused_pest_cannot_confirm` | Paused attestation after pick | Served GET → POST → Confirm recheck | RED | Prior run already observed 1 confirm, expected 0. |
| `q02_unpaused_pest_can_confirm` | Valid agency attestation | Served GET → POST | GREEN | Prior run observed green. |
| `q02_removed_roc_class_cannot_submit` | R-39 removed, R-37 retained | Real quote rules and submit, plumbing positive control | RED | HVAC setup should now pass; red at no-quote assertion. |
| `q02_removed_roc_class_cannot_confirm` | R-39 removed after pick | Served GET → POST → Confirm recheck | RED | Expected red at no-charge assertion, not `valid quote`. |
| `q02_covered_roc_class_can_confirm` | Valid R-39 and fresh check | Served GET → POST | GREEN | Previously failed only in setup. |
| `get_ending_during_create_leaves_no_open_intent` | End during provider create | Served GET → `card_section` → `open_intent`, concurrent PICK-050 end | RED | Expected red at local open-intent assertion; remote cancel assertion blocked. |
| `live_get_keeps_one_intent` | Two live GETs | Served GET → real `open_intent` | GREEN | One create, same local intent, zero attempts. |
| `live_get_then_post_charges_once` | Normal GET then POST | Served GET/POST → payment confirm | GREEN | One create, one confirm and one reserved attempt. |
| `ended_after_get_refuses_post` | End after live GET, then POST | Served POST → `waiting` / `attempt_state` | GREEN | Explicit ended JSON plus zero new attempts/confirms. |
| `ended_after_get_refuses_auto_confirm` | End after live GET with armed tick | `picks::api::auto_confirm` | GREEN | `Skipped(NothingToCharge)` and zero confirms. |
| `live_get_allows_armed_auto_confirm` | Live GET with armed tick | `auto_confirm` → `charge_off_session` | GREEN | Positive off-session control; one confirm/attempt. |

## Verification and integration

No `cargo`, `rustc`, `rustfmt`, or runnable repository test toolchain is available in this environment. Rust compilation, formatting enforcement and PostgreSQL execution are therefore **unverified**. The Q02 change was checked by diff against the original, and the new test was source-reviewed against the supplied interfaces. The baseline output in the inputs is the only actual test execution evidence. No assertion has been reported as newly passing or failing.

On the overseer's Rust/PostgreSQL 16 checkout, use the existing project test environment and run these commands before product changes:

```sh
rustfmt --edition 2024 app/server/tests/qjcl_q02_current_eligibility.rs app/server/tests/confirm_get_intent_cleanup.rs
cargo test -p askhava-server --test qjcl_q02_current_eligibility -- --test-threads=2
cargo test -p askhava-server --test confirm_get_intent_cleanup -- --test-threads=2
```

Confirm the actual crate package name against `app/server/Cargo.toml` if the checkout differs. Record full output and distinguish any setup error from the intended red assertion. If Q02's ROC controls are not green on unchanged main, investigate the reported error rather than weakening an assertion. Repeat the race test on an unchanged main and again after T953 with the provider seam assertions added. Both test targets must then be green after their corresponding product fixes; the missing provider cancellation/retry tests remain an explicit gate.
