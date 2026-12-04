"""FEE-011 (D-6225, D-6240): the Stripe stand-in's card fingerprint and payment-method read.

Against `stand_ins/stripe.py` over HTTP (`stand_ins/server.py`), as the adapter's
`fetch_card_facts` reads a charge (`GET /v1/charges/{id}`) or a payment method
(`GET /v1/payment_methods/{pm}`). `pm_card_visa` and `pm_card_us` are Stripe's two test
methods for one card; `pm_card_authenticationRequired` is another card. Fake data only.
"""

from __future__ import annotations

import json
import re
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Iterator
from typing import Any

import pytest

from stand_ins import server

HEADERS = {"authorization": "Bearer sk_test_fake", "content-type": "application/x-www-form-urlencoded"}
SAME_CARD = ("pm_card_visa", "pm_card_us")
OTHER_CARD = "pm_card_authenticationRequired"
Reply = tuple[int, dict[str, Any]]


@pytest.fixture()
def base() -> Iterator[str]:
    srv = server.serve()
    yield f"http://127.0.0.1:{srv.server_address[1]}"
    srv.shutdown()
    srv.server_close()


def call(base: str, method: str, path: str, form: dict[str, str] | None = None, key: str = "") -> Reply:
    data = urllib.parse.urlencode(form).encode() if form is not None else None
    headers = {**HEADERS, "idempotency-key": key} if key else HEADERS
    req = urllib.request.Request(f"{base}/stripe/v1/{path}", data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=5) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read())


def fingerprint(base: str, method: str) -> str:
    status, pm = call(base, "GET", f"payment_methods/{method}")
    assert (status, pm["id"], pm["object"], pm["type"]) == (200, method, "payment_method", "card")
    assert (pm["card"]["brand"], pm["card"]["last4"]) == ("visa", "4242")
    return str(pm["card"]["fingerprint"])


def customer(base: str, business: str) -> str:
    status, cus = call(base, "POST", "customers", {"metadata[business_id]": business})
    assert status == 200
    return str(cus["id"])


def test_the_payment_method_read_carries_a_stable_fingerprint(base: str) -> None:
    first = fingerprint(base, "pm_card_visa")
    assert re.fullmatch(r"[0-9a-f]{16}", first)
    assert fingerprint(base, "pm_card_visa") == first


def test_two_methods_for_one_card_share_a_fingerprint_and_another_card_differs(base: str) -> None:
    visa, us = (fingerprint(base, m) for m in SAME_CARD)
    assert visa == us
    assert fingerprint(base, OTHER_CARD) != visa
    assert fingerprint(base, "pm_card_chargeDeclined") not in (visa, fingerprint(base, OTHER_CARD))


def test_the_charge_carries_the_payment_methods_fingerprint(base: str) -> None:
    """The charge's payment_method_details.card names the same fingerprint as the method read."""
    for n, method in enumerate(SAME_CARD):
        cus = customer(base, f"biz-fake-928-{n}")
        form = {"amount": "2500", "currency": "usd", "customer": cus, "payment_method": method}
        status, pi = call(base, "POST", "payment_intents", form, f"pick-fake-928-{n}")
        assert (status, pi["status"]) == (200, "succeeded")
        status, charge = call(base, "GET", f"charges/{pi['latest_charge']}")
        assert status == 200
        card = charge["payment_method_details"]["card"]
        assert card["fingerprint"] == fingerprint(base, method) == fingerprint(base, "pm_card_visa")
        assert (card["brand"], card["last4"], card["three_d_secure"]) == ("visa", "4242", None)


def test_an_unknown_payment_method_is_stripes_404(base: str) -> None:
    status, err = call(base, "GET", "payment_methods/pm_fake_never_made")
    assert status == 404
    assert (err["error"]["type"], err["error"]["code"]) == ("invalid_request_error", "resource_missing")
    assert err["error"]["param"] == "payment_method"


def test_customer_is_the_attached_customer_then_null_after_detach(base: str) -> None:
    """D-6240: null before any attach, the SetupIntent's `cus_` after it, null after a detach."""
    status, pm = call(base, "GET", "payment_methods/pm_card_visa")
    assert (status, pm["customer"]) == (200, None)
    cus = customer(base, "biz-fake-928-save")
    status, seti = call(base, "POST", "setup_intents", {"customer": cus, "payment_method": "pm_card_visa"})
    assert (status, seti["status"]) == (200, "succeeded")
    status, pm = call(base, "GET", "payment_methods/pm_card_visa")
    assert (status, pm["customer"]) == (200, cus)
    assert cus.startswith("cus_")
    status, detached = call(base, "POST", "payment_methods/pm_card_visa/detach", {}, "leave-biz-fake-928")
    assert (status, detached["customer"], detached["card"]["fingerprint"]) == (200, None, fingerprint(base, "pm_card_visa"))
    status, pm = call(base, "GET", "payment_methods/pm_card_visa")
    assert (status, pm["customer"]) == (200, None)
