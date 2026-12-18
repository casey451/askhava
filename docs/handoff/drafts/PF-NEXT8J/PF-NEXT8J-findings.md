# PF-NEXT8J — independent pre-flight plan-gap review

**Base:** supplied main snapshot `576fe9a` (per README_REVIEW_BRIEF.md:22). **Review:** static repository and draft inspection, dependency closure computation, prior run-log inspection. No new Rust, PostgreSQL, Playwright, coverage or CI runs; no repository changes. No external sources. `OK` means no blocking plan gap demonstrated on this snapshot, not a green hand-in. `GAP` includes deficient required test proofs that can be repaired in owned paths; these are distinguished from changes requiring an overseer ruling.

## 1. Disposition

| Task | Disposition |
|---|---|
| T746 | GAP I01, I02 |
| T657 | OK — retained branch check required |
| T920 | OK |
| T902 | OK |
| T864 | GAP I03, I04 |
| T858 | GAP I05 |
| T906 | GAP I06, I07 |
| T891 | GAP I08 — hard specification blocker |

**Order of intervention:** I08 needs a plan ruling before claim; I01 needs an explicit test/composition decision; I02 is a money-path scope decision. I03–I07 are primarily test-proof and baseline repairs, not reasons to widen product scope indiscriminately.

## 2. Findings

### I01 | T746 | Kind 5 — ahead-written money tests bypass required composition

**Evidence:** `kit/prompts/T746.md:9,11` requires the new Confirm press cases through the assembled router. `app/server/src/release_sink.rs:87` fixes `StripeHooks` to `StripeWebhook<StripePayments, PickReleaser>`; `app/server/src/lib.rs:128,135,548,748` uses that concrete composition. `docs/handoff/drafts/TESTS-6/confirm_press_ended.rs.txt:637–657` constructs `confirm_routes(route).layer(from_fn(security_headers))` directly with `FakeStripe`, not `build_router`. The limitation is explicitly recorded in `docs/handoff/drafts/TESTS-6/TESTS-6-HANDOFF.md:33`.

**Why it fails:** the supplied test exercises real handler logic and release sink, but not assembly; the reported 4 pass/3 red on main does not resolve the coverage mismatch. A green test can satisfy the handler's behavior while missing miswiring in the composition root. Further, `confirm_press_ended.rs.txt:778–785` tests the deadline rather than directly proving the stored emergency flag on each path; the latter is a stated acceptance requirement. The two checks are related, but not identical.

**Smallest plan change:** explicitly authorize the generic served route + real production sink as the money race proof, and require a separate assembled-router wiring check; alternatively require an in-process HTTP Stripe fake using the existing concrete adapter pattern (`app/server/tests/safe_mode_release_once.rs:310–317`) in the owned test file. No product seam is demonstrated necessary. Specify the observable emergency invariant (direct fixture read of `payments.pick_intent.emergency` after GET and after POST, or an explicitly approved equivalent). Retain the deadline and ordinary-job negative control. Keep the existing assembled `job_answers_shown.rs` tests. Do not weaken the 95% branch coverage target.

### I02 | T746 | Kind 5 — GET intent-open race omitted from broad money acceptance (scope ruling)

**Evidence:** `kit/prompts/T746.md:9` orders cleanup after `confirm_and_pay` in `confirm_once`; `:11` says a pick ended before its intent was stored gets exactly one late-success refund. The GET path independently opens an intent at `app/portals/src/confirm_pay.rs:1446–1476`, specifically `:1473`; the POST path is `:1930–1959`. The supplied `confirm_press_ended.rs.txt:660–670` deliberately skips the preceding GET to make POST the first opener. `docs/handoff/drafts/T746.md:75` records the residual GET window.

**Why it fails:** the required POST cleanup does not execute for a GET-only intent creation. The broad acceptance could be read to cover both openers; the named implementation and proof cover only POST. This is a demonstrable scope/proof mismatch, not evidence of a completed charge without a POST. No new runtime reproduction is claimed.

**Smallest plan change:** rule whether GET-created intents must be reconciled as well. Prefer explicitly requiring the same ended-pick reconciliation after GET `open_intent` returns (including errors, where applicable) and a GET-only close-during-create test proving intent termination; retain the existing late-success/refund proof for POST. Both `confirm_pay.rs` and `confirm_press_ended.rs` are owned. If GET reconciliation is deliberately deferred, narrow the acceptance to the POST race and record the residual window as a separate task. Do not hide it under a passing POST test.

### I03 | T864 | Kind 5 — raw replay-cap test is only an empty-input test

**Evidence:** `kit/prompts/T864.md:9` explicitly requires counting raw `Posted.said` lines before truncation (D-6036(d)), and missing, empty and over-cap input must request the description. `app/site/src/chat.rs:53,215–225` defines the 20-line cap and currently filters and truncates; `:230–233` serializes `us`/`you` lines. `docs/handoff/drafts/TESTS-5/web_dispatch_zip.rs.txt:382–394` passes only `Some("")` to the normalized API and explicitly leaves raw 20/21-line and us-only boundaries blocked.

**Why it fails:** a green test would not distinguish correctly rejecting an oversized raw POST from silently accepting its final 20 lines, or ignoring malformed lines before applying the cap. This matters because the hidden replay field is untrusted. It is not an ownership impossibility: `chat.rs` is owned.

**Smallest plan change:** extend the ahead-test instruction to require private unit tests in owned `app/site/src/chat.rs` at the raw boundary (missing, empty, exactly 20, 21, malformed lines, us-only, and overlength descriptions); test that earlier safety/age words cannot be lost by truncation. Keep the in-process integration cases. If a served POST is required rather than a unit boundary proof, authorize a new specifically owned served test path; do not modify an earlier-owned Playwright spec. Run both projects of the existing web-chat spec as already directed.

### I04 | T864 | Kind 5 — the ahead safety/rollback proof does not cover the full persistence contract

**Evidence:** `kit/prompts/T864.md:9,11` requires fresh-only replay, no new request/record/queue on an age hit, no persistence of a cued address or stated name on 911 replay, and rollback of a failed replay. `app/privacy/src/scrub_context.rs:30–34,50–65` shows `read_inbound_for` has durable side effects including newly stated names, audited reads and counts, all transactional. `docs/handoff/drafts/TESTS-5/web_dispatch_zip.rs.txt:311–324` checks name and description absence but acknowledges an absent `privacy.conversation_email` table rather than proving all relevant address effects; `:327–337,343–360` check no request and outbox but omit explicit consent-record checks. `:315–321` takes the 911 outbox baseline after replay and compares it without an intervening operation. `docs/handoff/drafts/TESTS-5/TESTS-5-HANDOFF.md:40–44` records the missing proofs.

**Why it fails:** the existing assertion cannot catch a replay-generated homeowner outbox row, because it compares two post-replay reads. Also, using the required transactional scrubber and then committing a safety result without rolling back its new-name writes would violate the explicit no-persistence rule. A green normalized test is insufficient proof of the replay boundary.

**Smallest plan change:** amend the ahead-test checklist, within the owned integration test, to compare pre-code vs post-code outbox delta allowing exactly the existing opening-consent effect, check actual consent rows and address persistence paths, and separately test the fresh, attached and already-verified early-return branches. In implementation, run safety/age detection before a durable keep, or use a savepoint to discard scrubber side effects on the stop path while preserving any authorized opening effects. Do not change the privacy crate or invent a table. Reconcile the exact new API after predecessors land. This is a missing-proof finding, not a requirement to redesign all age-stop behavior in T864.

### I05 | T858 | Kind 5 — early refusal does not prove late-render rollback

**Evidence:** `kit/prompts/T858.md:9,11` requires a failed render before commit to roll back and a retry to re-show the current question from durable markers, with no stored replay response (D-6091). `docs/handoff/drafts/TESTS-5/web_chat_order_steps.rs.txt:428–452` inserts conflicting SMS consent, expects `IntakeError::UnknownRequest`, removes the conflict, then asserts one photo marker. `docs/handoff/drafts/TESTS-5/TESTS-5-HANDOFF.md:55` expressly notes the guard may refuse before rendering.

**Why it fails:** an early refusal before any write and a genuine failed render after applying a marker both produce the same tested result. The supplied case is useful as a refusal control, not proof that a transaction rolls back applied state on render failure. A faulty implementation that commits state before rendering can pass this fixture.

**Smallest plan change:** require a deterministic late-failure injection in the owned web dispatch/order-step test, after a marker or answer write and before commit, then prove the write is absent and the exact retry writes it once. Prefer a test-only fault in owned code or a disposable DB fixture; if the landed API offers no such seam, request explicit authorization before changing an unowned path. Retain the early-refusal control separately. Do not claim card release timing inside a single turn solely from `:299–304` (turn-boundary task count); the actual card-out observation remains T860's.

### I06 | T906 | Kind 5 — paid-other-request race checkpoint not demonstrated

**Evidence:** `docs/handoff/drafts/TESTS-1/age_stop_races.rs.txt:285–305,321–325` drives an uncommitted AwaitingConfirm→PaymentPending move, then always waits for B's lock; `:170` panics on timeout. The overseer's `docs/handoff/drafts/TESTS-1/run-results-on-main.txt:5` records `no observed wait` for precisely `td_int_65_a_job_on_another_request_turned_paid_is_left`. T906's prompt (`kit/prompts/T906.md:9,11`) leaves PaymentPending/Connected on other requests alone and requires no-sleep race proof.

**Why it fails:** this observed red is not a product assertion failure. The checkpoint may never be reached, including if the predecessor already classifies the other job as exempt. Simply deleting the wait makes the race nondeterministic. Since T899 is not in the archive's completed claim base, the final cause cannot be established here.

**Smallest plan change:** mark this vector as an unresolved harness checkpoint, not a reproduced regression. After T899 lands, force and observe the intended wait on the job's cancellation transition (e.g. a test-only trigger/lock barrier and backend-specific `pg_locks` evidence), then release the other transaction and assert PaymentPending survives without an alert. If the stop correctly skips the job before that checkpoint, separate the already-exempt control from a driven MovedOn re-read vector. Preserve the 10-second deadline and no sleeps.

### I07 | T906 | Kind 5 — red-before requirement is overbroad at the T899 claim base

**Evidence:** `kit/prompts/T906.md:11` groups “lock-race cases” as failing on main; `docs/handoff/drafts/TESTS-1/age_stop_races.rs.txt:191–232` includes both closer/stop orders, separate from the begin-job race. `docs/handoff/drafts/T906.md:173–174` explains that T899's already-closed stop behavior is expected to make the closer-order cases pass; T906 waits on T899 (`kit/tasks.json:59109` entry; `kit/prompts/T906.md:9`). The archived pre-T899 run is not the claim baseline.

**Why it fails:** a literal requirement that all lock races fail before T906 contradicts the predecessor behavior T899 is meant to establish. This is a prospective acceptance ambiguity, not a verified post-T899 result. The tests are still valuable invariants and must not be sabotaged to manufacture a red baseline.

**Smallest plan change:** specify the begin-job race and driven MovedOn/retry cases as red-before/green-after. Classify the closer orders and order_dispatch race as parity controls if verified green at the actual post-T899 base. Run and record the real baseline. State the retry arithmetic explicitly: one initial attempt plus `JobStatus::ALL.len()` retries (the supplied sequence assertion at `age_stop_races.rs.txt:362` counts attempts minus one). If the overseer intends total attempts instead, amend the TD and test together before claim.

### I08 | T891 | Kind 1 / 5 — hard contradiction between actual ledger time and required test

**Evidence:** `kit/prompts/T891.md:9,11` demands the actual charge booked after advancing application time 100 days exist in the ledger at that advanced instant and be excluded from the real-month CSV. The only owned file is `app/server/tests/clock_composition_portal.rs` (`kit/tasks.json:58713` entry). `app/payments/src/charge.rs:708–732` calls `write_evidence(..., at)` and then creates a `LedgerEntry` with no timestamp. `:764–785` writes the supplied time to `charge_evidence.charged_at`. `app/payments/src/ledger.rs:301–317` omits `recorded_at` from INSERT, and `migrations/0090_payments_ledger.sql:21` defaults it to database `now()`. `app/payments/src/reconcile.rs:1018–1019` filters by ledger `recorded_at`; `app/server/src/business_portal.rs:356–369` computes the month from the portal clock. T849's draft specifically preserves DB ledger time (`docs/handoff/drafts/T849.md:9,81`). The supplied T891 test actually asserts the opposite of current acceptance: `docs/handoff/drafts/TESTS-5/clock_composition_portal.rs.txt:370–388` requires the real-month ledger charge present. The draft preflight warning is at `docs/handoff/drafts/T891.md:5–13`.

**Why it fails:** advancing a Rust application clock cannot advance PostgreSQL's transaction timestamp. The charge evidence is advanced; the ledger charge is real-time and belongs in the real-month CSV (subject to month rollover). This is not a defect in the portal, and T849's planned clock wiring does not resolve the ledger timestamp conflict. The supplied test can go green only by silently using different acceptance semantics. Requiring the same actual ledger charge to be future-dated needs out-of-scope money changes.

**Smallest plan change:** amend T891 goal and acceptance to require (1) advanced charge evidence, (2) real-dated actual ledger charge included in the real-month CSV, (3) a distinct fake future-dated ledger fixture for the same business excluded from real-month CSV and positively present in an advanced-month statement. Compare the real CSV against exact ledger rows, using distinct job/charge identities. Approve the test-only synthetic fixture explicitly. Keep release scheduling, session sweep and rate-limit proof unchanged. Do not change the immutable ledger, alter its default or fake DB/system time. If the overseer insists on the same actual charge being future-dated, defer T891 and explicitly replan the payment ledger architecture; the current tests-only task cannot implement that.

## 3. Anchors only (not additional gaps)

| Task | Builder anchor |
|---|---|
| T746 | D-6117 already adds `business_actions.rs` and `.html`, orders after T657, and selects the actual job category. Do not reopen that fixed ownership finding. `app/intake/src/job_answers.rs:43–53,70–101` still chooses the most-matching bank set and returns IDs/codes, so use `jobs::api::job_facts` (`app/jobs/src/api.rs:39–40`, `job_facts.rs:19–23`) for labels and option wording. A shared-ID tie is not itself proof of lost rows. For a demonstrated stale/mixed ID loss, replan the reader rather than bypassing it with SQL. Preserve `ConfirmFacts` literals in `tests/integration/tests/confirm_terms.rs:89` and `tier_pick_pages.rs:364`. |
| T657 | `kit/prompts/T657.md:9,11`: D-5954 is verification-only on the retained branch after T811; the snapshot has no retained branch. Check that existing ahead tests and implementation are already present before copying anything; do not recreate/rebase or edit action_links_route. `TESTS-3/run-results-on-main.txt:4` reports 2 green, 4 red units on an older main; E2E unrun. `app/quotes/src/tests/mod.rs` is explicitly shared (`kit/tasks.json:104`), not an ownership gap. |
| T920 | `tests/e2e/webserver.ts:115` removes inherited ASKHAVA variables; `:143–169` is the right keyed environment and `:258–260` passes it to worker/keyed web only. The quoted cite at `:143` is the function signature, unchanged by the one-line addition, so D-6286 is not triggered. Verify the proposed fictional number is distinct on claim base and run the off→file→on served check in the run log, then restore/dispose. No new spec is owned. |
| T902 | `backup-runner.yml:65` checks out the repo before the helper would run; `:188–193` keeps early cancelled/non-success exits; `:195–200` is the loop to replace. Preserve the existing `tests/test_ci_workflow.py:476` shell behavior and permissions at workflow `:57–60`. `TESTS-4/test_runner_merge_wait.py.txt:131–146,149–153,168–173` covers cap, empty list, failures and permissions. Check unreadable list/detail and helper outputs separately. |
| T864 | `app/site/src/chat.rs:491–516` does not currently pass replay to code check; `app/server/src/chat_codes.rs:160–180` is the transaction-owning `read_for` wrapper; use the caller's transaction instead as directed. `app/privacy/src/api.rs:72` exports the scrubber. The API registration files are shared. T801 owns the actual served switchover, not T864. |
| T858 | `docs/handoff/drafts/T873.md:76` specifies `page_warned` true only during an active page-warned hold, not after SAFE; T873/T874 are explicit deps. Re-anchor the actual public page variants after merge; no evidence here that a future name is wrong. Preserve the post-code homeowner baseline and test the design/skip markers. |
| T906 | `app/intake/src/models.rs:388–400` already provides a crate-private row-locking reader; owned `conversation.rs` can use it. `docs/handoff/drafts/T906.md:14` identifies the inverse web-turn lock order as logged gap H, deliberately not in scope. Do not add an ops→intake edge. `TESTS-1/run-results-on-main.txt:1` confirms the overseer already fixed static SQL lifetime errors; do not reintroduce the older `&str` helpers. |
| T891 | After the I08 ruling, re-anchor `build_router_with_clock` after T849, use the separate real/security clock, and preserve no product-code diff. `TESTS-5/run-results-on-main.txt:3` identifies the missing predecessor API, not a current product regression. |

## 4. Cross-task checks and limitations

- Computed transitive dependency closure from all 881 task records in `kit/tasks.json`. All overlaps between these eight are ordered: T657→T746 (`business_actions.html`); T864→T858 (`web_dispatch.rs`, `web_chat.rs`, `order_dispatch.rs`); T858→T906 (`conversation.rs`). No unordered overlap was found against the other entries in `kit/runner.json:25` claim_first either. This is a graph check, not live lane availability. README's eight-task ordering is treated as review scope; runner's actual claim_first is longer and does not literally contain every named task.
- Seven task `cites` arrays are empty; T920's sole cite is the stable `keyedEnv` signature (`kit/prompts/T920.md:67`). No self-rewriting cite demonstrated. Re-anchor narrative historical line references by symbol.
- No newly established prohibited dependency edge among the planned changes. The required library/API/test module registration paths are shared (`kit/tasks.json:89–143`); do not add them to owns or confuse shared documentation with unowned required writes.
- D-6239 (`docs/decisions.md:3165`) exempts copied unchanged ahead-test lines for every acceptance-pointer task. Earlier T864/T858/T746 draft budget warnings include those lines; they do not establish a current budget violation. Count all corrections and product/doc lines under the actual rule. Cannot measure final changed-line or branch coverage before implementation.
- Only the supplied main tree and archived run logs were available; no `.git` history, runner live state, retained task branches or CI artifacts were queried. The package cannot establish actual DONE state or the final APIs of T849/T899/T864/T873/T874. Baselines from the included run logs are historical, not new execution. No claim of exhaustive line-by-line audit of the entire repository or green suites.

**Verdict:** resolve I08 before T891; explicitly resolve the money scope and composition in I01–I02 before T746 (which gates T936). Repair the deficient proofs in I03–I07 before relying on the ahead-test acceptance. Proceed with T657, T920 and T902 when their dependencies and kept-branch checks allow. No existing passing assertion should be edited to accommodate these tasks.
