"""T956 (D-6333, D-6340, D-6341): fake Verify email and code-free attempt history. Fake data only.

GET /_stand_in/twilio/verify/attempts?to=... returns {attempts: [{destination, channel,
attempt_id, operation, outcome}]} for one fake destination, under the loopback, credential-free
`/_stand_in/` convention.
"""
from __future__ import annotations

import json
from pathlib import Path
from typing import Any
from urllib.parse import urlencode

import pytest
from stand_ins import twilio
from tests.contract.test_stand_in_server import (  # noqa: F401 (fixture)
    HOMEOWNER, MSGS, VERIFY, base, call, tw,
)

EMAIL = "zelda.verify@example.invalid"
OTHER = "zelda.other@example.invalid"
HISTORY = "/_stand_in/twilio/verify/attempts"
# A real, non-reserved domain (the brand's own), read from the brand file, never a literal.
REAL_EMAIL = "zelda@" + json.loads((Path(__file__).parents[2] / "app/core/data/brand.json").read_text("utf-8"))["domain"]


def start(base: str, to: str, channel: str) -> tuple[int, Any]:
    """Send the vendor's actual Verify start request."""
    status, body, _ = tw(base, "POST", VERIFY + "/Verifications", {"To": to, "Channel": channel})
    return status, body


def check(base: str, to: str, code: str) -> tuple[int, Any]:
    """Send the vendor's actual Verify check request."""
    status, body, _ = tw(base, "POST", VERIFY + "/VerificationCheck", {"To": to, "Code": code})
    return status, body


def last_code(base: str, to: str) -> str:
    """Read the existing fake-only code control, never log its value."""
    status, body, _ = call(base, "GET", "/_stand_in/twilio/code?" + urlencode({"to": to}))
    assert status == 200
    return str(body["code"])


def history(base: str, to: str) -> list[dict[str, Any]]:
    """Read the scoped history control."""
    status, body, _ = call(base, "GET", HISTORY + "?" + urlencode({"to": to}))
    assert status == 200, "Verify history control is required"
    return body["attempts"]


def test_email_start_wrong_code_then_approval(base: str) -> None:
    """Email Verify works through real fake HTTP, preserving approval semantics."""
    status, pending = start(base, EMAIL, "email")
    assert status == 201
    assert (pending["channel"], pending["status"], pending["valid"]) == ("email", "pending", False)
    assert pending["to"] == EMAIL and pending["sid"].startswith("VE")
    code = last_code(base, EMAIL)
    status, wrong = check(base, EMAIL, "x")
    assert (status, wrong["status"], wrong["valid"]) == (200, "pending", False)
    status, approved = check(base, EMAIL, code)
    assert (status, approved["status"], approved["valid"]) == (200, "approved", True)
    assert approved["sid"] == pending["sid"]
    assert check(base, EMAIL, code)[0] == 404


@pytest.mark.parametrize(("to", "channel"), [(EMAIL, "sms"), (EMAIL, "call"), (HOMEOWNER, "email"),
    ("not-an-email", "email"), ("zelda@", "email"), (EMAIL, "fax")])
def test_wrong_channel_destination_is_refused(base: str, to: str, channel: str) -> None:
    """Email only on email channel, E164 only on SMS/call."""
    status, error = start(base, to, channel)
    assert status == 400
    assert error["code"] == 60200


@pytest.mark.parametrize(("to", "channel"), [(EMAIL, "email"), (HOMEOWNER, "sms"), (HOMEOWNER, "call")])
def test_retry_limit_and_restart(base: str, to: str, channel: str) -> None:
    """A bounded failed-check sequence cannot approve until a fresh start."""
    assert start(base, to, channel)[0] == 201
    code = last_code(base, to)
    for _ in range(twilio.MAX_CHECK_ATTEMPTS):
        status, wrong = check(base, to, "x")
        assert (status, wrong["valid"]) == (200, False)
    status, error = check(base, to, code)
    assert (status, error["code"]) == (429, 60202)
    assert start(base, to, channel)[0] == 201
    status, approved = check(base, to, last_code(base, to))
    assert (status, approved["valid"]) == (200, True)


def test_history_records_failures_approval_and_repeated_starts(base: str) -> None:
    """Scoped evidence cannot omit failed checks or expose last codes."""
    assert start(base, EMAIL, "email")[0] == 201
    code = last_code(base, EMAIL)
    assert check(base, EMAIL, "x")[0] == 200
    assert check(base, EMAIL, code)[0] == 200
    assert start(base, EMAIL, "email")[0] == 201
    assert start(base, OTHER, "email")[0] == 201
    rows = history(base, EMAIL)
    assert len(rows) == 4
    assert all(r["destination"] == EMAIL and r["channel"] == "email" for r in rows)
    assert [(r["operation"], r["outcome"]) for r in rows] == [
        ("start", "pending"), ("check", "pending"), ("check", "approved"), ("start", "pending")]
    assert all(r["attempt_id"] for r in rows)
    assert rows[0]["attempt_id"] == rows[1]["attempt_id"] == rows[2]["attempt_id"]
    assert rows[3]["attempt_id"] != rows[0]["attempt_id"]
    assert all("code" not in r for r in rows)
    assert code not in json.dumps(rows), "code exposed in history"
    assert len(history(base, OTHER)) == 1
    assert history(base, EMAIL) == rows, "read mutates history"


def test_planted_verify_sms_and_call_are_not_carrier_sms(base: str) -> None:
    """History observes Verify activity even when carrier message list is empty."""
    assert start(base, HOMEOWNER, "sms")[0] == 201
    assert start(base, HOMEOWNER, "call")[0] == 201
    status, carrier, _ = tw(base, "GET", MSGS)
    assert status == 200 and carrier["messages"] == []
    rows = history(base, HOMEOWNER)
    assert [(r["operation"], r["channel"]) for r in rows] == [("start", "sms"), ("start", "call")]
    assert history(base, EMAIL) == []


def test_history_is_scoped_read_only_and_fresh(base: str) -> None:
    """Each server fixture begins with no history; no unscoped or mutation control."""
    assert history(base, HOMEOWNER) == []
    assert call(base, "GET", HISTORY)[0] == 400
    assert call(base, "POST", HISTORY, body={"to": HOMEOWNER})[0] in (404, 405)
    assert history(base, HOMEOWNER) == []


def test_history_records_exhausted_and_rejected_checks(base: str) -> None:
    """Failed retries and checks after approval/exhaustion remain visible."""
    assert start(base, HOMEOWNER, "sms")[0] == 201
    for _ in range(twilio.MAX_CHECK_ATTEMPTS):
        assert check(base, HOMEOWNER, "x")[0] == 200
    assert check(base, HOMEOWNER, last_code(base, HOMEOWNER))[0] == 429
    rows = history(base, HOMEOWNER)
    assert len(rows) == 2 + twilio.MAX_CHECK_ATTEMPTS
    assert rows[-1]["operation"] == "check"
    assert rows[-1]["outcome"] == "max_attempts"
    assert all(row["attempt_id"] == rows[0]["attempt_id"] for row in rows[:-1])
    assert rows[-1]["attempt_id"] is None


def test_missing_and_approved_checks_unbound(base: str) -> None:
    assert check(base, EMAIL, "x")[0] == 404
    assert start(base, EMAIL, "email")[0] == 201
    assert check(base, EMAIL, last_code(base, EMAIL))[0] == 200
    assert check(base, EMAIL, "x")[0] == 404
    rows = history(base, EMAIL)
    assert rows[0]["attempt_id"] is None and rows[-1]["attempt_id"] is None
    assert rows[0]["outcome"] == rows[-1]["outcome"] == "not_found"


def test_interleaved_starts_and_non_fake_rejection(base: str) -> None:
    for to, channel in [(EMAIL, "email"), (HOMEOWNER, "sms"), (EMAIL, "email"), (HOMEOWNER, "call")]:
        assert start(base, to, channel)[0] == 201
    rows = history(base, EMAIL) + history(base, HOMEOWNER)
    assert len({row["attempt_id"] for row in rows}) == 4
    assert start(base, REAL_EMAIL, "email")[0] == 400
    assert call(base, "GET", HISTORY + "?" + urlencode({"to": REAL_EMAIL}))[0] == 400


def test_rejected_fake_starts_have_distinct_evidence(base: str) -> None:
    assert start(base, EMAIL, "sms")[0] == 400
    assert start(base, EMAIL, "fax")[0] == 400
    assert start(base, EMAIL, "email")[0] == 201
    rows = history(base, EMAIL)
    assert [row["outcome"] for row in rows] == ["invalid_destination", "invalid_channel", "pending"]
    assert [row["channel"] for row in rows] == ["sms", None, "email"]
    assert len({row["attempt_id"] for row in rows}) == 3


def test_reserved_email_domains_are_fake(base: str) -> None:
    """PRIV-019's reserved example.com and .test domains count as fake email destinations."""
    for to in ("zelda@example.com", "zelda@mail.example.org", "zelda@x.test"):
        assert start(base, to, "email")[0] == 201
        assert [r["outcome"] for r in history(base, to)] == ["pending"]


def test_non_fake_phone_still_verifies_but_stays_out_of_history(base: str) -> None:
    """SMS keeps the existing E.164 rule; only fake (555-01xx, 500-555-00xx) numbers are recorded."""
    real = "+1928" + "5550200"
    assert start(base, real, "sms")[0] == 201
    assert check(base, real, last_code(base, real))[1]["valid"] is True
    assert call(base, "GET", HISTORY + "?" + urlencode({"to": real}))[0] == 400
    assert start(base, "+15005550010", "sms")[0] == 201
    assert [r["outcome"] for r in history(base, "+15005550010")] == ["pending"]


def test_log_memory_holds_only_fake_destinations() -> None:
    """A non-fake E.164 number verifies but never enters `verify_log.rows`; a fake one does."""
    fake = twilio.FakeTwilio()
    real, fake_phone = "+1928" + "5550200", "+19285550111"
    for to in (real, fake_phone):
        assert fake.start_verification(to, "sms")[0] == 201
        assert fake.check_verification(to, fake.last_code(to))[1]["valid"] is True
    destinations = {row["destination"] for row in fake.verify_log.rows}
    assert real not in destinations
    assert destinations == {fake_phone}
    assert [r["outcome"] for r in fake.verify_log.history(fake_phone)] == ["pending", "approved"]
