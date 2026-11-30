# TESTS-T4 — Laftly pre-claim test handoff

**Verdict: PARTIAL / not ready to claim as complete TD-BIZ-62 or T915 Rust proof.** Five requested test files are supplied at their repository-relative paths. This is a test-only handoff from the supplied snapshot; no implementation or specification edits. Do not treat a passing subset as release evidence.

## Coverage ledger

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T734 | td_biz_62_member_cannot_leave | owner GET and non-owner denial with fresh code | assembled GET/POST /b/leave, business sign-in | 200 owner, 303 /b member, 403 POST, no-store, no leave | Unrun; checks reason/session/status, not money state |
| T734 | td_biz_62_stale_code_requires_step_up | stale code, no auto leave, fresh deliberate submit | assembled POST /b/leave | step-up form returns to leave; fresh POST left screen | Unrun; freshness seeded with existing domain API |
| T734 | td_biz_62_owner_leaves_and_ends_sessions | fresh owner and isolated business | assembled router + DB APIs | removed, reason recorded, all two sessions ended, cookie cleared, replay denied; other unaffected | **BLOCKED** remaining pick/card/ledger/link vectors below |
| T734 | td_biz_62_pause_reason_is_optional_once | due self-pause, order, no preselection, skip then repeat | assembled GET/POST /b/pause-reason | one question, redirects after answer, status/pause date unchanged | Unrun; routing, fees and exact persisted choice not yet proved |
| T734 | td_biz_62_leave_does_not_ask_again | reason already recorded | assembled GET /b/leave | 200 without fieldset | Unrun |
| T734 | td_biz_62_cross_site_wrong_csrf_and_invalid_form_store_nothing | both POST routes; cross-site, wrong/missing CSRF, duplicate/unknown field | real assembled router | 4xx no-store, session/reason/status unchanged | Unrun; vendor/financial side effects not yet observed |
| T734 | td_biz_62_leave_rows_are_served | all four rows registered as served | architecture table parser | four business-door rows | Expected red on snapshot |
| T734 | td_biz_62_pause_redirect_is_narrow | route-specific exact Location, no-store and admitted business actor | existing matrix judge | only pause GET 303 /b allowed | Unrun; original checks retained; added location to Reply |
| T734 | TD-BIZ-62 leave detaches saved cards with no failure | real fake SetupIntent and served form | Playwright, keyed web, fake Stripe, DB | local card removal, reason, signed-out team, confirmation, axe | **BLOCKED** provider state and zero logged failures |
| T734 | TD-BIZ-62 leave completes despite Stripe detach failure | sticky stripe_detach fail, real fake attached card | same as above | leave completes and local removal persists | **BLOCKED** provider state and single failed=1 warning |
| T734 | td_biz_62_owner_leaves_and_only_one_backup_notice_per_pick | waiting/pending picks; with and without backup; Done; paused recipient; quotes, ledger, links and card calls | assembled router, fake CardDetach, existing integration fixtures | PICK-047/046 exactly once; no duplicate; no extra charge; ledger preserved; unused links invalidated | **BLOCKED / not written**; need new composition seam and appropriate cross-schema test fixture boundary |
| T734 | td_biz_62_detach_failure_does_not_undo_leave | one failure, one success, exact IDs, warning count and redaction | assembled router, fake CardDetach and scoped tracing | local removal committed before vendor calls; single warning, no sensitive values | **BLOCKED / not written**; new seam missing |
| T734 | td_biz_62_adapter_posts_detach_and_redacts_errors | exact POST/auth/path, invalid ID, 500 and transport failure | local fake HTTP + new adapter | correct request; invalid ID no request; sanitized errors | **BLOCKED / not written**; adapter API absent |
| T734 | additional pause vectors | exactly 14 days, just over, rule pause, active, billing-only and quote-only member, duplicate stored choice, routing/fee pins | assembled router with controlled clock and fixtures | eligible only; no other mutation | **BLOCKED / not written**; fixed HTTP clock seam and additional role/state fixtures required |
| T915 | test_t915_opt_in_png_signed | exact canonical URL/account/SIDs, hostile Host, signature and tampering, full PNG and deterministic data | real loopback HTTP | valid 640x480 RGB PNG with CRC, zlib scanlines, same bytes | Red on snapshot |
| T915 | test_t915_opt_in_multi_and_auth | distinct media, metadata, GET/auth/DELETE isolation | real HTTP | two unique IDs; auth required; only selected image removed | Red on snapshot |
| T915 | test_t915_malformed_no_mutation | 10 malformed vectors × STOP/START | real HTTP + locked state snapshot | 400 and exact state equality | 20 red on snapshot; `[None]` returned 400 but mutated state |
| T915 | test_t915_missing_media_no_mutation | missing media key with opt-in | real HTTP + state | 400, no mutation | Red on snapshot |
| T915 | test_t915_explicit_false_keeps_legacy | absent vs false, text/PNG/JPEG, STOP/START | real HTTP on fresh stand-ins | same normalized params, local URL, placeholder bytes, signed final fields | Three green on snapshot |
| T915 | picture_media_fixture_roundtrip / stand_in_gate_matrix / strict_fetch_ids / bounded_media | draft rows 5–8; both feature builds, actual worker composition, strict URL, feature/mode/env gates, cap/status/redirect/timeout | in-file Rust tests in picture_media.rs/base.rs/sms.rs/config.rs | exact authenticated GET+DELETE, fail closed with zero outbound requests, no redirect/fallback | **BLOCKED / not included**: mixed production/test files outside requested standalone test paths; new seam absent. Worker must implement tests in owned source files. Do not claim T915 complete from Python. |
| T902 | test_decision_cli | 14 pure and CLI cases (dirty, behind, eight waiting values, closed, merged, cancelled, failure) | new runner.merge_wait module and CLI | run/wait/skip as appropriate | Module absent on snapshot; string arguments follow draft |
| T902 | test_cli_wrong_arity | malformed CLI | actual module | nonzero and no answer | Module existence check prevents false pass |
| T902 | test_shell_dirty_or_behind_runs_now | two eligible states | actual workflow shell, fake gh/sleep, real helper | one list/detail, no wait | Red expected; longer runner run interrupted |
| T902 | test_shell_waits_until_cap | list/detail failures, bad helper (including run+nonzero), missing and unknown state, malformed number | actual shell with stubs | 60 sleeps of 15s; run anyway | Eight vectors; not fully executed |
| T902 | test_shell_recovers_after_one_error | list error then dirty | actual shell | one sleep then run | Expected red |
| T902 | test_shell_no_pr_runs_now | no PR, unchanged | actual shell | one list, no detail/sleep | Passed |
| T902 | test_shell_early_exits | cancelled/failure unchanged | actual shell | no calls; cancelled writes run=false | Both passed |
| T902 | test_shell_branch_is_data | shell-like branch text | actual shell | literal single argument, no file created | Passed |
| T902 | test_workflow_wiring_and_permissions | helper, detail endpoint, cap, header, no added permissions | workflow YAML | required wiring and unchanged permissions | Expected red |

## Validation performed

- `python -m pytest -q tests/contract/test_stand_in_server.py -p no:cacheprovider`: **52 passed, 23 failed in 4.49s**. 49 legacy cases and three new parity cases passed; all 23 failures were new fixture cases. Existing Python file is an exact byte prefix of delivered file.
- `python -m pytest -q tests/test_runner_merge_wait.py -k 'early_exits or no_pr_runs_now or branch_is_data' --disable-warnings -p no:cacheprovider`: **4 passed, 27 deselected**.
- Combined T902/CI/workflow-shell run interrupted at tool timeout; no complete result. Initial failures are expected with no merge_wait module and old gate; do not interpret partial output as verified red proof for every vector. The stubs mirror the draft's scalar `gh --jq` output; if implementation selects another representation, update stub to emulate that filter faithfully, not bypass the actual shell.
- No Cargo/rustfmt binary available in this environment. Rust files were reviewed statically only, not compiled or formatted with rustfmt. Playwright stack not started, no browser run or TypeScript typecheck. No claim of post-implementation green, forced-on off-parity mutation results, coverage or full smoke.
- Door matrix uses the existing dynamic served-row scanner. Only the narrow D-5876 redirect exception, separate Location field, corresponding literal initializers, probe call and two appended tests were changed. All original test cases retained; old judge callers use the original signature. No other repository files included.

## Ambiguities / blockers (source lines)

1. **T734 prompt line 9 and TD-BIZ-62 (`docs/test-design.md:938`):** new adapter public API and fake-detach injection shape not defined; the draft describes options, not existing interfaces. Existing server tests may not name other module schemas (TD-SEC-10); use public fixture APIs or obtain an approved fixture boundary. The missing money/pick test is critical, not optional. Follow `tests/integration/tests/business_leaving.rs:106–256` and `:257–402` for actual fixtures and invariants, not invented hooks.
2. **T734 draft P1, `stand_ins/stripe.py:315–337`, `stand_ins/server.py:449–459`, `tests/e2e/fixtures.ts:44–65`:** no read-only attachment state or scoped server log reader. An HTTP 200 and removed DB row do not prove Stripe detachment. Request test-only readback and log capture or approved equivalent; never re-detach to observe. Distinct known fake methods chosen for two serial cases; verify no collision with suite fixtures and DB clock alignment. Existing seeded session step-up is a fixture, not proof of real Verify UI.
3. **T734 draft P1, `tests/a11y/fixtures.ts:139–151,176–192`:** left is a POST response, not a seeded GET. E2E includes axe scan on genuine POST, but not full Ally contrast/viewport proof. GET screens still need shared state registration by worker. Do not synthesize a GET left screen.
4. **T734 prompt line 9:** no-config detach semantics unspecified; tests without cards use existing default composition. Do not let absent Stripe hooks make routes disappear or report fake success. Exact 14-day boundary needs controlled router clock, not wall-clock timestamps (the draft's boundary rule is strict greater-than).
5. **T915 prompt lines 9–11 and draft row 3:** chosen policy rejects explicit true with empty list, and non-boolean flags including null. Absent and false preserve legacy. This follows draft but empty-list policy should be confirmed. Rust proofs belong in owned implementation files; no non-test source files supplied here. Relevant TD rows: TD-INT-27 (320), TD-SEC-20 (750), TD-INT-49 (901); T222 full journey remains downstream.
6. **T902 prompt lines 9–11 and draft minor wording:** unchanged cases cannot fail on pre-change main. Forced-on mutation tests still must be run and reported by worker. Pure `decision` name and string values follow draft, not an implemented API; adapt if the worker establishes a different conforming public function signature. Workflow stubs assume draft's list scalar `none` or number and space-delimited detail output.

## Next commands at claim

```sh
cargo fmt --all -- --check
cargo test --locked -p askhava-server --test business_leave_route --test door_matrix
cargo test --locked -p askhava-integration --test business_leaving
npx playwright test --config tests/e2e/playwright.config.ts tests/e2e/business_leave.spec.ts
python3 -m pytest -q tests/contract/test_stand_in_server.py
python3 -m pytest -q tests/test_runner_merge_wait.py tests/test_ci_workflow.py tests/test_workflow_shell.py
cargo test --locked -p askhava-server --lib picture_media
cargo test --locked -p askhava-server --lib picture_media --features askhava-core/test-control
cargo test --locked -p askhava-adapters --lib
cargo test --locked -p askhava-adapters --lib --features askhava-core/test-control
```

The worker must resolve BLOCKED rows before hand-in. Do not waive missing vectors, weaken old assertions, mark tests ignored, or change locked specs to fit this partial handoff.
