# TESTS-WEBCHAT — W01–W08 tests-first handoff

**Status: DRAFT / NOT RUN.** Target snapshot: main `3cb8aef` (as identified by the supplied brief). Eight new Rust integration files, 36 test definitions. No application source, migration, manifest, lockfile, or existing test was changed. The expected column states the safe behavior; red/green predictions are source-derived, not observed results. A setup failure, timeout, compile failure, or red site-seam diagnostic is not confirmation of the finding.

## Import and first run

Extract this ZIP at the repository root. The eight files are under `tests/integration/tests/` exactly as requested. Keep the Markdown as a handoff document. Run on a disposable migrated PostgreSQL test database, using the repository's usual environment and pinned Rust toolchain; never use production credentials or a real Verify service. First run the original controls (`cargo test -p askhava-integration --test web_chat` and `cargo test -p askhava-server --test web_chat_route --test web_chat_after_code --test web_chat_client_ip --test text_pick_route`). Format the new files and compile them before interpreting red results:

```sh
cargo fmt --all
cargo fmt --all --check
for test in tests/integration/tests/webchat_w0*.rs; do
  name=$(basename "$test" .rs)
  cargo test --locked -p askhava-integration --test "$name" --no-run || exit 1
done
for test in tests/integration/tests/webchat_w0*.rs; do
  name=$(basename "$test" .rs)
  cargo test --locked -p askhava-integration --test "$name" -- --test-threads=1
  printf '%s exit=%s\n' "$name" "$?"
done
```

The second loop deliberately continues after red tests. Retain individual failure output; redact keys, fake contact values, and provider codes. Re-run races independently (at least 3 runs) after establishing the fixtures. Run clippy after formatting and resolving draft integration issues. Never change an assertion to expect the defect. The old web-chat tests intentionally exercise a transitional SMS consent path; these new tests do not certify final web-only consent or duplicate T801/T866.

## Test matrix

Path shorthand: **I** = `askhava_intake::api` with real PostgreSQL and a recording `CodeStep`; **S** = production `askhava_site::api::chat_routes` via `Router::oneshot` with `ChatCsrf` / `ChatClientIp` extensions as supplied by server, real intake service, synthetic composition keys and real empty-context scrubber; **C** = public portals cookie-token functions; **P** = carrier *service* entry, not signed carrier HTTP. S is not the assembled server router; see blockers below.

| Task | Test fn | Requirement or vector | Path driven | Expected safe result | Notes / predicted on main |
|---|---|---|---|---|---|
| W01 | `w01_same_number_resend` | Live same-phone resend | I | Verified original contact; no cross-contact suppression | GREEN; control |
| W01 | `w01_independent_sessions` | Two different sessions | I | Separate verified contacts; STOP in A leaves B untouched | GREEN; control |
| W01 | `w01_check_paused_then_other_send` | A check at provider, B send completes first | I | No session/request mismatch; B never suppressed by A | RED; pause via Notify |
| W01 | `w01_send_paused_then_check` | B send blocked before update, A check commits first | I + observed DB lock | Same identity and suppression invariant | RED; index table lock, exact blocker PID; watchdog not scheduling |
| W02 | `w02_correct_final_and_replay` | Right fifth try; replay | I | One conversation/consent, no additional provider call or outbox | GREEN; replay may return existing success, no repeat action |
| W02 | `w02_serial_cap` | Five incorrect attempts, sixth rejected | I | Five checks, durable cap 5, no effects | GREEN; control |
| W02 | `w02_parallel_last_try` | Two wrong checks race for slot 5 | I | Total 5 provider calls, count 5, no verified row or effects | RED; two callers exceed cap |
| W02 | `w02_provider_error_consumes_try` | Definite provider check error on last slot | I | Try spent durably, retry never reaches provider, no effects | RED; error bypasses increment |
| W02 | `w02_right_first_wrong_second` | Right attempt reserves final slot first | I | Only first reaches Verify, exactly one consent/conversation | RED; both reach Verify |
| W02 | `w02_wrong_first_right_second` | Wrong attempt reserves final slot first | I | Later right check refused, no action | RED; both reach Verify, right can open |
| W03 | `w03_live_resend_keeps_budget` | Live resend preserves attempts | I | Four remains four, fifth wrong exhausts | GREEN; control |
| W03 | `w03_expired_check_never_reaches_provider` | Expired code | I | No check or request/consent/outbox | RED; timestamp reduced to boolean |
| W03 | `w03_failed_send_never_reaches_provider` | Definite send failure | I | No admitted check/effects after failed send | RED; timestamp written before send |
| W03 | `w03_new_generation_after_expiry` | Exhaust and successfully send after expiry | I | Fresh budget allows right code | RED; stale wrong_tries blocks |
| W03 | `w03_live_resend_does_not_extend_lifetime` | Resend at minute 9, check at minute 12 (first send at minute 1) | I | Expired from initial send, no provider call | RED; D-2348 ten minutes |
| W04 | `w04_same_browser_control` | A verifies and opts out on its own chat | S + C | A can suppress its own contact | GREEN; site seam only |
| W04 | `w04_unknown_bearer_control` | B posts nonexistent key | S + C | A's suppression unchanged | GREEN; site seam only |
| W04 | `w04_other_browser_cannot_opt_out` | B presents its valid token with A's bearer | S + C | A's state not changed | RED at site seam; BLOCKED full server guard coverage; nonportable bearer assumption |
| W04 | `w04_wrong_cookie_proof_control` | Two independent cookie proofs | C | Own tokens valid; other-cookie token invalid | GREEN; does not assert HTTP 403 |
| W05 | `w05_small_chat_control` | Ordinary two pre-code turns | S | One session, two scrub invocations, no code, AI/intake effects as applicable | GREEN; control |
| W05 | `w05_get_does_not_create_session` | Two GETs | S | No durable session or scrub work | GREEN; control |
| W05 | `w05_new_session_ip_allowance` | 11 unique keys from one trusted synthetic IP, then another IP | S | 10 rows/reads; other IP unaffected | RED at site seam; cap 10 assumed; BLOCKED assembled guard / header verification |
| W05 | `w05_repeated_turn_allowance` | 11 turns on same session | S | One row, at most ten admitted reads; no provider or verified effects | RED; assumed 10 turns |
| W06 | `w06_ascii_boundary` | 1,000 ASCII characters | S | One scrub invocation of exactly 1,000 characters and one session | GREEN; control |
| W06 | `w06_unicode_boundary` | 1,000 Unicode scalar characters | S | Same character allowance despite greater encoded length | GREEN; scalar-count policy |
| W06 | `w06_ascii_one_over` | 1,001 ASCII characters | S | No scrub or session creation | RED; oversized words reach scrubber |
| W06 | `w06_unicode_one_over` | 1,001 Unicode scalar characters | S | No scrub or session creation | RED; same limit for Unicode |
| W06 | `w06_large_below_body_cap` | 8,000 ASCII characters, encoded below 64 KiB | S | No scrub or session creation | RED; no per-field limit |
| W06 | `w06_transcript_output_bounded` | 101 short supplied transcript lines | S | Early marker dropped, at most 20 recent supplied lines shown | GREEN; output only; allocation test BLOCKED |
| W07 | `w07_missing_code_control` | Empty source | S + scorecard API | Both persisted sources and scorecard are web | GREEN; control |
| W07 | `w07_reserved_text_control` | Reserved text source | S + scorecard API | Both persisted sources and scorecard are web | GREEN; control |
| W07 | `w07_contact_shaped_g` | Contact-shaped source only, no contact in job words | S + scorecard API | Both rows and scorecard use web instead | RED; syntactically valid digits currently stored |
| W07 | `w07_unknown_opaque_g` | Unknown opaque-looking source | S + scorecard API | Both rows and scorecard use web instead | RED; allowlist policy; configured positive BLOCKED |
| W08 | `w08_carrier_service_control` | Fixture-owned carrier inbox, eligible job, raw reply | P + I | One pick and one terms acceptance | GREEN conditional on fixture eligibility; signed HTTP control BLOCKED |
| W08 | `w08_fresh_browser_id_control` | Browser ID not in inbox | S + I | No text-pick/terms/outbox change | GREEN conditional on fixture |
| W08 | `w08_existing_inbox_id_not_carrier_proof` | Browser ID equals inbox associated with another fake contact | S + I | No text-pick/terms/outbox change | RED conditional on fixture and downstream eligibility; not evidence of a charge or release |

## Decisions, ambiguities and blockers

- **W01/W02:** SEC-055 (`docs/spec/security.md:59`, `docs/decisions.md:1512–1513`, TD-SEC-60) requires reservation before Verify. Tests do not assert a particular new challenge schema. `wrong_tries` currently lives in `intake.web_chat_session`; if the repair moves it to a challenge table, update only that observation to read the authoritative challenge's attempts. `Notify` gates establish order; a 10-second timeout is only a watchdog. Reverse W01 uses a fixture-held `SHARE` lock on `privacy.contact_index` and observes `pg_blocking_pids` before continuing. If another lock becomes necessary after a fix, adapt the scheduling fixture without weakening identity invariants. The tests drive STOP/suppression, not the alternative stated-name capture vector; name capture through the real `ChatParts::read` still merits separate coverage.
- **W02:** the first waiter is deliberately at Verify before the next begins. This expects no DB lock to span Verify, consistent with D-2349. Timeout is an infrastructure/scheduling failure, not a successful red finding. Current provider error return is `ChatError::CodeStep`; a later explicit error enum can change, but the durable attempt and absence of side effects cannot.
- **W03:** use D-2348's 10 minutes from first send (`docs/decisions.md:1512`), with fake timestamps and a deliberately permissive fake Verify. A definitive failed send differs from ambiguous timeout; the latter needs a separate product/provider reconciliation design. New generation after expiry should permit the next code without inheriting exhausted attempts.
- **W04:** the brief's W04/W05 policy paragraph (`README_REVIEW_BRIEF.md`, final batch section) and `input/CR-WEBCHAT-findings.md:20` expressly leave bearer portability open. Assume browser-bound, nonportable verified identifiers. `tests/integration/Cargo.toml` has no `askhava-server` dev dependency. The real site route is exercised with injected post-guard CSRF; two cookie proofs come from actual public portals functions, but not from an assembled HTTP router. `// BLOCKED:` the actual two-cookie GET/POST including wrong-CSRF 403 and expiry/rotation cases. Port the W04 vectors to `app/server/tests/web_chat_route.rs` and `web_chat_after_code.rs` with their actual `opened` / `send` / fake Verify helpers before treating the red prediction as end-to-end. Extract A's chat identifier from its served page and track any rotation; do not hardcode a bearer after the repair if issuance is required. No approved browser expiry interval was found.
- **W05:** `input/CR-WEBCHAT-findings.md:21`; SEC-014 (`docs/spec/security.md:18`) and `app/intake/src/limits.rs:31–38` specify a 10/hour verified new-request IP limit, not a pre-code message limit. Selected a provisional 10 new sessions/hour per IP and 10 pre-code message turns per session. This is a proposed tests-first policy, not an existing requirement. Separate IP control and no GET debit. If the owner adopts different limits, update `ALLOW` and fixtures before planning claims. The actual trusted-edge header and real cookie routing remain `// BLOCKED:` at the assembled server seam; rerun in `app/server/tests/web_chat_client_ip.rs`. Tests exercise bounded synthetic traffic (11 forms), not production load. No direct AI adapter supplied; no claim of AI cost confirmation.
- **W06:** `input/CR-WEBCHAT-findings.md:22`; `app/site/src/chat.rs:365–367` and `app/site/templates/request.html:60` advertise 1,000 characters. Assume rejection before scrub/DB rather than silent alteration, counting Unicode scalar values (`chars()`), not bytes or graphemes. The transcript output test pins recent-line retention only; it cannot observe allocations in `Turn::posted` (`chat.rs:215–237`). `// BLOCKED:` parser budget instrumentation or a public parsing seam, and assembled 64 KiB guard regression. Keep independent request-body bound. The user-facing error status/text is not prescribed by the finding; tests use absence of work.
- **W07:** `input/CR-WEBCHAT-findings.md:23`, `docs/spec/businesses.md:57`, `docs/spec/intake.md:51`. Choose safe fallback `web` for unknown/contact-shaped codes; refusal is also permitted by the review but would require adjusting the route test to check no durable row. The snapshot exposes syntax normalization, not a confirmed configured-campaign registry/registration API. `// BLOCKED:` positive configured-code preservation test and code creation rejecting identifying data; add using the actual configured registry once selected. Never put source digits in diagnostic messages. The scorecard aggregation checks the public `requests_by_source` reader.
- **W08:** `input/CR-WEBCHAT-findings.md:24`; `app/intake/src/replies.rs:319–357`, `text_pick_reply.rs:44–67`. Fixture uses real job/quote setup modeled on `app/server/tests/text_pick_route.rs`, opens name/address question and associates synthetic inbox with the other fake contact. A positive carrier-service control must reach an actual pick and terms acceptance; if it does not, fix fixture first and do not interpret the browser test as a clean bill of health. `// BLOCKED:` signed fake-carrier HTTP control and assembled composition's actual scrub/read path. Port to the existing server route fixture before sign-off. No payment, fee, charge, or release assertion is made. A source-level provenance failure may remain even when subsequent guards prevent a committed pick.

## Verification performed here

Only supplied archive was used. Inspected public APIs, integration and server route fixtures, relevant migrations, test-design rows, and CR-WEBCHAT findings. Ran static text checks for paths, test names and fixed SQL literals. No `sqlx::AssertSqlSafe`, dynamic SQL query text, sleeps, real provider calls, production data, or ignored tests were intentionally introduced. Local environment has no `cargo`, `rustc`, `rustfmt` or `psql` binaries available. Consequently the files have not been compiled, rustfmt-verified, clippy-verified, or run against PostgreSQL. Rust source is draft quality: long lines/formatting require the actual formatter and fixture semantics remain unverified. Test declarations, not passing results, are the deliverable. No Gate C certification should be inferred.
