"""Tests for scripts/trade_sweep.py (INT-040, INT-013, AI-011, D-7614). Fake data only."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "scripts"))

import trade_sweep as ts  # noqa: E402

CASES = ts.rows()
KEYWORDS = ts.Keywords()
READ = {row.id: KEYWORDS.trades(row.text) for row in CASES}
ROW = ts.Row("x-1", "", "roof_repair", "golden", "en", False)
BARS = (0.8, 0.5)


def test_the_keyword_port_matches_the_rust_counts() -> None:
    """The counts app/intake/src/tests/trade_recognition.rs reaches; drift in the rules fails here."""
    golden = ts.keyword_counts([r for r in CASES if r.group == "golden"], READ)
    held = ts.keyword_counts([r for r in CASES if r.group == "held-out"], READ)
    assert golden == {"right": 339, "wrong": 5, "none": 37}
    assert held == {"right": 284, "wrong": 83, "none": 198}


def test_a_garage_door_fault_is_one_trade() -> None:
    """Every trade counts here, not only the first, so one fault is never two jobs (LIC-005, D-7629)."""
    garage = [r for r in CASES if r.trade == "garage_doors"]
    assert len(garage) == 11
    assert {r.id: READ[r.id] for r in garage} == {r.id: ["garage_doors"] for r in garage}


@pytest.mark.parametrize(
    ("text", "trade"),
    [
        ("garage door will not open", "garage_doors"),
        ("a car hit my garage door", "garage_doors"),
        ("Backed into garage door panel is bent", "garage_doors"),
        ("la puerta de la cochera no sube", "garage_doors"),
        ("la puerta del garaje no funciona", "garage_doors"),
        ("opener just clicks, door doesnt move", "garage_doors"),
        ("door reverses every time it closes", "garage_doors"),
        ("Paint the garage door, it looks slow and heavy", "painting"),
        ("paint new garage door", "painting"),
        ("replace the garage door seal", "handyman"),
        ("the door to the garage wont close", "handyman"),
    ],
)
def test_garage_door_words_name_one_trade(text: str, trade: str) -> None:
    assert KEYWORDS.trades(text) == [trade]


@pytest.mark.parametrize(
    ("words", "trades"),
    [
        ("Replace a fence panel", ["handyman"]),
        ("a bird broke my solar panel", []),
        ("fix the back door, panel is old too", ["handyman", "electrical"]),
    ],
)
def test_the_port_reads_only_an_electrical_panel(words: str, trades: list[str]) -> None:
    assert KEYWORDS.trades(words) == trades


def test_row_ids_are_unique() -> None:
    assert len(READ) == len(CASES) == 946


@pytest.mark.parametrize(
    ("words", "trade", "confidence", "end"),
    [
        ([], "roof_repair", 0.8, "right unasked"),
        ([], "plumbing_repair", 0.8, "wrong unasked"),
        ([], "roof_repair", 0.79, "open question"),
        (["roof_repair"], "roof_repair", 0.9, "right unasked"),
        (["plumbing_repair"], "roof_repair", 0.49, "wrong unasked"),
        (["plumbing_repair"], "roof_repair", 0.5, "asked, right offered"),
        (["plumbing_repair"], "handyman", 0.5, "asked, right missing"),
        (["plumbing_repair", "roof_repair"], "handyman", 0.9, "asked, right offered"),
    ],
)
def test_where_a_row_ends_up(words: list[str], trade: str, confidence: float, end: str) -> None:
    assert ts.outcome(ROW, words, ts.Answer(trade, confidence), BARS) == end


def test_a_needless_ask_is_counted_beside_its_outcome() -> None:
    counts = ts.flow([ROW], {"x-1": ["roof_repair"]}, {"x-1": ts.Answer("handyman", 0.6)}, BARS)
    assert counts == {"asked, right offered": 1, "needless ask": 1}


def test_a_failed_call_or_none_is_no_reading(tmp_path: Path) -> None:
    lines = [
        {"id": "a", "trade": "handyman", "trade_confidence": 0.9},
        {"id": "b", "trade": "handyman", "trade_confidence": 0.9, "outcome": "catalog"},
        {"id": "c", "trade": "none", "trade_confidence": 0.9},
    ]
    path = tmp_path / "answers.jsonl"
    path.write_text("\n".join(json.dumps(line) for line in lines), encoding="utf-8")
    read = ts.load_answers([path])
    assert [read[i].confidence for i in "abc"] == [0.9, 0.0, 0.0]


def test_an_answer_for_no_row_is_refused(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    path = tmp_path / "answers.jsonl"
    path.write_text('{"id": "nowhere-1", "trade": "handyman", "trade_confidence": 1}', encoding="utf-8")
    assert ts.main([str(path)]) == 1
    assert "nowhere-1" in capsys.readouterr().out
