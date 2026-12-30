"""`python3 -m runner`: one runner cycle from code (D-486, BUILD_BRIEF.md:205-292, D-479, D-483).

Both starters run this: the Actions runner (`backup-runner.yml`, RUNNER_STARTER=actions) and the
scheduled routine (Appendix A, RUNNER_STARTER=routine). It prints one line with the result and one
line of JSON with what changed.

  python3 -m runner                 one cycle; a claimed task is handed to this session (`handed_off`)
                                    unless RUNNER_WORKER_CMD runs it (runner/github_env.py)
  python3 -m runner --after [--transcript P ... | --worker-agent ID ...] [--reviewer-transcript P ...
                    | --reviewer-agent ID ...] [--outcome submitted|tests_failed|plan_gap|usage_limit|...]
                                    finish the handed-off task: path check (git diff --no-renames),
                                    model check from the transcripts, the review proof (a reviewer
                                    approved the exact head, a worker made each commit: runner/
                                    review_proof.py; `review_missing` held once per rule, D-3728),
                                    the pre-hand-in gate (main's
                                    scripts/prehandin.sh --quick on the head; red: `prehandin_red`,
                                    lease kept, up to 2 fix rounds, then a failed attempt, D-1300),
                                    on a fix round's head the runner's own full smoke (`smoke_pending`
                                    while it runs, nothing pushed; red: `smoke_red`, held once, D-3530),
                                    review record (reviewed_sha and lease) pushed, branch pushed,
                                    MERGE_PENDING. For a submitted head whose change main's E2e/Ally rule
                                    matches and that has no `--suites` result yet, the runner's own E2e
                                    and Ally run first (runner/handin_suites.py: `suites_pending` while
                                    it runs, nothing pushed; red: `suites_red`, held once, D-6028).
                                    `--outcome plan_gap --log "PLAN GAP: ..."` (also a
                                    tests_failed log opening with `PLAN GAP:`): the worker found only a
                                    plan change can unblock the task; the attempt counts, the task is
                                    BLOCKED (outbox item T###-plan-gap) until `--requeue --plan-fix`, or a
                                    plain `--requeue` for a mistaken report (D-2859)
                                    `--outcome api_error --log "session died of an Anthropic API error: <label>"`
                                    (the safety step, from `python3 -m runner.api_death`): with no hand-in
                                    and the task branch unmoved, QUEUED with attempts unchanged, at most 2
                                    in a row; 3 deaths within an hour write outbox item api-deaths (D-3443)
  python3 -m runner --suites        before the review: run (or poll) the runner's own E2e and Ally suites on the
                                    handed-off task's committed head when main's E2e/Ally rule matches it
                                    (runner/handin_suites.py, D-6028): `suites_pending` (call again),
                                    `suites_done`, `suites_none`, `suites_red` (held once for one fix round)
                                    or `suites_failed` (step 5's `--after` then ends the attempt); lease and
                                    IN_PROGRESS checked, no state, push or log row; nothing in a dry run
  python3 -m runner --renew         renew this session's lease (at least every 30 minutes while working)
  python3 -m runner --renew --note "TEXT"   also keep a short progress line on the task (D-5988)
                                    every renew of the claiming session also prints `budget: ok|wrap_up|stop
                                    <tokens>/<turns>` (or `budget: unknown`), the attempt's worker budget
                                    measured from the job's transcripts (runner/budget.py, D-6028)
  python3 -m runner --renew --role reviewer   the reviewer's first command: marks its transcript as the
                                    reviewer's, never counted in the worker budget (D-6035)
  python3 -m runner --record-proof N --evidence TEXT
                                    record stage N's named proof for scripts/stage_exit.py
  python3 -m runner --requeue T### --reason TEXT
                                    move a task BLOCKED outside its own work (push, no head,
                                    permission, stage proof, a mistaken plan-gap report) back to QUEUED, attempts unchanged and
                                    the reason as its last_failure (refused for a task out of attempts,
                                    or while any lease is live; recorded in `requeues`, D-583). FIX-MAIN
                                    only while main is red and FIX-MAIN is BLOCKED: it restarts with
                                    attempts 0 (D-1099)
  python3 -m runner --requeue T### --plan-fix D-### --reason TEXT
                                    give a task that used all its attempts exactly one more (on Opus)
                                    after a plan fix: since its last attempt started, D-### is new on
                                    main in docs/decisions.md and in the task's own `decisions` list, and
                                    its kit/tasks.json entry or prompt changed on main; once per decision,
                                    never under a lease that matters (D-677). The same lifts a task
                                    BLOCKED on a plan gap its worker reported, which keeps the attempts
                                    it has left (D-2859)
  python3 -m runner --reserve-decision --reason TEXT
                                    take ONE D-number from the live counter for a change made outside
                                    the runner (a plan change, a human fix): the next free number at or
                                    above `next_decision`, above main's highest entry and every reserved
                                    number, kept in `plan_reservations` with `next_decision` moved past
                                    it, and printed as `reserved D-####` (D-1058)
  python3 -m runner --restore-lanes end a fall back to one lane (`lanes_fallback`, D-620)
  python3 -m runner --warm-smoke    compile the smoke's Rust build of main into its cached target before the
                                    session (backup-runner.yml, no 600-second Bash call): the smoke's own
                                    tree, seed and pinned mtimes, then only its cargo compile steps; no
                                    state, lease or log written; always exit 0 (D-2007)
  python3 -m runner --pre-smoke     run the start routine's smoke (scripts/smoke.sh) on main's head before the
                                    session (backup-runner.yml, no 600-second Bash call, PRE_SMOKE_TIMEOUT):
                                    the smoke's own tree, seed and pinned mtimes; its result beside the
                                    smoke target is the start routine's smoke for that head in this job
                                    only; no state, lease or log written; always exit 0 (D-2028)
  python3 -m runner --resolve-merges
                                    close every MERGE_PENDING task whose pull request already merged
                                    with its checks finished, by the cycle's own rule (DONE only from
                                    Ci, Twin and Ally green on the merged head and equal trees; else a
                                    red main), before the smoke warm-up (backup-runner.yml); with two
                                    or more lanes it starts refill runs for the other freed lanes at
                                    once; nothing else; no log row when nothing merged (D-3141)
  python3 -m runner --usage-reading FILE
                                    keep the plan usage the action reported about itself (the last
                                    `rate_limit_event` in its execution file) as usage.session_reading,
                                    which pacing reads while fresh (D-1155)
  python3 -m runner --after --model-fallback WHY ...
                                    the session found the model window's model refused and ran the
                                    attempt on the task's own models: the window is recorded as refused
                                    (`model_window_refused`, outbox item), the attempt is judged on the
                                    task's own models and costs nothing for it (D-2225)
  python3 -m runner --session-model [STATE_FILE]
                                    print `model=` (the orchestrating session's --model: the model
                                    window's while it is active and STATE_FILE, kit/state.json as the job
                                    read it, does not record it refused, else claude-sonnet-5-5) and
                                    `windowed=true|false`, for $GITHUB_OUTPUT; always exit 0 (D-2225)
  python3 -m runner --model-refused FILE
                                    after the session: when its execution file shows a session that
                                    never used a tool and was refused its model, record the window as
                                    refused, with an outbox item (D-2225)
  RUNNER_LANE                       the lane a backup-runner run serves (its gate picks it): the run
                                    claims only on that lane; unset, the first free lane (D-620);
                                    with two or more lanes every run that ends, whatever its result,
                                    starts one run per refill lane at once, with the job token, unless
                                    its own cycle found nothing it could claim (D-723, D-3140)
  --dry-run                         compute everything, push nothing, run no smoke test or worker
  --session ID                      the lease's session (default: the hand-off file, RUNNER_SESSION,
                                    or <starter>-<GITHUB_RUN_ID or random>)
  --state-ref REF                   the state branch (default claude/kit-state)

The state is validated by scripts/check_state.py first; an invalid state stops the cycle (exit 2).
Before claiming, scripts/pacing.py decides whether the task fits the usage windows (result `paced`
when nothing fits; the next cycle after the reset claims it), and scripts/plan_health.py checks the
task's plan first: a task with a plan gap gets a `plan_gap` mark, uses no attempt and is passed over
for the next eligible task (D-1350). Each cycle first merges main into claude/kit-state.
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import os
import random
import re
import subprocess
import sys
import tempfile
import unicodedata
import uuid
from collections.abc import Callable
from dataclasses import dataclass, fields
from datetime import datetime, timedelta, timezone
from pathlib import Path, PurePosixPath
from typing import Any

from runner import api_death, budget, cycle, handin_suites, hermes_intake, keeper as keeper_mod, lanes as lane_policy, model_window, outbox as outbox_mod, proof, review_proof, state as st
from runner.github_env import (AFTER_SMOKE_PENDING, AFTER_SMOKE_RED, PREHANDIN_RED, SMOKE_PRE_LOG, GitHubEnv, alias_for,
                               _pre_result, find_transcripts, smoke_target_dir, state_diff)

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import check_code_docs  # scripts/, standard library only
import check_plan_lock  # scripts/, standard library only
import check_state
import pacing
import pii_scan
import plan_health
import progress
import stage_exit

from runner.cli_settings import (
    STARTERS, TASK_EFFORTS, CLI_EFFORTS, parse_args, starter_name, RunnerConfig, hermes_switch, KIT_KEYS,
    main_kit, plan_health_checker, lane_hint, locked_path, owner_review, lanes, claim_first,
    claim_order_setting, prefer_disjoint_crates, exclusive_crates, crate_cap, crate_doc_full, crate_doc_text,
    smoke_ancestry, delta_review, effort_tasks, handoff_effort, effort_applied, owner_paths, buried_commits,
    branch_note, HAND_IN_MARGIN, hand_in_by, handoff_smoke, DELTA_REVIEW_AREAS, delta_review_allowed,
)
from runner.cli_operations import (
    now_utc, api_outcome, budget_outcome, budget_latched, NOTE_SHAPES, clean_note, record_proof, requeue_task,
    plan_fix_requeue, reserve_decision, restore_lanes, model_refused, window_ended_note, keeper_armed,
    LOST_RACE_RETRIES, lost_race_retries, cycle_with_retries, state_refs, raced, refill, REFILL_STOP, tells,
    job_rows, job_row, job_sent, refill_starts, lane_report, start_refill,
)


HANDOFF = ".git/runner_handoff.json"  # local only: the session that claimed, for --after and --renew


def git_out(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=False).stdout.strip()


def repo_name() -> str:
    """owner/repo from GITHUB_REPOSITORY or the origin URL."""
    if os.environ.get("GITHUB_REPOSITORY"):
        return os.environ["GITHUB_REPOSITORY"]
    url = git_out("remote", "get-url", "origin").removesuffix(".git")
    return "/".join(url.replace(":", "/").split("/")[-2:])


def read_handoff() -> dict[str, Any]:
    try:
        found: dict[str, Any] = json.loads((ROOT / HANDOFF).read_text(encoding="utf-8"))
        return found
    except (OSError, ValueError):
        return {}


def session_id(args: argparse.Namespace, starter: str) -> str:
    if args.session:
        return str(args.session)
    if (args.after or args.renew or args.suites) and read_handoff().get("session"):
        return str(read_handoff()["session"])
    if os.environ.get("RUNNER_SESSION"):
        return os.environ["RUNNER_SESSION"]
    return f"{starter}-{os.environ.get('GITHUB_RUN_ID') or uuid.uuid4().hex[:12]}"


def build(args: argparse.Namespace, outbox_dir: Path) -> tuple[cycle.Config, GitHubEnv]:
    """The Config from main's kit/tasks.json and the real Env, with stage gating by scripts/stage_exit.py.

    The run's own checkout may predate main's plan (D-3619: T302 was claimed from an older graph that lacked
    its dependency T450), so everything below reads main's file at the head just fetched whenever the two
    differ, and no task is claimed this cycle when main's file cannot be read (`main_kit`, D-3797)."""
    local = KIT_FILE.read_text(encoding="utf-8")
    starter = starter_name()
    env = GitHubEnv(ROOT, json.loads(local)["tasks"], outbox_dir, repo=repo_name(), starter=starter,
                    runner_sha=git_out("rev-parse", "HEAD"), state_ref=args.state_ref, lease_ref=args.lease_ref,
                    dry_run=args.dry_run, clock=now_utc, pacing_line=pacing.status_line)
    kit, refusal = main_kit(local, env.main_head(), git_file)
    env.graph = kit["tasks"]

    def gate(state: st.State) -> set[str]:
        head = env.main_head()  # merges must be local for the ancestry check
        ancestor = stage_exit.git_is_ancestor(ROOT)
        nightly = stage_exit.gate_nightly(env.read_nightly(), head, ancestor)  # D-3795
        return stage_exit.passed_stages(kit["tasks"], state, nightly, {}, ancestor)

    def stage_proof(state: st.State, stage: str) -> tuple[dict[str, Any] | None, list[str]]:
        env.main_head()  # the nightly commit and the merges must be local for git to answer
        nightly = env.read_nightly()
        world = proof.World(nightly, stage_exit.git_is_ancestor(ROOT), git_file,
                            lambda s: progress.compute(ROOT, s, nightly))
        return proof.machine_proof(stage, kit["tasks"], state, world)

    cfg = cycle.Config(kit["tasks"], kit["models"], kit["protected_paths"], kit["shared_paths"], outbox_dir,
                       session_id(args, starter), now_utc, gate, pacing.make_pacer(kit["tasks"], ROOT, run_to_limit=run_to_limit_now()),
                       pacing.usage_recorder(ROOT),
                       owner_paths(ROOT / ".github" / "CODEOWNERS") if owner_review(ROOT / "kit" / "runner.json") else (),
                       lanes(ROOT / "kit" / "runner.json"), env.decision_numbers,
                       proof_stages=frozenset(proof.MACHINE_PROOFS), stage_proof=stage_proof,
                       lane_hint=lane_hint(os.environ.get("RUNNER_LANE", "")), locked=locked_path,
                       plan_health=claim_health(kit, refusal),
                       model_window=model_window.load(ROOT / "kit" / "runner.json"),
                       claim_first=claim_first(ROOT / "kit" / "runner.json"),
                       order=claim_order_setting(ROOT / "kit" / "runner.json"),
                       prefer_disjoint_crates=prefer_disjoint_crates(ROOT / "kit" / "runner.json"),
                       exclusive_crates=exclusive_crates(ROOT / "kit" / "runner.json"),
                       crate_cap=crate_cap(ROOT / "kit" / "runner.json"), crate_full=crate_doc_full(ROOT),
                       smoke_ancestry=smoke_ancestry(ROOT / "kit" / "runner.json"))
    env.smoke_ancestry = cfg.smoke_ancestry  # the pre-session step's skip and the start routine agree (D-3058)
    return with_hermes(cfg, ROOT / "kit" / "runner.json"), env


def with_hermes(cfg: cycle.Config, settings: Path) -> RunnerConfig:
    """`cfg` with the intake switch read from `settings`; the real git interface only while the switch is on."""
    on = hermes_switch(settings)
    return RunnerConfig(**{f.name: getattr(cfg, f.name) for f in fields(cfg)}, hermes_intake=on,
                        hermes_git=hermes_intake.CliGit(ROOT) if on else None)


KIT_FILE = ROOT / "kit" / "tasks.json"


def claim_health(kit: dict[str, Any], refusal: str | None) -> Callable[[st.State, str], list[str]] | None:
    """The plan-health check for the chosen kit; with a `refusal` (main's plan unreadable, D-3797) one that
    refuses every candidate with that reason, so the cycle claims nothing and STATUS.md says why (each
    candidate's `plan_gap` mark clears itself once main's plan reads again). FIX-MAIN is never checked."""
    if refusal is None:
        return plan_health_checker(ROOT, kit)
    print(f"runner: {refusal}")
    return lambda _state, _tid: [refusal]


def run_to_limit_now() -> Callable[[datetime, st.State], bool]:
    """The pacer's run-to-limit switch: kit/runner.json's model window with `run_to_limit`, judged at each
    claim's moment and state (D-2225); False outside it, once the limit closed it, or with no window."""
    window = model_window.load(ROOT / "kit" / "runner.json")
    return lambda now, state: model_window.run_to_limit(window, now, state)


def git_file(sha: str, path: str) -> str | None:
    """The file's text in that commit (`git show sha:path`), None when absent, for runner/proof.py (D-551)."""
    done = subprocess.run(["git", "show", f"{sha}:{path}"], cwd=ROOT, capture_output=True, text=True, check=False)
    return done.stdout if done.returncode == 0 else None


PREHANDIN_HOLDS = 2  # fix rounds a session gets for a red pre-hand-in gate before the hand-in fails (D-1300)
PREHANDIN_HELD = "prehandin_red"  # --after's result when it held the hand-in for a fix round; the lease stays held


REVIEW_HELD = review_proof.REVIEW_MISSING  # --after's result when it held the hand-in for a missing review proof (D-3728)
AFTER_SMOKE_HOLDS = 1  # fix rounds a session gets for a red runner smoke of a hand-in head (D-3530, D-6021)
SMOKE_PENDING = cycle.SMOKE_PENDING  # --after's result while that smoke runs: nothing pushed, no state or log row written
SMOKE_HELD = "smoke_red"  # --after's result when it held the hand-in for a red runner smoke; the lease stays held


def after(args: argparse.Namespace, cfg: cycle.Config, env: GitHubEnv) -> str:
    workers, reviewers = find_transcripts(args.worker_agent), find_transcripts(args.reviewer_agent)
    transcripts = list(args.transcript) + workers
    reviews = list(args.reviewer_transcript) + reviewers
    outcome, log = api_outcome(args.outcome, args.log, read_handoff(), env)  # free only with nothing handed in or pushed (D-3443)
    outcome, log = budget_outcome(outcome, log, read_handoff())  # a latched budget stop ends the safety hand-in (D-6103)
    outcome = cycle.session_outcome(outcome, log)  # a worker's plan-gap report blocks the task for a plan fix (D-2859)
    handoff = read_handoff()
    held = "; ".join(str(handoff.get(k)) for k in ("prehandin_log", "after_smoke_log", "suites_log") if handoff.get(k))
    if held and outcome != "submitted":
        log = f"{log}; the last pre-hand-in gate before it: {held}"  # the retry still reads why the gate was red (D-1300)
    fallback = model_window.is_refusal(args.model_fallback)  # any other text is no fallback (D-2225)
    if args.model_fallback.strip():
        line = cycle.model_fallback(cfg, env, args.model_fallback)
        if line:
            print(f"runner: {line}")
            env.log.append(line)
    # The review proof (D-3728); only the real GitHubEnv takes it, the tests' stand-in envs keep their signature.
    smoke = after_smoke_record(handoff)
    checked = {"proof": review_proof.Proof(workers, reviewers, handoff.get("branch_start"), dict(cfg.models)), "smoke": smoke} \
        if isinstance(env, GitHubEnv) else {}

    def collect(task: dict[str, Any], why: str = outcome, text: str = log) -> cycle.WorkerResult:
        # An HX task's head may differ from its patch commit only in docs/decisions.md (D-7427); a failure counts as
        # an attempt and never matches the free plan-gap retry's "not owned by".
        hx = why == "submitted" and str(task["id"]).startswith("HX")
        refused = hermes_intake.handin_refusal(task, env.branch_for(str(task["id"])), ROOT) if hx else ""
        if refused:
            return cycle.WorkerResult("tests_failed", log=refused, branch=env.branch_for(str(task["id"])))
        return env.collect_result(task, why, transcripts, reviews, text, **checked)

    result = cycle.after_handoff(cfg, env, suites_first(env, outcome, collect), hold_hand_in, own_models=fallback)
    if smoke:
        keep_after_smoke(smoke)
    return result


SUITES_PENDING = handin_suites.PENDING  # --after's result while the hand-in suites run: quiet, nothing pushed (D-6028)
SUITES_HELD = handin_suites.HELD  # --after's or --suites' result for a first red hand-in suite; the lease stays held


def suites_first(env: GitHubEnv, outcome: str, collect: Callable[..., cycle.WorkerResult]) -> Callable[[dict[str, Any]], cycle.WorkerResult]:
    """`after`'s `res_for`: a head with no hand-in suites result of its own gets the run first (D-6028). Pending and a
    first red answer a held WorkerResult (`hold_suites`), a red after the fix round `suites_failed` through the real
    `collect_result`; anything else, and every ineligible hand-in (`suites_head`), is `collect` exactly as before."""
    def res_for(task: dict[str, Any]) -> cycle.WorkerResult:
        found = read_handoff()
        head = suites_head(env, task, found, outcome)
        if not head:
            return collect(task)
        status, text = suites_answer(env, found, head)
        if status == handin_suites.FAILED:
            return collect(task, cycle.SUITES_FAILED, text)
        if status in (SUITES_PENDING, SUITES_HELD):
            return cycle.WorkerResult("submitted", log=text, head_sha=head)
        return collect(task)
    return res_for


def suites_head(env: Any, task: dict[str, Any], found: dict[str, Any], outcome: str) -> str:
    """The worker's committed head the hand-in suites run on, '' when none: only a `submitted` outcome on a real
    GitHubEnv outside a dry run whose hand-off file names the task and whose task branch exists locally (D-6028)."""
    if outcome != "submitted" or not isinstance(env, GitHubEnv) or env.dry_run or not found or found.get("task") != task.get("id"):
        return ""
    ref = f"refs/heads/{env.branch_for(str(task.get('id')))}^{{commit}}"
    got = subprocess.run(["git", "rev-parse", "--verify", "-q", ref], cwd=env.root, capture_output=True, text=True, check=False)
    return got.stdout.strip() if got.returncode == 0 else ""


def suites_answer(env: GitHubEnv, found: dict[str, Any], head: str) -> tuple[str, str]:
    """handin_suites.answer for `head`, its record kept as the hand-off's `suites` (never in a dry run: `suites_head`)."""
    record = dict(found.get("suites") or {})
    status, text = handin_suites.answer(record, env.root, env.main_head, head)
    fresh = read_handoff()
    fresh["suites"] = record
    (ROOT / HANDOFF).write_text(json.dumps(fresh), encoding="utf-8")
    print(f"runner: {text}")
    return status, text


def suites(args: argparse.Namespace, cfg: cycle.Config, env: GitHubEnv) -> str:
    """`--suites` (D-6028): the hand-in suites on the handed-off task's head, inside `after_handoff`'s lease and
    IN_PROGRESS checks; its hold always answers, so nothing is finished, pushed or written to kit/state.json."""
    seen = {"status": handin_suites.NONE}

    def res_for(task: dict[str, Any]) -> cycle.WorkerResult:
        found = read_handoff()
        head = suites_head(env, task, found, "submitted")
        if not head:
            print("runner: no suite run: a dry run, no hand-off for this task or no local task branch (D-6028)")
            return cycle.WorkerResult("submitted")
        seen["status"], text = suites_answer(env, found, head)
        if seen["status"] == handin_suites.FAILED:
            print(f"runner: {handin_suites.FAILED}: red again after the fix round; run step 5's --after, which ends the attempt")
        return cycle.WorkerResult("submitted", log=text, head_sha=head)

    def hold(res: cycle.WorkerResult) -> str:
        return (hold_suites(res) if seen["status"] in (SUITES_PENDING, SUITES_HELD) else "") or seen["status"]

    return cycle.after_handoff(cfg, env, res_for, hold)


def hold_suites(res: cycle.WorkerResult) -> str:
    """SUITES_PENDING while the hand-in suites run, SUITES_HELD for a first red (its text kept as the hand-off's
    `suites_log` and printed for one fix-round worker), else '' (D-6028)."""
    if res.outcome != "submitted":
        return ""
    if res.log.startswith(handin_suites.PENDING_LOG):
        print("runner: nothing pushed: run the same command again until a verdict (D-6028)")
        return SUITES_PENDING
    if not res.log.startswith(handin_suites.RED_LOG):
        return ""
    found = read_handoff()
    if found:
        found["suites_log"] = res.log
        (ROOT / HANDOFF).write_text(json.dumps(found), encoding="utf-8")
    print(f"runner: {SUITES_HELD}: held once; give the output above to ONE fix-round worker on the hand-off's model with "
          "step 4c's hand-off, commit the fix on the same branch, run --suites again, then the review over the new head "
          "and --after naming every worker and reviewer agent id (D-6028)")
    return SUITES_HELD


def after_smoke_record(handoff: dict[str, Any]) -> dict[str, Any] | None:
    """The runner smoke's record for `collect_result`: every hand-in with a hand-off file gets the runner's own full
    smoke of its head (D-3530, D-6021: the first round too, since its worker no longer runs the smoke), keyed to the
    head by the kept `after_smoke`; None without a hand-off file (no file to key the run to), so nothing changes."""
    return dict(handoff.get("after_smoke") or {}) if handoff else None


def keep_after_smoke(smoke: dict[str, Any]) -> None:
    """Keep the runner smoke's record (head, run, result) in the local hand-off file, so the next `--after` on
    the same head takes its result and a new head starts a new run (D-3530); no kit/state.json key."""
    found = read_handoff()
    if found:
        found["after_smoke"] = smoke
        (ROOT / HANDOFF).write_text(json.dumps(found), encoding="utf-8")


def budget_report(cfg: cycle.Config, env: GitHubEnv) -> str | None:
    """The `budget:` line of a renew by the claiming session (None for any other session or no hand-off, D-6028).

    Reads the worker transcripts started after the claim (budget.reading), keeps the reviewer and worker ids it
    saw in the hand-off's `budget` record, and latches a `stop` as `budget_stop` with the attempt: once read, every
    later renew of the attempt prints `stop` (D-6103). An unreadable transcript prints `budget: unknown`, or
    `budget: stop` once latched: the latch wins and is never cleared (D-6111). No write in a dry run."""
    found = read_handoff()
    if not found or found.get("session") != cfg.session:
        return None
    record = found.get("budget") if isinstance(found.get("budget"), dict) else {}
    latched = budget_latched(found)
    try:
        got = budget.reading(record.get("before") or [], record.get("reviewers") or [])
    except (OSError, ValueError):
        return budget.line(budget.STOP if latched else budget.UNKNOWN)
    task = next((t for t in cfg.graph if t.get("id") == found.get("task")), {})
    caps = task.get("budget") if isinstance(task.get("budget"), dict) else {}
    word = budget.STOP if latched else budget.verdict(got.tokens, got.turns, caps)
    found["budget"] = {**record, "reviewers": got.reviewers, "workers": got.workers}
    if word == budget.STOP and not latched:
        found["budget_stop"] = {"attempt": record.get("attempt"), "reading": f"{got.tokens}/{got.turns}"}
    if not getattr(env, "dry_run", False):
        (ROOT / HANDOFF).write_text(json.dumps(found), encoding="utf-8")
    return budget.line(word, got.tokens, got.turns)


def hold_hand_in(res: cycle.WorkerResult) -> str:
    """`after_handoff`'s hold: a missing review proof (hold_review), else a red pre-hand-in gate (hold_red_gate),
    else a running or red runner smoke of the hand-in head (hold_after_smoke); first a running or first red hand-in
    suite (hold_suites, D-6028). An `over_budget` hand-in is never
    held: no fix round starts past the budget, whatever gate prefix its log opens with (D-6028)."""
    if res.outcome == cycle.OVER_BUDGET:
        return ""
    return hold_suites(res) or hold_review(res) or hold_red_gate(res) or hold_after_smoke(res)


def hold_after_smoke(res: cycle.WorkerResult) -> str:
    """SMOKE_PENDING while the runner's smoke of the hand-in head still runs (the session runs step 5 again the
    same way); SMOKE_HELD for a red one while the hand-off counter `after_smoke_holds` is under AFTER_SMOKE_HOLDS,
    its output kept as `after_smoke_log`, printed for a new fix-round worker; else '' so `finish` fails the
    attempt as `tests_failed` with the output as `last_failure` (D-3530). Without a hand-off file nothing is held."""
    found = read_handoff()
    if not found:
        return ""
    if res.log.startswith(AFTER_SMOKE_PENDING):
        print(f"runner: {res.log}; nothing pushed: run --after again the same way until a verdict (D-3530)")
        return SMOKE_PENDING
    rounds = int(found.get("after_smoke_holds", 0))
    if not res.log.startswith(AFTER_SMOKE_RED) or rounds >= AFTER_SMOKE_HOLDS:
        return ""
    found.update(after_smoke_holds=rounds + 1, after_smoke_log=res.log)
    (ROOT / HANDOFF).write_text(json.dumps(found), encoding="utf-8")
    print(f"runner: {SMOKE_HELD}: hand-in held once; give this to a NEW fix-round worker on the hand-off's model with "
          "step 4c's hand-off, commit the fix on the same branch, have a NEW reviewer read it, then run --after again "
          "naming every worker and reviewer agent id (D-3530):\n" + res.log)
    return SMOKE_HELD


def hold_review(res: cycle.WorkerResult) -> str:
    """REVIEW_HELD when `review_proof.check` refused the hand-in and each rule it names still has its one
    hold (hand-off counters `review_holds_a`, `review_holds_b`), else '' so `finish` fails the attempt as
    `tests_failed` with the refusal log naming each commit and rule (D-3728). Without a hand-off file
    nothing is held. A held run writes no kit/state.json, as for a red gate. A rule (b) commit below the head
    (`buried_commits`) holds once too, with a line naming it: an omitted or mistyped `--worker-agent` id
    (D-1328) leaves a properly made commit unproven, so a re-run naming every id may pass (D-4908)."""
    found = read_handoff()
    rules = review_proof.rules_in(res.log)
    if not found or not rules or any(int(found.get(f"review_holds_{r}", 0)) >= 1 for r in rules):
        return ""
    found.update({f"review_holds_{r}": 1 for r in rules})
    (ROOT / HANDOFF).write_text(json.dumps(found), encoding="utf-8")
    buried = buried_commits(res.log)
    if buried:
        print(f"runner: {REVIEW_HELD}: commit(s) {', '.join(buried)} below the branch head lack Git's commit line "
              "(rule (b)); re-run --after naming every --worker-agent id (an omitted or mistyped id leaves its "
              "commits unproven, D-1328); if they were all named, history cannot be rewritten, so a NEW worker must "
              "redo that work on a fresh attempt (D-3728, D-4908)")
    print(f"runner: {REVIEW_HELD}: hand-in held once for rule(s) {', '.join(sorted(rules))}; run a NEW reviewer subagent on "
          "the reviewer model over the head (or, for (b), have a NEW worker redo the commit, then a NEW reviewer approve "
          "the new head), then run --after again naming every worker and reviewer agent id (D-3728):\n" + res.log)
    return REVIEW_HELD


def hold_red_gate(res: cycle.WorkerResult) -> str:
    """PREHANDIN_HELD when the pre-hand-in gate failed the hand-in and the session has used fewer than
    PREHANDIN_HOLDS fix rounds (counted in the local hand-off file), else '' so `finish` records the
    failure with the gate's output as `last_failure` for the retry (D-1300). A held hand-in does not write
    kit/state.json (only the cycle's runner_log.jsonl row is pushed): the session gives the printed output to a new worker, commits the fix on the same
    branch, has the reviewer read the fix and runs `--after` again. The gate's output is kept in the
    hand-off file, so a session that then ends without handing in (backup-runner.yml's safety step) still
    leaves it in `last_failure`. Without a hand-off file (RUNNER_WORKER_CMD, a test) nothing is held."""
    found = read_handoff()
    rounds = int(found.get("prehandin_holds", 0))
    if not found or not res.log.startswith(PREHANDIN_RED) or rounds >= PREHANDIN_HOLDS:
        return ""
    found.update(prehandin_holds=rounds + 1, prehandin_log=res.log)
    (ROOT / HANDOFF).write_text(json.dumps(found), encoding="utf-8")
    print(f"runner: hand-in held, fix round {rounds + 1} of {PREHANDIN_HOLDS}; give this to a new worker on the hand-off's "
          "model, commit the fix on the same branch, then run --after again. If a check names a script the branch "
          "lacks, merge origin/main into the branch (a plain merge, never a reset or rebase) (D-1300):\n" + res.log)
    return PREHANDIN_HELD


def renew(cfg: cycle.Config, env: GitHubEnv, note: str | None = None) -> str:
    """Renew this session's lease on the fresh state (update_state, D-515): the lane it holds, lane "1"
    when it holds none (which st.renew then refuses). With `note` (`--note`, D-5988) the cleaned line joins
    the task's `progress` in the same write; the lease is renewed exactly as without it. A renewed lease of the
    claiming session also prints its `budget:` line (budget_report, D-6028); the result is unchanged."""
    state = env.read_state()
    held = st.leases_of(state)
    lane = next((n for n, lease in held.items() if lease and lease.get("session") == cfg.session), st.LANE_ONE)
    task = str((held.get(lane) or {}).get("task"))

    def renewed_state(fresh: dict[str, Any]) -> dict[str, Any]:
        now = cfg.clock()
        out = st.renew(fresh, task, cfg.session, now, lane)
        return out if note is None else st.with_progress(out, task, clean_note(note), now)

    try:
        renewed = env.update_state(renewed_state)
    except st.LeaseError as err:
        return f"renew_refused: {err}"
    if renewed is None:
        return "lost_race"
    report = budget_report(cfg, env)
    if report:
        print(report)
    return "renewed"


def _prompt_for(task: dict[str, Any], tid: str) -> str:
    """The prompt file, or for FIX-MAIN (which has no file under kit/prompts) its goal text itself (D-501)."""
    path = str(task.get("prompt", f"kit/prompts/{tid}.md"))
    return path if (ROOT / path).is_file() or not task.get("goal") else str(task["goal"])


def write_handoff(cfg: cycle.Config, env: GitHubEnv) -> dict[str, Any]:
    """Tell the session what it was handed (task, branch, prompt, models, its reserved `decision_ids`),
    and remember the session for --after."""
    state = env.last_state or {}
    mine = next((lease for lease in st.leases_of(state).values() if lease and lease.get("session") == cfg.session), None)
    tid = str((mine or state.get("lease") or {}).get("task", ""))  # the lane this session claimed (D-620)
    task = {**st.entry(state, tid), **next((t for t in cfg.graph if t["id"] == tid), {})}
    info = {
        "session": cfg.session, "task": tid, "branch": env.branch_for(tid), "prompt": _prompt_for(task, tid),
        "model": cycle.worker_model(task, int(task.get("attempts", 0)), cfg.models) if task.get("model") else None,
        "reviewer_model": cycle.reviewer_model(task), "last_failure": task.get("last_failure"), "goal": task.get("goal"),
        # Non-empty only when the branch was made at the reviewed head: merge main in, resolve, nothing else (D-891).
        "resync": cycle.resync_log(task) if env.prepared.get("resync") else "",
        "decision_ids": list(task.get("decision_ids") or []),  # number new decision entries from these, in order (D-530)
        # The branch is already made, on top of an earlier pushed attempt when there is one: never recreate it (D-583).
        "branch_ready": bool(env.prepared.get("branch_ready")), "base": env.prepared.get("base"),
        "branch_note": branch_note(env.prepared),
        # The WIP ref this attempt's branch continues ('' when none): an earlier attempt's kept work (D-4720).
        "continued_from": env.prepared.get("continued_from") or "",
        # Origin's task branch at the claim ('' when absent; None when not prepared), so an API-error death
        # with the branch unmoved costs no attempt (D-3443).
        "branch_prepared": env.prepared.get("branch"),
        "remote_at_start": (env.prepared.get("remote_sha") or "") if env.prepared.get("branch_ready") else None,
        # The prepared branch's tip at the claim (`base_sha`; None when not prepared): review_proof's rule (b)
        # judges only commits after it (D-3728).
        "branch_start": env.prepared.get("base_sha"),
        # When the worker must have handed in: the lease's expiry less HAND_IN_MARGIN (D-1440, D-503). The lane
        # lease this session holds; lane "1"'s `lease` only when it holds none (the same fallback as `tid`).
        "hand_in_by": hand_in_by(mine or state.get("lease")),
        # The start smoke the claim was judged on: main's head, its source and its log, for the worker (D-6021).
        "smoke": handoff_smoke(state, env),
        # The worker budget's record (D-6028): fresh per claim; the transcripts already there are not this attempt's.
        "budget": {"attempt": int(task.get("attempts", 0)), "before": sorted(budget.transcripts())},
    }
    mark = model_window.mark_of(task)
    if mark and task.get("model"):
        # Only for a claim inside the model window: the aliases for the Agent calls and what to fall back to (D-2225).
        own = cycle.attempt_model(task, int(task.get("attempts", 0)), cfg.models)
        info["model_window"] = model_window.handoff_block(mark, own, task.get("reviewer_model"), alias_for)
    if delta_review(ROOT / "kit" / "runner.json"):  # off: no key at all, today's hand-off byte for byte (D-6060)
        if delta_review_allowed(cfg.graph, tid):  # nor for a task not cleared for it (D-6188)
            info["delta_review"] = True
    if effort := handoff_effort(tid, task, bool(env.prepared.get("resync")), effort_tasks(ROOT / "kit" / "runner.json")):
        info["effort"] = effort  # empty list, a retry or a resync: no key at all, today's hand-off (D-6060, D-6061)
    if not env.dry_run:
        (ROOT / HANDOFF).write_text(json.dumps(info), encoding="utf-8")
    return info


def run(args: argparse.Namespace, cfg: cycle.Config, env: GitHubEnv) -> str:
    problems = check_state.check(env.read_state(), lanes=cfg.lanes)
    if problems:
        print("state_invalid: " + "; ".join(problems[:10]))
        return "state_invalid"
    if args.after:
        return after(args, cfg, env)
    if args.suites:
        return suites(args, cfg, env)
    if args.renew:
        return renew(cfg, env, args.note)
    if args.record_proof:
        return record_proof(args, env)
    if args.requeue:
        return requeue_task(args, cfg, env)
    if args.restore_lanes:
        return restore_lanes(env)
    if args.reserve_decision:
        return reserve_decision(args, cfg, env)
    if args.usage_reading:
        return usage_reading(args.usage_reading, env)
    if args.model_refused:
        return model_refused(args.model_refused, cfg, env)
    if args.keeper_armed is not None:
        return keeper_armed(args.keeper_armed, env)
    if args.resolve_merges:
        return cycle.resolve_merged(cfg, env, now_utc())
    return cycle_with_retries(cfg, env)


def usage_reading(path: Path, env: GitHubEnv) -> str:
    """`--usage-reading FILE`: keep the plan usage the action reported about itself (the last
    `rate_limit_event` of its execution file) as state.usage.session_reading, through update_state, for
    pacing (D-1155). A file with no such event, or one that cannot be read, changes nothing."""
    from runner import usage_reading as reading_mod

    found = reading_mod.read_file(path)
    if not found:
        return "usage_reading_none"
    now = now_utc()
    window = model_window.load(ROOT / "kit" / "runner.json")
    note = env.outbox_dir / f"{model_window.ENDED_OUTBOX_ID}.md"

    def apply(fresh: st.State) -> st.State:
        out, why = model_window.close_on_limit(reading_mod.record(fresh, found, now), window, now)
        # The outbox item is written inside the transform, before its push, so that push carries it (D-2225).
        window_ended_note(window, why, env) if why else note.unlink(missing_ok=True)
        return out

    if env.update_state(apply) is None:
        note.unlink(missing_ok=True)
        return "lost_race"
    windows = ", ".join(f"{w} {found[w]['utilization']:.0%}" for w in ("week", "five_hour") if w in found)
    return f"usage_reading_recorded: {windows}"


# `--model-refused` results that change nothing: no kit/runner_log.jsonl row, so the session's own row stays the
# last one the keeper and the chain step read (D-2225).
MODEL_WINDOW_SILENT = ("model_window_inactive", "model_window_ok", "model_window_unread")
# Every result that writes no log row: those above, and `--resolve-merges` finding nothing to close (D-3141).
SILENT = (*MODEL_WINDOW_SILENT, cycle.NO_MERGED)


def session_model(args: argparse.Namespace) -> int:
    """`--session-model [STATE_FILE]` (backup-runner.yml, before the session, D-2225): `model=<ID>` and
    `windowed=true|false` for $GITHUB_OUTPUT. The model is kit/runner.json's window model while the window is
    active and STATE_FILE (kit/state.json as the job read it from claude/kit-state) does not record it
    refused, else claude-sonnet-5-5 (BUILD_BRIEF.md:500). A missing or unreadable file counts as not
    refused. Always exit 0; the workflow falls back to claude-sonnet-5-5 itself when nothing is printed."""
    window, now = model_window.load(ROOT / "kit" / "runner.json"), now_utc()
    state: st.State | None = None
    if args.session_model:
        try:
            found = json.loads(Path(args.session_model).read_text(encoding="utf-8"))
            state = found if isinstance(found, dict) else None
        except (OSError, ValueError) as exc:
            print(f"runner: state not read for the session model: {str(exc)[:200]}", file=sys.stderr)
    model = model_window.session_model(window, now, state)
    print(f"model={model}")
    print(f"windowed={'true' if model != model_window.SESSION_MODEL else 'false'}")
    return 0


def warm_smoke(args: argparse.Namespace) -> int:
    """`--warm-smoke` (D-2007): GitHubEnv.warm_smoke, before any state is read and with no cycle (only the
    PRE_SMOKE_STATE copy, to skip a smoke that will be reused, D-4281), its log lines and result printed; any
    failure is printed too and the exit is always 0, so the workflow step never fails the job (the session's own
    smoke then simply builds what is missing)."""
    env = GitHubEnv(ROOT, [], Path(tempfile.gettempdir()), repo=repo_name(), starter=starter_name(),
                    runner_sha=git_out("rev-parse", "HEAD"), dry_run=args.dry_run)
    env.smoke_ancestry = smoke_ancestry(ROOT / "kit" / "runner.json")  # one reuse rule with --pre-smoke (D-4281)
    try:
        line = env.warm_smoke()
    except Exception as exc:  # noqa: BLE001  # reason: a failed warm-up only leaves the smoke cold, never fails the job (D-2007)
        line = f"smoke warm-up failed: {str(exc)[:300]}"
    for row in env.log:
        print(f"runner: {row}")
    print(f"runner: {line}")
    return 0


def pre_smoke(args: argparse.Namespace) -> int:
    """`--pre-smoke` (D-2028): GitHubEnv.pre_smoke, before any state is read and with no cycle; the smoke's
    output (SMOKE_PRE_LOG), its log lines and result are printed, and any failure too. The exit is always 0, so
    the workflow step never fails the job: without a result the session's start routine runs the smoke itself."""
    env = GitHubEnv(ROOT, [], Path(tempfile.gettempdir()), repo=repo_name(), starter=starter_name(),
                    runner_sha=git_out("rev-parse", "HEAD"), dry_run=args.dry_run)
    env.smoke_ancestry = smoke_ancestry(ROOT / "kit" / "runner.json")  # the step skips an ancestry reuse too (D-3058)
    try:
        line = env.pre_smoke()
    except Exception as exc:  # noqa: BLE001  # reason: a failed pre-session smoke only leaves the smoke to the session (D-2028)
        line = f"pre-session smoke failed: {str(exc)[:300]}"
    try:
        print((smoke_target_dir().parent / SMOKE_PRE_LOG).read_text(encoding="utf-8", errors="replace"), end="")
    except OSError:
        pass
    for row in env.log:
        print(f"runner: {row}")
    print(f"runner: {line}")
    return 0


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.warm_smoke:
        return warm_smoke(args)
    if args.pre_smoke:
        return pre_smoke(args)
    if args.session_model is not None:
        return session_model(args)
    with tempfile.TemporaryDirectory() as outbox:
        cfg, env = build(args, Path(outbox))
        handed = read_handoff() if args.after else {}  # read before close_handoff removes it (D-6060)
        result = run(args, cfg, env)
        report: dict[str, Any] = {"result": result, "session": cfg.session, "starter": env.starter, "runner_sha": env.runner_sha,
                                  "changed": cycle_diff(env), "log": env.log}
        if "effort" in handed:  # only an --after row of an attempt whose hand-off carried `effort` (D-6060, D-6101)
            report["effort_applied"] = effort_applied(args.effort_applied)
        if result == "handed_off":
            report["handoff"] = write_handoff(cfg, env)
        if args.after and not args.dry_run:
            close_handoff(result)
        # --after's pending runner smoke or suites push nothing (D-3530, D-6028); no --suites answer writes a row
        quiet = (args.after and result in (SMOKE_PENDING, SUITES_PENDING)) or args.suites
        if cfg.lanes >= 2 and not quiet:
            lane_report(args, cfg, env, result, report)
        try:
            if result not in SILENT and not quiet:
                env.write_cycle_log({k: v for k, v in report.items() if k != "handoff"})
        except Exception as exc:  # noqa: BLE001  # reason: a lost log line must never change the cycle's result (D-499)
            print(f"runner: cycle log not written: {exc}")
    print(f"runner: {result}" + (" (dry run)" if args.dry_run else ""))
    print(json.dumps(report, sort_keys=True))
    return 2 if result == "state_invalid" else 0


AFTER_KEEPS_HANDOFF = ("not_lease_holder", "lost_race", "state_invalid", PREHANDIN_HELD, REVIEW_HELD, SMOKE_PENDING, SMOKE_HELD,
                       SUITES_PENDING, SUITES_HELD)


def close_handoff(result: str) -> None:
    """Remove the hand-off file once `--after` finished the task (D-620), so backup-runner.yml's safety
    step sees no hand-off and writes no second, empty `--after` row after the real one; the chain step
    reads that real row. A hand-off whose `--after` did not finish (not this session's lease, a lost
    race, an invalid state) is kept, so the safety step still frees the lease."""
    if result not in AFTER_KEEPS_HANDOFF:
        (ROOT / HANDOFF).unlink(missing_ok=True)


def cycle_diff(env: GitHubEnv) -> dict[str, Any]:
    return state_diff(env.first_state or {}, env.last_state or {})


if __name__ == "__main__":
    sys.exit(main())
