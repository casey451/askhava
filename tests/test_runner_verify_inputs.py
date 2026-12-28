"""Malformed runner evidence and historical plan inputs. All records are synthetic."""

import json
from pathlib import Path

import pytest

from runner import review_proof, verify


def test_deep_json_does_not_hide_later_records_or_supply_model_evidence() -> None:
    deep = "[" * 10000 + "]" * 10000
    valid = json.dumps({"message": {"model": "test-model", "id": "m", "usage": {"input_tokens": 5}}})
    lines = [deep, valid]
    assert verify.models_in_transcript(lines) == ["test-model"]
    assert verify.check_model(verify.models_in_transcript([deep]), "test-model", ["test-model"])
    assert verify.usage_in_transcript(lines)["input_tokens"] == 5
    assert verify.turns_in_transcript(lines) == 1


def test_usage_ignores_invalid_counts_independently_and_keeps_last_reply() -> None:
    lines = [
        json.dumps({"message": {"id": "m", "usage": {"input_tokens": count}}})
        for count in (8, 5)
    ]
    lines.append(json.dumps({"message": {"usage": {
        "input_tokens": -2, "output_tokens": True, "cache_read_input_tokens": 2.5,
        "cache_creation_input_tokens": 3,
    }}}))
    assert verify.usage_in_transcript(lines) == {
        "input_tokens": 5, "output_tokens": 0, "cache_read_input_tokens": 0,
        "cache_creation_input_tokens": 3,
    }


@pytest.mark.parametrize("invalid", ["{}", '{"tasks":null}', '{"tasks":{}}', '[]', "[" * 10000 + "]" * 10000],
                         ids=["missing", "null", "object", "array", "deep"])
def test_invalid_graph_cannot_supply_a_plan_fingerprint(invalid: str) -> None:
    assert verify.plan_fingerprint(invalid, "prompt", "T001") is None
    assert verify.task_decisions(invalid, "T001") == []
    assert verify.plan_fingerprint('{"tasks":[]}', "prompt", "T001") is not None


def test_proof_only_counts_readable_records(tmp_path: Path) -> None:
    path = tmp_path / "review.jsonl"
    deep = "[" * 10000 + "]" * 10000
    path.write_text(deep, encoding="utf-8")
    empty = review_proof.read(str(path))
    assert not (empty.models or empty.texts or empty.results or empty.quiet_calls)
    record = {"role": "assistant", "model": "test-model", "content": [{"type": "text", "text": "note"}]}
    path.write_text(deep + "\n" + json.dumps({"message": record}), encoding="utf-8")
    parsed = review_proof.read(str(path))
    assert parsed.models == ["test-model"]
    assert parsed.order == [("text", "note")]
