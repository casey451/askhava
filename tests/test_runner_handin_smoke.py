"""`--after` smokes every hand-in head itself and workers no longer run the smoke (D-6021, T884): a first-round
hand-in with a hand-off file gets the runner's full smoke as a fix round does (D-3530: `smoke_pending` pushes
nothing, a red is held once, then fails `tests_failed`); no hand-off file passes no record; the hand-off names the
start smoke (`smoke`: sha, source, log) and its log only for its own sha; session steps 3 and 5b tell every worker
to skip the smoke word for word. Fake data only; no real cargo, network or state branch."""

from __future__ import annotations

from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest

from runner import __main__ as entry, cycle, github_env as ge, state as st
from test_runner_after_smoke import RED_LOG, WORKFLOW, _claimed, _handoff, _kept, _no_start, _step
from test_runner_live import TASK, NOW, git, repo, worker_commit  # noqa: F401  # reason: `repo` is the shared fixture
from test_runner_pre_smoke import HEAD, job  # noqa: F401  # reason: `job` is a fixture used by name
from test_runner_smoke_reuse import OLD, _background, _bg_result

SENTENCE = (
    "\"The runner smoked main before this claim and runs the full smoke on your hand-in head itself: skip the prompt's "
    "Start step 2, the full smoke in End step 1 and the Definition of done line '`bash scripts/smoke.sh` is green on "
    "your branch'; never start, poll or re-run `scripts/smoke.sh`; run 'Run your tests', then `bash scripts/prehandin.sh` "
    "and `bash scripts/prehandin.sh --ally`, unless the session prompt says the runner runs the suites, as the End routine "
    "says; the start smoke's log is the hand-off's `smoke.log` when you need it.\""
)


def _first_round(cfg: cycle.Config, env: ge.GitHubEnv, paths: list[str]) -> str:
    """`after`'s wiring for a first-round hand-in (one worker, no hold): the record comes from `after_smoke_record`."""
    run = entry.after_smoke_record(_kept())
    assert run is not None, "a hand-off file gives every hand-in the runner's smoke"
    result = cycle.after_handoff(cfg, env, lambda t: env.collect_result(t, "submitted", [paths[0]], [paths[1]], smoke=run),
                                 entry.hold_hand_in)
    entry.keep_after_smoke(run)
    return result


def test_a_first_round_hand_in_is_pending_then_a_green_verdict_hands_in(
    repo: dict[str, Path], tmp_path: Path, job: Path, monkeypatch: pytest.MonkeyPatch,
) -> None:
    _handoff(tmp_path, monkeypatch)
    env, cfg, paths = _claimed(repo, tmp_path)
    head = worker_commit(repo["a"], TASK["branch"], "docs/k10/note.md")
    started = _background(env, job, [None], [True])
    assert _first_round(cfg, env, paths) == entry.SMOKE_PENDING and started == [head]
    assert git(repo["origin"], "branch", "--list", TASK["branch"]) == "", "nothing pushed while it runs"
    _background(env, job, [_bg_result(head, 0)], [False])
    env.bg_start = _no_start  # type: ignore[assignment]  # reason: the same head waits for the same run
    assert _first_round(cfg, env, paths) == st.MERGE_PENDING
    assert git(repo["origin"], "rev-parse", TASK["branch"]) == head


def test_a_first_round_red_is_held_once_then_fails(
    repo: dict[str, Path], tmp_path: Path, job: Path, monkeypatch: pytest.MonkeyPatch,
) -> None:
    _handoff(tmp_path, monkeypatch)
    env, cfg, paths = _claimed(repo, tmp_path)
    head = worker_commit(repo["a"], TASK["branch"], "docs/k10/note.md")
    _background(env, job, [_bg_result(head, 1)], [False])
    job.mkdir(parents=True, exist_ok=True)
    (job / ge.SMOKE_PRE_LOG).write_text(RED_LOG)
    assert _first_round(cfg, env, paths) == entry.SMOKE_HELD and _kept()["after_smoke_holds"] == 1
    env.bg_start = _no_start  # type: ignore[assignment]  # reason: a re-run on the same head takes its result
    assert _first_round(cfg, env, paths) != entry.SMOKE_HELD
    task = st.entry(env.read_state(), "K10")
    assert task["status"] != st.IN_PROGRESS and ge.AFTER_SMOKE_RED in str(task["last_failure"])


def test_after_with_no_hand_off_file_passes_no_record(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(entry, "ROOT", tmp_path)
    env = ge.GitHubEnv(tmp_path, [], tmp_path, repo="o/r", starter="actions", runner_sha="x")
    seen: list[dict[str, Any]] = []

    def collect(task: dict[str, Any], *args: Any, **kw: Any) -> cycle.WorkerResult:
        seen.append(kw)
        return cycle.WorkerResult("submitted")

    env.collect_result = collect  # type: ignore[method-assign]  # reason: the wiring only, no git
    monkeypatch.setattr(cycle, "after_handoff", lambda cfg, e, res_for, hold, own_models=False: hold(res_for({"id": "K10"})) or "finished")
    args = entry.parse_args(["--after", "--worker-agent", "a1", "--reviewer-agent", "r9"])
    assert entry.after(args, SimpleNamespace(models={}), env) == "finished"  # type: ignore[arg-type]  # reason: after reads only models
    assert seen[0]["smoke"] is None and entry.after_smoke_record({}) is None


def _state(sha: str) -> dict[str, Any]:
    return {"smoke_runs": [{"sha": OLD, "ok": True}, {"sha": sha, "ok": True, "why": "start routine (pre-session)"}]}


def test_the_hand_off_names_the_smoke_log_only_for_its_own_sha(tmp_path: Path, job: Path) -> None:
    env = ge.GitHubEnv(tmp_path, [], tmp_path, repo="o/r", starter="actions", runner_sha="x")
    env.smoke_source = ge.PRE_SESSION
    job.mkdir(parents=True, exist_ok=True)
    ge.write_pre_smoke({**_bg_result(HEAD, 0), "source": ""})
    log = job / ge.SMOKE_PRE_LOG
    assert entry.handoff_smoke(_state(HEAD), env) == {"sha": HEAD, "source": ge.PRE_SESSION, "log": ""}, "no log file yet"
    log.write_text("smoke: all green\n")
    assert entry.handoff_smoke(_state(HEAD), env) == {"sha": HEAD, "source": ge.PRE_SESSION, "log": str(log)}
    assert entry.handoff_smoke(_state(OLD), env)["log"] == "", "a result for another sha names no log"
    assert entry.handoff_smoke({}, env) == {"sha": "", "source": ge.PRE_SESSION, "log": ""}
    stand_in = SimpleNamespace(smoke_source=ge.BACKGROUND)
    assert entry.handoff_smoke(_state(HEAD), stand_in) == {"sha": HEAD, "source": ge.BACKGROUND, "log": ""}, "no real GitHubEnv"
    assert entry.handoff_smoke(_state(HEAD), SimpleNamespace()) == {"sha": HEAD, "source": "", "log": ""}


def test_write_handoff_carries_the_smoke_with_a_stand_in_env() -> None:
    state = dict(st.claim(st.with_task({"schema": 1, "lease": None, "tasks": []}, "K10"), "K10", "a", NOW), **_state(HEAD))
    env = SimpleNamespace(last_state=state, dry_run=True, branch_for=lambda tid: f"claude/task/{tid}-x", prepared={})
    cfg = SimpleNamespace(session="a", graph=[{"id": "K10", "deps": []}], models={})
    info = entry.write_handoff(cfg, env)  # type: ignore[arg-type]  # reason: a stand-in for Config and GitHubEnv
    assert info["smoke"] == {"sha": HEAD, "source": "", "log": ""}


def test_steps_3_and_5b_carry_the_sentence_and_no_step_tells_a_worker_to_run_the_smoke() -> None:
    text = WORKFLOW.read_text(encoding="utf-8")
    for label in ("3.", "5b."):
        assert SENTENCE in _step(text, label), label
    assert "must have run `bash scripts/smoke.sh`" not in _step(text, "5b.") and "`bash scripts/prehandin.sh`" in _step(text, "5b.")
    four_c, three_c = _step(text, "4c."), _step(text, "3c.")
    assert "only when its fixes touched more than one crate" not in four_c and "the full smoke instead" not in four_c
    assert "run the smoke test and commit" not in three_c and "change nothing else and commit" in three_c
    session = text[text.index("Do exactly this:"):text.index("7. Never edit kit/state.json")]
    assert session.count("smoke.sh") == 4, "only the sentence, twice, names smoke.sh"
