"""The old brand ("Ask Hava") stays out of the docs already switched to Laftly.

Each file in CLEAN holds no "Ask Hava", no askhava.com and no "Hava" on its own. The list only grows:
a file joins it when the switch plan (docs/reviews/old-brand-switch-plan.md) cleans it. The rest of
the repository is counted, not guarded, by tests/docs/old_brand_inventory.py until the build queue is
drained; then the switch plan turns this into a repo-wide guard. The planted cases check the
scanner on a temporary tree. Fake data only.

Run: python3 -m pytest tests/docs/test_old_brand.py -q -p no:cacheprovider
"""

from __future__ import annotations

import importlib.util
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = Path(__file__).resolve().parent / "old_brand_inventory.py"

# docs/archive/CC_START.md is not listed: it keeps the routine's real name, "Ask Hava build runner", until step 4.
CLEAN = [
    "README.md",
    "docs/archive/PHONE_SETUP.md",
    "docs/risk-register.md",
    "docs/compliance/README.md",
    "docs/compliance/isms-scope.md",
    "docs/compliance/owner-actions.md",
    "docs/compliance/asset-data-vendor-inventory.md",
]

PROSE = {"prose Ask Hava", "prose Hava alone", "domain askhava.com"}


def load_script() -> ModuleType:
    spec = importlib.util.spec_from_file_location("old_brand_inventory", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_brand_inventory"] = module
    spec.loader.exec_module(module)
    return module


inv = load_script()


@pytest.mark.parametrize("path", CLEAN)
def test_clean_file_has_no_old_brand(path: str) -> None:
    counts = inv.count_text((REPO_ROOT / path).read_text(encoding="utf-8"))
    found = {k: v for k, v in counts.items() if k in PROSE}
    assert not found, f"{path} names the old brand again: {found}; say Laftly (app/core/data/brand.json)"


@pytest.mark.parametrize(
    ("line", "form"),
    [
        ("Welcome to Ask Hava today.", "prose Ask Hava"),
        ("ask-hava-build", "external name"),
        ("ask-hava-demo", "name ask-hava-*"),
        ("AskHava", "prose Ask Hava"),
        ("Hava says hello", "prose Hava alone"),
        ("visit askhava.com/help", "domain askhava.com"),
        ("ASKHAVA_DATABASE_URL=x", "env var ASKHAVA_*"),
        ("use askhava_core::api;", "identifier askhava_<name>"),
        ("cargo test -p askhava-server", "crate askhava-<name>"),
        ("SET askhava.actor = 'x'", "setting askhava.<name>"),
        ("X-Askhava-Signature: x", "header X-Askhava-*"),
        ("repo casey451/askhava", "external name"),
        ("repo example/askhava", "other askhava"),
        ("the \"Ask Hava build runner\" routine", "external name"),
        ("the repository `askhava`", "external name"),
        ("add **askhava** here", "external name"),
        ("the old askhava project", "external name"),
        ("fn ask_hava_greets()", "name ask_hava_*"),
        ("const P: &str = \"ASKHAVA_\";", "env var ASKHAVA_*"),
        ("let p = \"askhava_\";", "identifier askhava_<name>"),
        ("x_askhava_message_key", "embedded askhava"),
        ("libaskhava_core.so", "embedded askhava"),
        ("https://askhava.test/q", "fake domain askhava.test/.example"),
        ("mail@askhava.example", "fake domain askhava.test/.example"),
        ("HAVA ONLY", "prose Hava alone"),
    ],
)
def test_each_form_is_counted_once(line: str, form: str) -> None:
    counts = inv.count_text(line)
    assert counts == {form: 1}, counts


@pytest.mark.parametrize(
    "line",
    ["Lake Havasu City", "Havasu Home Quotes", "Laftly", "laftly.com", "havana", "We'll ask Havasu businesses", "ASK HAVASU"],
)
def test_lookalikes_are_not_counted(line: str) -> None:
    assert not inv.count_text(line)


def test_areas_sort_files_by_what_happens_to_them() -> None:
    assert inv.area_of("docs/decisions.md") == "history (stays as written)"
    assert inv.area_of("docs/handoff/2026-12-15.md") == "history (stays as written)"
    assert inv.area_of("kit/prompts/T001.md") == "generated prompts (regenerate)"
    assert inv.area_of("sources/x.md") == "sources (protected, stays)"
    assert inv.area_of("migrations/0001_x.sql") == "migrations (renamed in place)"
    assert inv.area_of("scripts/old_brand_rename.py") == "keeps it on purpose"
    assert inv.area_of("tests/test_old_brand_rename.py") == "keeps it on purpose"
    assert "migrations (renamed in place)" not in inv.KEPT, "no database of record before T127 (D-7316)"
    assert inv.area_of("app/core/data/brand.json") == "keeps it on purpose"
    assert inv.area_of("app/core/src/lib.rs") == "app code"
    assert inv.area_of("tests/e2e/x.ts") == "tests"
    assert inv.area_of("README.md") == "docs"
    assert inv.area_of("docs/spec/fees.md") == "docs"


def test_every_form_but_external_names_and_hava_alone_is_renamed() -> None:
    care = {name for name, _p, tag in inv.FORMS if tag == "needs care"}
    assert care == {"external name", "prose Hava alone"}
    assert {tag for _n, _p, tag in inv.FORMS} == {"rename", "needs care"}


def _planted_repo(tmp_path: Path) -> Path:
    (tmp_path / "docs").mkdir()
    (tmp_path / "migrations").mkdir()
    (tmp_path / "migrations" / "0001_x.sql").write_text("-- Laftly\n", encoding="utf-8")
    (tmp_path / "docs" / "guide.md").write_text("Ask Hava and askhava.com\n", encoding="utf-8")
    (tmp_path / "docs" / "decisions.md").write_text("Ask Hava\n", encoding="utf-8")
    (tmp_path / "README.md").write_text("Laftly in Lake Havasu City\n", encoding="utf-8")
    for args in (["init", "-q"], ["add", "-A"]):
        subprocess.run(["git", *args], cwd=tmp_path, check=True, capture_output=True)
    return tmp_path


def test_scan_and_report_on_a_planted_tree(tmp_path: Path) -> None:
    root = _planted_repo(tmp_path)
    per_file = inv.scan(root)
    assert set(per_file) == {"docs/guide.md", "docs/decisions.md"}
    report = inv.render(per_file, "abc123")
    assert "`docs/guide.md`" in report
    assert "`docs/decisions.md`" not in report, "history is counted but not listed"
    assert "Ask Hava and" not in report, "the report never quotes a matched line"


def test_check_reports_growth_and_only_growth(tmp_path: Path) -> None:
    root = _planted_repo(tmp_path)
    base = tmp_path / "base.json"
    assert inv.main(["--root", str(root), "--write-baseline", str(base)]) == 0
    assert inv.main(["--root", str(root), "--check", str(base)]) == 0
    (root / "docs" / "guide.md").write_text("Ask Hava, Ask Hava\n", encoding="utf-8")
    assert inv.main(["--root", str(root), "--check", str(base)]) == 1
    (root / "docs" / "guide.md").write_text("Laftly\n", encoding="utf-8")
    assert inv.main(["--root", str(root), "--check", str(base)]) == 0


def test_zero_fails_on_a_rename_form_outside_the_kept_areas(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = _planted_repo(tmp_path)
    assert inv.main(["--root", str(root), "--zero"]) == 1, "docs/guide.md still says the old name"
    (root / "docs" / "guide.md").write_text("Laftly, see casey451/askhava; Hava stays\n", encoding="utf-8")
    assert inv.main(["--root", str(root), "--zero"]) == 0, "history, external names and Hava alone are not counted"
    (root / "migrations" / "0001_x.sql").write_text("CREATE ROLE askhava_app;\n", encoding="utf-8")
    assert inv.main(["--root", str(root), "--zero"]) == 1, "migrations are renamed in place"
    out = capsys.readouterr().out
    assert "left: migrations (renamed in place): identifier askhava_<name> 1" in out

