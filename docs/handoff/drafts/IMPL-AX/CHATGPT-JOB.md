# ChatGPT job IMPL-AX (T535): remove the web-chat consent exemption

## Background

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16) connects homeowners with local businesses. No text message may go to a homeowner without an `sms` consent record for that request (CON-005, CON-007, CON-021). There's one narrow exception: the first INT-004 safety text answering her own carrier text.

Until now, a request run from the web chat sent texts under a temporary "chat exemption" in `app/intake/src/consent_guard.rs`: a request whose only consent records are `web_chat` still gets outbox delivery. Task T545 (already in the base) moved the web-chat request onto the page, so no production path should need that exemption any more. Task T535 deletes it.

`base/kit/prompts/T535.md` is the task prompt: goal, acceptance, owned files and decisions. It wins over anything here.

## What's in the package

- `base/`: the current files (main + T878 + T545's verified draft), at their repository paths.
  - **Owned by T535:** `app/intake/src/consent_guard.rs`, `tests/integration/tests/consent_per_request.rs`, `guarded_enqueue.rs`, `guarded_direct_callers.rs` and `web_last_question.rs`.
  - **Read-only references:** `app/intake/src/service.rs` (the guard's callers, including `CarrierSafety`), `app/intake/src/tests/page_timing_safety.rs`, `app/intake/CLAUDE.md`.
- `base/docs/handoff/drafts/TESTS-12/`: earlier test drafts for the three exemption test files (`consent_per_request.rs.txt`, `guarded_enqueue.rs.txt`, `guarded_direct_callers.rs.txt`) and their hand-off note.
- `base/AUDIT-4.md`: an earlier audit. Its T535 rows name the `web_last_question.rs` cases (around lines 799–824 and 1140–1171) and the trap below.

## Do this

1. **`consent_guard.rs`:** delete the chat exemption (the `web_chat_only` branch of `request_text`) and fix the module and function docs that describe it. Widen the `CarrierSafety` exemption from "no consent record yet" to "no `sms` record yet". Her first carrier text into a web-only request (one with only a `web_chat` record) must still get the INT-004 safety text, then the consent text. Every other case stays as it is: fail closed with `IntakeError::NoConsent`.
2. **Callers:** check every caller of `request_text` / `may_queue` in `service.rs` and the rest of the package. No production caller may rely on the removed branch. If one would still text a web-only request, write `PLAN GAP: <path:line>` in NOTES instead of changing an unowned file.
3. **Tests (owned files only):**
   - Bring in the exemption tests from the TESTS-12 drafts that the prompt calls for. Check every assertion against the prompt's goal and acceptance.
   - **Trap (D-6596):** in `consent_per_request.rs`, keep T545's version of `a_chat_turn_writes_no_consent_record` (the page reply with zero additional homeowner outbox rows). Never restore the old `ChatAnswer::Texted` matcher from the draft.
   - In `web_last_question.rs`, change only the assertions the prompt names: the SMS-only fault and closed-request cases now set up a genuine carrier `sms` record first.
   - Required cases:
     - gas in her first carrier text into a web-only request gets INT-004 and then the consent text;
     - a web-only request's legacy text is refused with zero outbox rows;
     - a request with an `sms` record still texts.
4. Update `app/intake/CLAUDE.md` only if it describes the exemption: name the lines to change in NOTES rather than editing it (it's at its size cap).

## Rules

- Change only the five owned files.
- Never weaken a test. Correct a test only toward the spec and the prompt.
- No raw `sqlx::query*` and no cross-schema macros under `app/` (tests included, TD-SEC-10). Integration tests under `tests/integration/tests/` may use the file's existing helpers.
- Functions under 50 lines, no `unsafe`, no `#[allow]` without a reason, no commented-out code or TODOs. rustfmt style (edition 2024). Fake data only.
- Say "can't tell" in NOTES instead of guessing.

## Return

1. `T535.patch.txt`: one unified diff (`diff --git a/... b/...`) against the `base/` files.
2. `NOTES.md.txt`:
   - what changed per file;
   - every caller you checked (path:line, and why it no longer needs the exemption);
   - the test names you added or changed;
   - any `PLAN GAP:`.
