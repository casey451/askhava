"""The runner's own E2e and Ally on a hand-in head (D-6028, T888): main's a11y.yml rule read at run time and failing
closed, `--suites` before review and its result reused at `--after`, pending, timeout and unavailable never green, a
red held once then `suites_failed`, only the red suite rerun, the quiet pending answer and the session prompt. Fake
data only; no real Playwright, network or state branch."""

from __future__ import annotations

import itertools
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest

from runner import __main__ as entry, cycle, github_env as ge, handin_suites as hs
from test_runner_after_smoke import WORKFLOW, _claimed, _handoff, _kept, _step
from test_runner_live import TASK, git, live_config, repo, worker_commit  # noqa: F401  # reason: `repo` is the shared fixture

ROOT = Path(__file__).resolve().parent.parent
H1, H2 = "1" * 40, "2" * 40
TOKEN, EMAIL = "ghp_" + "a" * 36, "fake.person@example.com"
LOG = "\n".join([f"early row {i}" for i in range(60)] + [f"row {i}" for i in range(148)] + [f"leak {TOKEN} {EMAIL}", "  1 failed"])
GREEN, RED = {"verdict": "green", "specs": []}, {"verdict": "red", "specs": ["journeys/quote.spec.ts", f"{EMAIL}.spec.ts"]}


@pytest.fixture
def runs(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> list[Any]:
    """A fake child per launch: it writes the next queued result (done) and a log per suite; returns the queue,
    whose `launched` attribute lists each (head, suites) started."""
    queue: Any = SimpleNamespace(results=[], launched=[], alive=False)
    monkeypatch.setattr(hs, "BASE", tmp_path / "suites")
    monkeypatch.setattr(hs, "needs_suites", lambda root, base, head: True)
    monkeypatch.setattr(hs, "ALIVE", lambda pid: queue.alive)
    monkeypatch.setattr(hs, "SLEEP", lambda s: None)

    def launch(record: dict[str, Any], root: Path, head: str, names: list[str]) -> None:
        out = tmp_path / "suites" / f"run{len(queue.launched)}"
        out.mkdir(parents=True)
        (out / "result.json").write_text(json.dumps(queue.results[len(queue.launched)]))
        for name in names:
            (out / f"{name}.log").write_text(LOG)
        queue.launched.append((head, list(names)))
        record.update(head=head, run=names, out=str(out), pid=4242, started=hs.CLOCK(), running=True)

    monkeypatch.setattr(hs, "launch", launch)
    return queue  # type: ignore[no-any-return]  # reason: a namespace standing in for the child


# ---- the trigger: main's rule, failing closed


def _rule(pattern: str) -> str:
    return f"      - name: changes\n        id: changes\n        run: |\n          grep -Eq '{pattern}' && run=true\n      - name: next\n"


def test_the_rule_is_main_a11y_yml_s_one_pattern_and_anything_else_is_none() -> None:
    real = hs.rule_pattern((ROOT / hs.RULE_PATH).read_text(encoding="utf-8"))
    assert real is not None and real.startswith("^(app/|migrations/") and "docs/architecture\\.md" in real
    assert hs.rule_pattern(_rule("^app/")) == "^app/"
    assert hs.rule_pattern("no step here") is None
    assert hs.rule_pattern(_rule("^app/").replace("&& run=true", "&& grep -Eq '^x/' && run=true")) is None, "two patterns"


@pytest.fixture
def rule_repo(tmp_path: Path) -> Path:
    root = tmp_path / "r"
    root.mkdir()
    git(root, "init", "-q", "-b", "main")
    for key, value in (("user.email", "fake@example.com"), ("user.name", "Fake")):
        git(root, "config", key, value)
    (root / ".github" / "workflows").mkdir(parents=True)
    (root / hs.RULE_PATH).write_text(_rule("^app/"))
    (root / "app").mkdir()
    (root / "app" / "a.txt").write_text("fake\n")
    git(root, "add", "-A")
    git(root, "commit", "-qm", "main")
    return root


def _branch(root: Path, name: str, *changes: tuple[str, str | None]) -> str:
    git(root, "checkout", "-q", "-B", name, "main")
    for path, text in changes:
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        if text is None:
            git(root, "mv", "app/a.txt", path)
        else:
            (root / path).write_text(text)
    git(root, "add", "-A")
    git(root, "commit", "-qm", name)
    return git(root, "rev-parse", "HEAD")


def test_needs_suites_reads_main_s_rule_and_fails_closed(rule_repo: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    base = git(rule_repo, "rev-parse", "main")
    docs = _branch(rule_repo, "d", ("docs/handoff/x.md", "fake\n"))
    assert hs.needs_suites(rule_repo, base, docs) is False, "a successful diff no path of which matches runs nothing"
    assert hs.needs_suites(rule_repo, base, _branch(rule_repo, "a", ("app/b.txt", "fake\n"))) is True
    assert hs.needs_suites(rule_repo, base, _branch(rule_repo, "m", ("docs/moved.txt", None))) is True, "--no-renames"
    own_rule = _branch(rule_repo, "w", (hs.RULE_PATH, _rule("^\\.github/")))
    assert hs.needs_suites(rule_repo, base, own_rule) is False, "the task's own edit of the rule changes nothing"
    assert hs.needs_suites(rule_repo, "", docs) is True, "an unread main"
    assert hs.needs_suites(rule_repo, base, "f" * 40) is True, "a failed diff"
    with monkeypatch.context() as patch:
        patch.setattr(hs, "RULE_PATH", ".github/workflows/missing.yml")
        assert hs.needs_suites(rule_repo, base, docs) is True, "an unreadable rule"
    broken = _branch(rule_repo, "b", (hs.RULE_PATH, _rule("(")))
    later = _branch(rule_repo, "c", ("docs/y.md", "fake\n"))
    assert subprocess.run(["grep", "-Eq", "("], input=b"x", capture_output=True).returncode == 2
    assert hs.needs_suites(rule_repo, broken, later) is True, "grep exit 2"


# ---- verdicts, the child's environment and a run


@pytest.mark.parametrize(("code", "text", "want"), [
    (1, "  1 failed\n    [main] › journeys/quote.spec.ts:12:5 › fake", ("red", ["journeys/quote.spec.ts"])),
    (0, "  4 passed", ("green", [])), (0, "  1 flaky\n  3 passed", ("flaky", [])), (124, "", ("timeout", [])),
    (137, "", ("timeout", [])), (1, "Error: globalSetup failed", ("unavailable", [])),
])
def test_verdict(code: int, text: str, want: tuple[str, list[str]]) -> None:
    assert hs.verdict(code, text) == want


def test_the_child_environment_drops_every_job_token(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    names = ("RUNNER_CHECKS_TOKEN", "RUNNER_PUSH_TOKEN", "GH_TOKEN", "GITHUB_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL",
             "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY")
    for name in (*names, "FAKE_UNRELATED"):
        monkeypatch.setenv(name, "fake-value")
    kept = hs.child_env(tmp_path)
    assert not set(names) & set(kept) and kept["FAKE_UNRELATED"] == "fake-value" and kept["CI"] == "true"


@pytest.mark.parametrize(("script", "want"), [
    ("echo '  1 failed'; echo '    [late] › a.spec.ts:1:1 › x'; exit 1", "red"),
    ("echo 'skipped: no npx on PATH'; exit 3", "unavailable"), ("echo '  2 passed'", "green"),
])
def test_run_suite_and_child(script: str, want: str, rule_repo: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(hs, "SETUP", script)
    head = git(rule_repo, "rev-parse", "main")
    out = tmp_path / "out"
    out.mkdir()
    assert hs.child(head, out, rule_repo, ["e2e"]) == 0
    got = json.loads((out / "result.json").read_text())
    assert got["done"] is True and got["e2e"]["verdict"] == want
    assert ("why" in got["e2e"]) is (want == "unavailable") and (got["e2e"]["specs"] == ["a.spec.ts"]) is (want == "red")
    assert not (out / "tree").exists() and "tree" not in git(rule_repo, "worktree", "list"), "the worktree goes"


def test_stop_ends_this_job_s_child_group(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(hs, "BASE", tmp_path)
    monkeypatch.setenv("GITHUB_RUN_ID", "77")
    assert hs.stop() == "none", "no record"
    proc = subprocess.Popen(["sleep", "60"], start_new_session=True)
    (tmp_path / hs.BG).write_text(json.dumps({"job": "77-", "pid": proc.pid}))
    monkeypatch.setenv("GITHUB_RUN_ID", "78")
    assert hs.stop() == "none", "another job's child"
    monkeypatch.setenv("GITHUB_RUN_ID", "77")
    assert hs.stop() == "stopped" and not (tmp_path / hs.BG).exists()
    proc.poll()
    with pytest.raises(ProcessLookupError):
        os.kill(proc.pid, 0)


def test_stop_mid_suite_ends_the_suite_s_tree_and_removes_the_worktree(rule_repo: Path, tmp_path: Path) -> None:
    out, mark = tmp_path / "out", tmp_path / "grandchild.pid"
    out.mkdir()
    script = f"setsid sleep 300 & echo $! > {mark}; sleep 300 & wait"  # one escapes the suite's session, as servers do
    code = ("import sys; from runner import handin_suites as hs; hs.SETUP = sys.argv[1]; "
            "sys.exit(hs.main(['--head', sys.argv[2], '--out', sys.argv[3], '--root', sys.argv[4], 'e2e']))")
    proc = subprocess.Popen([sys.executable, "-c", code, script, git(rule_repo, "rev-parse", "main"), str(out), str(rule_repo)],
                            cwd=hs.RUNNER_ROOT, start_new_session=True)
    for _ in range(200):
        if mark.exists() and mark.read_text().strip():
            break
        time.sleep(0.05)
    grandchild = int(mark.read_text())
    assert grandchild in hs.tree_pids(proc.pid), "the nearest wrong input: a live grandchild"
    assert hs.stop(proc.pid) == "stopped" and not hs.ALIVE(proc.pid), "stop reaps the child itself"
    assert (hs._stat(grandchild) or ("X", 0))[0] in "ZX", "the suite's grandchild is gone"
    assert not (out / "tree").exists() and "tree" not in git(rule_repo, "worktree", "list"), "the worktree goes"
    assert "done" not in json.loads((out / "result.json").read_text() if (out / "result.json").exists() else "{}")


# ---- the answer: pending, green, timeout, red held once, rerun of the red suite


def _answer(record: dict[str, Any], head: str) -> tuple[str, str]:
    return hs.answer(record, Path("."), lambda: "b" * 40, head)


def test_no_match_runs_nothing(runs: Any, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(hs, "needs_suites", lambda root, base, head: False)
    record: dict[str, Any] = {}
    assert _answer(record, H1)[0] == hs.NONE and runs.launched == []


def test_pending_then_green_and_timeout_and_unavailable_are_never_green(runs: Any, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(hs, "CLOCK", itertools.count(0, 600).__next__)
    runs.results, runs.alive = [{}], True
    record: dict[str, Any] = {}
    status, text = _answer(record, H1)
    assert status == hs.PENDING and text.startswith(hs.PENDING_LOG) and record["running"]
    stops: list[int] = []
    monkeypatch.setattr(hs, "stop", lambda pid=None: stops.append(pid) or "stopped")
    Path(record["out"], "result.json").write_text(json.dumps({"e2e": {"verdict": "unavailable", "specs": [], "why": "no npx"}}))
    status, text = _answer(record, H1)
    assert status == hs.DONE and stops == [4242], "past LIMIT the child is stopped"
    assert "e2e: unavailable" in text and "(no npx)" in text and "ally: timeout" in text and "green" not in text
    assert runs.launched == [(H1, ["e2e", "ally"])]


def test_red_is_held_once_with_spec_names_and_a_redacted_150_row_tail_then_failed(runs: Any) -> None:
    runs.results = [{"e2e": RED, "ally": GREEN, "done": True}]
    record: dict[str, Any] = {}
    status, text = _answer(record, H1)
    assert status == hs.HELD and record["fix_used"] is True and text.startswith(f"{hs.RED_LOG} on {H1[:12]}: e2e")
    assert "journeys/quote.spec.ts" in text and "row 0" in text and "early row" not in text and "1 failed" in text
    assert TOKEN not in text and EMAIL not in text and "[redacted]" in text
    assert len(text.splitlines()) == 2 + hs.TAIL
    assert _answer(record, H1)[0] == hs.FAILED, "a repeated call or a fix round that committed nothing (D-6103)"
    assert len(runs.launched) == 1


@pytest.mark.parametrize("second", [GREEN, RED])
def test_after_a_fix_commit_only_the_red_suite_runs_and_the_green_keeps_its_sha(runs: Any, second: dict[str, Any]) -> None:
    runs.results = [{"e2e": GREEN, "ally": RED, "done": True}, {"ally": second, "done": True}]
    record: dict[str, Any] = {}
    assert _answer(record, H1)[0] == hs.HELD
    status, text = _answer(record, H2)
    assert runs.launched == [(H1, ["e2e", "ally"]), (H2, ["ally"])]
    assert record["results"]["e2e"]["sha"] == H1 and record["results"]["ally"]["sha"] == H2
    assert status == (hs.DONE if second is GREEN else hs.FAILED)
    assert (f"e2e: green on {H1[:12]}" in text) is (second is GREEN)


# ---- the runner commands


@pytest.fixture
def claimed(repo: dict[str, Path], tmp_path: Path, monkeypatch: pytest.MonkeyPatch, runs: Any) -> Any:
    _handoff(tmp_path, monkeypatch)
    env, cfg, paths = _claimed(repo, tmp_path)
    head = worker_commit(repo["a"], TASK["branch"], "app/k10.txt")
    calls: list[tuple[str, str]] = []
    env.collect_result = lambda task, outcome, w, r, log="", **kw: calls.append((outcome, log)) or cycle.WorkerResult("tests_failed", log=log)  # type: ignore[method-assign]  # reason: the hand-in's own checks are other tests'
    return SimpleNamespace(env=env, cfg=cfg, head=head, calls=calls, runs=runs)


def test_suites_before_review_then_after_reuses_its_result(claimed: Any) -> None:
    claimed.runs.results = [{"e2e": GREEN, "ally": GREEN, "done": True}]
    assert entry.suites(entry.parse_args(["--suites"]), claimed.cfg, claimed.env) == hs.DONE
    assert claimed.calls == [] and _kept()["suites"]["head"] == claimed.head
    entry.after(entry.parse_args(["--after"]), claimed.cfg, claimed.env)
    assert claimed.calls == [("submitted", "")] and len(claimed.runs.launched) == 1


def test_after_holds_a_first_red_then_ends_suites_failed_through_collect_result(claimed: Any) -> None:
    claimed.runs.results = [{"e2e": RED, "ally": GREEN, "done": True}]
    assert entry.after(entry.parse_args(["--after"]), claimed.cfg, claimed.env) == entry.SUITES_HELD
    assert claimed.calls == [] and _kept()["suites_log"].startswith(hs.RED_LOG)
    entry.after(entry.parse_args(["--after"]), claimed.cfg, claimed.env)
    assert claimed.calls[0][0] == cycle.SUITES_FAILED and claimed.calls[0][1].startswith(hs.RED_LOG)


def test_a_later_failed_ending_carries_suites_log(claimed: Any, monkeypatch: pytest.MonkeyPatch) -> None:
    _handoff(entry.ROOT, monkeypatch, suites_log="hand-in suites red on fake")
    entry.after(entry.parse_args(["--after", "--outcome", "tests_failed", "--log", "fake"]), claimed.cfg, claimed.env)
    assert claimed.calls == [("tests_failed", "fake; the last pre-hand-in gate before it: hand-in suites red on fake")]


@pytest.mark.parametrize("case", ["no_task", "other_task", "no_branch", "stand_in", "not_submitted", "dry_run"])
def test_an_ineligible_hand_in_runs_no_suite(case: str, claimed: Any, monkeypatch: pytest.MonkeyPatch) -> None:
    env, task, found, outcome = claimed.env, {"id": "K10"}, {"task": "K10", "session": "session-a"}, "submitted"
    if case == "no_task":
        found = {}
    elif case == "other_task":
        found["task"] = "K11"
    elif case == "no_branch":
        git(env.root, "checkout", "-q", "main")
        git(env.root, "branch", "-D", TASK["branch"])
    elif case == "stand_in":
        env = SimpleNamespace(root=env.root, dry_run=False)
    elif case == "dry_run":
        env.dry_run = True
    else:
        outcome = "tests_failed"
    assert entry.suites_head(env, task, found, outcome) == ""
    monkeypatch.setattr(entry, "read_handoff", lambda: found)
    assert entry.suites_first(env, outcome, lambda t, *a: cycle.WorkerResult("fake"))(task).outcome == "fake"
    assert claimed.runs.launched == [], "collect_result exactly as today, no child"


def test_suites_adopts_the_hand_off_session_refuses_another_and_writes_nothing_in_a_dry_run(claimed: Any, monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("RUNNER_SESSION", "GITHUB_RUN_ID"):
        monkeypatch.delenv(name, raising=False)
    assert entry.session_id(entry.parse_args(["--suites"]), "actions") == "session-a"
    other = live_config("session-b", entry.ROOT, claimed.env)
    assert entry.suites(entry.parse_args(["--suites"]), other, claimed.env) == "not_lease_holder"
    before = (entry.ROOT / entry.HANDOFF).read_text()
    claimed.env.dry_run = True
    assert entry.suites(entry.parse_args(["--suites", "--dry-run"]), claimed.cfg, claimed.env) == hs.NONE
    assert (entry.ROOT / entry.HANDOFF).read_text() == before and claimed.runs.launched == []
    with pytest.raises(SystemExit):
        entry.parse_args(["--suites", "--after"])


@pytest.mark.parametrize(("argv", "result"), [
    (["--after"], entry.SUITES_PENDING), (["--suites"], entry.SUITES_PENDING), (["--suites"], hs.DONE), (["--after"], entry.SUITES_HELD),
])
def test_pending_and_suites_answers_write_no_row_and_keep_the_hand_off(
    argv: list[str], result: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
) -> None:
    _handoff(tmp_path, monkeypatch)
    rows: list[dict[str, Any]] = []
    env = SimpleNamespace(starter="actions", runner_sha="x", log=[], first_state=None, last_state=None, write_cycle_log=rows.append)
    monkeypatch.setattr(entry, "build", lambda args, outbox: (SimpleNamespace(lanes=1, session="session-a"), env))
    monkeypatch.setattr(entry, "run", lambda args, cfg, e: result)
    assert entry.main(argv) == 0
    assert (rows == []) is (result != entry.SUITES_HELD) and (tmp_path / entry.HANDOFF).exists()


# ---- the session prompt


def test_the_session_runs_suites_before_review_and_handles_its_answers() -> None:
    text = WORKFLOW.read_text(encoding="utf-8")
    three, four, five, five_a = _step(text, "3."), _step(text, "4."), _step(text, "5."), _step(text, "5a.")
    assert "only the specs its change touches" in three and "early full e2e run (D-6020)" in three
    assert four.index("python3 -m runner --suites") < four.index("Then run the reviewer subagent")
    assert "suites_red" in four and "suites_failed" in four and "budget: stop" in four
    assert "suites_pending" in five and "suites_red" in five_a and "NEW reviewer" in five_a
    assert "from runner.handin_suites import stop" in text
