"""T964, D-6333; J4 step 3, TD-FEE-44, SEC-018. Fake data only.

Existing sticky fault is global and cannot preserve unrelated operations while active.
Proposed scoped control (not yet specified by task): /_stand_in/stripe/confirm_fault
POST {payment_intent, fault: 'unavailable'}, DELETE with payment_intent query;
GET /_stand_in/stripe/confirm_attempts?payment_intent=... gives attempts with
payment_intent, idempotency_key_digest, outcome. No client secret/card values in evidence.
"""
from __future__ import annotations

import hashlib
import json
from typing import Any
from urllib.parse import urlencode

from tests.contract.test_stand_in_server import base, call  # noqa: F401 (fixture)
from tests.contract.test_stripe_confirm import post

AUTH = {"authorization": "Bearer sk_test_fake"}
FAULT = "/_stand_in/stripe/confirm_fault"
ATTEMPTS = "/_stand_in/stripe/confirm_attempts"


def intent(base: str, key: str) -> str:
    """Create a real fake unconfirmed PaymentIntent over the vendor endpoint."""
    status, customer = post(base, "customers", {"metadata[business_id]": "biz-fake-22"})
    assert status == 200
    status, pi = post(base, "payment_intents", {"amount": "7500", "currency": "usd",
        "customer": customer["id"], "confirm": "false", "metadata[pick_id]": key}, key)
    assert status == 200 and pi["status"] == "requires_payment_method"
    assert pi["amount_received"] == 0
    return str(pi["id"])


def fetch(base: str, pi: str) -> dict[str, Any]:
    """Retrieve actual persisted provider state."""
    status, result, _ = call(base, "GET", f"/stripe/v1/payment_intents/{pi}", **AUTH)
    assert status == 200
    return result


def confirm(base: str, pi: str, key: str) -> tuple[int, Any]:
    """Use the actual Confirm operation with an explicit retry key."""
    return post(base, f"payment_intents/{pi}/confirm", {"payment_method": "pm_card_visa"}, key)


def successful_events(base: str) -> list[dict[str, Any]]:
    """Read provider success events, not synthetic financial rows."""
    status, result, _ = call(base, "GET", "/stripe/v1/events?type=payment_intent.succeeded", **AUTH)
    assert status == 200
    return result["data"]


def scope(pi: str) -> str:
    """URL query scoped to one intent."""
    return "?" + urlencode({"payment_intent": pi})


def test_existing_sticky_fault_trace_then_same_key_recovery(base: str) -> None:
    """Existing control can hit Confirm after create, but is global while enabled."""
    pi = intent(base, "fake-intent-22")
    assert fetch(base, pi)["status"] == "requires_payment_method"
    assert call(base, "POST", "/_stand_in/faults", body={"stripe": "unavailable"})[0] == 200
    try:
        status, error = confirm(base, pi, "fake-confirm-22")
        assert status == 503 and error["error"]["type"] == "api_error"
        assert call(base, "GET", f"/stripe/v1/payment_intents/{pi}", **AUTH)[0] == 503
    finally:
        assert call(base, "DELETE", "/_stand_in/faults")[0] == 200
    assert fetch(base, pi)["amount_received"] == 0
    assert successful_events(base) == []
    status, paid = confirm(base, pi, "fake-confirm-22")
    assert status == 200 and paid["amount_received"] == 7500
    assert confirm(base, pi, "fake-confirm-22") == (status, paid)
    assert [e["data"]["object"]["id"] for e in successful_events(base)] == [pi]


def test_scoped_confirm_fault_leaves_other_intent_and_reads_untouched(base: str) -> None:
    """Proposed seam targets only Confirm of an already-created intent."""
    target = intent(base, "fake-target-22")
    other = intent(base, "fake-other-22")
    assert fetch(base, target)["amount_received"] == 0
    assert call(base, "POST", FAULT, body={"payment_intent": target, "fault": "unavailable"})[0] == 200
    try:
        status, err = confirm(base, target, "fake-retry-22")
        assert status == 503 and err["error"]["type"] == "api_error"
        assert fetch(base, target)["status"] == "requires_payment_method"
        assert fetch(base, target)["amount_received"] == 0
        status, paid = confirm(base, other, "fake-other-confirm-22")
        assert status == 200 and paid["amount_received"] == 7500
        assert [e["data"]["object"]["id"] for e in successful_events(base)] == [other]
    finally:
        assert call(base, "DELETE", FAULT + scope(target))[0] == 200
    status, paid = confirm(base, target, "fake-retry-22")
    assert status == 200 and paid["amount_received"] == 7500
    assert confirm(base, target, "fake-retry-22") == (status, paid)
    assert sorted(e["data"]["object"]["id"] for e in successful_events(base)) == sorted([target, other])


def test_attempt_evidence_records_exact_retry_key_without_secrets(base: str) -> None:
    """The proposed attempt reader distinguishes rejected and accepted retries."""
    pi = intent(base, "fake-proof-22")
    key = "fake-proof-confirm-22"
    assert call(base, "POST", FAULT, body={"payment_intent": pi, "fault": "unavailable"})[0] == 200
    try:
        assert confirm(base, pi, key)[0] == 503
    finally:
        assert call(base, "DELETE", FAULT + scope(pi))[0] == 200
    assert confirm(base, pi, key)[0] == 200
    status, body, _ = call(base, "GET", ATTEMPTS + scope(pi))
    assert status == 200
    rows = body["attempts"]
    digest = hashlib.sha256(key.encode()).hexdigest()
    assert [(r["payment_intent"], r["idempotency_key_digest"], r["outcome"]) for r in rows] == [
        (pi, digest, "unavailable"), (pi, digest, "succeeded")]
    assert key not in json.dumps(rows)
    secret = fetch(base, pi)["client_secret"]
    assert secret not in json.dumps(rows), "client secret exposed"
    assert all("client_secret" not in r and "payment_method" not in r for r in rows)


def test_scope_cannot_be_armed_for_nonexistent_intent(base: str) -> None:
    """No pre-intent fault or global fallback from unknown target."""
    assert call(base, "POST", FAULT, body={"payment_intent": "pi_fake_missing", "fault": "unavailable"})[0] == 404
    pi = intent(base, "fake-unrelated-22")
    # Positive endpoint control prevents a missing route from passing this vector.
    assert call(base, "POST", FAULT, body={"payment_intent": pi, "fault": "unavailable"})[0] == 200
    assert call(base, "DELETE", FAULT + scope(pi))[0] == 200
    assert confirm(base, pi, "fake-unrelated-confirm-22")[0] == 200
