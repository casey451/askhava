"""Contract tests for the stand-in AI's writing replies (TD-AI-29; AI-005, AI-010, AI-019, AI-022).

The stand-in reads `schemas/intake_writing.json`, answers a request carrying one of its `$defs`
entries with `{"text": ...}` validated against that entry, and its plants give the fallback cases
`app/ai/src/tests/writing.rs` runs (D-7278). The Rust side of the drift guard is
`writing.rs::td_ai_29_writing_schemas_equal_the_file_and_the_request`. Fake data only.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import pytest

from stand_ins import ai

FILE = Path(__file__).resolve().parents[2] / "schemas" / "intake_writing.json"
KINDS = ("reword", "follow_up", "card", "project_file")
QUESTION = "Where is the leak?"
WORDS = "the kitchen sink drips under the cabinet"


def body(kind: str, words: str = WORDS) -> dict[str, Any]:
    """A writing request shaped as `ai::writing::writing_request` builds it."""
    tagged = f"<homeowner_message>\n{words}\n</homeowner_message>"
    lead = {"reword": "Bank question: ", "follow_up": "Allowed follow-up: "}.get(kind)
    content = f"{lead}{QUESTION}\n\n{tagged}" if lead else tagged
    schema = json.loads(FILE.read_text(encoding="utf-8"))["$defs"][kind]
    return {
        "model": "claude-haiku-5-5",
        "max_tokens": 2048,
        "messages": [{"role": "user", "content": content}],
        "output_config": {"format": {"type": "json_schema", "schema": schema}},
    }


def reply_text(kind: str, plant: str = "", words: str = WORDS) -> Any:
    status, message, _ = ai.messages(body(kind, words), plant=plant)
    assert status == 200 and message["stop_reason"] == "end_turn"
    return json.loads(message["content"][0]["text"])


def test_td_ai_29_the_file_holds_four_one_field_schemas_the_api_accepts() -> None:
    entries = json.loads(FILE.read_text(encoding="utf-8"))["$defs"]
    assert tuple(entries) == KINDS and ai.WRITING == entries
    for entry in entries.values():
        assert entry["additionalProperties"] is False and entry["required"] == ["text"]
        assert list(entry["properties"]) == ["text"]
        assert ai.unsupported_keyword(entry) is None
    assert len({json.dumps(e, sort_keys=True) for e in entries.values()}) == 4


@pytest.mark.parametrize("kind", KINDS)
def test_td_ai_29_each_kind_gets_its_deterministic_schema_valid_text(kind: str) -> None:
    expected = QUESTION if kind in ("reword", "follow_up") else WORDS
    assert reply_text(kind) == {"text": expected} == reply_text(kind)
    assert ai.validate_writing(kind, reply_text(kind)) == {"text": expected}


def test_td_ai_29_tagged_words_are_unescaped() -> None:
    escaped = "pipe &lt;b&gt; &amp; homeowner&#95;message"
    assert reply_text("card", words=escaped) == {"text": "pipe <b> & homeowner_message"}


def test_td_ai_29_only_the_follow_up_may_be_null() -> None:
    assert ai.validate_writing("follow_up", {"text": None}) == {"text": None}
    for kind in ("reword", "card", "project_file"):
        with pytest.raises(ai.SchemaError):
            ai.validate_writing(kind, {"text": None})


@pytest.mark.parametrize("reply", [{}, {"text": "a", "note": "b"}, {"text": 3}, ["text"]])
def test_td_ai_29_a_reply_off_the_schema_is_refused(reply: Any) -> None:
    for kind in KINDS:
        with pytest.raises(ai.SchemaError):
            ai.validate_writing(kind, reply)


@pytest.mark.parametrize("kind", KINDS)
def test_td_ai_29_plants_give_each_fallback_case(kind: str) -> None:
    base = QUESTION if kind in ("reword", "follow_up") else WORDS
    assert reply_text(kind, "added-fact")["text"] == base + " The heater is 12 years old."
    assert "https://" in reply_text(kind, "url")["text"]
    assert "cannabis" in reply_text(kind, "restricted-word")["text"]
    assert len(reply_text(kind, "long")["text"]) == ai.WRITING_CAP
    assert reply_text(kind, "blank") == {"text": "​­"}
    assert reply_text(kind, "extra-field") == {"text": base, "note": "extra"}
    assert reply_text(kind, "none") == {"text": None}


def test_td_ai_29_a_writing_plant_on_a_reading_is_a_400() -> None:
    reading = body("card")
    reading["output_config"]["format"]["schema"] = {**ai.SCHEMA}
    for key in ("$schema", "$id"):
        reading["output_config"]["format"]["schema"].pop(key)
    status, message, _ = ai.messages(reading, plant="blank")
    assert status == 400 and message["error"]["type"] == "invalid_request_error"
    status, message, _ = ai.messages(reading)
    assert status == 200 and set(json.loads(message["content"][0]["text"])) == set(ai.FIELDS)


def test_td_ai_29_a_writing_request_with_tools_is_refused() -> None:
    status, _, _ = ai.messages({**body("card"), "tools": [{"name": "x"}]})
    assert status == 400
