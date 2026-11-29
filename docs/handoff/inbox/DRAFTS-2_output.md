# Laftly DRAFTS-2 — implementation drafts and three-pass pre-claim review

Source: `DRAFTS-2.zip`, `README_REVIEW_BRIEF.md`, tracked repository reported as `939e14016` (archive provenance, not independently verified against GitHub). All repository paths below are relative to `repo/`. The four requested drafts did not exist in this archive; these are proposed implementation drafts, not a review of already-written patches. No repository code, test, CLI, actionlint, or network command was executed. Every sketch and every test below is **UNRUN**. No repository file was changed. This single file contains the four sections requested by the brief; the overseer can split them into `docs/handoff/drafts/T888.md`, `T902.md`, `T903.md`, `T904.md` after rulings.

## Overall decision: HOLD the pre-claim batch

Three static passes used different lenses:

1. **Specification and ownership:** read all four Goal/Acceptance lines, compare task graph dependencies, owned paths and budgets, and the earlier T910/T889/T887 drafts. Apply the brief's pending PF-NEXT8E fixes ahead of stale goal language.
2. **Implementation and failure paths:** trace `after_handoff`, `collect_result`, hold/log/close paths, the actual merge wait shell, Playwright setup/configuration, and switch/effort data flow. Work through adversarial inputs and stopped/retried sessions.
3. **Regression and integration:** compare workflow sentence pins, branch/lease semantics, default-off report compatibility, lock ownership, and measured context. Reconcile the fixes so the later tasks do not undo earlier ones.

These passes are not three executed test runs, nor a line-by-line review of the entire 74 MB repository. They cover the four scoped assignments. Where code cannot be settled from the archive, there is a plan-gap candidate or an explicit builder checkpoint rather than a fabricated API.

### Context gate: measured from archive bytes, not a guess

` scripts/gen_prompts.py:80–81` defines `WINDOW_TOKENS = 200_000`, `BYTES_PER_TOKEN = 4`; `:544–552` sums prompt bytes plus existing owned files plus non-pasted reads; `:598–599` returns `math.ceil(byte_count / BYTES_PER_TOKEN * 100 / WINDOW_TOKENS)`. `scripts/plan_health.py:123–126`: `if pct > limit: return [...]`. All four reads lists contain `docs/code-docs.md` (8,944 bytes), which is not excluded by `PASTED_READS` at `gen_prompts.py:98`.

| Task | Prompt bytes | Existing owned bytes | Reads bytes | Total | Computed | Limit | Existing headroom in bytes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| T888 | 22,562 | 149,022 | 8,944 | 180,528 | 23% | 23% | 3,472 |
| T902 | 20,366 | 75,963 | 8,944 | 105,273 | 14% | 12% | -9,273 |
| T903 | 20,864 | 175,791 | 8,944 | 205,599 | 26% | 25% | -5,599 |
| T904 | 21,216 | 175,791 | 8,944 | 205,951 | 26% | 25% | -5,951 |

These numbers are reproduced by counting bytes, not by running repo scripts. New owned files do not exist yet; adding draft paths to reads also increases context (`docs/decisions.md:3041`, D-5996: draft goes into the task's reads). T888 has only 3,472 bytes before exceeding its limit even *before* predecessors enlarge shared files. Later tasks are already over limit at this snapshot; recompute after each predecessor lands and after prompt regeneration. A plan owner must authorize revised measured limits or scope/prompt reduction. Do not silently trim important guardrails or modify locked task data in a builder PR.

---

# T888 — hand-in suites with one fix round

**Goal recap (3 lines)**
- Use the current main's E2e/Ally rule to select both suites over the worker's committed head; fail closed on uncertain selection.
- Run before the first reviewer, reuse results by SHA, and catch a new head at `--after` inside lease/status gating.
- Permit one budget-gated suite fix, keep diagnostics and WIP, and never call a timeout or unavailable tool green.

## Worker: read this first

1. Apply all four brief corrections: keep `suites_log` and add it to the held-log tuple; drop `SMOKE_DROPPED_ENV` in suite children; pass each diagnostic row through `_redact_gate_row`; use `git diff --no-renames --name-only`. Steps 5a, 5b and red suites require a last `--renew` read other than `stop` before a new fix worker. Goal/Acceptance and approved plan rulings win over this draft.
2. The entire trigger is the **trusted main** rule, not an independent list, not `scripts/prehandin_ally.py select`, not a regex copied into Python. `a11y.yml:76` uses POSIX `grep -Eq`; Python regex is not an interchangeable engine. Fetch failure, pattern missing/ambiguous/invalid, unreadable diff or merge-base all run both. Preserve empty successful diff as distinct from failed diff.
3. Run tests on a detached worktree of the exact committed task ref. Do not switch the session's checkout, trust an uncommitted edit, use HEAD as the task ref, or mutate the branch. Job-private state/results, sequential suites (they share ports), no raw secret output, bounded duration and process-group cleanup. Stop a stale job before starting a new one. A green reused from a previous SHA stays labelled with that SHA; never say it passed on the new SHA.
4. Use T889's planned `suites_failed` outcome and WIP semantics; use T887's planned budget guard. Neither is built in this snapshot. Preserve the T910-expanded token drop set if already merged; T910 is not in T888's direct dependency list, so include the OIDC names explicitly if the plan owner approves the independent boundary. Do not edit `github_env.py`, `cycle.py`, `a11y.yml`, `ci.yml`.
5. **Blockers to settle before coding:** exact treatment of suite startup/build failures, repository-controlled private redaction import, and post-review D-1029 SHA normalization (see gaps S2–S5). The implementation sketch deliberately does not pretend these contracts have been ruled. Existing no-handoff/stand-in callers must not gain suite activity.

## Change map

| Path:line | Current anchor (quoted) | Intended change |
|---|---|---|
| `runner/__main__.py:152–153` | `ap.add_argument("--after", action="store_true")` | Add `--suites` argument, exclusive with state-changing actions. |
| `runner/__main__.py:204–209` | `return found` | Reuse hand-off reader; validate session, task and branch for suites; atomic own-key merge. |
| `runner/__main__.py:490–511` | `cycle.after_handoff(cfg, env, lambda task: env.collect_result(...` | Replace inline lambda with `res_for(task)` calling suites only after lease/status and guards, then delegate to unchanged collect. |
| `runner/__main__.py:497` | `("prehandin_log", "after_smoke_log")` | Append `"suites_log"` (brief). |
| `runner/__main__.py:548–551` | `return hold_review(res) or hold_red_gate(res) or hold_after_smoke(res)` | Handle suite pending/red marker before generic holds; preserve T887 over-budget early guard. |
| `runner/__main__.py:845–853` | `if args.after: return after(args, cfg, env)` | Dispatch `--suites` using live lease/IN_PROGRESS and current hand-off; no task completion by `--suites`. |
| `runner/__main__.py:1186` | `quiet = args.after and result == SMOKE_PENDING` | Quiet suite pending and standalone suite probes; no lane dispatch or cycle-log rows for polling. |
| `runner/__main__.py:1199` | `AFTER_KEEPS_HANDOFF = (... SMOKE_PENDING, SMOKE_HELD)` | Append `suites_pending`, `suites_red`. |
| `runner/github_env.py:1305–1306` (read-only) | `return self._fetch("main") or ""` | Call existing checked fetch; no duplicate stale-base fallback. |
| `runner/github_env.py:992–999` (read-only) | `return out.strip() if code == 0 else ""` | Avoid this unchecked helper for selection: it conflates diff failure and empty success. |
| `.github/workflows/a11y.yml:59,71–76` (read-only) | `grep -Eq '^(app/|...` and `git diff --no-renames --name-only` | Extract actual rule at runtime, use grep exit code. |
| `runner/github_env.py:225–235` (read-only) | `def _redact_gate_row(row: str)`; `SMOKE_DROPPED_ENV = (...)` | Redaction and environment boundary per pending ruling; private import gap below. |
| `runner/github_env.py:360–371,395–410` (read-only) | `start_new_session=True`; `_signal_groups(groups, signal.SIGTERM)` | Detached supervisor, tracked process groups, bounded cleanup; do not reuse smoke's own paths. |
| `scripts/prehandin.sh:193–239,255–281` (read-only) | `ally_ready`; `npm run build && npx playwright test --config tests/a11y/playwright.config.ts` | Reuse *setup semantics*, not the selector/green-on-skip wrapper. |
| `tests/e2e/webserver.ts:249` (read-only) | `run("cargo", ["build", "-p", "askhava-server", "--bins", "--features", "askhava-core/test-control"], build)` | Shared global setup already builds test-control; avoid unnecessary second explicit cargo build. |
| `.github/workflows/backup-runner.yml:541,546–551` | step 3 worker, step 4 reviewer, step 4c findings, steps 5/5a/5b | Insert suite loop and scoped worker instruction; retain pinned sentence, review proof and budget guards. |
| `runner/handin_suites.py` | **NEW** (absent in archive) | Selection, detached supervisor, result schema/reducer, redacted diagnostics and cleanup. |
| `tests/test_runner_handin_suites.py` | **NEW** | Tests below, including real `after` routing with fake subprocesses. |
| `docs/architecture.md`, `docs/decisions.md` | shared paths (`kit/prompts/T888.md:46`) | Record exact trigger, scope, verdict and lifecycle; append reserved D-entry. |

## Code sketch (UNRUN)

These are design-level snippets, not a complete ready-to-apply patch. The public names in the new module are proposed, not existing symbols. Keep each helper under 50 lines; split orchestration rather than growing `after`.

### Selection (`runner/handin_suites.py`)

```python
# UNRUN; imports from stdlib: pathlib, re, subprocess
SUITES = ("e2e", "ally")
SUITES_PENDING = "suites_pending"
SUITES_RED = "suites_red"
SUITES_FAILED = "suites_failed"
WAIT_SECONDS = 540
RUN_SECONDS = 1800
TAIL_LINES = 150
RULE_PATH = ".github/workflows/a11y.yml"


def rule_pattern(text: str) -> str | None:
    """The one E2e/Ally grep pattern in main's changes step, else no usable rule."""
    # Restrict to the id: changes step, not any later grep in this YAML.
    lines = text.splitlines()
    starts = [i for i, row in enumerate(lines) if row.strip() == "id: changes"]
    if len(starts) != 1:
        return None
    rows = []
    for row in lines[starts[0] + 1:]:
        if re.match(r"^      - (?:name|uses):", row):
            break
        rows.append(row)
    hits = [m.group(1) for row in rows
            if (m := re.fullmatch(r"\s*< .* grep -Eq '([^']+)' && run=true\s*", row))]
    return hits[0] if len(hits) == 1 else None


def needs_suites(root: Path, base: str, head: str) -> bool:
    """Fail closed; no matches is the only skip verdict."""
    if not base or not head:
        return True
    try:
        rule = subprocess.run(["git", "show", f"{base}:{RULE_PATH}"], cwd=root,
                              capture_output=True, text=True, check=True, timeout=30)
        pattern = rule_pattern(rule.stdout)
        if not pattern:
            return True
        diff = subprocess.run(["git", "diff", "--no-renames", "--name-only", f"{base}...{head}"],
                              cwd=root, capture_output=True, check=True, timeout=30)
        matched = subprocess.run(["grep", "-Eq", "--", pattern], input=diff.stdout,
                                 capture_output=True, check=False, timeout=30)
        return matched.returncode != 1
    except (OSError, subprocess.SubprocessError, UnicodeError):
        return True
```

Use `env.main_head()` for the base (verified anchor above); its fetch errors must also fail closed. Do not fetch from the head's workflow. Test the actual rule from this archive, both CI rule equality and parse failure, not a mocked regex alone. If using the proposed strict extractor, a reformat of the workflow may cause extra suite runs (safe); it may not silently skip them.

### Runner-side result and state machine

Proposed local hand-off key `suites`: `{job, session, task, head, base, active, results, fix_used, red_reported}`. `results` maps suite name to `{sha, verdict, specs, tail}`; verdicts are `green`, `red`, `timeout`, `unavailable`, `not_needed` (explicitly separate). `active` references job-private supervisor metadata with pid/process-group, start time and atomic result path. Keep `suites_log` as the redacted final hold message, even after the run record changes. Validate identity when reading result files and reject invalid or incomplete JSON as a non-verdict; never accept another job/head's result as green. Bound file sizes. Persist state with fresh read, own-key update and atomic replace; use file coordination if another `--renew` or session process writes the same hand-off concurrently. `T887`'s draft also writes hand-off keys; avoid replacing its stale snapshot. Prefer a single writer for suite state, with the detached child only writing its own result file.

| Current state / event | Action and result |
|---|---|
| No record, rule unmatched | Return normal/ready (not needed); no child. Key by checked head/base. |
| No record, rule matched or uncertain | Start job on committed SHA; run E2e and Ally sequentially; bounded wait. |
| Same head, active | Poll at most 540 seconds; pending leaves hand-off, lease, state, logs and lanes alone. |
| Same head, completed green/timeout/unavailable | Reuse explicit per-suite verdicts, no duplicate run. Timeout/unavailable logged, never labelled green. |
| Completed red(s), fix unused | Persist red diagnostic, consume the *one shared* fix entitlement exactly once, return `suites_red`. Re-polling that result is not a new red execution. |
| New committed head after red/fix | Run only red suite(s); retain earlier green with its original SHA, per Fable. If there is no original red (ordinary post-review new head), recompute selection and run both as needed. |
| Actual rerun red after fix entitlement | Return `suites_failed` and let normal non-submitted collection/finish preserve WIP and charge attempt. |
| Fix worker returns without a new commit | End with `suites_failed` or non-submitted worker outcome; don't recycle the same red indefinitely. |
| Cancel, lease lost, non-submitted final hand-in, job ends | Stop only this job's owned supervisor and descendants; no further child; retain diagnostics and no false result. |

Do not turn a new main base into an unrecorded no-match skip. A previously `not_needed` verdict is contingent on the selection base/rule as well as head; if main changes before hand-in, recompute selection. Whether completed actual suites are reusable on the same head when main moves is a separate policy question; the prompt permits reuse by committed head. Do not claim they tested main's new base.

Proposed pure reducer sketch (UNRUN; no process calls):

```python
def suite_verdict(results: dict[str, dict], active: bool, fix_used: bool) -> str:
    """Decide only from completed runs; the caller owns idempotent hold accounting."""
    if active:
        return SUITES_PENDING
    if any(row.get("verdict") == "red" for row in results.values()):
        return SUITES_FAILED if fix_used else SUITES_RED
    return "suites_ready"  # ready for reviewer/hand-in, not a green suite claim
```

Call this only after results for all expected suites have a valid terminal verdict (or a specifically recorded not-needed selection). An absent result is not green/ready until it is adjudicated as unavailable/timeout with diagnostics. A cached `red_reported` status must be checked before this reducer so the identical completed run is not counted twice. `fix_used` changes only on issuing the fix entitlement, not on polls. Do not use a log string to decide whether an actual suite has already been rerun.

### Detached child and setup (UNRUN implementation outline)

Add small functions with the following contracts; exact setup failure classification needs ruling S3.

- `start_run(root, head, selected, deadline, identity)`: allocate private run directory; create `git worktree add --detach <path> <head>` with explicit checked result; launch a trusted supervisor module via `sys.executable`, `start_new_session=True`, not via code read from the task's worktree. Use trusted runner module path and no shell interpolation of ref/path. Record pid and job/session/head identity. Detached child may write only its private result. Verify worktree HEAD equals the requested SHA before running repo commands.
- `suite_environment()`: explicit safe environment (PATH, HOME/cache, locale, temp and required test/build variables); remove every current `SMOKE_DROPPED_ENV` name plus OAuth/Anthropic and OIDC credential variables and other credentials. No inherited live `DATABASE_URL` without proving it is a fake local test DB. Existing `tests/e2e/webserver.ts:114–116` forwards most inherited env to its binaries, so child sanitization must occur before npm/cargo/Playwright, not after. Keep Git authentication in the trusted parent only if needed. Do not put Git/OAuth values into argv, stdout, result or logs. Redaction alone is insufficient to prevent exfiltration. See S2/S4 for private helper and stronger boundary.
- `prepare_suite(tree, deadline)`: use PG16 path, check `cargo`, `node`, `npx`, `python3`, npm dependency install, Chromium launch/install and port availability as in `scripts/prehandin.sh:182–239`; isolated local fake DB and roles per `:193–211`, no plaintext DB credentials printed. Use a dedicated DB or reset between suites, sequentially, so E2e clock/migration/test data cannot contaminate Ally. The global setup builds test-control binaries. Execute `npm run build` in the detached worktree. A missing executable or unavailable infrastructure is an explicit skip/unavailable, not a red spec. A source build failure must not be hidden as a missing tool; see S3.
- `run_one(tree, name, deadline)`: use `npx playwright test --config tests/e2e/playwright.config.ts tests/e2e` (matches `ci.yml:863`) or `npx playwright test --config tests/a11y/playwright.config.ts` (`prehandin.sh:267`). No shell pipelines swallowing exit status. Both E2e `main` and dependent `late` projects (`tests/e2e/playwright.config.ts:37–39`) must run. Use JSON reporting for E2e too (it normally emits list/GitHub at `:31`), if installed CLI supports reporter options, with an isolated result path. Parse genuine unexpected failures/spec names, including setup failures separately; do not let exit 0 with missing result become green. Remove or isolate raw JSON reports after sanitizing; never copy raw test output into hand-off or stdout. Bound log capture as it streams, retain last 150 sanitized rows, and sanitize spec names too.
- `poll_run(record, remaining)`: use monotonic deadline, bounded by 540 seconds per call, with full 1,800-second hard cap for an execution including setup and cleanup. Process completion is distinguished from timeout, missing result and malformed result. Use atomically published verdict file; a zombie/vanished process without a verdict is unavailable. PID alone is not identity; check job and process start identity before signaling. On timeout stop process group with grace then kill, remove worktree and private DB. `github_env.py:395–410` demonstrates why leader exit alone does not prove descendants stopped. If global cap vs per-suite cap is unresolved, use the stricter overall cap pending ruling. Preserve per-suite completed green if other suite times out.
- `red_tail(rows, specs)`: use `_redact_gate_row` on each row and each spec string, then cap row widths/total bytes; tail last 150, no ANSI/control escapes or raw credentials. Existing `github_env.py:2905–2912` is the model. Store a fixed diagnostic for malformed reports rather than dumping them.

A compact environment sketch (UNRUN, policy must be checked in actual job):

```python
# SMOKE_DROPPED_ENV is an existing public constant, not the entire security boundary.
# from runner.github_env import SMOKE_DROPPED_ENV
SUITE_EXTRA_DROPS = ("ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
                     "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN")


def suite_environment(source: dict[str, str], allowed: set[str]) -> dict[str, str]:
    """A test-only environment; the caller adds fake local DB settings after sanitizing."""
    dropped = {*SMOKE_DROPPED_ENV, *SUITE_EXTRA_DROPS}
    return {k: v for k, v in source.items() if k in allowed and k not in dropped}
```

The allowlist is intentionally not frozen in this draft because the actual job/Playwright prerequisite environment is not proven by the archive. Use the minimal required keys. Test the nearest bad input: an allowed-looking but explicitly dropped key must still be absent. `HOME`/filesystem access is not a sandbox; no claim of complete isolation.

### `runner/__main__.py` wiring (UNRUN)

`cycle.after_handoff` is the lease/status gate (`cycle.py:3348–3361`), so run suite dispatch inside `res_for`, not before calling it. `--suites` independently uses `cycle.session_lease` and `st.status`; it must not invoke `after_handoff` with an accidental finish fallback. Verify the hand-off's session/task/branch and real `GitHubEnv`, no dry-run children; obtain the local branch ref using `env.branch_for(task["id"])` and `env.git("rev-parse", f"refs/heads/{branch}", check=False)` as `collect_result:2844–2850` does. Missing branch delegates unchanged at after; no fake green. Existing stand-in callers may not provide `cfg.clock`, `cfg.session`, actual task branch or usable git: short circuit before these reads when possible.

```python
# UNRUN: shape for a proposed helper, not an existing API.
def suite_eligible(handoff: dict, task: dict, outcome: str, env: GitHubEnv, session: str) -> bool:
    """Only a submitted hand-in for the matching real lease can run suites."""
    return (outcome == "submitted" and isinstance(env, GitHubEnv) and not env.dry_run
            and handoff.get("task") == task.get("id") and handoff.get("session") == session)
```

In `after` keep the current `api_outcome`, `session_outcome`, `fallback`, proof and smoke setup. Factor `res_for` into a small helper taking existing parameters to stay below 50 lines. Within `res_for`:

1. For eligible committed branch call a new suite advancement helper (same helper as standalone `--suites`). It returns pending, first-red, terminal-red or ready; update only suite-specific hand-off keys and keep `suites_log`.
2. Pending or first red: return a `WorkerResult` marker (`cycle.py:134–145` supports `outcome`, `log`, `branch`, `head_sha`), then `hold_hand_in` returns the corresponding string without `finish`. Do not call `collect_result` on these nonterminal polls. Only mark a hold when a trusted suite status is returned; don't accept arbitrary `--log` text as a suite result. Preserve the existing `hold_hand_in` function object/name (test `tests/test_runner_review_proof.py:278–280` checks it).
3. Terminal red: call `env.collect_result(task, "suites_failed", transcripts, reviews, sanitized_log, **checked)`, rather than manufacturing an empty final `WorkerResult`. This preserves real changed paths, usage and commits-ahead for `finish`/WIP (`github_env.py:2862–2868`; T889 draft). No proof/prehandin/smoke is run on non-submitted outcome. Append `suites_log` to held tuple for safety, budget and later other non-submitted endings.
4. Ready: existing `collect_result` unchanged. Preserve `after_smoke_record` and `keep_after_smoke`; no suite record overwritten by smoke writes or T887 budget writes.

`main` changes: quiet `--suites` probes (including ready/red standalone output) and `args.after and result == SUITES_PENDING` before `lane_report` and `write_cycle_log`. Add both pending/red to `AFTER_KEEPS_HANDOFF`. A standalone terminal red is only a status: session must call `--after --outcome suites_failed` with all worker IDs. A `--after` terminal red follows normal finish. On non-submitted outcome no suites ever start, including safety step. Consider no lane dispatch on suite red holds (see `REFILL_STOP` at `:1038–1040`); do not change prior behavior for existing holds. Preserve T887's guard for `over_budget` regardless of log prefix.

### Workflow insertions (UNRUN)

- Step 3, after its exact existing smoke sentence: runner owns full E2e/Ally for selected hand-ins; worker/fix worker runs only impacted specs in addition to required scoped checks, no duplicate full suites; D-6020 early full E2e for cross-cutting tasks remains. The same exception goes into step 4c and step 5b after the pinned sentence. Do not add another literal `smoke.sh` in the session (existing test below).
- Start of step 4: call `python3 -m runner --suites` in foreground, 600-second Bash timeout; repeat pending at most 540 seconds per call; a red has one fix worker before first reviewer only if most recent `--renew` does not report `stop`; otherwise end `--after --outcome over_budget --log <note>`. A terminal red ends `--after --outcome suites_failed`; no review needed for failed hand-in. After a red fix commit call `--suites` again before reviewer, preserving head-labelled prior greens; if fix returns with no new commit, do not loop. Keep every worker ID.
- Step 5: `suites_pending` repeats same flags; `suites_red` on a changed head uses a NEW scoped worker under same shared fix entitlement and budget guard, then run suites before a NEW reviewer over new head and repeat after. Apply last-renew stop guards to 5a and 5b too (brief). Keep `review_missing` repair semantics and T886 DOC-ONLY rule. A new reviewer after suite red is a full review (T903 must preserve).
- Safety: before cache save/cleanup ensure own suite child stops even if session dies, with a dedicated cleanup route if required by S4. Do not let a detached Playwright write into the build/cache after job hand-in. Keep step 5b sentence word for word.

## Full test list (all UNRUN)

All new tests in `tests/test_runner_handin_suites.py`; use fake Git env/local temp repo, fake subprocess/process clock and sanitized dummy data. For orchestration use existing fixture patterns `tests/test_runner_after_smoke.py:39–43,97–111`; new tests should drive the **real** `entry.after` as well, not merely reimplement its lambda. Acceptance A1 = named pytest files and new behavior; A2 = all existing runner/workflow tests unchanged; A3 = empty protected-file diff; A4 = actionlint.

| New test function | Assert / nearest wrong input / main failure |
|---|---|
| `test_rule_is_read_from_main_and_matches_ci` | Change fake main's rule and task-tree rule independently; main controls. Existing actual rule parsed. A copied or task-side regex fails. Main has no suite selector. A1. |
| `test_rule_matches_both_suites_for_rename_out` | Delete/rename from `app/` into docs; no-renames path list includes old path. `--name-only` with rename detection loses it. Main has no selector. A1. |
| `test_unread_rule_fetch_diff_and_invalid_regex_fail_closed` | Parameterize absent/ambiguous rule, failed fetch, nonzero git diff, grep exit 2, missing grep, timeout; both selected. Empty successful diff is nearest wrong input and skips. Main lacks selector. A1. |
| `test_no_match_does_not_start_a_child` | Successful docs-only diff, zero child starts; `docs/architecture.md` is separately a positive match. Main has no feature; no-spawn alone is baseline parity, not red evidence. A1. |
| `test_suites_before_review_and_after_reuses_same_head` | Standalone `--suites` then real `after` only one execution per suite; collect only after ready. Main parser refuses `--suites`. A1. |
| `test_pending_after_is_quiet_and_keeps_the_handoff` | Pending result, no push/state/log/lane dispatch, hand-off exists and next poll continues. Main lacks suite pending status/quiet branch. A1. |
| `test_matching_task_and_live_lease_are_required` | Wrong task/session/branch, expired or missing lease, non-IN_PROGRESS, dry-run, stand-in env, missing hand-off, non-submitted outcome: no spawn. Correct live case starts. Main lacks positive spawn behavior. A1/A2. |
| `test_only_committed_branch_head_is_executed` | HEAD different from task branch, dirty tree, private worktree exact SHA and original tree untouched. Main lacks suite run. A1. |
| `test_green_and_timeout_and_missing_tool_are_distinct` | Green only when completed valid pass; timeout/missing setup logged and delegated, no red/no false green. Missing/malformed/stale result never green. Main has no result contract. A1. |
| `test_two_suites_are_sequential_with_clean_database_and_ports` | Stub setup/runner verifies no overlapping shared server and DB state. Main never starts either suite. A1. |
| `test_red_holds_once_with_redacted_specs_and_150_tail_rows` | Red genuine failure holds, no push; tail last 150, earlier line absent, fake token/email/ANSI redacted in both names and rows; no duplicate charge on poll. Main no suite hold. A1. |
| `test_rerun_only_red_suite_keeps_green_sha` | E2e green A / Ally red A; fix B reruns Ally only and labels E2e A. Reverse and both-red cases. Main lacks reducer. A1. |
| `test_after_new_head_without_prior_red_runs_both` | Green at A, findings fix B: re-run both on B if selected, not incorrectly reuse A; a prior red repair is nearest exception. Main no suite run. A1. |
| `test_second_red_finishes_suites_failed_with_usage_and_wip` | Red A then red B, real collect called with failure, no pushed branch, attempts charged and WIP retained per T889; no third fix. Main no suite outcome. A1 (depends on T889). |
| `test_safety_and_over_budget_keep_suites_log` | Safety/non-submitted hand-in log retains red cause; budget terminal outcome never turns into hold; no child start. Main lacks suites_log tuple key. A1. |
| `test_dead_or_timed_out_supervisor_cleans_owned_processes` | Fake clock and child process groups; elapsed cap, cleanup only own identity, stale pid not signaled; repeated call no orphan. Main lacks supervisor. A1. |
| `test_suite_children_receive_no_runner_or_model_credentials` | Fake GitHub, OIDC, OAuth and Anthropic names absent from all suite subprocesses; unrelated approved env survives, fake DB only. Main has no suite child boundary. A1. |
| `test_workflow_orders_suites_and_guards_all_fix_workers` | Pin step 4 before reviewer, 5 pending/5a/5b/suites red budget stop, step 4c scoped tests, one NEW reviewer on late red, exact 5b sentence preserved. Main lacks new suite/budget sentences. A1/A2. |

A2: run listed existing tests unmodified; in particular `tests/test_runner_handin_smoke.py:115–124` checks exact sentences and exactly four `smoke.sh` strings in session; `tests/test_runner_review_proof.py:273–293` checks hold function name and new reviewer; `tests/test_runner_after_smoke.py:72–91` checks real class with stubbed collect. A3: exact `git diff origin/main -- runner/cycle.py runner/github_env.py .github/workflows/a11y.yml .github/workflows/ci.yml` empty relative to fresh main after predecessors. A4: actionlint plus `tests/test_workflow_shell.py` Bash parse. No Rust coverage floor/sqlx applicable.

## Edge cases / plan gaps

- S1 **Blocker, context:** 180,528 bytes leaves 3,472 before draft + predecessor growth. `gen_prompts.py:544–552`; D-5996 adds draft to reads. Raise measured limit or trim/split via plan owner.
- S2 **Minor policy clarification, private API:** brief explicitly orders `_redact_gate_row`, but its name is private (`runner/github_env.py:225`). T888's exact empty-diff guard at `kit/prompts/T888.md:11` bars adding public wrapper there. Smallest fix: expressly authorize this specific existing helper as a read-only import (consistent with existing `_pre_result` import at `runner/__main__.py:126–127`), or add a public wrapper in a predecessor and make T888 depend on it. Do not copy regex/redaction logic.
- S3 **Blocker, ambiguous suite failure:** `scripts/prehandin.sh:274–278` deliberately skips nonzero exit when report indicates no test ran; `:281` fails on nonzero otherwise. T888 Goal `:9` says missing tool/timeout only are non-failures, but does not specify build/migration/setup errors, zero tests, or malformed reports. A broken source build cannot be treated as infrastructure skip. Ruling: classify genuine source build/setup/test failures red, explicitly unavailable tools/host DB/browser/timeouts unjudged; report missing/malformed output distinctly, with CI authoritative. Decide actual 30-minute cap (per run vs total suites/fix) and how to handle cleanup time. Tests above should pin ruling.
- S4 **Blocker candidate, suite child boundary/cleanup:** `.github/workflows/backup-runner.yml:507–525` has GitHub and Claude credential inputs; `tests/e2e/webserver.ts:114–116` forwards inherited environment. `github_env.py:235` snapshot drops only four names, T910 draft extends OIDC but is not a T888 direct dependency. Require safe allowlist + explicit credential drops, no live DB URL, and cleanup on safety/job stop. If sandboxing untrusted code or a public redaction API requires non-owned files, stop and request a separate predecessor; no unsupported claim that env filtering is isolation. `backup-runner.yml:557–562` stops background smoke only; add own suite cleanup in the owned workflow or an owned CLI cleanup mode, with no state mutation. No silent reuse of smoke's cleanup record.
- S5 **Blocker if literal exact-final-SHA guarantee is intended:** `github_env.py:2855–2860` checks review, then `_hand_in_in_order` may create a runner commit; `:2993–3007` can advance branch/head. T888 must run suites before calling unchanged `collect_result` (`kit/prompts/T888.md:9,11`), so it cannot observe the later normalized SHA before the final gate/push. Smallest ruling: define suite head as last worker/reviewer SHA, expressly allow the trusted D-1029 decision-only reorder just as proof does; otherwise own a hook in `github_env.py` and adjust empty-diff acceptance/dependencies. Do not run tests on a branch-mutating guess.
- S6 **Minor, real tests and trigger expectation:** `a11y.yml:76` explicitly contains `docs/architecture\.md`; T888 requires changing this doc. Most normal tasks also update architecture. Do not imply every docs-only change skips; tests use another docs path. Fail closed on fake repo missing a11y.yml (required by goal); if an existing actual `after` fixture with matching hand-off uses such repo and unexpectedly starts suites, report a plan gap rather than weakening fail-closed rule or editing existing tests. Current traced stub (`test_runner_after_smoke.py:79–88`) has no task branch; guard avoids spawn.
- S7 **Minor, reviewer/fix loop budget and idempotence:** brief's pending correction supersedes current step 5a/5b (`backup-runner.yml:550–551`) which starts fixes unconditionally. T887 draft only covers general worker/finding stops and `hold_hand_in`. Insert explicit last-renew guard everywhere, one suite repair entitlement across pre-/post-review, no new worker on stop. If no new commit or repeated red poll, do not spend another repair. Record pending without log/lane writes, including standalone `--suites`.
- S8 **Minor, previous heads:** result from a prior green head is not evidence of green on a later fix. The prompt explicitly allows keeping that prior verdict after suite fix; for unrelated findings fixes it says a new head gets same run first. Pin difference and when main/rule changes a prior not-needed verdict (selection base recorded). No overstatement in log.

## Budget estimate (UNRUN)

| Owned file | Estimated changed lines |
|---|---:|
| `runner/handin_suites.py` | 220–310 |
| `runner/__main__.py` | 60–95 |
| `.github/workflows/backup-runner.yml` | 15–30 |
| `tests/test_runner_handin_suites.py` | 150–220 |
| Total | **445–655**, against 500 |

Four owned files exactly; shared docs excluded by prompt. This is an engineering estimate, not a measured diff; the upper end is credible given process management and test matrix. Do not cut safety/negative tests to force 500. Prefer a minimal implementation only if it passes all requirements; if estimate exceeds budget, split into supervisor + integration task or raise budget through plan. Context 23% before draft, exceeds after it; no Rust floor or sqlx step.

---

# T902 — dirty/behind PR skips merge wait

**Goal recap (3 lines)**
- Preserve cancelled/non-success behavior; classify successful-check PR state in a pure helper.
- Read list then PR detail; dirty/behind, merged/closed or successful empty list start runner now; API errors or unknown state wait.
- Keep 60 × 15-second cap, no new permissions, and no pipelining.

## Worker: read this first

1. Context already 14% against 12%; get plan owner fix before implementation. No edits to `runner/__main__.py`, `cycle.py`, `github_env.py`. Gate already checks out code (`backup-runner.yml:65`). New helper module is owned and stdlib only.
2. Preserve cancelled/failure branches exactly, before new API/helper/environment reads (`tests/test_ci_workflow.py:475–483` runs with only CONCLUSION and GITHUB_OUTPUT). Successful list empty is different from a failed request. Details missing state, malformed number, malformed JSON/field or failed helper must wait, never become run. Open `unknown` is not a signal to run.
3. Use one call per list and one detail call per successful nonempty list; no network in tests. Keep exactly 60 sleeps on persistent errors, then run anyway. Do not retry in a nested unbounded gh loop. No raw API errors or branch-controlled shell syntax in logs.

## Change map

| Path:line | Current anchor | Change |
|---|---|---|
| `.github/workflows/backup-runner.yml:4–8` | `gate then waits for the task's auto-merge` | Explain conflict/behind early exit. |
| `:57–60` | gate permissions include `pull-requests: read` | unchanged. |
| `:164–180` | `CONCLUSION` through env; cancelled emits `run=false`, other nonsuccess exits | unchanged. |
| `:181–187` | `gh api ... --jq '.[0] | if .merged_at then "merged" else .state end' ... || echo unknown`; `[ "$state" = "open" ] || ... exit 0` | Separate status/error; list number then detail; invoke helper; bounded wait. |
| `runner/merge_wait.py` | NEW | pure `decision`, CLI `main`. |
| `tests/test_runner_merge_wait.py` | NEW | pure matrix and actual step shell with fake commands. |
| `tests/test_ci_workflow.py:476–483` | test runs `step["run"]` through Bash | fixture model, no edit. |
| `docs/architecture.md`, `docs/decisions.md` | shared (`kit/prompts/T902.md:46`) | describe new decision policy. |

## Code sketch (UNRUN)

```python
# runner/merge_wait.py; UNRUN
import argparse


def decision(conclusion: str, state: str, merged: bool, mergeable_state: str) -> str:
    """The gate's D-6053/D-6061 decision, with unreadable open state held."""
    if conclusion == "cancelled":
        return "skip"
    if conclusion != "success" or merged is True or state == "closed":
        return "run"
    if state == "open" and mergeable_state in ("dirty", "behind"):
        return "run"
    return "wait"


def main() -> int:
    """Print exactly one decision; malformed arguments fail so the shell waits."""
    parser = argparse.ArgumentParser()
    parser.add_argument("conclusion")
    parser.add_argument("state")
    parser.add_argument("merged", choices=("true", "false"))
    parser.add_argument("mergeable_state")
    args = parser.parse_args()
    print(decision(args.conclusion, args.state, args.merged == "true", args.mergeable_state))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
```

Unknown/missing `merged` must not become trusted `true`. If closed or dirty/behind is readable but merged malformed, shell may conservatively wait; specify valid-field precedence in test. Prompt says merged/closed runs now, missing/unreadable mergeable state waits for open; don't globally reject a closed/merged PR because mergeable state is absent.

Workflow loop sketch (UNRUN; preserve existing early exits above it). Use `gh --jq` to get list number, with explicit empty sentinel distinct from `null`/unreadable. Use a non-whitespace separator to avoid Bash IFS collapsing empty fields; validate row format and number. No direct GitHub expression expansion in `run`.

```bash
# UNRUN; gate wait step, following lines 175–180 unchanged
for _ in $(seq 1 60); do
  if number="$(gh api "repos/${GITHUB_REPOSITORY}/pulls?head=${GITHUB_REPOSITORY_OWNER}:${BRANCH}&state=all&per_page=1" \
      --jq 'if type != "array" then error("bad list") elif length == 0 then "none" else .[0].number end' 2>/dev/null)"; then
    if [ "$number" = none ]; then echo "no PR: run now"; exit 0; fi
    if [[ "$number" =~ ^[1-9][0-9]*$ ]] && detail="$(gh api "repos/${GITHUB_REPOSITORY}/pulls/${number}" \
        --jq '[.state // "unknown", (.merged | tostring), .mergeable_state // "unknown"] | join("|")' 2>/dev/null)"; then
      if [[ "$detail" =~ ^(open|closed|unknown)\|(true|false)\|[A-Za-z0-9_-]+$ ]]; then
        IFS='|' read -r state merged mergeable <<< "$detail"
        if answer="$(python3 -m runner.merge_wait "$CONCLUSION" "$state" "$merged" "$mergeable" 2>/dev/null)"; then
          if [ "$answer" = run ]; then echo "PR ready for runner: run now"; exit 0; fi
        fi
      fi
    fi
  fi
  sleep 15
done
echo "PR still open after fifteen minutes: run anyway"
```

`gh --jq` expression support must be verified in actual installed gh (unrun here); if `error()` is unsupported, return a distinct invalid sentinel for non-array and fall through to wait. Handle empty/malformed detail as wait. A helper that exits nonzero *even while printing run* must wait; unexpected output or skip in a success branch must wait. Keep successful empty list as immediate run and never infer empty from no stdout or failure. A transient error should recover on a later round. The helper is not a shell command substitution to execute its output; compare literal output only. Quoted variables, no `eval` or untrusted interpolation. Header update and docs only other edits.

## Full test list (UNRUN)

All in `tests/test_runner_merge_wait.py`. A1 = named pytest and new behavior; A2 = every other runner/workflow test; A3 = no runner file changes/permissions unchanged; A4 = actionlint.

| Test function | Assertion and main failure |
|---|---|
| `test_open_dirty_and_behind_run` | Parameterized dirty/behind run, clean/unknown wait. Helper missing on main; live main shell waits for open dirty/behind. A1. |
| `test_other_open_states_wait` | unknown, blocked, clean, unstable, arbitrary, empty, wrong-case wait; dirty nearest positive. New helper absent. A1. |
| `test_merged_closed_and_non_success_precedence` | merged true or closed regardless of mergeability; cancelled skip even merged; any other non-success run. Mark existing behavior as parity, not new defect. A1. |
| `test_cli_prints_one_decision_and_rejects_invalid_merged` | exact stdout/exit and false vs true; invalid/missing arg nonzero. Main module absent. A1. |
| `test_wait_step_dirty_behind_details_run_without_sleep` | fake list number 7, fake detail returns dirty/behind, real/stub helper, zero sleeps and correct endpoint. Main reads only list, sleeps on open. A1. |
| `test_wait_step_list_error_and_detail_error_retries_60_times` | parameterize errors (including partial output on error); 60 sleeps and attempts, cap message; list error must not call detail. Main line 183–184 runs immediately on list error and never queries detail. A1. |
| `test_wait_step_transient_error_recovers` | first error, second dirty/behind or closed; exactly one sleep. Main exits on list error. A1. |
| `test_wait_step_unknown_empty_malformed_and_helper_error_wait` | wrong output, helper exit 1 + stdout run, empty fields, null/malformed number; cap, no unexpected immediate run. Main lacks helper/detail check. A1. |
| `test_wait_step_empty_list_runs_now` | true successful [] sentinel, zero detail/helper/sleep; unchanged behavior, mark parity. A1. |
| `test_wait_step_early_cancelled_and_failure_need_no_commands` | use existing minimal env pattern, no gh/python/sleep call; cancelled run=false only; unchanged. A2. |
| `test_wait_step_shell_arguments_are_data` | fake branch containing shell syntax is passed as a single argument, no sentinel file created; invalid PR number not used as endpoint. Main has no detail helper; preserve existing env safety. A1. |
| `test_workflow_pins_helper_detail_cap_and_permissions` | actual YAML step uses module and detail URL, 60/15 cap, gate permissions exact fixture from main, header dirty/behind. Main missing helper/detail/header change. A1/A3. |

Run actual workflow shell by extracting `id: wait` as `tests/test_ci_workflow.py:477` does. Use fake commands writing call counters to temp file, not relying on wall time. Stub gh must check its argument list and distinguish list from detail; don't use one stub that always emits expected classification regardless of endpoint. Use real helper for at least one integration case (with repo path available); stub python for failure modes. Run existing `tests/test_ci_workflow.py`, `tests/test_workflow_shell.py`, all runner tests, actionlint. Empty diff for listed runner files. No Rust/sqlx.

## Edge cases / plan gaps

- M1 **Blocker:** current context 14% vs 12%. `gen_prompts.py:544–552`, `plan_health.py:123–126`. Raise measured budget/trim scope in plan after T888.
- M2 **Minor, baseline test language:** goal `kit/prompts/T902.md:9` appropriately marks cancelled/failure and empty list unchanged; acceptance says new cases fail against main. Keep parity tests distinct from changed behavior. Existing `tests/test_ci_workflow.py:475–483` must pass without new env values, so no helper calls or vars above early exits.
- M3 **Minor, malformed data precedence:** list endpoint returning successful empty array runs; successful but absent/malformed number and detail error wait. Do not let `gh`'s error fallback or helper's failed stdout become run. Explicitly pin `merged == true` vs the string `"false"` and closed precedence over unknown mergeability. `backup-runner.yml:182–184` is the current fail-open path.
- M4 **Minor, time cap interpretation:** 60 × 15 sleeps are 900 seconds *plus request time*. Goal `kit/prompts/T902.md:9` calls this a fifteen-minute cap and keeps 60 rounds. If strict wall clock is desired, bound API/helper calls and total time; otherwise document polling cap, not a guaranteed 900-second elapsed cap. Do not add unbounded network retries. Existing `:181–187` has same request overhead.

## Budget estimate (UNRUN)

`runner/merge_wait.py` 30–40 lines, workflow 25–40 changed, tests 95–125, total 150–205 vs 200; three owned files, shared docs exempt. Context 14% now, needs adjustment. No coverage floor for Python in task prompt.

---

# T903 — default-off delta re-review

**Goal recap (3 lines)**
- Add strict default-off `delta_review` setting and only emit a true hand-off key when enabled.
- After actual findings fix only, let NEW reviewer 2 verify findings, delta and whole current diff of each changed file, with safe full-diff fallback.
- Keep all other review paths, proof, log bytes and Claude arguments unchanged; regenerate plan lock.

## Worker: read this first

1. Brief PF-NEXT8E overrides stale `kit/prompts/T903.md:9`: delta base is **reviewer 1's own** `git rev-parse HEAD`, not just session's after-the-fact read; mismatch means full review. Step 4b also needs the same explicit exception as step 4. Retain old exact sentence fragments for pins but qualify with a clear exception; do not leave a contradictory later unconditional full-diff instruction.
2. Keep all excluded review paths full: step 3c resync, 5a smoke, 5b prehandin, proof missing (including commit repair), suite red, and absent reviewed head. T888 is a predecessor (`kit/prompts/T903.md:9`); read its landed workflow before editing. DOC-ONLY T886 is orthogonal and must survive. No change to `review_proof` or `claude_args`.
3. Default false means *absent key*, not `false` or `null`; use `value is True`, not truthiness or `== True`. `runner/__main__.py:803–842` creates hand-off anew, so no stale true from previous attempt. No config dataclass field, no log metadata for this flag. T904 adds another optional hand-off key later; preserve it.
4. Guard delta context when main/merge base moves; a touched-files delta against a moving comparison base may not cover changes newly visible in the full diff. Require stable review base or whole review (gap D3). Don't use untrusted findings prose as a command. Record the reviewed SHA and main/merge base as explicit data, verify exact hashes.

## Change map

| Path:line | Current anchor | Change |
|---|---|---|
| `runner/__main__.py:460–469` | `except (OSError, ValueError, AttributeError): return 0` | Add strict `delta_review(settings)` similarly. |
| `runner/__main__.py:803–842` | `info = {...}`; `if not env.dry_run: ...write_text(json.dumps(info))` | Add optional key immediately before persistence. |
| `kit/runner.json:13–14` | `"smoke_ancestry_reuse": 5`, `_note` | Add `"delta_review": false` plus note. |
| `.github/workflows/backup-runner.yml:546` | reviewer runs `git rev-parse HEAD` itself; `it reviews the whole diff against main as usual (D-4720)` | Qualify exact exception, request reviewer 1's own reviewed SHA with findings. |
| `:547` | `read every changed file's whole diff plus the surrounding code of each change` | Same delta-only exception (brief). |
| `:548` | `A NEW reviewer subagent then reads the fix as in step 4` | Pass validated original reviewed SHA, findings and fallback rules. |
| `:543,550–551` | resync/held/fix/review paths | Explicit full-review default, preserve pins. |
| `:534` | `claude_args: --model ...` | byte-identical. |
| `scripts/check_plan_lock.py:43` | `"kit/runner.json",` | Shared lock update via `--write`; no script edit. |
| `tests/test_runner_delta_review.py` | NEW | strict settings, hand-off/log parity, workflow scope/pins. |
| `docs/architecture.md`, `docs/decisions.md` | shared per prompt `:46` | flag off, reviewer scope and lock decision. |

## Code sketch (UNRUN)

```python
# runner/__main__.py, UNRUN

def delta_review(settings: Path) -> bool:
    """D-6060/D-6061: default off, true only for the JSON boolean true."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("delta_review")
    except (OSError, ValueError, AttributeError):
        return False
    return value is True

# write_handoff, after the model-window block and before persistence
if delta_review(ROOT / "kit" / "runner.json"):
    info["delta_review"] = True
```

Use same checkout settings policy as `smoke_ancestry` in `build` (`runner/__main__.py:263`); do not quietly introduce network config lookup. Since workers may switch branches after hand-off, read only at hand-off, then use stored flag for the entire session. Never recalculate it in `--after` or log it at top level. If T888/T887 have lengthened `write_handoff` above 50 lines, extract optional decoration into a helper that preserves insertion order and exact JSON when off. `kit/runner.json` addition stays false; note says separate plan change activates it. After decision entry, regenerate `kit/plan.lock` with exact prescribed command, check lock matches.

### Workflow text insertions (UNRUN)

Proposed wording to insert, not replace the existing sentence pins:

- **4:** The one exception to the whole-diff review above is when the hand-off has `delta_review: true`, reviewer 1 returned `REVIEW-VERDICT: FINDINGS`, and this is the NEW reviewer after step 4c's findings fix; the explicit delta rules below then apply. All other reviews remain full. When this flag is present, reviewer 1 reports `REVIEWED-HEAD: <40-hex>` from its own `git rev-parse HEAD` before reading the diff, plus the comparison base it actually used, as separate lines before its unchanged final verdict line. Session records these as data. Immediately before starting the findings worker, the session reads the task branch `git rev-parse HEAD` itself and verifies equality with reviewer 1's reported head; if missing, invalid, mismatch, inaccessible, non-ancestor or comparison base moved, request full review. The session may not substitute its own later SHA as the reviewer base. T887 budget-stop takes priority over opening a findings worker.
- **4b:** The instruction to read every changed file's whole diff is the default; only the delta-enabled NEW reviewer after a FINDINGS round uses step 4c's narrowed scope, still reading the whole current diff and surrounding code of every touched file and verifying every original finding. All other reviewers follow the existing full-diff rule word for word. Avoid a reviewer prompt carrying both unqualified instructions.
- **4c:** Pass reviewer 1's actual head and report, not branch_note/last_failure, to reviewer 2 only for the delta-enabled findings round. Reviewer 2 starts by resolving current task SHA itself (as today), verifies reviewer 1's base is valid, reachable ancestor of current head, and no merge commit between them (`git rev-list --merges <base>..HEAD`, checked exit). Verify the comparison base/range used by reviewer 1 is still valid. Any absent/ambiguous base, failed check, merge, mismatch, or unsafe path parse means whole review. If valid, read `git diff <reviewed head>..HEAD` plus all file changes from `git diff --name-status -z --no-renames <reviewed head>..HEAD` (no-renames treats a rename as delete+add). For every such path, review its entire current diff against main, plus surrounding code. Quote and pass path arguments after `--`, no shell interpolation; do not exclude removed paths or a rename's source. Recheck every original finding, including those in files not touched by the fix. Reviewer still reads current SHA itself, gives exact existing verdict over that head, and session passes all reviewer IDs. If review base/head proof is uncertain, whole diff. Do not weaken review proof checks.
- **3c, 5a, 5b and T888 suite-red path:** full diff always, even with delta switch true. `review_missing` proof repairs and reviewer model fallback retain their original scope; never accidentally route an unrelated new reviewer through findings delta.

A full diff fallback is a successful choice of review scope, not a plan-gap or attempt charge. If there is no fix commit, the reviewer still must check all original findings; no empty delta can itself prove them fixed. A budget stop ends per T887 rather than requesting a fix.

## Full test list (UNRUN)

All in `tests/test_runner_delta_review.py`; A1 = named pytest and new behavior, A2 = existing runner/workflow tests, A3 = exact off hand-off/log parity & unchanged args, A4 = lock/actionlint. Snapshot parity should use captured expected main shape (incl. T888/T887 landed changes) with deterministic fake environment, not compare two codepaths that share a newly broken implementation. Use `tests/test_runner_model_window.py:203` and `tests/test_runner_handin_smoke.py:107` for `write_handoff` stand-in patterns.

| New test function | Assertion / nearest wrong input / main failure |
|---|---|
| `test_delta_setting_accepts_only_true` | true only; false, missing, null, 1, "true", [], {}, top-level array, invalid JSON/UTF-8, missing file return false. Main no reader. A1. |
| `test_default_off_and_missing_key_match_main_handoff_and_log` | exact existing hand-off keys/order/values and serialized log rows, both claim and after/held/safety (deterministic fields); no optional key. This is baseline parity, not a behavior that should fail against main. A1/A3. |
| `test_delta_enabled_handoff_carries_true_only` | real `write_handoff` enabled, absent when disabled; second claim off after true has no stale key. Main lacks key. A1. |
| `test_delta_flag_does_not_add_cycle_log_fields` | use main report pipeline and fake `write_cycle_log`, switch on/off both omit flag from top-level cycle rows; proof fields preserved. Main baseline parity for absent flag; enabled positive hand-off is new. A1/A3. |
| `test_delta_workflow_uses_reviewers_own_head_and_mismatch_fallback` | step 4 includes reviewer own SHA, separate findings report, session pre-fix compare, mismatch means full. Main lacks delta exception/base. A1. |
| `test_delta_workflow_checks_merge_ancestry_and_current_base` | step 4c pins merge/failure/no base fallback, full review on changed comparison base; new head approval and each original finding. Main lacks delta instructions. A1. |
| `test_delta_workflow_reads_whole_touched_file_diffs_and_renames` | `git diff <reviewed head>..HEAD`, `--name-status`, no-renames or both rename paths, deleted paths, `--` argument separation; surrounding context. Main lacks delta instructions. A1. |
| `test_delta_workflow_scope_is_only_findings_round_in_4_and_4c` | 4 and 4b explicitly scoped same exception; 3c, 5a, 5b, review_missing and suites red are always full; no delta when off. Main lacks flag path. A1. |
| `test_delta_workflow_does_not_change_claude_args_or_proof_pins` | exact `claude_args` fixture from main; original verdict line, plain commit, T886 and T887/T888 sentence pins preserved. Baseline parity; new exception pins fail on main. A2/A3. |
| `test_delta_default_is_false_and_lock_tracks_runner_json` | config key is literally false, note present, lock check passes. Main lacks key/note. A1/A4. |

Workflow-text tests pin instructions, not actual model behavior; they do not prove a reviewer will obey them. Actual model behavior requires observed transcripts in a trial before enabling the flag. Add adversarial cases to builder's reviewer checklist: reviewer A reports findings for SHA A, task changes to B before fix; new main changes comparison base; merge commit in fix; a rename deletes sensitive path. All must fall back or inspect both paths. Run named tests and all runner/workflow suite unchanged, plan lock and actionlint; Rust/sqlx not applicable.

## Edge cases / plan gaps

- D1 **Blocker:** 26% context vs 25%, before draft and earlier workflow growth. Same exact measured context method above.
- D2 **Minor pending fix (known):** stale prompt says session `git rev-parse HEAD` before fix, while `backup-runner.yml:546` reviewer runs its own SHA before diff and `:547` requires every changed file's whole diff. Brief resolves: reviewer-owned head + equality check + step 4b exception. Amend goal and generated prompt before claim; otherwise the draft and acceptance text disagree. Keep exact existing proof/verdict line; findings report can carry separate reviewed SHA line.
- D3 **Blocker candidate, delta completeness on moving comparison base:** `backup-runner.yml:546` reviews whole diff against main; `:548` includes `git diff --stat origin/main...HEAD`; T903 goal `:9` names only merge-commit/no-head fallbacks. If comparison base shifts or reviewer used different range while no merge in task branch, new whole diff can include files not in fix delta. Smallest safe plan clarification: record reviewer 1's comparison base/merge-base, require equality and ancestor validity with checked git commands, full review on uncertainty/change. If stable merge base proves whole diff unchanged beyond touched paths, no unnecessary fallback. Do not let model choose based on guessed SHA.
- D4 **Minor, test contradiction:** acceptance demands off behavior equal main; goal `:9` also says *each* new case fails against main, including off parity. A meaningful behavioral parity test cannot both match main and fail on it. Explicitly label parity tests unchanged; require red-on-main only for feature tests, not import absence as sole proof.
- D5 **Minor, proof of model behavior:** tests requested are workflow text only; cannot prove reviewer actually obeys scoped instructions. Flag remains false. Before enabling require manual transcript spot check or a later explicitly owned enforcement task; don't claim new behavior proven from text pins alone.
- D6 **Minor, branch/path input:** `--name-status` without NUL or proper parsing can lose old rename path/deletion, filenames with tabs/newlines. Use `--name-status -z --no-renames` and argv-safe path handling; whole diff if parser not reliable. Missing or invalid SHA, `git diff` failure and empty unproven delta all fail toward full review.

## Budget estimate (UNRUN)

`runner/__main__.py` 15–35, workflow 12–30, `kit/runner.json` 2–5, tests 100–155 = 129–225 vs 250; four owned files. Shared lock/docs exempt. Context 26% before draft and previous tasks; adjust. No Rust coverage/sqlx.

---

# T904 — worker-only effort behind default-off task list

**Goal recap (3 lines)**
- First prove the installed Claude Code/pinned action can control the worker subagent's effort independently; stop on missing capability.
- For listed first-attempt non-resync tasks only, carry the task's effort through hand-off; empty/default leaves output byte-identical.
- Record actual applied effort on each existing after log row, not a guessed label; no claim/renew field, session/reviewer changes, or claude_args changes.

## Worker: read this first

1. **Hard execution gate (a).** The archive contains the action pin, not a verified installed CLI or Agent tool schema. `backup-runner.yml:502` pins `anthropics/claude-code-action@4fa93a88de49bbef68b10eb15aabedf28ca0e1ed # v1.0.271`; `:534` has session-level `claude_args`. Can't tell from the ZIP whether worker-only effort exists, is inherited, or is observable. Do not guess an `Agent(effort=...)` parameter, change session CLI args, or use web. Record actual command/version/help/schema evidence in decision entry. If unsupported, stop with `PLAN GAP:` and build none of (b)–(d). If cannot establish due to environment, report unverified capability, not a claim of nonexistence.
2. A configured hand-off effort is not actual applied effort. Only a proven actual value may enter `effort_applied`; absent or unsupported/unverified is `unknown`, not task label. No arbitrary CLI string may enter runner logs. Decide whether later fix-round workers on the same attempt get the override and how model fallback/mixed workers are represented (E3).
3. `attempts == 0` means first unspent attempt, including a free requeue; never use display attempt number, requeue count or last_failure. Use actual state entry, not graph overlay if the latter could shadow attempts. `resync` is already present in `info`, derived from `env.prepared` (`runner/__main__.py:815`). Check resync independently even if attempts zero. Do not break T903 optional flag or T888 pending quiet rows.
4. Read effort before close_handoff, not at the write-cycle-log line after deletion. `main:1184–1191` closes first. Safety step `backup-runner.yml:701` has no actual effort arg; with enabled hand-off it should log `unknown`, not infer from requested effort. No new log row for pending or existing SILENT result.

## Change map

| Path:line | Current anchor | Change |
|---|---|---|
| `.github/workflows/backup-runner.yml:502,534` | pinned action, `claude_args` | inspect installed action/CLI evidence; do not change args/pin. |
| `runner/__main__.py:362–371` | `claim_first` returns tuple filtering bad entries | similar safe loader, but reject ENTIRE effort list if any element not string. |
| `runner/__main__.py:460–469` | strict setting loader | precedent for exception handling. |
| `runner/__main__.py:809,811–815,840–842` | task merged with graph; info resync; save | add requested effort only under strict eligibility. |
| `runner/__main__.py:149–183` | `ap.add_argument("--after", ...)`, `--model-fallback` | add `--effort-applied` default empty or None; reject use outside after without echoing raw value. |
| `runner/__main__.py:1179–1191` | result/report, close_handoff, quiet, write_cycle_log | capture matching hand-off before close, add safe field only for actual existing after rows. |
| `.github/workflows/backup-runner.yml:541,544,548–551` | initial worker, model fallback, fix workers, step 5 | conditional worker-only instruction after (a), step 5 records actual evidence; preserve pinned text. |
| `.github/workflows/backup-runner.yml:701` | safety `python3 -m runner --after --outcome "$outcome" --log "$log"` | unchanged unless evidence-based effort arg available; unknown is correct. |
| `kit/runner.json:13–14` | existing setting/note pattern | empty `effort_tasks` list and note. |
| `scripts/check_plan_lock.py:43` | locked `kit/runner.json` | regenerate shared lock via prescribed script, don't edit script. |
| `tests/test_runner_effort.py` | NEW | strict config/attempt matrix/report parity and workflow pins. |
| `docs/decisions.md`, `docs/architecture.md` | shared paths | evidence of (a), precise semantics and future trial switch. |

## Code sketches (UNRUN, conditional on (a))

### Gate (a) evidence checklist, not an implementation guess

In actual builder job, inspect `command -v claude`, `claude --version`, `claude --help` and relevant installed action source and Agent schema exposed in session. These are proposed evidence commands, not executed here. Record the exact installed source/version and output excerpts establishing: session setting syntax and values; per-Agent override syntax/values; inheritance; whether a worker-only override can be set without changing reviewers/session and whether the applied value is actually reported. Do not print credential env or execution transcripts containing secrets. If schema lacks the needed capability or evidence is insufficient, stop. A session-level CLI flag alone is not a valid solution. No code from (b)–(d) before this proof. If actual value cannot be observed, use unknown and document that limitation; do not present the requested value as measurement.

### Settings and eligibility

```python
# UNRUN

def effort_tasks(settings: Path) -> list[str]:
    """D-6060/D-6061: first-attempt effort trial, off on malformed settings."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("effort_tasks", [])
    except (OSError, ValueError, AttributeError):
        return []
    return value if isinstance(value, list) and all(isinstance(v, str) for v in value) else []


def handoff_effort(tid: str, state_entry: dict, task: dict, resync: bool, listed: list[str]) -> str | None:
    """Only an eligible first unspent attempt of a listed task carries its task effort."""
    if tid not in listed or resync or state_entry.get("attempts", 0) != 0:
        return None
    value = task.get("effort")
    return value if value in ("low", "medium", "high") else None

# Inside write_handoff, before persistence, after earlier optional decorators:
selected = handoff_effort(tid, st.entry(state, tid), task, bool(info["resync"]),
                          effort_tasks(ROOT / "kit" / "runner.json"))
if selected is not None:
    info["effort"] = selected
```

`validate_tasks.py:420–421` says task effort low/medium/high; `:445–446` high only Opus. Those labels are source task values, not proof of actual supported Agent effort values. Use installed evidence to decide mapping; if requested task label unsupported for actual selected worker model, omit override and record unknown, or stop per plan owner's ruling. If state `attempts` malformed, `check_state` already validates state in `run:846–849`; don't let malformed attempt data accidentally select override. Preserve JSON key insertion and no new key when disabled. `effort_tasks` may include unknown IDs; no matching task means no effect; don't partially accept a malformed list. Add config note and leave empty.

### `--after` observation and report

```python
# UNRUN. Allowed applied values must be reconciled with gate (a)'s evidence.
# parse_args, before return:
ap.add_argument("--effort-applied", default=None)
# after parse_args:
if args.effort_applied is not None and not args.after:
    ap.error("--effort-applied needs --after")


def effort_report(handoff: dict, actual: str | None, session: str) -> dict[str, str]:
    """Only an enabled, matching hand-off gets a bounded applied-effort field."""
    if handoff.get("session") != session or "effort" not in handoff:
        return {}
    return {"effort_applied": actual if actual in ("low", "medium", "high") else "unknown"}
```

`main` calls `build` then `run` at `:1178–1179`. Capture `read_handoff()` before `run` for `args.after` only (before any finish/close), after matching session and task if feasible from read-only state. After existing report dict built, and before close, merge `effort_report` into report only when `args.after`. Preserve `quiet` logic for T888 suites pending and smoke pending; report may be printed locally, but no new persisted row for pending. Avoid adding effort to refused/mismatched lease rows unless they truly belong to same enabled attempt; clarify E4 if necessary. Use `getattr(args, "effort_applied", None)` if existing tests supply legacy `SimpleNamespace` args. `write_cycle_log` already omits nested handoff (`:1191`), so do not move requested effort into report for claims. Actual arg validation must not print secret-like arbitrary text on error; normalize unrecognized value to `unknown` rather than echo. Use approved actual values from (a), not a guessed set if different.

### Workflow insertions (conditional, UNRUN)

- Step 3: only when the hand-off contains `effort`, apply the evidenced worker-only Agent option to the eligible worker, using exactly the mechanism discovered in (a). Never alter session, reviewer, `claude_args`, global settings or environment to set effort. If worker model fallback occurs or override refused, actual effort is unknown unless verified by the installed mechanism. Preserve T887 budget/renew sentences, T888 suite instructions and T903 review scope. No unconditional new instruction to set effort.
- Step 5: when hand-off has effort, pass `--effort-applied <verified actual value>` on every existing `--after` call, including held/fix/pending repeats. If actual not verifiable, pass `unknown` or omit (runner records unknown). Treat it as fixed enumerated data, not arbitrary agent report interpolation. Every repeated `--after` preserves flags as existing instructions require. Safety step has no proven actual value and records unknown by default. If later fix workers use distinct effort, do not mislabel aggregate attempt as uniform; plan owner needs policy (E3).
- No change to step 4 reviewer effort or session model window args. No modifications to `cycle.Config`. Add D-entry with gate evidence and shared architecture note; regenerate lock; list remains empty until later trial plan change.

## Full test list (UNRUN; only after capability proven)

All new cases in `tests/test_runner_effort.py`. A1 = named pytest and new behavior; A2 = all other runner/workflow tests; A3 = empty-list exact hand-off/log parity; A4 = claude_args unchanged, D-entry evidence, lock, actionlint. Use fake task/attempt state and deterministic report/log spies; use actual `entry.main`/`write_handoff` rather than only testing helpers.

| New test function | Assert / nearest wrong input / main failure |
|---|---|
| `test_effort_tasks_strict_all_string_list` | [] default, missing, bad JSON/UTF-8, top-level list/null, key string, ["T001",1] rejects entire list; ["T001"] accepted. Main reader absent. A1. |
| `test_empty_and_missing_effort_list_match_main_handoff_and_rows` | exact existing bytes/keys/order for hand-off, claim, after, held, renew; no new key. Baseline parity, not supposed to fail against main. A3. |
| `test_listed_first_attempt_has_requested_effort` | attempts 0, listed, non-resync carries correct task label; unrelated keys preserved including T903. Main lacks key. A1. |
| `test_listed_free_requeue_still_has_effort` | attempts 0 with previous outage/usage/plan-gap/free requeue metadata, still enabled; contrast attempts 1. Main lacks key. A1. |
| `test_retry_resync_and_unlisted_never_carry_effort` | listed attempt>0, listed resync even attempt 0, unlisted attempt 0, absent effort label: no key. Positive enabled case tests wiring. A1. |
| `test_after_records_actual_effort_before_handoff_is_closed` | use real main pipeline, requested low / actual medium => medium; file deletion after capture; absent arg => unknown. Main parser refuses new flag/no log field. A1. |
| `test_held_and_final_after_rows_and_safety_record_effort` | enabled attempt: held row and final row actual passed; safety no argument unknown; T888/smoke pending no log row. Main lacks field. A1/A2. |
| `test_unenabled_or_mismatched_handoff_ignores_effort_argument` | no hand-off/key or wrong session => no key even with arg; reject raw strings safely, unknown for enabled unrecognized actual. Main parser refuses arg. A1. |
| `test_claim_and_renew_rows_never_gain_effort_applied` | enabled claim hand-off carries request; cycle row/renew has no applied key; flag outside after rejected. Main lacks positive hand-off and flag. A1. |
| `test_workflow_effort_is_worker_only_and_conditional` | step 3 names exact proven worker-only setting and checks hand-off key; no global/session/reviewer config, step 5 `--effort-applied`; existing `claude_args` exact baseline and old pins remain. Main lacks new instructions. A1/A4. |
| `test_effort_default_empty_note_and_lock` | key [] and note, lock matches, D-entry cites actual version/command/evidence (avoid brittle transcript exact output pin, inspect manually). Main lacks key. A1/A4. |

Do not assert session setting inference as worker-only proof. Test model-window fallback/mixed worker behavior per ruling E3 and actual installed schema. Use no real tokens or network in tests. Run all named pytest and remaining runner/workflow tests unchanged, plan lock, actionlint. No Rust coverage or sqlx.

## Edge cases / plan gaps

- E1 **Blocker, capability unproven:** goal `kit/prompts/T904.md:9` explicitly says settle from installed CLI/action schema/source, stop if worker-only effort impossible; archive `backup-runner.yml:502,534` only proves pinned action/session args. Can't tell if supported. Smallest resolution is evidence-gated builder discovery and stop if not; no fabricated parameter. If unavailable, report gap with evidence and leave all code unchanged.
- E2 **Blocker, context:** 26% vs 25% before draft and prior T903/T888 growth. Adjust through plan owner before claim. T904's dependencies include T903 and older owners; no overlap if serially merged.
- E3 **Minor or blocker for accurate measurement, mixed worker/model effort:** goal `:9` says worker-only and each after row records applied value, but `backup-runner.yml:544` can change worker model alias on refusal and `:548–551` creates new fix workers. One field cannot truthfully describe differing effort across workers unless defined. Ruling needed: initial worker only vs all workers in first attempt, and field represents initial worker actual vs all same/unknown. Smallest safe choice: specify semantics (e.g. initial worker's verified effort; unknown if no evidence), never use label as fallback. Do not lower reviewer effort when worker model changes.
- E4 **Minor, log lifetime/scope:** `runner/__main__.py:1184–1191` closes before write; brief references old line 1189. Capture before close, validate matching attempt/session; held rows use same hand-off, safety unknown. Quiet pending remains no row, not an exception requiring new row. Clarify whether refused/stale after is included; default omit foreign hand-off metadata. Test final row not losing evidence on deletion.
- E5 **Minor, baseline contradiction:** `kit/prompts/T904.md:9` says all new cases failing main but empty/missing list behavior equal main. Parity cases unchanged by definition; separate from red feature tests, no weakened existing assertions.
- E6 **Minor, malformed config:** `claim_first` precedent `runner/__main__.py:371` drops non-string entries, but T904 explicitly wants [] when value not a list of strings. Reject entire mixed list. `bool`/integer JSON values and top-level non-object fall back safely. No plan lock mutation without owner/decision.

## Budget estimate (UNRUN)

`runner/__main__.py` 35–60 lines, workflow 8–20, `kit/runner.json` 2–5, tests 105–170 = 150–255 vs 300; four owned files. Shared lock/docs exempt. Evidence step might end task before any edits; not an implementation pass. Context 26% now, needs adjustment. No Rust/sqlx.

---

# Consolidated plan-gap candidates and integration rulings

Severity is a recommendation for overseer review; candidates needing policy/evidence are not presented as confirmed bugs in unbuilt code.

| Task | Gap | Evidence (path:line, quoted) | Severity | Smallest plan fix |
|---|---|---|---|---|
| T888 | S1 context + draft growth | `gen_prompts.py:544–552` `total = len(prompt.encode("utf-8")) + sum(...)`; 180,528 bytes vs 184,000 limit | Blocker | Recompute after predecessors/draft; authorize larger context or trim/split. |
| T888 | S2 private redactor vs empty-diff | `github_env.py:225` `def _redact_gate_row`; `kit/prompts/T888.md:11` empty github_env diff | Minor | Explicitly sanction existing read-only import or predecessor public wrapper. |
| T888 | S3 startup/build/no-test classification | `prehandin.sh:274–278` `No test ran ... Not judged here`; `T888.md:9` missing tool/timeout | Blocker | Differentiate real source failure from unavailable infra; decide missing report and timeout scope. |
| T888 | S4 child credential and cleanup boundary | `webserver.ts:114–116` inherits env; `github_env.py:235` four names; workflow `:557–562` stops smoke only | Blocker candidate | Minimal safe env, fake DB, own process cleanup; separate task if stronger sandbox needed. |
| T888 | S5 runner reorder after suite check | `github_env.py:2858` `head = self._hand_in_in_order(...)`; `:2993–3007` ref may advance | Blocker if exact final SHA required | Allow trusted doc-only reorder or own post-normalization hook. |
| T888 | S6 docs trigger and fixture guards | `a11y.yml:76` `docs/architecture\.md`; `tests/test_runner_after_smoke.py:79–88` stubbed collect | Minor | Use correct positive/negative paths and guard before spawn; no weakening rule. |
| T888 | S7 fix budget and red idempotence | workflow `:550–551` existing unconditional fixes; brief pending stop guard | Minor (required fix) | Patch goals and workflow; one entitlement, latest renew stop terminates. |
| T888 | S8 earlier SHA labels | `T888.md:9` `its result is recorded with that head's SHA` | Minor | Separate prior green reuse after suite fix from new unrelated head. |
| T888 | Line budget risk | `T888.md:48` `500 changed lines` vs estimate 445–655 | Minor, blocker if measured over | Split or authorize budget; don't cut safety tests. |
| T902 | M1 context | 105,273 bytes, 14% vs `T902.md:47` 12% | Blocker | Update measured limit after T888. |
| T902 | M2 baseline parity | `test_ci_workflow.py:480–483` minimal env; `T902.md:9` unchanged cases | Minor | Keep existing exits/parity tests, distinguish red cases. |
| T902 | M3 error vs empty/invalid | workflow `:182–184` `|| echo unknown` then not-open runs | Minor (required fix) | Checked list/detail/helper status, explicit empty sentinel. |
| T902 | M4 nominal cap vs elapsed | workflow `:181–187` 60 sleeps plus API | Minor | Clarify polling cap or add bounded absolute deadline. |
| T903 | D1 context | 205,599 bytes, 26% vs `T903.md:48` 25% | Blocker | Recompute and authorize. |
| T903 | D2 reviewer-owned SHA + 4b | workflow `:546` reviewer own rev-parse, `:547` every changed file | Minor (required fix) | Amend prompt to brief; mismatch full review. |
| T903 | D3 comparison base movement | workflow `:546` whole diff against main; `:548` `origin/main...HEAD` | Blocker candidate | Compare reviewed range/base, fallback on uncertainty/movement. |
| T903 | D4 parity contradiction | `T903.md:9,11` off equals main and each new case fails main | Minor | Label parity unchanged. |
| T903 | D5 workflow pins not actual model proof | `T903.md:9` workflow-text cases | Minor | Require observed trial transcripts before enabling. |
| T903 | D6 rename/delete/path parsing | `T903.md:9` `--name-status` | Minor | NUL + no-renames or both paths, whole fallback on failure. |
| T904 | E1 worker-only capability | `T904.md:9` `stop and report PLAN GAP`; workflow `:502,534` only pin/session args | Blocker (evidence gate) | Installed CLI/Agent schema proof, stop if unavailable. |
| T904 | E2 context | 205,951 bytes, 26% vs `T904.md:48` 25% | Blocker | Recompute after T903 and authorize. |
| T904 | E3 mixed worker effort | workflow `:544` fallback; `:548–551` new workers | Minor / blocker for metric integrity | Define per-attempt actual meaning, unknown when not verifiable. |
| T904 | E4 capture and scope | `__main__.py:1184–1191` `close_handoff(result)` before log | Minor | Read matching hand-off before deletion; no new quiet row. |
| T904 | E5 parity contradiction | `T904.md:9,11` empty equals main and each new case fails | Minor | Mark parity unchanged, feature tests red. |
| T904 | E6 mixed config list | `__main__.py:371` filters entries; `T904.md:9` list of strings or [] | Minor | Reject entire invalid list. |

## Cross-task hand-off order and checks

- Actual graph `kit/tasks.json`: T888 deps T889/T887/T881/T882/T883/T884/T886; T902 depends on T888 and T883/T884/T886/T887; T903 depends on T902, T888, T889 and prior owners; T904 depends on T903 and prior owners. Therefore no simultaneous shared-file editing should be planned. T910 is not a direct T888 dependency; do not assume its code is present until fresh main check. Re-anchor all line citations at claim because shared files change.
- T889 handles `suites_failed` and `over_budget`; its draft `docs/handoff/drafts/T889.md:21–23` notes generic failure routing and WIP marker. T887 draft `:11–14,26–29,87–88` keeps budget reporting separate, guards `over_budget` holds, and enforces stop on worker/finding rounds. T888 must extend guards for 5a/5b/suites (brief); T903/T904 must preserve them.
- T888 new `--suites` CLI/state records must not affect switch-off parity in T903/T904 relative to *their* fresh main. New hand-off optional keys should append without rebuilding/reordering the entire dict. `runner/__main__.py:1191` excludes nested handoff from cycle rows; keep that invariant. Capture T904 requested effort only for after observation and no pending row.
- Workflow exact pins: `tests/test_runner_handin_smoke.py:115–124` step 3/5b sentence and four `smoke.sh` strings; `tests/test_runner_review_proof.py:286–293` own SHA, verdict, new reviewer, plain commit; `tests/test_ci_workflow.py:475–483` cancelled/non-success minimal env. Existing tests may not be edited unless plan owner explicitly changes scope. Check newly landed T887/T888 sentence tests before T903/T904. T886's DOC-ONLY hardening D-6092 (`docs/decisions.md:3086`) is outside these edits.
- T903/T904 own `kit/runner.json` and share lock rewrite only because that file is locked (`scripts/check_plan_lock.py:43`); T888/T902 do not own it. No draft author should edit graph/prompts/lock as if a builder owns them. Overseer should regenerate and re-lock plan in separate approved plan PR, after ruling and measured budgets, before claim.
- No Rust sources changed by any of the four; Rust clippy/fmt/sqlx and coverage-floor additions are not applicable to the scoped behavior, though full smoke/end routine remains the repository's required regression gate. Python stdlib/ruff, actionlint and workflow tests are applicable; all unrun.

## Final acceptance checklist for the overseer

1. Resolve context limits before adding drafts to reads; recalculate with current prompt, predecessor-owned file sizes and draft bytes. Record approved budget changes in plan; do not waive plan_health implicitly.
2. Settle T888 startup/timeout/cap and exact-head normalization policy, redactor import, environment/cleanup boundary and shared fix accounting; validate line budget after actual patch.
3. Merge T889/T887 and needed predecessor decisions; check T910 status and actual token boundary before T888. Then T888 -> T902 -> T903 -> T904 in graph order.
4. Correct pending goal wording in task graph and generated prompts (T888 held log, stop guards; T903 reviewer-owned base and step 4b exception). Preserve existing sentence pins and proof behavior.
5. For T904, obtain actual installed CLI/action/Agent schema evidence before coding. Stop if worker-only effort is unsupported or cannot be established. Define telemetry semantics before enabling trial.
6. For each task run new tests against main (new behavior red; parity tests green), then patched named tests, all existing runner/workflow tests and actionlint; recheck protected empty diffs and permissions. Run ruff, normal end routine, lock check where owned. No test weakening or false green on skipped/unrun.
7. D-5996 requires an Opus check on fresh main and repeated tests to expose flakes (`docs/decisions.md:3041`). This report is a static pre-claim draft, not that approval or execution. The four proposed draft sections are suitable for that next review, not for blind application as a patch.
