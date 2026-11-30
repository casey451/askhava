"""D-6129 (T914): a merged pull request's gate run hands its cycle to a dispatched run on main, so the cache saves.

The tick step's own `run:` text runs under `bash -e` (as Actions runs it) with a fake `gh` on PATH that logs
each call; the schedule path is checked to dispatch exactly as before (D-518, D-620).
"""

from __future__ import annotations

import subprocess
from pathlib import Path
from typing import Any

import yaml

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "backup-runner.yml"
REPO = "example-owner/example-repo"


def _tick() -> dict[str, Any]:
    steps = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))["jobs"]["gate"]["steps"]
    return next(s for s in steps if s.get("id") == "tick")


def _run(tmp_path: Path, event: str, gh_exit: int = 0, **env: str) -> tuple[list[str], str, int]:
    """Runs the tick step; returns gh's calls (one line each), what it wrote to GITHUB_OUTPUT and its exit."""
    bin_dir, calls, output = tmp_path / "bin", tmp_path / "calls.log", tmp_path / "output"
    bin_dir.mkdir()
    gh = bin_dir / "gh"
    gh.write_text(f'#!/usr/bin/env bash\necho "$*" >> "{calls}"\nexit {gh_exit}\n', encoding="utf-8")
    gh.chmod(0o755)
    output.write_text("", encoding="utf-8")
    full = {"PATH": f"{bin_dir}:/usr/bin:/bin", "GITHUB_EVENT_NAME": event, "GITHUB_REPOSITORY": REPO,
            "GITHUB_OUTPUT": str(output), "LANE": "1", "LANES": "1", "FREE": "-", **env}
    done = subprocess.run(["bash", "-e", "-c", _tick()["run"]], env=full, capture_output=True, text=True, check=False)
    lines = calls.read_text(encoding="utf-8").splitlines() if calls.exists() else []
    return lines, output.read_text(encoding="utf-8"), done.returncode


def test_a_merged_pull_request_dispatches_one_run_on_main_for_its_lane(tmp_path: Path) -> None:
    calls, output, code = _run(tmp_path, "pull_request", LANE="2", LANES="2", FREE="1 2")
    assert calls == [f"workflow run backup-runner.yml --ref main --repo {REPO} -f lane=2"]
    assert output == "run=false\n" and code == 0


def test_a_failed_hand_over_dispatches_once_and_keeps_the_cycle_here(tmp_path: Path) -> None:
    calls, output, code = _run(tmp_path, "pull_request", gh_exit=1, LANE="2", LANES="2", FREE="1 2")
    assert calls == [f"workflow run backup-runner.yml --ref main --repo {REPO} -f lane=2"]
    assert output == "" and code == 0


def test_a_schedule_with_one_lane_dispatches_as_before(tmp_path: Path) -> None:
    calls, output, code = _run(tmp_path, "schedule", LANE="1")
    assert calls == [f"workflow run backup-runner.yml --ref main --repo {REPO}"]
    assert output == "run=false\n" and code == 0


def test_a_schedule_with_two_free_lanes_dispatches_one_run_each(tmp_path: Path) -> None:
    calls, output, code = _run(tmp_path, "schedule", LANE="1", LANES="2", FREE="1 2")
    assert calls == [f"workflow run backup-runner.yml --ref main --repo {REPO} -f lane={n}" for n in ("1", "2")]
    assert output == "run=false\n" and code == 0


def test_the_tick_step_admits_schedule_and_pull_request_only() -> None:
    step = _tick()
    assert step["name"].startswith("Hourly tick")
    assert step["if"] == ("(github.event_name == 'schedule' || github.event_name == 'pull_request')"
                          " && steps.check.outputs.run == 'true'")
    assert step["env"]["LANE"] == "${{ steps.lane.outputs.lane || '1' }}"
    for event in ("workflow_dispatch", "workflow_run", "push"):
        assert f"'{event}'" not in step["if"]
