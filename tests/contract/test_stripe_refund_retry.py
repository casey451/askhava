"""A forgotten request key still leaves a recoverable full refund on the fake Stripe charge."""

import time

import pytest

from stand_ins.stripe import FakeStripe


def test_refund_after_the_key_expires(monkeypatch: pytest.MonkeyPatch) -> None:
    clock = 1793900000
    monkeypatch.setattr(time, "time", lambda: clock)
    stripe = FakeStripe()
    _, customer = stripe.create_customer({})
    _, intent = stripe.create_payment_intent(
        {"customer": customer["id"], "payment_method": "pm_card_visa", "amount": 7500, "currency": "usd"}
    )
    form = {"payment_intent": intent["id"], "metadata": {"pick_id": "test-pick"}}
    first = stripe.create_refund(form, "key-1")
    assert first[0] == 200
    clock += 3600
    assert stripe.create_refund(form, "key-1") == first
    clock += 23 * 3600
    status, error = stripe.create_refund(form, "key-1")
    assert (status, error["error"]["code"]) == (400, "charge_already_refunded")
    assert stripe.list_refunds(intent["id"], 100)[1]["data"] == [first[1]]
    assert first[1]["metadata"] == form["metadata"]
    assert not stripe.list_refunds("pi_other", 100)[1]["data"]
