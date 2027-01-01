"""Tests for scripts/check_code_docs.py (the real repository plus planted gaps, D-473)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "scripts"))

import check_code_docs as ccd  # noqa: E402

GOOD_DOC = "\n\n".join(f"{h}\n\ntext" for h in ccd.HEADINGS) + "\n"


def fake_repo(tmp_path: Path) -> Path:
    (tmp_path / "docs/spec").mkdir(parents=True)
    (tmp_path / "docs/spec/fees.md").write_text("- **FEE-001** Fee tiers.\n- **FEE-039** Ongoing.\n", encoding="utf-8")
    (tmp_path / "docs/architecture.md").write_text("| `app/payments` | fees |\n", encoding="utf-8")
    crate = tmp_path / "app/payments"
    (crate / "src").mkdir(parents=True)
    (crate / "Cargo.toml").write_text("[package]\n", encoding="utf-8")
    (crate / "CLAUDE.md").write_text(GOOD_DOC, encoding="utf-8")
    (crate / "src/lib.rs").write_text("//! Fees (FEE-001, FEE-039).\npub fn x() {}\n", encoding="utf-8")
    return tmp_path


def test_real_repository_passes() -> None:
    assert ccd.run(REPO_ROOT) == []


def test_good_fake_repo_passes(tmp_path: Path) -> None:
    assert ccd.run(fake_repo(tmp_path)) == []


def test_missing_crate_doc_fails(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "app/payments/CLAUDE.md").unlink()
    assert any("CLAUDE.md: missing" in p for p in ccd.run(root))


def test_headings_out_of_order_fail(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "app/payments/CLAUDE.md").write_text("## Never break\n\n## Purpose\n", encoding="utf-8")
    assert any("headings must be" in p for p in ccd.run(root))


def test_long_crate_doc_fails(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "app/payments/CLAUDE.md").write_text(GOOD_DOC + "x\n" * 130, encoding="utf-8")
    assert any("limit 120" in p for p in ccd.run(root))


def test_crate_not_in_architecture_fails(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "docs/architecture.md").write_text("nothing\n", encoding="utf-8")
    assert any("not named in docs/architecture.md" in p for p in ccd.run(root))


def test_module_named_the_way_architecture_names_it_passes(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "docs/architecture.md").write_text("| `payments` | fees |\n", encoding="utf-8")
    assert ccd.run(root) == []
    (root / "docs/architecture.md").write_text("app/\n  payments/   fees\n", encoding="utf-8")
    assert ccd.run(root) == []


def test_rust_file_without_module_comment_fails(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "app/payments/src/tiers.rs").write_text("pub fn y() {}\n", encoding="utf-8")
    assert any("tiers.rs: must start with a //!" in p for p in ccd.run(root))


def test_migration_without_comment_fails(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "migrations").mkdir()
    (root / "migrations/0001_x.sql").write_text("CREATE TABLE t ();\n", encoding="utf-8")
    assert any("0001_x.sql" in p for p in ccd.run(root))


def test_unknown_requirement_id_fails(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "app/payments/src/lib.rs").write_text("//! Fees (FEE-999).\n", encoding="utf-8")
    assert any("FEE-999" in p for p in ccd.run(root))


def test_test_design_and_decision_ids_are_not_requirements(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    plant(root, "src/tests/fees.rs", "//! TD-FEE-01 and D-473 (FEE-001).\n")
    assert ccd.run(root) == []


def test_finished_task_must_name_its_requirements(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "kit").mkdir()
    task = {"id": "T058", "type": "build", "owns": ["app/payments/src/lib.rs"], "requirements": ["FEE-001", "FEE-043"]}
    (root / "kit/tasks.json").write_text(json.dumps({"tasks": [task]}), encoding="utf-8")
    assert ccd.run(root) == ["T058: FEE-043 is named in none of its owned files"]


def test_unfinished_task_is_not_traced_yet(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    (root / "kit").mkdir()
    task = {"id": "T059", "type": "build", "owns": ["app/payments/src/stripe.rs"], "requirements": ["FEE-001"]}
    (root / "kit/tasks.json").write_text(json.dumps({"tasks": [task]}), encoding="utf-8")
    assert ccd.run(root) == []


def test_a_requirement_named_in_an_owned_files_folder_is_traced(tmp_path: Path) -> None:
    """D-7627: rule code a task puts in the folder of a full file counts as its own."""
    root = fake_repo(tmp_path)
    (root / "kit").mkdir()
    (root / "app/payments/src/big").mkdir()
    (root / "app/payments/src/big.rs").write_text("//! A full file.\n", encoding="utf-8")
    task = {"id": "T059", "type": "build", "owns": ["app/payments/src/big.rs", "app/payments/src/big/"],
            "requirements": ["FEE-001"]}
    (root / "kit/tasks.json").write_text(json.dumps({"tasks": [task]}), encoding="utf-8")
    assert any("FEE-001 is named in none" in p for p in ccd.check_trace(root))
    (root / "app/payments/src/big/part.rs").write_text("//! The rest (FEE-001).\n", encoding="utf-8")
    assert ccd.check_trace(root) == []


def test_main_reports_problems(tmp_path: Path, capsys) -> None:  # type: ignore[no-untyped-def]
    root = fake_repo(tmp_path)
    (root / "app/payments/CLAUDE.md").unlink()
    assert ccd.main(["--root", str(root)]) == 1
    assert "1 problem(s)" in capsys.readouterr().out


def test_root_claude_md_line_limit(tmp_path: Path) -> None:
    """BUILD_BRIEF.md:491: CLAUDE.md stays under 200 lines (D-479)."""
    import check_code_docs as cd

    (tmp_path / "CLAUDE.md").write_text("x\n" * 200, encoding="utf-8")
    assert cd.check_root_claude_md(tmp_path) == []
    (tmp_path / "CLAUDE.md").write_text("x\n" * 201, encoding="utf-8")
    assert cd.check_root_claude_md(tmp_path) == ["CLAUDE.md: 201 lines, limit 200"]


def plant(root: Path, name: str, text: str) -> Path:
    path = root / "app/payments" / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


@pytest.mark.parametrize(
    ("name", "text", "said"),
    [
        ("src/a.rs", "//! Books the fee.\n// See D-1234.\n", "src/a.rs:2: a build code (D-1234)"),
        ("src/a.rs", "//! Books the fee (L-2629).\n", "src/a.rs:1: a build code (L-2629)"),
        ("src/a.rs", "//! Books the fee.\nfn x() {} // until T132 lands\n", "src/a.rs:2: a build code (T132)"),
        ("src/a.rs", "//! Books the fee.\n/* one\n   T1004's */\n", "src/a.rs:3: a build code (T1004)"),
        ("src/a.rs", '//! Links.\nconst U: &str = r#"//"#; // D-0042\n', "src/a.rs:2: a build code (D-0042)"),
        ("src/a.rs", "//! Books the fee, as Hermes asked.\n", "an AI tool or model name (Hermes)"),
        ("src/a.rs", "//! Books the fee.\n/// ChatGPT wrote this list.\n", "an AI tool or model name (ChatGPT)"),
        ("src/a.rs", "//! Books the fee with Claude.\n", "the AI provider's name (Claude)"),
        ("src/a.rs", "//! Rings " + "Ca" + "sey's phone.\n", "src/a.rs:1: the owner's name"),
        ("templates/a.html", "<p>Pay</p>\n{# T224: the fee #}\n", "templates/a.html:2: a build code (T224)"),
        ("static/a.ts", "// D-1479: posts the form\n", "static/a.ts:1: a build code (D-1479)"),
        ("static/a.css", "/* T101 */\n", "static/a.css:1: a build code (T101)"),
    ],
)
def test_a_comment_with_a_build_code_or_a_name_fails(tmp_path: Path, name: str, text: str, said: str) -> None:
    root = fake_repo(tmp_path)
    plant(root, name, text)
    problems = ccd.run(root)
    assert len(problems) == 1 and said in problems[0]


def test_clean_comments_code_and_test_files_pass(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    clean = """//! Works out the fee from the size of the job.
//!
//! An R-61 class, a C-39 class, 0900T1130 and TD-FEE-01 are not build codes.
//! Requirements: FEE-001, FEE-039.
const LINK: &str = "https://example.com/D-1234"; // a web address is not a comment
const RAW: &str = r#"// T132 "quoted" "#;
const QUOTE: char = '"'; // the owner sees this
fn life<'a>(x: &'a str) -> &'a str { x }
"""
    plant(root, "src/fee.rs", clean)
    plant(root, "src/tests/fee.rs", "//! Proves D-1234 and L-2629 (T132).\n")
    plant(root, "templates/a.html", "{# The fee, before anyone agrees to it. #}\n<p>Llama al 555-0100</p>\n")
    assert ccd.run(root) == []


def test_the_ai_provider_is_named_only_where_the_product_uses_it(tmp_path: Path) -> None:
    root = fake_repo(tmp_path)
    called = root / "app/ai/src/lib.rs"
    called.parent.mkdir(parents=True)
    called.write_text("//! Calls the Claude Messages API.\n", encoding="utf-8")
    assert ccd.check_comments(root) == []
    called.write_text("//! Written with Claude Code.\n", encoding="utf-8")
    assert ["an AI tool or model name" in p for p in ccd.check_comments(root)] == [True]
