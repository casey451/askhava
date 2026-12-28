"""FEE-027: only escalated inquiries block refunds in the Stripe double."""

from stand_ins.stripe import FakeStripe


def test_inquiry_and_escalation() -> None:
    stripe = FakeStripe()
    _, customer = stripe.create_customer({})
    _, intent = stripe.create_payment_intent(
        {"customer": customer["id"], "payment_method": "pm_card_visa", "amount": 7500, "currency": "usd"}
    )
    inquiry = stripe.open_dispute(intent["id"], inquiry=True)
    assert inquiry["status"] == "warning_needs_response"
    refund = {"payment_intent": intent["id"], "amount": 100}
    assert stripe.create_refund(refund, "key-1")[0] == 200
    assert stripe.escalate_inquiry("pi_other", inquiry["id"])[0] == 404
    assert stripe.escalate_inquiry(intent["id"], inquiry["id"])[0] == 200
    assert [(e["type"], e["data"]["object"]["status"]) for e in stripe.events if "dispute" in e["type"]] == [
        ("charge.dispute.created", "warning_needs_response"),
        ("charge.dispute.updated", "needs_response"),
        ("charge.dispute.funds_withdrawn", "needs_response"),
    ]
    status, body = stripe.create_refund(refund, "key-2")
    assert (status, body["error"]["code"]) == (400, "charge_disputed")
