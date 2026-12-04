# TESTS-7 — Laftly test handoff

**Scope:** T870, T874, T877. 17 PostgreSQL integration test functions across three complete, new owned test files. The supplied repository is the sole source. No production files or existing tests were modified. These are pre-claim drafts, **not executed or compiler-verified**.

## Coverage table

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T870 | `own_conversation_address_once_in_requests` | TD-PRIV-15, SEC-046; multiple requests, two homeowners, seven keys, own-record audit | `read_inbound_for` → session → `GET /h/my-data` → JSON and audit | Own email once in Requests; reciprocal isolation; one own conversation-email read | BLOCKED: T862's capture, table and audit must land. |
| T870 | `no_conversation_address_or_fallback_item` | No address; quote-page and page-pick sources excluded | `store_update_address`, `store_shared_email`, inbound capture, GET | No extra item until typed conversation address; neither other source appears | Negative controls can be tested on main; positive needs T862. |
| T870 | `copy_code_uses_same_own_address` | PRIV-031; wrong/right/used verification code | POST `/h/my-data/request` and `/h/my-data/code`, fake Verify | Wrong/used code gives no file, right code delivers own address once and seven keys | No sleeps; current request service awaits Verify send. |
| T870 | `signed_out_and_business_realm_reveal_nothing` | SEC-046; wrong realm and missing session | GET with no session or business session | Neither yields file or email | Existing authentication behavior pinned. |
| T870 | `replacement_and_debug_safe` | Contact singleton and Debug redaction | Inbound capture twice, GET, real `HeldItem` Debug | Latest only, old absent, Debug redacted | Capture/replacement requires T862. |
| T870 | `own_read_error_is_not_partial_export` | Fail closed on unreadable sealed record | Corrupt only conversation-email ciphertext, authenticated GET | HTTP 500, no partial JSON or plaintext | BLOCKED: draft T862 migration schema; validate column/constraints at claim. |
| T874 | `last_question_waits_for_area_and_is_once` | INT-027, INT-043; prerequisite and once marker | Verified web chat, page last-question API | No question before area, expected words and marker after, no second ask, no new outbox | BLOCKED: new page API. |
| T874 | `name_address_reask_writes_each_marker` | D-5997(b) deliberate re-ask | Page name-and-address API twice | Both return page, two markers, no outbox increase | Distinct inbox IDs and times; tests the seam rather than T875 dispatch. |
| T874 | `wrong_session_leaves_question_due` | Session authorization and rollback | Another verified web session then correct session | Wrong session refused, no marker consumed; correct ask succeeds | Existing `page_reply` contract. |
| T874 | `answer_is_vault_only` | INT-027, PRIV-001; invalid answer then valid | Page last ask, `take_name_address`, intake and vault queries | Invalid address rejected; valid stored as own contact ID, ciphertext, question closed, no new outbox | Real transport-neutral answer seam; T875/T860 own page dispatcher wiring. |
| T874 | `teen_stop_closes_without_text_or_purge` | INT-038: 18, third-party age, then 13 | Page age-stop API with verified web request and job | Controls do nothing, 13 closes/cancels/audits, property retained, no new outbox | No sender-wide claims beyond this request; later task owns expanded behavior. |
| T874 | `child_stop_purges_even_if_page_refused` | INT-038: under-13 valid and wrong-session delivery | Page age-stop API; two independent requests | Both cancel and purge; valid returns age reply, refused returns no reply; consent stays, no new outbox | D-5997, draft refusal semantics. |
| T877 | `web_chat_address_is_sealed_and_audited` | TD-PRIV-33; source, one row, sealed, normalized, audit | Public store, sender read, SQL checks | web_chat source, normalized address round trip, audit once, contact email untouched | BLOCKED: T877 store export and migration. |
| T877 | `replacement_takes_new_source_both_ways` | D-5997 #10, same address in both source orders | Quote→web and web→quote public stores | Exactly one row, new row ID, new source | Catches hardcoded source or missing EXCLUDED.source. |
| T877 | `replacement_resets_state_and_old_row` | TXT-018, existing replacement contract | Web store, confirm, bounce, web replacement | Clears confirmation and bounce; old row no longer confirms; latest address | Existing update lifecycle pins. |
| T877 | `source_check_accepts_only_two_values` | TD-PRIV-33; strict database enum-like check | Bound INSERT/upsert | Only exact web_chat and quote_page accepted; case/space/punctuation/empty/other refused | Requires 0220 migration. |
| T877 | `unknown_contact_and_rollback_leave_nothing` | Store atomicity and unknown contact | Public store in caller transaction | NotFound for stranger; rollback removes row and audit | Existing savepoint behavior pin. |

## Ambiguities and claim-time checks

- **T870 prompt lines 9–11** require proof-bound own-record access but do not prescribe a storage label, timestamp or serialization constructor. The test uses exact address and section rather than pinning incidental label/timestamp. `docs/handoff/drafts/T870.md` (Worker/read-first and Change map) says both GET and verified copy POST, so both are tested. `docs/handoff/drafts/T862.md` (migration sketch and reader sketch, around lines 55–80 and 295–335) is provisional: verify the table, audit subject and action, and ciphertext format after T862. The error vector assumes a corrupt bytea can be injected in the isolated test DB. If the landed migration rejects that byte sequence, use an equally isolated permitted corruption or swap another row's ciphertext; do not bypass production proof.
- **T874 prompt lines 9–11** distinguish the once-only last question from repeatable explicit asks; the page age outcome's public shape is not prescribed by the prompt. The tests follow `docs/handoff/drafts/T874.md` Change map signatures (`ask_last_question_for_page`, `ask_name_address_for_page`, `stop_if_under_18_for_page`). If the actual public shape differs, align the calls, not the assertions. T874 prompt's TD section explicitly says none assigned; requirements are INT-027, INT-043, INT-038, PRIV-001. The safety-wait/consent gates and text path retain their existing unmodified coverage; the draft tests add the area gate, authorization, re-ask and page-specific stop. The prompt refers to sender-wide age rules, but the task's page seam is a dependency of T899 and does not implement later sender-wide changes. The under-13 fixture checks the request/property/consent/job scope specified by the draft. T875/T860 own dispatch of raw answers, so this file tests the public `take_name_address` service rather than an invented page HTTP handler.
- **T877 prompt lines 9–11** do not specify the new function name; the tests follow `docs/handoff/drafts/T877.md:28` (`store_web_chat_address` with the same parameter types as `store_update_address`). Migration 0220 is authoritative (not 0221 as in older T862 draft). Both replacement orders are explicit. The source-check test uses PostgreSQL's existing named constraint; verify migration retains that name.
- The test files contain more thorough route fixtures and vectors than the small original task budgets may accommodate. T870's prompt line budget is 250 total changed lines; the delivered test alone is 309 before rustfmt. T874 is 293 and T877 is 162 before rustfmt, so their combined production+test budgets also need checking at claim. This is a **size-budget risk**, not a reason to remove required assertions. Seek a budget adjustment or compact helpers without changing the vectors. No unowned tests were edited.

## Validation performed / not performed

- Read all three task goals, acceptance clauses, owned paths, task TD sections, implementation drafts, related public APIs, existing harnesses, and relevant migrations from the provided ZIP.
- All new dynamic SQL is a fixed literal or `&'static str` helper with binds; no `format!` SQL, SQL concatenation, `AssertSqlSafe`, `query!` macro or new SQLx offline metadata. The test fixture values are fake. No ignored tests or timing sleeps. The tests do not claim race-order coverage beyond the sequential explicit replacement vectors.
- **Not run:** cargo, rustfmt, clippy, PostgreSQL integration tests, mutation testing or workspace smoke. No cargo/rustfmt binaries available in the environment, and prerequisite APIs/migrations are absent from the source snapshot. Formatting is hand-written and needs rustfmt. Do not report these tests as passing or compile-ready until verified on the claim branch. Existing scratch-run claims in the source drafts are not results for these files.
- Run each target after its prerequisites and public seams exist. Use the normal repository SQLx/PG16 workflow:

```sh
cargo fmt --all
cargo test -p askhava-integration --test conversation_email_download
cargo test -p askhava-integration --test web_last_question
cargo test -p askhava-integration --test update_email_web_chat
cargo clippy -p askhava-integration --all-targets -- -D warnings
```

Run existing server download/portal tests, intake and age regressions, and update-email regressions unchanged per the respective task prompts. A passing test suite cannot replace review of the proof-bound read and shared stop/marker implementation.
