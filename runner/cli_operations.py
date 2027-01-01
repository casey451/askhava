"""Explicit state maintenance, hand-in outcomes, and lane refill decisions."""

from __future__ import annotations

import argparse
import os
import random
import unicodedata
from collections.abc import Callable
from datetime import datetime, timezone
from pathlib import Path
from typing import Any
from runner import (
    api_death, cycle, keeper as keeper_mod, lanes as lane_policy, model_window, outbox as outbox_mod,
    state as st,
)
from runner.github_env import GitHubEnv
from runner.cli_scripts import pii_scan

from runner.cli_settings import lanes


def now_utc() -> datetime:
    return datetime.now(timezone.utc)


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


NOTE_SHAPES = (pii_scan.EMAIL, pii_scan.PHONE_PLUS, pii_scan.PHONE)  # redacted from a progress note (D-5988)


def clean_note(text: str) -> str:
    """A progress note safe to keep in kit-state (D-5988): control characters become spaces, every phone- or
    email-shaped string (pii_scan's patterns) becomes "[redacted]", and the line is cut to st.NOTE_CHARS."""
    line = "".join(" " if unicodedata.category(c).startswith("C") else c for c in text)
    for shape in NOTE_SHAPES:
        line = shape.sub("[redacted]", line)
    return " ".join(line.split())[: st.NOTE_CHARS]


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
