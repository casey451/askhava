# PF-NEXT8I — pre-flight plan-gap review

**Base:** supplied archive, described as `main ec3a284` in `README_REVIEW_BRIEF.md:20`. Static review of the eight named tasks; no repository changes, no external sources. **Recommendation: HOLD T936, T932 and T933 pending the plan corrections below.** The other five have no confirmed blocking plan gap in the paths reviewed; T899 needs a dependency-landed recheck.

## 1. Disposition

| Task | Disposition |
|---|---|
| T936 | GAP I01, I02 |
| T930 | OK |
| T931 | OK |
| T924 | OK |
| T935 | OK |
| T932 | GAP I03 |
| T933 | GAP I04 |
| T899 | OK (conditional on its declared prerequisites; see anchors) |

`OK` means no demonstrated plan gap from this snapshot, not a passing build or a complete security certification. I03 is a design/ownership gap for the full stated requirement, rather than a reproduced build failure. I04 is a cross-crate contract gap for exact generation binding. Neither should be solved by weakening a test or narrowing the goal silently.

## 2. Findings

### I01 | T936 | kinds 1, 2 — existing direct Verify API tests cannot obey pick binding unchanged

**Evidence**

- `kit/prompts/T936.md:9,11`: bind checks to pick and actor, reserve at most five attempts, consume once; no existing test changes. `kit/tasks.json:60325` onward lists five owned paths, not the two integration files below.
- `app/portals/src/confirm_pay.rs:592-618,693-716`: public check helpers receive `(ip, person, business)` rather than pick. Sends receive pick. `app/portals/src/api.rs:109-121` exposes these helpers.
- `tests/integration/tests/link_code_email.rs:167-174`: sends for a newly generated pick UUID, checks using business UUID, expects `Wrong`, then `Right` and two provider checks. `:218-228` repeats this mismatch with SMS. `:251-263` checks 21 times without any send and asserts 20 provider checks and only then `Limited`.
- `tests/integration/tests/confirm_terms.rs:254-269`: sends for random pick, checks with business, expects `Right`; `:299-304` asserts the provider/limiter sequence; `:441-448` checks an unsent code and expects the provider's network failure (`Unchecked`).
- `app/server/src/action_links.rs:803-815`: the route has the correct pick, but does not supply it to the existing check helper. `app/portals/src/confirm_pay.rs:1663-1670`: same problem in the direct press path.

**Why it fails:** A secure helper must know the actual pick and actor and reject an absent challenge before Verify. Changing the helper contract makes the old call sites fail to compile, or changing only its internals makes their expected results wrong. Leaving a public destination-only helper as a parallel production bypass is not an acceptable way to keep the tests green. The 20 provider-check assertion in the email test is specifically incompatible with the new five-per-challenge cap and no-challenge refusal.

**Smallest plan change:** Add `tests/integration/tests/confirm_terms.rs` and `tests/integration/tests/link_code_email.rs` to owns, raise file cap 5→7, and add a narrowly scoped D-6246 spec-change exception. Use the same explicit pick in send and check fixtures. Seed a challenge before testing the provider network error. Retain the aggregate SEC-020 business/IP limiter proof using separately opened legitimate challenges or an explicit limiter test; preserve all unrelated assertions. Add an unsent-code control that proves no provider call. Keep the original positive provider result, channel and wrong/short-code controls after adapting their setup. Update any dependent API calls in owned/shared paths. Do not simply remove the 20-try test.

### I02 | T936 | kinds 1, 3 — actor-aware challenge consumption must be exposed through the portals API

**Evidence**

- `app/portals/src/lib.rs:43`: `code_challenge` is a private module; `app/portals/src/code_challenge.rs:130-143`: `use_challenge` is `pub(crate)`, takes the caller's connection and marks used once.
- `app/server/src/action_links.rs:858-870`: the transaction consuming the link and starting the session is in server, not portals. `:811-815` currently gets only a `CodeCheck` result and then starts that second transaction.
- `app/portals/src/confirm_pay.rs:1648-1671,1583,1749-1757`: the direct press carries only a boolean proof into its transaction.
- `kit/prompts/T936.md:9,11`: the challenge must be used in the link-consume/session or press transaction.
- `kit/tasks.json:60325` onward (T936 owns); the root `shared_paths` lists `app/portals/src/api.rs` and the architecture permits shared API exports. `docs/spec/security.md:33`, `docs/architecture.md:234`: only public crate APIs; no foreign-schema SQL.

**Why it fails:** The plan tells server to consume the challenge but does not describe an accessible transactional seam or what carries the reserved challenge identity. Calling `code_challenge::use_challenge` directly cannot compile from server; querying `portals.code_challenge` directly there bypasses the module boundary. This is a missing interface specification, not an assertion that the shared API is uneditable.

**Smallest plan change:** Explicitly authorize the already-shared `app/portals/src/api.rs` export of a narrow confirm-link challenge-consumption wrapper or a portals-owned function that consumes the proof and creates the session. Return an opaque, pick/actor/purpose-bound proof from the checked helper and use its ID in the existing caller transaction. Preserve the five listed product ownership paths (plus I01); no new protected path or cross-schema exception is necessary. If the overseer considers shared API edits already implicit, I02 can be downgraded to a mandatory builder anchor once this contract is recorded. Do not expose an arbitrary ID-consuming function as a general authorization bypass.

### I03 | T932 | kinds 1, 5 — sticky PIN requirement lacks a durable first-prompt state and replay test

**Evidence**

- `kit/prompts/T932.md:9,11`: once a call was asked for a PIN, keep that requirement for the call; owns pins/routing/models and one integration test, no migration.
- `app/server/src/inbound_voice.rs:106-111,171-181`: a signed first callback has `try_no=0`; later callbacks carry a try number, including a missing-digits callback.
- `app/calls/src/pins.rs:263-283,312-327`: before digits are entered, `judged_count` returns without writing a try. `:334-340` also does not record `AskPin`. `app/calls/src/routing.rs:170-179` connects the sole own line before considering digits.
- `migrations/0151_calls_pins_attempts.sql:33-45`: `pin_call.try_no` constrained to 1–3; `call_start` requires a real line ID, so it cannot represent a prompt not yet bound to a line. `migrations/0174_calls_readback_line.sql:11-15` adds read-back binding, not a first-prompt state.
- `docs/handoff/drafts/TESTS-19/call_turn_binding.rs.txt:227-267,323-335`: started-call replay and subsequent PIN callback tests, but not a replay of the initial callback *after* AskPin, before the first PIN attempt.

**Why it fails:** Using the signed later-turn number fixes the supplied wrong/missing digit vectors but not the full sticky requirement. Sequence: first callback asks for PIN with two own lines; one closes; the identical first callback is retried. Nothing in the existing start or try records distinguishes this call from a brand-new single-line call. Merely setting `requires_pin = try_no > 0` therefore admits a replay that should still prompt. Storing an invented line in `call_start`, or using a fake counted try, breaks the existing meaning of those records. A new durable state, or a carefully specified existing-schema representation that does not corrupt counts, is required. I did not demonstrate that every possible encoding in existing tables is impossible.

**Smallest plan change:** Specify and authorize durable CallSid PIN-required state. Prefer a new calls-owned migration adding an insert-only first-prompt marker (or an explicitly reviewed zero-turn marker in `pin_call` with its constraint widened); add its owned migration path and raise file cap 4→5. Preserve existing try counts/readback behavior. Add a signed initial-callback replay after line closure before any digit entry, plus a genuinely fresh one-line control. Also test concurrent first callbacks; first durable binding must win. If an existing valid representation is chosen instead, record its semantics and prove both replay and counters before claim.

### I04 | T933 | kinds 1, 3, 4 — no shared line ID / release-generation contract between producer and consumer

**Evidence**

- `kit/prompts/T933.md:9,11`: exact line or release generation in task, close only that line, legacy payload fallback. Owns only `app/jobs/src/line_close.rs`, `app/calls/src/close_tasks.rs`, `app/calls/src/lifecycle.rs` and new integration test.
- `app/jobs/src/line_close.rs:4-10,56-70`: jobs queues close on the mover's transaction, knows job number and job version, cannot call calls. `kit/layers.json:83-94`: neither jobs→calls nor calls→jobs is allowed. `docs/architecture.md:234`: no cross-schema queries.
- `migrations/0031_jobs_state_machine.sql:15-36` and `app/jobs/src/models.rs:87-113`: job version is bumped on every move; it is not a line-generation identifier. `migrations/0114_calls_pool.sql:20-32` stores line ID, job, homeowner, business and assigned time; no matching job version or release generation.
- `app/calls/src/service.rs:41-48,118-159`: assignment receives only job/homeowner/business, creates its own line ID. `app/picks/src/settle.rs:257-278` and `app/picks/src/release.rs:350` call assignment; these producers are outside T933's ownership. `app/calls/src/close_tasks.rs:52-65` and `app/calls/src/lifecycle.rs:168-200` currently close by job.

**Why it fails:** The exact line identity cannot currently be captured by the jobs-side producer via an allowed crate API or its own schema. Adding the existing job version to JSON alone is not a solution: the calls-side row does not store the corresponding version, and versions advance for unrelated status moves. Using only assigned timestamps as a generation proxy is not exact in same-time or delayed assignment cases unless the plan expressly changes the guarantee and proves ordering. A query across `calls.number_pool` from jobs or `jobs.job` from calls is prohibited. Claiming the task before defining the shared identity risks a late plan-gap failure.

**Smallest plan change:** Decide a real binding contract first. One allowed-layer approach: picks, which can call jobs and calls, propagates a stable release-generation token to both modules under a defined serialization boundary; jobs persists the token locally, close payload carries it, calls persists it on the assigned line and matches `(job, generation)` or exact line ID. Authorize the needed assignment/picks/jobs producer paths, their shared API exports, and migrations; expand the file/line budget or split a prerequisite task and add it to T933 deps. Audit all production assignment/retry sites (`settle.rs:257-278`, `release.rs:350`). A second viable approach is storing a line ID in jobs through an equivalent higher-layer, serialized handoff, then queueing that exact ID. Do not create a circular dependency. No generation should be serialized as a missing/legacy key: distinguish new no-line cases, invalid payloads, and truly pre-change tasks. Retain the existing public `close_line` API for other callers and introduce an exact-target internal close.

The legacy compatibility case is a consciously weaker path; document it and keep its test. In particular, retry of a successfully applied close must not be able to target a newer line merely because the old line is already closed. T933 has no ahead-written integration test in the package: write the real enqueue/run vector first, not only a fabricated payload with the new field.

## 3. Anchors only (not additional gaps)

### T936
- `migrations/0176_portals_code_challenge.sql:11-28` and `app/portals/src/code_challenge.rs:56-95,104-122,130-143`: retain the old homeowner purposes and their public behavior; actor-aware lookups and advisory keys must include the actor (NULL-safe for existing purposes). The index should support the same identity. Keep existing wrappers for homeowner sign-in/data copy/delete rather than forcing edits to their unowned implementations. Preserve local cap, original sent time and actor across resend. Specify whether a consumed challenge can be replaced only on an explicit new send, and use the real clock consistently for expiry/reservation/consumption. Do not hold a database connection across Verify. T939 remains the explicitly accepted provider-overlap residual.
- `docs/handoff/drafts/TESTS-PORTALS/run-results-on-main.txt:1-8` reports 3 passing/5 failing for T936, not a post-fix result. Acceptance requires added expiry and direct press cap/resend/replay tests. Add a concurrent successful check/consume test if feasible; a losing proof must not reach charge/release. `confirm_pay.rs:1617-1637,1749-1757` separates external work from the press transaction; inspect the ordering so consumption guards the money action, not merely a boolean flag.

### T930
- `app/server/src/email_due.rs:73-77,90-111`: preserve `ADDRESS_CHANGED_EMAIL` special handling and the unknown-template fallback. The correct API already exists: `app/businesses/src/backup_address.rs:315-345` filters backups by currently eligible primary recipients and excludes account backups; `app/businesses/src/team.rs:759-769` maps owners/roles. No extra crate edge needed. Build the purpose table from actual enqueue sites rather than assuming the class or subject is enough; include receipt, pick, job-card and account templates. Preserve `tests/integration/tests/email_due.rs:367-396,655-704,939-960` controls. `app/businesses/src/consent.rs:312-327` can join its own business table; status `removed` is already recognized by `email_due.rs:119-122`. Draft baseline: `TESTS-19/run-results-on-main.txt:2`, 1 pass/4 expected fail.
- Cited line `email_due.rs:90` is the old membership-only comment (`kit/prompts/T930.md:79`). It can remain accurate only if retained for a fallback helper; if changing this comment/its anchored line, drop or refresh this cite by a plan change before hand-in. The `may_text` signature cite is preservable. Not classified as an unavoidable gap.

### T931
- `app/businesses/src/api.rs:224`, `app/portals/src/business_auth.rs:309,1176`, `app/server/src/business_signin.rs:264`: cover discovery, exchange and principal independently. Re-check at actual use/session creation, not just when email is first resolved. Existing business API can expose status without cross-schema SQL; `kit/layers.json` allows portals→businesses. Fail closed on removed business even if a stale session row exists; keep active membership sharing the same mailbox. Draft baseline `TESTS-19/run-results-on-main.txt:3`, 4 pass/5 expected fail. The three current cites match exactly and their signatures can be preserved.

### T924
- `app/intake/src/rules.rs:415-428`, `app/intake/src/conversation.rs` and `app/intake/src/replies.rs` are owned; preserve the clean name/address assertion at `app/intake/src/tests/conversation.rs:314`. For stored legacy addresses the privacy-side reader owns its own guard (`app/privacy/src/readback_reader.rs:123`). Do not make privacy depend on intake to share a phone detector (reverse layering); use a genuinely suitable existing lower-level API or separately implement the narrow rules. Do not strip ZIP, unit, or legitimate house number. The V11 grant is in owned `app/privacy/src/models.rs:256-261`; preserve the normal paid-release control. `app/core/src/logging.rs:195-215`: canonical UUID exception first, then letter/digit checks; keep `req-42`. `docs/handoff/drafts/VAULT-TESTS/REVIEW.md:11-16,42-43` notes the real-vault readback and grouped vectors; split phone spellings so first failure does not hide the rest. Test report is supplied baseline, not a fresh run.
- Current cites at `rules.rs:420`, `models.rs:256`, `logging.rs:195` match and can remain unchanged while their bodies change. Recheck on final diff, including line drift; no forced cite rewrite shown.

### T935
- `app/server/src/homeowner_portal.rs:1235-1242`: exact photo ID is already present at upload; thread it through `UploadScreen` and the hidden field rather than resolving the newest photo again. `app/portals/src/photo_upload.rs:37-45,70-89` is owned. Preserve the existing API shape for `Ask` controls if possible (`tests/integration/tests/intake_photos.rs:298,329,542-543`). Keep SMS photo semantics separate: `app/intake/src/photos.rs:734` is a different path from `press_photo:358-405`. Add membership/unconfirmed check under the existing lock; never confirm/remove a different photo as fallback. Existing form tests in `app/server/tests/photo_upload_route.rs:307,324,362,409,439` and `homeowner_portal.rs:1387` are explicitly owned/authorized to change only as specified. Security refusal vectors remain refusals.
- `docs/handoff/drafts/TESTS-PORTALS/photo_answer_binding.rs.txt:266-286` reads actual hidden form fields, so the added field is automatically submitted. Existing baseline: `TESTS-PORTALS/run-results-on-main.txt:1-7`, 3 pass/4 expected fail. No required write outside owned/shared paths demonstrated.

### T932
- `app/calls/src/models.rs:290-306,309-312`: use the existing unique parent CallSid insertion and lookup, but establish the winner before reading the homeowner contact (`pins.rs:570-581`). Check bound line is still open and belongs to the valid call context; on conflict re-read the winner rather than following the losing candidate. Cover both voice-turn and read-back-confirm entry (`pins.rs:521-545`). Do not hold a transaction across the vault read (`pins.rs:254-258`). Existing C01 and C04 rulings remain pins, not extra defects. Baseline `TESTS-19/run-results-on-main.txt:4`, 5 pass/4 expected fail.
- All three current cited lines match; `pins.rs:562` is likely to move or be rewritten by the binding fix. Remove/refresh before hand-in if the anchor changes. No additional cite finding solely on prediction.

### T933
- `tests/integration/tests/line_close_paths.rs:245-285,296-301,329-331` reads real queued payload and notice; retain these unchanged. Test A/B same-job cases with the actual queue producer and separate transactions, including identical timestamps if the proposed contract claims exact identity. Existing line close function emits audit and notice only after a matching update (`lifecycle.rs:175-200`). Keep this atomic. T933 already depends on T932; do not run in parallel. Cited lines `line_close.rs:62` and `lifecycle.rs:175` currently match; revalidate after plan redesign.

### T899
- `app/intake/src/api.rs:203-215` returns all conversations for contact; `app/intake/src/purge.rs:296-310` includes primary job and `request_job` links. These are existing usable APIs. `app/intake/src/conversation.rs:312-318,380` is the old one-request path; use durable `request_job` membership, not deleted links. Keep sender-wide purge one transaction; distinguish own job IDs from other requests, preserve the explicit payment-pending/connected exceptions and existing `cancel_job` semantics. No direct picks-table read. Do not use `models.rs` to avoid T873's ownership. Shared `intake/src/lib.rs` is already authorized by the task plan for module declaration.
- `docs/handoff/drafts/T899.md:9,16,223-232,259-262` explicitly says page stop shape is not yet in snapshot; `docs/handoff/drafts/TESTS-1/under_13_purge_sender.rs.txt:443-445` is a BLOCKED vector, not a test. T874 and T858 are declared deps. Before claim on their landed base, locate their actual page entry; complete the real web vector (not an SMS substitute), and record whether a closed web request reaches the shared stop. Current path `app/intake/src/web_chat.rs:435-457,472-483` is conditional on reply/handled request and still calls the text path. If dependency code requires editing unowned `web_chat.rs`, `web_dispatch.rs`, or `service.rs` to meet the stated page contract, stop and add the actual owner path then. Cannot determine that from this snapshot. The draft's possible future plan gap is not asserted as present now. T899's 600-line cap needs checking after prerequisites; copied test lines are exempt under the review brief's D-6239 rule.
- `docs/handoff/drafts/TESTS-1/run-results-on-main.txt` is prior baseline; check the page vector and every assertion after prerequisite changes. Do not treat the reported 27 pass/12 fail as full acceptance coverage.

## 4. Mechanical checks and limits

- Parsed all eight entries from `kit/tasks.json` and traversed their complete declared dependency closures. The only intersection between their explicit `owns` sets is `app/intake/src/conversation.rs` (T924/T899), correctly ordered T924→T899. T933 depends on T932; T899 also transitively depends on T935. No unordered explicit ownership collision found in this batch. Shared paths are not treated as exclusive owned paths. 
- Checked all 13 exact `Source lines (exact, cited)` entries in the five prompts with nonempty cites: all match their current source lines. The other three tasks have no formal cites. This does not prove they survive future edits; use function anchors for draft guidance and revalidate cite text/position before hand-in. No confirmed already-stale cite found.
- Checked owned-file caps against proposed edits. T936 needs at least 7 exclusive files after I01; T932 needs 5 if using the recommended migration; T933 needs re-scoping. No other definite line-cap breach established. This was not a patch-size estimate or a complete proof that every task fits its cap.
- No Rust compilation, migrations, PostgreSQL tests, CI/Twin/Ally, or independent second reviewer executed here. Baseline test counts are attributed to the supplied overseer run logs, not claimed as my own. The archive lacks live task state, so prerequisite DONE status and changes on future claimed bases cannot be independently verified. I inspected targeted production functions, tests and plan contracts; I did not line-by-line audit every file in the repository.

## 5. Handoff priority

1. T936: correct both old integration test contracts and specify the narrow transactional proof API before spending a worker attempt.
2. T932: explicitly resolve durable PIN-requested state and add the missing first-callback replay vector; keep T933 behind it.
3. T933: make the cross-crate identity contract an explicit prerequisite or expand the task; do not send the current ambiguous plan to a worker.
4. Recheck T899 after T874/T858 land. Other tasks may proceed subject to their normal runner gates and the anchors above.
