# PF-GATEC — independent pre-flight plan-gap review

**Base:** supplied PF-GATEC.zip repository snapshot; no single base SHA asserted. **Review:** static review of all twelve task goals, current ownership and dependency graph, relevant source and fixed decisions, ahead-written test drafts and archived logs. Ran the supplied task-graph validator; no external sources, production edits, Rust compilation, database runs or provider calls. OK means no blocking gap demonstrated, not acceptance proven. GAP includes mandatory proof repairs. Treat proposed ownership expansions as requests for Fable's ruling under D-6323, not as authorization to edit unowned files.

## 1. Disposition

| Task | Disposition |
|---|---|
| T942 | GAP G01, G02, G03 |
| T943 | GAP G04 |
| T944 | OK — preserve existing no-email control |
| T945 | GAP G05 |
| T946 | GAP G06 |
| T947 | GAP G07, G08 |
| T948 | GAP G09 |
| T949 | GAP G10 |
| T950 | GAP G11 |
| T951 | OK — independent inventory pin required |
| T952 | GAP G12 |
| T953 | GAP G13, G14 |

**Order of intervention:** settle G01–G02 before T942 is claimed; G07 before T947; G13 before T953. Those are concrete scope/design problems, not cosmetic refinements. G04 and G05 may need additional composition scope. Other gaps tighten or complete proofs already required. Do not remove the Gate C dependencies to bypass these findings. The corrected Q02, R04 and GET red logs supersede their earlier fixture/availability limitations.

## 2. Findings

### G01 | T942 | Kind 1 — auto-confirm's charge admission is outside the task's ownership

**Evidence:** `kit/prompts/T942.md:9,11` requires current eligibility at auto-confirm, inside the transaction admitting the action. `app/picks/src/auto_confirm.rs:200–234,247–286` reads the auto-confirm tick, waiting pick, fee, card and authorization facts, then calls `charge_off_session` directly; it does not pass through the portal Confirm move. `kit/prompts/T209.md:35–39` identifies the distinct auto-confirm and off-session implementation. T942's `owns` (`kit/tasks.json`, entry beginning at :61776) has neither `app/picks/src/auto_confirm.rs` nor `app/payments/src/off_session.rs`.

**Why it fails:** rechecking eligibility at selection or on the portal Confirm path cannot prove it is still current when a later auto-confirm charge is admitted. The account or license can change after selection. Merely inserting a read before the call, outside the admission transaction, also leaves a gap. T943's live lookup is at pick time and is not a substitute for this stored eligibility recheck.

**Smallest plan change:** authorize the auto-confirm admission seam and, if necessary after examining its landed transaction, the narrow off-session callback/admission seam. Keep eligibility logic in quotes/picks and respect the payments layer; do not have payments query quote or licensing tables or add an upward dependency. A split is preferable if the 600-line ceiling cannot hold both paths. Order any split before T237 and before T943 where it changes the common contract. Add a charged, armed portal-pick fixture that loses eligibility after pick but before auto-confirm admission; require zero off-session calls/fee attempts/release/notice, plus a valid current control. Preserve the existing off-session sole-caller property (`app/picks/src/tests/prop_no_other_off_session_charge.rs:141–146`).

### G02 | T942 | Kind 1 / 5 — quote mode and certification must survive read-back and later selection, but persistence is not scoped

**Evidence:** `docs/handoff/drafts/CR-QJCL/RULINGS.md:5` and `kit/prompts/T942.md:9` make certified quote mode, not historical card alone, the exception to ROC checks. `app/quotes/src/quote_rules.rs:25–65` takes certification from the caller and reads the card flag. `app/quotes/src/intake.rs:322–328,640–674` carries checked quote data into `models::upsert_quote`; `app/quotes/src/models.rs:345–393` persists the price/form fields, but no explicit quote mode or certification. `migrations/0070_quotes_quote.sql:14–44` has neither field. `app/quotes/src/quote_facts.rs:33–70` stores structured facts in a separate save transaction but no certification. The Q03 draft explicitly leaves persisted certification at Confirm BLOCKED (`docs/handoff/drafts/TESTS-QJCL/qjcl_q03_handyman_confirm.rs.txt:678–680`). T942 does not own the quote models or a migration.

**Why it fails:** if a current handyman-mode quote is inferred solely from the old card or from today's eligibility, it may silently convert an earlier ROC-mode quote or lose the proof of the certification required at submit. If certification is instead claimed to be an invariant of successful admission, the plan must establish that invariant for every submit/read-back/edit path and identify legacy behavior. A builder cannot silently invent persistence or amend the quote model under the current scope.

**Smallest plan change:** Fable should choose an explicit durable mode/certification representation or document a proved equivalent immutable admission invariant, including treatment of existing rows and read-back edits. For explicit persistence, reserve a noncolliding migration and own `app/quotes/src/models.rs`; include any necessary caller field, tests and prior-owner dependencies. Require current mode to be bound to the actual selected quote and certification not to be inferred from a historic card alone. Keep the lawful narrow exception; never broaden the exemption to all jobs in the category. Add a valid handyman, a missing-certification refusal and a mode-change control through actual submit/read-back/pick/Confirm, rather than forging a valid quote.

### G03 | T942 | Kind 5 — corrected red is real, but page visibility and pure controls do not prove every admission path

**Evidence:** `kit/prompts/T942.md:11` names page/text/backup/auto-confirm and no new quote, charge, release or notice. `docs/handoff/drafts/TESTS-GATEC2/run-results-on-main.txt:14–22` records the paused/removed Confirm failure at no charge and submit failure at `page_quotes`; Q03 tests `docs/handoff/drafts/TESTS-QJCL/qjcl_q03_handyman_confirm.rs.txt:621–655` exercise limits/certification and pure eligibility, and :678–680 records missing persisted-mode proof.

**Why it fails:** hiding a newly persisted disallowed quote from the read model could make the page assertion pass without refusing submission. A pure classification test does not show that selection or backup promotion actually uses the current classification. A successful historical submit does not prove AI read-back rechecks after an intervening change.

**Smallest plan change:** assert the submit/read-back result and exact DB quote/facts/first-quote notice deltas; distinguish no new row from a previously valid quote becoming unavailable. Drive both normal and AI-read submit/confirm, both selection channels and actual backup promotion with a change between stages. Use Q02's corrected fixture, not the older TESTS-QJCL Q02. Retain the current valid ROC and handyman positives; keep gas, permit, city and exclusive $1,000/top-of-range refusal cases. Do not make all controls depend on a failed precondition. See G01 for auto-confirm ownership.

### G04 | T943 | Kind 3 / 5 — live-source composition and actual route vectors need a pre-claim seam check

**Evidence:** `kit/prompts/T943.md:9,11` requires the real page/text/backup paths, one lookup and no DB lock across HTTP. `app/adapters/src/license_sources.rs:16–28` exposes a trait with return-position `impl Future`, not an ordinary object-safe `dyn LicenseSource`; `app/picks/src/confirm.rs:142` defines `check_at_pick`. The ahead test at `docs/handoff/drafts/TESTS-QJCL/qjcl_q01_live_lookup.rs.txt:84–100` is explicit that page, tier page, text and backup vectors are not executable. Its archived run only establishes four pure pins (`TESTS-QJCL/run-results-on-main.txt:7–12`). Page composition uses `PickCodeKeys<V>`/`PickFlow<V>` (`app/portals/src/pick_flow.rs:315–354,390–419`); text reply is crate-private (`app/intake/src/text_pick_reply.rs:44`).

**Why it fails:** a public API that takes a naive trait object will not compile as written. An optional/default source that silently skips checks makes existing call sites pass while leaving production bypasses. A lookup started under a locked `place` transaction can hold the job lock across network latency. The draft pins alone prove none of these production obligations.

**Smallest plan change:** pin the injectable source shape (generic concrete type or a narrow object-safe adapter) and the pre-transaction/locked-commit handoff before editing. Preserve the legacy constructors only if they fail closed for production ROC modes, with callers providing the correct source. Inventory landed page/tier/text/backup callers and any unowned required constructor or caller edits; seek a scope ruling rather than widening silently. The owned suite must drive the actual paths with all four verdicts, count exactly one external call per new admission and no duplicate charge/fee/notice on replay; test a binding or account change while the fake lookup is paused. Preserve lawful handyman without live ROC calls. A necessary `stand_ins/` edit belongs in a separate harness task (D-6323); the local counted fake can prove the service seam but does not itself prove real HTTP wiring.

### G05 | T945 | Kind 5 — hold release and durable successor are not proved through the composed worker

**Evidence:** `kit/prompts/T945.md:9,11` requires source-first synchronization, release and eventual clear. `app/intake/src/purge.rs:217–242` checks pending holds before the retention/homeowner locks and returns Settled if the locked predicate is not free; :249–262 schedules successors only for Waiting. `docs/handoff/drafts/TESTS-RETENTION/retention_r01_hold_handoff.rs.txt:246–266` drives source-before-handler and explicitly leaves Registry claim/finish and release-to-sweep liveness BLOCKED. `kit/layers.json` does not allow businesses to call privacy, although payments can.

**Why it fails:** checking a hold just once, or finding one successor row without completing its predecessor, can pass the existing tests and still strand the contact. A business-side direct privacy hold would violate the layer rules. The source commit and the last contact check must synchronize even when materialization is still pending; moving the existing precheck without a common lock will not establish that.

**Smallest plan change:** require a single documented source/purge synchronization protocol compatible with T925's payment/pick/job ordering (`kit/prompts/T925.md:9,11`); use a legal module-owned composition or core-level coordination seam, never cross-schema reads. Verify source-first and purge-first with real two-connection barriers and the appropriate serial ordering. Run the actual Registry claim/finish path, confirm one pending successor after held processing, reopen the worker, release the hold through the real release path, and advance the clock until the eligible contact clears once. Keep no-hold and source-before-scan controls. If the protocol requires an unowned common lock definition, API export or migration, record that exact file and obtain the D-6323 scope ruling. Context budget is already 44%; keep large supporting files on demand or split.

### G06 | T946 | Kind 5 — explicit-delete retention exceptions and eventual held-row deletion have no executable proof

**Evidence:** `kit/prompts/T946.md:9,11` requires retained legal evidence, active hold exception, eventual deletion and multiple requests. `docs/handoff/drafts/TESTS-RETENTION/retention_r02_explicit_delete.rs.txt:423–442` checks the failed response, confirmation audit and intake counts, and says suppression and financial evidence fixtures and earlier quote/feedback rollback are BLOCKED. `app/privacy/src/purge.rs:448–476` documents the existing transaction and keeps ledger/phone; the intake and property deletion must be composed with it. `docs/handoff/drafts/PLAN-GATEC/PLAN-GATEC-review.md` already flags a possible additional migration for durable deferred deletion.

**Why it fails:** deleting all answers regardless of hold would satisfy the unheld red. Conversely, leaving held rows forever would satisfy immediate privacy checks but fail the explicit-delete contract. The current rollback vector can pass if its fault precedes the newly added mutations or misses legal-evidence and earlier side effects.

**Smallest plan change:** plant two requests (including legacy/jobless where supported), an unrelated homeowner, a qualifying active hold, actual consent/suppression evidence and IDs-only financial/legal records; assert exact before/after inventories and a subsequent authenticated download. Release the hold and drive the normal durable worker until the deferred rows disappear, while legal evidence survives. Inject a late failure after the new delete and before outer commit and compare every affected inventory, confirmation and scheduled work. If landed T945's durable recheck cannot distinguish explicit deletion from the ordinary answer deadline, seek a scoped migration/worker amendment before claim; do not silently implement deferred deletion as an in-memory flag.

### G07 | T947 | Kind 1 / 3 — a job-keyed photo API cannot by itself capture a per-contact generation

**Evidence:** `kit/prompts/T947.md:9` requires one per-contact generation captured before asynchronous fetch/parse for picture/upload/screened/concept writes. `migrations/0125_privacy_photos.sql:12–17` stores job ID, not contact ID. `app/privacy/src/media_fetch.rs:136–156,168–189,257–281` receives only job IDs and performs decode/fetch/generation before `store_photo`. `app/privacy/src/photos.rs:370–402` receives only job ID and writes object before SQL insert. `app/privacy/src/api.rs:37,52` exports these paths; privacy's allowed dependencies (`kit/layers.json`) exclude intake and jobs. T947's scope (`kit/prompts/T947.md:35–45`) has no intake/server caller files or privacy API export file. T859's goal (`kit/prompts/T859.md:9`) adds the web upload path; T926's goal (`kit/prompts/T926.md:9`) handles photo opens, not write admission.

**Why it fails:** a privacy-only read of intake/job ownership would violate the module boundary. Reading generation only after provider fetch permits admitted old work to capture the new generation. Existing callers cannot be assumed to carry the contact identity or an admission token. A change to the required signature also affects existing tests/callers outside owns. The package lacks T862's landed conversation-email implementation, so its precise call graph must be confirmed at claim rather than guessed.

**Smallest plan change:** settle a legal ownership design before claim: either a privacy-owned job/contact association established at authorized admission or an opaque admission token passed from the owner/composition, with explicit generation and subject binding. Inventory every landed caller (picture worker, actual web multipart upload, concept and screened path); own the necessary API/caller edits or split into an ordered prerequisite. Keep the generation increment and deletion in the same transaction and reject stale work without network under DB locks. Verify the T862/T878/T892 contract on the actual landed base. D-6325's migration is 0232, not the historical 0231. Do not implement per-job generation alone and call it the required per-contact fence.

### G08 | T947 | Kind 5 — existing photo race only covers a subset of the requested lifetime boundary

**Evidence:** `docs/handoff/drafts/TESTS-RETENTION/retention_r03_photo_write.rs.txt:213–236` proves explicit deletion before a photo commit and the reverse, but calls the provider cleanup handlers directly, and explicitly omits child and 30-day races. `app/privacy/src/media_fetch.rs:175–189,270–281` performs asynchronous work before storage. `docs/handoff/drafts/TESTS-FENCE/run-results-on-T862.txt:3–49` proves the E01/E02/E03 email vectors on T862 head, not the photo path. D-6322 (`docs/decisions.md:3213`) assigns a shared lifecycle fence.

**Why it fails:** an object-put barrier can go green while a fetch or concept worker admitted before delete stores after it. Direct cleanup invocation can mask a missing durable enqueue or a handler not registered in the actual worker. A generation that changes only when non-null fields are cleared can miss phone-only or already-empty admitted work. Email tests cannot stand in for those photo boundaries.

**Smallest plan change:** add old-work barriers before fetch/decode and concept/screened output, and at object put, with both explicit and retention deletion; assert no new readable row/link/audit, and durable cleanup survives a reopened worker and actual claim/finish. Use the same contact with multiple requests/jobs and a genuinely fresh authorized control. Exercise child-stop and ordinary photo expiry where the landed API permits; document exact blocked seams rather than claiming them covered. Preserve the E01 phone-only/empty-address controls and E03 concurrent first/replacement vectors; if locking moves the existing email checkpoint, move the barrier without weakening the outcome. Keep E02 literal rejection at privacy entry, with T878/T892 caller responsibilities separate.

### G09 | T948 | Kind 5 — sibling deadline and jobless purge proofs are incomplete at the scheduled-worker boundary

**Evidence:** `kit/prompts/T948.md:9,11` requires every sibling's own deadline and daily recheck, plus R04 under D-6323. `docs/handoff/drafts/TESTS-RETENTION/retention_r05_sibling_contact.rs.txt:177–201` releases a hold without proving eventual clearing, and explicitly omits the composed stage chain. The R04 repaired test has one expiry red and a fresh green (`TESTS-RETENTION/run-results-r04.txt:3–11`); it proves expiry by day 1097, not every scheduling boundary. The original R06 policy is fixed by `app/intake/src/purge.rs:265–268` and D-6304 (`docs/decisions.md:3205`).

**Why it fails:** a plan that uses the first close date for all siblings or waits only for existing tasks can pass same-date/final-state fixtures. A fabricated final-handler task does not establish daily scheduling. Jobless deletion can also accidentally apply to a later-linked real job if only the no-job fixture is used.

**Smallest plan change:** include a same-request sibling with no queued stage and a later distinct final date; check immediately before and at/after its own deadline with the real Registry chain and a hold release. Add a legacy-only `conversation.job_id` case and a union/dedup case. For R04 prove the ordinary scheduled path, exact three-year boundary according to the approved policy, and a request that later acquires a real job retains its job-governed records. Reconcile historical goal text saying R04 excluded with closing D-6323 instruction (latest wins). Do not reopen R06 or change the first-job answer-bank policy.

### G10 | T949 | Kind 5 — no false-sent/refused-match/adjudication proof

**Evidence:** `kit/prompts/T949.md:9,11` requires durable audited hold for ambiguity and refused matches still sendable, no false sent mark and explicit operator adjudication before release. `docs/handoff/drafts/TESTS-BSAC/bsac_b01_replay_hold.rs.txt:182–205,209–245` counts actual attempts and tests reopened pool, direct claim and unique/unmatched controls, but does not inspect held row's sent state/audit or adjudication. `TESTS-BSAC/TESTS-BSAC-HANDOFF.md:50–54` explicitly says refused matches and adjudication are not separately tested.

**Why it fails:** marking ambiguous rows sent without actual proof could make carrier counts zero on replay and direct send. A hold may disappear via an ordinary status reset or refused-match path. The successful unique control does not show how a held row is eventually released under operator authority.

**Smallest plan change:** assert each ambiguous row is durably non-sendable without sent timestamp/SID or false delivery evidence, and has one IDs-only recovery hold audit. Plant a refused-match-still-sendable case and an already-terminal case. Exercise ordinary stale recovery/restart and repeat replay; the hold must survive. Pin authorization and explicit adjudication as the only release route, with a legitimate operator control if the landed system has one. If no operator seam exists, define the exact supported mechanism with Fable and scope it explicitly rather than using a generic queued status or unreviewed manual SQL. Retain real carrier attempt count. Correct migration references to 0233 per D-6325.

### G11 | T950 | Kind 5 — six red vectors do not cover missing IP, independent quota reset or portal separation

**Evidence:** `kit/prompts/T950.md:9,11` requires distinct counters, missing/untrusted IP refusal, 200 copy, clock reset and portal independence. `app/server/src/chat_codes.rs:275–296` inserts ChatClientIp only for a specified address. `app/intake/src/limits.rs:134–167,179–185` offers Arizona-day/hour counting, with existing pool-based per-bucket calls. `docs/handoff/drafts/TESTS-BSAC/bsac_b02_code_send_limits.rs.txt:193–303` covers normal/opt-out, caps and final-permit races; the last test ends at :303. `TESTS-BSAC/TESTS-BSAC-HANDOFF.md:61` expressly excludes missing-IP and reset proof.

**Why it fails:** an absent IP can bypass the new gate; a bucket can use UTC midnight instead of Arizona midnight, or inadvertently share portal limits, and all eight current tests can still pass. A generic 200 is not necessarily the required refusal copy. Two separately committed counters may consume a permit in the other bucket on refusal; the plan says atomically enforce both, so the intended spend behavior must be made explicit.

**Smallest plan change:** use deterministic clock composition and real mounted send route with no peer/edge identity, spoofed untrusted header, valid trusted address, exact Arizona-day and hourly boundaries, canonical number variants and portal counter control. Assert provider call deltas, refusal HTTP 200 and D-3744 copy, no raw phone in logs. Pin the simultaneous last-permit behavior across both buckets and define whether partial spending is prohibited under the atomic rule; if atomic all-or-none is intended, assert both counters after a refusal. Keep CSRF and opt-out paths intact. Do not reuse portal quota buckets or invent new caps. T950 is at 44% estimated context: keep supporting material on demand.

### G12 | T952 | Kind 5 — draft accepts sanitized credential queries, but task explicitly requires rejection

**Evidence:** `kit/prompts/T952.md:9,11` requires rejection of decoded credential-bearing parameters, conflicting duplicates, unreviewed options, and no DB override. `docs/handoff/drafts/TESTS-BSAC/bsac_b04_command_args.rs.txt:53–71` accepts either a command without a sentinel or a fixed error; it allows a query password moved to PGPASSWORD. Its twelve tests (:73–108) cover three credential forms and a userinfo control, not duplicate/conflict, unknown-option or target override checks. `app/recovery/src/restore.rs:243–277` uses the builder for psql, pg_dump and pg_restore, with distinct admin/backup URL purposes.

**Why it fails:** a sanitizer that silently drops or migrates a forbidden query credential can pass the draft while violating the explicit reject policy. An allowed option might override the disposable target without containing the sentinel. A proof against only one restore command can miss another subprocess using the original URL.

**Smallest plan change:** preserve the initial seam-only red-before-fix phase; then strengthen the nine query vectors to require fixed rejection, not merely no sentinel. Add decoded key duplicates/conflicts, unreviewed options, query database/connection target overrides and positive allowlisted non-secret options with exact destination DB. Test all production builders used for export, monthly dump/restore/psql and operator drill; use non-spawning helpers that are the actual builders, not replicas. Assert userinfo password solely in isolated child PGPASSWORD and preserve environment clearing. No process/version probe or real DB URL in the vectors. B04 remains BLOCKED/unrun until the seam is extracted; do not present it as a reproduced run.

### G13 | T953 | Kind 1 / 5 — provider cancellation requires a reachable durable retry mechanism and adapter proof

**Evidence:** `kit/prompts/T953.md:9,11` requires uncertain provider state to create a durable cleanup/retry obligation. `app/payments/src/charge.rs:141–190` creates and records an intent but does not have such an obligation; `app/payments/src/payment_hold.rs:111–117` delegates a local end operation to `end_pick`. The existing `IntentStripe` trait (`app/payments/src/charge.rs:67–90`) is implemented by many prior tests, e.g. `tests/integration/tests/auto_confirm.rs:126`, `app/server/tests/confirm_route.rs:151`. The stand-in route only accepts `confirm|stand_in_authenticate` (`stand_ins/server.py:478–480`). T953's owns lacks stand-in files, and no new retry registration/schema path is authorized. `docs/handoff/drafts/TESTS-GATEC2/confirm_get_ended_intent.rs.txt:644–647` explicitly leaves remote cancellation and uncertain retry BLOCKED.

**Why it fails:** ending the local row can pass the red while leaving the provider intent open; a newly enqueued kind without registration is durable but never processed. A required trait method breaks existing unowned fake implementations; a default that reports success without a provider call is worse. The existing stand-in cannot validate a real cancel request. A lost provider response requires idempotent reconciliation, not a blind repeat that can cancel a valid charging/succeeded intent.

**Smallest plan change:** approve a concrete payment-owned retry state/handler and composed registration seam; identify whether the existing queue plus intent row can encode the obligation or whether a migration is needed. If new files are necessary, authorize them before claim. Use a fail-closed compatible trait extension or separately ordered harness changes for existing fake implementations, never a success-no-op. A stand-in HTTP cancellation contract needs a separately scoped harness task for `stand_ins/server.py`, `stand_ins/stripe.py` and its owned contract test if required; a local fake tests policy but does not verify production HTTP endpoint/body/idempotency. Prove one cancel or recognized already-terminal outcome, durable retry after failed/unknown response and worker reopen, and no cancellation of a live/charging/succeeded intent. Keep late success reconciliation and POST/off-session behavior unchanged.

### G14 | T953 | Kind 5 — repeat GET is sequential and local closure is weaker than the required concurrent remote proof

**Evidence:** `docs/handoff/drafts/TESTS-GATEC2/confirm_get_ended_intent.rs.txt:636–662` checks local intent state and a sequential two-GET control; :644–647 acknowledges missing remote cancel. `app/payments/src/charge.rs:155–189` reads before provider creation and uses ON CONFLICT at insertion; the fixed provider key is at :163. `TESTS-GATEC2/run-results-on-main.txt:24–34` establishes the one local-red and five controls, not the new cancellation contract.

**Why it fails:** concurrent GETs can both initiate create; DB dedupe and provider idempotency are distinct. Local row closure and zero confirm count don't prove zero provider cancellation of a valid intent or successful remote cleanup. A failed cancellation followed by another GET can erase the outstanding obligation if it is not durable.

**Smallest plan change:** extend the owned fake with separate create-call and distinct-created-intent counts, cancel attempt count, remote state and deterministic barriers for two simultaneous GETs and end-before/after creation. Assert one provider intent identity (allow multiple same-key requests if contract permits), one effective cancellation, no secret or charge/release, and one durable pending cleanup after uncertain failure. Resume real retry and ensure eventual terminal state; include valid live, charging/succeeded and existing POST/auto-confirm controls. Never weaken the original local-red assertion.

## 3. Anchors only (not separate gaps)

| Task | Anchor / preserve |
|---|---|
| T942 | D-6304 at `docs/decisions.md:3205`; narrow handyman ruling in CR-QJCL/RULINGS.md:5. Corrected Q02 red replaces fixture failure. |
| T943 | `app/picks/src/confirm.rs:142,203` separates live pick from stored Confirm. `app/adapters/src/license_sources.rs:17–28` is the existing source trait. |
| T944 | `app/quotes/src/api.rs:407–565` is the accepted read model; `app/quotes/src/quote_facts.rs:73–99` is the existing facts reader. Q05 draft :295–370 checks selected facts and both languages. Existing `tests/integration/tests/accepted_quote_email.rs:331–333` is the no-email control; preserve it, do not edit it. Q04 tie vectors must use persisted shown_number, not UUID order. No extra ownership demonstrated. |
| T945 | `app/intake/src/purge.rs:217–262` distinguishes Settled from durable Waiting. T925 goal specifies payment/pick/job/member order where applicable. |
| T946 | `app/privacy/src/purge.rs:448–476` is the existing explicit-delete transaction, not a substitute for intake row deletion. |
| T947 | D-6322/D-6325 at `docs/decisions.md:3213,3216`; T862's implementation is not present in snapshot, so no stale source line assigned to it. Current owns includes E02 test and 0232 migration. |
| T948 | `app/intake/src/purge.rs:265–268` is D-5553; R06 remains an accepted residual. R04 is now in scope by D-6323 despite historical goal wording. |
| T949 | `app/messaging/src/models.rs:250–262` is ordinary atomic claim; `app/messaging/src/replay_sent.rs:297,336` is mark-replayed-sent seam. D-6325 assigns 0233. |
| T950 | `app/server/src/chat_codes.rs:275–296` already supplies a trusted-IP extension when specified; `app/intake/src/limits.rs:134–167` has existing Arizona window calculation. |
| T951 | `app/recovery/src/restore.rs:57–58,338–343` shows five-entry list and UPDATE/DELETE-only check. Existing draft's three bad grants and clean control are appropriate red/green vectors. Require the inventory pin to compare against an independently derived reviewed migration/module-contract list rather than echo the same new constant. Include inherited/effective privilege behavior; no extra scope demonstrated. |
| T952 | `app/recovery/src/backup.rs:83–104,117–160`, `app/recovery/src/restore.rs:189–219,243–277`, `app/recovery/src/service.rs:128–139`: separate builders and version probe. No directly matching TD row is required by the prompt. |
| T953 | D-6305 at `docs/decisions.md:3206` assigns GET only; T746 remains POST scope. `app/payments/src/charge.rs:141–190` is the create/insert seam, not evidence of a remote cancel. |

## 4. Cross-task checks and limitations

### Graph and ownership

The exact supplied `kit/tasks.json` validates with **894 tasks, 0 errors** (see bundled validator output). T237 entry starts at `kit/tasks.json:38846`; all twelve new IDs T942–T953 are direct prerequisites. T943 and T944 depend on T942; T945 depends on T942 and T925; T946 → T947 → T948 follows the privacy sequence (arrow here means earlier to later, each later task waits for the earlier); T950 waits for T943/T945/T946/T948/T949; T951 waits for T949; T952 waits for T951/T949; T953 waits for T942/T943/T946 and T746. No missing edge among these explicit dependencies demonstrated by the validator or direct owned-file review. It does not validate semantic admission completeness or prove that any branch is actually merged.

T943's `app/server/src/lib.rs` is a shared composition path, as explicitly ruled in D-6323 (`docs/decisions.md:3214`); do not mistake its omission from `owns` for a prohibited edit. T945/T943 need not be serialized solely by the shared file, but compose against the latest main and avoid overlapping edits there. New scope from G01/G02/G07/G13 must be passed through the validator again, including earlier owners and T237 reachability. T947 and T949 migration paths have been renumbered to 0232/0233; old goal-list names are historical under D-6325. No collision is established for the current planned names. T947 owns the E02 regression file; it is not an unowned test edit. T948 owns the now-compiling R04 regression file. Existing earlier tests are read/preserved; if required changes are outside the task or belong to unfinished earlier owners, route through the prescribed harness mechanism.

### Ahead-written test evidence ledger

| Task / vector | Archived evidence | Preflight status |
|---|---|---|
| T942 Q02 | TESTS-GATEC2 main 1829596 :3–22; 4 red, 2 green, no charge and page assertion | Confirmed reported assertion reds; old TESTS-QJCL Q02 fixture failures superseded. Direct submit persistence still needs proof (G03). |
| T942 Q03 | TESTS-QJCL main d808b92; 1 red, 4 green | Reported run matches expected positive handyman failure. Log does not include panic body; exact failure assertion cannot independently be verified. |
| T943 Q01 | TESTS-QJCL; 4 green | Pure pins only; actual production routes BLOCKED as declared. |
| T944 Q04/Q05 | TESTS-QJCL; Q04 2 red/1 green, Q05 3 red | Names and totals match required regression areas; log lacks assertion bodies, so cannot independently distinguish all failures from fixture/setup. |
| T945 R01 | TESTS-RETENTION :3 onward; 3 red/3 green, panic lines 193,233,252 | Reported assertion locations align with draft; release liveness unrun. |
| T946 R02 | TESTS-RETENTION; 2 red/1 green, panic lines 377,401 | Reported deletion/download assertions; hold/legal-evidence proof incomplete. |
| T947 R03 | TESTS-RETENTION; 1 red/1 green, panic line 225 | Correct explicit-delete photo row/object assertion. |
| T947 E01/E02/E03 | TESTS-FENCE/run-results-on-T862.txt:3–49, head 4131c45 | E01 6 red/2 green; E02 6 red/1 green; E03 2 red/2 green. T862 head, not main; no assertion bodies for E02. |
| T948 R05/R04 | TESTS-RETENTION; R05 1 red/4 green; run-results-r04.txt:3–11 main 1829596 R04 1 red/1 green | Repaired R04 run supersedes original compilation failure; R05 red location matches draft. R06 intentionally excluded. |
| T949 B01 | TESTS-BSAC/run-results-on-main.txt:3 | Summary reports 2 red/1 green; **no per-case transcript in package**. Cannot independently verify exact assertion failures. |
| T950 B02 | same :3 | Summary reports 6 red/2 green; no per-case transcript. Prior provisional caps approved by D-6322. Exact failure reasons cannot independently verify. |
| T951 B03 | TESTS-BSAC :6–21 | 3 red/1 green; failing location :195 in test, with caught panic noise in audit vector. Preserve the clean control; no new run made. |
| T952 B04 | TESTS-BSAC :3 | BLOCKED, not run. Twelve vectors need seam before red-first. |
| T953 GET | TESTS-GATEC2 :3,24–34, main 1829596 | 1 red/5 green. Log notes seven `.await` fixes and alternate historical test filename. Actual supplied draft has awaits at :643,658,671 etc.; use the owned name `confirm_get_ended_intent.rs`. No remote cancel result yet. |

The run logs are historical overseer evidence, not executions reproduced in this review. Where the brief asks to confirm every red's exact reason, the missing B01/B02 individual outputs, Q03/Q04/Q05 panic bodies and E02 assertion details prevent that stronger claim. Before claim obtain the detailed original logs or rerun unchanged on the appropriate base; do not reinterpret setup failures as verified defects. Re-run each relevant draft on the actual dependency-landed base, including T862/T925 and other intervening changes. A red that becomes green may be a fixed dependency or a bad fixture; inspect the result and preserve the meaningful regression pin.

### Context and budgets

Recorded build context percentages for T942–T953: 34, 29, 23, 44, 32, 34, 21, 26, 44, 16, 21, 36. T945 and T950 are one percentage point below the 45% limit. These are recorded estimates, not measured runtime token consumption; read acceptance-pointer drafts and large shared files only on demand. The original PLAN-GATEC estimate for T942/T943/T945 was 650 changed lines and T947 780, while the current ceilings are 600. D-6239 excludes unchanged copied test lines, not corrections or production changes. Scope changes from this review may require splits or an explicit ruling; do not promise the 600-line budget is sufficient. T953's 400-line ceiling should also be rechecked once retry/cancellation scope is settled.

**Limitations:** no runner state, merge ledger, actual main checkout, full raw CI logs, new database/provider runs or proof of post-dependency compilation. This is a targeted static preflight, not a full line-by-line audit of every file in the 4,905-entry package. Exact future caller implementations cannot be determined from missing unmerged source; the concrete gaps above should be resolved against the landed dependencies. No product source, plan or existing tests were modified. No changes to fixed policy are authorized by this report.
