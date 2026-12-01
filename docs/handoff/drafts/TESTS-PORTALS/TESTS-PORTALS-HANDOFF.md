# TESTS-PORTALS — CR-PORTALS regression handoff

**Status: uncompiled test drafts.** Six new Rust test targets, 47 named tests; no production or existing test files changed. Main behavior below is a prediction from the supplied snapshot, not a measured result. Cargo, rustc, rustfmt and PostgreSQL client are not available in this runtime. No test, format, migration, baseline red/green, CI, Twin or Ally result is claimed. Copied fixtures are from the uploaded repository and all data is synthetic.

## Matrix

All paths are relative to `repo/app/server/tests`. Expected assertions describe the desired rule, not current main. FAIL means predicted red if the defect is reproduced; PASS means expected control.

| Finding | Test function | Vector | Path driven | Main prediction | Notes |
|---|---|---|---|---|---|
| P03 | `p03_reuse_delete_first_copy` | reuse delete first copy | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | FAIL | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_reuse_delete_first_signin` | reuse delete first signin | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | FAIL | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_reuse_other_first_copy` | reuse other first copy | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | FAIL | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_reuse_other_first_signin` | reuse other first signin | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | FAIL | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_replace_delete_first_copy` | replace delete first copy | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | FAIL | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_replace_delete_first_signin` | replace delete first signin | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | FAIL | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_replace_other_first_copy` | replace other first copy | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | PASS | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_replace_other_first_signin` | replace other first signin | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | PASS | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_isolated_delete` | isolated delete | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | PASS | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P03 | `p03_no_delete_challenge` | no delete challenge | `/h/my-data/request → /h/my-data/code; /h/sign-in as applicable` | PASS | Conditional on modeled provider behavior; confirmed audit and contact retention for overlap. |
| P02 | `p02_shared_inbox_wrong_pick` | shared inbox wrong pick | `/b/picks/{pick}/confirm[/code]` | FAIL | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P02 | `p02_shared_inbox_correct_pick` | shared inbox correct pick | `/b/picks/{pick}/confirm[/code]` | PASS | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P02 | `p02_signed_out_wrong_pick` | signed out wrong pick | `/b/a/confirm/{pick}/{token}` | FAIL | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P02 | `p02_shared_link_wrong_pick` | shared link wrong pick | `/b/a/confirm/{pick}/{token}` | FAIL | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P02 | `p02_correct_link_and_replay` | correct link and replay | `/b/a/confirm/{pick}/{token}` | PASS | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P02 | `p02_link_five_tries` | link five tries | `/b/a/confirm/{pick}/{token}` | FAIL | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P02 | `p02_link_resend_five_tries` | link resend five tries | `/b/a/confirm/{pick}/{token}` | FAIL | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P02 | `p02_expired_link` | expired link | `/b/a/confirm/{pick}/{token}` | PASS | Destination-scoped recording Verify; press asserts terms/charge boundary; link asserts consumption/session boundary. |
| P04 | `p04_one_invalid_passkey` | one invalid passkey | `/owner/sign-in[/passkey]` | FAIL | Bounded SQLx pool; no sleeps; normal refusal or valid TOTP. |
| P04 | `p04_one_totp_step_up` | one totp step up | `/owner/step-up` | FAIL | Bounded SQLx pool; no sleeps; normal refusal or valid TOTP. |
| P04 | `p04_four_invalid_passkey` | four invalid passkey | `/owner/sign-in[/passkey]` | PASS | Bounded SQLx pool; no sleeps; normal refusal or valid TOTP. |
| P04 | `p04_four_totp_step_up` | four totp step up | `/owner/step-up` | PASS | Bounded SQLx pool; no sleeps; normal refusal or valid TOTP. |
| P01 | `p01_stale_yes` | stale yes | `/h/requests/{number}/photos` | FAIL | Actual hidden preview fields; photo IDs/card list/answer rows; remove audit where applicable. |
| P01 | `p01_stale_remove` | stale remove | `/h/requests/{number}/photos` | FAIL | Actual hidden preview fields; photo IDs/card list/answer rows; remove audit where applicable. |
| P01 | `p01_double_yes` | double yes | `/h/requests/{number}/photos` | FAIL | Actual hidden preview fields; photo IDs/card list/answer rows; remove audit where applicable. |
| P01 | `p01_double_remove` | double remove | `/h/requests/{number}/photos` | FAIL | Actual hidden preview fields; photo IDs/card list/answer rows; remove audit where applicable. |
| P01 | `p01_current_preview` | current preview | `/h/requests/{number}/photos` | PASS | Actual hidden preview fields; photo IDs/card list/answer rows; remove audit where applicable. |
| P01 | `p01_wrong_job` | wrong job | `/h/requests/{number}/photos` | PASS | Actual hidden preview fields; photo IDs/card list/answer rows; remove audit where applicable. |
| P01 | `p01_card_already_shown` | card already shown | `/h/requests/{number}/photos` | PASS | Actual hidden preview fields; photo IDs/card list/answer rows; remove audit where applicable. |
| P06 | `p06_send_csrf_bad_first` | send csrf bad first | `/b/step-up/send` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_send_csrf_good_first` | send csrf good first | `/b/step-up/send` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_send_return_bad_first` | send return bad first | `/b/step-up/send` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_send_return_good_first` | send return good first | `/b/step-up/send` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_send_code_bad_first` | send code bad first | `/b/step-up/send` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_send_code_good_first` | send code good first | `/b/step-up/send` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_send_unknown` | send unknown | `/b/step-up/send` | PASS | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_check_csrf_bad_first` | check csrf bad first | `/b/step-up/check` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_check_csrf_good_first` | check csrf good first | `/b/step-up/check` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_check_return_bad_first` | check return bad first | `/b/step-up/check` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_check_return_good_first` | check return good first | `/b/step-up/check` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_check_code_bad_first` | check code bad first | `/b/step-up/check` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_check_code_good_first` | check code good first | `/b/step-up/check` | FAIL | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_check_unknown` | check unknown | `/b/step-up/check` | PASS | Both orders; reject 422 before counters/Verify/session effects. |
| P06 | `p06_normal_form` | normal form | `/b/step-up/send + /b/step-up/check` | PASS | Both orders; reject 422 before counters/Verify/session effects. |
| P05 | `p05_a_then_b` | a then b | `send_step_up_code/check_step_up_code + require_step_up` | FAIL | Two independent cookies; fixed bucket clock; route-level clock seam unavailable. |
| P05 | `p05_b_then_a` | b then a | `send_step_up_code/check_step_up_code + require_step_up` | FAIL | Two independent cookies; fixed bucket clock; route-level clock seam unavailable. |
| P05 | `p05_later_bucket` | later bucket | `send_step_up_code/check_step_up_code + require_step_up` | PASS | Two independent cookies; fixed bucket clock; route-level clock seam unavailable. |

## Ambiguities, blocked vectors and integration notes

- **P01** `app/portals/templates/photo_upload.html:8–17` and `app/intake/src/photos.rs:358–409`: tests capture hidden fields from actual preview HTML and submit them to the current job route. If the fix instead changes form action or uses HTML entity-encoded values, update the test browser helper to follow the actual form action/decode entities; do not weaken the binding assertions. Tests age A in the isolated fixture via literal SQL, rather than wait for real time. Wrong-job control is cross-homeowner; same-homeowner split-job pin remains in `photo_upload_route.rs:400+`. No independent simultaneous press interleaving test is added; repeated stale presses are sequential. Scratch storage uses the existing fixture's temp-folder pattern.
- **P02** `app/server/src/action_links.rs:781–870`, `app/portals/src/confirm_pay.rs:1636–1659`: separate route boundaries; a link 303 is not a charge. Direct Confirm vectors use the existing `confirm_route` picked fixture and counted Stripe; verify eligibility and the correct-pick terms assertion on main before trusting red. Link expiry control is not local challenge expiry. BLOCKED: independent challenge expiry (no persisted local Confirm challenge; real-now clock is used in direct Confirm). Direct shared-inbox five-try/resend/replay variations are not separately delivered; these are covered at link boundary only and must be extended to direct path. No explicit release-table assertion is delivered. A provider-valid code to the wrong pick must not reach Verify.
- **P03** `app/portals/src/code_challenge.rs:4–10,56–95`; `app/adapters/src/verify.rs:33–90`: the stateful fake models reuse and replacement, consumes approved proofs, and never contacts Twilio. Live provider behavior is BLOCKED pending authorized sandbox verification. Reuse-mode overlap tests assume both sends are accepted; if the chosen fix explicitly serializes/refuses overlapping sends, adapt fixture to assert that explicit refusal and no cross-purpose action, rather than demand a second send. In replacement mode other-first the earlier proof is already stale at the provider, so expected control is PASS. No-delete control uses a nonexistent numeric request. Contact retention and confirmed audit are checked, but a separate purge-queue assertion is not supplied.
- **P04** `app/portals/src/owner_auth.rs:538–562`, `app/server/src/owner_signin.rs:404–433`: max-one and max-four pools use the SQLx-created isolated DB connection options and a two-second acquisition timeout. BLOCKED: deterministic max-two concurrent saturation requires a barrier inside the first internal acquire, not exposed in route harness; no sleep-based substitute. TOTP uses the existing route harness real clock; run with adequate timing margin. Security log assertion is the harness's thread-local capture, not a complete background audit assertion.
- **P05** `app/server/src/business_step_up.rs:73–75`, `app/portals/src/step_up_page.rs:194–309`: route builds SystemClock internally. BLOCKED deterministic HTTP bucket timing; fixed-time public send/check/gate tests are used. They do not submit a guarded change via HTTP; gate refusal is checked directly. Whether second session should receive a new code or an explicit waiting state remains a product ruling. Tests allow a non-Fresh state in the same bucket, but require normal send/check in a later bucket. Do not silently impose simultaneous freshness or overwrite policy beyond SEC-038.
- **P06** `app/server/src/business_step_up.rs:187–217`: send route accepts `code` as a parsed key even though unused; duplicates of it must still fail parse. Unknown control currently includes a repeated unknown key (first alone suffices). Counter snapshot includes core rate limits, login-link count, code-try count, session count and the actual freshness gate. No real contact values, tokens or OTPs are printed by new assertions.
- **Formatting/build limitation:** inherited fixtures and new code need rustfmt; some helpers will exceed the requested 50-line threshold after formatting. Broad copied imports/helpers are allowed in these drafts; trim unused ones when running the actual compiler. No claim of clean compilation or clippy. The test matrix and target names are verified against the six files, not compiler-discovered.

## Run on unchanged main first

From repository root, with the pinned Rust toolchain and repository's migrated PostgreSQL 16 test configuration:

```sh
# Format only the six new test files before checking the workspace.
for t in photo_answer_binding confirm_code_pick_binding code_purpose_overlap owner_auth_pool_one step_up_two_sessions step_up_duplicate_fields; do
  rustfmt --edition 2024 app/server/tests/$t.rs
  cargo test -p askhava-server --test "$t" -- --test-threads=2
done
```

Correct fixture/compilation issues without changing the intended assertions. Record actual red/green results and unresolved vectors before assigning production changes. Re-run the new targets plus the corresponding existing server route tests and SEC-055 security tests after remediation. No security gate sign-off is implied.
