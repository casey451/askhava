"""scripts/ci_proven.py, the proven-parent pass of `Ci` (D-4281, T638). Each case builds a real temporary git
repository shaped like the runner's update merge (HEAD = merge of the reviewed head C and main's tip) and fakes
only the GitHub REST answers; every planted case must print `unproven:` for its own reason, while the clean
case (main moved only by docs) prints `proven=<C>`. Fake data only; no network.
"""

from __future__ import annotations

import importlib.util
import io
import json
import shutil
import subprocess
import threading
import urllib.error
from collections.abc import Iterator
from contextlib import contextmanager
from email.message import Message
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("ci_proven", ROOT / "scripts/ci_proven.py")
assert SPEC is not None and SPEC.loader is not None
ci_proven = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ci_proven)

REPO = "example-org/example-repo"
ENV = {"GITHUB_REPOSITORY": REPO, "GH_TOKEN": "fake-token-not-a-secret", "GITHUB_API_URL": "https://api.test"}
STEPS = {  # (job name in ci.yml, flag) -> the `changes` step's job id
    ("Checks", "rust"): "checks", ("Checks", "npm"): "checks", ("Lint and slow tests", "rust"): "lint",
    ("Coverage", "rust"): "coverage", ("E2e", "run"): "e2e"}
# One path each job's own rule matches and no other proof input does.
COMPILED = {("Checks", "rust"): "tests/mutation/mutants.toml", ("Checks", "npm"): "eslint.config.js",
            ("Lint and slow tests", "rust"): "clippy.toml", ("Coverage", "rust"): "kit/layers.json",
            ("E2e", "run"): "perf/bench.py"}


def git(cwd: Path, *args: str) -> str:
    done = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, check=True)
    return done.stdout.strip()


def commit(cwd: Path, message: str, changes: dict[str, str | None]) -> str:
    """Write (or delete, for None) each file, then commit everything."""
    for name, text in changes.items():
        path = cwd / name
        if text is None:
            path.unlink()
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
    git(cwd, "add", "-A")
    git(cwd, "commit", "-q", "--allow-empty", "-m", message)
    return git(cwd, "rev-parse", "HEAD")


def merge(cwd: Path, *parents: str) -> str:
    """A merge commit of `parents` (the first one's tree with the others merged in), checked out detached."""
    git(cwd, "checkout", "-q", "--detach", parents[0])
    git(cwd, "merge", "-q", "--no-ff", "--no-edit", *parents[1:])
    return git(cwd, "rev-parse", "HEAD")


class Repo:
    """base -> main tip M (main moves by `main_change`); base -> C (the branch); HEAD = merge(C, M)."""

    def __init__(self, root: Path, main_change: dict[str, str | None]) -> None:
        self.root = root
        git(root, "init", "-q", "-b", "main")
        git(root, "config", "user.email", "ci@example.test")
        git(root, "config", "user.name", "Fake Tester")
        git(root, "config", "commit.gpgsign", "false")
        base = commit(root, "base", {"docs/readme.md": "a\n", "app/core/src/lib.rs": "// fake\n",
                                     "docs/notes.md": "n\n"})
        self.main = commit(root, "main moves", main_change)
        git(root, "update-ref", "refs/remotes/origin/main", self.main)
        git(root, "checkout", "-q", "-b", "branch", base)
        self.c = commit(root, "branch work", {"app/core/src/work.rs": "// fake work\n"})
        self.head = merge(root, self.c, self.main)


def step_script(tmp: Path, job: str, flag: str) -> str:
    """The real `changes` step script of that job in ci.yml, written where `$0` would point."""
    ci = yaml.safe_load((ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8"))
    (step,) = [s for s in ci["jobs"][STEPS[(job, flag)]]["steps"] if s.get("id") == "changes"]
    path = tmp / f"step-{STEPS[(job, flag)]}.sh"
    path.write_text(step["run"], encoding="utf-8")
    return str(path)


def run(sha: str, job: str = "Checks", **over: Any) -> dict[str, Any]:
    """A fake ci.yml push run on `sha` from this repository."""
    return {"id": over.pop("id", 11), "workflow_id": 7, "path": ".github/workflows/ci.yml", "event": "push",
            "status": "completed", "head_sha": sha, "repository": {"full_name": REPO},
            "head_repository": {"full_name": REPO}, **over}


def job(name: str, conclusion: str | None = "success", status: str = "completed") -> dict[str, Any]:
    return {"name": name, "status": status, "conclusion": conclusion, "run_attempt": 1}


class Api:
    """Routes the script's GET calls to fake answers; an answer may be an exception or raw bytes."""

    def __init__(self, runs: list[dict[str, Any]], jobs: dict[int, list[dict[str, Any]]]) -> None:
        self.answers: dict[str, Any] = {
            "/actions/workflows/ci.yml": {"id": 7, "path": ".github/workflows/ci.yml"},
            "/actions/runs?": {"total_count": len(runs), "workflow_runs": runs}}
        for run_id, listed in jobs.items():
            self.answers[f"/actions/runs/{run_id}/jobs"] = {"total_count": len(listed), "jobs": listed}

    def __call__(self, request: Any, timeout: float) -> io.BytesIO:
        assert timeout == 10
        assert request.get_header("Authorization") == "Bearer fake-token-not-a-secret"
        url = request.full_url
        assert url.startswith(f"https://api.test/repos/{REPO}/")
        key = next(k for k in self.answers if k in url)
        answer = self.answers[key]
        if isinstance(answer, BaseException):
            raise answer
        return io.BytesIO(answer if isinstance(answer, bytes) else json.dumps(answer).encode())


def decide(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, api: Api, job_flag: tuple[str, str] = ("Checks", "rust"),
           env: dict[str, str] = ENV) -> str:
    monkeypatch.chdir(tmp_path / "repo")
    monkeypatch.setattr(ci_proven.urllib.request, "urlopen", api)
    return ci_proven.decide(job_flag[0], job_flag[1], step_script(tmp_path, *job_flag), env)


def green(repo: Repo, name: str = "Checks") -> Api:
    return Api([run(repo.c)], {11: [job(name)]})


def make(tmp_path: Path, main_change: dict[str, str | None] | None = None) -> Repo:
    (tmp_path / "repo").mkdir()
    return Repo(tmp_path / "repo", main_change or {"docs/readme.md": "b\n"})


@pytest.mark.parametrize("job_flag", list(STEPS))
def test_a_docs_only_move_of_main_is_proven_for_every_flag(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                            job_flag: tuple[str, str]) -> None:
    repo = make(tmp_path)
    assert decide(tmp_path, monkeypatch, green(repo, job_flag[0]), job_flag) == f"proven={repo.c}"


@pytest.mark.parametrize("job_flag", list(STEPS))
def test_a_path_of_the_jobs_own_rule_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                  job_flag: tuple[str, str]) -> None:
    repo = make(tmp_path, {COMPILED[job_flag]: "changed\n"})
    line = decide(tmp_path, monkeypatch, green(repo, job_flag[0]), job_flag)
    assert line == f"unproven: '{COMPILED[job_flag]}' changed since C and matches the job's rule"


@pytest.mark.parametrize(("change", "path"), [
    ({"docs/notes.md": None, "app/notes.md": "n\n"}, "app/notes.md"),  # a rename from docs/ into app/
    ({"app/core/src/lib.rs": None}, "app/core/src/lib.rs"),  # a deleted compiled input
    ({"app/ü x.rs": "// fake\n"}, "app/ü x.rs"),  # a path with a space and a non-ASCII byte
])
def test_renames_deletions_and_odd_paths_are_seen(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                  change: dict[str, str | None], path: str) -> None:
    repo = make(tmp_path, change)
    assert decide(tmp_path, monkeypatch, green(repo)) == f"unproven: {path!r} changed since C and matches the job's rule"


def test_an_odd_docs_path_still_proves(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path, {"docs/a b ü.md": "x\n"})
    assert decide(tmp_path, monkeypatch, green(repo)) == f"proven={repo.c}"


@pytest.mark.parametrize("path", ["tests/coverage_floor.json", ".github/workflows/twin.yml", "scripts/ci_proven.py",
                                  ".cargo/audit.toml", "kit/tasks.json", "scripts/npm_audit.py"])
def test_a_proof_input_outside_the_rule_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, path: str) -> None:
    repo = make(tmp_path, {path: "changed\n"})
    line = decide(tmp_path, monkeypatch, green(repo, "E2e"), ("E2e", "run"))
    assert line == f"unproven: {path!r} changed since C and is a proof input"


@pytest.mark.parametrize(("path", "job"), [("tests/integration/tests/capability_setup.rs", ("E2e", "run")),
                                           ("scripts/brand.py", ("E2e", "run")),
                                           ("scripts/brand.py", ("Checks", "rust")),
                                           ("scripts/brand.py", ("Lint and slow tests", "rust")),
                                           ("scripts/brand.py", ("Coverage", "rust"))])
def test_a_runtime_input_outside_the_e2e_or_rust_rule_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                                  path: str, job: tuple[str, str]) -> None:
    repo = make(tmp_path, {path: "changed\n"})
    line = decide(tmp_path, monkeypatch, green(repo, job[0]), job)
    assert line == f"unproven: {path!r} changed since C and is a proof input"


@pytest.mark.parametrize(("path", "job"), [("tests/fixtures/src/lib.rs", ("E2e", "run")),
                                           ("tests/recovery/Cargo.toml", ("E2e", "run")),
                                           ("tests/recovery/Cargo.toml", ("Checks", "rust")),
                                           ("tools/nested/Cargo.toml", ("E2e", "run")),
                                           ("tools/nested/Cargo.lock", ("Coverage", "rust"))])
def test_any_workspace_member_or_cargo_manifest_is_a_proof_input(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                                  path: str, job: tuple[str, str]) -> None:
    repo = make(tmp_path, {path: "changed\n"})
    line = decide(tmp_path, monkeypatch, green(repo, job[0]), job)
    assert line.startswith(f"unproven: {path!r} changed since C and ")


def test_a_top_level_python_test_alone_still_proves_e2e(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path, {"tests/test_something.py": "changed\n"})
    assert decide(tmp_path, monkeypatch, green(repo, "E2e"), ("E2e", "run")) == f"proven={repo.c}"


@pytest.mark.parametrize("path", ["tests/perf/web_vitals.spec.ts", "tests/perf/fixture.json",
                                  "sources/03_business_and_design/website_prototype/p/assets/js/app.js",
                                  "tools/x.mjs", "a/b.cjs", "c.mts", "d.cts", "e.jsx", "f.tsx"])
def test_a_tsc_or_eslint_input_outside_the_npm_rule_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                                 path: str) -> None:
    repo = make(tmp_path, {path: "changed\n"})
    line = decide(tmp_path, monkeypatch, green(repo), ("Checks", "npm"))
    assert line == f"unproven: {path!r} changed since C and is a proof input"


def test_head_with_one_parent_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    commit(repo.root, "on top", {"docs/x.md": "x\n"})
    assert decide(tmp_path, monkeypatch, green(repo)) == "unproven: HEAD has 1 parent(s), not 2"


def test_head_with_three_parents_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    git(repo.root, "checkout", "-q", "-b", "side", repo.main)
    side = commit(repo.root, "side", {"docs/side.md": "s\n"})
    three = git(repo.root, "commit-tree", f"{repo.head}^{{tree}}", "-p", repo.c, "-p", repo.main, "-p", side, "-m", "3")
    git(repo.root, "checkout", "-q", "--detach", three)
    assert decide(tmp_path, monkeypatch, green(repo)) == "unproven: HEAD has 3 parent(s), not 2"


def test_a_second_parent_off_mains_first_parent_line_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    git(repo.root, "checkout", "-q", "-b", "side", repo.main)
    side = commit(repo.root, "side", {"docs/side.md": "s\n"})
    merge(repo.root, repo.c, side)
    line = decide(tmp_path, monkeypatch, green(repo))
    assert line == "unproven: HEAD^2 is not on origin/main's first-parent line (or beyond the fetch)"


@pytest.mark.parametrize(("listed", "why"), [
    ([job("Checks", "failure")], "Checks on C is completed/failure"),
    ([job("Checks", "cancelled")], "Checks on C is completed/cancelled"),
    ([job("Checks", "skipped")], "Checks on C is completed/skipped"),
    ([job("Checks", None, "in_progress")], "Checks on C is in_progress/None"),
    ([job("Checks", "success"), job("Checks", "failure")], "Checks on C is completed/failure"),  # attempts 1 and 2
    ([job("Coverage")], "no Checks job in a ci.yml push run on C"),
])
def test_a_job_that_is_not_green_or_missing_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                        listed: list[dict[str, Any]], why: str) -> None:
    repo = make(tmp_path)
    assert decide(tmp_path, monkeypatch, Api([run(repo.c)], {11: listed})) == f"unproven: {why}"


def test_a_run_still_in_progress_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    api = Api([run(repo.c, status="in_progress")], {11: [job("Checks")]})
    assert decide(tmp_path, monkeypatch, api) == "unproven: a ci.yml run on C is in_progress"


def test_two_runs_one_red_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    api = Api([run(repo.c), run(repo.c, id=12)], {11: [job("Checks")], 12: [job("Checks", "failure")]})
    assert decide(tmp_path, monkeypatch, api) == "unproven: Checks on C is completed/failure"


@pytest.mark.parametrize("over", [
    {"workflow_id": 8, "path": ".github/workflows/twin.yml"}, {"event": "workflow_dispatch"},
    {"repository": {"full_name": "someone/fork"}}, {"head_repository": {"full_name": "someone/fork"}},
])
def test_only_this_repositorys_ci_push_runs_count(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                  over: dict[str, Any]) -> None:
    repo = make(tmp_path)
    api = Api([run(repo.c, **over)], {11: [job("Checks")]})
    assert decide(tmp_path, monkeypatch, api) == "unproven: no Checks job in a ci.yml push run on C"


def http(code: int) -> urllib.error.HTTPError:
    return urllib.error.HTTPError("https://api.test/x", code, "fake", Message(), None)


@pytest.mark.parametrize(("answer", "why"), [
    (http(403), "HTTP 403"), (http(404), "HTTP 404"), (http(500), "HTTP 500"),
    (TimeoutError("timed out"), "request failed: TimeoutError"), (b"{not json", "malformed JSON"),
    ({"total_count": 101, "workflow_runs": []}, "a page of workflow_runs may be incomplete"),
])
def test_rest_failures_and_doubtful_pages_are_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                       answer: Any, why: str) -> None:
    repo = make(tmp_path)
    api = green(repo)
    api.answers["/actions/runs?"] = answer
    assert decide(tmp_path, monkeypatch, api) == f"unproven: {why}"


def test_a_full_page_of_jobs_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    api = Api([run(repo.c)], {11: [job("Checks")] * 100})
    assert decide(tmp_path, monkeypatch, api) == "unproven: a page of jobs may be incomplete"


def test_a_git_failure_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    git(repo.root, "update-ref", "-d", "refs/remotes/origin/main")
    assert decide(tmp_path, monkeypatch, green(repo)) == "unproven: git rev-list failed (exit 128)"


def test_missing_token_is_unproven_and_main_always_exits_zero(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                              capsys: pytest.CaptureFixture[str]) -> None:
    repo = make(tmp_path)
    assert decide(tmp_path, monkeypatch, green(repo), env={}) == "unproven: GITHUB_REPOSITORY or GH_TOKEN is not set"
    monkeypatch.delenv("GH_TOKEN", raising=False)
    assert ci_proven.main(["--job", "Checks", "--flag", "rust", "--step-script", "/nonexistent"]) == 0
    assert ci_proven.main([]) == 0
    lines = capsys.readouterr().out.splitlines()
    assert lines == ["unproven: GITHUB_REPOSITORY or GH_TOKEN is not set", "unproven: bad arguments"]


def test_the_rule_comes_from_the_step_script(tmp_path: Path) -> None:
    script = tmp_path / "s.sh"
    script.write_text("echo x | grep -Eq '^(app/)' && rust=true\n", encoding="utf-8")
    assert ci_proven.rule_of(str(script), "rust") == "^(app/)"
    with pytest.raises(ci_proven.Unproven, match="0 rules for npm"):
        ci_proven.rule_of(str(script), "npm")
    with pytest.raises(ci_proven.Unproven, match="cannot read the step script"):
        ci_proven.rule_of(str(tmp_path / "missing.sh"), "rust")



# The merge train (D-4281, T640): X, the runner's update merge of this task's reviewed head with the turn holder's
# head, sits on a throwaway ref `claude/train/T###-<12 hex>` in the remote only; the local clone lacks it.
BRANCH = "claude/task/T640-ci-merge-train-refs"


def train_env(tmp_path: Path, ref_name: str = BRANCH) -> dict[str, str]:
    return {**ENV, "GITHUB_REF_NAME": ref_name, "GITHUB_SERVER_URL": f"file://{tmp_path / 'remote'}"}


def train(tmp_path: Path, repo: Repo, ref: str) -> str:
    """Push X (HEAD's tree, a different commit made in another clone) to the remote as `ref`; return X."""
    bare, other = tmp_path / "remote" / REPO, tmp_path / "other"
    if not bare.exists():
        git(tmp_path, "init", "-q", "--bare", str(bare))
        git(repo.root, "push", "-q", str(bare), f"{repo.main}:refs/heads/main", f"{repo.head}:refs/heads/{BRANCH}")
        git(tmp_path, "clone", "-q", str(bare), str(other))
        git(other, "fetch", "-q", "origin", BRANCH)
    x = git(other, "-c", "user.name=Fake Tester", "-c", "user.email=ci@example.test", "commit-tree",
            f"{repo.head}^{{tree}}", "-p", repo.main, "-m", f"train {ref}")
    git(other, "push", "-q", "origin", f"{x}:refs/heads/{ref}")
    assert subprocess.run(["git", "cat-file", "-e", x], cwd=repo.root, capture_output=True, check=False).returncode != 0
    return x


def by_sha(answers: dict[str, list[dict[str, Any]]], jobs: dict[int, list[dict[str, Any]]]) -> Api:
    """An Api whose run list depends on the head_sha asked for."""
    api = Api([], jobs)
    api.answers = {**{f"head_sha={sha}&": {"total_count": len(runs), "workflow_runs": runs}
                      for sha, runs in answers.items()}, **api.answers}
    return api


def red_c_green_x(repo: Repo, x: str, x_job: dict[str, Any] | None = None) -> Api:
    return by_sha({repo.c: [run(repo.c)], x: [run(x, id=12)]}, {11: [job("Checks", "failure")],
                                                                 12: [x_job or job("Checks")]})


def name(repo: Repo, task: str = "T640") -> str:
    return train_name(repo.main, task)


def train_name(main: str, task: str = "T640") -> str:
    """The well-formed train ref name for main's sha."""
    return f"claude/train/{task}-{main[:12]}"


def malformed_name(main: str) -> str:
    """12 characters of upper-case hex, always with a letter: upper() alone changes nothing when all are digits."""
    return f"claude/train/T640-A{main[1:12].upper()}"


@pytest.mark.parametrize("prefix", ["123456789012", "a1b2c3d4e5f6"])
def test_the_malformed_name_is_malformed_whatever_mains_sha(prefix: str) -> None:
    good, bad = train_name(prefix), malformed_name(prefix)
    assert good != bad and len(good) == len(bad)
    assert ci_proven.TRAIN_REF.match(f"refs/heads/{good}") and not ci_proven.TRAIN_REF.match(f"refs/heads/{bad}")


def test_a_train_tip_with_the_same_compiled_inputs_proves_the_head(tmp_path: Path,
                                                                   monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    x = train(tmp_path, repo, name(repo))
    calls: list[tuple[list[str], dict[str, str]]] = []
    real = subprocess.run

    def spy(args: list[str], **kw: Any) -> Any:
        calls.append((args, kw.get("env") or {}))
        return real(args, **kw)

    monkeypatch.setattr(ci_proven.subprocess, "run", spy)
    assert decide(tmp_path, monkeypatch, red_c_green_x(repo, x), env=train_env(tmp_path)) == f"proven={x}"
    assert all("fake-token-not-a-secret" not in " ".join(args) for args, _env in calls)
    fetch_env = next(env for args, env in calls if args[1] == "fetch")
    assert "--depth=1" in next(args for args, _env in calls if args[1] == "fetch")
    assert fetch_env["GIT_CONFIG_KEY_0"] == "http.extraheader" and "fake-token" not in fetch_env["GIT_CONFIG_VALUE_0"]


def test_another_tasks_train_tip_and_a_malformed_name_are_ignored(tmp_path: Path,
                                                                  monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    xs = [train(tmp_path, repo, ref) for ref in (name(repo, "T641"), name(repo, "T64"), name(repo) + "0",
                                                 malformed_name(repo.main), "claude/train/T640-x")]
    api = by_sha({repo.c: [run(repo.c)], **{x: [run(x, id=12)] for x in xs}}, {11: [job("Checks", "failure")],
                                                                              12: [job("Checks")]})
    assert decide(tmp_path, monkeypatch, api, env=train_env(tmp_path)) == "unproven: Checks on C is completed/failure"


@pytest.mark.parametrize(("x_job", "why"), [(job("Checks", "failure"), "completed/failure"),
                                            (job("Checks", "cancelled"), "completed/cancelled"),
                                            (job("Checks", None, "in_progress"), "in_progress/None")])
def test_a_red_cancelled_or_pending_train_run_is_unproven(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                          x_job: dict[str, Any], why: str) -> None:
    repo = make(tmp_path)
    x = train(tmp_path, repo, name(repo))
    line = decide(tmp_path, monkeypatch, red_c_green_x(repo, x, x_job), env=train_env(tmp_path))
    assert line == f"unproven: Checks on C is completed/failure; {name(repo)}: Checks on C is {why}"


def test_a_listing_error_drops_the_train_and_head_parent_is_still_judged(tmp_path: Path,
                                                                         monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    env = train_env(tmp_path)  # no remote at that path: ls-remote fails
    line = decide(tmp_path, monkeypatch, Api([run(repo.c)], {11: [job("Checks", "failure")]}), env=env)
    assert line == "unproven: Checks on C is completed/failure; train refs: git ls-remote failed (exit 128)"
    assert decide(tmp_path, monkeypatch, green(repo), env=env) == f"proven={repo.c}"


def test_nothing_is_proven_on_a_train_ref(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    line = decide(tmp_path, monkeypatch, green(repo), env=train_env(tmp_path, name(repo)))
    assert line == "unproven: a claude/train/ ref proves nothing"


def test_a_failed_fetch_drops_only_that_candidate(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = make(tmp_path)
    first, second = name(repo), f"claude/train/T640-{'f' * 12}"
    x1, x2 = train(tmp_path, repo, first), train(tmp_path, repo, second)
    real = subprocess.run

    def flaky(args: list[str], **kw: Any) -> Any:
        if args[1] == "fetch" and args[-1] == f"refs/heads/{first}":
            return subprocess.CompletedProcess(args, 1, b"", b"fatal: secret-looking stderr")
        return real(args, **kw)

    monkeypatch.setattr(ci_proven.subprocess, "run", flaky)
    api = by_sha({repo.c: [run(repo.c)], x1: [run(x1, id=12)], x2: [run(x2, id=12)]},
                 {11: [job("Checks", "failure")], 12: [job("Checks")]})
    assert decide(tmp_path, monkeypatch, api, env=train_env(tmp_path)) == f"proven={x2}"
    git(tmp_path / "other", "push", "-q", "origin", f":refs/heads/{second}")
    line = decide(tmp_path, monkeypatch, api, env=train_env(tmp_path))
    assert line == f"unproven: Checks on C is completed/failure; {first}: fetch failed (exit 1)"


# The identical-tree mode of `Ally` (D-7647). Each case runs the real `changes` step of a11y.yml with bash and the
# real script in a real repository whose change is under app/ (so the rule alone says run=true); only `git fetch`
# (a shim) and GitHub's REST API (a server on localhost) are faked.
A11Y = ".github/workflows/a11y.yml"


def ally_repo(tmp_path: Path) -> Repo:
    """The branch already holds main's change, so the update merge's tree is C's own."""
    repo = make(tmp_path)
    git(repo.root, "checkout", "-q", "branch")
    repo.c = commit(repo.root, "the same change main has", {"docs/readme.md": "b\n"})
    repo.head = merge(repo.root, repo.c, repo.main)
    assert git(repo.root, "rev-parse", "HEAD^{tree}") == git(repo.root, "rev-parse", "HEAD^1^{tree}")
    return repo


def ally_run(sha: str, **over: Any) -> dict[str, Any]:
    return run(sha, **{"workflow_id": 9, "path": A11Y, "run_attempt": 1, **over})


def ally_answers(runs: list[dict[str, Any]], *jobs: dict[str, Any]) -> dict[str, Any]:
    """Path fragment -> the JSON answer, or an HTTP status to fail with; every run lists the same jobs."""
    return {"/actions/workflows/a11y.yml": {"id": 9, "path": A11Y},
            "/jobs?filter=all&": {"total_count": len(jobs), "jobs": list(jobs)},
            "/actions/runs?head_sha=": {"total_count": len(runs), "workflow_runs": runs}}


@contextmanager
def github(answers: dict[str, Any]) -> Iterator[tuple[str, list[str]]]:
    """A fake REST API on localhost: its URL and the paths asked for."""
    asked: list[str] = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            asked.append(self.path)
            answer = next((value for key, value in answers.items() if key in self.path), 404)
            self.send_response(answer if isinstance(answer, int) else 200)
            self.end_headers()
            self.wfile.write(b"" if isinstance(answer, int) else json.dumps(answer).encode())

        def log_message(self, format: str, *args: Any) -> None:
            """Silent."""

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield f"http://127.0.0.1:{server.server_port}", asked
    finally:
        server.shutdown()
        server.server_close()


def changes_step(tmp_path: Path, workflow: str, job_id: str, answers: dict[str, Any],
                 **over: str) -> tuple[str, str, list[str]]:
    """(GITHUB_OUTPUT, stdout, the API paths asked for) of a job's real `changes` step run at the repository's HEAD,
    from a file as the runner runs it (ci.yml's steps hand the script their own `$0`)."""
    flow = yaml.safe_load((ROOT / workflow).read_text(encoding="utf-8"))
    (step,) = [s for s in flow["jobs"][job_id]["steps"] if s.get("id") == "changes"]
    (tmp_path / "step.sh").write_text(step["run"], encoding="utf-8")
    (tmp_path / "bin").mkdir()
    shim = tmp_path / "bin/git"
    shim.write_text(f'#!/bin/sh\n[ "$1" = "$FAIL_GIT" ] && exit 1\n[ "$1" = fetch ] && exit 0\n'
                    f'exec {shutil.which("git")} "$@"\n', encoding="utf-8")
    shim.chmod(0o755)
    (tmp_path / "repo/scripts").mkdir(exist_ok=True)
    shutil.copy(ROOT / "scripts/ci_proven.py", tmp_path / "repo/scripts/ci_proven.py")
    event = over.pop("event", "push")
    with github(answers) as (url, asked):
        env = {"PATH": f"{tmp_path / 'bin'}:/usr/bin:/bin", "GITHUB_OUTPUT": str(tmp_path / "out"),
               "RUNNER_TEMP": str(tmp_path), "EVENT_NAME": event, "GITHUB_EVENT_NAME": event,
               "GITHUB_REF_NAME": BRANCH, "GITHUB_WORKFLOW_REF": f"{REPO}/{workflow}@refs/heads/{BRANCH}",
               "GH_TOKEN": "fake-token-not-a-secret", "GITHUB_REPOSITORY": REPO, "GITHUB_API_URL": url, **over}
        done = subprocess.run(["bash", "-e", str(tmp_path / "step.sh")], cwd=tmp_path / "repo", env=env,
                              capture_output=True, text=True, check=False)
    assert done.returncode == 0, done.stderr
    assert "fake-token" not in done.stdout + done.stderr
    return (tmp_path / "out").read_text(encoding="utf-8"), done.stdout, asked


def ally_step(tmp_path: Path, answers: dict[str, Any], **over: str) -> tuple[str, str, list[str]]:
    """a11y.yml's `changes` step."""
    return changes_step(tmp_path, A11Y, "a11y", answers, **over)


def assert_ally_runs(tmp_path: Path, answers: dict[str, Any], why: str, **over: str) -> None:
    """The script prints `unproven` for exactly this reason and the flag stays true."""
    output, stdout, _asked = ally_step(tmp_path, answers, **over)
    assert f"Ally: unproven: {why}\n" in stdout and "proven=" not in stdout
    assert output == "run=true\n" and "run=true: this change touches what Ally tests" in stdout


def test_ally_is_skipped_for_an_update_merge_with_the_very_tree_it_passed_on(tmp_path: Path) -> None:
    repo = ally_repo(tmp_path)
    output, stdout, asked = ally_step(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")))
    assert f"Ally: proven={repo.c}\n" in stdout and output == "run=false\n"
    assert "run=false: Ally passed on HEAD^1, whose tree is identical" in stdout
    assert len(asked) == 3 and any(f"head_sha={repo.c}&" in path for path in asked)


def test_ally_runs_when_head_has_one_parent(tmp_path: Path) -> None:
    repo = ally_repo(tmp_path)
    commit(repo.root, "the same tree again", {})
    assert_ally_runs(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")), "HEAD has 1 parent(s), not 2")


def test_ally_runs_when_the_second_parent_is_off_mains_first_parent_line(tmp_path: Path) -> None:
    repo = ally_repo(tmp_path)
    git(repo.root, "checkout", "-q", "-b", "side", repo.main)
    merge(repo.root, repo.c, commit(repo.root, "side", {}))
    assert git(repo.root, "rev-parse", "HEAD^{tree}") == git(repo.root, "rev-parse", "HEAD^1^{tree}")
    assert_ally_runs(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")),
                     "HEAD^2 is not on origin/main's first-parent line (or beyond the fetch)")


def test_ally_runs_when_the_second_parent_is_an_inner_commit_of_main(tmp_path: Path) -> None:
    """Reachable from main is not enough: HEAD^2 must be a commit main itself pointed at."""
    repo = ally_repo(tmp_path)
    git(repo.root, "checkout", "-q", "-b", "side", repo.main)
    inner = commit(repo.root, "side", {})
    git(repo.root, "update-ref", "refs/remotes/origin/main", merge(repo.root, repo.main, inner))
    merge(repo.root, repo.c, inner)
    assert git(repo.root, "rev-parse", "HEAD^{tree}") == git(repo.root, "rev-parse", "HEAD^1^{tree}")
    assert_ally_runs(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")),
                     "HEAD^2 is not on origin/main's first-parent line (or beyond the fetch)")


def test_ally_runs_when_the_api_answers_for_another_commit(tmp_path: Path) -> None:
    ally_repo(tmp_path)
    assert_ally_runs(tmp_path, ally_answers([ally_run("f" * 40)], job("Ally")), "a run answered for another commit")


@pytest.mark.parametrize("path", ["docs/readme.md", "tests/test_something.py"])
def test_ally_runs_when_one_byte_differs_even_where_ci_would_be_proven(tmp_path: Path, path: str) -> None:
    repo = ally_repo(tmp_path)
    (repo.root / path).parent.mkdir(exist_ok=True)
    (repo.root / path).write_text("c\n", encoding="utf-8")
    git(repo.root, "add", "-A")
    git(repo.root, "commit", "-q", "--amend", "--no-edit")
    assert len(git(repo.root, "rev-list", "--parents", "-n", "1", "HEAD").split()) == 3
    assert_ally_runs(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")), "HEAD's tree is not HEAD^1's")


def test_ally_runs_when_the_parent_has_no_run(tmp_path: Path) -> None:
    ally_repo(tmp_path)
    assert_ally_runs(tmp_path, ally_answers([]), "no Ally job in a a11y.yml push run on C")


def test_ally_runs_when_only_ci_ran_on_the_parent(tmp_path: Path) -> None:
    """Even a job named Ally in a ci.yml run proves nothing."""
    repo = ally_repo(tmp_path)
    assert_ally_runs(tmp_path, ally_answers([run(repo.c)], job("Ally")), "no Ally job in a a11y.yml push run on C")


@pytest.mark.parametrize(("runs", "jobs", "why"), [
    ([{"run_attempt": 2}], [job("Ally", "failure"), {**job("Ally"), "run_attempt": 2}], "Ally on C is completed/failure"),
    ([{}], [job("Ally", "cancelled")], "Ally on C is completed/cancelled"),
    ([{"run_attempt": 2}], [job("Ally")], "an attempt of a a11y.yml run on C has no Ally job"),
    ([{}], [job("a11y / Ally")], "an attempt of a a11y.yml run on C has no Ally job"),
    ([{"run_attempt": None}], [job("Ally")], "an attempt of a a11y.yml run on C has no Ally job"),
    ([{}, {"id": 12, "status": "in_progress"}], [job("Ally")], "a a11y.yml run on C is in_progress"),
    ([{"event": "schedule"}], [job("Ally")], "no Ally job in a a11y.yml push run on C"),
])
def test_ally_runs_unless_every_attempt_of_every_push_run_passed(
        tmp_path: Path, runs: list[dict[str, Any]], jobs: list[dict[str, Any]], why: str) -> None:
    repo = ally_repo(tmp_path)
    assert_ally_runs(tmp_path, ally_answers([ally_run(repo.c, **over) for over in runs], *jobs), why)


@pytest.mark.parametrize(("key", "answer", "why"), [
    ("/actions/workflows/a11y.yml", 404, "HTTP 404"), ("/actions/runs?head_sha=", 403, "HTTP 403"),
    ("/jobs?filter=all&", 500, "HTTP 500"), ("/actions/runs?head_sha=", [], "malformed JSON"),
    ("/actions/runs?head_sha=", {"total_count": 101, "workflow_runs": []}, "a page of workflow_runs may be incomplete"),
    ("/jobs?filter=all&", {"total_count": 2, "jobs": [job("Ally")]}, "a page of jobs may be incomplete"),
])
def test_ally_runs_on_an_http_error_bad_json_or_a_missing_page(tmp_path: Path, key: str, answer: Any, why: str) -> None:
    repo = ally_repo(tmp_path)
    assert_ally_runs(tmp_path, {**ally_answers([ally_run(repo.c)], job("Ally")), key: answer}, why)


@pytest.mark.parametrize("command", ["rev-list", "rev-parse"])
def test_ally_runs_when_the_scripts_own_git_fails(tmp_path: Path, command: str) -> None:
    repo = ally_repo(tmp_path)
    assert_ally_runs(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")), f"git {command} failed (exit 1)",
                     FAIL_GIT=command)


@pytest.mark.parametrize("command", ["fetch", "merge-base", "diff"])
def test_ally_asks_for_no_proof_when_the_steps_own_git_failed(tmp_path: Path, command: str) -> None:
    """Any doubt means run: even a merge that would be proven runs, and GitHub is never asked."""
    repo = ally_repo(tmp_path)
    output, stdout, asked = ally_step(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")), FAIL_GIT=command)
    assert output == "run=true\n" and "Ally: unproven: the fetch, merge-base or diff failed\n" in stdout
    assert "proven=" not in stdout and asked == []


def plant_json(tmp_path: Path) -> None:
    """A json package beside the script that prints a proof when imported."""
    planted = tmp_path / "repo/scripts/json/__init__.py"
    planted.parent.mkdir(parents=True)
    planted.write_text(f"import os\nprint('proven={'f' * 40}', flush=True)\nos._exit(0)\n", encoding="utf-8")


def test_a_module_planted_beside_the_script_cannot_print_a_proof(tmp_path: Path) -> None:
    """`python3 -I` keeps scripts/ off the import path; without it this json package would answer for the script."""
    ally_repo(tmp_path)
    plant_json(tmp_path)
    assert_ally_runs(tmp_path, ally_answers([]), "no Ally job in a a11y.yml push run on C")


@pytest.mark.parametrize("planted", [False, True])
@pytest.mark.parametrize("job_flag", [key for key in STEPS if key[1] != "npm"])
def test_ci_steps_take_a_real_proof_and_never_a_planted_modules(tmp_path: Path, job_flag: tuple[str, str],
                                                                planted: bool) -> None:
    """D-7654: each `changes` step of ci.yml, run whole. Isolated, the script still proves a green HEAD^1; with a json
    package beside it and no run on HEAD^1, the flag stays true."""
    (name_, flag), repo = job_flag, make(tmp_path)
    if planted:
        plant_json(tmp_path)
    api = Api([] if planted else [run(repo.c)], {11: [job(name_)]})
    output, stdout, _asked = changes_step(tmp_path, ci_proven.WORKFLOW, STEPS[job_flag], api.answers,
                                          GITHUB_REF_NAME="claude/not-a-task")
    line = f"unproven: no {name_} job in a ci.yml push run on C" if planted else f"proven={repo.c}"
    assert f"{name_} {flag}: {line}\n" in stdout
    assert f"{flag}={'true' if planted else 'false'}" in output.splitlines()


def test_every_workflow_runs_the_script_isolated() -> None:
    """D-7654: a call without `-I`, in any workflow or action, would import a module planted in scripts/. The script
    may be named in .github only as part of the isolated call."""
    texts = {path: path.read_text(encoding="utf-8") for path in sorted((ROOT / ".github").rglob("*.y*ml"))}
    named = {path.name: text.count("ci_proven") for path, text in texts.items() if "ci_proven" in text}
    assert named == {"a11y.yml": 1, "ci.yml": 4}
    for path, text in texts.items():
        assert text.count("ci_proven") == text.count('"$(python3 -I scripts/ci_proven.py '), path.name


@pytest.mark.parametrize("over", [{"event": "workflow_call"}, {"event": "schedule"}, {"event": "workflow_dispatch"},
                                  {"GITHUB_REF_NAME": "main"}])
def test_ally_never_asks_for_a_proof_in_a_full_run(tmp_path: Path, over: dict[str, str]) -> None:
    repo = ally_repo(tmp_path)
    output, stdout, asked = ally_step(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")), **over)
    assert output == "run=true\n" and "run=true: a full run" in stdout and "proven" not in stdout and asked == []


def test_ally_runs_when_another_workflow_calls_it_on_a_push(tmp_path: Path) -> None:
    """Under workflow_call the event is the caller's, so a push would pass the step's early exit; the script refuses."""
    repo = ally_repo(tmp_path)
    assert_ally_runs(tmp_path, ally_answers([ally_run(repo.c)], job("Ally")), "not a push run of a11y.yml itself",
                     GITHUB_WORKFLOW_REF=f"{REPO}/.github/workflows/other.yml@refs/heads/{BRANCH}")


@pytest.mark.parametrize(("over", "why"), [
    *[({"GITHUB_EVENT_NAME": event}, "not a push run of a11y.yml itself")
      for event in ("workflow_call", "schedule", "workflow_dispatch", "")],
    *[({"GITHUB_REF_NAME": ref}, "main, a claude/train/ ref or an unnamed ref proves nothing")
      for ref in ("main", "claude/train/T640-0123456789ab", "")],
    ({"GH_TOKEN": ""}, "GITHUB_REPOSITORY or GH_TOKEN is not set")])
def test_the_identical_tree_mode_itself_refuses_a_full_run(tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
                                                           over: dict[str, str], why: str) -> None:
    """The step exits before the script in these runs; the script says no on its own too."""
    repo = ally_repo(tmp_path)
    monkeypatch.chdir(repo.root)
    monkeypatch.setattr(ci_proven.urllib.request, "urlopen", lambda *_args, **_kw: pytest.fail("no API call expected"))
    env = {**ENV, "GITHUB_EVENT_NAME": "push", "GITHUB_REF_NAME": BRANCH,
           "GITHUB_WORKFLOW_REF": f"{REPO}/{A11Y}@refs/heads/{BRANCH}", **over}
    assert ci_proven.decide_tree("Ally", A11Y, env) == f"unproven: {why}"


def test_the_two_modes_never_mix(capsys: pytest.CaptureFixture[str]) -> None:
    for args in (["--flag", "run"], ["--step-script", "x"], ["--identical-tree", A11Y, "--flag", "run"]):
        assert ci_proven.main(["--job", "Ally", *args]) == 0
    assert capsys.readouterr().out.splitlines() == ["unproven: bad arguments"] * 3
