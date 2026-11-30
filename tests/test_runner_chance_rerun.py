"""T908: a chance red in a test the task never touched is re-run once before the attempt fails (D-6074, D-6086,
D-6101, D-6103). Fake `gh` replies, a local bare origin for `claude/kit-state`; fake data only."""

from __future__ import annotations

import json
import subprocess
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any

import pytest

from runner import chance_rerun as cr, cycle, github_env as ge, state as st, verify
from runner.github_env import GitHubEnv

NOW = datetime(2026, 11, 29, 8, 0, tzinfo=timezone.utc)
TEST = "tests/integration/tests/help_requests.rs"
FAKE_TOKEN = "ghs_" + "c" * 30  # token-shaped, built at run time
ESC = "\x1b"
BASE = "repos/o/r/"


def git(cwd: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, check=True).stdout.strip()


def rust_log(panic: str = TEST, extra: tuple[str, ...] = ()) -> str:
    """A T884-shaped job log: checkout, the failed test step (its env group names a changed file), cleanup."""
    return "\n".join([
        "2026-11-29T07:01:00.0000000Z ##[group]Run actions/checkout@v4",
        "2026-11-29T07:01:01.0000000Z ##[endgroup]",
        "2026-11-29T07:02:00.0000000Z ##[group]Run cargo test -p askhava-integration",
        "2026-11-29T07:02:00.1000000Z env:",
        f"2026-11-29T07:02:00.2000000Z   FAKE: {FAKE_TOKEN} panicked at app/fake/src/lib.rs:1:1",
        "2026-11-29T07:02:01.0000000Z ##[endgroup]",
        "2026-11-29T07:03:00.0000000Z test help_requests::fake_case ... FAILED",
        f"2026-11-29T07:03:01.0000000Z {ESC}[31mthread 'help_requests::fake_case' panicked at {panic}:152:9:{ESC}[0m",
        *extra,
        "2026-11-29T07:04:00.0000000Z ##[error]Process completed with exit code 101.",
        "2026-11-29T07:06:00.0000000Z Post job cleanup.",
    ])


STEP = {"name": "Integration tests", "conclusion": "failure", "started_at": "2026-11-29T07:02:00Z",
        "completed_at": "2026-11-29T07:05:00Z"}
OK_STEP = {"name": "Set up job", "conclusion": "success", "started_at": "2026-11-29T07:00:00Z",
           "completed_at": "2026-11-29T07:00:30Z"}


class Gh:
    """Fake `gh api`: exact-path replies (a callable is asked), every call recorded; a missing path fails."""

    def __init__(self, replies: dict[str, Any]) -> None:
        self.replies, self.calls, self.posts = replies, [], []  # type: list[list[str]], list[str]
        self.on_post: Any = None
        self.post_code = 0

    def __call__(self, args: list[str], stdin: str | None, cwd: Path) -> tuple[int, str, str]:
        self.calls.append(args)
        if args[0] != "gh":
            done = subprocess.run(args, input=stdin, cwd=cwd, capture_output=True, text=True, check=False)
            return done.returncode, done.stdout, done.stderr
        if args[:4] == ["gh", "api", "-X", "POST"]:
            self.posts.append(args[4])
            if self.on_post:
                self.on_post()
            return self.post_code, "", "refused"
        value = self.replies.get(args[-1].removeprefix(BASE))
        value = value() if callable(value) else value
        if value is None:
            return 1, "", f"gh: Not Found {FAKE_TOKEN}"
        return 0, value if isinstance(value, str) else json.dumps(value), ""


@pytest.fixture()
def world(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> dict[str, Any]:
    """origin with main (the PR head) and claude/kit-state holding K11 MERGE_PENDING on it; clone `a`."""
    origin, seed = tmp_path / "origin.git", tmp_path / "seed"
    git(tmp_path, "init", "--bare", "-b", "main", str(origin))
    git(tmp_path, "clone", "-q", str(origin), str(seed))
    git(seed, "config", "user.name", "Fake Runner")
    git(seed, "config", "user.email", "runner@example.com")
    for path in (TEST, "app/fake/src/lib.rs", "tests/test_fake.py"):
        (seed / path).parent.mkdir(parents=True, exist_ok=True)
        (seed / path).write_text("fake\n")
    git(seed, "add", "-A")
    git(seed, "commit", "-qm", "main")
    git(seed, "push", "-q", "origin", "main")
    head = git(seed, "rev-parse", "HEAD")
    monkeypatch.setenv("RUNNER_CHECKS_TOKEN", FAKE_TOKEN)
    monkeypatch.delenv("RUNNER_PUSH_TOKEN", raising=False)
    monkeypatch.setattr(ge.time, "sleep", lambda _s: None)
    world = {"tmp": tmp_path, "origin": origin, "seed": seed, "head": head}
    set_state(world, {"id": "K11", "status": st.MERGE_PENDING, "reviewed_sha": head})
    return world


def set_state(world: dict[str, Any], task: dict[str, Any], **top: Any) -> None:
    seed = world["seed"]
    if "state" not in world:
        git(seed, "checkout", "-q", "--orphan", "claude/kit-state")
        git(seed, "rm", "-rqf", ".")
    world["state"] = True
    (seed / "kit").mkdir(exist_ok=True)
    (seed / "kit" / "state.json").write_text(json.dumps({"schema": 1, "lease": None, "tasks": [task], **top}))
    git(seed, "add", "kit/state.json")
    git(seed, "commit", "-qm", "state")
    git(seed, "push", "-q", "origin", "HEAD:claude/kit-state")


def replies(head: str, log: str = "", **over: Any) -> dict[str, Any]:
    ci, leaf = "https://github.com/o/r/actions/runs/77/job/{}".format(11), "https://github.com/o/r/actions/runs/77/job/12"
    runs = [{"name": "Ci", "head_sha": head, "conclusion": "failure", "details_url": ci},
            {"name": "Rust tests", "head_sha": head, "conclusion": "failure", "details_url": leaf},
            {"name": "Twin", "head_sha": head, "conclusion": "success"}, {"name": "Ally", "head_sha": head, "conclusion": "success"}]
    job = {"run_id": 77, "run_attempt": 1, "head_sha": head}
    out = {"pulls?head=o:claude/task/K11-x&state=all&per_page=20": [{"number": 7, "head": {"sha": head}, "state": "open"}],
           f"commits/{head}/check-runs?per_page=100": {"total_count": 4, "check_runs": runs},
           "actions/jobs/11": {**job, "steps": [OK_STEP, {**STEP, "name": "Summary"}]},
           "actions/jobs/12": {**job, "steps": [OK_STEP, STEP]}, "actions/jobs/12/logs": log or rust_log(),
           "actions/jobs/11/logs": "2026-11-29T07:04:00.0000000Z ##[group]Run fake summary\n2026-11-29T07:04:00.5000000Z ##[endgroup]\n2026-11-29T07:04:01.0000000Z ##[error]a leaf failed",
           "pulls/7/files?per_page=100&page=1": [{"filename": "app/fake/src/lib.rs"}],
           "actions/runs/77?exclude_pull_requests=true": {"status": "completed", "conclusion": "failure", "run_attempt": 1, "head_sha": head},
           "pulls/7": {"state": "open", "head": {"sha": head}}}
    out.update(over)
    return out


def make(world: dict[str, Any], gh: Gh, clone: str = "a", switch: Any = True, owns: list[str] | None = None,
         **kw: Any) -> GitHubEnv:
    root = world["tmp"] / clone
    if not root.exists():
        git(world["tmp"], "clone", "-q", str(world["origin"]), str(root))
    (root / "kit").mkdir(exist_ok=True)
    (root / "kit" / "runner.json").write_text(json.dumps({"chance_rerun": switch}))
    task = {"id": "K11", "branch": "claude/task/K11-x", "owns": owns if owns is not None else ["app/fake/"]}
    env = GitHubEnv(root, [task], world["tmp"] / f"outbox-{clone}", repo="o/r", starter="actions", runner_sha="r" * 40,
                    run=gh, clock=kw.pop("clock", lambda: datetime.now(timezone.utc)), **kw)
    env.read_state()
    return env


def marker(world: dict[str, Any], run: int = 77) -> str | None:
    done = subprocess.run(["git", "show", f"claude/kit-state:outbox/K11-chance-rerun-{run}.md"], cwd=world["origin"],
                          capture_output=True, text=True, check=False)
    return done.stdout if done.returncode == 0 else None


def verdict(world: dict[str, Any], gh: Gh, **kw: Any) -> str:
    env = make(world, gh, **kw)
    pr = env.pr_for("K11")
    assert pr is not None and not any(FAKE_TOKEN in line for line in env.log)
    world["env"] = env
    return verify.checks_state(pr)


def test_a_t884_shaped_red_in_an_untouched_test_is_re_run_once_after_its_outbox_item_is_pushed(world: dict[str, Any]) -> None:
    gh = Gh(replies(world["head"]))
    seen: list[str | None] = []
    gh.on_post = lambda: seen.append(marker(world))
    assert verdict(world, gh) == "pending" and gh.posts == ["repos/o/r/actions/runs/77/rerun-failed-jobs"]
    item = seen[0] or ""
    assert "kind: info" in item and TEST in item and "Rust tests" in item and "https://github.com/o/r/actions/runs/77" in item
    assert "run flake-run, D-6021; a flaky test gets a fix task first, BUILD_BRIEF.md:272" in item and FAKE_TOKEN not in item
    assert git(world["origin"], "diff", "--name-only", "claude/kit-state~1", "claude/kit-state") == "outbox/K11-chance-rerun-77.md"
    assert world["env"].log == [f"chance re-run: K11 run 77 failed jobs re-run once; tests {TEST} (D-6074)"]
    assert verdict(world, gh) == "pending" and len(gh.posts) == 1  # a second call finds the item: no second POST


def test_a_second_caller_finding_the_item_reads_pending_for_ten_minutes_then_as_today(world: dict[str, Any]) -> None:
    gh = Gh(replies(world["head"]))
    assert verdict(world, gh) == "pending"
    git(world["seed"], "pull", "-q", "--ff-only", "origin", "claude/kit-state")
    (world["seed"] / "outbox" / "sent").mkdir(parents=True)
    git(world["seed"], "mv", "outbox/K11-chance-rerun-77.md", "outbox/sent/")  # notify.yml's move, later than the item
    git(world["seed"], "commit", "-qm", "sent")
    git(world["seed"], "push", "-q", "origin", "HEAD:claude/kit-state")
    first = int(git(world["origin"], "log", "--reverse", "--format=%ct", "claude/kit-state", "--", "outbox").split()[0])
    at = datetime.fromtimestamp(first, timezone.utc)
    assert verdict(world, gh, clone="b", clock=lambda: at + timedelta(seconds=600)) == "pending"
    assert verdict(world, gh, clone="b", clock=lambda: at + timedelta(seconds=601)) == "failed" and len(gh.posts) == 1


def bad_leaf(world: dict[str, Any], **job: Any) -> dict[str, Any]:
    head = world["head"]
    return {"actions/jobs/12": {"run_id": 77, "run_attempt": 1, "head_sha": head, "steps": [OK_STEP, STEP], **job}}


PYTEST = "2026-11-29T07:03:01.0000000Z FAILED tests/test_fake.py::test_case - AssertionError"
PLAYWRIGHT = "2026-11-29T07:03:01.0000000Z   ✘  1 tests/a11y/fake.spec.ts:3:1 › fake page"
NO_RERUN = {
    "in the diff": lambda w: {"pulls/7/files?per_page=100&page=1": [{"filename": TEST}]},
    "a rename's old path": lambda w: {"pulls/7/files?per_page=100&page=1": [{"filename": "tests/x.rs", "previous_filename": TEST}]},
    "absolute": lambda w: {"actions/jobs/12/logs": rust_log("/home/fake/" + TEST)},
    "dot-dot": lambda w: {"actions/jobs/12/logs": rust_log("tests/../" + TEST)},
    "missing file": lambda w: {"actions/jobs/12/logs": rust_log("tests/integration/tests/gone.rs")},
    "a directory": lambda w: {"actions/jobs/12/logs": rust_log("tests/integration/tests")},
    "pytest red": lambda w: {"actions/jobs/12/logs": rust_log().replace(rust_log().splitlines()[7], PYTEST)},
    "playwright red": lambda w: {"actions/jobs/12/logs": rust_log().replace(rust_log().splitlines()[7], PLAYWRIGHT)},
    "compile error": lambda w: {"actions/jobs/12/logs": rust_log(extra=("2026-11-29T07:03:02.0000000Z error[E0425]: cannot find value",))},
    "another step's error": lambda w: {"actions/jobs/12/logs": rust_log() + "\n2026-11-29T07:06:01.0000000Z ##[error]Fake post error"},
    "step times elsewhere": lambda w: bad_leaf(w, steps=[OK_STEP, {**STEP, "started_at": "2026-11-29T07:05:01Z"}]),
    "two failed steps": lambda w: bad_leaf(w, steps=[{**OK_STEP, "conclusion": "failure"}, STEP]),
    "two failed runs": lambda w: bad_leaf(w, run_id=78),
    "attempt 2": lambda w: bad_leaf(w, run_attempt=2),
    "job on another head": lambda w: bad_leaf(w, head_sha="f" * 40),
    "truncated check runs": lambda w: {f"commits/{w['head']}/check-runs?per_page=100": {
        **replies(w["head"])[f"commits/{w['head']}/check-runs?per_page=100"], "total_count": 101}},
    "files page error": lambda w: {"pulls/7/files?per_page=100&page=1": None},
    "full third page": lambda w: {f"pulls/7/files?per_page=100&page={n}": [{"filename": f"f{n}-{i}"} for i in range(100)] for n in (1, 2, 3)},
    "red main": lambda w: set_state(w, {"id": "K11", "status": st.MERGE_PENDING, "reviewed_sha": w["head"]}, main_red={"check": "Ci"}),
    "not reviewed head": lambda w: set_state(w, {"id": "K11", "status": st.MERGE_PENDING, "reviewed_sha": "e" * 40}),
    "not merge pending": lambda w: set_state(w, {"id": "K11", "status": st.IN_PROGRESS, "reviewed_sha": w["head"]}),
}


@pytest.mark.parametrize("case", sorted(NO_RERUN))
def test_no_rerun_and_the_red_stands(world: dict[str, Any], case: str) -> None:
    gh = Gh(replies(world["head"], **(NO_RERUN[case](world) or {})))
    assert verdict(world, gh) == "failed" and gh.posts == [] and marker(world) is None


@pytest.mark.parametrize("kw", [{"owns": [TEST]}, {"owns": ["tests/integration/"]}, {"owns": ["tests/integration"]},
                                {"switch": False}, {"switch": "true"}, {"dry_run": True}])
def test_owned_paths_the_switch_and_a_dry_run_make_no_rerun(world: dict[str, Any], kw: dict[str, Any]) -> None:
    gh = Gh(replies(world["head"]))
    assert verdict(world, gh, **kw) == "failed" and gh.posts == [] and marker(world) is None


def test_an_owns_neighbour_is_not_under_it(world: dict[str, Any]) -> None:
    gh = Gh(replies(world["head"]))
    assert verdict(world, gh, owns=["tests/integration/tests/help"]) == "pending" and len(gh.posts) == 1


def test_no_job_token_or_fix_main_makes_no_rerun(world: dict[str, Any], monkeypatch: pytest.MonkeyPatch) -> None:
    gh = Gh(replies(world["head"]))
    env = make(world, gh)
    assert not env._may_rerun(st.FIX_MAIN, world["head"]) and env._may_rerun("K11", world["head"])
    monkeypatch.delenv("RUNNER_CHECKS_TOKEN")
    assert verify.checks_state(env.pr_for("K11") or {}) == "failed" and gh.posts == []


@pytest.mark.parametrize("case", ["only Ci", "timed_out", "cancelled"])
def test_only_ci_or_a_timed_out_or_cancelled_job_makes_no_rerun(world: dict[str, Any], case: str) -> None:
    head = world["head"]
    key = f"commits/{head}/check-runs?per_page=100"
    runs = [dict(r) for r in replies(head)[key]["check_runs"] if case != "only Ci" or r["name"] != "Rust tests"]
    if case != "only Ci":
        runs[1]["conclusion"] = case
    gh = Gh(replies(head, **{key: {"total_count": len(runs), "check_runs": runs}}))
    assert verdict(world, gh) == "failed" and gh.posts == []


def test_a_location_only_in_an_earlier_passing_step_is_not_the_failed_steps(world: dict[str, Any]) -> None:
    log = "\n".join([*rust_log().splitlines()[:8], "2026-11-29T07:04:30.0000000Z ##[group]Run python3 scripts/coverage_floor.py",
                     "2026-11-29T07:04:31.0000000Z ##[endgroup]", "2026-11-29T07:04:32.0000000Z fake coverage under floor",
                     "2026-11-29T07:04:33.0000000Z ##[error]Process completed with exit code 1."])
    step = {**STEP, "name": "Coverage floor", "started_at": "2026-11-29T07:04:30Z"}
    gh = Gh(replies(world["head"], **{"actions/jobs/12/logs": log}, **bad_leaf(world, steps=[OK_STEP, {**STEP, "conclusion": "success"}, step])))
    assert cr.locations(log) == [] and verdict(world, gh) == "failed" and gh.posts == []


def test_locations_cleans_rows_skips_groups_and_reads_only_the_failed_step() -> None:
    assert cr.locations(rust_log()) == [TEST]
    assert cr.marks(rust_log()) == ("2026-11-29T07:02:00", ["2026-11-29T07:04:00"])
    assert cr.locations("panicked at a.rs:1:1\n##[error]x") == [] and cr.locations("##[group]Run x\nno error") == []
    assert cr.clean(f"2026-11-29T07:03:01.5Z {ESC}[1mfake{ESC}[0m\x07") == "fake"


@pytest.mark.parametrize("status", ["queued", "in_progress"])
def test_a_run_in_flight_reads_pending_whatever_the_switch(world: dict[str, Any], status: str) -> None:
    run = {"status": status, "run_attempt": 2, "head_sha": world["head"]}
    gh = Gh(replies(world["head"], **{"actions/runs/77?exclude_pull_requests=true": run}))
    assert verdict(world, gh, switch=False) == "pending" and gh.posts == [] and world["env"].log == []


def test_an_unreadable_run_status_leaves_the_red(world: dict[str, Any]) -> None:
    gh = Gh(replies(world["head"], **{"actions/runs/77?exclude_pull_requests=true": None}))
    assert verdict(world, gh, switch=False) == "failed" and world["env"].log == []


@pytest.mark.parametrize("after, want", [("completed", "failed"), ("in_progress", "pending")])
def test_a_refused_post_reads_pending_only_on_a_run_in_flight(world: dict[str, Any], after: str, want: str) -> None:
    head, statuses = world["head"], iter(["completed", "completed", after])
    gh = Gh(replies(head, **{"actions/runs/77?exclude_pull_requests=true":
                             lambda: {"status": next(statuses), "run_attempt": 1, "head_sha": head, "conclusion": "failure"}}))
    gh.post_code = 1
    assert verdict(world, gh) == want and len(gh.posts) == 1 and marker(world) is not None


class Pushes(Gh):
    """Gh whose `git push` (and optionally `git ls-tree --name-only`) answers as scripted, the rest really runs."""

    def __init__(self, replies: dict[str, Any], push: list[int], ls_fails: bool = False) -> None:
        super().__init__(replies)
        self.push, self.ls_fails, self.on_push = push, ls_fails, None  # type: list[int], bool, Any

    def __call__(self, args: list[str], stdin: str | None, cwd: Path) -> tuple[int, str, str]:
        if args[:3] == ["git", "push", "--porcelain"] and self.push:
            if self.on_push:
                self.on_push()
            if self.push.pop(0):
                return 1, "", "rejected"
        if args[:3] == ["git", "ls-tree", "--name-only"] and self.ls_fails:
            return 128, "", "fatal: fake read error"
        return super().__call__(args, stdin, cwd)


def test_a_failed_push_or_marker_read_makes_no_post(world: dict[str, Any]) -> None:
    assert verdict(world, Pushes(replies(world["head"]), push=[1, 1, 1])) == "failed" and marker(world) is None
    gh = Pushes(replies(world["head"]), push=[], ls_fails=True)
    assert verdict(world, gh) == "failed" and gh.posts == [] and marker(world) is None


def test_the_head_moving_during_a_reservation_retry_means_no_post(world: dict[str, Any]) -> None:
    gh = Pushes(replies(world["head"]), push=[1, 0])
    gh.on_push = lambda: gh.replies.update({"pulls/7": {"state": "open", "head": {"sha": "d" * 40}}})
    assert verdict(world, gh) == "failed" and gh.posts == [] and marker(world) is not None


def test_a_pending_report_on_the_old_head_takes_the_usual_update_step(world: dict[str, Any]) -> None:
    gh = Gh(replies(world["head"]))
    env = make(world, gh)
    pr = dict(env.pr_for("K11") or {}, auto_merge=True)

    class Updates:
        def update_branch(self, branch: str, reviewed: str) -> dict[str, Any]:
            return {"status": "pushed", "sha": "b" * 40, "main": "m" * 40}

    state = {"tasks": [{"id": "K11", "status": st.MERGE_PENDING, "reviewed_sha": world["head"], "branch": "claude/task/K11-x"}]}
    state, result = cycle._open_pr_step(state, Updates(), "K11", pr, True, NOW)  # type: ignore[arg-type]
    assert result == "branch_updated" and st.entry(state, "K11")["reviewed_sha"] == "b" * 40


def test_only_the_rerun_post_and_the_run_read_carry_the_job_token(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("RUNNER_CHECKS_TOKEN", FAKE_TOKEN)
    monkeypatch.setenv("RUNNER_PUSH_TOKEN", "ghs_" + "p" * 30)
    monkeypatch.setenv("GITHUB_REPOSITORY", "o/r")
    seen: list[tuple[list[str], str]] = []
    monkeypatch.setattr(ge, "_run", lambda args, stdin, cwd, env, timeout=600: (
        seen.append((args, (env or {}).get("GH_TOKEN", ""))), subprocess.CompletedProcess(args, 0, "", ""))[1])
    calls = {("api", "-X", "POST", "repos/o/r/actions/runs/77/rerun-failed-jobs"): FAKE_TOKEN,
             ("api", "-H", "Accept: application/vnd.github+json", "repos/o/r/actions/runs/77?exclude_pull_requests=true"): FAKE_TOKEN,
             ("api", "-X", "GET", "repos/o/r/actions/runs/77/rerun-failed-jobs"): "",
             ("api", "-X", "POST", "repos/o/r/actions/runs/77/rerun"): "", ("api", "-X", "POST", "repos/o/r/actions/runs/77/cancel"): "",
             ("api", "repos/o/r/actions/runs/77"): "", ("api", "-X", "POST", "repos/o/r/actions/runs/77/rerun-failed-jobs?x=1"): ""}
    for args, token in calls.items():
        seen.clear()
        ge.run_command(["gh", *args], None, Path("."))
        assert (seen[0][1] == FAKE_TOKEN) == bool(token), args
        assert all(FAKE_TOKEN not in " ".join(a) for a, _ in seen)


def test_decide_alone_refuses_attempt_two_and_unsafe_paths() -> None:
    leaf = {"name": "Rust tests", "conclusion": "failure", "run_id": 77, "attempt": 1, "steps": [OK_STEP, STEP], "log": rust_log()}
    ask = dict(complete=True, exists=lambda path: True)
    assert cr.decide([leaf], set(), [], **ask) == [TEST]
    assert cr.decide([{**leaf, "attempt": 2}], set(), [], **ask) == [] and cr.decide([leaf], None, [], **ask) == []
    for bad in ("C:\\fake\\x.rs", "\\fake\\x.rs", "tests\\..\\x.rs"):
        assert cr.decide([{**leaf, "log": rust_log(bad)}], set(), [], **ask) == [], bad
