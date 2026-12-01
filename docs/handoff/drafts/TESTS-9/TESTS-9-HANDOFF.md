# TESTS-9 — Laftly test handoff

**Status: PARTIAL / UNRUN.** Source: supplied TESTS-9 snapshot only. T894 and T895 test drafts exercise existing public APIs (T895 uses the explicitly authorized in-crate `queue_body`). T859 has seven executable draft tests and blocked endpoint vectors. No production files changed. The shared test module registration is the single change to an existing test file, as expressly requested by T895's goal. No existing test bodies changed.

## Coverage matrix

| Task | Test fn / vector | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T859 | web_photo_text_queues_no_sms | TXT-034, CON-021 | verified check_code → photo_text | None, zero rows | Existing API; isolates text fallback |
| T859 | sms_photo_text_unchanged | INT-044 | receive_text → photo_text | exact reask template and recipient, +1 row | Positive control |
| T859 | ordinary_request_keeps_64k_cap | SEC-042, D-5989 #6 | build_router → POST /request | 413, zero rows | Correct pre-session token |
| T859 | ordinary_cross_site_still_refused | SEC-042 | same route, oversized cross-site form | 403, zero rows | Outer guard precedence |
| T859 | default_router_does_not_mount_upload | D-6036 | build_router → proposed upload path | 404 | Proposed path and no code keys; update to landed route constant and add fully configured production fixture at claim |
| T859 | carrier_picture_never_borrows_sms | CON-021, D-5989 #12 | note_picture_text → run_picture_text_at → source boundary | no source call, photo and outbox unchanged | Earlier historical SMS record seeded as DB owner; spy checks pre-fetch refusal, not a concurrent attachment race |
| T859 | carrier_picture_own_sms_reaches_source | INT-044, CON-021 | same real task path | source called once | Spy yields ReAsk; not full storage/step-9 positive proof |
| T859 | step9_happy / golden order | INT-044, D-5989 #8 | guarded opt-in route → verified page dispatch | exact preview, >64 KiB success, no SMS, ordered next step | BLOCKED: missing fixture and signatures |
| T859 | limit / malformed_boundary / repeated_csrf / repeated_photo / repeated_job / missing_field / unknown_field / mixed_file_action | D-5989 #6 | multipart guard + parser | reject invalid, no writes; boundary control succeeds | BLOCKED: missing route, parser contract |
| T859 | wrong_csrf / missing_csrf / cross_site_valid_csrf | SEC-042 | guarded upload endpoint | 403, one security event, no writes | BLOCKED: missing opt-in router |
| T859 | same_contact_other_session / wrong_request / wrong_job / unverified_key | D-5989 #7 | page authorization | refuse before storage | BLOCKED: missing verified dispatch |
| T859 | stale_preview_confirm / stale_preview_remove | D-6036 | explicit photo-ID actions | old ID cannot act on new photo, replay no duplicate | BLOCKED: action API unspecified |
| T859 | after_card / after_close / after_step10 / after_sms_handoff | D-5989 #7 | guarded upload | no mutation | BLOCKED: missing verified dispatch |
| T859 | handoff_then_upload / upload_then_handoff | D-5989 #7 | common homeowner lock | both serial orders, no stale mutation | BLOCKED: missing route and lock seam; use observed lock/barrier, never sleep |
| T859 | safe_hold_warning_first | INT-004, D-5989 round 1 | dispatcher finalizer | warning first; no mutation until SAFE | BLOCKED: missing finalizer |
| T859 | malformed_image / heic / too_small / too_many_pixels / replay / failed_commit | INT-044, PRIV-025, D-6036 | real cleaner + photo storage + dispatch | refuse invalid, exact notices; no duplicate or false success | BLOCKED: missing route/composition; no dummy endpoint |
| T859 | carrier processing revalidation race | D-5989 #12 | real worker, original request under lock | no stale attachment or advance | BLOCKED: lock seam not specified; early gate test is not sufficient |
| T894 | quote_update_never_borrows_sms | CON-021, TXT-017 | real quote_update_step | NoConsent, no outbox | Consent record relocation copied from existing fixture, owner-only SQL |
| T894 | eligible_job_text_exact_row | TXT-011, CON-021 | actual all_windows_ended event → job_text_step | +1 exact template/contact/[job], replay AlreadyQueued | Existing APIs |
| T894 | second_job_after_real_close | D-6038 #7, TD-JOB-05 | begin_job twice → numbered receive_raw_reply twice → job_text_step | cancelled jobs, request closed, durable links retained, legacy markers gone, exact row; job_homeowner None | Synthetic supported event at current version, not a claimed emission by CLOSE |
| T894 | ambiguous_job | D-6038 | two live durable mappings → both dispatchers | NoRequest, None, zero rows | DB-owner adversarial setup |
| T894 | ambiguous_with_closed_candidate | D-6038 | one live and one closed mapping | same refusal | Closed competitor genuinely closed |
| T894 | first_job_unique | D-6038 | first and durable mapping for same request | exact owner/language and row | Deduplicates same request |
| T894 | first_job_only | D-6038 | real job, historical first-only fixture → resolver | exact owner/row | Synthetic current-version event |
| T894 | missing_or_legacy_only | D-6038 | real job, no mapping then legacy-only answer | NoRequest, no rows | No production role privileges changed |
| T895 | matching_recipient | CON-007, TXT-011 | queue_body | one exact recipient/template/subject row | Positive control |
| T895 | cross_a_b | CON-021 | queue_body | NoConsent, zero rows | Both independently consented |
| T895 | cross_b_a | CON-021 | queue_body | NoConsent, zero rows | Reverse direction |
| T895 | unknown_contact | CON-007 | queue_body | NoConsent, zero rows | Proves ID is not a homeowner |
| T895 | correct_recipient_without_consent | CON-021 | queue_body | NoConsent, zero rows | No-record control, avoids web exemption |
| T895 | job_subject | D-6038 | begin_job → queue_body | matching accepted, mismatch refused | Fresh subject tail prevents dedupe masking |
| T895 | malformed_subject | CON-021 | queue_body | empty/unknown first ID refused | Valid second ID cannot rescue first |
| T895 | send-time suppression | CON-028 | existing messaging worker suite | unchanged suppression | Not a new isolated send-worker test; run existing tests; no coverage claim |

## Ambiguities and claim-time checks

- T859 `kit/prompts/T859.md:9–11` requires a guarded prepared verified page-dispatch fixture. `app/intake/src/web_dispatch.rs` does not exist in this snapshot. `app/site/src/chat.rs:273–289` mounts only `/request`. Draft `docs/handoff/drafts/T859.md:39–79` is pseudocode; `/request/photos` is proposed, not fixed, and no final upload form/constructor signature is provided. Cannot responsibly implement actual endpoint tests against this snapshot without guessing. All those vectors remain explicitly blocked. T801 must not be mounted early.
- T859 goal requires strict revalidation at processing; draft `docs/handoff/drafts/T859.md:81–89` additionally calls for gating before taking media. Carrier spy pins the latter; it does not prove same-lock atomicity. The full valid-media storage and golden-order tests remain outstanding.
- T894 `kit/prompts/T894.md:9–11`: the required second-job event is not necessarily emitted by CLOSE. Used a synthetic supported `closed_no_quotes` event with current version, per draft lines 84–92. Existing CLOSE path actually cancels the jobs (`close_by_text.rs:135–140`), so test asserts Cancelled, not Closed, and separately checks conversation closure.
- T895 `kit/prompts/T895.md:9–11` expressly requires registration in shared `app/intake/src/tests/mod.rs`, despite that file not being in the two owned paths. Included the full unchanged file plus one mod declaration. Check shared file against latest main before applying, so intervening registrations are preserved.
- New SQL uses static literals, bound values, no `AssertSqlSafe`. The T894 draft suggests SQL macros; runtime queries follow the supplied batch's hard SQLx rule and existing fixture pattern; no new offline metadata generated.
- The test-design document has no task-specific rows naming these three filenames; relevant rows cited in file headers are existing cross-cutting rows, with the exact task goals taking precedence.

## Verification and limits

Static source inspection only. No Rust/Cargo/rustfmt or PostgreSQL executable available in this environment. Not compiled, formatted by rustfmt, executed, mutation tested or coverage measured. Some long lines require rustfmt before hand-in. No guarantee of compile or pass status. T859 is not ready to claim as a complete endpoint test suite. T894/T895 need worker verification against landed dependencies and database fixtures. Privacy 95% changed-line branch targets remain unmeasured. Recheck SQLx 0.9 type mappings, baseline fixture behavior and exact output on main.

```sh
cargo fmt --all -- --check
cargo test -p askhava-server --test web_chat_photos
cargo test -p askhava-server --test route_wiring --test web_chat_after_code
cargo test -p askhava-integration --test intake_order_photos
cargo test -p askhava-integration --test job_request_resolution
cargo test -p askhava-integration --test homeowner_job_texts
cargo test -p askhava-intake recipient_guard
cargo test -p askhava-intake
cargo test -p askhava-messaging
cargo llvm-cov --branch -p askhava-intake
cargo llvm-cov --branch -p askhava-integration --test job_request_resolution
npx playwright test --config tests/e2e/playwright.config.ts web_chat.spec.ts --project=main --project=late
```

Run rustfmt before checking. Run Playwright and report any skips. Preserve all unrelated tests; report any PLAN GAP with actual file:line. Verify branch coverage at changed line regions rather than equating crate-wide coverage with the 95% target. Run the repo's existing full pre-hand-in gates.
