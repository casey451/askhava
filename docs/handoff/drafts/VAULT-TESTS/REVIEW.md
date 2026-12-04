# VAULT-TESTS — D-6194 test-first handoff

**Status: uncompiled, unexecuted draft; not a green handoff.** Three new test files, 32 named tests. Based on the supplied repository snapshot and its T924–T926 prompts, CR-VAULT findings, and existing test fixtures. No production source, existing test, task status, or decisions log is changed. The container has neither Cargo nor rustfmt; no baseline result or defect classification is claimed. The tests must be compiled and run on unchanged main before fixes. Any baseline failure caused by the harness must be corrected before treating it as a product defect.

## Coverage matrix

All test names below refer to the three files under `tests/integration/tests/` in this bundle. A suffix in braces expands to the corresponding separate test names.

| Finding | Test fn | Path driven | Expected | Notes |
|---|---|---|---|---|
| V03 | `v03_sms_callback_not_sealed` | `receive_raw_reply` → stored address → registered read | Reject or strip callbacks; ZIP, unit and house number remain | Six phone spellings in a loop; first failure stops later spellings. |
| V03 | `v03_chat_callback_not_sealed` | Verified chat → `chat_raw_message` → stored address | No callback stored | Six spellings; separate clean chat control not supplied. |
| V03 | `v03_readback_legacy_address` | `read_for_readback` | No callback in first street segment | Exercises real vault reader, not the complete IVR path. |
| V03 | `v03_paid_release_clean_control` | SMS → verified fake Stripe payment → server `PickReleaser` | First name and clean address shown | Positive paid control; contact is linked through the intake answer. |
| V03 | `v03_paid_release_callback` | Same real paid release path | No callback shown | Intake rejection or removal allowed. Paid chat release is not separately driven. |
| V10 | `v10_request_id_phone_shapes` | `request_span` with recording tracing subscriber | Unsafe IDs logged as invalid | Includes numeric-only and seven-digit letter-bearing ID. |
| V10 | `v10_request_id_control` | Same span | Short letter-bearing ID preserved | `req-42` and six digits. |
| V11 | `v11_onsite_release_refused` | `grant_for` | OnsiteContact and Phone denied; Name/Address permitted | **BLOCKED:** actual proof-consuming read requires an approved test path or seam. No direct release-proof mint in these files. |
| V04 | `v04_{cancel,close,dispute}_before_claim` | Server `PickReleaser` → post-settlement contact lookup → release claim | MovedOn; zero release rows, release notices, vault reads and open lines | Separate transactions; intake-table lock and observable blocked backend. Verify checkpoint on baseline. |
| V04 | `v04_claim_before_{cancel,close}` | Real paid sink, then finality and close | Valid release survives historically; line closes | Reverse committed order, sequential control, not a simultaneously blocked reverse race. |
| V04 | `v04_claim_before_dispute_policy_pin` | Real release → recorded dispute → released view | Preserve current paid-view behavior | Pin expectation must be confirmed on baseline; no new product rule. Post-refund view policy is not yet pinned. |
| V05 | `v05_{demotion,refused_status}_before_open` | Real release → `released_view` → vault SELECT | NotFound and no successful vault read | Separate connections; table lock. Refused status is seeded directly; no full status-transition workflow. |
| V05 | `v05_open_before_{demotion,refused_status}` | Authorized real view → revocation → re-view | First view works; subsequent view refused, no new read | Sequential reverse order. |
| V06 | `v06_{cancel,close}_before_retry_assignment` | `retry_line` → masked number allocation | No open line or routing | Allocation advisory lock; release binding seeded. |
| V06 | `v06_retry_assignment_before_{cancel,close}` | `retry_line` → finality → retry → routing | Initial assignment succeeds, final retry opens no line | Sequential reverse order. |
| V06 | `v06_{cancel,close}_before_initial_assignment` | Real server release → initial masked-line allocation | No open line after finality; no extra vault read | Legitimate release/read may precede finality. The reverse initial order is covered by the V04 release-first controls. |
| V08 | `v08_single_letter_known_name` | Contact-aware `read_inbound_for` → gated `read_intake` → recording transport | Known initial absent; job words remain | Fake Q possessive. |
| V08 | `v08_age_word_spec_pin` | Same actual AI path | Fixed age word survives | AI-003 exception takes precedence over review. |
| V08 | `v08_ordinary_name_control` | Same actual AI path | Ordinary known name removed; job words remain | Positive scrub control. |
| V08 | `v08_debug_redacts_processed_words` | `scrub` → Debug | Processed words absent | Pure regression test for Debug. |
| V09 | `v09_signed_out_replay_refused` | Real homeowner photo GET route | Refusal, no image and no successful open audit | **BLOCKED:** issuer lacks viewer/purpose arguments; anonymous replay is not the full authenticated viewer A/B test. |
| V09 | `v09_purged_photo_link_refused` | `issue_link` → `open_link` → purge → reopen | Original opens; purged token dead; no new audit | Purge pin. |
| V09 | `v09_deleted_photo_link_refused` | `issue_link` → `open_link` → deletion → reopen | Original opens; deleted token dead; no new audit | Deletion pin. |

## Blockers and ambiguities to resolve before claiming complete coverage

- V11: add an approved proof-consuming vault test in the allowed privacy/server test path; the registry check alone cannot prove denial/audit behavior. D-1894 forbids a new release mint in an ordinary integration crate.
- V09: exercise authenticated viewer A versus B, different purposes, and authorization revocation without deleting the photo. Current issue_link has no viewer/purpose argument; design the appropriate production issuer/session seam without weakening the test. Anonymous replay and purge are narrower tests. Verify the exact intended route and clock in the real harness.
- V06: add business-side CALL-005 two-wrong-PIN/read-back with a linked business phone and no-show/fraud-refunded interleavings. Current routing check uses the homeowner caller. Add simultaneous reverse-order races where the task requires them.
- V04: post-legitimate-release refund policy remains a product ruling. Do not change it just because a static report calls it a defect. Confirm the dispute pin on main and add the refund pin.
- V05/V06: a correct lock-based fix may acquire the authorization/job lock before the chosen downstream checkpoint. That can make the test's attempt to commit the disqualifier block instead. The bounded timeout is a harness failure, not a defect; relocate the synchronization checkpoint or explicitly witness which transaction acquired the serialization lock. Do not weaken the expected security outcome.
- V03: split grouped phone spellings into independently reported cases if the runner needs every spelling to execute despite earlier failures; add clean chat and paid chat controls, additional actual IVR read-back coverage. The current tests use both raw intake paths but paid release is driven from SMS.
- The date source in phone fixtures is anchored once per process; the payment fixtures use a fixed clock. Verify fixture timestamps against DB retention and actual webhook/payment prerequisites. Review all dynamically constructed SQL, status labels, SQL role grants, and public API signatures in the real build. Confirm the release-notice control actually seeds an eligible recipient. Rustfmt has not been applied. Function/doc/style compliance has not been validated by repository tooling.
- The race forward cases use observed PostgreSQL blockers and no sleeps; reverse cases establish commit order sequentially. They are not a substitute for a concurrent reverse-order lock witness if that is required by the acceptance gate.

## First run on unchanged main

Copy only the three Rust files to their exact owned paths. Keep this review as a handoff artifact rather than a production code change. Run from repository root with the repository's supported PostgreSQL test setup and SQLx configuration:

```sh
cargo fmt --all -- --check
cargo test -p askhava-integration --test vault_phone_grant_review
cargo test -p askhava-integration --test vault_release_races
cargo test -p askhava-integration --test vault_scrub_photo_review
```

Run rustfmt on the three new files only if formatting is required; do not change existing tests. Retain full logs and separate compilation, fixture/setup, timeout, and assertion failures. A passing vector is a pin only after the baseline has actually run. Fix only validated product defects, then run the same tests and the task's required gates. No results file is fabricated.
