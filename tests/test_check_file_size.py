"""Tests for scripts/check_file_size.py (no code file grows without limit, D-7613)."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "scripts"))

import check_file_size as cs  # noqa: E402


def repo(tmp_path: Path, files: dict[str, int]) -> Path:
    for name, lines in files.items():
        path = tmp_path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("x\n" * lines, encoding="utf-8")
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    subprocess.run(["git", "-C", str(tmp_path), "add", "-A"], check=True)
    return tmp_path


def test_real_repository_passes_and_every_listed_file_is_checked() -> None:
    sizes = cs.lengths(REPO_ROOT)
    assert cs.problems(sizes, cs.CEILINGS) == []
    assert len(sizes) > 500 and set(cs.CEILINGS) <= set(sizes)


def test_a_new_file_may_reach_the_limit_and_not_pass_it(tmp_path: Path) -> None:
    root = repo(tmp_path, {"app/x/src/ok.rs": cs.LIMIT, "app/x/src/long.rs": cs.LIMIT + 1})
    found = cs.problems(cs.lengths(root), {})
    assert len(found) == 1 and found[0].startswith("app/x/src/long.rs: 801 lines, over its limit of 800")


def test_a_listed_file_may_reach_its_ceiling_and_not_pass_it() -> None:
    assert cs.problems({"a.rs": 950}, {"a.rs": 950}) == []
    assert "951 lines, over its limit of 950" in cs.problems({"a.rs": 951}, {"a.rs": 950})[0]


def test_a_split_or_deleted_file_must_leave_the_list() -> None:
    assert "now 800 lines, so remove its entry" in cs.problems({"a.rs": 800}, {"a.rs": 950})[0]
    assert "gone, so remove its entry" in cs.problems({}, {"a.rs": 950})[0]


@pytest.mark.parametrize(("lines", "top"), [(830, 850), (831, 900), (4317, 4350), (850, 900)])
def test_a_ceiling_leaves_at_least_twenty_lines(lines: int, top: int) -> None:
    assert cs.ceiling_for(lines) == top


def test_tests_docs_and_generated_scripts_are_left_out(tmp_path: Path) -> None:
    left_out = ["app/x/tests/a.rs", "app/x/src/tests/a.rs", "app/x/src/tests.rs", "tests/test_a.py", "docs/a.py",
                "app/x/static/a.js", "runner/test_a.py"]
    kept = ["app/x/src/deep/a.rs", "app/x/static/a.ts", "runner/a.py", "stand_ins/a.py", "scripts/a.py", "dev/a.py"]
    root = repo(tmp_path, dict.fromkeys(left_out + kept, 1))
    assert cs.checked_files(root) == sorted(kept)


def test_summary_counts_oversized_files_independently_of_exceptions(tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch) -> None:
    root = repo(tmp_path, {"app/x/src/a.rs": 801, "app/x/src/b.rs": 900, "app/x/src/c.rs": 800})
    monkeypatch.setattr(cs, "CEILINGS", {"app/x/src/a.rs": 850})
    assert cs.main(["--root", str(root)]) == 1
    assert "3 files checked, 2 over 800 lines, 1 error" in capsys.readouterr().out
