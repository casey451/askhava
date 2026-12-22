"""The contract cases over HTTP against stand_ins/server.py (TD-SEC-13; SEC-032, AI-022, D-453, D-491..D-493).

Every case talks to a real socket on 127.0.0.1, the way the Rust adapters will. Fake data only.
"""

from __future__ import annotations

import base64
import http.client
import json
import urllib.error
import urllib.request
from collections.abc import Iterator
from datetime import UTC, datetime
from typing import Any
from urllib.parse import urlencode, urlsplit

import brand
import pytest

from stand_ins import ai, lob, resend, server, stripe, twilio

HOMEOWNER = "+19285550142"
OURS = twilio.VALID_FROM
AC = "AC" + "0" * 32
MSGS = f"/twilio/2010-04-01/Accounts/{AC}/Messages.json"
VERIFY = "/twilio/v2/Services/VA" + "0" * 32
TWILIO_AUTH = "Basic " + base64.b64encode(f"{AC}:fake-auth-token".encode()).decode()
LOB_AUTH = "Basic " + base64.b64encode(b"test_fake:").decode()
AI_HEADERS = {"x-api-key": "fake-ai-key", "anthropic-version": "2023-06-01"}
Reply = tuple[int, Any, dict[str, str]]


@pytest.fixture()
def base() -> Iterator[str]:
    srv = server.serve()
    yield f"http://127.0.0.1:{srv.server_address[1]}"
    srv.shutdown()
    srv.server_close()


def call(base: str, method: str, path: str, form: Any = None, body: Any = None, **headers: str) -> Reply:
    data = urlencode(form).encode() if form is not None else None
    if body is not None:
        data, headers = json.dumps(body).encode(), {**headers, "content-type": "application/json"}
    req = urllib.request.Request(base + path, data, {k.replace("_", "-"): v for k, v in headers.items()}, method=method)
    try:
        with urllib.request.urlopen(req, timeout=5) as resp:
            status, raw, got = resp.status, resp.read(), dict(resp.headers)
    except urllib.error.HTTPError as err:
        status, raw, got = err.code, err.read(), dict(err.headers)
    is_json = got.get("content-type") == "application/json" and raw
    return status, json.loads(raw) if is_json else raw, {k.lower(): v for k, v in got.items()}


def tw(base: str, method: str, path: str, form: Any = None, **headers: str) -> Reply:
    return call(base, method, path, form, authorization=TWILIO_AUTH, **headers)


def text_in(base: str, body: str, media: list[str] | None = None) -> dict[str, Any]:
    payload = {"from": HOMEOWNER, "to": OURS, "body": body, "media": media, "url": "https://example.com/sms"}
    reply: dict[str, Any] = call(base, "POST", "/_stand_in/twilio/inbound", body=payload)[1]
    return reply


def test_twilio_send_errors_and_auth_over_http(base: str) -> None:
    status, msg, _ = tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": "Ask Hava: hi"})
    assert status == 201 and msg["sid"].startswith("SM") and msg["status"] == "queued"
    status, err, _ = tw(base, "POST", MSGS, {"To": "+15005550004", "From": OURS, "Body": "x"})
    assert status == 400 and err["code"] == 21610 and set(err) == {"code", "message", "more_info", "status"}
    status, err, _ = call(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": "x"})
    assert status == 401 and err["code"] == 20003
    assert tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": ""})[1]["code"] == 21602
    assert tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": "+19285550199", "Body": "x"})[1]["code"] == 21606
    other = "Basic " + base64.b64encode(f"AC{'1' * 32}:token".encode()).decode()
    assert call(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": "x"}, authorization=other)[0] == 401


@pytest.mark.parametrize(
    ("to", "code"), [("+15005550001", 21211), ("+15005550002", 21612), ("+15005550003", 21408), ("+15005550009", 21614)]
)
def test_twilio_magic_numbers_over_http(base: str, to: str, code: int) -> None:
    status, err, _ = tw(base, "POST", MSGS, {"To": to, "From": OURS, "Body": "x"})
    assert (status, err["code"]) == (400, code)
    assert tw(base, "GET", MSGS)[1]["messages"] == []


def test_derived_key_and_sent_log_let_a_replay_skip_a_sent_text(base: str) -> None:
    """OPS-017 (D-491): the replay asks the sent log for the derived key before sending."""
    tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": "Ask Hava: a"}, x_askhava_message_key="job1:t1")
    found = tw(base, "GET", MSGS + "?MessageKey=job1:t1")[1]["messages"]
    assert [m["body"] for m in found] == ["Ask Hava: a"]
    assert tw(base, "GET", MSGS + "?MessageKey=job1:t2")[1]["messages"] == []
    assert len(tw(base, "GET", MSGS + "?To=" + HOMEOWNER.replace("+", "%2B"))[1]["messages"]) == 1


def test_provider_optout_file_is_con_030() -> None:
    settings = twilio.OPTOUT_SETTINGS
    assert settings["opt_out"]["keywords"] == [
        *("stop", "stopall", "unsubscribe", "cancel", "end", "revoke", "optout", "quit"),
        *("parar", "alto", "cancelar", "baja"),
    ]
    assert settings["opt_in"]["keywords"] == ["start", "unstop"] and "YES" not in twilio.OPT_IN
    assert settings["opt_out"]["reply"]["en"].startswith(brand.fill("{brand_short}: You're unsubscribed."))
    assert settings["opt_out"]["reply"]["es"].startswith(brand.fill("{brand_short}: Se canceló su suscripción.", True))


def test_spanish_opt_out_gets_the_spanish_reply_and_yes_resubscribes_nothing(base: str) -> None:
    """CON-030 (D-492): the fake Twilio matches the file's words and replies from the file."""
    params = text_in(base, " Baja ")["params"]
    assert params["OptOutType"] == "STOP"
    replies = tw(base, "GET", MSGS + "?Direction=outbound-reply")[1]["messages"]
    assert [(m["body"], m["direction"]) for m in replies] == [
        (twilio.OPTOUT_SETTINGS["opt_out"]["reply"]["es"], "outbound-reply")
    ]
    assert tw(base, "GET", MSGS)[1]["messages"] == []
    assert tw(base, "GET", MSGS + "?To=" + HOMEOWNER.replace("+", "%2B"))[1]["messages"] == []
    assert "OptOutType" not in text_in(base, "yes")["params"]
    assert tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": "x"})[1]["code"] == 21610
    assert text_in(base, "UNSTOP")["params"]["OptOutType"] == "START"
    assert tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": "x"})[0] == 201


def test_yes_from_an_opted_out_number_gets_no_provider_reply(base: str) -> None:
    """CON-030 (D-492): YES is no keyword, so the provider sends nothing back and the block stays."""
    text_in(base, "STOP")
    params = text_in(base, "yes")["params"]
    replies = tw(base, "GET", MSGS + "?Direction=outbound-reply")[1]["messages"]
    assert "OptOutType" not in params and len(replies) == 1
    assert replies[0]["body"] == twilio.OPTOUT_SETTINGS["opt_out"]["reply"]["en"]


def test_picture_text_media_can_be_fetched_then_deleted(base: str) -> None:
    """D-492: NumMedia and MediaUrl{n} arrive signed; DELETE removes the stored picture."""
    reply = text_in(base, "my sink", ["image/jpeg"])
    params = reply["params"]
    assert params["NumMedia"] == "1" and params["MediaContentType0"] == "image/jpeg"
    assert twilio.validate_signature("fake-auth-token", "https://example.com/sms", params, reply["signature"])
    path = params["MediaUrl0"].removeprefix(base)
    got = tw(base, "GET", path)
    assert got[:2] == (200, b"fake-image-bytes") and got[2]["content-type"] == "image/jpeg"
    status, meta, headers = tw(base, "GET", path + ".json")
    assert status == 200 and headers["content-type"] == "application/json"
    assert meta["content_type"] == "image/jpeg" and meta["parent_sid"] == params["MessageSid"]
    assert path.endswith(meta["sid"]) and meta["uri"] == path.removeprefix("/twilio") + ".json"
    assert tw(base, "DELETE", path + ".json")[0] == 204
    assert tw(base, "GET", path + ".json")[0] == 404
    assert tw(base, "GET", path)[0] == 404 and tw(base, "DELETE", path)[0] == 404


def test_media_url_uses_the_server_address_not_the_host_header(base: str) -> None:
    payload = {"from": HOMEOWNER, "to": OURS, "body": "", "media": ["image/png"], "url": "https://example.com/sms"}
    reply = call(base, "POST", "/_stand_in/twilio/inbound", body=payload, host="attacker.example")[1]
    assert reply["params"]["MediaUrl0"].startswith(base + "/twilio/")
    assert tw(base, "GET", reply["params"]["MediaUrl0"].removeprefix(base))[2]["content-type"] == "image/png"
    again = call(base, "POST", "/_stand_in/twilio/inbound", body=payload)[1]["params"]
    assert again["MediaUrl0"].rsplit("/", 1)[1] != reply["params"]["MediaUrl0"].rsplit("/", 1)[1]
    assert twilio.validate_signature("fake-auth-token", "https://example.com/sms", reply["params"], reply["signature"])


def test_verify_and_voice_session_over_http(base: str) -> None:
    assert tw(base, "POST", VERIFY + "/Verifications", {"To": HOMEOWNER, "Channel": "sms"})[0] == 201
    code = call(base, "GET", "/_stand_in/twilio/code?to=" + HOMEOWNER.replace("+", "%2B"))[1]["code"]
    checked = tw(base, "POST", VERIFY + "/VerificationCheck", {"To": HOMEOWNER, "Code": code})[1]
    assert checked["status"] == "approved"
    calls = f"/twilio/2010-04-01/Accounts/{AC}/Calls"
    status, opened, _ = tw(base, "POST", calls + ".json", {"To": HOMEOWNER, "From": OURS, "Twiml": "<Response/>"})
    assert status == 201 and tw(base, "GET", calls + ".json?Status=queued")[1]["calls"] == [opened]
    assert tw(base, "POST", f"{calls}/{opened['sid']}.json", {"Status": "completed"})[1]["status"] == "completed"
    assert tw(base, "GET", calls + ".json?Status=queued")[1]["calls"] == []


def test_verify_wrong_code_and_attempt_limit_over_http(base: str) -> None:
    tw(base, "POST", VERIFY + "/Verifications", {"To": HOMEOWNER, "Channel": "sms"})
    for _ in range(twilio.MAX_CHECK_ATTEMPTS):
        status, wrong, _ = tw(base, "POST", VERIFY + "/VerificationCheck", {"To": HOMEOWNER, "Code": "x"})
        assert (status, wrong["status"], wrong["valid"]) == (200, "pending", False)
    status, err, _ = tw(base, "POST", VERIFY + "/VerificationCheck", {"To": HOMEOWNER, "Code": "x"})
    assert (status, err["code"]) == (429, 60202)
    assert tw(base, "POST", VERIFY + "/Verifications", {"To": "928", "Channel": "sms"})[1]["code"] == 60200


HOOK = "https://hooks.example.test/webhooks/twilio/status"


def test_status_callback_control(base: str) -> None:
    """TD-TXT-36 (TXT-013, SEC-016, D-2761): the callback is aimed at the create's StatusCallback
    and signed over that URL; a message created without one gets 409 and no callback."""
    form = {"To": HOMEOWNER, "From": OURS, "Body": "hi", "StatusCallback": HOOK}
    sid = tw(base, "POST", MSGS, form)[1]["sid"]
    status, got, _ = call(base, "POST", "/_stand_in/twilio/status", body={"sid": sid, "status": "delivered"})
    assert status == 200 and got["url"] == HOOK
    assert got["params"] == {"MessageSid": sid, "MessageStatus": "delivered", "To": HOMEOWNER, "From": OURS}
    assert twilio.validate_signature("fake-auth-token", HOOK, got["params"], got["signature"])
    bare = tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": "hi"})[1]["sid"]
    status, refused, _ = call(base, "POST", "/_stand_in/twilio/status", body={"sid": bare, "status": "failed"})
    assert status == 409 and "params" not in refused
    assert tw(base, "GET", MSGS.removesuffix(".json") + f"/{bare}.json")[1]["status"] == "queued"


def test_td_txt_36_list_filters_from_and_date_sent_over_http() -> None:
    """TD-TXT-36 (OPS-017, D-2764): Twilio's From, DateSent, DateSent< and DateSent> list filters."""
    state = server.StandIns()
    srv = server.serve(state=state)
    base = f"http://127.0.0.1:{srv.server_address[1]}"
    try:
        for day in (10, 11, 12):
            state.twilio.clock = lambda day=day: datetime(2026, 11, day, 0, 0, 5, tzinfo=UTC)
            tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": OURS, "Body": f"Ask Hava: fake {day}"})

        def bodies(query: str) -> list[str]:
            return [m["body"][-2:] for m in tw(base, "GET", f"{MSGS}?{query}")[1]["messages"]]

        assert bodies("DateSent=2026-11-11") == ["11"]
        assert bodies("DateSent%3E=2026-11-11") == ["11", "12"]
        assert bodies("DateSent<=2026-11-11&From=%2B15005550006") == ["10", "11"]
        assert bodies("From=%2B19285550199") == []
        assert tw(base, "GET", f"{MSGS}?DateSent=11-11-2026")[0] == 400
        assert tw(base, "GET", f"{MSGS}?DateSent=2026-11-11&DateSent%3C=2026-11-12")[0] == 400
    finally:
        srv.shutdown()
        srv.server_close()


def stripe_post(base: str, kind: str, form: dict[str, Any], key: str = "", auth: str = "sk_test_fake") -> Reply:
    extra = {"idempotency_key": key} if key else {}
    return call(base, "POST", f"/stripe/v1/{kind}", form, authorization=f"Bearer {auth}", **extra)


def test_stripe_charge_idempotency_decline_and_live_key(base: str) -> None:
    cus = stripe_post(base, "customers", {"email": "canary@example.com", "metadata[ref]": "t1"})[1]
    assert cus["id"].startswith("cus_") and cus["metadata"] == {"ref": "t1"}
    pay = {"amount": "7500", "currency": "usd", "customer": cus["id"], "payment_method": "pm_card_visa"}
    first = stripe_post(base, "payment_intents", pay, "pick-1")
    assert first[0] == 200 and first[1]["amount_received"] == 7500
    assert stripe_post(base, "payment_intents", pay, "pick-1")[1] == first[1]
    status, err, _ = stripe_post(base, "payment_intents", {**pay, "amount": "2500"}, "pick-1")
    assert status == 400 and err["error"]["type"] == "idempotency_error"
    status, err, _ = stripe_post(base, "payment_intents", {**pay, "payment_method": "pm_card_chargeDeclined"})
    assert status == 402 and err["error"]["decline_code"] == "generic_decline"
    fetched = call(base, "GET", f"/stripe/v1/payment_intents/{first[1]['id']}", authorization="Bearer sk_test_fake")
    assert fetched[1] == first[1]
    events = call(base, "GET", "/stripe/v1/events?type=payment_intent.succeeded", authorization="Bearer sk_test_fake")
    assert len(events[1]["data"]) == 1
    assert stripe_post(base, "customers", {}, auth="sk_live_fake")[0] == 401
    seti = stripe_post(base, "setup_intents", {"customer": cus["id"]})[1]
    got = call(base, "GET", f"/stripe/v1/setup_intents/{seti['id']}", authorization="Bearer sk_test_fake")
    assert seti["id"].startswith("seti_") and got[:2] == (200, seti)


def test_stripe_dispute_and_signed_webhook_controls(base: str) -> None:
    """A dispute and a signed delivery are reachable over HTTP (SEC-016, FEE-026; D-561)."""
    cus = stripe_post(base, "customers", {})[1]
    pay = {"amount": "7500", "currency": "usd", "customer": cus["id"], "payment_method": "pm_card_visa"}
    pi = stripe_post(base, "payment_intents", pay)[1]
    dispute = call(base, "POST", "/_stand_in/stripe/disputes", body={"payment_intent": pi["id"]})[1]
    assert dispute["id"].startswith("dp_") and dispute["status"] == "needs_response"
    assert call(base, "POST", "/_stand_in/stripe/disputes", body={"payment_intent": "pi_none"})[0] == 404
    events = call(base, "GET", "/stripe/v1/events?type=charge.dispute.created", authorization="Bearer sk_test_fake")
    event = events[1]["data"][0]
    signed = call(base, "POST", "/_stand_in/stripe/webhook", body={"id": event["id"], "timestamp": 1_800_000_000})[1]
    assert json.loads(signed["payload"]) == event
    header = signed["headers"]["stripe-signature"]
    assert stripe.verify_signature("whsec_fake", signed["payload"], header, 1_800_000_000)
    assert not stripe.verify_signature("whsec_fake", signed["payload"], header, 1_800_000_000 + 301)
    assert not stripe.verify_signature("whsec_fake", signed["payload"] + " ", header, 1_800_000_000)
    assert not stripe.verify_signature("whsec_other", signed["payload"], header, 1_800_000_000)
    assert call(base, "POST", "/_stand_in/stripe/webhook", body={"id": "evt_none"})[0] == 400


def test_stripe_every_event_and_intent_says_test_mode(base: str) -> None:
    """Every emitted event and every created or fetched intent carries `livemode: false`, as real
    test-mode Stripe does; the app's envelope and release check need it (D-3862, D-3869)."""
    cus = stripe_post(base, "customers", {})[1]
    pay = {"amount": "2500", "currency": "usd", "customer": cus["id"]}
    paid = stripe_post(base, "payment_intents", {**pay, "payment_method": "pm_card_visa"})[1]
    declined = stripe_post(base, "payment_intents", {**pay, "payment_method": "pm_card_chargeDeclined"})[1]
    unconfirmed = stripe_post(base, "payment_intents", {**pay, "confirm": "false"})[1]
    held_id = stripe_post(base, "payment_intents", {**pay, "confirm": "false"})[1]["id"]
    method = {"payment_method": "pm_card_authenticationRequired"}
    held = stripe_post(base, f"payment_intents/{held_id}/confirm", method, "attempt-1")[1]
    step = f"/stripe/v1/payment_intents/{held['id']}/stand_in_authenticate"
    passed = call(base, "POST", step, {"result": "pass"}, authorization="Bearer sk_test_fake")[1]
    dispute = call(base, "POST", "/_stand_in/stripe/disputes", body={"payment_intent": paid["id"]})[1]
    assert stripe_post(base, f"disputes/{dispute['id']}", {"evidence[product_description]": "fake"}, "dp-1")[0] == 200
    assert stripe_post(base, "refunds", {"payment_intent": paid["id"]})[0] == 200
    fetched = [
        call(base, "GET", f"/stripe/v1/payment_intents/{pi['id']}", authorization="Bearer sk_test_fake")[1]
        for pi in (paid, held, unconfirmed)
    ]
    intents = [paid, declined["error"]["payment_intent"], held, unconfirmed, passed["payment_intent"], *fetched]
    assert [pi["livemode"] for pi in intents] == [False] * len(intents)
    events = call(base, "GET", "/stripe/v1/events", authorization="Bearer sk_test_fake")[1]["data"]
    kinds = {e["type"] for e in events}
    assert kinds == {
        "payment_intent.succeeded",
        "payment_intent.payment_failed",
        "payment_intent.requires_action",
        "charge.refunded",
        "charge.dispute.created",
        "charge.dispute.updated",
    }
    assert [e["livemode"] for e in events] == [False] * len(events)
    assert json.loads(passed["payload"])["livemode"] is False


def test_resend_test_addresses_give_signed_webhooks(base: str) -> None:
    """bounced@resend.dev drives email.bounced; each delivery is Svix-signed with its own id (D-561)."""
    mail = {"from": "Ask Hava <jobs@example.com>", "to": ["bounced@resend.dev"], "subject": "Hi", "text": "Hello"}
    sent = call(base, "POST", "/resend/emails", body=mail, authorization="Bearer re_stand_in_fake")[1]
    hooks = call(base, "POST", "/_stand_in/resend/webhooks", body={"email_id": sent["id"], "timestamp": 1_800_000_000})
    deliveries = hooks[1]["webhooks"]
    assert [json.loads(d["payload"])["type"] for d in deliveries] == ["email.sent", "email.bounced"]
    assert len({d["headers"]["svix-id"] for d in deliveries}) == 2
    for d in deliveries:
        h = d["headers"]
        assert resend.verify(resend.DEFAULT_SECRET, h["svix-id"], int(h["svix-timestamp"]), d["payload"],
                             h["svix-signature"])


def test_lob_tracking_advance_and_signed_webhooks(base: str) -> None:
    """A letter walks its tracking steps on demand; each event comes signed (D-561)."""
    address = {"name": "Zelda Canary", "address_line1": "1 Test Way", "address_city": "Lake Havasu City",
               "address_state": "AZ", "address_zip": "86403"}
    letter = {"to": address, "from": {**address, "name": "Ask Hava"}, "file": "<html>000000</html>", "color": False}
    made = call(base, "POST", "/lob/v1/letters", body=letter, authorization=LOB_AUTH)[1]
    steps = [call(base, "POST", "/_stand_in/lob/advance", body={"id": made["id"]})[1]["event"] for _ in range(4)]
    assert steps == list(lob.TRACKING[1:])
    assert call(base, "POST", "/_stand_in/lob/advance", body={"id": made["id"]})[0] == 400
    fetched = call(base, "GET", f"/lob/v1/letters/{made['id']}", authorization=LOB_AUTH)[1]
    assert [e["name"] for e in fetched["tracking_events"]] == list(lob.TRACKING)
    hooks = call(base, "POST", "/_stand_in/lob/webhooks", body={"id": made["id"], "timestamp": 1_800_000_000})[1]
    assert len(hooks["webhooks"]) == len(lob.TRACKING)
    for d in hooks["webhooks"]:
        h = d["headers"]
        assert lob.verify("fake-lob-secret", h["lob-signature-timestamp"], d["payload"], h["lob-signature"])


@pytest.mark.parametrize(
    ("path", "headers"),
    [("/resend/emails", {"authorization": "Bearer re_looks_real"}),
     ("/anthropic/v1/messages", {"x_api_key": "sk-ant-fake", "anthropic_version": "2023-06-01"}),
     ("/lob/v1/letters", {"authorization": "Basic " + base64.b64encode(b"live_fake:").decode()})],
)
def test_real_looking_keys_are_refused(base: str, path: str, headers: dict[str, str]) -> None:
    """Only stand-in credentials pass (D-557, D-561): a real key in a setting gets the vendor's 401."""
    assert call(base, "POST", path, body={}, **headers)[0] == 401


def resend_post(base: str, mail: dict[str, Any], once: str = "") -> Reply:
    extra = {"idempotency_key": once} if once else {}
    return call(base, "POST", "/resend/emails", body=mail, authorization="Bearer re_stand_in_fake", **extra)


def test_resend_send_idempotency_and_errors(base: str) -> None:
    mail = {"from": "Ask Hava <jobs@example.com>", "to": ["canary@example.com"], "subject": "Hi", "text": "Hello"}
    one = resend_post(base, mail, "email-1")
    assert one[0] == 200 and len(one[1]["id"]) == 36
    again = resend_post(base, mail, "email-1")
    assert again[1] == one[1]
    other = resend_post(base, {**mail, "subject": "B"}, "email-1")
    assert other[0] == 409 and other[1]["name"] == "invalid_idempotent_request"
    assert resend_post(base, {**mail, "to": []})[0] == 422
    bad = resend_post(base, {**mail, "to": ["not-an-address"]})
    assert bad[0] == 422 and bad[1]["name"] == "invalid_parameter"
    assert call(base, "POST", "/resend/emails", body=mail)[1]["statusCode"] == 401


def lob_post(base: str, letter: dict[str, Any], once: str = "") -> Reply:
    extra = {"idempotency_key": once} if once else {}
    return call(base, "POST", "/lob/v1/letters", body=letter, authorization=LOB_AUTH, **extra)


def test_lob_letter_idempotency_and_errors(base: str) -> None:
    address = {"name": "Zelda Canary", "address_line1": "1 Test Way", "address_city": "Lake Havasu City",
               "address_state": "AZ", "address_zip": "86403"}
    letter = {"to": address, "from": {**address, "name": "Ask Hava"}, "file": "<html>000000</html>", "color": False}
    status, made, _ = lob_post(base, letter, "letter-1")
    assert status == 200 and made["id"].startswith("ltr_")
    assert lob_post(base, letter, "letter-1")[1] == made
    clash = lob_post(base, {**letter, "color": True}, "letter-1")
    assert clash[0] == 409
    assert lob_post(base, {**letter, "file": ""})[0] == 422
    missing = lob_post(base, {**letter, "to": {**address, "address_zip": ""}})
    assert missing[0] == 422 and missing[1]["error"]["message"] == "to.address_zip is required"
    assert call(base, "GET", f"/lob/v1/letters/{made['id']}", authorization=LOB_AUTH)[1] == made
    assert call(base, "POST", "/lob/v1/letters", body=letter)[0] == 401


def ask(base: str, body: dict[str, Any], **headers: str) -> Reply:
    return call(base, "POST", "/anthropic/v1/messages", body=body, **AI_HEADERS, **headers)


READ = {"model": "stand-in", "max_tokens": 512,
        "output_config": {"format": {"type": "json_schema", "schema": ai.SCHEMA}},
        "messages": [{"role": "user", "content": [{"type": "text", "text": "<request>my sink leaks today</request>"}]}]}


def test_ai_reading_over_http_validates_against_the_schema(base: str) -> None:
    """AI-022 (D-492): the reading carries both confidences and no rental field."""
    status, msg, _ = ask(base, READ)
    assert status == 200 and msg["type"] == "message" and msg["stop_reason"] == "end_turn"
    reading = ai.validate(json.loads(msg["content"][0]["text"]))
    assert "rental" not in reading and reading["trade"] == "plumbing_repair" and reading["urgent"] is True
    assert 0 <= reading["trade_confidence"] <= 1 and 0 <= reading["job_type_confidence"] <= 1
    assert ask(base, {**READ, "tools": [{"name": "send_text"}]})[1]["error"]["type"] == "invalid_request_error"
    assert call(base, "POST", "/anthropic/v1/messages/count_tokens", body=READ, **AI_HEADERS)[1]["input_tokens"] > 0
    assert call(base, "POST", "/anthropic/v1/messages", body=READ, x_api_key="k")[0] == 400
    assert call(base, "POST", "/anthropic/v1/messages", body=READ)[0] == 401


@pytest.mark.parametrize(
    ("fault", "status", "kind"),
    [("500", 500, "api_error"), ("504", 504, "timeout_error"), ("529", 529, "overloaded_error"),
     ("429", 429, "rate_limit_error"), ("429-retry-after", 429, "rate_limit_error"),
     ("400-spend-limit", 400, "invalid_request_error"), ("401", 401, "authentication_error"),
     ("403", 403, "permission_error")],
)
def test_ai_fault_modes(base: str, fault: str, status: int, kind: str) -> None:
    """TD-AI-14 (AI-023, D-493): each fault comes back in the API's error envelope."""
    got, body, headers = ask(base, READ, x_stand_in_fault=fault)
    assert (got, body["type"], body["error"]["type"]) == (status, "error", kind)
    assert headers.get("retry-after") == ("3" if fault == "429-retry-after" else None)


def test_ai_refusal_max_tokens_and_planted_outputs(base: str) -> None:
    """TD-AI-14 and TD-AI-10 (AI-021, AI-023, D-493)."""
    assert ask(base, READ, x_stand_in_fault="refusal")[1]["stop_reason"] == "refusal"
    cut = ask(base, READ, x_stand_in_fault="max_tokens")[1]
    assert cut["stop_reason"] == "max_tokens"
    with pytest.raises(json.JSONDecodeError):
        json.loads(cut["content"][0]["text"])
    plain = {**READ, "output_config": None}
    planted = {p: ask(base, plain, x_stand_in_plant=p)[1]["content"][0]["text"] for p in ai.PLANTS}
    assert "cannabis" in planted["restricted-word"] and "https://" in planted["url"] and len(planted["long"]) == 600
    assert ask(base, plain)[1]["content"][0]["text"] == "<request>my sink leaks today</request>"


@pytest.mark.parametrize("header", [{"x_stand_in_fault": "503"}, {"x_stand_in_plant": "nothing"}])
def test_unknown_fault_or_plant_is_a_400_not_a_normal_reply(base: str, header: dict[str, str]) -> None:
    """D-493: a typo in a fault or plant name never passes as a normal reply."""
    status, body, _ = ask(base, READ, **header)
    assert (status, body["type"], body["error"]["type"]) == (400, "error", "invalid_request_error")


@pytest.mark.parametrize("content", [["hi"], [{"type": "text", "text": 7}], None, 5])
@pytest.mark.parametrize("path", ["/anthropic/v1/messages", "/anthropic/v1/messages/count_tokens"])
def test_malformed_ai_content_gets_the_api_400_not_a_dropped_connection(base: str, path: str, content: Any) -> None:
    """A content list holding a non-object (or a non-text part) is the API's 400, not a crash."""
    body = {**READ, "messages": [{"role": "user", "content": content}]}
    status, reply, _ = call(base, "POST", path, body=body, **AI_HEADERS)
    assert (status, reply["type"], reply["error"]["type"]) == (400, "error", "invalid_request_error")
    assert call(base, "POST", path, body={**READ, "messages": ["hi"]}, **AI_HEADERS)[0] == 400


def test_unknown_route_and_bad_body(base: str) -> None:
    assert call(base, "GET", "/twilio/nothing")[0] == 404
    bad = call(base, "POST", "/_stand_in/twilio/inbound", body={"to": OURS})
    assert bad[0] == 400 and "KeyError" in bad[1]["error"]


@pytest.mark.parametrize("length", ["-1", "abc", "1.5"])
def test_invalid_content_length_is_400(base: str, length: str) -> None:
    conn = http.client.HTTPConnection(urlsplit(base).netloc, timeout=5)
    conn.putrequest("POST", "/_stand_in/twilio/status")
    conn.putheader("content-length", length)
    conn.endheaders()
    resp = conn.getresponse()
    assert resp.status == 400 and "ValueError" in json.loads(resp.read())["error"]
    conn.close()


# T915 (INT-044, SEC-041): synthetic MMS contract; fake data only.
@pytest.fixture()
def picture_server() -> Iterator[tuple[str, server.StandIns]]:
    """Expose the real HTTP fixture and its state for atomicity assertions."""
    state = server.StandIns()
    srv = server.serve(state=state)
    try:
        yield f"http://127.0.0.1:{srv.server_address[1]}", state
    finally:
        srv.shutdown()
        srv.server_close()


def picture_payload(**changes: Any) -> dict[str, Any]:
    """Return a signed-webhook request containing only synthetic data."""
    return {"from": HOMEOWNER, "to": OURS, "body": "fixture", "media": ["image/png"],
            "url": "https://example.com/sms", "picture_fixture": True, **changes}


def picture_in(base: str, **changes: Any) -> dict[str, Any]:
    """Request the new explicit fixture mode through the HTTP control."""
    status, reply, _ = call(base, "POST", "/_stand_in/twilio/inbound", body=picture_payload(**changes),
                            host="attacker.example")
    assert status == 200
    return reply


def png_rows(raw: bytes) -> bytes:
    """Validate every chunk CRC and the complete non-interlaced RGB scanline stream."""
    import struct
    import zlib

    assert raw[:8] == b"\x89PNG\r\n\x1a\n"
    pos, kinds, data = 8, [], bytearray()
    while pos < len(raw):
        assert pos + 12 <= len(raw)
        size = struct.unpack_from(">I", raw, pos)[0]
        end = pos + 12 + size
        assert end <= len(raw)
        kind, chunk = raw[pos + 4:pos + 8], raw[pos + 8:end - 4]
        assert zlib.crc32(kind + chunk) & 0xffffffff == struct.unpack_from(">I", raw, end - 4)[0]
        kinds.append(kind)
        if kind == b"IHDR":
            assert struct.unpack(">IIBBBBB", chunk) == (640, 480, 8, 2, 0, 0, 0)
        elif kind == b"IDAT":
            data.extend(chunk)
        elif kind == b"IEND":
            assert not chunk and end == len(raw)
        pos = end
    assert kinds[0] == b"IHDR" and kinds[-1] == b"IEND"
    assert kinds.count(b"IHDR") == kinds.count(b"IEND") == 1 and b"IDAT" in kinds
    decoder = zlib.decompressobj()
    rows = decoder.decompress(data) + decoder.flush()
    assert decoder.eof and not decoder.unused_data
    assert len(rows) == 480 * (1 + 640 * 3)
    assert all(rows[n] <= 4 for n in range(0, len(rows), 1921))
    return rows


def picture_path(params: dict[str, str], n: int) -> str:
    """Validate exact canonical IDs before mapping to the local authenticated API."""
    import re

    sid = params["MessageSid"]
    assert re.fullmatch(r"MM[0-9a-fA-F]{32}", sid)
    assert params["AccountSid"] == AC
    prefix = f"https://api.twilio.com/2010-04-01/Accounts/{AC}/Messages/{sid}/Media/"
    url = params[f"MediaUrl{n}"]
    assert url.startswith(prefix) and re.fullmatch(r"ME[0-9a-fA-F]{32}", url[len(prefix):])
    assert params[f"MediaContentType{n}"] == "image/png"
    return "/twilio" + url.removeprefix("https://api.twilio.com")


def test_t915_opt_in_png_signed(base: str) -> None:
    """The final canonical params are signed; actual PNG bytes are deterministic."""
    reply = picture_in(base)
    params = reply["params"]
    assert params["NumMedia"] == "1"
    path = picture_path(params, 0)
    assert twilio.validate_signature("fake-auth-token", picture_payload()["url"], params, reply["signature"])
    for field in ("MediaUrl0", "MediaContentType0", "NumMedia", "Body"):
        changed = {**params, field: params[field] + "x"}
        assert not twilio.validate_signature("fake-auth-token", picture_payload()["url"], changed, reply["signature"])
    status, raw, headers = tw(base, "GET", path)
    assert status == 200 and headers["content-type"] == "image/png"
    png_rows(raw)
    again = picture_path(picture_in(base, body="different")["params"], 0)
    assert again != path and tw(base, "GET", again)[:2] == (200, raw)


def test_t915_opt_in_multi_and_auth(base: str) -> None:
    """Unique media, local metadata and auth; deletion affects only the selected image."""
    params = picture_in(base, media=["image/png", "image/png"])["params"]
    assert params["NumMedia"] == "2"
    paths = [picture_path(params, n) for n in range(2)]
    assert paths[0] != paths[1]
    for path in paths:
        png_rows(tw(base, "GET", path)[1])
        status, meta, _ = tw(base, "GET", path + ".json")
        assert status == 200 and meta["content_type"] == "image/png"
        assert meta["parent_sid"] == params["MessageSid"] and path.endswith(meta["sid"])
        assert meta["uri"] == path.removeprefix("/twilio") + ".json"
        for suffix in ("", ".json"):
            assert call(base, "GET", path + suffix)[0] == 401
            assert call(base, "GET", path + suffix, authorization=LOB_AUTH)[0] == 401
        assert call(base, "DELETE", path + ".json")[0] == 401
    assert tw(base, "DELETE", paths[0] + ".json")[0] == 204
    assert tw(base, "GET", paths[0])[0] == tw(base, "GET", paths[0] + ".json")[0] == 404
    assert tw(base, "GET", paths[1])[0] == 200


def picture_state(state: server.StandIns) -> Any:
    """Snapshot all mutable inbound, media and provider opt-out state."""
    from copy import deepcopy

    t = state.twilio
    with state.lock:
        return deepcopy((t.received, t.inbound, t.media, t.media_types, t.media_count,
                         t.messages, t.replies, t.opted_out))


@pytest.mark.parametrize("changes", [
    {"picture_fixture": "true"}, {"picture_fixture": 1}, {"picture_fixture": None},
    {"media": None}, {"media": []}, {"media": "image/png"}, {"media": {}},
    {"media": ["image/jpeg"]}, {"media": ["image/png", "image/jpeg"]}, {"media": [None]},
])
@pytest.mark.parametrize("word", ["STOP", "START"])
def test_t915_malformed_no_mutation(picture_server: tuple[str, server.StandIns], changes: dict[str, Any], word: str) -> None:
    """Malformed opt-in is atomic even for opt-out/opt-in keywords."""
    base, state = picture_server
    if word == "START":
        text_in(base, "STOP")
    before = picture_state(state)
    status, _, _ = call(base, "POST", "/_stand_in/twilio/inbound", body=picture_payload(body=word, **changes))
    assert status == 400
    assert picture_state(state) == before


def test_t915_missing_media_no_mutation(picture_server: tuple[str, server.StandIns]) -> None:
    """An explicit opt-in without a media field cannot create an inbound message."""
    base, state = picture_server
    payload = picture_payload(body="STOP")
    del payload["media"]
    before = picture_state(state)
    assert call(base, "POST", "/_stand_in/twilio/inbound", body=payload)[0] == 400
    assert picture_state(state) == before


@pytest.mark.parametrize("media", [None, ["image/jpeg"], ["image/png"]])
def test_t915_explicit_false_keeps_legacy(media: list[str] | None) -> None:
    """On fresh servers, omitted and false have identical legacy fields and bytes."""
    results = []
    for explicit in (False, True):
        srv = server.serve()
        base = f"http://127.0.0.1:{srv.server_address[1]}"
        try:
            payload = picture_payload(media=media, body="STOP")
            if explicit:
                payload["picture_fixture"] = False
            else:
                del payload["picture_fixture"]
            status, reply, _ = call(base, "POST", "/_stand_in/twilio/inbound", body=payload)
            assert status == 200
            params = reply["params"]
            assert twilio.validate_signature("fake-auth-token", payload["url"], params, reply["signature"])
            assert params["OptOutType"] == "STOP"
            if media:
                assert params["MediaUrl0"].startswith(base + "/twilio/")
                path = params["MediaUrl0"].removeprefix(base)
                assert tw(base, "GET", path)[:2] == (200, b"fake-image-bytes")
                params = {**params, "MediaUrl0": path}
            results.append(params)
            assert text_in(base, "START")["params"]["OptOutType"] == "START"
        finally:
            srv.shutdown()
            srv.server_close()
    assert results[0] == results[1]
