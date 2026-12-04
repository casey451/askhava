# TESTS-OWNER — CR-OWNER O01–O07

**Status: TESTS-FIRST / NOT RUN.** Baseline named by supplied brief: main `3cb8aef` (not independently checked out). Seven complete new Rust integration test files, 30 executable tests; **predicted 14 green / 16 red** on unchanged main. These predictions are source-based hypotheses, not observed results. O07 red is conditional on approval of the proposed policy. Do not merge fixes or certify the owner portal on the strength of this handoff alone.

## Drop-in paths

| Finding | Path (relative to extracted package root) | Fixture lineage |
|---|---|---|
| O01 | `repo/app/server/tests/owner_o01_csv_export.rs` | `owner_reports_route.rs`; real TOTP + recovery registration, real money view seed |
| O02 | `repo/app/server/tests/owner_o02_expense_replay.rs` | `owner_reports_route.rs`; money-view reader and isolated SQL observations |
| O03 | `repo/app/server/tests/owner_o03_refund_pool.rs` | `owner_tools_route.rs`, `owner_auth_pool_one.rs`; served refund, loopback Stripe, bounded pool |
| O04 | `repo/tests/integration/tests/owner_o04_refund_audit.rs` | `owner_refund.rs`; public refund service, recording adapter, worker retry |
| O05 | `repo/app/server/tests/owner_o05_future_terms.rs` | `owner_ai_switch_route.rs`; served forms, live gate, legacy row seed |
| O06 | `repo/app/server/tests/owner_o06_help_audit.rs` | `owner_reports_route.rs`, `help_requests.rs`, `help_answers.rs`; served close/reopen and public help router with fake clock/secret |
| O07 | `repo/app/server/tests/owner_o07_digest_ack.rs` | `owner_digest_route.rs`, `digest_rows.rs`; assembled router and digest row helper |

No task IDs exist for this batch. No existing test or non-test repository file is replaced. No production keys, real contacts, provider requests or live database are used by these tests. SQL literals are fixed; no SQL string construction or `AssertSqlSafe`. All provider interactions are in-memory or loopback stand-ins. No ignored tests or sleep-based coordination.

## Test matrix and unchanged-main predictions

`GREEN` = normal behavior/control expected to pass. `RED` = safety assertion predicted to fail. A setup failure is not evidence of the finding; distinguish it from the specified invariant failure.

| Task | Test fn | Requirement or vector | Path driven | Expected safe result | Main prediction / notes |
|---|---|---|---|---|---|
| O01 | `o01_fresh_totp_can_export` | SEC-043/FEE-046 positive | Owner TOTP → money CSV GET | 200 attachment includes seeded expense | GREEN |
| O01 | `o01_six_minute_factor_requires_step_up` | Six-minute factor while session remains live | Money page + CSV GET + security-event table | Money page accessible; CSV refused, no attachment/data; step-up link and owner-referenced denial | RED: CSV 200 before any denial |
| O01 | `o01_recovery_sign_in_cannot_export` | Recovery factor is not fresh | Add second TOTP via public API; actual recovery-code sign-in → CSV GET | Session works, CSV requires step-up, no data | RED: CSV 200 |
| O01 | `o01_other_realms_and_expired_owner_are_refused` | SEC-005 negative controls | No cookie, business/homeowner sessions, expired owner | 4xx, no attachment or CSV contents | GREEN |
| O02 | `o02_single_expense_changes_left_not_ledger` | FEE-046/FEE-028 positive | Real expense POST + owner_money_view | One expense; left decreases 1250 cents; ledger unchanged | GREEN |
| O02 | `o02_lost_response_replay_is_idempotent` | Exact same form retry after lost 303 | Two sequential expense POSTs | One expense, left −1250, one owner audit, unchanged ledger | RED: two expenses, left −2500, no audit |
| O02 | `o02_concurrent_double_submit_is_idempotent` | Same form submitted concurrently | Barrier-released POST pair | Both return normal redirect, one expense and audit, left −1250, unchanged ledger | RED: two expense rows; identical presses make order symmetric |
| O02 | `o02_single_expense_has_owner_audit` | SEC-006 independent attribution | Expense POST + owner audit count | Exactly one authenticated owner row | RED: no expense audit; subject-kind choice provisional |
| O02 | `o02_distinct_forms_allow_identical_purchases` | Legitimate two-purchase control | Two separate page renders and same-value posts | Two expenses, left −2500, ledger unchanged | GREEN; form ID contract not yet present |
| O03 | `o03_normal_pool_refund_and_replay` | FEE-026 positive/idempotence | Served refund POST twice, real loopback Stripe adapter | 200, one provider call and one refund ledger row | GREEN |
| O03 | `o03_single_connection_can_refund` | Pool-of-one defect | Same served path, bounded single connection | Successful refund, one provider call/ledger row | RED: nested acquisition times out before provider |
| O03 | `o03_stale_factor_cannot_refund` | SEC-043 negative | Served stale-factor refund on pool of one | 401, zero provider calls/refund rows | GREEN |
| O03 | `o03_provider_wait_holds_no_idle_connection` | External I/O connection retention | Served refund; held fake provider; acquire both slots of two-slot pool | Both slots free during provider wait; then one completed refund | RED: second slot acquisition times out; releases barrier before asserting |
| O04 | `o04_completed_refund_audit_once` | Normal serial replay | Public owner_refund, fake adapter, ledger and audit | One completed refund and one actor row | GREEN |
| O04 | `o04_owner_audit_is_durable_before_provider` | SEC-006 pre-provider authorization | Adapter independently reads audit at provider entry | Exactly one owner authorization visible before send | RED: observation is zero |
| O04 | `o04_audit_failure_prevents_unauthorized_refund_claim` | Audit failure boundary | Fixed trigger rejects current owner refund audit action | Error, no refund claim, provider call or refund ledger row | RED: claim/provider/ledger survive before final portal audit failure |
| O04 | `o04_cancel_after_claim_then_worker_recovery_keeps_actor` | Cancellation after claim commit | Provider barrier; cancel owner future; invoke real `run_refund_retry` | Owner attribution durable at cancellation and after retry; one booked refund | RED: owner actor absent; cancellation precedes provider response |
| O05 | `o05_today_terms_allow_ai` | AI-008/AI-018 positive | Served terms/policy/switch and live gate | Current complete records allow AI | GREEN |
| O05 | `o05_future_terms_form_refused` | Future provider checked_on | Served tomorrow terms + effective policy + switch | Terms and switch refused; keyword-only | RED: terms accepted and live AI enabled |
| O05 | `o05_readiness_rejects_future_stored_terms` | Defense in depth for old/imported rows | Valid switch-on, then direct future newest terms seed | Live gate returns keyword-only | RED: live gate stays AI; no zero-retention exemption seeded |
| O05 | `o05_future_policy_is_refused` | Existing future-policy gate | Served future policy and current terms | Cannot turn on; keyword-only | GREEN |
| O05 | `o05_missing_training_is_refused` | Existing training exclusion gate | Served current policy and terms with training=no | Cannot turn on; keyword-only | GREEN |
| O06 | `o06_normal_close_reopen` | OPS-036 positive | Served close/reopen, request and push rows | Open/active → closed/done → open/active | GREEN |
| O06 | `o06_close_reopen_are_attributed` | SEC-006 attribution and replay | Served close/reopen, each replayed | Two actor records total, no extra on replay | RED: no owner action records |
| O06 | `o06_push_failure_is_atomic_and_retryable` | Push update failure after closing | Fixed trigger on push UPDATE; remove and retry | Failed close rolls back; retry closes and marks push done | RED: closed request with live push; retry skips repair |
| O06 | `o06_reply_replay_stores_one_message` | Existing reply dedupe | Real inbound SMS consent, owner help router, exact reply press replay | One stored reply | GREEN; confirm setup reaches actual reply success |
| O06 | `o06_reply_replay_is_attributed_once` | SEC-006 reply audit | Same permitted reply path, audit observer | Exactly one owner actor record | RED: no owner audit |
| O07 | `o07_same_origin_owner_can_read_digest` | D-5319 positive pin | Same-origin served GET twice | Owner can read; existing GET marks once and preserves first timestamp | GREEN under current policy; revise if explicit POST approved |
| O07 | `o07_signed_out_and_other_realms_do_not_ack` | SEC-005 negative | Signed-out/business/homeowner GET | 401; digest remains unopened | GREEN |
| O07 | `o07_cross_site_navigation_does_not_ack` | Proposed intentional acknowledgment minimum | Simulated cross-site top-level GET carrying owner cookie; actual reminder claim helper | Digest unopened and reminder claim still eligible | RED under proposed minimum policy: GET marks opened, reminder claim false |

## Ambiguities, blocked vectors, and implementation decisions

The numbered source references below are those in `input/CR-OWNER-findings.md` and the supplied repository, not new task acceptance rows.

- **O01 — policy:** `docs/spec/security.md:47` (SEC-043) says data export needs a fresh factor; `app/server/src/owner_reports.rs:318–342` currently treats the accounting CSV as a read. The tests apply SEC-043 to the CSV, as requested by the finding. Explicitly adjudicate any accounting-export exemption. The assembled reports router uses `SystemClock`, so the six-minute test deterministically backdates `factor_at` in the isolated DB instead of advancing an unsupported clock seam. Recovery is tested through actual recovery-code sign-in, not merely a forged cookie or timestamp.
- **O02 — BLOCKED final form contract:** `app/server/src/owner_reports.rs:348–373`, `app/portals/src/money_view.rs:200–218`, and `migrations/0201_payments_expenses.sql:11–20` have no submission ID or durable dedupe record. The tests exercise today's form and use a provisional `submission_id` field when rendered; the HTML lookup assumes `name` directly precedes `value` and that the ID is form-safe. If implementation selects another field/encoding, revise only the fixture to read the real field. A distinct form render must yield a distinct logical press. The audit assertion assumes `subject_kind='payments.expense'`; no action-code name is imposed. Confirm audit schema/subject convention with the overseer. The lost-response vector discards the returned first 303, simulating application retry rather than a real socket disconnect. The two concurrent requests are identical and interchangeable, so neither request has a distinct order-specific invariant; a barrier starts them together. No forced internal insert ordering seam exists yet.
- **O03 — pool:** `app/portals/src/owner_portal.rs:847–862` versus `app/payments/src/refunds.rs:107–115,179–193,302–322`. A pool of two permits one unrelated acquisition even on buggy main; the held-provider vector therefore probes **both** slots so it distinguishes idle slot retention. Pool acquisition and outer timeout are watchdogs, not sleep-based scheduling. Existing auth pool fix D-6248 is distinct.
- **O04 — audit contract:** `docs/spec/security.md:10`, `app/portals/src/owner_portal.rs:854–877`, `app/payments/src/refunds.rs:208–222,302–322`. This test uses existing `portals.owner_refund` action and pick subject, so if an explicit different authorization action is introduced, update the audit observer and trigger to that approved action. The fault trigger fires on INSERT to the existing owner action and asserts absence of orphaned claim/provider/ledger, requiring atomic claim + authorization. Cancellation occurs at the first provider callback (after claim commit, before reply); the test does not simulate OS process death or crash recovery of the actual provider. The public worker retry is exercised with a synthetic payload and fake time, not the whole task scheduler. Provider idempotency/replay behavior remains covered by existing refund tests; no real provider is contacted.
- **O05 — checked date:** `docs/spec/ai.md:12`, `app/portals/src/owner_ai_switch.rs:176–214`, `app/ai/src/switch.rs:99–114`. The tests assume no age limit beyond rejecting future evidence; no expiry invented. They use current Arizona date from the same timezone as the gate, not a fixed historical date. Current source has no injectable clock for this DB `now()` expression, so running exactly across Arizona midnight could require rerun. A future legacy row is deliberately inserted into the isolated test DB to exercise readiness independent of the form; if a future database constraint rejects that insertion, adapt the legacy fixture or prove the stronger database invariant separately. The legacy record omits any signed zero-retention exemption.
- **O06 — actor and faults:** `docs/spec/security.md:10`, `app/portals/src/owner_help.rs:381–397,463–524`, `app/ops/src/help_requests.rs:285–317`. Audit count uses the authenticated owner's ID and the request ID, with no invented action names. The public help router is built with its supported `None` session-mint test seam and fake ID secret to drive the real reply route, not a new private function or external SMS call. The forced failure covers the specified close-after-request-update reproduction; it does not cover all possible reopen faults. The existing email-only reply refusal is not treated as a defect.
- **O07 — BLOCKED explicit acknowledgment and render-fault vector:** `app/portals/src/owner_digest_page.rs:113–136`, `docs/spec/ops-recovery.md:37`, and D-5319 explicitly mark digest opened on GET. This is a policy conflict, not an established bypass of an intentional POST rule. Current same-origin behavior is pinned, while the new cross-site test asserts the proposed minimum (cross-site navigation cannot acknowledge). If the overseer approves a CSRF-bound POST instead, change the positive pin and add POST tests (valid owner, wrong CSRF, replay, other realms). Main has neither such endpoint nor an injectable template-render failure seam. A raw request simulates top-level navigation headers and carried cookie; it does not run a browser or prove real SameSite behavior. `digest_reminded` verifies the persisted acknowledgment guard, not actual mail delivery.

## Validation and run order

1. Extract these new files into the repository paths above (strip the leading `repo/` when copying into a checked-out root). Keep the handoff outside the repository if desired.
2. On unchanged main, run `cargo fmt --all -- --check`; format these **new files only** if needed. Use the repository's normal pinned Rust toolchain, SQLx offline metadata/config, PostgreSQL migration/test setup and privileges for isolated database fixtures. The test trigger vectors need DDL permission on their own SQLx-created test database. Do not run against a live service or live database.
3. Run each target independently from the repository root:

```sh
for t in owner_o01_csv_export owner_o02_expense_replay owner_o03_refund_pool \
         owner_o05_future_terms owner_o06_help_audit owner_o07_digest_ack; do
  cargo test -p askhava-server --test "$t" -- --nocapture
  # Capture each exit code/output; do not stop after the first expected red.
done
cargo test -p askhava-integration --test owner_o04_refund_audit -- --nocapture
```

4. Verify control results and exact assertion failures before assigning task IDs. A compile/setup failure is BLOCKED, not a reproduced defect. After fixes, rerun all seven targets and existing `owner_reports_route`, `owner_tools_route`, `owner_auth_pool_one`, `owner_refund`, `owner_ai_switch_route`, `help_requests`, `help_answers`, `owner_digest_route`, and `digest_rows` regression targets. Adjudicate O07 policy before enforcing its red test in CI.

### Environment and checks performed here

The supplied archive was extracted and the source fixtures, route implementations, schema, public API exports and test-design rows were inspected. This delivery was generated using only that package. **Cargo, rustc, rustfmt and a configured PostgreSQL test environment were not available in this runtime.** No Rust build, rustfmt execution, DB test run, real provider interaction or independent baseline Git verification occurred. Code is draft test source requiring the first compile/run gate; the source has long lines that need rustfmt. No claim of compile-clean, green controls or reproduced defects is made. The archive's test names and paths were checked, its contents were restricted to seven new Rust files and this handoff, and ZIP integrity was verified. No other repository files are changed.
