# TESTS-15 — pre-claim test handoff (partial; not verified)

Source: supplied TESTS-15.zip only. Files are complete replacement/new test files at the owned paths. No application implementation, manifests or migrations changed. T901's one existing assertion is replaced as authorized by D-6047; all other existing assertions remain untouched. **Do not treat this delivery as full TD-SEC-14 or TD-PRIV-02 coverage.**

## Coverage table

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T901 | `td_int_64_age_before_code_bars_session` | INT-038 age as first message | `/request`, public `send_code`/`check_code`, real DB | Age line repeats; no Verify calls/request; fresh session opens | Assumes `age_stopped` flag; direct code API uses counting fake as in web_chat_stops.rs |
| T901 | `td_int_64_school_first_message_bars_session` | INT-038 school form before code | same | Same bar and fresh control | Same assumption |
| T901 | `td_int_64_school_before_check_bars_session` | School form after send before check | same | Issued code cannot open request | Counted Verify |
| T901 | `td_int_64_age_after_send_before_check_bars_session` | Own age after code send | same | No second send/check/open | Counted Verify |
| T901 | `td_int_64_under_13_web_deletes_other_sessions` | Under-13 sender-wide purge, marker | `/request`, PostgreSQL | Current marker detached; sibling deleted; later words blocked | T899 dependency |
| T901 | `td_int_64_sms_under_13_deletes_web_sessions` | SMS-path sender-wide purge | `intake::api::receive_text`, PostgreSQL | Both linked web sessions deleted | Public intake entry, not Twilio HTTP signature layer |
| T901 | `td_int_64_emergency_first_after_code` | INT-004 first then INT-038 | `/request`, post-code text turn | Both replies, marker and sibling purge | BLOCKED remaining raw name/address-question variant; this fixture uses no code keys |
| T901 | `td_con_36_an_under_13_age_deletes_the_request_data_and_the_session` | D-6047 authorized replacement only | Existing app-role `/request` | One detached age-stopped marker, other assertions unchanged | Migration 0222 flag assumed; TD-INT-43 existing file remains unchanged as instructed |
| T548 | `td_sec_14_confirm_pick_id_other_and_unknown` | Other signed-in business and nonexistent pick | Assembled router Confirm, real business sessions | 404; full tracked rows and Stripe counters unchanged; own page shows $25 | Missing named security-event assertion |
| T548 | `td_sec_14_confirm_unknown_money_and_identity_fields` | D-4258 extra fields fee/amount/amount_cents/cents/price/pick/pick_id/quote_id/business_id/job_id, values 2499/2501/0/-1/no | Confirm POST | 422 and no change/no calls for every field/value; valid press uses $25 | Not every route/form; unknown-field value IDs are numeric controls rather than minted IDs |
| T548 | `td_sec_14_confirm_malformed_press` | D-5567 malformed UUID | Confirm POST | 422, no change/no vendor | Remaining press and payment_method cases below |
| T120 | `td_priv_02_sentinel_detector_controls` | Detector positive/negative controls | Local scanner | Reject clear/encoded canary; accept innocent words | Fake data only |
| T120 | `td_priv_13_caught_panic_keeps_contact_out_of_log_and_sentry` | Forced panic; JSON lines and stub envelope | Test-only handler behind `build_router` | 500/no-store/empty; nonempty panic log and envelope; no canary | Requires task-authorized sentry and tracing-subscriber dev-dependencies |
| T120 | `td_priv_02_ai_request_contains_only_scrubbed_job_words` | AI input scrub | Real vault, contact-aware `read_inbound_for`, public gated `read_intake`, recording transport | Exactly one AI input, job words retained, no details | AI not wired into served intake at this stage; standalone public seam per existing inbound_scrub_context.rs |
| T120 | `TD-PRIV-02 sentinel J1 step 1` through `step 6` | Real intake, cards, quotes and pick | Signed Twilio webhook, served pages, fake Verify and shared worker | J1 completes; rendered business card clean | Email fixture encrypted into actual contact before SEND; SMS path does not ask email |
| T120 | `TD-PRIV-02 J1 closing: the pick has not released; scan non-vault rows and carrier` | Database and pre-release message scans | pg_dump + stand-in sent texts/emails | Real pick exists, no release, non-vault data and pre-release messages clean | Scan excludes sealed privacy.contact and homeowner-addressed messages; no claim that sent business message sample is nonempty |
| T120 | playwright config | D-5876 | `LATE` project | sentinel specs run after main | One glob appended, existing config retained |

## Remaining work (explicit blockers / incomplete coverage)

- **T901:** actual forged browser number/code POSTs through configured Verify keys, session expiry boundary, and post-code name/address question raw-path emergency ordering are not included. The public code API tests exercise server-side enforcement directly, rather than accepting a page-only refusal. Verify the app-role behavior and the exact response when an under-13 emergency yields both templates. Existing TD-CON-36 test wording predates the changed behavior, and its other assertions were left unchanged as explicitly required.
- **T548:** the supplied `door_matrix.rs` contains private test-local actors and setup helpers, not a reusable public fixture. This handoff copies the existing Confirm test's fixture and adds a focused money-route suite; it is not a completed route matrix. Outstanding D-4258 form fields: `quote`, `business`, `tier` on all pick forms; `payment_method`; `auto_confirm`, `over_largest` on quote form; all ten extra fields on the other forms. Outstanding URL routes: `/q/{token}` (GET/POST, close/code/pick); `/c/{token}/{answer}`, `/f/{token}`, `/b/sign-in/{token}`, `/b/a/{kind}/{object}/{token}`, `/b/not-a-fit/{object}/{token}`, `/b/picks/{pick}` and its confirm/code, cant-take and notices variants, `/b/charges/{pick}`, `/b/jobs/{j}`, `/b/complaints/{complaint}/reply`, `/h/requests/{job}/photos`, `/b/quote/{job}/auto-confirm` (not wired in supplied section 13; T731). Need both actor and forbidden-state cases, logging per door case, all rendered pages/assets/source maps/logged URLs, positive/negative leak scanner controls, and replayed/other/unissued valid press UUIDs. Do not pass a reduced matrix. File exceeds the 600-line budget in its current unformatted form; consolidate fixtures or obtain an approved split. No vendor calls claimed without actual run.
- **T120:** J2/J3/J4 sentinel journeys, capture of a self-spawned web process, business-message non-vacuity across all journeys, and complete logs scan not implemented. The supplied `keyed.ts` fixes its private homeowner fixture; `webserver.ts:252` inherits log output, and its private `appEnv`/`keyedEnv` do not export the scratch clock/storage locations. J4 has no full reusable spec in this snapshot. These are remaining work, not grounds for marking TD-PRIV-02 complete. PII scanner and gitleaks were not run. The existing J1 harness uses wall-time dates and advances the shared clock; after the late J3 project runs, check date/session validity for this additional replay. Add no production panic switch. T120 manifest dependencies must be added by the worker (the brief forbids non-test edits in this delivery).

## Ambiguities / source anchors

- `kit/prompts/T901.md:9` / `docs/test-design.md:946`: describes a boolean age-stop flag, but gives no exact SQL column name or new `ChatError` variant. Chosen assumption `age_stopped`. Tests assert externally observable non-success, not an invented error variant. `migrations/0191_intake_request_source.sql:13–24` currently requires clearing verified fields when detaching. Migration 0222 not supplied as implemented.
- `docs/test-design.md:868` vs existing `app/server/tests/web_chat_stops.rs:490–510`: TD-CON-36 now says no text is queued, but existing test asserts queued text. D-6047 only permits changing the session deletion assertion, so existing assertions remain unchanged. Worker should resolve via task-owner plan, not silently weaken.
- `kit/prompts/T548.md:9`: D-5567 clarifies `press` is UUID, not money. `app/portals/src/confirm_pay.rs` `served_page` constructs a fresh UUID and `payments.charge_attempt` uniqueness is `(pick_id, press_id)` (`migrations/0096_payments_charge.sql:23–35`). How unused press IDs are bound to a rendered page is not established by supplied API. This is an important test/implementation issue, not a passing case.
- `docs/test-design.md:559,570` and `kit/prompts/T120.md:9`: distinguish actual AI transport path from the assembled router (stage 6 AI wiring). The recording public AI path matches the existing approach rather than inventing a route. Chosen sentinel email uses `.invalid` and street `12 Test St` per brief, rather than the older fixture's values.

## Verification status

No cargo/rustfmt toolchain, migrated PostgreSQL service, or installed Playwright dependency tree was available in this execution environment. Rust and TypeScript are **not compiled, formatted by rustfmt, linted or executed**. Static source comparison and ZIP integrity only; any test result must be determined by the worker on the claim base. Main may predate the dependencies and the age flag. Suggested worker commands, from repo root after task dependencies merge and its authorized dev-dependencies are present:

```sh
cargo fmt --all -- --check
cargo test -p askhava-server --test web_age_bar --test web_chat_stops -- --test-threads=2
cargo test -p askhava-server --test browser_tamper -- --test-threads=2
cargo test -p askhava-server --test sentinel -- --test-threads=2
npx playwright test --config tests/e2e/playwright.config.ts sentinel.spec.ts --project=late --no-deps
```

Use the repository's migrated PostgreSQL 16 and SQLx setup; don't weaken red tests to fit current main. No dynamic SQL strings added to Rust queries; inherited dynamic query-to-XML helpers in the unchanged owned test file are preserved. This is a partial pre-claim starting point and requires worker completion and review.
