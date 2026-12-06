"""The fake Twilio accepts the fake business sending number as a second From (D-6694, D-6317).

Fake numbers only: `+12025550199` is the e2e keyed binary's `ASKHAVA_BUSINESS_NUMBER`; every other
From, the near misses included, still answers 21606.
"""

from __future__ import annotations

import pytest

from stand_ins import twilio

HOMEOWNER = "+19285550142"
BUSINESS = "+12025550199"


def test_business_number_is_a_named_second_from_beside_valid_from() -> None:
    assert twilio.BUSINESS_FROM == BUSINESS
    assert twilio.VALID_FROM == "+15005550006"
    assert twilio.ACCEPTED_FROM == {twilio.VALID_FROM, BUSINESS}


def test_create_from_business_number_is_201_and_recorded() -> None:
    fake = twilio.FakeTwilio()
    status, msg = fake.create_message(HOMEOWNER, BUSINESS, "Fake business text")
    assert status == 201 and msg["from"] == BUSINESS and msg["status"] == "queued"
    assert [m["sid"] for m in fake.sent_log(frm=BUSINESS)] == [msg["sid"]]
    assert fake.sent_log(frm=twilio.VALID_FROM) == []


@pytest.mark.parametrize("frm", ["+19285550199", "+19285550100", "+12025550198", "+12025550109", ""])
def test_every_other_from_still_answers_21606(frm: str) -> None:
    fake = twilio.FakeTwilio()
    status, err = fake.create_message(HOMEOWNER, frm, "x")
    assert status == 400 and err["code"] == 21606
    assert fake.messages == []


def test_stop_to_business_number_opts_out_for_that_from_only() -> None:
    fake = twilio.FakeTwilio()
    params = fake.receive(HOMEOWNER, BUSINESS, "STOP")
    assert params["OptOutType"] == "STOP"
    assert fake.create_message(HOMEOWNER, BUSINESS, "x")[1]["code"] == 21610
    assert fake.create_message(HOMEOWNER, twilio.VALID_FROM, "x")[0] == 201
    fake.receive(HOMEOWNER, BUSINESS, "START")
    assert fake.create_message(HOMEOWNER, BUSINESS, "x")[0] == 201


def test_stop_to_main_line_leaves_business_number_sending() -> None:
    fake = twilio.FakeTwilio()
    fake.receive(HOMEOWNER, twilio.VALID_FROM, "STOP")
    assert fake.create_message(HOMEOWNER, twilio.VALID_FROM, "x")[1]["code"] == 21610
    assert fake.create_message(HOMEOWNER, BUSINESS, "x")[0] == 201


def test_magic_numbers_and_body_rules_apply_to_business_number() -> None:
    fake = twilio.FakeTwilio()
    assert fake.create_message("+15005550004", BUSINESS, "x")[1]["code"] == 21610
    assert fake.create_message("+15005550001", BUSINESS, "x")[1]["code"] == 21211
    assert fake.create_message(HOMEOWNER, BUSINESS, "")[1]["code"] == 21602
    assert fake.create_message(HOMEOWNER, BUSINESS, "x" * 1601)[1]["code"] == 21617
    assert fake.messages == []


def test_status_callback_works_for_business_number() -> None:
    fake = twilio.FakeTwilio()
    _, msg = fake.create_message(HOMEOWNER, BUSINESS, "x", status_callback="https://example.com/status")
    url, params = fake.status_callback(msg["sid"], "delivered") or ("", {})
    assert url == "https://example.com/status"
    assert params["From"] == BUSINESS and params["MessageStatus"] == "delivered"
