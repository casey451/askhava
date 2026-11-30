# Fable's efficiency rulings, November 30, 2026 (about 04:15Z, 9:15 pm MST Nov 29)

Casey answered "Yes" in a live turn when asked whether Fable should rule on five efficiency changes, with the evening overseer to plan and build them. His standing words: "I want all tasks to be increasing build speed and reducing claude token use."

These rulings come from Fable, reading origin/main 56dbb2028 and kit-state. Nothing was run. **For the evening overseer:** reserve a decision number, put rulings 1, 2, 3 and 5 into one plan PR, and log ruling 4 as deferred.

## 1. Sonnet default: keep D-6041, widen only to test-only harness tasks (order 2)

- **Reason:** Sonnet's Opus saving disappeared on sensitive multi-file code.
  - T871 merged on the first try: worker 1.81M, reviewer 0.51M.
  - T857 and T865 both missed the first try, with reviewer cost 4.45M and 4.37M against a 1.03M median.
- **Stays on Opus:** application code for child safety, privacy, money, licensing, consent, security and recovery; multi-crate builds; and anything that owns `runner/` or workflows (BUILD_BRIEF.md:495-498).
- **Moves to a Sonnet worker with an Opus reviewer:** T880 and T761, both small test-only harness tasks (the T907 pattern: 0.47M/0.23M, first try). This holds only if `check_models` passes unchanged; Fable did not run it.
- **Retries stay on Opus.** `attempt_model` (runner/cycle.py:388) already does this, since `models` has no fable key.
- **Change:** plan PR only. That covers the `kit/tasks.json` model fields, the regenerated prompts and a decision entry. No harness task and no `kit/runner.json` change.
- **Saving:** about 1–2M Opus tokens per moved task.

## 2 and 3. One new harness task, T914 `lane-cache-test-timeout` (order 1)

- **Cache fix:** the gate hands a `pull_request` run over to `gh workflow run --ref main`, as the hourly tick already does (backup-runner.yml:145-160, D-518). A merged PR's ref cannot write the cache, but a dispatched run on main can.
  - Today a pull_request-event lane run could not save ("token has no writable scopes"), so the next job rebuilt cold.
- **Timeout:** `scripts/smoke.sh` runs a plain `cargo test --workspace --locked` with no per-binary limit. Set Cargo's target runner to a new `scripts/test_timeout.sh` (`timeout 300`) that prints the binary's name and retries once, on a timeout only. An assertion failure is never retried, so no test is weakened.
  - Today `app/server/tests/static_files_route.rs` hung and the pre-session smoke hit its 2,100 s cap.
- **Owns:** `.github/workflows/backup-runner.yml`, `scripts/smoke.sh`, new `scripts/test_timeout.sh`, and new `tests/test_runner_pr_handover.py` and `tests/test_smoke_timeout.py`.
- **Size:** about 200 lines, with an Opus worker and an Opus reviewer.
- **Deps:** T887 and T843. T888 and T514 (the queued owner of `smoke.sh`) gain T914 as a dep.
- **claim_first:** right after T913, before T888. Re-check the T888, T903 and T904 draft anchors by script.
- **Not folded into T888:** T888 is already 650 lines at high effort.
- **Saving:** about 10 minutes per task from the cache, and about 25–30 minutes per hang (the 2,100 s cap drops to at most 600 s).
- **Exception noted:** D-6104 said no new tasks except for safety. T914 is an exception on Casey's "Yes" today.

## 4. Overlapping the next job's setup with the merge wait: defer

- **Reason:** a push to `main` cancels a backup job in setup (2 h lost on Nov 29, D-6104). An overlapped setup would build on a stale main and be cancelled when the merge lands.
- **When to revisit:** after ten tasks of the `setup min` and `cache hit` log fields once T914 is in. Decline for good if warm setup is 5 min or less; reconsider as a harness task if it is over 8 min.
- **Saving at stake:** about 3–6 min per task.

## 5. Bundling tiny tasks: allowed, as a plan-merge rule (order 3)

- **How:** the runner claims one task at a time, so bundling means merging two QUEUED, zero-attempt tasks into one id. The new id takes the union of owns, deps, requirements and tests.
- **Conditions:** same type, model and review class; at most 5 files and 200 lines combined; sensitive application code is never mixed with anything else.
- **Qualifying today:** no pair. Only five queued tasks are 120 lines or under (T136, T749, T761, T880, T890), and their deps differ.
- **Scope:** the rule applies to new tasks from now on, starting with T914.
- **Saving:** about 0.6–0.7M tokens and one setup-and-merge cycle per pair (the T907, T789 and T832 floor).
