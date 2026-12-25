"""TD-FEE-44: the stand-in's paged PaymentIntent list, in Stripe's shape (FEE-047, D-7671).

`GET /v1/payment_intents?customer=` lists that customer's intents of any status with their
metadata, newest first, filtered by `created[gte]`, paged by `limit` and `starting_after` with
`has_more`. The Rust read is `StripePayments::list_customer_intents`
(`app/adapters/src/intent_list.rs`). Fake data only.
"""

from __future__ import annotations

import json
import time
import urllib.error
import urllib.request
from collections.abc import Iterator
from typing import Any
from urllib.parse import urlencode

import pytest

from stand_ins import server


@pytest.fixture
def base() -> Iterator[str]:
    httpd = server.serve()
    yield f"http://127.0.0.1:{httpd.server_address[1]}"
    httpd.shutdown()
    httpd.server_close()


def call(base: str, method: str, path: str, form: dict[str, str] | None = None, key: str = "") -> Any:
    data = urlencode(form).encode() if form is not None else None
    headers = {"authorization": "Bearer sk_test_fake", **({"idempotency-key": key} if key else {})}
    req = urllib.request.Request(base + "/stripe/v1/" + path, data, headers, method=method)
    with urllib.request.urlopen(req, timeout=5) as resp:
        return json.loads(resp.read())


def customer(base: str, n: int) -> str:
    return call(base, "POST", "customers", {"metadata[business_id]": f"biz-fake-{n}"}, f"cus-{n}")["id"]


def unconfirmed(base: str, cus: str, pick: str) -> str:
    form = {"amount": "7500", "currency": "usd", "customer": cus, "confirm": "false", "metadata[pick_id]": pick}
    return call(base, "POST", "payment_intents", form, f"{pick}-intent")["id"]


def test_a_customers_intents_are_listed_with_their_pick(base: str) -> None:
    """TD-FEE-44 (FEE-047): only that customer's intents, newest first, with status and pick."""
    mine, other = customer(base, 1), customer(base, 2)
    first = unconfirmed(base, mine, "pick-fake-a")
    unconfirmed(base, other, "pick-fake-b")
    second = unconfirmed(base, mine, "pick-fake-c")
    page = call(base, "GET", f"payment_intents?customer={mine}&limit=100")
    assert (page["object"], page["url"], page["has_more"]) == ("list", "/v1/payment_intents", False)
    assert [(i["id"], i["status"], i["metadata"]["pick_id"]) for i in page["data"]] == [
        (second, "requires_payment_method", "pick-fake-c"),
        (first, "requires_payment_method", "pick-fake-a"),
    ]
    assert len(call(base, "GET", "payment_intents")["data"]) == 3


def test_the_intent_list_pages_and_filters(base: str) -> None:
    """TD-FEE-44 (FEE-047): the cursor walks every intent once; `created[gte]` cuts older ones."""
    mine = customer(base, 3)
    made = [unconfirmed(base, mine, f"pick-fake-{n}") for n in range(3)]
    seen, after = [], ""
    while True:
        page = call(base, "GET", f"payment_intents?customer={mine}&limit=2{after}")
        seen += [i["id"] for i in page["data"]]
        if not page["has_more"]:
            break
        after = f"&starting_after={seen[-1]}"
    assert seen == made[::-1]
    later = int(time.time()) + 3600
    assert call(base, "GET", f"payment_intents?customer={mine}&created[gte]={later}")["data"] == []
    with pytest.raises(urllib.error.HTTPError) as caught:
        call(base, "GET", f"payment_intents?customer={mine}&starting_after=pi_fake404")
    assert caught.value.code == 400
