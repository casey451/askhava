# Laftly — TOKEN-STUDY three-pass review

**Snapshot:** 2026-11-30 10:45 UTC, not a live account reading. **Disposition:** proceed with the existing efficiency work, but change measurement and prioritize preventing retries. No repository edits or live Claude calls were made. Only the supplied archive was used.

## 1. Verdict

- The binding limit is the actual Claude weekly utilization (50% at the last reading), not the raw transcript token count or the runner's estimated 200M weighted-token budget.
- Across the recent Nov 29–30 reading window, 13 completed tasks consumed 18 percentage points including all other account activity: **1.38 points per completion**. The longer observed window is 1.27 points per completion. Neither is a lane-only price.
- At the observed one-lane pace, expect **about 30 additional completions** between the last snapshot and Dec 3 17:00 UTC; scenario range roughly 26–35, not a confidence interval. Time is likely the constraint at the latest pace, unless other usage accelerates.
- The largest opportunity is avoiding repeat failed attempts: 49.95% of recorded raw tokens over the last 14 days went to unsuccessful attempts. This is an exposure pool, not all recoverable waste.
- Keep Opus and independent full review for sensitive work. Do not trade safety coverage for token savings.

## 2. Pass 1 — accounting and capacity

### Table A. Calibration

All timestamps UTC. Intervals are `(start reading_at, end reading_at]` matched to `attempts.csv.ended`; `done` is the CSV's recorded success label, not a verified live merge timestamp. Raw includes worker + reviewer. Ledger is the change in `runner_week_tokens`. Points = 100 × utilization change. Last column is a **conditional residual** assuming the configured 200M weighted units correspond to 100 points, not measured non-lane share.

| Window (UTC) | Attempts / done | Lane raw M | Ledger Δ M | Utilization points | Points / attempt | Points / done | Conditional residual share |
|---|---:|---:|---:|---:|---:|---:|---:|
| Nov 27 06:46:44–Nov 30 10:45 | 52 / 30 | 239.410 | 33.090 | 38 | 0.73 | 1.27 | 56.5% |
| Nov 27 06:46:44–10:51:07 | 9 / 3 | 28.391 | 3.950 | 2 | 0.22 | 0.67 | 1.2% |
| Nov 28 02:06:49–Nov 30 10:45 | 30 / 19 | 106.284 | 16.037 | 29 | 0.97 | 1.53 | 72.4% |
| Nov 29 01:31:56–Nov 30 10:45 | 18 / 13 | 59.965 | 9.408 | 18 | 1.00 | 1.38 | 73.9% |
| Nov 29 18:21:05–Nov 30 10:45 | 9 / 8 | 32.021 | 4.965 | 9 | 1.00 | 1.13 | 72.4% |
| Nov 30 00:09:17–10:45 | 6 / 6 | 22.740 | 3.503 | 5 | 0.83 | 0.83 | 65.0% |

Conditional residual = `(observed points - ledger delta / 2,000,000) / observed points`. This uses an old placeholder, not a known provider quota conversion. The residual may contain overseer/helper work, lane controller work, timing/rounding, model/cache weighting mismatch, and usage not yet posted. Do not label it a verified non-lane percentage. Actual lane vs non-lane share cannot be identified with this dataset; no-lane windows or isolated role-metered runs are required. Nine reading-to-reading increases occurred with no ledger increment, including 45→47 points Nov 30 00:09–01:33 while the ledger held at 50,975,838 (not proof no lane was active; readings can precede final ledger posting). One point of endpoint-difference uncertainty if rounded to nearest hundredth; larger uncertainty from posting and other usage. For the 18-point window this alone means 17–19 points / 13 = 1.31–1.46 points per completion.

### Why raw tokens mislead

- `usage_by_task.json` (725 keys, not all represented in attempts): input 226,501; output 74,750,803; cache creation 296,507,807; cache read 10,045,636,554; total 10,417,121,665; cache reads 96.43%. Recent task IDs' lifetime totals are 96.38% cache reads (not a pure recent-attempt slice). Historical totals may contain pre-deduplication inflation; the export omits `usage_counting` markers.
- `repo/kit/pacing.json:17–22` weights cache reads 0.1 and input/output/cache creation 1.0; `repo/scripts/pacing.py:113–115,174–183` applies these weights. This is a local assumption, not evidence of Claude's actual pricing. Long window ledger/raw = 13.82%; latest main window = 15.69%. Raw 1M savings from cache reads alone = 0.1M local weighted units; 1M cache creation saved = 1M local weighted units.
- `runner/verify.py:127–180` deduplicates by message ID, not by task/attempt ID. `runner/cycle.py:2937–2958` aggregates roles and usage by task. Never deduplicate CSV rows by (task, attempt); 59 repeated pairs exist across the file, including T849 and T865 resyncs.
- The brief's 2.9M median matches recent first-success rows (2.908M), not all 771 rows (4.626M), nor all recent rows (3.506M). A median successful attempt excludes the cost of retries. Recent 73 attempts / 43 done = 9.663M raw per recorded completion; recent Nov 29–30 calibrated window = 4.613M.
- `scripts/pacing.py:126–159`: estimate is weighted, while efficiency log examples often compare to raw. Thus “6x underestimate” is not proven without same-unit comparison. For calibration, the cumulative usage numerator includes retries and reviewer work but `last_model` and estimated bytes are from the latest claim; mixing Sonnet-first/Opus-retry histories can bias the model-specific estimator. Preserve per-attempt measurements and compare weighted with weighted; separate first-attempt estimates from expected retry burden. `task_bytes` recursively totals directory paths, unlike `gen_prompts.py`'s scoped measurement; overlapping directories can double-count. Don't silently change the fallback ledger or caps.

### Capacity forecast

Latest comparable start Nov 29 01:31:56 to Nov 30 10:45 = 33.218 hours, 13 done = 0.391/hour (9.39/day). Remaining at snapshot = 78.25 hours. Time projection = 30.6 done. Quota projection = 50/1.3846 = 36.1 done (33.9 with configured 3-point headroom as a rough allowance, not a hard task cap). Min = about 30. Sensitivity: long window rate 30/76.0h implies ~31; higher 18-point interval cost plus 1-point rounding gives ~34 quota capacity before headroom, and a 15% slower pace gives ~26 completions. Faster clean Nov 30 pace does not guarantee sustained throughput; 35 is an optimistic scenario if pace improves and other spending remains moderate. At the user's later actual time no new utilization reading is supplied, so do not promise the same remaining amount. Five-hour rejected/100% real readings can still cause waits despite no configured five-hour budget (`scripts/pacing.py:338–363`, `kit/pacing.json:4–6`).

## 3. Pass 2 — drivers and waste

### Table B. Recent drivers (Nov 26 00:00 UTC onward)

73 rows, 48 distinct task IDs; 43 done rows; 48 attempt-number-1 rows, 32 done (66.7%). Each token column is a separate median in millions; medians do not add. First-try success is **among attempt-number-1 rows within that group**, not divided by retry rows. For outcome/attempt/fix rows with no first attempts use N/A. These are associations, not causal treatment effects. The `draft` field means a draft exists, not verified use at the time. Zero fix notes mean unknown unless independently confirmed.

| Factor | Group | n | Worker M | Reviewer M | Total M | First-try rate (n/n first rows) |
|---|---|---:|---:|---:|---:|---:|
| Outcome | First success | 32 | 2.168 | 0.740 | 2.908 | 32/32 |
| Outcome | First miss | 16 | 3.356 | 0.819 | 5.589 | 0/16 |
| Outcome | Retry number ≥2 | 25 | 3.038 | 1.039 | 4.077 | N/A; 11/25 done |
| Type | Build | 26 | 4.982 | 0.892 | 6.200 | 14/21 |
| Type | Harness | 45 | 2.355 | 0.796 | 3.141 | 17/25 |
| Type | Docs | 1 | 0.735 | 0.217 | 0.952 | 1/1 |
| Type | Cleanup | 1 | 0.400 | 0.209 | 0.609 | 0/1 |
| Model | Opus worker | 64 | 2.950 | 0.834 | 3.792 | 28/39 |
| Model | Sonnet worker | 9 | 1.313 | 0.529 | 2.324 | 4/9 |
| Effort | Low label | 5 | 1.222 | 0.433 | 1.734 | 3/4 |
| Effort | Medium label | 43 | 2.644 | 0.862 | 3.506 | 17/26 |
| Effort | High label | 25 | 4.971 | 0.885 | 5.983 | 12/18 |
| Budget lines | ≤150 | 11 | 1.313 | 0.258 | 1.734 | 9/10 |
| Budget lines | 151–300 | 21 | 2.469 | 0.825 | 3.141 | 14/16 |
| Budget lines | 301–500 | 18 | 3.663 | 1.310 | 5.849 | 1/9 |
| Budget lines | >500 | 23 | 6.382 | 0.843 | 7.472 | 8/13 |
| Context budget | ≤15% | 8 | 1.346 | 0.492 | 1.928 | 7/7 |
| Context budget | 16–25% | 26 | 3.049 | 0.844 | 4.089 | 14/19 |
| Context budget | 26–35% | 23 | 1.951 | 0.689 | 2.580 | 8/15 |
| Context budget | >35% | 16 | 7.535 | 1.212 | 8.665 | 3/7 |
| Draft | Exists | 27 | 2.452 | 0.825 | 3.098 | 8/16 |
| Draft | No | 46 | 2.841 | 0.842 | 3.792 | 24/32 |
| Fix notes | Positive | 2 | 3.216 | 1.349 | 4.565 | 2/2 |
| Fix notes | Zero / unknown | 71 | 2.644 | 0.821 | 3.506 | 30/46 |

**Important:** first attempt number is not necessarily the first execution (free resync/retry can reuse it). `draft=yes` for early rows including T734 before drafting began, so comparisons across the entire period are not valid intervention studies. Restricting to Nov 28 onward first-number rows: draft exists n=10, 36.5 median worker turns, 7/10 done, 3.119M total; no draft n=11, 42 turns, 7/11 done, 2.785M total. Turns reduction 13.1%, below the 20% criterion; total higher by 12%. Within harness: draft n=5, 36 turns, 5/5 done, 3.098M total vs undrafted n=10, 39.5 turns, 6/10 done, 2.459M total. Sample and selection confounding preclude a causal claim. Instrument actual draft read/anchor validation and draft preparation cost; do not count draft presence as usage. Effort is label only until T904 per supplied log; no treatment effect has been established.

### Cost drivers and turns

Spearman rank correlations with total tokens: worker turns 0.935, reviewer turns 0.639, budget lines 0.454, context_pct 0.289, budget files 0.286, attempt number 0.044. Turns are measured after execution and partly mathematically linked to tokens; use budget lines and risk as preclaim predictors, and turns as live risk indicators. First-number rows >500 lines median 9.424M total vs ≤150 lines 1.711M. The 301–500 group has an unusually poor first-try rate (1/9); inspect risk/task mix, not blindly lower line caps.

| Turns per recorded role/attempt | Worker n | Worker median raw tokens/turn | Reviewer n | Reviewer median raw tokens/turn |
|---|---:|---:|---:|---:|
| 1–10 | 0 | — | 12 | 28,387 |
| 11–20 | 5 | 26,666 | 28 | 44,069 |
| 21–40 | 23 | 45,266 | 23 | 44,460 |
| 41–60 | 19 | 60,085 | 7 | 46,273 |
| 61–100 | 17 | 83,297 | 1 | 63,677 |
| >100 | 8 | 97,800 | 0 | — |

Spearman turns vs average tokens/turn: worker 0.805, reviewer 0.553. Consistent with context growth, not a within-session trajectory (role totals combine agents). No transcripts by turn exist. The existing cap (`runner/budget.py:29–59`) is soft 8M/80 turns, hard 12M/110 turns, with task overrides; worker only, checked periodically (`backup-runner.yml:565`), not a hard provider-side limit. Existing workflow already launches **fresh foreground workers and reviewers** per fix round (`backup-runner.yml:559–564`), with a scoped fix handoff (561); a proposal to add that again is redundant. Test whether an earlier checkpoint on low-risk work helps, not a universal lower cap that forces unnecessary retries.

Prompt footprint: 846 generated T-number files; median 26,407.5 bytes (~6,602 tokens at 4 bytes/token), min 15,682, max 78,987. Root CLAUDE.md 6,633 bytes; 19 crate CLAUDE.md files total 93,248 bytes, not all loaded per task. `CLAUDE.md:5–11` also directs startup reading; preserve authority/safety rules (18–27). `scripts/gen_prompts.py:19–29,486–523` includes prompt and existing owned/read files in context estimate, and pastes requirements, tests, decisions, source lines and expert brain snippets. `kit/prompts/TEMPLATE.md:31–67` contains scope/spec/invariants. `context_pct` is a planning estimate, not actual live context or a prompt-only measurement. Tool outputs, diffs, drafts, environment/system messages and repeated reads may dominate; actual context per call unavailable.

### Reviewer cost and repeated rounds

Recent worker 345,821,948 (83.23%), reviewer 69,668,278 (16.77%), reviewer/worker = 20.14%; 43 done rows. Review is not the largest pool. The two positive fix-note rows T914 a1 (CSV line 771) and T911 a1 (772) consumed 1.325M and 1.374M reviewer tokens respectively. Notes and the log establish additional fix rounds missed by the CSV (T856 a2, T879 a1, T857 a1, T883 a1; T849 and T865 need careful attempt/resync separation). The efficiency log's five findings-round baseline values 1.26, 1.33, 2.12, 2.34, 4.01M give 2.12M median; clean reference examples 0.32–0.56M are selected examples, not a matched population. The additional round share is not identifiable without per-reviewer session counters. T857 a1 reviewer 4.012M exceeds its worker 3.281M; T865 a1/resync/a2 reviewer totals 4.373M, not all caused by review rounds.

Concrete cost paths:
- `repo/.github/workflows/backup-runner.yml:559–560`: fresh reviewer reads full diff against main and all changed-file diff plus surroundings, task specs; lower-model worker requires wrong-implementation test proof and elevated-risk counterexample. This repeats after each new head; no prior branch note or last failure passed.
- `:561–564`: scoped fresh worker runs fmt, workspace clippy, crate and integration tests, prehandin; after smoke/prehandin/proof holds, new worker and reviewer. `runner/github_env.py:2880–2904,2988+` runs full smoke on the fix head outside model. Avoid attributing every full test run to reviewer: worker and runner own much of it. Keep all gates.
- `BUILD_BRIEF.md:249–254`: independent review and separate copy review when applicable. `:472` and `.github/workflows/ci.yml:360–367`: named mutants in CI; reviewer manual mutation/counterexample probes evidenced by T911/T914 progress notes, not a universal requirement for every reviewer to run the entire mutation suite. T911 found a real missing guard test despite 78 passing tests; retain meaningful mutation proof.
- `backup-runner.yml:559` already supports tightly bounded doc-only reviewer edits; `runner/review_proof.py` is the gate. Do not expand to behavior-bearing prose or rules merely to save review tokens. T886 consumed four failed rows and one successful row while building this feature, so ROI must include implementation overhead.

### Waste: trailing 14 days ending Nov 30 10:35:05 UTC

594 attempts, 4,104,014,070 raw tokens; 358 done rows (358 unique IDs); unsuccessful 236 rows / 2,050,187,419 tokens (49.95%).

| Recorded outcome | Rows | Raw M | Share of all tokens | Median M |
|---|---:|---:|---:|---:|
| done | 358 | 2053.827 | 50.05% | 3.990 |
| BLOCKED | 80 | 540.546 | 13.17% | 4.919 |
| QUEUED | 53 | 534.221 | 13.02% | 6.937 |
| check_failed | 71 | 601.357 | 14.65% | 5.470 |
| resync | 32 | 374.063 | 9.11% | 9.187 |

All 771 `failure` cells are blank. Outcome is not cause. Cannot assign all BLOCKED to plan gaps, all check_failed to flaky tests, all resync to runner errors, etc. Use explicit evidence only:

| Cause | Evidence (CSV physical line, includes header) | Recorded raw M exposed, not fully recoverable |
|---|---|---:|
| Plan gaps | T849 a5 line 743; T881 a1 line 748; efficiency-log Nov 28 | 7.472 + 1.699 = 9.171 |
| Flaky test | T657 a3 line 722; T749 a1 line 739; td_sec_44 log | 4.101 + 0.609 = 4.710 |
| Runner proof/conflict | T865 a1 resync and requeue lines 750–751; log D-6041 | 7.637 + 2.238 = 9.875 |
| Failed post-hand-in suites | T734 a2 line 730; T849 a1 line 716 and a4 line 738; D-6028 | 39.323 + 20.300 + 13.547 = 73.170 |
| Genuine review finding | T879 a1 line 744; exit code/report/skipped result bug | 4.328 |
| Doc-only final finding | T857 a1 line 747; log | 7.292 |

These 108.55M of illustrative rows are not exhaustive, and the categories identify documented examples, not a reliable causal taxonomy. Do not add earlier T849 task totals to these amounts. Largest 14-day misses: lines 639 T222 a2 55.021M, 653 T222 a3 48.871M, 730 T734 a2 39.323M, 598 T675 a4 35.878M, 636 T222 a1 32.359M. The cause of each other row is not established by its status. T886 lines 760,762,763,764 total 17.473M on misses; successful a5 line 766 1.415M, task total 18.889M. Multiple retries need a real re-scope decision, not automatic another attempt.

## 4. Pass 3 — prioritized cuts and implementation guardrails

### Table C. Top five cuts

Scenario ranges, not experimental effect sizes. Use 9.663M raw per done as portfolio baseline for rank 1; other rows are **per applicable attempt** with 2.908M first-success median as a comparison unless a different denominator is stated. Do not add these estimates: they overlap; they are not guaranteed weekly quota savings. Cache-hit savings should also report weighted usage and observed account points. Implementation overhead and external preparation count in net ROI.

| Rank | Change | Evidence | Planning saving | Risk / guardrail | How to measure |
|---|---|---|---|---|---|
| 1 | Prevent avoidable retries: deterministic claim preflight, WIP preservation, enforce stop/re-scope after 2 fails, T888 runner-run suites, T887 checkpoints | Lines 716,730,738,743,748,750–751,760–766; `runner/budget.py:29–59`; D-6028 | Scenario: prevent 25–50% of recent unsuccessful-attempt pool (207.558M / 43 completions = 4.827M per done) → **1.21–2.41M/done (12.5–25.0%)** | Medium if excessive scope splitting/checks; never waive gates, preserve work and use code-owned tests | Raw/weighted/points and wall time per completion incl. retries; cause codes; first-pass suites and re-scope rate |
| 2 | T903: delta re-review for eligible low-risk changes only, with full-review fallback and verified head chain | Workflow 559–564; D-6060 log baseline 2.12M findings review | Target 1.5M vs 2.12M = **0.62M (~29% reviewer, 21% of 2.908M typical total)** per eligible findings attempt; portfolio rate unknown | High if scope misclassified; no delta-only safety/privacy/money/consent/security/licensing/recovery review; inspect dependents, changed tests, new base; always full independent final-head proof | Role/session counters and round ordinal; full shadow review pilot and discrepancy rate; revert for any missed defect |
| 3 | Trim duplicate session context and bound repetitive tool output; don't remove requirements or authoritative rules | `gen_prompts.py:19–29,486–523`; template 31–67; CLAUDE.md; role turn table | Scenario remove 3–6k repeated context tokens × ~45.5 worker turns = **0.14–0.27M (5–9%)** raw/clean attempt; additional avoided turns unquantified | Medium: exact spec/test IDs and safety invariants retained; cap noisy success output but surface all failures, proof lines and test counts | Per-call cache fields, tool output bytes, prompt fingerprint, turns, quality, wall time |
| 4 | Narrow Sonnet expansion to eligible tiny test-only harness work, per existing Fable ruling; Opus independent reviewer and retries | T907 line 759; ≤150-lines Opus n=7 median 1.814M vs Sonnet n=4 0.824M; T871/T857/T865 lines 741,747,750–751,756 | Observed contrast **0.99M (~55% of small-task Opus median)**; planning hypothesis 0.5–1.0M raw per moved tiny attempt, not a causal estimate; Opus-specific saving different | Medium; keep D-6041 exclusions, `check_models` unchanged; stop if first-pass or review burden worsens | Match task type, risk, lines, model, actual effort; all retries and reviewer costs; 6/10 guardrail plus quality |
| 5 | Wire T904 effort and run the existing controlled trial on allowed tasks, then retain only proven changes | Log D-6060/6061; current effort label rows only | Target 20% of 2.168M median first-success worker = **0.434M (~15% of typical total)** per applicable attempt; unproven; zero or negative if retries rise | Medium; no effort downgrade on sensitive work without separate approval; actual effort captured; revert on failed criterion | Matched crate/model/task scope, worker + reviewer weighted/raw total through merge, first-try rate and defects |

Ranking uses overall addressable opportunity and confidence, not raw per-eligible-task contrast alone. Sonnet and delta scope are small/unknown; rank 3 can apply more broadly. Rank 1's scenario is a sensitivity target, not a measured recoverable percentage.

### Existing rulings — reconcile before scheduling anything new

- T914 already appears `done` in CSV (line 771) and source has main dispatch (`backup-runner.yml:158–170`), target runner (`scripts/smoke.sh:127`) and timeout script (`scripts/test_timeout.sh:15–36`). The Fable note was written before completion. Do not schedule T914 twice. No post-change cohort establishes claimed 10 min saving; timeout can run ~2×(300+10) seconds, not exactly 600. The retry class includes status 137/124, which can also be explicit exit/signal statuses; record retry events separately and require proof that timeout-only behavior and child cleanup hold. This is a static risk, not a demonstrated regression. Keep test results and failures visible.
- T887 recorded done (line 768); cap implementation present. T888 notes exist but no finished attempt after it in this CSV; do not claim its savings are realized. T903/T904 trial not started per log; existing drafts/plan entries are not proof of runtime wiring. Check current main/state before further work. No new duplicate tasks for fresh fix sessions, worker cap, cache fix, or doc-only review.
- Drafts: keep current controlled experiment, but correct the exposure field. Do not broaden on the current 10 vs 11 rows. Include Opus helper cost and wall time. Raise threshold if the logged 20% turns target fails on a valid matched cohort; compare total through done, not worker turns alone.
- Tiny task bundling: Fable estimates 0.6–0.7M per pair, not measured; no qualifying pair in that ruling. No artificial merging or splitting of sensitive code. Continue deferring overlapped setup until warm setup measurements exist. Validate current cache-hit and setup timing fields before deciding.

### Mandatory measurement fix (parallel to existing plans, do not bypass plan freeze)

1. Export one immutable attempt-run ID and separate logical task/attempt counter, model per actual session, session role (controller, initial worker, fix worker, reviewer ordinal, helper, draft), actual effort, start/end, per-role four token fields and calls. Keep deduplication marker and avoid full transcript/PII retention. Capture `plan_gap`, `api_error`, `over_budget`, `check_failed` suite and reason, review failure, conflict/proof failure, WIP reused. `cycle.py:2920–2934` already retains some cause markers in state; export sanitized structured codes rather than raw logs. Record actual draft read with hash/anchor state.
2. Reconcile all account usage, including overseer/helpers, and obtain quiet-window/control readings; use utilization snapshots before/after a multi-task isolated run (one-point quantization makes single tasks noisy). Account quota observation is primary; weighted ledger secondary; raw totals and turns diagnostic. Report actual provider observations without reverse-engineering an unsupported quota model.
3. Compare matched cohorts with one intervention at a time and unchanged safety tests. Primary outcomes: actual utilization points and end-to-end wall time per completed task; secondary: raw/weighted units, first-pass rate, re-review rounds, misses, WIP reuse, merged regression and quality. Record external drafting time and costs. Preserve test exit codes, mutation checks, and review proof. A failed task still consumes time and quota. Use non-lane quiet-window controls to separate overhead, not a fabricated attribution.

## 5. Can't tell / limitations

- Exact provider cache weights, model-specific quota charges, true lane vs other usage, and current utilization after Nov 30 10:45 UTC; 200M local budget is a placeholder.
- Per-review-round spend or within-session context-growth slopes: only role/attempt totals; notes are sparse, two positive fix counters and zero elsewhere are not proof of no fixes. No actual transcript or individual call telemetry in data.
- Exact failure causes for all rows (all 771 failure cells empty); exact discarded work vs reused WIP; no live state branch or merge confirmations. `done` is an exported label. Older data and usage totals have different coverage; raw lifetime usage may include historical duplicate counting.
- Causal effects of effort, Sonnet, drafts, prompt changes, delta review, cap or cache warmup; study is observational, confounded and interventions overlap. No claim of statistical significance or guaranteed savings.
- No test suite, Claude call or live GitHub workflow was executed; source inspection targeted token-related paths, not a line-by-line audit of the 4,483 archive entries. Three passes were accounting/statistics, code/workflow and recommendations, then independent CSV arithmetic cross-check, not three independent model runs. All numeric calculations use archive data and explicit scenario assumptions. No external sources consulted, per brief.

## Reproduction

`reproduce_token_study.py` reads the extracted `TOKEN-STUDY` directory; run from that directory with Python plus pandas/numpy. Physical CSV lines = zero-based row index + 2. End-date filtering is UTC, recent start Nov 26 00:00 UTC and trailing 14-day start Nov 16 10:35:05 UTC (exclusive). Use attempt-number-first denominator from the script's first-only tables for Table B. The separate standard-library pass verified 73 recent rows/415,490,226 tokens, and 594 trailing rows/4,104,014,070 total /2,050,187,419 unsuccessful. No external dependencies beyond pandas/numpy are needed for reproduction.
