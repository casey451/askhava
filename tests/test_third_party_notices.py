"""Tests for scripts/third_party_notices.py (SEC-021): offline and without cargo. The comparison with
the real packages runs in the `Checks` job, which has them."""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import third_party_notices as notices  # noqa: E402

APACHE = "Apache License\nVersion 2.0\n   terms\nEND OF TERMS AND CONDITIONS\n"


def package(tmp_path: Path, name: str, files: dict[str, str], license_name: str = "MIT") -> dict:
    folder = tmp_path / name
    for path, text in {"Cargo.toml": "", **files}.items():
        (folder / path).parent.mkdir(parents=True, exist_ok=True)
        (folder / path).write_text(text, encoding="utf-8")
    return {"name": name, "version": "1.0.0", "license": license_name, "repository": None,
            "manifest_path": str(folder / "Cargo.toml")}


def test_every_package_on_the_page_is_in_the_lock_and_every_text_number_exists() -> None:
    page = (ROOT / notices.PAGE).read_text(encoding="utf-8")
    lock = set(re.findall(r'^name = "([^"]+)"\nversion = "([^"]+)"', (ROOT / "Cargo.lock").read_text(encoding="utf-8"), re.M))
    rows = re.findall(r"^\| ([\w-]+) \| (\d\S*) \| [^|]+ \| <\S+> \| ([^|]+) \|$", page, re.M)
    assert len(rows) > 200 and {(name, version) for name, version, _ in rows} <= lock
    named = {int(n) for _, _, texts in rows for n in re.findall(r"\d+", texts)}
    assert named == set(range(1, len(re.findall(r"^### Text \d+$", page, re.M)) + 1))


def test_one_text_shared_by_two_packages_is_printed_once(tmp_path: Path) -> None:
    page = notices.render([package(tmp_path, "one", {"LICENSE-MIT": "Copyright (c) Ada Example\n\nMIT terms\n"}),
                           package(tmp_path, "two", {"LICENSE": "Copyright (c)  Ada Example\r\nMIT terms"})])
    assert page.count("### Text ") == 1 and "From: one 1.0.0, two 1.0.0" in page


def test_an_apache_copy_with_its_own_copyright_line_stays_separate() -> None:
    blank, filled = APACHE + "   Copyright [yyyy] [name of copyright owner]\n", APACHE + "   Copyright 2020 Ada Example\n"
    assert notices.same_text_key(APACHE) == notices.same_text_key(blank) != notices.same_text_key(filled)


def test_nested_texts_count_code_and_gpl_files_do_not_and_an_address_is_rewritten(tmp_path: Path) -> None:
    made = package(tmp_path, "one", {"vendor/COPYING": "by Ada <ada@example.org>\n", "src/license.rs": "code",
                                     "LICENSE-GPLv2": "refused"})
    assert notices.license_texts(Path(made["manifest_path"]).parent) == ["by Ada <ada at example.org>"]


def test_a_package_without_a_text_says_so(tmp_path: Path) -> None:
    page = notices.render([package(tmp_path, "one", {})])
    assert "| one | 1.0.0 | MIT | <https://crates.io/crates/one> | None in package |" in page


def test_check_fails_on_a_stale_page(tmp_path: Path, monkeypatch, capsys) -> None:
    monkeypatch.setattr(notices, "ROOT", tmp_path)
    monkeypatch.setattr(notices, "shipped", lambda: [package(tmp_path, "one", {"LICENSE": "MIT terms"})])
    assert notices.main(["--check"]) == 1 and notices.main(["--write"]) == 0 == notices.main(["--check"])
    (tmp_path / notices.PAGE).write_text("edited", encoding="utf-8")
    assert notices.main(["--check"]) == 1 and "does not match" in capsys.readouterr().out
