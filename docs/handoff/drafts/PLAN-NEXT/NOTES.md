# PLAN-NEXT — three-pass plan review

**Disposition:** Task A is ready for plan integration once the overseer assigns its real ID and records the ruling. Task B has a narrowly measurable controller-context optimization, but the requested worker/reviewer-wide savings are not established; make that distinction explicit before approving B. Effort trial: **0 eligible tasks**, so leave the list empty. No implementation, live runner invocation, external research, or plan-lock modification was performed.

## Pass 1 — authority, requirements, task scope

Read `README_REVIEW_BRIEF.md` in full, the two example records, the status snapshot and the relevant decisions in the archive. D-6060, D-6173 and D-6175 are recorded in `docs/decisions.md:3067`, `:3123`, `:3125` respectively. D-6175 supersedes the unrestricted delta switch and orders the trim after the new guard. It does not authorize dropping authoritative rules or relaxing test gates. `CLAUDE.md:26`–`:27` and `scripts/validate_tasks.py:75`–`:94` establish protected paths; both new tasks are harness, Opus worker and reviewer, medium effort, stage 5, phase 1, with Ci/Twin/Ally. Their budgets are 2 owned files/180 changed lines and 3 owned files/230 changed lines respectively; `context_pct: 0` is the requested placeholder, not an actual measurement. Both records follow the example record keys. Real decision IDs remain for the overseer to fill; existing source citations establish why the records exist.

### A — delta review must fail closed

**Finding A1 (high):** `kit/runner.json:15` enables delta review globally. The setting reader at `runner/__main__.py:501`–`:510` checks only the boolean. `write_handoff` builds the task by merging state and graph at `runner/__main__.py:1012`–`:1019`, then unconditionally adds the delta key if the global setting is true at `:1051`–`:1052`. The existing steps 4, 4b, and 4c at `.github/workflows/backup-runner.yml:559`–`:561` use presence of this key. Therefore even an excluded or unclassified task can take the delta path. The original positive test fixture itself omits area information (`tests/test_runner_delta_review.py:63`–`:65`, `:86`–`:102`).

Use the matching graph record as the source of classification, not the merged state fallback. Keep the boolean reader untouched and emit `delta_review: true` only for an explicitly recognized, nonempty list containing solely allowed areas. The current vocabulary is `scripts/validate_tasks.py:58`–`:70`. The conservative allowlist is `accessibility`, `docs`, `harness`; `compliance` is excluded (covers consent). Every other area, including safety/child safety/consent (not current validator labels), any future unknown label, and every missing/malformed/empty list defaults to full review. No normalization silently authorizes a typo. A mixed list fails closed. Do not invent validator area values. Harness-only is not specifically excluded by D-6175 item 1; the effort-trial rule does exclude harness. Any harness with security is excluded here. If the overseer wants a broader harness exclusion, that is a separate ruling, not silently assumed.

**Important:** no workflow or settings modification is needed for A. The existing absence-of-key behavior already forces whole review. Do not emit false (the workflow checks presence). Preserve reviewed-head attribution, the first full review, merge/mismatch fallback, touched-file whole diffs, all other full-review paths, DOC-ONLY rule and `--after` proof. No handoff log additions. T903's test file is explicitly owned by A with T903 as an ancestor; keep its assertions, change the positive fixture to specify a real allowed area, and assert the original missing-area case is denied. Existing on/off switch tests and workflow pins remain unchanged. New denied cases demonstrably distinguish the present implementation from the proposed one; the worker must actually run them red before implementing and green afterward.

**Rollout hazard:** existing handoffs were generated under the old behavior. A affects future handoffs, not a running session or a stored handoff from an earlier claim. The overseer should prioritize A in `claim_first` and decide whether to drain/pause sensitive claims until A merges; mere priority does not stop a second lane. No live action was taken. The current global switch remains on as ruled in D-6175.

## Pass 2 — minimal context trim and measurement

### B — do not confuse controller, worker, reviewer and live cache costs

The major obvious repetition is locked: root `CLAUDE.md` at `kit/plan.lock:5`, template at `:45`, generator at `:68`, and task graph at `:48`. For instance, secret/fake-data/test rules in `CLAUDE.md:21`–`:25` recur in `kit/prompts/TEMPLATE.md:75`–`:77`; the template's other safety rules also contain distinct constraints. Neither source may be edited by B. A generated prompt is reproducible from the locked generator/template; deleting the text from each generated prompt would simply produce drift. Keep them intact. Nor is an instruction appearing twice in the workflow proof that it is injected twice into a single Agent prompt. Several repetitions serve distinct roles or are pinned verbatim (see `tests/test_runner_review_missing.py:21`, `tests/test_runner_handin_smoke.py:21`, `tests/test_runner_attempt_budget.py:315`); do not trim them.

**Verified candidate:** the controller receives a JSON handoff whose `goal` duplicates the generated prompt's exact Goal block. `runner/__main__.py:1022`, `:1403`, `:1416` show its construction and stdout serialization; `scripts/gen_prompts.py:505` and `kit/prompts/TEMPLATE.md:7`–`:9` show the other copy. All 129 queued, file-backed plan prompts contain the exact current goal; zero mismatches. The workflow dispatch uses the prompt, not a separate goal field (`.github/workflows/backup-runner.yml:554`), and the repository search for handoff/goal consumers in runner, scripts, workflows and tests found only the FIX-MAIN test (`tests/test_runner_live.py:1204`–`:1209`), not a consumer of a separate printed goal. External consumers and actual live Agent assembly are not supplied, so this is a compatibility check to perform before any change, not proof that removal is safe globally.

B proposes a conservative stdout-only projection for real Actions claims when the expected generated prompt exists and the exact Goal section matches: leave the on-disk handoff (written at `runner/__main__.py:1055`–`:1056`), underlying `write_handoff` return, logs, inline/FIX-MAIN fallback (`:979`–`:982`), dry runs and non-Actions clients unchanged. Do not omit rule text, missing/stale prompts, failure evidence or proof. Add a test for exact match and fallback, including unreadable or nonregular files. Compare full output other than the duplicate field and test the fallback path. This changes the Actions stdout contract and is a proposed narrow change, not a preexisting permission to alter all clients.

### Duplication table

The repository's estimator `scripts/gen_prompts.py:536`–`:552` counts UTF-8 prompt bytes plus owned/read files. It does not count controller tool output, YAML session prompt separately, automatic CLAUDE context, cache replay or model-system messages. To measure these unlocked candidates I called that actual function on the before/after strings with empty `owns` and `reads` (byte-count proxy), using `json.dumps(..., sort_keys=True)` exactly as the runner does for the goal field and extracting the parsed YAML prompt for the two prose edits. No repository file was changed to measure them.

| Candidate / proposed disposition | Duplicate evidence (both locations) | Bytes saved per session / scope |
|---|---|---:|
| Remove duplicate serialized `goal` from verified normal Actions claim stdout only; keep full persisted handoff and task prompt | `runner/__main__.py:1022`, `:1403`, `:1416` vs `kit/prompts/TEMPLATE.md:7`–`:9`, `scripts/gen_prompts.py:505` | **189–13,913**, median **3,061**, per eligible controller claim; n=129, not a worker or reviewer saving |
| Shorten step 4b's stat-first directive to `tell the reviewer to follow its step 5, then read the diff file by file`; retain pasted Output discipline and review-specific exceptions | `.github/workflows/backup-runner.yml:560` vs `kit/prompts/TEMPLATE.md:27` | **11** per controller prompt; direct Agent delta can't tell |
| Replace `; and the prompt's "Output discipline" section (step 4b).` with `; step 4b applies.` in the 4c handoff description; keep 4b's once-per-Agent rule verbatim | `.github/workflows/backup-runner.yml:561` vs `:560` (the section itself is `kit/prompts/TEMPLATE.md:19`–`:29`) | **39** per controller prompt; direct Agent delta can't tell |
| Root/worker prompt invariant duplication; DO NOT REMOVE | `CLAUDE.md:21`–`:25` vs `kit/prompts/TEMPLATE.md:75`–`:77`; lock `kit/plan.lock:5`, `:45` | **0** permitted |
| Repeated pinned smoke, budget and commit directives; DO NOT REMOVE | `.github/workflows/backup-runner.yml:554`, `:561`, `:563`–`:564`; corresponding pinned tests above | **0** permitted |

Total proposed controller saving: **50 static bytes + eligible goal bytes** = 239–13,963, median 3,111 per eligible controller claim, assuming it receives the JSON inline and the proposed changes survive compatibility checks. No benefit asserted for output already suppressed by preview. Actual generator task-context savings from these changes for the existing task set: **0 bytes**, because generated prompts and declared owned/read inputs are not intentionally trimmed; changes to owned runner/workflow source sizes can incidentally change individual tasks' planning estimates and should be remeasured, not claimed as universal savings. Direct worker/reviewer session reduction, cache-read/write impact, utilization and realized token cost: **can't tell** from supplied data. The 50-byte prose shortening is minor and must not be pursued if it weakens the Agent instructions or pins.

**Scope blocker / recommended decision:** The brief asks for savings in every worker or reviewer session. I cannot substantiate that stronger result under the no-locked-file constraint. B is a proposed bounded controller trim with an explicit role-level measurement gate; record the narrower scope as a decision or return a plan gap if a worker/reviewer-wide trim is mandatory. Do not sell the estimated 3,111 bytes as per-worker/turn savings. The exact role-level inputs/transcripts are absent. No generalized deletion of repeated tool results is justified without role-specific evidence and failure/exit-code parity. The existing output discipline at `kit/prompts/TEMPLATE.md:21`–`:29` already limits repeated reads and large output, and workflow at `.github/workflows/backup-runner.yml:527`–`:533` already specifies TTL and output cap.

## Pass 3 — ownership, validator and adversarial eligibility

### Owned-file overlap check

Checked every existing plan record, including completed owners and directory prefixes, with the repository validator's overlap and transitive-order functions (`scripts/validate_tasks.py:655`–`:677`). All ordered; no conflicting unordered ownership on normalized graph. The status snapshot has 857 graph tasks, of which 137 are queued (the status-only T365 and T818 are additionally marked queued but have no task definition in this graph; do not select them).

| New owner / path | Existing owner(s) | Ordering result |
|---|---|---|
| A / `runner/__main__.py` | T439, T437, T443, T445, T639, T726, T762, T884, T887, T888, T903, T904 (all DONE) | T904 dependency covers all transitively |
| A / `tests/test_runner_delta_review.py` | T903 DONE | Ordered via T904; explicit harness takeover |
| B / `runner/__main__.py` | Same completed owners plus A | Depends on A |
| B / `.github/workflows/backup-runner.yml` | T345, T439, T443, T473, T597, T639, T642, T724, T591, T727, T762, T836, T843, T883, T884, T886, T887, T888, T903, T904, T914 DONE; **T902 QUEUED** | Depends on T902 and T914; all historical owners ordered |
| B / `tests/test_runner_context_trim.py` | None | New file, no overlap |

B is deliberately after T902 rather than silently reordering its pending workflow changes; if B must run sooner, the overseer would need to explicitly reorder the ownership edge and revalidate. Both tasks can use the shared decision/architecture edit paths without touching locked architecture sections. A's implementation does not need to modify the workflow, so T902 is not an A dependency. B's broader plan gap is not a justification to modify locked files.

### Validator result — actual runs

Commands executed from the package, `python3 repo/scripts/validate_tasks.py` (baseline equivalent from repo: `python3 scripts/validate_tasks.py`), then `python3 repo/scripts/validate_tasks.py --tasks <copy>` for the three augmented copies. Results:

| Variant | Exit | Errors | Meaning |
|---|---:|---:|---|
| Original snapshot | 0 | 0 | 857 tasks, 736 requirements, 717 test entries |
| Original + requested placeholder IDs | 1 | 2 | `T9XX-A` and `T9XX-B` do not match `^T\d{3}$` (`scripts/validate_tasks.py:42`, `:364`–`:365`) |
| Same records with temporary T918/T919 IDs, rewritten internal references | 1 | 2 | Both phase-1 tasks must finish before account checkpoint (`scripts/validate_tasks.py:986`–`:995`) |
| Temporary numeric IDs plus T127 dependency on T919 | **0** | **0** | 859 tasks, 736 requirements, 717 test entries; A is transitively before T127 via B |

The actual numeric IDs are not assigned by this report. The archive had neither T918 nor T919, so these were used only for the validation copy. `TASKS.json` retains the requested placeholders and empty `decisions`. **Required integration step:** after assigning real IDs, update B's A dependency, branches/prompt paths, and append B's real ID to T127's `deps` (`kit/tasks.json:35652`, `:35729`–`:35738`). Regenerate prompts and measured `context_pct`, update the plan lock as an overseer plan change (not part of B's implementation), and rerun validator/strict prompt checks. The delivered records alone are not a drop-in valid graph without that checkpoint edge. Raw and normalized validator logs are included in the output ZIP.

Baseline regression run in extracted repo: `python -m pytest -q tests/test_runner_delta_review.py tests/test_runner_effort.py` — **62 passed in 1.77s**. These are old tests, not evidence of implementation of A or B. Proposed failing acceptance tests have not been added or run; the worker must establish the red/green proof. No full Rust build, live workflow, actionlint or external API run was performed.

### Effort trial list (D-6060 part D / D-6175 item 2)

Used all plan entries joined by exact ID to `context/task_status.json`, then filtered QUEUED, `type: build`, `model: claude-opus-5-5`, exactly one owned application crate and no forbidden area. Used the repository `runner/cycle.py:2298`–`:2325` `claim_order` and `:2342`–`:2358` `chain_lengths` with the supplied settings and status list. The setting is `critical_path`, with explicit `claim_first` precedence. Actual live resync, pacing and crowding information isn't available in the status-only export; it cannot affect the result because the candidate set is empty.

| ID | Crate | Review areas | Reason |
|---|---|---|---|
| — | — | — | No eligible tasks. All 58 queued Opus build tasks have at least one excluded review area. |

Cross-check: among 58 queued Opus build records, 45 have privacy, 29 compliance, 26 security, 10 money, 2 licensing (counts overlap). Four also have accessibility, which cannot override a forbidden area. No safe exceptions. Ten further queued build records use Sonnet and therefore cannot enter the Opus trial. The 137 queued graph tasks include 8 gates; 129 have file-backed prompts. T898 is MERGE_PENDING, not QUEUED. The status-only T365/T818 lack graph definitions and cannot be qualified. No change to `effort_tasks: []` at `kit/runner.json:17`. Do not lower risk thresholds, substitute a harness task, promote a Sonnet task or make up ten IDs. Re-evaluate after the queue changes under a new plan decision.

If a later trial starts, remember that `effort` is forwarded from the task record rather than universally set to medium (`kit/runner.json:18`, `runner/__main__.py:1053`–`:1054`). Verify medium on each first attempt selected; never relabel unrelated tasks or change reviewer/session effort. Compare concurrent non-trial work, monitor D-6060's success and token thresholds, and apply the stricter D-6175 early stop when two trial tasks need retry or an extra findings round. No trial can be launched from this snapshot.

## Final limits

Three targeted passes covered the brief, the relevant runner code and workflow, the complete task metadata/status join, ownership and dependency graph, the proposed trim measurements and validator checks. This is not a line-by-line security audit of the entire 4,514-entry archive. There is no live state or Agent transcript, no actual A/B implementation, and no guarantee that a future live runner realizes the static byte savings. The original archive and extracted repository plan files were left unchanged; only separate validation copies and output files were created.
