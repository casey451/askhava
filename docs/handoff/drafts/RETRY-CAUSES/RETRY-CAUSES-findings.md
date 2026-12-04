# RETRY-CAUSES — three-pass findings

Source: supplied RETRY-CAUSES.zip only; state snapshot updated 2026-11-30 19:11:24 UTC. No live GitHub data or outside sources used.

## Verdict (3 lines)
- **23 plan gaps, 22 external CI failures, 16 reviewer findings**: 61/73 (83.6%) recorded failed-attempt endings fall into these three classes, on best-evidence classification (ledger below).
- **95 observed failed/requeued work events across 52 tasks**, of which 73 have terminal failure history, five are same-attempt resyncs and 17 are unnumbered interruptions with stale-lease evidence; do not bill all 95 as full retries.
- **Priority: claim-time contract closure, shared CI incident containment, deterministic test isolation and concrete review vectors — not weaker reviews or blanket reruns.** The package already contains several late-window fixes; instrument and enforce them before adding new mechanisms.

## Class table

### Counting contract
- The brief says “last 7 days (Nov 23 to Nov 30)”; inclusive UTC date labels span eight calendar dates, with Nov 30 partial. Primary cohort: terminal requeue/block transition on Nov 23 00:00 UTC through snapshot, regardless of start date. Also report strict trailing 168 hours ending at snapshot below. No future portion of Nov 30 is assumed.
- Scan every dated `state/PROGRESS.md` line for each task transition `IN_PROGRESS` or `MERGE_PENDING` → `QUEUED` or `BLOCKED`. Exclude manual `BLOCKED -> QUEUED` (administrative recovery), new tasks, ordinary `DONE`, initial claims, current ongoing work. Multi-task log rows counted per task. A resync is not a new charged attempt; `runner/cycle.py` D-891 explicitly preserves attempt number. `runner/state.py:369–400` records dead/expired leases and requeues without incrementing attempts.
- Match each exit to the task's as-yet-unmatched history ending after its preceding exit and no later than this exit. All 78 non-success history rows matched uniquely; 73 terminal failures and 5 resyncs. Seventeen exits lack a corresponding completed history row; all have task-level `stale_leases`, but exact expiry versus dead session is not known. State history end is often worker hand-in time, not final CI verdict. Do not match by nearest timestamp or use last_failure as a per-attempt log.
- `state.json` has 182 history endings dated Nov 23–30: 103 `done`, 35 `check_failed`, 20 `QUEUED`, 18 `BLOCKED`, 5 `resync`, 1 `MERGE_PENDING` (T890). `QUEUED`/`BLOCKED` alone do not establish a cause or charge; no per-attempt free marker is present in these rows. The main denominator below is recorded failed-attempt endings, not an invoice.
- Assign one primary class per event; prefer attempt-specific decision/requeue `was` over task-level last_failure and check summaries. A confirmed impossible scope outranks resulting CI/reviewer symptom. Unknown is retained rather than treating any red as own code. Some same-task earlier failures have an explicitly labelled inference, not certainty. The classification is reproducible from the event ledger.

| Primary cause | Recorded failed endings | Share | All exit events incl. interruptions/resync | Strict trailing 168h failed endings |
|---|---:|---:|---:|---:|
| Plan gap | 23 | 31.5% | 23 | 18 |
| CI red — external | 22 | 30.1% | 22 | 13 |
| Reviewer findings | 16 | 21.9% | 16 | 11 |
| Runner / hand-in | 3 | 4.1% | 25 | 3 |
| CI red — own code/test | 4 | 5.5% | 4 | 4 |
| Budget / turn overrun | 0 | 0.0% | 0 | 0 |
| Other / cause unknown | 5 | 6.8% | 5 | 3 |
| **Total** | **73** | **100%** | **95** | **52** |

Every count is backed by the row-level ledger (Appendix A and CSV). Five resyncs: T712 L10129, T732 L10869, T518 L11395, T849 L11456, T865 L11820. Seventeen interruptions are separately marked in the ledger. Strict rolling boundary uses transition time, not worker completion. No observed recorded attempt has a proven budget/turn-overrun primary cause; this is not proof there were none among dead sessions.

### By review area

Use **current** `repo/kit/tasks.json` `review_areas` for each task. Multi-label: an event counts in every assigned area, not fractional or additive across areas. Historical plan revisions may have changed labels. These are review obligations, not an accusation against a particular reviewer.

| Review area | Plan | External CI | Review | Runner | Own CI | Budget | Unknown | Failed total | All exits |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| accessibility | 5 | 4 | 3 | 1 | 2 | 0 | 1 | 16 | 18 |
| compliance | 5 | 2 | 2 | 1 | 0 | 0 | 1 | 11 | 13 |
| docs | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 1 |
| harness | 14 | 3 | 7 | 0 | 2 | 0 | 1 | 27 | 31 |
| licensing | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 4 | 4 |
| money | 9 | 4 | 0 | 0 | 1 | 0 | 0 | 14 | 21 |
| privacy | 14 | 13 | 7 | 2 | 2 | 0 | 3 | 41 | 58 |
| recovery | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 1 |
| security | 15 | 16 | 5 | 2 | 3 | 0 | 3 | 44 | 61 |

## Top 10 tasks by wasted attempts

Rank by recorded failed endings; ties by sum of history worker/reviewer token fields on failed rows, then ID. Tokens are **recorded transcript counts**, not billed tokens, and may include repeated cached input; do not multiply by API price. Successful final work may reuse earlier work. All-exit counts show additional operational churn.

| Rank | Task / slug | Failed | All exits | Primary class mix | Failed-row token fields (M) | PROGRESS.md lines |
|---:|---|---:|---:|---|---:|---|
| 1 | T849 / clock-composition | 5 | 8 | Plan gap 5 | 43.94 | 11370, 11419, 11456, 11487, 11494, 11588, 11621, 11711 |
| 2 | T886 / reviewer-doc-only-fix | 4 | 4 | Reviewer findings 3, CI red — own code/test 1 | 17.47 | 11982, 12014, 12026, 12056 |
| 3 | T222 / journeys-full-variants | 3 | 3 | Reviewer findings 3 | 136.25 | 10434, 10471, 10656 |
| 4 | T734 / business-leave-served | 3 | 3 | Plan gap 3 | 44.25 | 11492, 11551, 11574 |
| 5 | T730 / update-email-sends | 3 | 4 | Plan gap 2, CI red — external 1 | 38.77 | 10187, 10254, 10261, 10402 |
| 6 | T716 / intake-order-trade-questions | 3 | 3 | Other / cause unknown 1, Plan gap 2 | 36.61 | 10188, 10229, 10251 |
| 7 | T820 / data-download-contents | 3 | 6 | Other / cause unknown 1, Runner / hand-in 1, CI red — external 1 | 28.04 | 10966, 11023, 11120, 11231, 11292, 11531 |
| 8 | T657 / portal-form-error-fields | 3 | 3 | CI red — own code/test 1, Runner / hand-in 1, CI red — external 1 | 14.25 | 11289, 11408, 11497 |
| 9 | T714 / text-confirm-link-session | 3 | 3 | CI red — external 3 | 8.94 | 10336, 10362, 10376 |
| 10 | T121 / security-startup-supply | 2 | 3 | Plan gap 1, CI red — external 1 | 21.07 | 10085, 10314, 10428 |

T121 wins the two-failure tie by recorded tokens; other two-failure tasks appear in the ledger. T849's five failed rows total 43.94M recorded tokens here, whereas D-6034 says about 51M over five attempts: different accounting/coverage, not silently reconciled. T222 is the largest recorded failed-row token total in this cohort, despite T849 leading by count. Investigate its J1 scope and long review loops first if tokens rather than attempts are the objective.

## Root patterns

### 1. Plan gap — 23 failed endings
**Pattern:** the acceptance criterion exercises a pre-existing consumer, route, fixture, enum or contract that the task cannot legally change. A path existing on main does not make it writable. More instructions or a better model cannot repair an impossible ownership scope. Cross-cutting tests expose shared time/rate-limit state too late.

- T849 (L11419, L11487, L11494, L11621, L11711; D-5955, D-5978, D-5998): app-clock composition exposed J1 in the wrong Playwright project; J3 seeds licence checks using DB time rather than the app clock; moving J1 to late exhausted the shared real-time IP send budget. Five recorded failures plus a resync and two interruptions. D-6034 subsequently splits fixtures into T890 and served checks into T891.
- T716 (L10229, L10251; D-5606/D-5617): count and send use different trade/job-type seams; a short first text can survive an under-age purge if there is no job yet. Required fixes in previously unowned `cards_out.rs` and `conversation.rs`. Earlier CI at L10188 is deliberately unknown, not counted as this gap.
- T881 (L11780; D-6035; `state.json` requeues): acceptance requires `stopped`/`blocked` WIP kinds to validate, but `kit/state_schema.json` only allowed `review`/`plan_gap`; schema was outside owns. Existing test expectation was also not superseded.

### 2. CI red outside task — 22 failed endings
**Pattern:** a baseline security advisory or unrelated shared-test failure was charged to the current task. Green on one head/run is not evidence against an intermittent failure or a newly published advisory. Preserve the review verdict and reproduce the failed test on the exact base before asking another model to rebuild.

- T121 attempt 3 (L10314), T646 attempt 1 (L10282), T714 repeated exits (L10336, L10362, L10376): D-5613/D-5638 diagnose RUSTSEC-2026-0594 in cookie 0.18.2 on main. D-5638 records patch to 0.18.3 and clean audit; the allowed unmaintained warnings are not the vulnerability. T121 and T730 requeue `was` preserves the audit failure even though their `last_failure` shows an earlier plan gap.
- T819 (L10402), T649 (L10592): D-5715 traces a J1 keyboard test to fragment-navigation focus on body after Go back. T846 fixes focusability of the target and asserts focus, rather than allowing wrong Tab order. The same failure signature is retained for other tasks (ledger). T819's other CI red remains unknown.
- T820 attempt 3 (L11292), T657 attempt 3 (L11497), T749 (L11650): D-5889/D-5954 diagnose whole-page substring `990` matching random CSRF/UUID/token data. Test the semantic price value and storage effect without weakening the no-double-action requirement (T811). D-6068 identifies the analogous random substring issue in T884's unrelated privacy test.

### 3. Reviewer findings — 16 failed endings
**Pattern:** acceptance examples miss semantic and negative boundaries; fix rounds may solve reported examples but leave a neighboring case. Documentation promises can drift from actual implementation. Reviewer rejection is doing useful work: move precise checks earlier, retain independent review.

- T886 (L11982, L12014, L12026; D-6091): doc-only classifier failed on executable rustdoc, unusual JS line terminators, nested template literals and Rust C raw strings. Scope narrowed to Markdown; the next CI red (L12056) is separately own-test plus external advisory (D-6094), not another review rejection.
- T879 (L11725; D-6020): `.github/workflows/flake-run.yml` discarded Playwright's exit via `|| true`; a simple planted failed command could have caught that before review.
- T917 (L12339; `last_failure`): later reviewer found quadratic scan on repeated age-like text (reported 395 s for 50k chars) and retention of seven phone digits as an age list. Make complexity and privacy invariants executable and adversarial. No claim that the still-running retry has fixed them. T898 (L12279) similarly missed hedged age expressions despite earlier preflight.

## 5 changes (ranked)

Ranking is by **illustrative historical attempts addressable per brief window**, not measured future savings. Treat these as a replay backlog, not additive forecasts; many fixes shipped late in this window. Conservative planning range is zero to the number of cited candidate endings, conditional on actually preventing each failure. A 168-hour rate can be computed by filtering the ledger. Prefer small fail-closed additions to the existing system; do not start five new large harness projects.

### 1 — Make explicit write-contract closure a pre-claim blocker (up to 18 candidates)
**Files:** `repo/scripts/plan_health.py`, `repo/scripts/validate_tasks.py`, `repo/kit/tasks.json` (structured task fields), `repo/kit/prompts/TEMPLATE.md`, focused validator tests. Reuse `check_path_rules`/`check_ownership` for explicit `required_edits`, `changed_contracts`, `affected_tests` with `supersedes` references; require a writable path for each explicitly required edit, a named predecessor if that edit is deferred, and reject an acceptance check that depends on a later task. Do not infer write intent from every mentioned file. Initially report ambiguous consumers; block only exact proven ownership/contract mismatches. Require a disposition for each high-confidence symbol/pin/page warning. Compare against exact main tree and plan hash before claim. Rule should distinguish fixture-only edit from changing an assertion.

**Replay targets (18):** T121 L10085; T716 L10229/L10251; T730 L10254/L10261; T836 L10521; T119 L10639; T801 L10790; T305 L10793/L10805; T799 L10960; T612 L11228; T856 L11352; T734 L11492/L11551/L11574; T862 L11585; T881 L11780. Some require human/Fable to name the missing seam; no guarantee static heuristics can discover it. D-6020/D-6021 already mandate preflight/splitting; this makes the exact closure enforceable rather than relying solely on prose. Test replay on pre-fix task plan snapshots when available (not reconstructed from today's already-fixed plan).

### 2 — Make flaky test isolation + D-6074 replay coverage explicit (up to 14 candidates)
**Files:** `repo/runner/chance_rerun.py`, `repo/runner/github_env.py`, `repo/tests/` existing chance-rerun tests; owner-specific `repo/tests/a11y/j1_keyboard.spec.ts`, `repo/tests/e2e/j3.ts`, `repo/app/server/tests/action_links_route.rs`, `repo/tests/integration/tests/link_reply.rs`, `repo/tests/integration/tests/help_requests.rs`. Much of this is already done or planned (T846, T847, T811, T907, T908). Verify rather than duplicate. Maintain a small ledger of confirmed fingerprints and owning fix tasks, exact head/base and run IDs. Re-run failed jobs at most once on the same reviewed SHA under existing strict completeness and ownership requirements; if still red, retain normal fail-closed handling. For deterministic test repairs, assert exact semantic fields or associated rows, isolate seeds and rate-limit buckets, and keep existing substantive assertions.

**Replay targets (14):** T819 L10402, T649 L10592, T804 L10734, T410 L10808, T826 L10983, T815 L10996 (J1); T741 L10930, T590 L10933 (J3); T732 L10835 (random PIN); T802 L10883, T820 L11292, T657 L11497, T749 L11650 (td_sec_44); T884 L11940 (scrub test). These are addressable outcomes, not evidence that every historic run satisfies the current rerun parser or would turn green. Fix underlying tests first.

### 3 — Check dependency-audit baseline freshness before costly claims (up to 8 candidates)
**Files:** `repo/runner/cycle.py` claim path, `repo/runner/github_env.py` audit/check retrieval, `repo/.github/workflows/backup-runner.yml` or dedicated audit workflow and `repo/kit/runner.json`. Run the same pinned audit policy against current main and resolved lock before Rust claims when advisory DB revision or lock changes; record baseline SHA, lock hash, DB revision, command status. Cache only that complete identity. Shared confirmed failure holds affected claims/hand-ins without charging a new worker; queue a security-approved remedy. Resume only after fresh audit success and normal full head CI. Never ignore or downgrade an advisory to save tokens. A new advisory after claim remains possible; add a second shared-incident check at failure.

**Replay targets (8):** T646 L10282/L10343, T121 L10314, T714 L10336/L10362/L10376, T653 L10343, T730 L10402. D-5613/D-5638; some earlier audit attributions inferred. T886 L12056 is NOT counted here: own test was independently red. Existing ancestry smoke is not a fresh advisory check. Confirm network failure vs vulnerability; no auto-ignore.

### 4 — Enforce early full-suite checkpoint for cross-cutting tasks (up to 5 candidates)
**Files:** `repo/scripts/plan_health.py`, `repo/runner/cycle.py`, `repo/.github/workflows/backup-runner.yml`, `repo/kit/tasks.json`, `repo/kit/prompts/TEMPLATE.md`; test fixtures `repo/tests/e2e/playwright.config.ts`, `repo/tests/e2e/keyed.ts`, `repo/tests/e2e/j3.ts` and `repo/tests/e2e/j1_homeowner.spec.ts`. D-6020 already states early E2E; D-6034 splits T849; enforce structured `cross_cutting` classification with checkpoint evidence on first core change and both projects, before expensive polishing/review. Match proof to commit and environment; do not weaken final smoke. Enumerate app/DB/real time and shared rate-limit state. Repeated same plan gap triggers split decision, not another blind claim. This saves late work even when it does not eliminate a first failed attempt.

**Replay targets (5):** T849 L11419/L11487/L11494/L11621/L11711. The first early run can still fail; realistic eliminated attempts fewer than five. The 18 candidates in #1 exclude T849 to avoid double counting. T849's no-history lease interruptions are not charged-attempt savings.

### 5 — Machine-check review traps before the first reviewer (up to 5 candidates)
**Files:** `repo/.github/workflows/backup-runner.yml`, `repo/kit/prompts/TEMPLATE.md`, `repo/scripts/prehandin.sh`, task-specific regression fixtures in `repo/tests/` or the owning crate. D-6020/T883 already adds workflow exit-code checklist: require planted fail propagation for shell/CI tasks, executable-vs-doc classifier refusal cases for provenance changes, adversarial and bounded-work vector tests for privacy parsing. Use small deterministic tests, not blanket model escalation. T917 complexity test should count bounded operations or use an appropriately generous timing ceiling under controlled conditions; include long adversarial input and preserve phone-redaction invariants. Reviewer still evaluates entire initial change and all required security boundaries. No DOC-ONLY shortcuts for executable comments.

**Replay targets (5):** T879 L11725, T886 L11982/L12014/L12026, T917 L12339. T898 hedged age cases are an additional follow-up, not counted because complete language coverage cannot be guaranteed by a generic checklist. The D-6091 Markdown-only restriction removes much of T886's lexical risk; do not reimplement a Rust/JS lexer just for this feature.

### Operational follow-through (separate from five ranked changes)
Instrument the 17 unnumbered interruptions and five same-attempt resyncs. The token savings could be material, but the archive cannot quantify them. Preserve WIP only under current safety scanning and provenance rules; never bypass PII scanning to save tokens. For each worker/session record an immutable terminal reason, attempt sequence, lease release cause, base/head/CI run IDs, usage and charge flag. T865 L11829 is a recorded provenance failure: require worker transcript proof before hand-in, never manufacture commit provenance. T820 L11120: check actual free space on build and llvm-cov volumes, run the same coverage scope as CI and budget enough time before starting. T657 L11408: record baseline vs branch smoke and exact timeout.

## Existing checks that missed

| Existing check / rule | Why it did not prevent these failures | Required follow-through |
|---|---|---|
| `scripts/plan_health.py` docstring (a–f), `check_task` 202–212; `runner/cycle.py` `plan_health_pass` 2382+ | Hard checks are context, cited-path existence/ownership, dependency status. An existing path can pass read checks even if task must modify it. Pin, symbol and page checks are report-only, not returned by `check_task`. T881/T305/T734. | Explicit required-write and resolved-contract metadata; do not block on ambiguous heuristics. |
| `scripts/validate_tasks.py` `check_ownership`, `check_reads`, `check_size`, `check_harness_order` | Validates declared graph and ownership, not transitive semantic impact or missing declared edits; T716/T730/T801. | Assert consistency of declared required writes, contract consumers and tests; preserve ordering and protected paths. |
| D-2859 plan gap/plan-fix requeue; D-6020 second-gap split; D-6021 pre-claim split threshold | Historically reactive; new split rule approved Nov 28 after T849's repeated failures, and pacing estimate can be far below actual usage. T849 now split by D-6034. | Track repeat-gap count and required split decision before further claim; no blind new attempts. |
| `kit/prompts/TEMPLATE.md` steps 2–3, 89/98: smoke, prehandin, Ally; `runner/cycle.py` hand-in and merge checks | Gate catches failures after costly implementation; Ally can be handed in if unrelated or skipped due missing tool/timeout, and local tests may differ in shared environment. T819/T649/T820. | Same-head proofs, early full E2E for cross-cutting, preserve required CI. |
| D-6074/D-6086, `runner/chance_rerun.py` `decide`, `runner/github_env.py` `_due` / rerun paths | Existing bounded retry requires complete log, changed-file list, untouched failure locations and leaf checks. T908 is DONE and `kit/runner.json` `chance_rerun=true` in snapshot; not deployed for most earlier events. Cannot assume dependency audit or missing logs qualifies. | Replay historic failure fixtures, validate actual rerun rate and fail closed on ambiguity. Do not re-propose mechanism as absent. |
| D-498 red-main containment; `kit/runner.json` `smoke_ancestry_reuse=5`; `runner/cycle.py` `_ancestry_reuse` | Green ancestry is scoped to trees and prior proofs; a new advisory or probabilistic test can invalidate apparent baseline health. T121/T646/T714. | Fresh audit identity and shared-incident containment; no weakening nightly or smoke. |
| D-4720 WIP continuation; D-6023/D-6042 expanded keep and continuation; `runner/wip.py`, `runner/cycle.py` | `wip_skipped` recorded for protected workflow paths and PII scanner matches (T834, T886, T917); D-5998 says T849 a5 was never pushed. New WIP expansion is late-window, not a reason to bypass safeguards. | Measure reuse and record reason; use safe WIP proofs only. |
| D-6020/T883 workflow checklist, D-6173 `delta_review=true` | Checklist added after T879; delta review trial applies only after findings round and still needs full new-head approval. It does not prevent a missing initial negative vector. T917 demonstrates adjacent defects after fixes; do not infer delta trial caused them. | Add concrete negative vectors; preserve full fallback, independent review, revert rule. |
| `runner/state.py:369–400`; `runner/cycle.py:2904+` `_history_entry`, `_free_marks` | Lease release keeps evidence but no attempt row; history stores generic status, not immutable root-cause text; check snapshots can differ from final failed log. | Add immutable terminal event with `charged`, `event_kind`, `attempt_uuid`, root-cause evidence and exact CI run IDs, even for free releases. |

## Can't tell

- Exact root cause of five failed endings (T716 L10188; T819 L10362; T410 L10757; T802 L10835; T820 L11023). Earlier full CI output not retained; task-wide later failure is not proof. Other rows explicitly marked inferred may change on original log recovery. T657 L11289 probable own test is not a verified counterfactual.
- Why each of the 17 lease interruptions occurred (deadline, canceled job, API failure, runner crash, state race, other); stale lease is evidence of interruption, not causal diagnosis. No full per-session logs/transcripts supplied. Cannot rule out budget/turn limits in these events.
- Actual billed token cost, dollars or weekly future savings. State records worker/reviewer transcript token fields, not per-attempt billing; some prior retros use different scopes. The ledger's recorded failed-row total is 631,994,419 tokens, including repeated inputs, and is not a verified waste invoice. There are no reliable token counts for unnumbered interruptions.
- Exact historical plan/review-area snapshots and branches for all attempts; archive is a single repo snapshot, not a Git history. Cannot assert every proposed validator would have blocked the historical task or that current mitigations would have saved a particular attempt. No live CI or full Rust suite was run for this retrospective.
- No assurance all failures are represented in state/PROGRESS; a process dying before writing either could be absent. Date-window ambiguity is disclosed and both counts provided. The 95 events are all **observable** qualifying exits in this package, not all possible actual work losses.

## Three-pass verification record

1. **Accounting:** parsed all dated transition rows; reconciled 78 failure/resync history rows against 95 qualifying exit events; no unmatched history in cohort, no duplicate (task, log line). Separated 17 no-history interruptions and five same-attempt resyncs from 73 failure endings. Checked the T890 MERGE_PENDING exclusion.
2. **Root causes:** checked last_failure, requeues.was/reason, checks, ownership, and decisions for contradictions. Corrected T121/T730 external audit attribution instead of using stale plan gap; separated T886's dual-cause final CI from its reviewer findings; treated unknown earlier reds separately. Identified T849's split, T908's active rerun, and later policy fixes.
3. **Prevention and reconciliation:** checked live-in-snapshot code and switches against proposed changes, retained all CI/review/privacy guards, cross-tabulated current review areas, calculated alternate trailing-168h cohort, validated class counts, ranked by failed rows, reconciled all 95 ledger rows against exact PROGRESS lines. No code or plan changes made.

## Appendix A — complete event ledger

Codes P plan; X external CI; R review; H runner/hand-in; O own CI; B budget; U unknown. `—` = no completed history, not a charged attempt. Each entry gives the exact `state/PROGRESS.md` line; CSV includes literal log text and recorded usage. Reasons refer to `state/state.json` task or `repo/docs/decisions.md` IDs unless otherwise indicated. All dates UTC.

| Log line | Date/time | Task | Attempt/result | Class | Evidence / rationale |
|---:|---|---|---|---|---|
| 10085 | 11-23T00:03:27Z | T121 | 2 / BLOCKED | P | D-5574: SEC-010 missing form ownership and scope. |
| 10129 | 11-23T01:52:20Z | T712 | 1 / resync | H | D-891 same-attempt resync; conflict in server CLAUDE.md. |
| 10157 | 11-23T03:19:47Z | T834 | 1 / QUEUED | R | T834 attempt 1 review failure inferred from two successive findings histories; exact first report missing. |
| 10187 | 11-23T04:34:26Z | T730 | — / interruption | H | Log-only interruption; stale_leases; no charged history. |
| 10188 | 11-23T04:34:58Z | T716 | 1 / check_failed | U | Checks red; earlier CI log missing; later plan gaps do not prove this CI cause. |
| 10195 | 11-23T04:57:03Z | T834 | 2 / QUEUED | R | T834 final review: unused GATED and absent workflow assertions. |
| 10229 | 11-23T06:48:28Z | T716 | 2 / QUEUED | P | D-5606 explicitly identifies attempt-2 review: count/send seam outside owns. |
| 10251 | 11-23T08:17:24Z | T716 | 3 / BLOCKED | P | D-5617: under-13 pre-ZIP purge misses stored first text. |
| 10254 | 11-23T08:20:17Z | T730 | 1 / QUEUED | P | D-5617 earlier review and next block: email-only previous-notice reader outside owns; inferred. |
| 10261 | 11-23T08:25:49Z | T730 | 2 / BLOCKED | P | D-5617 and requeues[attempts=2]: quote_text_sent.rs not owned. |
| 10282 | 11-23T09:19:14Z | T646 | 1 / check_failed | X | D-5613 explicitly attributes T646 attempt 1 to cookie advisory; history final check list differs. |
| 10306 | 11-23T10:28:58Z | T666 | 1 / QUEUED | R | T666 reviewer: withdrawn quote state and carded path not covered. |
| 10314 | 11-23T10:57:51Z | T121 | 3 / check_failed | X | D-5638 explicitly identifies T121 attempt 3; requeue was dependency audit. |
| 10336 | 11-23T11:33:14Z | T714 | 1 / check_failed | X | T714 requeue D-5638; first Checks failure likely same advisory, prior raw log missing. |
| 10343 | 11-23T11:50:51Z | T646 | 2 / check_failed | X | D-5613 / last_failure dependency audit; same advisory window. |
| 10343 | 11-23T11:50:51Z | T653 | 1 / check_failed | X | T653 dependency audit last_failure in D-5638 window; unrelated crate advisory. |
| 10362 | 11-23T12:30:51Z | T714 | 2 / check_failed | X | T714 D-5638 requeue and consecutive Checks failures; inferred. |
| 10362 | 11-23T12:30:51Z | T819 | 1 / check_failed | U | History says Ci/Checks failure; D-5715 identifies Ally failure on task but cannot securely attribute both attempts. |
| 10376 | 11-23T13:10:49Z | T714 | 3 / BLOCKED | X | T714 requeue attempts=3 explicitly restores advisory-lost attempts; no checks on last history, same head as attempt 2; inferred repeated external block. |
| 10402 | 11-23T13:58:30Z | T730 | 3 / check_failed | X | T730 requeue D-5640: CI failed only RUSTSEC-2026-0594. |
| 10402 | 11-23T13:58:30Z | T819 | 2 / check_failed | X | D-5715 and last_failure: J1 fragment focus failure on unrelated branch. |
| 10428 | 11-23T15:12:06Z | T121 | — / interruption | H | Log-only stale lease interruption. |
| 10434 | 11-23T15:38:17Z | T222 | 1 / QUEUED | R | T222 review after fix round; earlier exact findings unavailable; inferred. |
| 10470 | 11-23T17:54:05Z | T745 | — / interruption | H | Log-only stale lease interruption. |
| 10471 | 11-23T17:54:34Z | T222 | 2 / QUEUED | R | T222 reviewer: false journey evidence and remaining findings. |
| 10485 | 11-23T19:03:07Z | T649 | — / interruption | H | Log-only stale lease interruption. |
| 10485 | 11-23T19:03:07Z | T745 | — / interruption | H | Log-only stale lease interruption. |
| 10521 | 11-23T20:40:10Z | T836 | 1 / BLOCKED | P | D-5682: five-lanes concurrency test outside owns contradicts goal. |
| 10551 | 11-23T22:41:03Z | T737 | 1 / check_failed | O | T737 Ally target edge /owner/ai; task serves that route; attribution inferred from failing route. |
| 10592 | 11-24T00:30:42Z | T649 | 1 / check_failed | X | D-5715 J1 keyboard failure unrelated to T649. |
| 10623 | 11-24T01:29:35Z | T813 | — / interruption | H | Log-only stale lease interruption. |
| 10639 | 11-24T02:36:36Z | T119 | 1 / BLOCKED | P | D-5716: missing fake homeowner number in keyedEnv; dependencies added. |
| 10656 | 11-24T03:00:05Z | T222 | 3 / BLOCKED | R | T222 requeue D-5836 after repeated reviewer findings; scope rewrite also needed; inferred primary review. |
| 10688 | 11-24T04:56:44Z | T656 | 1 / QUEUED | R | T656 review: stale hidden-field header comment. |
| 10696 | 11-24T05:03:57Z | T779 | — / interruption | H | Log-only stale lease interruption. |
| 10734 | 11-24T07:31:25Z | T804 | 1 / check_failed | X | T804 Ally last_failure J1 keyboard; D-5715 signature. |
| 10757 | 11-24T08:43:07Z | T410 | 1 / check_failed | U | T410 attempt 1 E2e red; last_failure describes later Ally, not this attempt. |
| 10790 | 11-24T10:59:56Z | T801 | 1 / BLOCKED | P | D-5848: existing consent-text assertions outside ownership contradict CON-005. |
| 10793 | 11-24T11:07:35Z | T305 | 1 / check_failed | P | T305 Ally; D-5792 identifies impossible template fixes; inferred same root for attempt 1. |
| 10805 | 11-24T11:41:53Z | T305 | 2 / BLOCKED | P | D-5792: three served templates outside owns; reviewer-confirmed. |
| 10808 | 11-24T11:51:15Z | T410 | 2 / check_failed | X | T410 Ally J1 keyboard last_failure; D-5715 signature. |
| 10835 | 11-24T12:39:27Z | T732 | 1 / check_failed | X | D-5785: random PIN coincides with unrelated number_end. |
| 10835 | 11-24T12:39:27Z | T802 | 1 / check_failed | U | Checks red but exact first log missing; later td_sec_44 does not prove first cause. |
| 10869 | 11-24T14:20:36Z | T732 | 2 / resync | H | D-891 same-attempt resync; docs/architecture.md conflict. |
| 10883 | 11-24T14:53:35Z | T802 | 2 / check_failed | X | T802 last_failure td_sec_44 random substring; D-5889 mechanism. |
| 10930 | 11-24T16:28:52Z | T741 | 1 / check_failed | X | D-5795/D-5809: J3 pick expires on unrelated branch. |
| 10933 | 11-24T16:58:49Z | T590 | 2 / check_failed | X | D-5809 explicitly identifies T590 second attempt J3 flake. |
| 10947 | 11-24T17:49:05Z | T815 | — / interruption | H | Log-only stale lease interruption. |
| 10960 | 11-24T18:30:58Z | T799 | 1 / BLOCKED | P | D-5837: Spanish required wording conflicts with forbidden wording test. |
| 10966 | 11-24T18:38:26Z | T820 | — / interruption | H | Log-only stale lease interruption. |
| 10983 | 11-24T19:24:31Z | T826 | 1 / check_failed | X | T826 Ally J1 keyboard; D-5715 signature. |
| 10996 | 11-24T19:40:14Z | T815 | 1 / check_failed | X | T815 Ally J1 keyboard; D-5715 signature. |
| 11023 | 11-24T20:24:31Z | T820 | 1 / check_failed | U | T820 Coverage failure; earlier exact error not retained. Later partial coverage below floor is not proof of this CI red. |
| 11096 | 11-25T00:00:30Z | T123 | 1 / QUEUED | R | T123 reviewer: inaccurate owner guide route links. |
| 11120 | 11-25T01:30:17Z | T820 | 2 / QUEUED | H | T820 hand-in time passed, disk full during coverage; direct last_failure. |
| 11228 | 11-26T18:35:41Z | T612 | 1 / BLOCKED | P | D-5864: first-screen test impossible on CI fonts without unowned site.css change; reviewer also had findings. |
| 11231 | 11-26T18:54:46Z | T783 | — / interruption | H | Log-only stale lease interruption. |
| 11231 | 11-26T18:54:46Z | T820 | — / interruption | H | Log-only stale lease interruption. |
| 11245 | 11-26T19:56:57Z | T848 | — / interruption | H | Log-only stale lease interruption. |
| 11288 | 11-26T22:08:02Z | T309 | — / interruption | H | Log-only stale lease interruption. |
| 11289 | 11-26T22:08:38Z | T657 | 1 / check_failed | O | T657 J3 fails sign-in; likely own new spec consumes IP password quota; inference from last_failure and same branch smoke. |
| 11292 | 11-26T22:12:38Z | T820 | 3 / check_failed | X | D-5889 explicit T820 attempt 3 td_sec_44 chance red. |
| 11352 | 11-27T02:15:07Z | T856 | 1 / BLOCKED | P | D-5918: replies.rs raw chat path outside owns. |
| 11370 | 11-27T03:19:50Z | T849 | — / interruption | H | Log-only stale lease interruption. |
| 11377 | 11-27T03:36:50Z | T612 | 2 / QUEUED | R | T612 reviewer: animation recorder ignores transitions. |
| 11395 | 11-27T04:39:52Z | T518 | 1 / resync | H | D-891 same-attempt resync; server lib.rs conflict. |
| 11408 | 11-27T05:11:53Z | T657 | 2 / QUEUED | H | T657 stopped without edits after start smoke exceeded ~20 minutes; possible own spec issue not proven. |
| 11419 | 11-27T05:37:35Z | T849 | 1 / check_failed | P | D-5978 explicitly identifies attempt 1 J3 seed date mismatch; unowned fixture changes. |
| 11456 | 11-27T07:44:43Z | T849 | 2 / resync | H | Same-attempt resync; T849 resyncs[attempt=2] server lib.rs conflict; red E2e secondary. |
| 11487 | 11-27T09:03:55Z | T849 | 2 / check_failed | P | D-5955 shared clock leakage and missing LATE entry; attribution inferred for attempt 2. |
| 11492 | 11-27T09:14:07Z | T734 | 1 / QUEUED | P | T734 outside ownership business_leave.html; later reviewer confirms; first exit inferred. |
| 11494 | 11-27T09:16:19Z | T849 | 3 / BLOCKED | P | D-5955 plan-fix requeue after attempt 3 block. |
| 11497 | 11-27T09:19:17Z | T657 | 3 / check_failed | X | D-5954 explicit T657 attempt 3 td_sec_44 chance red. |
| 11531 | 11-27T10:58:49Z | T820 | — / interruption | H | Log-only stale lease interruption. |
| 11533 | 11-27T11:15:43Z | T867 | 1 / check_failed | O | T867 coverage floor in owned unreachable_refund.rs: 86.36 < 87.0. |
| 11551 | 11-27T12:41:27Z | T734 | 2 / check_failed | P | D-5972 and T734 last_failure: unowned business_leave template, secondary E2e uncertain. |
| 11574 | 11-27T13:10:42Z | T734 | 3 / BLOCKED | P | D-5972 confirmed plan gap on blocked attempt 3. |
| 11585 | 11-27T13:22:10Z | T862 | 1 / BLOCKED | P | D-5972: homeowner portal download composition outside owns. |
| 11588 | 11-27T13:29:18Z | T849 | — / interruption | H | Log-only stale lease interruption. |
| 11621 | 11-27T16:03:45Z | T849 | 4 / check_failed | P | D-5978 explicitly identifies attempt 4 J3 seed date mismatch. |
| 11650 | 11-27T17:09:46Z | T749 | 1 / check_failed | X | T749 last_failure td_sec_44; task only changes templates. |
| 11711 | 11-28T04:41:14Z | T849 | 5 / BLOCKED | P | D-5998 explicit attempt 5: per-IP quota exhausted in late project. |
| 11725 | 11-28T05:51:32Z | T879 | 1 / QUEUED | R | T879 review: // true masks Playwright error; D-6020. |
| 11773 | 11-28T12:52:22Z | T857 | 1 / QUEUED | R | T857 review: guard is per request, not per contact; D-6041. |
| 11780 | 11-28T13:07:03Z | T881 | 1 / BLOCKED | P | D-6035/T881 requeue: wip.kind schema outside ownership; obsolete test assertion. |
| 11820 | 11-28T18:28:53Z | T865 | 1 / resync | H | T865 history resync (same attempt), provenance/merge issue. |
| 11829 | 11-28T19:34:26Z | T865 | 1 / QUEUED | H | T865 review_missing D-3728: unproven worker-made decision commit; D-6041 attributes retry to runner/overseer. |
| 11940 | 11-29T09:12:29Z | T884 | 1 / check_failed | X | D-6068 explicit T884 unrelated scrub test random substring. |
| 11982 | 11-29T15:05:16Z | T886 | 1 / QUEUED | R | T886 first source-comment review failed; D-6091 records three source-comment review failures; exact first finding missing. |
| 12014 | 11-29T17:37:28Z | T886 | 2 / QUEUED | R | T886 review: indented Rustdoc code block accepted as docs-only. |
| 12026 | 11-29T18:20:22Z | T886 | 3 / BLOCKED | R | T886 requeue D-6091 was: JS line breaks, nested literals, Rust C raw string classification. |
| 12056 | 11-29T21:42:42Z | T886 | 4 / check_failed | O | D-6094/T886 requeue: own new Python test chance red plus independent new advisory. Primary own test; dual cause. |
| 12242 | 11-30T14:12:31Z | T898 | — / interruption | H | Log-only stale lease interruption; no completed attempt record. |
| 12279 | 11-30T15:38:51Z | T898 | 1 / QUEUED | R | T898 second reviewer: age hedge forms not recognized. |
| 12339 | 11-30T18:32:30Z | T917 | 1 / QUEUED | R | T917 reviewer 2: quadratic scan and phone-digit retention. |

End of review. Companion CSV contains the same 95 entries with literal log evidence and multi-label review areas.
