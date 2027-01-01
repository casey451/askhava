"""A box that shows words again starts them on a new line (A11Y-013, Hermes L-0595).

A browser drops the first line break after `<textarea>`, so words that begin with a blank line lose it
each time a refused form is shown again. One line break of the page's own, right after the tag, is the
one dropped instead.
"""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
VALUE = re.compile(r"<textarea\b[^\n]*?>(\n?)\{\{(?:(?!\{\{)[\s\S])*?\}\}</textarea>")


def _boxes(text: str) -> list[str]:
    return VALUE.findall(text)


def test_every_box_with_a_value_starts_it_on_a_new_line() -> None:
    found = 0
    for page in sorted(ROOT.glob("app/*/templates/*.html")):
        boxes = _boxes(page.read_text(encoding="utf-8"))
        found += len(boxes)
        assert all(box == "\n" for box in boxes), f"{page.name}: put a line break before the value"
    assert found >= 7, "the pages that show words again were not found"


def test_the_scan_tells_the_two_apart() -> None:
    assert _boxes('<textarea id="a">{{ b }}</textarea>') == [""]
    assert _boxes('<textarea id="a-{{ c.id }}">\n{{ b }}</textarea>') == ["\n"]
    assert _boxes('<textarea id="a"></textarea>') == []
