"""T902, D-6053/D-6061/D-6101: merge wait, real workflow shell, fake data only."""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github/workflows/backup-runner.yml"


def gate():
    """Read the actual gate rather than duplicate its script."""
    return yaml.safe_load(WORKFLOW.read_text())["jobs"]["gate"]


def wait_script():
    """Select the actual wait step."""
    return next(step["run"] for step in gate()["steps"] if step.get("id") == "wait")


@pytest.mark.parametrize(("conclusion", "state", "merged", "mergeable", "expected"), [
    ("success", "open", "false", "dirty", "run"),
    ("success", "open", "false", "behind", "run"),
    *[("success", "open", "false", value, "wait") for value in
      ("unknown", "blocked", "clean", "unstable", "", "null", "DIRTY", "unexpected")],
    ("success", "closed", "false", "unknown", "run"),
    ("success", "open", "true", "unknown", "run"),
    ("cancelled", "open", "false", "dirty", "skip"),
    ("failure", "open", "false", "clean", "run"),
])
def test_decision_cli(conclusion, state, merged, mergeable, expected):
    """The public pure decision and CLI agree for every specified vector."""
    from runner.merge_wait import decision

    args = (conclusion, state, merged, mergeable)
    assert decision(*args) == expected
    result = subprocess.run([sys.executable, "-m", "runner.merge_wait", *args], cwd=ROOT,
                            capture_output=True, text=True, timeout=5, check=False)
    assert result.returncode == 0 and result.stdout.strip() == expected


def test_cli_wrong_arity():
    """An unreadable invocation cannot emit run."""
    assert (ROOT / "runner/merge_wait.py").is_file()
    result = subprocess.run([sys.executable, "-m", "runner.merge_wait", "success", "open", "false"],
                            cwd=ROOT, capture_output=True, text=True, timeout=5, check=False)
    assert result.returncode != 0 and not result.stdout.strip()


STUB = '''import json, os, sys
from pathlib import Path
name = Path(sys.argv[0]).name
log = Path(os.environ['FAKE_LOG'])
previous = [json.loads(line) for line in log.read_text().splitlines()]
args = sys.argv[1:]
with log.open('a') as f:
    f.write(json.dumps([name, *args]) + '\\n')
if name == 'sleep':
    sys.exit(0)
if name == 'python3':
    mode = os.environ['FAKE_HELPER']
    if mode == 'fail': sys.exit(1)
    if mode == 'run-fail': print('run'); sys.exit(1)
    if mode == 'maybe': print('maybe'); sys.exit(0)
    os.execv(os.environ['REAL_PYTHON'], [os.environ['REAL_PYTHON'], *args])
if name != 'gh' or len(args) < 2 or args[0] != 'api': sys.exit(91)
endpoint = args[1]
kind = 'list' if '/pulls?' in endpoint else 'detail'
count = sum(row[0] == 'gh' and (('/pulls?' in row[2]) == (kind == 'list')) for row in previous)
values = json.loads(os.environ['FAKE_' + kind.upper()])
value = values[min(count, len(values)-1)]
if value == 'ERROR': sys.exit(1)
# gh --jq emits scalar text. Simulate old list filter too, so parity cases can pass on main.
if kind == 'list' and 'merged_at' in ' '.join(args):
    print('open' if value == '7' else 'null')
else: print(value)
'''


def shell(tmp_path, listing=("7",), detail=("open false dirty",), helper="real", conclusion="success", branch="claude/task/T902"):
    """Run the production bash with recorded, deterministic fake gh/helper/sleep commands."""
    log, output = tmp_path / "calls", tmp_path / "output"
    log.touch(); output.touch()
    for name in ("gh", "sleep", "python3"):
        stub = tmp_path / name
        stub.write_text(f"#!{sys.executable}\n" + STUB)
        stub.chmod(0o755)
    env = {**os.environ, "PATH": f"{tmp_path}:{os.defpath}", "FAKE_LOG": str(log),
           "FAKE_LIST": json.dumps(listing), "FAKE_DETAIL": json.dumps(detail), "FAKE_HELPER": helper,
           "REAL_PYTHON": sys.executable, "CONCLUSION": conclusion, "BRANCH": branch,
           "GITHUB_REPOSITORY": "fake/project", "GITHUB_REPOSITORY_OWNER": "fake", "GITHUB_OUTPUT": str(output)}
    result = subprocess.run(["bash", "-c", wait_script()], cwd=ROOT, env=env, capture_output=True,
                            text=True, timeout=30, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout, output.read_text(), [json.loads(line) for line in log.read_text().splitlines()]


def count(calls, name):
    """Count recorded calls by executable."""
    return sum(row[0] == name for row in calls)


@pytest.mark.parametrize("state", ["dirty", "behind"])
def test_shell_dirty_or_behind_runs_now(tmp_path, state):
    """A blocked auto-merge must not wait a quarter hour."""
    _, _, calls = shell(tmp_path, detail=(f"open false {state}",))
    assert count(calls, "sleep") == 0 and count(calls, "gh") == 2
    assert calls[1][2] == "repos/fake/project/pulls/7"
    assert count(calls, "python3") == 1


@pytest.mark.parametrize(("listing", "detail", "helper", "gh_calls"), [
    (("ERROR",), ("open false dirty",), "real", 60),
    (("7",), ("ERROR",), "real", 120),
    (("7",), ("open false dirty",), "fail", 120),
    (("7",), ("open false dirty",), "run-fail", 120),
    (("7",), ("open false dirty",), "maybe", 120),
    (("7",), ("open false",), "real", 120),
    (("7",), ("open false unknown",), "real", 120),
    (("garbage",), ("open false dirty",), "real", 60),
])
def test_shell_waits_until_cap(tmp_path, listing, detail, helper, gh_calls):
    """Failures, missing fields and unknown state cannot turn into immediate runs."""
    stdout, written, calls = shell(tmp_path, listing, detail, helper)
    assert count(calls, "gh") == gh_calls and count(calls, "sleep") == 60
    assert all(row == ["sleep", "15"] for row in calls if row[0] == "sleep")
    assert "run anyway" in stdout and not written


@pytest.mark.parametrize(("listing", "detail", "gh_calls"), [(("ERROR", "7"), ("open false dirty",), 3),
                                                           (("7",), ("ERROR", "open false behind"), 4)])
def test_shell_recovers_after_one_error(tmp_path, listing, detail, gh_calls):
    """Retry after a failed list or detail call, then act on a known dirty or behind result."""
    stdout, _, calls = shell(tmp_path, listing=listing, detail=detail)
    assert count(calls, "sleep") == 1 and count(calls, "gh") == gh_calls
    assert "run now" in stdout


def test_shell_no_pr_runs_now(tmp_path):
    """Successful empty list is distinct from API failure (unchanged)."""
    _, written, calls = shell(tmp_path, listing=("none",))
    assert count(calls, "gh") == 1 and count(calls, "sleep") == count(calls, "python3") == 0
    assert not written


@pytest.mark.parametrize(("conclusion", "expected"), [("cancelled", "run=false\n"), ("failure", "")])
def test_shell_early_exits(tmp_path, conclusion, expected):
    """Unchanged early exits never need the helper or gh."""
    _, written, calls = shell(tmp_path, conclusion=conclusion)
    assert written == expected and calls == []


def test_shell_branch_is_data(tmp_path):
    """Shell syntax in a branch name must remain a single literal API argument."""
    marker = tmp_path / "injected"
    branch = f"claude/task/$(touch {marker}); echo bad"
    _, _, calls = shell(tmp_path, listing=("none",), branch=branch)
    assert not marker.exists()
    assert calls[0][2] == f"repos/fake/project/pulls?head=fake:{branch}&state=all&per_page=1"


def test_workflow_wiring_and_permissions():
    """D-6053: trusted helper, detail endpoint, unchanged cap and least privilege."""
    script = wait_script()
    assert "python3 -m runner.merge_wait" in script
    assert "pulls/${number}" in script or "pulls/$number" in script
    assert "seq 1 60" in script and "sleep 15" in script
    assert gate()["permissions"] == {"contents": "read", "pull-requests": "read", "actions": "write"}
    header = "\n".join(WORKFLOW.read_text().splitlines()[:12]).lower()
    assert "behind" in header and "conflict" in header
