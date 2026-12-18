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

STARTERS = ("actions", "routine", "manual")
HANDOFF = ".git/runner_handoff.json"  # local only: the session that claimed, for --after and --renew
# The task efforts kit/tasks.json allows (scripts/validate_tasks.py) and the levels the CLI takes: `claude --effort`
# and the Agent tool's `effort` parameter, Claude Code 2.1.322 (D-6168).
TASK_EFFORTS = ("low", "medium", "high")
CLI_EFFORTS = ("low", "medium", "high", "xhigh", "max")


def now_utc() -> datetime:
    return datetime.now(timezone.utc)


def parse_args(argv: list[str] | None) -> argparse.Namespace:
    ap = argparse.ArgumentParser(prog="python3 -m runner", description="One Ask Hava runner cycle.")
    ap.add_argument("--session")
    ap.add_argument("--after", action="store_true")
    ap.add_argument("--renew", action="store_true")
    ap.add_argument("--suites", action="store_true", help="run the runner's E2e and Ally on the hand-in head before review (D-6028)")
    ap.add_argument("--note", help="with --renew: one short progress line kept on the task's kit-state entry (D-5988)")
    ap.add_argument("--role", choices=("reviewer",), help="with --renew: the reviewer's renew, never counted as a worker (D-6035)")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--state-ref", default="claude/kit-state")
    ap.add_argument("--lease-ref", default="claude/lease")
    ap.add_argument("--outcome", default="submitted")
    ap.add_argument("--log", default="")
    ap.add_argument("--transcript", action="append", default=[])
    ap.add_argument("--worker-agent", action="append", default=[])
    ap.add_argument("--reviewer-transcript", action="append", default=[])
    ap.add_argument("--reviewer-agent", action="append", default=[])
    ap.add_argument("--record-proof")
    ap.add_argument("--evidence", default="")
    ap.add_argument("--requeue")
    ap.add_argument("--plan-fix", default="")
    ap.add_argument("--reason", default="")
    ap.add_argument("--restore-lanes", action="store_true")
    ap.add_argument("--reserve-decision", action="store_true")
    ap.add_argument("--usage-reading", type=Path)
    ap.add_argument("--keeper-armed", type=int, help="minutes until the keeper just dispatched wakes (D-1451)")
    ap.add_argument("--warm-smoke", action="store_true", help="build the smoke's cargo artifacts before the session (D-2007)")
    ap.add_argument("--pre-smoke", action="store_true", help="run the start routine's smoke before the session (D-2028)")
    ap.add_argument("--resolve-merges", action="store_true", help="close already-merged MERGE_PENDING tasks before the smoke (D-3141)")
    ap.add_argument("--model-fallback", default="", help="with --after: the window's model was refused; the error line (D-2225)")
    ap.add_argument("--effort-applied", help="with --after, when the hand-off carries `effort`: the effort step 3's worker "
                    "ran at; anything but a level the CLI takes is recorded as `unknown` (D-6060, D-6101)")
    ap.add_argument("--session-model", nargs="?", const="", default=None, metavar="STATE_FILE",
                    help="print the orchestrating session's model; STATE_FILE: kit/state.json as read from claude/kit-state (D-2225)")
    ap.add_argument("--model-refused", type=Path, help="the session's execution file: record a refused window model (D-2225)")
    args = ap.parse_args(argv)
    if args.note is not None and not args.renew:
        ap.error("--note needs --renew (D-5988)")
    if args.role is not None and not args.renew:
        ap.error("--role needs --renew (D-6035)")
    if args.effort_applied is not None and not args.after:
        ap.error("--effort-applied needs --after (D-6060)")
    if args.suites and (args.after or args.renew):
        ap.error("--suites runs alone, before --after (D-6028)")
    return args


def git_out(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=False).stdout.strip()


def repo_name() -> str:
    """owner/repo from GITHUB_REPOSITORY or the origin URL."""
    if os.environ.get("GITHUB_REPOSITORY"):
        return os.environ["GITHUB_REPOSITORY"]
    url = git_out("remote", "get-url", "origin").removesuffix(".git")
    return "/".join(url.replace(":", "/").split("/")[-2:])


def starter_name() -> str:
    """RUNNER_STARTER: 'actions' (backup-runner.yml) or 'routine' (Appendix A); anything else is 'manual'."""
    name = os.environ.get("RUNNER_STARTER", "manual")
    return name if name in STARTERS else "manual"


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


@dataclass
class RunnerConfig(cycle.Config):
    """`cycle.Config` plus the Hermes intake (D-7427): kit/runner.json "hermes_intake" and the git interface of
    runner/hermes_intake.py. A `None` interface disables the intake, whatever the switch says."""

    hermes_intake: bool = False
    hermes_git: hermes_intake.HermesGit | None = None


def with_hermes(cfg: cycle.Config, settings: Path) -> RunnerConfig:
    """`cfg` with the intake switch read from `settings`; the real git interface only while the switch is on."""
    on = hermes_switch(settings)
    return RunnerConfig(**{f.name: getattr(cfg, f.name) for f in fields(cfg)}, hermes_intake=on,
                        hermes_git=hermes_intake.CliGit(ROOT) if on else None)


def hermes_switch(settings: Path) -> bool:
    """kit/runner.json "hermes_intake" (D-7427): True only when the value is JSON `true`; false when the file or key
    is missing or unreadable, so the intake stays off."""
    try:
        return json.loads(settings.read_text(encoding="utf-8")).get("hermes_intake") is True
    except (OSError, ValueError, AttributeError):
        return False


KIT_FILE = ROOT / "kit" / "tasks.json"
KIT_KEYS = ("tasks", "models", "protected_paths", "shared_paths")  # what `build` reads from kit/tasks.json


def main_kit(local: str, head: str, show: Callable[[str, str], str | None]) -> tuple[dict[str, Any], str | None]:
    """The parsed kit every claim reads, and why nothing may be claimed (None when claims may go on): main's
    kit/tasks.json at `head` when it differs from the checkout's `local` text, the checkout's when they are
    the same (D-3619, D-3797). Main's file unreadable or not a kit (no head, no file, bad JSON): the
    checkout's kit and a reason, which `claim_health` turns into a refusal of every claim this cycle."""
    kit = json.loads(local)
    remote = show(head, "kit/tasks.json") if head else None
    if remote is None:
        return kit, f"main's kit/tasks.json is unreadable at {head[:12] or 'no fetched head'}; no claim this cycle (D-3797)"
    if remote == local:
        return kit, None
    try:
        main = json.loads(remote)
        if not all(isinstance(main.get(key), (list, dict)) for key in KIT_KEYS):
            raise ValueError(f"lacks one of {', '.join(KIT_KEYS)}")
    except (ValueError, AttributeError) as exc:
        return kit, f"main's kit/tasks.json at {head[:12]} is not a kit ({str(exc)[:120]}); no claim this cycle (D-3797)"
    print(f"runner: kit/tasks.json differs from main's at {head[:12]}; main's plan is used (D-3797)")
    return main, None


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


def plan_health_checker(root: Path, kit: dict[str, Any]) -> Callable[[st.State, str], list[str]] | None:
    """scripts/plan_health.py's checker, or None (no check, claims as before) when it cannot be built: a
    plan-health problem must never stop the runner (D-1350). Eligibility already judged the dependencies'
    status (a proof-waiting cleanup dependency counts, D-551), so the check looks only at the plan itself
    and the DONE dependencies' files (`pending_ok`)."""
    try:
        return plan_health.checker(root, kit, pending_ok=True)
    except Exception as exc:  # noqa: BLE001  # reason: an unreadable spec or test design must not stop the build (D-1350)
        print(f"runner: plan health unavailable: {str(exc)[:200]}")
        return None


def lane_hint(raw: str) -> str | None:
    """RUNNER_LANE from backup-runner.yml's gate: the lane this run serves (D-620); None when unset or not a lane."""
    value = raw.strip()
    return value if value.isdigit() and int(value) >= 1 else None


def locked_path(path: str) -> bool:
    """Whether an owned path (a file, or a folder ending "/") holds a locked blueprint file
    (scripts/check_plan_lock.py's lists), so its task also rewrites kit/plan.lock (D-620)."""
    pure = PurePosixPath(path.rstrip("/"))
    if path.endswith("/"):
        return any(name.startswith(path) for name in (*check_plan_lock.LOCKED_FILES, *check_plan_lock.LOCKED_GLOBS))
    if path in check_plan_lock.LOCKED_FILES:
        return True
    return any(pure.parent == PurePosixPath(glob).parent and fnmatch.fnmatch(pure.name, PurePosixPath(glob).name)
               for glob in check_plan_lock.LOCKED_GLOBS)


def git_file(sha: str, path: str) -> str | None:
    """The file's text in that commit (`git show sha:path`), None when absent, for runner/proof.py (D-551)."""
    done = subprocess.run(["git", "show", f"{sha}:{path}"], cwd=ROOT, capture_output=True, text=True, check=False)
    return done.stdout if done.returncode == 0 else None


def owner_review(settings: Path) -> bool:
    """False once Casey turned code-owner review off on the ruleset (D-512); true when unset."""
    if not settings.is_file():
        return True
    return bool(json.loads(settings.read_text(encoding="utf-8")).get("owner_review", True))


def lanes(settings: Path) -> int:
    """How many tasks may be in flight at once (D-515, D-620): kit/runner.json "lanes", 1 when unset or not
    a whole number of at least 1. Changing it is the whole switch to more lanes (D-620)."""
    if not settings.is_file():
        return 1
    value = json.loads(settings.read_text(encoding="utf-8")).get("lanes", 1)
    return value if isinstance(value, int) and not isinstance(value, bool) and value >= 1 else 1


def claim_first(settings: Path) -> tuple[str, ...]:
    """The task ids kit/runner.json "claim_first" lists, tried before every other claimable task, in this
    order (D-2540: Casey's "make these the next claims"). Ordering only (`cycle.claim_order`): eligibility,
    lanes, plan health, pacing and gates are unchanged. () when the file or key is missing, unreadable or
    not a list; an entry that is not a string is dropped."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("claim_first", [])
    except (OSError, ValueError, AttributeError):
        return ()
    return tuple(v for v in value if isinstance(v, str)) if isinstance(value, list) else ()


def claim_order_setting(settings: Path) -> str:
    """kit/runner.json "order" (D-2591): "critical_path" when the file says exactly that, so the cycle
    tries the claimable task with the longest chain of open dependents first (`cycle.chain_lengths`);
    "state" (the kit-state order, as before D-2591) when the file or key is missing, unreadable or any
    other value. Ordering only, after a resync and `claim_first`."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("order")
    except (OSError, ValueError, AttributeError):
        return "state"
    return cycle.CRITICAL_PATH if value == cycle.CRITICAL_PATH else "state"


def prefer_disjoint_crates(settings: Path) -> bool:
    """kit/runner.json "prefer_disjoint_crates" (D-3082): True only when the file says exactly `true`, so
    among claimable tasks of equal priority the cycle first tries one whose `app/` crates no task in flight
    shares (`lanes.crowded`); False (the order before D-3082) when the file or key is missing, unreadable
    or any other value. Ordering only, after a resync, `claim_first` and the critical path."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("prefer_disjoint_crates")
    except (OSError, ValueError, AttributeError):
        return False
    return value is True


def exclusive_crates(settings: Path) -> bool:
    """kit/runner.json "exclusive_crates" (D-3269): True only when the file says exactly `true`, so the cycle
    never claims a task that writes an `app/` crate a task in flight also writes (`lanes.crate_clash`); False
    (claims as before D-3269) when the file or key is missing, unreadable or any other value."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("exclusive_crates")
    except (OSError, ValueError, AttributeError):
        return False
    return value is True


def crate_cap(settings: Path) -> int:
    """kit/runner.json "crate_cap" (D-3303): with "exclusive_crates", the most tasks in flight one `app/` crate may
    hold; a whole number of at least 1, else 1 (D-3269's hard exclusion, the safer reading) when the file or key is
    missing, unreadable or any other value."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("crate_cap")
    except (OSError, ValueError, AttributeError):
        return 1
    return value if isinstance(value, int) and not isinstance(value, bool) and value >= 1 else 1


def crate_doc_full(root: Path) -> Callable[[str, int], bool]:
    """Whether `app/<crate>/CLAUDE.md` on origin's `main` (`crate_doc_text`), with `held` tasks in flight in the
    crate, would reach scripts/check_code_docs.py's limits, read at each claim. Line rule (D-3303): each task in
    flight adds at least a line, so the line count plus `held` at `MAX_CRATE_DOC_LINES` leaves no room for
    another. Byte rule (D-3474, T437): the UTF-8 bytes plus `(held + 1) * CRATE_DOC_TASK_BYTES` (one Never-break
    bullet for each task in flight and for the next one) over `MAX_CRATE_DOC_BYTES` is full too, since two such
    tasks would merge into a file the check refuses; a runner copy of the check without those two constants
    uses the line rule alone. A file that is missing or unreadable counts as full, the safer reading."""
    max_bytes = getattr(check_code_docs, "MAX_CRATE_DOC_BYTES", None)
    task_bytes = getattr(check_code_docs, "CRATE_DOC_TASK_BYTES", None)

    def full(crate: str, held: int) -> bool:
        text = crate_doc_text(root, crate)
        if text is None:
            return True
        if len(text.splitlines()) + held >= check_code_docs.MAX_CRATE_DOC_LINES:
            return True
        if max_bytes is None or task_bytes is None:
            return False
        return len(text.encode("utf-8")) + (held + 1) * task_bytes > max_bytes
    return full


def crate_doc_text(root: Path, crate: str) -> str | None:
    """A crate's `CLAUDE.md` as origin's `main` has it (`git show origin/main:app/<crate>/CLAUDE.md`), so claim
    and the end-of-run refill read the same text even when a task branch is checked out in `root` (review
    round 1, D-3303); the file in `root` when git cannot show it; None when neither can be read."""
    try:
        shown = subprocess.run(["git", "-C", str(root), "show", f"origin/main:app/{crate}/CLAUDE.md"],
                               capture_output=True, text=True, encoding="utf-8", timeout=30, check=False)
        if shown.returncode == 0:
            return shown.stdout
    except (OSError, subprocess.SubprocessError, UnicodeDecodeError):
        pass
    try:
        return (root / "app" / crate / "CLAUDE.md").read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None


def smoke_ancestry(settings: Path) -> int:
    """kit/runner.json "smoke_ancestry_reuse" (D-3058): how many first-parent commits of `main` back the start
    routine may stand on a real green smoke when every commit since is a DONE task's squash merge
    (`cycle._ancestry_reuse`). 0 (off) when the file or key is missing or unreadable, or the value is not a whole
    number of at least 0."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("smoke_ancestry_reuse", 0)
    except (OSError, ValueError, AttributeError):
        return 0
    return value if isinstance(value, int) and not isinstance(value, bool) and value >= 0 else 0


def delta_review(settings: Path) -> bool:
    """kit/runner.json "delta_review" (D-6060, D-6061, D-6101): on only when the value is JSON `true`; off when
    the file or key is missing or unreadable or the value is anything else. On, the hand-off carries
    `"delta_review": true` and the NEW reviewer after a findings round reviews the delta (backup-runner.yml 4c)."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("delta_review")
    except (OSError, ValueError, AttributeError):
        return False
    return value is True


def effort_tasks(settings: Path) -> list[str]:
    """kit/runner.json "effort_tasks" (D-6060, D-6061): the task IDs whose first attempt's hand-off carries the
    task's `effort`. `[]` when the file or key is missing or unreadable, or the value is not a list whose every
    item is a string (one bad item rejects the whole list)."""
    try:
        value = json.loads(settings.read_text(encoding="utf-8")).get("effort_tasks", [])
    except (OSError, ValueError, AttributeError):
        return []
    return value if isinstance(value, list) and all(isinstance(item, str) for item in value) else []


def handoff_effort(tid: str, task: dict[str, Any], resync: bool, listed: list[str]) -> str | None:
    """The task's `effort` for the hand-off (D-6060, D-6061): only for a listed task on `attempts` 0 (a free
    requeue keeps 0, so it keeps it) that is not a resync, and only a level kit/tasks.json allows; else None."""
    if tid not in listed or resync or int(task.get("attempts", 0)) != 0:
        return None
    effort = task.get("effort")
    return effort if effort in TASK_EFFORTS else None


def effort_applied(value: str | None) -> str:
    """The `effort_applied` an `--after` row records when the hand-off carries `effort` (D-6060, D-6101): the
    passed level when the CLI takes it (`claude --effort` and the Agent tool's `effort`), else `unknown`."""
    return value if value in CLI_EFFORTS else "unknown"


def owner_paths(codeowners: Path) -> tuple[str, ...]:
    """The paths in CODEOWNERS, without the leading "/" (D-511); none when the file is missing."""
    if not codeowners.is_file():
        return ()
    lines = codeowners.read_text(encoding="utf-8").splitlines()
    return tuple(line.split()[0].lstrip("/") for line in lines if line.strip() and not line.lstrip().startswith("#"))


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


def api_outcome(outcome: str, log: str, handoff: dict[str, Any], env: Any) -> tuple[str, str]:
    """The outcome and log `--after` hands on for `--outcome api_error` (backup-runner.yml's safety step, when
    `python3 -m runner.api_death` found an API-error death in the execution file, D-3443): kept only when the
    hand-off shows no hand-in and origin's task branch (the hand-off's `branch_prepared`) is where the claim
    left it (`api_death.unpushed`); otherwise `tests_failed`, which counts as today. Other outcomes unchanged."""
    if outcome != api_death.API_ERROR:
        return outcome, log
    branch = str(handoff.get("branch_prepared") or "")
    tip = env.remote_tip_now(branch) if branch and hasattr(env, "remote_tip_now") else None
    if api_death.unpushed(handoff, tip):
        return outcome, log
    print("runner: API-error death counts: a hand-in was tried or the task branch moved since the claim (D-3443)")
    return "tests_failed", f"{log}; the attempt counts: a hand-in was tried or the task branch moved (D-3443)"


def budget_outcome(outcome: str, log: str, handoff: dict[str, Any]) -> tuple[str, str]:
    """`over_budget` for the safety hand-in (cycle.SAFETY_HAND_IN, alone or followed by `; `) of a session whose
    `--renew` read `budget: stop` this attempt (the hand-off's latch, budget_latched; D-6103): the worker stopped at
    the cap and the session never ran its `--after`. Precedence `usage_limit` > `api_error` > latched stop >
    `tests_failed`: any other outcome or log, or no latch, is handed on unchanged."""
    safety = log == cycle.SAFETY_HAND_IN or log.startswith(f"{cycle.SAFETY_HAND_IN}; ")
    if outcome != "tests_failed" or not safety or not budget_latched(handoff):
        return outcome, log
    return cycle.OVER_BUDGET, f"the worker budget read stop at {handoff['budget_stop'].get('reading')} tokens/turns; {log}"


def budget_latched(handoff: dict[str, Any]) -> bool:
    """Whether the hand-off's `budget_stop` latch is set for this attempt (the claim's `budget` record, D-6103)."""
    stop, record = handoff.get("budget_stop"), handoff.get("budget")
    return isinstance(stop, dict) and isinstance(record, dict) and stop.get("attempt") == record.get("attempt")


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


def buried_commits(log: str) -> list[str]:
    """The 12-hex commits a `review_missing` log names under rule (b) that are not its head (the
    `review_missing on <head>` first line): an unproven commit below a later one, which only a new worker's
    fresh history can replace unless an omitted `--worker-agent` id hid its line, so `hold_review` names it in
    its one hold (D-4796, D-4908)."""
    first = re.match(rf"{review_proof.REVIEW_MISSING} on ([0-9a-f]{{12}}) ", log)
    if not first:
        return []
    named = re.findall(r"^\(b\) ([0-9a-f]{12})\b", log, re.M)
    return [sha for sha in named if sha != first.group(1)]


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


NOTE_SHAPES = (pii_scan.EMAIL, pii_scan.PHONE_PLUS, pii_scan.PHONE)  # redacted from a progress note (D-5988)


def clean_note(text: str) -> str:
    """A progress note safe to keep in kit-state (D-5988): control characters become spaces, every phone- or
    email-shaped string (pii_scan's patterns) becomes "[redacted]", and the line is cut to st.NOTE_CHARS."""
    line = "".join(" " if unicodedata.category(c).startswith("C") else c for c in text)
    for shape in NOTE_SHAPES:
        line = shape.sub("[redacted]", line)
    return " ".join(line.split())[: st.NOTE_CHARS]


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


def record_proof(args: argparse.Namespace, env: GitHubEnv) -> str:
    """Record stage N's named proof (docs/build-readiness.md section 3) with its evidence and main's head."""
    if not args.evidence.strip():
        return "proof_refused: --evidence is empty"
    state = env.read_state()
    proofs = dict(state.get("stage_proofs") or {})
    proofs[str(args.record_proof)] = {"evidence": args.evidence.strip(), "main_sha": env.main_head(), "at": st.iso(now_utc())}
    return "proof_recorded" if env.push_state(dict(state, stage_proofs=proofs), state) else "lost_race"


def requeue_task(args: argparse.Namespace, cfg: cycle.Config, env: GitHubEnv) -> str:
    """`--requeue T### --reason TEXT`: BLOCKED to QUEUED through update_state, which re-reads and
    re-checks on a lost race, so nobody edits claude/kit-state by hand (D-583)."""
    tid, reason = str(args.requeue), args.reason.strip()
    if not reason:
        return "requeue_refused: --reason is empty"
    if args.plan_fix:
        return plan_fix_requeue(tid, args.plan_fix.strip(), reason, cfg, env)
    why = cycle.requeue_refusal(env.read_state(), tid, now_utc(), cfg)
    if why:
        return f"requeue_refused: {why}"
    done = env.update_state(lambda fresh: cycle.requeue(fresh, tid, reason, now_utc(), cfg.session, cfg))
    if done is None:
        later = cycle.requeue_refusal(env.read_state(), tid, now_utc(), cfg)
        return f"requeue_refused: {later}" if later else "lost_race"
    return "requeued"


def plan_fix_requeue(tid: str, decision: str, reason: str, cfg: cycle.Config, env: GitHubEnv) -> str:
    """`--requeue T### --plan-fix D-### --reason TEXT`: one more attempt for a task that used all its
    attempts, after a plan fix on main (D-677). The state-only checks run first; then main is read for
    the start of the task's last attempt (cycle.plan_since, GitHubEnv.plan_evidence), and the move goes
    through update_state, which re-checks everything against the fresh state."""
    state = env.read_state()
    why = cycle.plan_fix_precheck(state, tid, decision, now_utc(), cfg)
    if why:
        return f"requeue_refused: {why}"
    task = {**st.entry(state, tid), **next((t for t in cfg.graph if t["id"] == tid), {})}
    since = str(cycle.plan_since(st.entry(state, tid)))
    evidence = env.plan_evidence(tid, str(task.get("prompt") or f"kit/prompts/{tid}.md"), since)
    why = cycle.plan_fix_refusal(state, tid, decision, evidence, now_utc(), cfg)
    if why:
        return f"requeue_refused: {why}"
    done = env.update_state(lambda fresh: cycle.requeue_plan_fix(fresh, tid, reason, decision, evidence, now_utc(), cfg.session, cfg))
    if done is None:
        later = cycle.plan_fix_refusal(env.read_state(), tid, decision, evidence, now_utc(), cfg)
        return f"requeue_refused: {later}" if later else "lost_race"
    return "requeued_after_plan_fix"


def reserve_decision(args: argparse.Namespace, cfg: cycle.Config, env: GitHubEnv) -> str:
    """`--reserve-decision --reason TEXT`: one D-number for a plan change from the live counter (D-1058).

    Main's docs/decisions.md is read fresh (GitHubEnv.decision_numbers); the reservation goes through
    update_state, which re-reads claude/kit-state and takes the number again from the fresh state after
    a lost race, so two sessions never get the same number. Refused with an empty reason or when main's
    file cannot be read (a bad read would otherwise hand out a number main already has)."""
    reason = args.reason.strip()
    if not reason:
        return "reserve_refused: --reason is empty"
    taken = env.decision_numbers()
    if taken is None:
        return "reserve_refused: main's docs/decisions.md could not be read"
    got: dict[str, int] = {}

    def take(fresh: st.State) -> st.State:
        out, got["number"] = st.reserve_plan_number(fresh, taken, reason, cfg.session, now_utc())
        return out

    if env.update_state(take) is None:
        return "lost_race"
    return f"reserved D-{got['number']:03d}"


def restore_lanes(env: GitHubEnv) -> str:
    """`--restore-lanes`: end a fall back to one lane through update_state, so every lane in
    kit/runner.json is used again (D-620); the fall back is kept in `lanes_fallback_history`."""
    if not env.read_state().get("lanes_fallback"):
        return "restore_refused: no lane fall back is set"
    return "lanes_restored" if env.update_state(lane_policy.restore) is not None else "lost_race"


def branch_note(prep: dict[str, Any]) -> str:
    """What the session must do with the branch prepare_branch made (D-583), '' when it made none."""
    if not prep.get("branch_ready"):
        return ""
    name = prep["branch"]
    if prep.get("resync"):
        return (f"The runner made the local branch {name} at origin/{name}, the reviewed work, WITHOUT main merged in: this is "
                f"a resync (D-891). Run `git switch {name}`, then `git merge {str(prep.get('main') or 'origin/main')}` (a normal "
                "merge commit), resolve the conflicts keeping both sides, and commit there; never create, reset or rebase "
                "the branch, whatever step 3 of the prompt's start routine says (D-583, D-1317).")
    if prep.get("continued_from"):
        return (f"The runner made the local branch {name} from {prep['continued_from']}: an earlier attempt's unmerged work "
                "with the latest main merged in (D-4720). Its failure record is this hand-off's `last_failure`: keep what is "
                "sound and undo the rest with new commits or `git revert`, never reset, rebase or force. Run "
                f"`git switch {name}` and commit there; never create, reset or rebase it, whatever step 3 of the prompt's "
                "start routine says (D-583, D-1317).")
    where = "the latest main" if prep.get("base") == "main" else f"origin/{name} (the earlier attempt's work) with the latest main merged in"
    moved = f" The old branch {prep['renamed_from']} is kept for evidence: {prep.get('why')}." if prep.get("renamed_from") else ""
    return (f"The runner made the local branch {name} from {where}.{moved} Run `git switch {name}` and commit there; "
            "never create, reset or rebase it, whatever step 3 of the prompt's start routine says (D-583, D-1317).")


def _prompt_for(task: dict[str, Any], tid: str) -> str:
    """The prompt file, or for FIX-MAIN (which has no file under kit/prompts) its goal text itself (D-501)."""
    path = str(task.get("prompt", f"kit/prompts/{tid}.md"))
    return path if (ROOT / path).is_file() or not task.get("goal") else str(task["goal"])


HAND_IN_MARGIN = timedelta(minutes=30)  # a worker hands in this long before the lease ends (D-1440)


def hand_in_by(lease: dict[str, Any] | None) -> str | None:
    """The lease's expiry less HAND_IN_MARGIN as an ISO time, None without a lease (D-1440).

    T154's attempts that "ended without handing in" and D-503's safety hand-in both mean a session ran
    out of time with the work unhanded: the worker is told the time by which `--after` must have run, so
    it commits, runs the gate and hands in with room to spare. A `--renew` moves the lease, not this
    time: the hand-off states the budget the worker was given."""
    if not lease or not lease.get("expires"):
        return None
    return st.iso(st.parse(str(lease["expires"])) - HAND_IN_MARGIN)


def handoff_smoke(state: dict[str, Any], env: Any) -> dict[str, str]:
    """The hand-off's `smoke` (D-6021): `sha` the head of the last `smoke_runs` entry (main's head the claim was
    judged on), `source` the env's `smoke_source`, and `log` this job's pre-session or background smoke log beside
    `smoke_target_dir` when its result (`_pre_result`) is for that very sha, else "". Each env field is read with
    getattr and a default, since the tests' stand-in envs carry none; no log path outside a real GitHubEnv."""
    runs = [run for run in state.get("smoke_runs") or [] if isinstance(run, dict)]
    sha = str(runs[-1].get("sha") or "") if runs else ""
    out = smoke_target_dir().parent / SMOKE_PRE_LOG
    own = isinstance(env, GitHubEnv) and bool(sha) and _pre_result(sha)[0] is not None and out.is_file()
    return {"sha": sha, "source": str(getattr(env, "smoke_source", "") or ""), "log": str(out) if own else ""}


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


# The review areas a delta re-review may serve (D-6175 item 1, D-6188): every other area of
# scripts/validate_tasks.py AREAS (money, privacy, security, recovery, licensing, compliance, the consent alias)
# and every unknown spelling keeps the full review.
DELTA_REVIEW_AREAS = frozenset({"accessibility", "docs", "harness"})


def delta_review_allowed(graph: list[dict[str, Any]], tid: str) -> bool:
    """Whether task `tid` may get the delta re-review (D-6175 item 1, D-6188): only when its record in the task
    graph (never state-only metadata) has `review_areas`, a nonempty list of strings each in DELTA_REVIEW_AREAS,
    exactly as spelled. A missing record (non-plan work), a missing, empty or malformed list, any non-string,
    excluded, unknown or differently spelled area is False, so the hand-off has no `delta_review` key."""
    record = next((t for t in graph if isinstance(t, dict) and t.get("id") == tid), None)
    areas = record.get("review_areas") if record else None
    return isinstance(areas, list) and bool(areas) and all(isinstance(a, str) and a in DELTA_REVIEW_AREAS for a in areas)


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


def model_refused(path: Path, cfg: cycle.Config, env: GitHubEnv) -> str:
    """`--model-refused FILE` (backup-runner.yml, after the session, inside a model window): when the session's
    execution file shows a session that never used a tool and whose model was refused, the window is recorded
    as refused (`model_window_refused`) with an outbox item, so the next run's session and claims use the plan's
    models (D-2225). Anything else changes nothing; nothing was claimed by such a session, so no attempt is spent."""
    from runner import usage_reading as reading_mod

    now = now_utc()
    window = model_window.switched(cfg.model_window, now, env.read_state())
    if window is None:
        return "model_window_inactive"
    try:
        why = model_window.session_refusal(reading_mod.messages(path.read_text(encoding="utf-8")))
    except OSError:
        return "model_window_unread"
    if not why:
        return "model_window_ok"
    title, body = model_window.refusal_note(window, why, "orchestrating session")
    outbox_mod.write_outbox(cfg.outbox_dir, model_window.OUTBOX_ID, title, "info", body)
    if env.update_state(lambda fresh: model_window.record_refusal(fresh, window, why, now)) is None:
        return "lost_race"
    return f"model_window_refused: {window['model']}"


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


def window_ended_note(window: model_window.Window | None, why: str, env: GitHubEnv) -> Path | None:
    """When `--usage-reading`'s reading closes the model window at the limit (D-2225): the outbox item
    `model-window-ended`, written before the state write so that write carries it; None otherwise."""
    if not why or window is None:
        return None
    title, body = model_window.ended_note(window, why)
    print(f"runner: model window: {window['model']} ended at the usage limit ({why})")
    return outbox_mod.write_outbox(env.outbox_dir, model_window.ENDED_OUTBOX_ID, title, "info", body)


def keeper_armed(minutes: int, env: GitHubEnv) -> str:
    """`--keeper-armed N`: record `keeper` {last_run_at: now, next_wake_at: now + N minutes} in the state
    once backup-runner.yml's arm step has dispatched a keeper (D-1451), for STATUS.md's keeper line (D-1462)."""
    now = now_utc()
    if env.update_state(lambda fresh: keeper_mod.record(fresh, minutes, now)) is None:
        return "lost_race"
    return f"keeper_armed: {keeper_mod.clamp(str(minutes))} minutes"


LOST_RACE_RETRIES = 2  # the fewest extra cycles after a lost race, with two lanes and a handed-off worker (D-620)


def lost_race_retries(lanes: int) -> int:
    """Extra cycles after a lost race (D-3269): one per other lane that could have written first, at least
    LOST_RACE_RETRIES, so seven lanes started together still each get a turn at the state."""
    return max(LOST_RACE_RETRIES, lanes - 1)


def cycle_with_retries(cfg: cycle.Config, env: GitHubEnv) -> str:
    """One cycle; with two or more lanes a lost race (another lane's run wrote first, the usual way two
    runs started together collide) is tried again from a fresh read, up to `lost_race_retries` times after
    a random wait that widens with the lane count, so the other lanes still claim. Only when the worker is
    handed off (RUNNER_WORKER_CMD unset, as in backup-runner.yml), where a cycle never runs a worker, so a
    retry can never start a second task in one session. A storm that outlasts the retries is a strike on
    this run's lane (D-620) only when origin's state and lease refs did not move during it (`raced`): then
    every push failed for some other reason (a token, a rule, the network), which no retry fixes. When they
    moved, the storm was contention, not a harness failure, and is not a strike (D-3269): on November 12 at
    five lanes one such storm alone dropped the runner to one lane. The run ends `lost_race` either way."""
    result = cycle.run_cycle(cfg, env, now_utc())
    if cfg.lanes < 2 or os.environ.get("RUNNER_WORKER_CMD") or result != "lost_race":
        return result
    before = state_refs(env)
    for _ in range(lost_race_retries(cfg.lanes)):
        env.sleep(random.uniform(1.0, 1.0 + 2.0 * cfg.lanes))
        result = cycle.run_cycle(cfg, env, now_utc())
        if result != "lost_race":
            return result
    tries = lost_race_retries(cfg.lanes) + 1
    if raced(before, state_refs(env)):
        print(f"runner: lane {cfg.lane_hint}: {tries} lost races in a row in one run, origin's state moved meanwhile; not a strike (D-3269)")
    else:
        cycle.record_strike(cfg, env, cfg.lane_hint, f"lane {cfg.lane_hint}: {tries} lost races in a row in one run and origin's state never moved")
    return result


def state_refs(env: GitHubEnv) -> tuple[str | None, str | None] | None:
    """origin's state and lease heads (`GitHubEnv.state_refs`); None when they cannot be read (D-3269)."""
    try:
        return env.state_refs()
    except Exception as exc:  # noqa: BLE001  # reason: an unread ref only means the storm is judged a strike, as before D-3269
        print(f"runner: state refs not read: {str(exc)[:200]}")
        return None


def raced(before: tuple[str | None, str | None] | None, after: tuple[str | None, str | None] | None) -> bool:
    """Whether a lost-race storm met real contention (D-3269): both readings complete and different, so another
    writer (or this run's own successful write, which shows pushing works) moved origin's state or lease."""
    if before is None or after is None or None in before or None in after:
        return False
    return before != after


def refill(cfg: cycle.Config, env: GitHubEnv, own: str | None = None) -> list[str]:
    """The lanes the backup-runner chain step should start a run for (D-620), from the last state this
    run saw; [] with one lane (the chain then works exactly as before) or when it cannot be worked out.
    `own` is left out (`cycle.refill_lanes`, D-3141)."""
    if cfg.lanes < 2 or not env.last_state:
        return []
    try:
        return cycle.refill_lanes(cfg, env.last_state, now_utc(), own)
    except Exception as exc:  # noqa: BLE001  # reason: a failed outlook must never change the cycle's result (D-620)
        print(f"runner: refill lanes not worked out: {str(exc)[:200]}")
        return []


# Results after which a new run would find what this one found: nothing it could claim now (no lane,
# the pacer, the smoke, a red main, a lost race) or nothing changed (a refused requeue). A run ending
# with one starts no refill run, and neither do the rows its job writes after it (D-3140).
REFILL_STOP = frozenset({"idle", "paced", cycle.NO_FREE_LANE, "lease_live", "lost_race", "state_invalid",
                         cycle.SMOKE_PENDING, "smoke_timeout", "smoke_env", "main_red", "fix_main",
                         cycle.FIX_MAIN_BLOCKED, "requeue_refused"})


def tells(result: str) -> bool:
    """Whether a result says something of the cycle (keeper.last_result's test): not a renewal, a usage
    reading, a keeper record, a model-window note or an `--after` status answer ("T057 is MERGE_PENDING")."""
    return bool(result) and not result.startswith(keeper_mod.QUIET) and not keeper_mod.STATUS_ONLY.fullmatch(result)


def job_rows(env: GitHubEnv, session: str) -> list[dict[str, Any]]:
    """This job's kit/runner_log.jsonl rows (its own session); [] when the log cannot be read (D-3140, D-3141)."""
    try:
        rows = env.read_cycle_log()
    except Exception as exc:  # noqa: BLE001  # reason: an unread log only means no refill run from a bookkeeping row (D-3140)
        print(f"runner: cycle log not read: {str(exc)[:200]}")
        return []
    return [r for r in rows if r.get("session") == session]


def job_row(env: GitHubEnv, session: str) -> dict[str, Any]:
    """This job's last kit/runner_log.jsonl row that `tells` (its own session); {} when there is none or the
    log cannot be read, which starts nothing (D-3140)."""
    mine = [r for r in job_rows(env, session) if tells(str(r.get("result", "")))]
    return mine[-1] if mine else {}


def job_sent(env: GitHubEnv, session: str) -> set[str]:
    """Every lane this job's earlier rows started a run for (`dispatched`), such as the refill runs of its
    `--resolve-merges` row at the job's start, which its later cycle must not start again (D-3141)."""
    return {str(lane) for row in job_rows(env, session) for lane in row.get("dispatched") or []}


def refill_starts(result: str, refill_lanes: list[str], prior: Callable[[], dict[str, Any]]) -> list[str] | None:
    """The refill lanes this run starts now (D-3140); None to start none and record no `dispatched`.

    Every result starts them, not only a hand-off (D-723): a run whose own lane waits on its merge, a
    hand-in, a requeue or a plan-fix requeue each leave the other free lanes to fill, and on November 11
    lane 4 sat free from 22:34 to 22:49 behind such rows. A result in REFILL_STOP starts none, so a run
    that claims nothing never starts another and this cannot loop. A bookkeeping row (a usage reading, the
    keeper's record) follows `prior`, this job's last row that tells: none after a REFILL_STOP result or
    when there is no such row, else only the lanes that row did not start already."""
    if tells(result):
        return None if result.split(":", 1)[0] in REFILL_STOP else list(refill_lanes)
    row = prior()
    told = str(row.get("result", ""))
    if not tells(told) or told.split(":", 1)[0] in REFILL_STOP:
        return None
    sent = {str(n) for n in row.get("dispatched") or []}
    return [n for n in refill_lanes if n not in sent] or None


def lane_report(args: argparse.Namespace, cfg: cycle.Config, env: GitHubEnv, result: str, report: dict[str, Any]) -> None:
    """With two or more lanes: the run's lane, its `refill` and the refill runs it started (`dispatched`).

    No lane this job already started a run for in an earlier row (`job_sent`) is started again: the run that
    start began is still on its way through the warm-up and the smoke (D-3141). `--resolve-merges` (D-3141),
    whose job goes on to a session, leaves its own lane out of `refill` (that session claims on it) and keeps
    in `refill` only the lanes it did not start, for the chain step should the session leave no row."""
    early = result == cycle.MERGES_RESOLVED
    report["lane"], report["refill"] = cfg.lane_hint, refill(cfg, env, cfg.lane_hint) if early else refill(cfg, env)
    if args.dry_run:
        return
    start = refill_starts(result, report["refill"], lambda: job_row(env, cfg.session))
    if start is None:
        return
    sent = job_sent(env, cfg.session)
    report["dispatched"] = start_refill([lane for lane in start if lane not in sent], env)
    if early:
        report["refill"] = [lane for lane in report["refill"] if lane not in report["dispatched"]]


def start_refill(lanes: list[str], env: GitHubEnv) -> list[str]:
    """Start one backup-runner run per lane now (D-723, D-3140): `refill_starts` names them.

    The chain step starts refill runs only when its job ends, and only after a row that moved a task, so
    a lane that was free while a run's own lane waited on its merge, or that a hand-in or requeue freed,
    sat idle until an event, the keeper or the hourly tick. A run's own lane is in its refill only once
    its task has left it; a second start for a lane whose run is still on its way adds at most one
    waiting job in that lane's concurrency group, whose run then claims or reports `no_free_lane`. Returns
    the lanes started; a failed start never changes the result."""
    started = []
    for lane in lanes:
        try:
            if env.dispatch_lane(lane):
                started.append(lane)
        except Exception as exc:  # noqa: BLE001  # reason: a refill that could not start must never change the cycle's result (D-723)
            print(f"runner: refill run for lane {lane} not started: {str(exc)[:200]}")
    return started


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
