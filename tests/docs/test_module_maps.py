"""Keep the crate file maps in sync with the Rust sources they describe.

These maps let a new maintainer find the right implementation without reading a whole crate.
Run: python3 -m pytest tests/docs/test_module_maps.py -q
"""

from __future__ import annotations

import re
from collections import Counter
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[2]
ENTRY = re.compile(r"^\s*[-*+]\s+`([^`]+\.rs)`(.*)$")
DESCRIPTION = re.compile(r"\s*:\s*\S")


def problems(page: str, sources: set[str]) -> list[str]:
    """Require every non-test source, permit actual test entries, and reject stale or duplicate entries."""
    listed: Counter[str] = Counter()
    malformed = []
    for line in page.splitlines():
        if match := ENTRY.match(line):
            path, description = match.groups()
            listed[path] += 1
            if not DESCRIPTION.match(description):
                malformed.append(f"missing description: {path}")
    product = {
        path for path in sources
        if "tests" not in PurePosixPath(path).parts and PurePosixPath(path).name != "tests.rs"
    }
    return (
        [f"missing source: {path}" for path in sorted(product - listed.keys())]
        + [f"nonexistent source: {path}" for path in sorted(listed.keys() - sources)]
        + [f"duplicate source: {path}" for path, count in sorted(listed.items()) if count > 1]
        + malformed
    )


def test_all_crate_maps_cover_their_source_files() -> None:
    crates = sorted(p.parent for p in (ROOT / "app").glob("*/Cargo.toml"))
    assert crates, "no application crates found"
    errors = []
    for crate in crates:
        page = crate / "MAP.md"
        if not page.is_file():
            errors.append(f"{crate.name}: missing MAP.md")
            continue
        paths = [crate / "build.rs"]
        for folder in ("src", "tests", "examples", "benches"):
            paths.extend((crate / folder).rglob("*.rs"))
        sources = {p.relative_to(crate).as_posix() for p in paths if p.is_file()}
        errors.extend(f"{crate.name}/MAP.md: {error}" for error in problems(page.read_text(encoding="utf-8"), sources))
    assert not errors, "\n".join(errors)


def test_missing_stale_and_duplicate_entries_fail() -> None:
    page = "- `src/a.rs`: A.\n- `src/a.rs`: Repeat.\n- `src/gone.rs`: Gone.\n"
    assert problems(page, {"src/a.rs", "src/b.rs", "src/tests/mod.rs", "src/tests.rs"}) == [
        "missing source: src/b.rs",
        "nonexistent source: src/gone.rs",
        "duplicate source: src/a.rs",
    ]


def test_existing_optional_test_and_non_rust_entries_are_allowed() -> None:
    page = "- `src/a.rs`: A.\n- `src/tests/mod.rs`: Tests.\n- `static/page.ts`: Page.\n"
    assert problems(page, {"src/a.rs", "src/tests/mod.rs", "src/tests/extra.rs"}) == []


def test_build_script_root_test_and_malformed_entries_are_checked() -> None:
    page = (
        "- `src/a.rs`: A.\n- `src/a.rs`: \n- `build.rs`: Build.\n- `build.rs`: Again.\n"
        "- `tests/missing.rs`: Missing.\n- `tests/actual.rs`: Actual.\n"
    )
    assert problems(page, {"src/a.rs", "build.rs", "tests/actual.rs"}) == [
        "nonexistent source: tests/missing.rs",
        "duplicate source: build.rs",
        "duplicate source: src/a.rs",
        "missing description: src/a.rs",
    ]
    assert problems("- `src/a.rs`: A.\n", {"src/a.rs", "build.rs"}) == ["missing source: build.rs"]
