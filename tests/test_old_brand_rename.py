"""scripts/old_brand_rename.py switches the old name to Laftly, and only where D-7316 says.

Each rename form and casing on one line, the lookalikes and external names left alone, and the
modes (dry run, --apply, --check, --spec-ids, --paths) on a planted git tree in tmp_path: kept
areas and rename-record lines untouched, CRLF and binary files kept, apply idempotent. Fake data only.

Run: python3 -m pytest tests/test_old_brand_rename.py -q -p no:cacheprovider
"""

from __future__ import annotations

import importlib.util
import subprocess
import sys
from collections import Counter
from pathlib import Path
from types import ModuleType

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "old_brand_rename.py"


def load_script() -> ModuleType:
    spec = importlib.util.spec_from_file_location("old_brand_rename", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_brand_rename"] = module
    spec.loader.exec_module(module)
    return module


ren = load_script()


def line_of(text: str, keep_prose: bool = False) -> tuple[str, Counter[str]]:
    found: Counter[str] = Counter()
    return ren.rewrite_line(text, keep_prose, found), found


@pytest.mark.parametrize(
    ("old", "new", "form"),
    [
        ("use askhava_core::api;", "use laftly_core::api;", "identifier askhava_<name>"),
        ("GRANT x TO askhava_app;", "GRANT x TO laftly_app;", "identifier askhava_<name>"),
        ("ALTER ROLE askhava_migrator", "ALTER ROLE laftly_migrator", "identifier askhava_<name>"),
        ("ASKHAVA_DATABASE_URL=x", "LAFTLY_DATABASE_URL=x", "env var ASKHAVA_*"),
        ("cargo test -p askhava-server", "cargo test -p laftly-server", "crate askhava-<name>"),
        ("COPY x /srv/askhava/static", "COPY x /srv/laftly/static", "path /srv/askhava"),
        ("SET askhava.actor = 'x'", "SET laftly.actor = 'x'", "setting askhava.<name>"),
        ("X-Askhava-Message-Key: k", "X-Laftly-Message-Key: k", "header X-Askhava-*"),
        ("x-askhava-signature", "x-laftly-signature", "header X-Askhava-*"),
        ("__Host-askhava-session=1", "__Host-laftly-session=1", "cookie __Host-askhava-*"),
        ("https://askhava.test/q", "https://laftly.test/q", "fake domain askhava.test/.example"),
        ("mail@askhava.example", "mail@laftly.example", "fake domain askhava.test/.example"),
        ("visit askhava.com/help", "visit laftly.com/help", "domain askhava.com"),
        ("jobs@notify.askhava.com", "jobs@notify.laftly.com", "domain askhava.com"),
        ("fn ask_hava_greets()", "fn laftly_greets()", "name ask_hava / ask-hava"),
        ("id ask-hava-demo", "id laftly-demo", "name ask_hava / ask-hava"),
        ("ASK_HAVA_FLAG", "LAFTLY_FLAG", "name ask_hava / ask-hava"),
        ("Welcome to Ask Hava today.", "Welcome to Laftly today.", "prose Ask Hava"),
        ("Ask Hava LLC", "Laftly LLC", "prose Ask Hava"),
        ("Ask Hava for Business", "Laftly for Business", "prose Ask Hava"),
        ("ASK HAVA", "LAFTLY", "prose Ask Hava"),
        ("ask hava", "laftly", "prose Ask Hava"),
        ("Ask Hava's page", "Laftly's page", "prose Ask Hava"),
        ("useradd --shell x askhava", "useradd --shell x laftly", "other askhava"),
        ("ASKHAVA* JOB", "LAFTLY* JOB", "other askhava"),
        ("class AskHava", "class Laftly", "other askhava"),
        ("Askhava says", "Laftly says", "other askhava"),
        ("x_askhava_message_key", "x_laftly_message_key", "other askhava"),
        ("libaskhava_core.so", "liblaftly_core.so", "other askhava"),
    ],
)
def test_each_form_and_casing_is_rewritten(old: str, new: str, form: str) -> None:
    got, found = line_of(old)
    assert got == new
    assert found == {form: 1}, found


def test_a_line_holding_several_forms_rewrites_each_once() -> None:
    got, found = line_of("let k = env(\"ASKHAVA_KEY\"); askhava_core::run(\"Ask Hava\", askhava.com)")
    assert got == "let k = env(\"LAFTLY_KEY\"); laftly_core::run(\"Laftly\", laftly.com)"
    assert sum(found.values()) == 4


@pytest.mark.parametrize(
    "line",
    ["Lake Havasu City", "Havasu Home Quotes", "Havasupai", "We'll ask Havasu businesses", "ASK HAVASU",
     "askhavasu", "ask_havasu", "Laftly", "laftly.com", "havana", "Hava says hello", "HAVA ONLY"],
)
def test_lookalikes_and_hava_alone_are_never_rewritten(line: str) -> None:
    got, found = line_of(line)
    assert got == line
    assert not found


@pytest.mark.parametrize(
    "line",
    ["git clone https://github.com/casey451/askhava.git", "the routine \"Ask Hava build runner\"",
     "environment `ask-hava-build`", "the repository `askhava`", "add **askhava** to the app",
     "from the old askhava project",
     "Source: `sources/03_business_and_design/Ask_Hava_Prototype_Revision_Notes_for_ChatGPT.md:45`.",
     "f1  sources/03_business_and_design/website_prototype/ask-hava-clearwater-modern-prototype/es/404.html",
     "invite listings (`Ask_Hava_Quotes_Brand_and_Copy_Brief.md`)"],
)
def test_external_names_are_kept(line: str) -> None:
    got, found = line_of(line)
    assert got == line
    assert found == {ren.EXTERNAL_FORM: 1}


def test_the_prompt_template_is_renamed_and_the_prompts_made_from_it_are_not() -> None:
    assert ren.inv.area_of("kit/prompts/TEMPLATE.md") not in ren.inv.KEPT
    assert ren.inv.area_of("kit/prompts/T001.md") in ren.inv.KEPT
    assert ren.inv.area_of("docs/claude-diagnostics/README.md") in ren.inv.KEPT  # checksummed evidence


def test_record_lines_keep_prose_but_not_identifiers() -> None:
    got, found = line_of("Laftly (formerly Ask Hava) reads ASKHAVA_KEY", keep_prose=True)
    assert got == "Laftly (formerly Ask Hava) reads LAFTLY_KEY"
    assert found == {ren.RECORD_FORM: 1, "env var ASKHAVA_*": 1}


def test_record_lines_keep_the_old_domain_only_beside_the_old_prose_name() -> None:
    line = "Laftly replaces \"Ask Hava\" and askhava.com"
    assert line_of(line, keep_prose=True)[0] == line
    assert line_of("Laftly mail comes from askhava.com", keep_prose=True)[0] == "Laftly mail comes from laftly.com"


def test_the_task_list_keeps_the_old_name_on_record_lines_and_other_kit_files_do_not() -> None:
    line = "Laftly replaces Ask Hava; read ASKHAVA_KEY"
    assert ren.rewrite_text(line, True)[0] == "Laftly replaces Ask Hava; read LAFTLY_KEY"
    assert ren.rewrite_text(line, False)[0] == "Laftly replaces Laftly; read LAFTLY_KEY"


@pytest.mark.parametrize(("old", "new"), [("askhava", "laftly"), ("ASKHAVA", "LAFTLY"), ("AskHava", "Laftly"),
                                          ("Askhava", "Laftly"), ("Ask Hava", "Laftly"), ("ask_hava", "laftly")])
def test_new_name_takes_the_old_case(old: str, new: str) -> None:
    assert ren.new_name(old) == new


PLANTED = {
    "app/core/src/lib.rs": "use askhava_core::x; // Laftly, formerly Ask Hava\n",
    "app/core/src/crlf.rs": "const A: &str = \"ASKHAVA_A\";\r\nlet b = \"Ask Hava\";\r\n",
    "docs/guide.md": "Ask Hava helps.\nLaftly was renamed from Ask Hava; set ASKHAVA_KEY.\nAsk Havasu folks.\n",
    "docs/spec/fees.md": "# Fees\n\n- **FEE-001** Ask Hava charges\n  a fee at askhava.com.\n- **FEE-002** Laftly only.\n"
                         "- **FEE-003** Hava alone stays.\n",
    "migrations/0001_x.sql": "CREATE ROLE askhava_app;\n",
    "docs/decisions.md": "- **D-1** Ask Hava, askhava_core.\n",
    "docs/handoff/2026-01-01.md": "Ask Hava\n",
    "sources/01_spec/x.md": "Ask Hava, askhava.com\n",
    "kit/prompts/T001.md": "askhava_core\n",
    "app/core/data/brand.json": "{\"old\": \"Ask Hava\"}\n",
    "app/askhava-old/notes.txt": "plain\n",
    "README.md": "Laftly; repo casey451/askhava, routine \"Ask Hava build runner\".\n",
}
KEPT_FILES = ["docs/decisions.md", "docs/handoff/2026-01-01.md", "sources/01_spec/x.md", "kit/prompts/T001.md",
              "app/core/data/brand.json", "README.md", "app/askhava-old/notes.txt"]


def planted_repo(tmp_path: Path) -> Path:
    for rel, text in PLANTED.items():
        (tmp_path / rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / rel).write_bytes(text.encode("utf-8"))
    (tmp_path / "app/core/logo.bin").write_bytes(b"askhava\0\xff")
    (tmp_path / "app/core/latin1.txt").write_bytes("askhava caf\xe9".encode("latin-1"))
    for args in (["init", "-q"], ["add", "-A"]):
        subprocess.run(["git", *args], cwd=tmp_path, check=True, capture_output=True)
    return tmp_path


def snapshot(root: Path) -> dict[str, bytes]:
    return {p.relative_to(root).as_posix(): p.read_bytes() for p in root.rglob("*")
            if p.is_file() and ".git" not in p.parts}


def test_dry_run_and_check_change_no_file(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = planted_repo(tmp_path)
    before = snapshot(root)
    assert ren.main(["--root", str(root)]) == 0
    assert ren.main(["--root", str(root), "--check"]) == 1
    assert snapshot(root) == before
    out = capsys.readouterr().out
    assert "Ask Hava helps" not in out, "the output never quotes a matched line"
    assert "  history (stays as written): 2" in out
    assert "  app/askhava-old/notes.txt" in out, "a path holding the old name is listed"
    assert "  prose Hava alone (reported only): 1" in out
    assert f"  {ren.RECORD_FORM}: 1" in out


def test_apply_rewrites_only_outside_the_kept_areas(tmp_path: Path) -> None:
    root = planted_repo(tmp_path)
    before = snapshot(root)
    assert ren.main(["--root", str(root), "--apply"]) == 0
    after = snapshot(root)
    for rel in [*KEPT_FILES, "app/core/logo.bin", "app/core/latin1.txt"]:
        assert after[rel] == before[rel], rel
    assert (root / "app/askhava-old").is_dir(), "paths are reported, never renamed"
    assert after["app/core/src/lib.rs"] == b"use laftly_core::x; // Laftly, formerly Laftly\n"
    assert after["app/core/src/crlf.rs"] == b"const A: &str = \"LAFTLY_A\";\r\nlet b = \"Laftly\";\r\n"
    assert after["docs/guide.md"] == (b"Laftly helps.\nLaftly was renamed from Ask Hava; set LAFTLY_KEY.\n"
                                      b"Ask Havasu folks.\n")
    assert after["migrations/0001_x.sql"] == b"CREATE ROLE laftly_app;\n"
    assert b"Hava alone stays" in after["docs/spec/fees.md"]


def test_apply_is_idempotent(tmp_path: Path) -> None:
    root = planted_repo(tmp_path)
    assert ren.main(["--root", str(root), "--apply"]) == 0
    once = snapshot(root)
    assert ren.main(["--root", str(root), "--check"]) == 0
    assert ren.main(["--root", str(root), "--apply"]) == 0
    assert snapshot(root) == once


def test_spec_ids_name_the_changed_requirements(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = planted_repo(tmp_path)
    before = snapshot(root)
    assert ren.main(["--root", str(root), "--spec-ids"]) == 0
    assert capsys.readouterr().out.split() == ["FEE-001"], "a continuation line counts for the ID above it"
    assert snapshot(root) == before
    assert ren.main(["--root", str(root), "--spec-ids", "--paths", "app"]) == 0
    assert capsys.readouterr().out.strip() == "no spec requirement changes"


def test_paths_limit_the_run(tmp_path: Path) -> None:
    root = planted_repo(tmp_path)
    before = snapshot(root)
    assert ren.main(["--root", str(root), "--apply", "--paths", "migrations"]) == 0
    after = snapshot(root)
    assert after["migrations/0001_x.sql"] == b"CREATE ROLE laftly_app;\n"
    assert {k for k in after if after[k] != before[k]} == {"migrations/0001_x.sql"}
    assert ren.main(["--root", str(root), "--check", "--paths", "migrations"]) == 0
    assert ren.main(["--root", str(root), "--check", "--paths", "docs"]) == 1


def test_a_path_matching_no_file_exits_2(tmp_path: Path) -> None:
    root = planted_repo(tmp_path)
    assert ren.main(["--root", str(root), "--check", "--paths", "no/such"]) == 2
    assert ren.main(["--root", str(root), "--check", "--paths", "migrations", "no/such"]) == 2


def test_paths_cannot_reach_a_kept_area(tmp_path: Path) -> None:
    root = planted_repo(tmp_path)
    before = snapshot(root)
    assert ren.main(["--root", str(root), "--apply", "--paths", "sources", "docs/decisions.md"]) == 0
    assert snapshot(root) == before


def test_sources_stay_kept_even_if_the_area_table_misses_them() -> None:
    assert ren.is_kept("sources/x.md", "docs")
    assert not ren.is_kept("docs/x.md", "docs")
    assert ren.is_kept("docs/x.md", "history (stays as written)")


def test_not_a_git_tree_exits_2(tmp_path: Path) -> None:
    assert ren.main(["--root", str(tmp_path / "missing")]) == 2
    assert ren.main(["--root", str(tmp_path)]) == 2
