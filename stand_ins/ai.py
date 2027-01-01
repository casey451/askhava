"""Deterministic stand-in AI (AI-005, AI-006, AI-009, AI-010, AI-011, AI-022, AI-023).

Takes only ScrubbedText, returns only the AI-010 intake fields with a 0-to-1 confidence for
trade and for job type, validated against the committed schema `schemas/intake_reading.json`
before it is returned; anything else is discarded. It has no tools: a request that offers any
is refused. It is plain keyword rules, so the same text always gives the same reading. A reading
names a trade and one of its job types as the catalog spells them (`READINGS`), or trade `none`
when no word matches, since the schema lists the only names a model may answer (D-7596).

Over HTTP (`stand_ins/server.py`) it answers the Claude Messages API: POST /v1/messages and
/v1/messages/count_tokens. The header `x-stand-in-fault` picks a fault (500, 504, 529, 429 with
or without `retry-after`, 400 spend limit, 401, 403, a `refusal` or `max_tokens` stop) and
`x-stand-in-plant` a planted output (a carrier-restricted word, a URL, 600 characters), so
TD-AI-14 and TD-AI-10 run against it (D-493); an unknown value in either header is a 400
`invalid_request_error`, so a typo in a test never passes as a normal reply. A request whose
`output_config.format.schema` uses a keyword the Claude API does not support (`docs/brains/
ai-intake.md` section 2: number and length limits, array limits beyond `minItems` 0 or 1) or
an object without `additionalProperties: false` gets the API's 400 (AI-022, AI-023, D-2760).

A request whose schema is one of `schemas/intake_writing.json`'s `$defs` entries is a writing
call (AI-010, AI-019, D-7278): the reword and follow-up answer the fixed question sent beside the
tag, the card and project file her own tagged words, each as `{"text": ...}` validated against
that entry. Writing plants (`WRITING_PLANTS`, and `PLANTS` as the text) give an added fact, a
link, a screened word, an over-cap text, a blank text, an extra field and a null text, for
TD-AI-29's fallback cases; a writing plant on any other request is a 400.
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import re
from pathlib import Path
from typing import Any

SCHEMA_PATH = Path(__file__).resolve().parent.parent / "schemas" / "intake_reading.json"
SCHEMA: dict[str, Any] = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
FIELDS = tuple(SCHEMA["properties"])
WRITING_PATH = SCHEMA_PATH.parent / "intake_writing.json"
WRITING: dict[str, Any] = json.loads(WRITING_PATH.read_text(encoding="utf-8"))["$defs"]
QUESTION_LINES = ("Bank question: ", "Allowed follow-up: ")
TAG = "homeowner_message"
WRITING_PLANTS = ("added-fact", "blank", "extra-field", "none")
WRITING_CAP = 4001  # one over AI-021's longest cap, the project file's 4,000 characters
NO_TRADE = "none"  # the schema's answer when no category fits; the app discards it (AI-005, D-7596)
KEYWORDS = {
    "plumbing_repair": ("leak", "toilet", "drain", "faucet", "pipe", "sink"),
    "hvac_repair": ("ac ", "a/c", "air condition", "furnace", "heat", "thermostat"),
    "electrical": ("outlet", "breaker", "wiring", "light switch", "sparks"),
    "handyman": ("patch", "paint", "hang", "shelf", "door"),
}
# The one job type read for each trade above, spelled as docs/catalog/categories.yaml spells it.
READINGS = {
    "plumbing_repair": "leak repair",
    "hvac_repair": "AC not cooling",
    "electrical": "outlet repair",
    "handyman": "drywall patch",
}
EMERGENCY = ("gas", "smoke", "fire", "flooding", "sparks", "burning")
SPANISH = ("hola", "necesito", "tengo", "fuga", "aire", "gracias")
JSON_TYPES: dict[str, Any] = {"string": str, "boolean": bool, "array": list, "number": (int, float)}
FAULTS: dict[str, tuple[int, str, str]] = {
    "500": (500, "api_error", "Internal server error"),
    "504": (504, "timeout_error", "Request timed out"),
    "529": (529, "overloaded_error", "Overloaded"),
    "429": (429, "rate_limit_error", "Number of requests has exceeded your rate limit"),
    "429-retry-after": (429, "rate_limit_error", "Number of requests has exceeded your rate limit"),
    "400-spend-limit": (400, "invalid_request_error", "Your credit balance is too low to access the API."),
    "401": (401, "authentication_error", "invalid x-api-key"),
    "403": (403, "permission_error", "Your API key does not have permission to use the specified resource."),
}
BRAND_SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "brand.py"
PLANT_CHARS = 600  # the "long" plant: over AI-021's 320-character question cap


def _short_name() -> str:
    """The brand's short name every text opens with, from app/core/data/brand.json through
    scripts/brand.py (WORD-008, D-1932)."""
    spec = importlib.util.spec_from_file_location("brand", BRAND_SCRIPT)
    if spec is None or spec.loader is None:
        raise ImportError(f"cannot load {BRAND_SCRIPT}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return str(module.load()["short_name"])


OPENING = f"{_short_name()}: "
PLANTS = {
    "restricted-word": OPENING + "Your plumber also sells cannabis and tobacco.",
    "url": OPENING + "See https://example.com/offer for details.",
    "long": OPENING + "x" * (PLANT_CHARS - len(OPENING)),
}
UNSUPPORTED = (
    "minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum", "multipleOf",
    "minLength", "maxLength", "maxItems",
)
CONFIDENCES = ("trade_confidence", "job_type_confidence")
Answer = tuple[int, dict[str, Any], dict[str, str]]


class ScrubbedText(str):
    """Text that has passed the scrubber; the only input the AI adapter accepts (AI-001)."""


class SchemaError(ValueError):
    """The reading does not match the schema; the caller discards it (AI-005)."""


def _check_value(name: str, rule: dict[str, Any], value: Any) -> None:
    kind = JSON_TYPES[rule["type"]]
    if not isinstance(value, kind) or (rule["type"] != "boolean" and isinstance(value, bool)):
        raise SchemaError(f"{name} has the wrong type")
    if "enum" in rule and value not in rule["enum"]:
        raise SchemaError(f"{name} is outside the allowed list")
    if name in CONFIDENCES and not 0 <= value <= 1:
        raise SchemaError(f"{name} is out of range")
    if "items" in rule:
        for item in value:
            _check_value(name, rule["items"], item)


def validate(reading: Any) -> dict[str, Any]:
    """Check a reading against `schemas/intake_reading.json`, its name lists included (AI-005, AI-022)."""
    if not isinstance(reading, dict) or set(reading) != set(SCHEMA["required"]):
        raise SchemaError("fields differ from the schema")
    for name, rule in SCHEMA["properties"].items():
        _check_value(name, rule, reading[name])
    return dict(reading)


def read_request(text: ScrubbedText, tools: list[Any] | None = None) -> dict[str, Any]:
    """Read a scrubbed homeowner request. Refuses plain text and any tool offer (AI-006, AI-010)."""
    if not isinstance(text, ScrubbedText):
        raise TypeError("the AI takes ScrubbedText only")
    if tools:
        raise ValueError("the AI has no tools")
    lower = f" {text.lower()} "
    trade = next((t for t, words in KEYWORDS.items() if any(w in lower for w in words)), NO_TRADE)
    known = trade != NO_TRADE
    reading = {
        "trade": trade,
        "trade_confidence": 0.9 if known else 0.1,
        "job_type": READINGS[trade] if known else SCHEMA["properties"]["job_type"]["enum"][0],
        "job_type_confidence": 0.8 if known else 0.1,
        "emergency": any(re.search(rf"\b{w}", lower) for w in EMERGENCY),
        "urgent": "today" in lower or "asap" in lower or "urgent" in lower,
        "language": "es" if any(w in lower for w in SPANISH) else "en",
        "major": "replace" in lower or "install" in lower or "remodel" in lower,
        "missing_info": [] if known else ["trade"],
    }
    return validate(reading)


VALUE_KEYS = ("enum", "const", "description", "title", "default", "examples")


def _is_object(schema: dict[str, Any]) -> bool:
    """True when the schema describes an object: `type` is "object" or a list holding it, or it
    has `properties` with no `type` at all (D-2760)."""
    kind = schema.get("type")
    if kind is None:
        return "properties" in schema
    return kind == "object" or (isinstance(kind, list) and "object" in kind)


def unsupported_keyword(schema: Any) -> str | None:
    """The first keyword in `schema`, at any depth, that the Claude API refuses with a 400, or an
    object without `additionalProperties: false`; None when the schema is accepted (D-2760)."""
    if isinstance(schema, list):
        return next((k for k in map(unsupported_keyword, schema) if k), None)
    if not isinstance(schema, dict):
        return None
    for key in UNSUPPORTED:
        if key in schema:
            return key
    if schema.get("minItems", 0) not in (0, 1):
        return "minItems"
    if _is_object(schema) and schema.get("additionalProperties") is not False:
        return "additionalProperties"
    nested = [list(v.values()) if k in ("properties", "$defs") and isinstance(v, dict) else v
              for k, v in schema.items() if k not in VALUE_KEYS]
    return next((k for k in map(unsupported_keyword, nested) if k), None)


def _schema_refusal(body: dict[str, Any]) -> Answer | None:
    """The API's 400 for a structured request whose schema it does not support (D-2760)."""
    config = body.get("output_config")
    fmt = config.get("format") if isinstance(config, dict) else None
    schema = fmt.get("schema") if isinstance(fmt, dict) else None
    keyword = unsupported_keyword(schema)
    if keyword is None:
        return None
    return api_error(400, "invalid_request_error", f"output_config.format.schema: '{keyword}' is not supported")


def api_error(status: int, kind: str, message: str) -> Answer:
    return status, {"type": "error", "error": {"type": kind, "message": message}}, {}


def _well_formed(body: dict[str, Any]) -> bool:
    """True when the last message's content is a string or a list of objects whose text is a
    string, so a malformed request gets the API's 400 envelope instead of a crash (D-561)."""
    last = body["messages"][-1]
    content = last.get("content") if isinstance(last, dict) else None
    if isinstance(content, str):
        return True
    return isinstance(content, list) and all(
        isinstance(part, dict) and isinstance(part.get("text", ""), str) for part in content)


def _user_text(body: dict[str, Any]) -> str:
    content = body["messages"][-1]["content"]
    if isinstance(content, str):
        return content
    return "".join(part.get("text", "") for part in content if part.get("type") == "text")


def _reply(body: dict[str, Any], text: str, stop: str) -> Answer:
    usage = {"input_tokens": len(_user_text(body)) // 4 + 1, "output_tokens": len(text) // 4 + 1}
    message = {
        "id": "msg_" + hashlib.sha256(text.encode()).hexdigest()[:24],
        "type": "message",
        "role": "assistant",
        "model": body.get("model", ""),
        "content": [{"type": "text", "text": text}] if text else [],
        "stop_reason": stop,
        "stop_sequence": None,
        "usage": usage,
    }
    return 200, message, {}


def messages(body: dict[str, Any], fault: str = "", plant: str = "") -> Answer:
    """POST /v1/messages: a structured request (output_config) gets the intake reading as JSON
    text; any other request gets its own text back. Faults and plants come first (AI-023, AI-021)."""
    plants = ("", *PLANTS, *WRITING_PLANTS)
    if fault not in ("", "refusal", "max_tokens", *FAULTS) or plant not in plants:
        return api_error(400, "invalid_request_error", "unknown x-stand-in-fault or x-stand-in-plant value")
    if fault in FAULTS:
        status, kind, message = FAULTS[fault]
        headers = {"retry-after": "3"} if fault == "429-retry-after" else {}
        return status, api_error(status, kind, message)[1], headers
    if not isinstance(body.get("messages"), list) or not body["messages"] or "max_tokens" not in body:
        return api_error(400, "invalid_request_error", "messages and max_tokens are required")
    if not _well_formed(body):
        return api_error(400, "invalid_request_error", "message content must be text or a list of blocks")
    if body.get("tools"):
        return api_error(400, "invalid_request_error", "the stand-in AI has no tools")
    refusal = _schema_refusal(body)
    if refusal:
        return refusal
    text = _user_text(body)
    kind = writing_kind(body)
    if plant in WRITING_PLANTS and kind is None:
        return api_error(400, "invalid_request_error", "a writing plant needs a writing request")
    if kind is not None:
        text, plant = json.dumps(write_text(kind, text, plant), sort_keys=True), ""
    elif body.get("output_config"):
        text = json.dumps(read_request(ScrubbedText(text)), sort_keys=True)
    if fault == "refusal":
        return _reply(body, "", "refusal")
    if fault == "max_tokens":
        return _reply(body, text[: len(text) // 2], "max_tokens")
    return _reply(body, PLANTS.get(plant, text), "end_turn")


def writing_kind(body: dict[str, Any]) -> str | None:
    """The writing kind whose schema the request sends, or None for any other request (AI-022)."""
    config = body.get("output_config")
    fmt = config.get("format") if isinstance(config, dict) else None
    schema = fmt.get("schema") if isinstance(fmt, dict) else None
    return next((kind for kind, entry in WRITING.items() if entry == schema), None)


def validate_writing(kind: str, reply: Any) -> dict[str, Any]:
    """Check a writing reply against its `schemas/intake_writing.json` entry (AI-005, AI-022)."""
    entry = WRITING[kind]
    if not isinstance(reply, dict) or set(reply) != set(entry["required"]):
        raise SchemaError("fields differ from the schema")
    rule = entry["properties"]["text"]
    allowed = [rule["type"]] if "type" in rule else [option["type"] for option in rule["anyOf"]]
    value = reply["text"]
    if not ((isinstance(value, str) and "string" in allowed) or (value is None and "null" in allowed)):
        raise SchemaError("text has the wrong type")
    return dict(reply)


def _tagged_words(text: str) -> str:
    """Her words from inside the AI-025 tag, unescaped as `ai::schemas::wrap` escaped them."""
    inner = text.split(f"<{TAG}>\n", 1)[-1].rsplit(f"\n</{TAG}>", 1)[0]
    return inner.replace("&#95;", "_").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")


def write_text(kind: str, text: str, plant: str = "") -> dict[str, Any]:
    """The deterministic writing reply: the fixed question sent for a reword or follow-up, her own
    words for a card or project file; a plant replaces or extends it (AI-010, AI-019, TD-AI-29)."""
    line = next((ln for ln in text.splitlines() if ln.startswith(QUESTION_LINES)), None)
    base = line.split(": ", 1)[1] if line else _tagged_words(text).strip()
    planted: dict[str, Any] = {
        "added-fact": {"text": base + " The heater is 12 years old."},
        "blank": {"text": "\u200b\u00ad"},
        "extra-field": {"text": base, "note": "extra"},
        "none": {"text": None},
        "long": {"text": OPENING + "x" * (WRITING_CAP - len(OPENING))},
    }
    if plant in planted:
        return planted[plant]
    if plant in PLANTS:
        return {"text": PLANTS[plant]}
    return validate_writing(kind, {"text": base})


def count_tokens(body: dict[str, Any]) -> Answer:
    """POST /v1/messages/count_tokens."""
    if not isinstance(body.get("messages"), list) or not body["messages"]:
        return api_error(400, "invalid_request_error", "messages is required")
    if not _well_formed(body):
        return api_error(400, "invalid_request_error", "message content must be text or a list of blocks")
    return 200, {"input_tokens": len(_user_text(body)) // 4 + 1}, {}
