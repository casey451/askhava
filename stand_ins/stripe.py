"""Stripe mock-compatible fake, written from Stripe's public API reference.

Same resource shapes and error envelope as stripe/stripe-mock, plus what the mock
lacks: state (declines by test payment method, idempotency keys, refund limits, events
and signed webhooks). Amounts are integer cents; the minimum USD charge is 50 cents.
Error envelope: {"error": {"type", "code", "message", "param"?}}. Test payment methods:
pm_card_visa succeeds; pm_card_chargeDeclined and pm_card_chargeCustomerFail decline
(card_declined); pm_card_authenticationRequired needs 3-D Secure (authentication_required).
A PaymentIntent created with confirm=false (FEE-047, D-1754) has status
requires_payment_method, a client_secret and no charge; any other create charges at once (the
older off-session shape the contract tests pin). confirm_payment_intent (on-session, FEE-014,
FEE-016) needs an idempotency key: the success card succeeds, a decline card answers 402, and
the 3-D Secure card answers requires_action with the client_secret, which the stand-in-only
authenticate then settles (succeeded, or requires_payment_method on a failed approval).
A succeeded intent names its charge in latest_charge (a ch_ ID string, as Stripe sends it
unexpanded); the charge object, stored under that ID, carries payment_method_details.card.
three_d_secure: result authenticated after a passed approval, null for a card never asked (D-3118).
That charge (D-2305) also carries created, amount_refunded (kept in step with refunds), disputed,
the intent's metadata and a balance_transaction ID whose stored object holds the processing fee
(2.9% + 30 cents); list_charges pages these same objects newest first (created[gte], limit,
starting_after, has_more), list_disputes filters disputes by charge, and update_dispute takes
evidence[...] and submit=true once per idempotency key, after which the dispute is under_review.
A PaymentIntent carries created too, and list_payment_intents (FEE-047, D-7671) pages a customer's
intents of any status, canceled included, the same way, as Stripe's list does.
A card is attached to its customer once a SetupIntent or PaymentIntent with it succeeds;
detach_payment_method (BIZ-051, D-4749) answers that payment method with customer null, an
unknown one Stripe's 404 resource_missing and a card not attached Stripe's 400
payment_method_unexpected_state, once per idempotency key like every other call.
Every card the stand-in returns (a charge's payment_method_details.card, a payment method)
carries card.fingerprint (FEE-011, D-6225): a fake 16-hex value derived from the fake card, so
pm_card_visa and pm_card_us (Stripe's two test methods for one card) share it and every other
card gets its own. fetch_payment_method serves GET /v1/payment_methods/{pm} with customer the
attached customer, null before an attach and after a detach (D-6240); an unknown ID is a 404.
Webhook header: Stripe-Signature: t=<unix>,v1=<hex HMAC-SHA256(secret, "<t>.<payload>")>.
"""

from __future__ import annotations

import hashlib
import hmac
import json
import time
from typing import Any

from stand_ins.common import IdempotencyStore, Reply, fake_id

MIN_USD_CENTS = 50
TOLERANCE_SECONDS = 300
DECLINES = {
    "pm_card_chargeDeclined": ("card_declined", "generic_decline", "Your card was declined."),
    "pm_card_chargeCustomerFail": ("card_declined", "generic_decline", "Your card was declined."),
    "pm_card_authenticationRequired": (
        "authentication_required",
        "authentication_required",
        "This payment required an authentication step.",
    ),
}
CARDS = {
    "pm_card_visa": "fake-visa-success",
    "pm_card_us": "fake-visa-success",
    "pm_card_chargeDeclined": "fake-visa-declined",
    "pm_card_chargeCustomerFail": "fake-visa-customer-fail",
    "pm_card_authenticationRequired": "fake-visa-three-d-secure",
}
KNOWN_METHODS = set(CARDS)
THREE_D_SECURE = "pm_card_authenticationRequired"
AUTH_FAILED = (
    "payment_intent_authentication_failure",
    "payment_intent_authentication_failure",
    "The provided PaymentMethod has failed authentication.",
)
CONFIRMABLE = {"requires_payment_method", "requires_confirmation", "requires_action"}
OPEN_DISPUTE = {"needs_response", "warning_needs_response"}
LIST_MAX = 100
DUE_SECONDS = 7 * 24 * 3600


def error(kind: str, code: str, message: str, status: int = 400, param: str | None = None) -> Reply:
    body: dict[str, Any] = {"type": kind, "code": code, "message": message}
    if param:
        body["param"] = param
    return status, {"error": body}


def card(method: str, **extra: Any) -> dict[str, Any]:
    """FEE-011 (D-6225): the card Stripe reports for a known test `method`, with a stable fake
    `fingerprint` shared by every method for the same fake card."""
    digest = hashlib.sha256(f"stand-in-card:{CARDS[method]}".encode()).hexdigest()
    return {"brand": "visa", "last4": "4242", "fingerprint": digest[:16], **extra}


def sign_payload(secret: str, payload: str, timestamp: int) -> str:
    digest = hmac.new(secret.encode(), f"{timestamp}.{payload}".encode(), hashlib.sha256).hexdigest()
    return f"t={timestamp},v1={digest}"


def verify_signature(secret: str, payload: str, header: str, now: int) -> bool:
    parts = dict(p.split("=", 1) for p in header.split(",") if "=" in p)
    if "t" not in parts or "v1" not in parts or not parts["t"].isdigit():
        return False
    if abs(now - int(parts["t"])) > TOLERANCE_SECONDS:
        return False
    return hmac.compare_digest(sign_payload(secret, payload, int(parts["t"])), header)


class FakeStripe:
    def __init__(self, webhook_secret: str = "whsec_fake") -> None:
        self.webhook_secret = webhook_secret
        self.objects: dict[str, dict[str, Any]] = {}
        self.events: list[dict[str, Any]] = []
        self._idem = IdempotencyStore(ttl_seconds=24 * 60 * 60)
        self._n = 0
        self.attached: dict[str, str | None] = {}
        self.confirm_faults: set[str] = set()
        self.confirm_attempts: dict[str, list[dict[str, str]]] = {}

    def _new(self, prefix: str, **fields: Any) -> dict[str, Any]:
        self._n += 1
        obj = {"id": fake_id(prefix, self._n, 14), **fields}
        self.objects[obj["id"]] = obj
        return obj

    def _event(self, kind: str, obj: dict[str, Any]) -> None:
        self._n += 1
        self.events.append(
            {
                "id": fake_id("evt_", self._n, 14),
                "object": "event",
                "type": kind,
                "livemode": False,
                "data": {"object": dict(obj)},
            }
        )

    def _once(self, key: str | None, params: dict[str, Any], make: Any) -> Reply:
        state, reply = self._idem.lookup(key, params)
        if state == "replay" and reply is not None:
            return reply
        if state == "conflict":
            return error(
                "idempotency_error",
                "idempotency_key_in_use",
                "Keys for idempotent requests can only be used with the same parameters they were first used with.",
            )
        return self._idem.store(key, params, make())

    def create_customer(self, params: dict[str, Any], idempotency_key: str | None = None) -> Reply:
        def make() -> Reply:
            return 200, dict(
                self._new("cus_", object="customer", email=params.get("email"), metadata=params.get("metadata", {}))
            )

        return self._once(idempotency_key, params, make)

    def create_setup_intent(self, params: dict[str, Any], idempotency_key: str | None = None) -> Reply:
        def make() -> Reply:
            cust, method = params.get("customer"), params.get("payment_method")
            if cust not in self.objects:
                return error(
                    "invalid_request_error", "resource_missing", f"No such customer: '{cust}'", 400, "customer"
                )
            if method is not None and method not in KNOWN_METHODS:
                return error(
                    "invalid_request_error",
                    "resource_missing",
                    f"No such PaymentMethod: '{method}'",
                    400,
                    "payment_method",
                )
            status = "succeeded" if method else "requires_payment_method"
            if method:
                self.attached[method] = cust
            return 200, dict(
                self._new(
                    "seti_",
                    object="setup_intent",
                    customer=cust,
                    payment_method=method,
                    status=status,
                    usage="off_session",
                )
            )

        return self._once(idempotency_key, params, make)

    def create_payment_intent(self, params: dict[str, Any], idempotency_key: str | None = None) -> Reply:
        make = self._unconfirmed if params.get("confirm") is False else self._charge
        return self._once(idempotency_key, params, lambda: make(params))

    @staticmethod
    def _amount_problem(params: dict[str, Any]) -> Reply | None:
        amount = params.get("amount")
        if not isinstance(amount, int) or isinstance(amount, bool):
            return error("invalid_request_error", "parameter_missing", "Missing required param: amount.", 400, "amount")
        if params.get("currency") != "usd":
            return error(
                "invalid_request_error", "parameter_invalid_empty", "Missing required param: currency.", 400, "currency"
            )
        if amount < MIN_USD_CENTS:
            return error(
                "invalid_request_error", "amount_too_small", "Amount must be at least $0.50 usd", 400, "amount"
            )
        return None

    def _intent(self, params: dict[str, Any], method: str | None) -> dict[str, Any]:
        pi = self._new(
            "pi_",
            object="payment_intent",
            status="requires_payment_method",
            amount=params["amount"],
            currency="usd",
            customer=params["customer"],
            payment_method=method,
            amount_received=0,
            amount_refunded=0,
            metadata=params.get("metadata", {}),
            livemode=False,
            created=int(time.time()),
        )
        pi["client_secret"] = f"{pi['id']}_secret_{fake_id('', self._n, 24)}"
        return pi

    def _unconfirmed(self, params: dict[str, Any]) -> Reply:
        problem = self._amount_problem(params)
        if problem is not None:
            return problem
        if params.get("customer") not in self.objects:
            return error("invalid_request_error", "resource_missing", "No such customer", 400, "customer")
        return 200, dict(self._intent(params, None))

    def _charge(self, params: dict[str, Any]) -> Reply:
        problem = self._amount_problem(params)
        if problem is not None:
            return problem
        method = params.get("payment_method")
        if method not in KNOWN_METHODS or params.get("customer") not in self.objects:
            return error("invalid_request_error", "resource_missing", "No such customer or payment method", 400)
        pi = self._intent(params, method)
        decline = DECLINES.get(method)
        return (200, self._succeed(pi)) if decline is None else self._decline(pi, decline)

    def _succeed(self, pi: dict[str, Any], three_d_secure: dict[str, Any] | None = None) -> dict[str, Any]:
        """Pays the intent: its charge is stored under its own `ch_` ID, which `latest_charge`
        names; `card.three_d_secure` is null unless the bank's 3-D Secure step ran (D-3118)."""
        charge_id = "ch_" + pi["id"].removeprefix("pi_")
        details = card(pi["payment_method"], three_d_secure=three_d_secure)
        txn_id = "txn_" + pi["id"].removeprefix("pi_")
        fee = round(pi["amount"] * 0.029) + 30
        self.objects[txn_id] = {
            "id": txn_id,
            "object": "balance_transaction",
            "amount": pi["amount"],
            "fee": fee,
            "net": pi["amount"] - fee,
            "currency": pi["currency"],
            "source": charge_id,
            "type": "charge",
        }
        self.objects[charge_id] = {
            "id": charge_id,
            "object": "charge",
            "payment_intent": pi["id"],
            "amount": pi["amount"],
            "currency": pi["currency"],
            "status": "succeeded",
            "created": int(time.time()),
            "amount_refunded": 0,
            "refunded": False,
            "disputed": False,
            "metadata": dict(pi.get("metadata") or {}),
            "balance_transaction": txn_id,
            "payment_method_details": {"type": "card", "card": details},
        }
        pi.update(
            status="succeeded",
            amount_received=pi["amount"],
            next_action=None,
            last_payment_error=None,
            latest_charge=charge_id,
        )
        self.attached[pi["payment_method"]] = pi["customer"]
        self._event("payment_intent.succeeded", pi)
        return dict(pi)

    def _decline(self, pi: dict[str, Any], decline: tuple[str, str, str]) -> Reply:
        code, decline_code, message = decline
        pi.update(status="requires_payment_method", next_action=None)
        pi["last_payment_error"] = {"type": "card_error", "code": code, "decline_code": decline_code}
        self._event("payment_intent.payment_failed", pi)
        status, body = error("card_error", code, message, 402)
        body["error"]["decline_code"] = decline_code
        body["error"]["payment_intent"] = dict(pi)
        return status, body

    def cancel_intent(self, intent_id: str, key: str | None) -> Reply:
        """A repeat of the same key returns the same cancellation."""
        if not key:
            return error("invalid_request_error", "idempotency_key_missing", "Key required.")
        return self._once(key, {"cancel": intent_id}, lambda: self._cancel_intent(intent_id))

    def _cancel_intent(self, intent_id: str) -> Reply:
        if not self.is_payment_intent(intent_id):
            return error("invalid_request_error", "resource_missing", "No such payment_intent", 404)
        pi = self.objects[intent_id]
        if pi["status"] not in ("requires_payment_method", "requires_confirmation"):
            return error("invalid_request_error", "payment_intent_unexpected_state", "Not unconfirmed")
        pi["status"] = "canceled"
        self._event("payment_intent.canceled", pi)
        return 200, dict(pi)

    def confirm_payment_intent(
        self, intent_id: str, params: dict[str, Any], idempotency_key: str | None = None
    ) -> Reply:
        """On-session confirm under one attempt's key (FEE-016); a repeat of the key replays."""
        if not idempotency_key:
            return error("invalid_request_error", "idempotency_key_missing", "Every confirm needs an Idempotency-Key.")
        scoped = {"confirm": intent_id, **params}
        if intent_id in self.confirm_faults:
            self._record_confirm(intent_id, idempotency_key, "unavailable")
            return error("api_error", "service_unavailable", "Stripe is temporarily unavailable", 503)
        reply = self._once(idempotency_key, scoped, lambda: self._confirm(intent_id, params))
        self._record_confirm(intent_id, idempotency_key, str(reply[1].get("status", "error")))
        return reply

    def _record_confirm(self, intent_id: str, key: str, outcome: str) -> None:
        """D-6341: record only a digest of the actual received key, never the key or card."""
        if self.is_payment_intent(intent_id):
            self.confirm_attempts.setdefault(intent_id, []).append({
                "payment_intent": intent_id,
                "idempotency_key_digest": hashlib.sha256(key.encode()).hexdigest(),
                "outcome": outcome,
            })

    def is_payment_intent(self, intent_id: str) -> bool:
        """Whether this fake has already persisted this intent."""
        return self.objects.get(intent_id, {}).get("object") == "payment_intent"

    def _confirm(self, intent_id: str, params: dict[str, Any]) -> Reply:
        pi = self.objects.get(intent_id)
        if pi is None or pi.get("object") != "payment_intent":
            return error("invalid_request_error", "resource_missing", "No such payment_intent", 404, "intent")
        method = params.get("payment_method")
        if method not in KNOWN_METHODS:
            return error("invalid_request_error", "resource_missing", "No such PaymentMethod", 400, "payment_method")
        if pi["status"] not in CONFIRMABLE:
            return error(
                "invalid_request_error", "payment_intent_unexpected_state", "This PaymentIntent cannot be confirmed."
            )
        pi["payment_method"] = method
        if method == THREE_D_SECURE:
            pi.update(status="requires_action", next_action={"type": "use_stripe_sdk"})
            self._event("payment_intent.requires_action", pi)
            return 200, dict(pi)
        decline = DECLINES.get(method)
        return (200, self._succeed(pi)) if decline is None else self._decline(pi, decline)

    def authenticate(self, intent_id: str, passed: bool, timestamp: int) -> Reply:
        """Stand-in only: the bank's 3-D Secure answer settles a requires_action intent and
        returns it with the signed delivery of the event it emitted."""
        pi = self.objects.get(intent_id)
        if pi is None or pi.get("object") != "payment_intent":
            return error("invalid_request_error", "resource_missing", "No such payment_intent", 404, "intent")
        if pi["status"] != "requires_action":
            return error(
                "invalid_request_error", "payment_intent_unexpected_state", "This PaymentIntent needs no approval."
            )
        authenticated = {"result": "authenticated", "version": "2.2.0"}
        status, body = (200, self._succeed(pi, authenticated)) if passed else self._decline(pi, AUTH_FAILED)
        payload, signature = self.webhook(self.events[-1], timestamp)
        settled = body if status == 200 else body["error"]["payment_intent"]
        return 200, {"payment_intent": settled, "payload": payload, "headers": {"stripe-signature": signature}}

    def detach_payment_method(
        self, method: str, params: dict[str, Any], idempotency_key: str | None = None
    ) -> Reply:
        """BIZ-051 (D-4749): `POST /v1/payment_methods/{pm}/detach`; a repeat of the key replays."""
        scoped = {"detach": method, **params}
        return self._once(idempotency_key, scoped, lambda: self._detach(method))

    def _detach(self, method: str) -> Reply:
        if method not in self.attached and method not in KNOWN_METHODS:
            return error(
                "invalid_request_error", "resource_missing", f"No such PaymentMethod: '{method}'", 404, "payment_method"
            )
        if self.attached.get(method) is None:
            return error(
                "invalid_request_error",
                "payment_method_unexpected_state",
                "The payment method you provided is not attached to a customer so detachment is impossible.",
            )
        self.attached[method] = None
        return self.fetch_payment_method(method)

    def fetch_payment_method(self, method: str) -> Reply:
        """FEE-011, D-6240: `GET /v1/payment_methods/{pm}`: the card with its fingerprint and the
        attached customer (null when none); an unknown ID is Stripe's 404 `resource_missing`."""
        if method not in CARDS:
            return error(
                "invalid_request_error", "resource_missing", f"No such PaymentMethod: '{method}'", 404, "payment_method"
            )
        customer = self.attached.get(method)
        return 200, {"id": method, "object": "payment_method", "type": "card", "card": card(method), "customer": customer}

    def create_refund(self, params: dict[str, Any], idempotency_key: str | None = None) -> Reply:
        return self._once(idempotency_key, params, lambda: self._refund(params))

    def list_refunds(self, intent: str | None, limit: int) -> Reply:
        """Newest first, filtered to the requested PaymentIntent."""
        refunds = [
            dict(row) for row in reversed(self.objects.values())
            if row["object"] == "refund" and (intent is None or row["payment_intent"] == intent)
        ]
        return 200, {"object": "list", "url": "/v1/refunds", "data": refunds[:limit], "has_more": len(refunds) > limit}

    def _refund(self, params: dict[str, Any]) -> Reply:
        pi = self.objects.get(str(params.get("payment_intent")))
        if pi is None or pi.get("object") != "payment_intent":
            return error("invalid_request_error", "resource_missing", "No such payment_intent", 400, "payment_intent")
        if self.objects.get(str(pi.get("latest_charge")), {}).get("disputed"):
            return error("invalid_request_error", "charge_disputed", "Charge is disputed")
        left = pi["amount_received"] - pi["amount_refunded"]
        amount = params.get("amount", left)
        if not isinstance(amount, int) or amount <= 0 or amount > left:
            return error(
                "invalid_request_error",
                "charge_already_refunded" if left == 0 else "parameter_invalid_integer",
                "Refund amount is greater than unrefunded amount on charge",
                400,
                "amount",
            )
        pi["amount_refunded"] += amount
        charge = self.objects.get(str(pi.get("latest_charge")))
        if charge is not None:
            charge.update(amount_refunded=pi["amount_refunded"], refunded=pi["amount_refunded"] == charge["amount"])
        refund = self._new(
            "re_", object="refund", payment_intent=pi["id"], amount=amount, currency="usd", status="succeeded",
            metadata=params.get("metadata", {}),
        )
        self._event("charge.refunded", pi)
        return 200, dict(refund)

    def open_dispute(self, payment_intent: str, inquiry: bool = False) -> dict[str, Any]:
        pi = self.objects[payment_intent]
        charge = self.objects.get(str(pi.get("latest_charge")))
        now = int(time.time())
        dispute = self._new(
            "dp_",
            object="dispute",
            payment_intent=payment_intent,
            charge=None if charge is None else charge["id"],
            amount=pi["amount"],
            currency=pi["currency"],
            reason="fraudulent",
            status="warning_needs_response" if inquiry else "needs_response",
            created=now,
            evidence={},
            evidence_details={"due_by": now + DUE_SECONDS, "has_evidence": False, "submission_count": 0},
        )
        if charge is not None and not inquiry:
            charge["disputed"] = True
        self._event("charge.dispute.created", dispute)
        return dict(dispute)

    def escalate_inquiry(self, intent: str, dispute_id: str) -> Reply:
        dispute = self.objects.get(dispute_id, {})
        if dispute.get("payment_intent") != intent or dispute.get("status") != "warning_needs_response":
            return error("invalid_request_error", "resource_missing", "No open inquiry", 404)
        dispute["status"] = "needs_response"
        if dispute["charge"] is not None:
            self.objects[dispute["charge"]]["disputed"] = True
        self._event("charge.dispute.updated", dispute)
        self._event("charge.dispute.funds_withdrawn", dispute)
        return 200, dict(dispute)

    def list_charges(self, created_gte: int, limit: int, starting_after: str | None, expand: bool) -> Reply:
        """Charges created at or after created_gte, newest first, one page after the cursor."""
        charges = [o for o in self.objects.values() if o.get("object") == "charge" and o["created"] >= created_gte]
        status, body = self._page("/v1/charges", charges, limit, starting_after)
        for charge in body["data"] if status == 200 and expand else []:
            charge["balance_transaction"] = dict(self.objects[charge["balance_transaction"]])
        return status, body

    def list_payment_intents(
        self, customer: str | None, created_gte: int, limit: int, starting_after: str | None
    ) -> Reply:
        """FEE-047 (D-7671): the customer's intents (every one without a customer) of any status,
        created at or after created_gte, newest first, one page after the cursor."""
        intents = [
            o
            for o in self.objects.values()
            if o.get("object") == "payment_intent" and customer in (None, o["customer"]) and o["created"] >= created_gte
        ]
        return self._page("/v1/payment_intents", intents, limit, starting_after)

    @staticmethod
    def _page(url: str, oldest_first: list[dict[str, Any]], limit: int, starting_after: str | None) -> Reply:
        """One list page, newest first, after the cursor; an unknown cursor is Stripe's 400."""
        rows = oldest_first[::-1]
        ids = [row["id"] for row in rows]
        if starting_after is not None:
            if starting_after not in ids:
                return error("invalid_request_error", "resource_missing", "No such object", 400, "starting_after")
            rows = rows[ids.index(starting_after) + 1 :]
        page = [dict(row) for row in rows[:limit]]
        return 200, {"object": "list", "url": url, "data": page, "has_more": len(rows) > limit}

    def fetch_charge(self, charge_id: str, expand: bool) -> Reply:
        """The stored charge object; `expand` swaps its balance transaction ID for the object."""
        charge = self.objects.get(charge_id)
        if charge is None or charge.get("object") != "charge":
            return error("invalid_request_error", "resource_missing", "No such charge", 404, "id")
        found = dict(charge)
        if expand:
            found["balance_transaction"] = dict(self.objects[found["balance_transaction"]])
        return 200, found

    def list_disputes(self, charge: str | None) -> Reply:
        data = [dict(o) for o in self.objects.values() if o.get("object") == "dispute" and charge in (None, o["charge"])]
        return 200, {"object": "list", "url": "/v1/disputes", "data": data[::-1][:LIST_MAX], "has_more": False}

    def update_dispute(self, dispute_id: str, params: dict[str, Any], idempotency_key: str | None = None) -> Reply:
        """Evidence fields and, with submit=true, the submission; a repeat of the key replays."""
        if not idempotency_key:
            return error("invalid_request_error", "idempotency_key_missing", "Every dispute update needs a key.")
        scoped = {"dispute": dispute_id, **params}
        return self._once(idempotency_key, scoped, lambda: self._update_dispute(dispute_id, params))

    def _update_dispute(self, dispute_id: str, params: dict[str, Any]) -> Reply:
        dispute = self.objects.get(dispute_id)
        if dispute is None or dispute.get("object") != "dispute":
            return error("invalid_request_error", "resource_missing", "No such dispute", 404, "dispute")
        if dispute["status"] not in OPEN_DISPUTE:
            return error("invalid_request_error", "dispute_already_submitted", "This dispute is no longer open.")
        evidence = params.get("evidence")
        dispute["evidence"].update(evidence if isinstance(evidence, dict) else {})
        details = dispute["evidence_details"]
        details["has_evidence"] = bool(dispute["evidence"])
        if params.get("submit") is True:
            details["submission_count"] += 1
            dispute["status"] = "under_review"
        self._event("charge.dispute.updated", dispute)
        return 200, dict(dispute)

    def list_events(self, event_type: str | None = None) -> Reply:
        data = [e for e in self.events if event_type in (None, e["type"])]
        return 200, {"object": "list", "data": data, "has_more": False}

    def webhook(self, event: dict[str, Any], timestamp: int) -> tuple[str, str]:
        payload = json.dumps(event, sort_keys=True)
        return payload, sign_payload(self.webhook_secret, payload, timestamp)
