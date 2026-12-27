"""The buyer's security papers match the code (PRIV-004, SEC-047; D-7693).

The reader table in docs/architecture/08-contact-vault.md lists exactly the grants in
app/privacy/src/models.rs, with the same fields, and every file that table's page or
docs/security-overview.md names exists.

Run: python3 -m pytest tests/docs/test_security_papers.py -q -p no:cacheprovider
"""

from __future__ import annotations

import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
VAULT_PAGE = ROOT / "docs/architecture/08-contact-vault.md"
OVERVIEW = ROOT / "docs/security-overview.md"
MODELS = ROOT / "app/privacy/src/models.rs"
FIELD_WORDS = {"Name": "name", "Phone": "phone", "Email": "email", "Address": "address", "OnsiteContact": "on-site contact"}
GRANT = re.compile(r'grant\(\s*Reader::\w+,\s*Purpose::\w+,\s*(?P<fields>&\[[^\]]*\]|[A-Z]+),\s*"vault_read\.(?P<name>[\w.]+)"')
FIELD_SET = re.compile(r"const (?P<name>[A-Z]+): &\[Field\] = &\[(?P<fields>[^\]]*)\];")
ROW = re.compile(r"^\| `(?P<name>\w+\.\w+)` \| (?P<fields>[^|]+) \|", re.MULTILINE)
CODE_PATH = re.compile(r"`((?:app|tests|migrations|kit|\.github)/[\w./-]+)`")
SHORT_TEST = re.compile(r"\b([SI]) `(\w+\.rs)`")
TEST_DIRS = {"S": "tests/security/tests", "I": "tests/integration/tests"}


def words(fields: str) -> frozenset[str]:
    return frozenset(FIELD_WORDS[f.strip()] for f in fields.split(",") if f.strip())


def grants(source: str) -> dict[str, frozenset[str]]:
    """Each grant's audit name and the fields it opens, read from the `GRANTS` array."""
    body = source[source.index("pub const GRANTS") : source.index("const fn grant(")]
    sets = {m["name"]: words(m["fields"]) for m in FIELD_SET.finditer(body)}
    found = {m["name"]: sets.get(m["fields"]) or words(m["fields"].strip("&[]")) for m in GRANT.finditer(body)}
    assert len(found) == body.count("grant(\n"), "a grant was not read"
    return found


def table(page: str) -> dict[str, frozenset[str]]:
    return {m["name"]: frozenset(f.strip() for f in m["fields"].split(",")) for m in ROW.finditer(page)}


def test_the_reader_table_is_the_grant_list() -> None:
    assert table(VAULT_PAGE.read_text(encoding="utf-8")) == grants(MODELS.read_text(encoding="utf-8"))


def test_security_program_points_to_the_grants() -> None:
    program = ROOT / "docs/legal/information-security-program.md"
    assert "](../../app/privacy/src/models.rs) under `GRANTS`" in program.read_text(encoding="utf-8")


def test_a_changed_grant_fails_the_comparison() -> None:
    source = MODELS.read_text(encoding="utf-8")
    planted = source.replace("&[Name, Address],", "&[Name, Address, Phone],", 1)
    assert planted != source
    assert grants(planted) != table(VAULT_PAGE.read_text(encoding="utf-8"))


@pytest.mark.parametrize("page", [VAULT_PAGE, OVERVIEW], ids=lambda p: p.name)
def test_every_named_file_exists(page: Path) -> None:
    text = page.read_text(encoding="utf-8")
    named = CODE_PATH.findall(text) + [f"{TEST_DIRS[kind]}/{name}" for kind, name in SHORT_TEST.findall(text)]
    assert named
    assert [path for path in named if not (ROOT / path).exists()] == []
