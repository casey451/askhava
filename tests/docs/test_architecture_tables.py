"""The architecture's list of tables is the list in migrations/ (docs/architecture/03-tables.md).

A reader checks the data model there first, so a table that is missing or was never built fails here,
as does one filed under the wrong module. Section 3's "Calls" column is compared with kit/layers.json
the same way.

Run: python3 -m pytest tests/docs/test_architecture_tables.py -q -p no:cacheprovider
"""

from __future__ import annotations

import json
import re
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PAGE = "docs/architecture/03-tables.md"
COMMENT = re.compile(r"--[^\n]*|/\*.*?\*/", re.S)
CHANGE = re.compile(
    r"\b(create|drop)\s+(?:unlogged\s+)?table\s+(?:if\s+(?:not\s+)?exists\s+)?([^;(]+)"
    r"|\balter\s+table\s+(?:if\s+exists\s+)?(?:only\s+)?([\w.]+)\s+(rename\s+to|set\s+schema)\b",
    re.I,
)
EVERY_LOWER = "the `api` of every module in layers 0–7"


def built_tables(migrations: list[str]) -> set[str]:
    """Every table left after the migrations run in order. A rename or a move between schemas is refused:
    there is none yet, and this reader would list the old name."""
    tables: set[str] = set()
    for sql in migrations:
        for match in CHANGE.finditer(COMMENT.sub("", sql)):
            assert not match.group(4), f"teach this test about: {match.group(0)}"
            names = {re.split(r"\s", name.strip())[0].lower() for name in match.group(2).split(",")}
            tables = tables | names if match.group(1).lower() == "create" else tables - names
    return tables


def problems(page: str, tables: set[str]) -> list[str]:
    """What is wrong with the page: a table missing, never built, listed twice, or under another module."""
    listed: list[str] = []
    found: list[str] = []
    module = ""
    for line in page.splitlines():
        if heading := re.fullmatch(r"## `(\w+)`", line):
            module = heading.group(1)
        elif entry := re.match(r"- `(\w+\.\w+)`: \S", line):
            listed.append(entry.group(1))
            if entry.group(1).split(".")[0] != module:
                found.append(f"{entry.group(1)} is listed under {module or 'no module'}")
    found += [f"{name} is in migrations/ but not in {PAGE}: add its line" for name in sorted(tables - set(listed))]
    found += [f"{name} is in {PAGE} but no migration builds it" for name in sorted(set(listed) - tables)]
    found += [f"{name} is listed {count} times" for name, count in Counter(listed).items() if count > 1]
    return found


def real_tables() -> set[str]:
    return built_tables([p.read_text(encoding="utf-8") for p in sorted((ROOT / "migrations").glob("*.sql"))])


def test_the_page_lists_exactly_the_tables_migrations_build() -> None:
    tables = real_tables()
    assert len(tables) > 100, "the migrations were not read"
    assert problems((ROOT / PAGE).read_text(encoding="utf-8"), tables) == []


def test_a_planted_ghost_a_missing_table_and_a_wrong_module_fail() -> None:
    page = "## `jobs`\n\n- `jobs.job`: each job.\n- `jobs.ghost`: never built.\n- `picks.pick`: each pick.\n"
    assert problems(page, {"jobs.job", "jobs.feedback", "picks.pick"}) == [
        "picks.pick is listed under jobs",
        f"jobs.feedback is in migrations/ but not in {PAGE}: add its line",
        f"jobs.ghost is in {PAGE} but no migration builds it",
    ]


def test_migrations_are_read_without_comments_and_with_drops() -> None:
    sql = ["-- create table a.no\nCREATE TABLE a.b (x int);\ncreate table if not exists a.c (y int);", "DROP TABLE a.b;"]
    assert built_tables(sql) == {"a.c"}


def test_the_calls_column_matches_the_layer_table() -> None:
    section = (ROOT / "docs/architecture.md").read_text(encoding="utf-8").split("\n## 3. ")[1].split("\n## ")[0]
    layers = json.loads((ROOT / "kit/layers.json").read_text(encoding="utf-8"))
    lower = {module for layer in layers["layers"][:-1] for module in layer}
    rows = {}
    for line in section.splitlines():
        if row := re.fullmatch(r"\| `(\w+)` \| .* \| (.*?) \|", line):
            calls = re.sub(r"\([^)]*\)", "", row.group(2))
            rows[row.group(1)] = lower if calls == EVERY_LOWER else set(re.findall(r"`(\w+)`", calls))
    always = set(layers["always_allowed"])
    assert {name: calls - always for name, calls in rows.items()} == {
        name: set(calls) - always for name, calls in layers["calls"].items()
    }
