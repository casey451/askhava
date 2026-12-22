"""The notify workflow sends each outbox message once (D-7593).

A reused outbox id already has a file of that name in `outbox/sent/`. The plain `git mv` failed on it after
the comment had been posted, so the file stayed in `outbox/` and every later run posted it again. The step's
own Python runs here in a real git repository with a stand-in `gh` that keeps issues in a JSON file.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent
NOTE = "---\nid: T1-plan-gap\ntitle: T1: plan gap\nkind: blocked\n---\n{body}\n"

FAKE_GH = """#!{python}
import json, os, sys
store = os.environ["FAKE_ISSUES"]
issues = json.load(open(store))
kind, verb, *rest = sys.argv[1:]
opt = lambda name: rest[rest.index(name) + 1]
if (kind, verb) == ("issue", "list"):
    print(json.dumps(issues))
elif (kind, verb) == ("issue", "create"):
    n = len(issues) + 1
    issues.append({{"number": n, "state": "OPEN", "body": open(opt("--body-file")).read(), "comments": []}})
    print(f"https://github.com/o/r/issues/{{n}}")
else:
    issue = next(i for i in issues if str(i["number"]) == rest[0])
    if verb == "view":
        print(json.dumps(issue))
    elif verb == "reopen":
        issue["state"] = "OPEN"
    elif verb == "comment":
        issue["comments"].append({{"body": open(opt("--body-file")).read()}})
    else:
        sys.exit(f"unexpected gh call {{sys.argv[1:]}}")
json.dump(issues, open(store, "w"))
"""


def _send_script() -> str:
    doc = yaml.safe_load((ROOT / ".github" / "workflows" / "notify.yml").read_text(encoding="utf-8"))
    steps = doc["jobs"]["notify"]["steps"]
    return str(next(s["run"] for s in steps if s.get("name") == "Send outbox messages"))


class World:
    """A kit-state checkout and the fake issue tracker."""

    def __init__(self, tmp: Path) -> None:
        self.repo, self.store = tmp / "repo", tmp / "issues.json"
        self.repo.mkdir()
        self.store.write_text("[]", encoding="utf-8")
        bin_dir = tmp / "bin"
        bin_dir.mkdir()
        gh = bin_dir / "gh"
        gh.write_text(FAKE_GH.format(python=sys.executable), encoding="utf-8")
        gh.chmod(0o755)
        self.env = {
            **os.environ,
            "PATH": f"{bin_dir}:{os.environ['PATH']}",
            "GH_REPO": "o/r",
            "OWNER": "owner",
            "RUNNER_TEMP": str(tmp),
            "FAKE_ISSUES": str(self.store),
        }
        self.git("init", "-q")

    def git(self, *args: str) -> None:
        ident = ["-c", "user.name=t", "-c", "user.email=t@example.com"]
        subprocess.run(["git", *ident, *args], cwd=self.repo, check=True, capture_output=True)

    def write(self, body: str) -> None:
        (self.repo / "outbox").mkdir(exist_ok=True)
        (self.repo / "outbox" / "T1-plan-gap.md").write_text(NOTE.format(body=body), encoding="utf-8")
        self.git("add", "-A")
        self.git("commit", "-qm", "note", "--allow-empty")

    def notify(self) -> None:
        done = subprocess.run(["bash", "-e", "-c", _send_script()], cwd=self.repo, env=self.env, capture_output=True, text=True, check=False)
        assert done.returncode == 0, done.stdout + done.stderr

    def issues(self) -> list[dict[str, Any]]:
        return list(json.loads(self.store.read_text(encoding="utf-8")))

    def edit_issue(self, **change: Any) -> None:
        issues = self.issues()
        issues[0].update(change)
        self.store.write_text(json.dumps(issues), encoding="utf-8")

    def waiting(self) -> list[Path]:
        return list((self.repo / "outbox").glob("*.md"))


@pytest.fixture
def world(tmp_path: Path) -> World:
    return World(tmp_path)


def test_a_reused_id_is_posted_once_and_leaves_the_outbox(world: World) -> None:
    world.write("first")
    world.notify()
    world.git("commit", "-qm", "sent")
    world.write("second")
    world.notify()
    assert world.waiting() == []
    assert "second" in (world.repo / "outbox" / "sent" / "T1-plan-gap.md").read_text(encoding="utf-8")
    world.notify()
    (issue,) = world.issues()
    assert len(issue["comments"]) == 1 and "second" in issue["comments"][0]["body"]


def test_a_message_the_issue_already_ends_with_is_filed_and_not_repeated(world: World) -> None:
    world.write("same")
    world.notify()
    world.git("commit", "-qm", "sent")
    world.write("same")
    world.notify()
    assert world.issues()[0]["comments"] == [] and world.waiting() == []


def test_the_same_message_is_posted_again_after_a_reply_or_a_close(world: World) -> None:
    world.write("same")
    world.notify()
    world.edit_issue(comments=[{"body": "done"}])
    world.write("same")
    world.notify()
    assert len(world.issues()[0]["comments"]) == 2
    world.edit_issue(state="CLOSED")
    world.write("same")
    world.notify()
    (issue,) = world.issues()
    assert issue["state"] == "OPEN" and len(issue["comments"]) == 3
