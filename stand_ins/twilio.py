"""Fake Twilio Messaging and Verify, written from Twilio's public API reference.

Messages: POST /2010-04-01/Accounts/{AccountSid}/Messages.json (form fields To, From,
Body), 201 with a message resource, errors as {code, message, more_info, status}.
Magic numbers (Twilio test credentials docs): From +15005550006 is valid, and so is the fake
business sending number +12025550199 (D-6694); every other From gets 21606. To
+15005550001 invalid (21211), +15005550002 cannot be routed (21612), +15005550003 no
permission (21408), +15005550004 blocked (21610), +15005550009 cannot receive SMS (21614).
Advanced Opt-Out comes from `stand_ins/provider_optout.json` (CON-030, D-492, D-493): an inbound
text that is exactly one of its opt-out words blocks later sends (21610) and gets the file's
CON-009 reply (Spanish for the Spanish words) until START or UNSTOP (no YES); the webhook then
carries OptOutType. Those provider replies are kept apart in `replies`, so `sent_log` counts only
the app's own sends. Inbound picture texts carry NumMedia and MediaUrl{n}; GET on a media URL gives
the bytes (served with their content type), with `.json` the Media resource, and DELETE
removes it; every picture gets its own Media sid. Each sent message keeps the app's derived key
(a stand-in-only marker; Twilio stores no such key, D-2764), and `sent_log` filters by it only for
`core::test_control`, and by Twilio's own list filters `To`, `From` and the `DateSent` day window
(UTC, `date_sent` from `clock`), which recovery uses (OPS-017). A create's `StatusCallback` is kept
per message: Twilio posts a message's status only to that URL, so `status_callback` refuses a
message created without one and returns the URL to post to with the params (D-2761). GET on one Message gives its resource; POST on it with an empty Body
is Twilio's documented body redaction (D-1841): 200 with the resource, its body "" from then on,
a repeat answering the same, an unknown sid 404 (20404). Calls stand in for the masked voice
session (D-491). A call create needs one of `Url`, `Twiml` or `ApplicationSid`, as Twilio's Calls
API does (else 400, code 21205); its `StatusCallback`, `StatusCallbackEvent` list and
`AsyncAmdStatusCallback` (with `MachineDetection`) are kept apart from the Call resource, and
`progress` gives the callbacks Twilio would post for an outcome, only to those URLs: `answered`
without `AnsweredBy`, the detection result as its own post, then `completed` (D-2762, D-2771).
Webhooks carry
X-Twilio-Signature: base64(HMAC-SHA1(auth token, URL + sorted key+value pairs)). Verify: POST
/v2/Services/{sid}/Verifications and /VerificationCheck.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
import math
import re
import struct
import zlib
from collections.abc import Callable
from datetime import UTC, date, datetime
from email.utils import format_datetime, parsedate_to_datetime
from pathlib import Path
from typing import Any

from stand_ins.common import Reply, fake_id

VALID_FROM = "+15005550006"
BUSINESS_FROM = "+12025550199"
"""The fake business sending number (`ASKHAVA_BUSINESS_NUMBER` in `tests/e2e/webserver.ts`, D-6317):
the second From a message create accepts beside `VALID_FROM`, the homeowner and main line (D-6694)."""
ACCEPTED_FROM = frozenset({VALID_FROM, BUSINESS_FROM})
MAGIC_TO = {
    "+15005550001": (21211, "The 'To' number {to} is not a valid phone number."),
    "+15005550002": (
        21612,
        "The 'To' phone number: {to}, is not currently reachable using the 'From' phone number: {frm} via SMS.",
    ),
    "+15005550003": (
        21408,
        "Permission to send an SMS has not been enabled for the region indicated by the 'To' number: {to}.",
    ),
    "+15005550004": (21610, "Attempt to send to unsubscribed recipient"),
    "+15005550009": (21614, "'To' number is not a valid mobile number"),
}
OPTOUT_SETTINGS: dict[str, Any] = json.loads((Path(__file__).parent / "provider_optout.json").read_text("utf-8"))
OPT_OUT = {w.upper() for w in OPTOUT_SETTINGS["opt_out"]["keywords"]}
OPT_IN = {w.upper() for w in OPTOUT_SETTINGS["opt_in"]["keywords"]}
SPANISH_OPT_OUT = {w.upper() for w in OPTOUT_SETTINGS["opt_out"]["spanish_keywords"]}
E164 = re.compile(r"^\+[1-9]\d{7,14}$")
GSM_BASIC = (
    "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡"
    "ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà"
)
GSM_EXTENDED = "^{}\\[~]|€"
MAX_BODY = 1600
MAX_CHECK_ATTEMPTS = 5
FINAL_CALL_STATUSES = ("no-answer", "busy", "failed", "canceled")
CANONICAL_ROOT = "https://api.twilio.com"


def _png_chunk(kind: bytes, payload: bytes) -> bytes:
    """One PNG chunk: big-endian length, type, payload and the CRC-32 of type and payload."""
    crc = zlib.crc32(kind + payload) & 0xFFFFFFFF
    return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", crc)


def fixture_png() -> bytes:
    """The deterministic synthetic 640x480 RGB PNG of `picture_fixture` inbound texts (INT-044,
    T915): a plain colour gradient built with the standard library, never a real photo."""
    row = bytes(range(0, 256, 8)) * 60
    rows = b"".join(b"\x00" + row for _ in range(480))
    header = struct.pack(">IIBBBBB", 640, 480, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + _png_chunk(b"IHDR", header)
        + _png_chunk(b"IDAT", zlib.compress(rows, 9))
        + _png_chunk(b"IEND", b"")
    )


def error(code: int, message: str, status: int = 400) -> Reply:
    return status, {
        "code": code,
        "message": message,
        "more_info": f"https://www.twilio.com/docs/errors/{code}",
        "status": status,
    }


def segment_count(body: str) -> int:
    """GSM-7: 160 per segment (153 when concatenated); otherwise UCS-2: 70 (67)."""
    if all(c in GSM_BASIC or c in GSM_EXTENDED for c in body):
        units = sum(2 if c in GSM_EXTENDED else 1 for c in body)
        return 1 if units <= 160 else math.ceil(units / 153)
    return 1 if len(body) <= 70 else math.ceil(len(body) / 67)


def compute_signature(auth_token: str, url: str, params: dict[str, str]) -> str:
    data = url + "".join(k + params[k] for k in sorted(params))
    digest = hmac.new(auth_token.encode(), data.encode(), hashlib.sha1).digest()
    return base64.b64encode(digest).decode()


def validate_signature(auth_token: str, url: str, params: dict[str, str], header: str) -> bool:
    return hmac.compare_digest(compute_signature(auth_token, url, params), header)


class FakeTwilio:
    def __init__(self, account_sid: str = "AC" + "0" * 32, auth_token: str = "fake-auth-token") -> None:
        self.account_sid = account_sid
        self.auth_token = auth_token
        self.messages: list[dict[str, Any]] = []
        self.inbound: list[dict[str, str]] = []
        self.opted_out: set[tuple[str, str]] = set()
        self.verifications: dict[str, dict[str, Any]] = {}
        self.callbacks: list[dict[str, str]] = []
        self.keys: dict[str, str] = {}
        self.media: dict[str, bytes] = {}
        self.media_types: dict[str, str] = {}
        self.media_count = 0
        self.replies: list[dict[str, Any]] = []
        self.calls: list[dict[str, Any]] = []
        self.received: dict[str, dict[str, Any]] = {}
        self.status_urls: dict[str, str] = {}
        self.call_plans: dict[str, dict[str, Any]] = {}
        self.clock: Callable[[], datetime] = lambda: datetime.now(UTC)

    def create_message(
        self, to: str, frm: str, body: str, key: str | None = None, status_callback: str | None = None
    ) -> Reply:
        if not body:
            return error(21602, "Message body is required.")
        if len(body) > MAX_BODY:
            return error(21617, "The concatenated message body exceeds the 1600 character limit")
        if to in MAGIC_TO:
            code, text = MAGIC_TO[to]
            return error(code, text.format(to=to, frm=frm))
        if not E164.match(to):
            return error(21211, f"The 'To' number {to} is not a valid phone number.")
        if frm not in ACCEPTED_FROM:
            return error(21606, f"The From phone number {frm} is not a valid, SMS-capable Twilio phone number.")
        if (frm, to) in self.opted_out:
            return error(21610, "Attempt to send to unsubscribed recipient")
        msg = self._resource(to, frm, body)
        self.messages.append(msg)
        if key is not None:
            self.keys[msg["sid"]] = key
        if status_callback:
            self.status_urls[msg["sid"]] = status_callback
        return 201, dict(msg)

    def sent_log(
        self,
        key: str | None = None,
        to: str | None = None,
        replies: bool = False,
        frm: str | None = None,
        sent: tuple[date | None, date | None] = (None, None),
    ) -> list[dict[str, Any]]:
        """The app's sends (or, with `replies`, the provider's own opt-out replies), filtered by
        Twilio's `To`, `From` and `DateSent` window (`sent`: first and last UTC day, inclusive) and,
        for `core::test_control` only, the app's derived key (OPS-017, D-491, D-561, D-2764)."""
        first, last = sent
        return [
            dict(m)
            for m in (self.replies if replies else self.messages)
            if key in (None, self.keys.get(m["sid"]))
            and to in (None, m["to"])
            and frm in (None, m["from"])
            and (first or date.min) <= parsedate_to_datetime(m["date_sent"]).date() <= (last or date.max)
        ]

    def _auto_reply(self, word: str, to: str, frm: str) -> str | None:
        """The provider's own Advanced Opt-Out reply to the keyword, from the settings file (CON-030)."""
        if word in OPT_OUT:
            replies = OPTOUT_SETTINGS["opt_out"]["reply"]
            text = replies["es" if word in SPANISH_OPT_OUT else "en"]
        elif word in OPT_IN:
            text = OPTOUT_SETTINGS["opt_in"]["reply"]["en"]
        else:
            return None
        reply = {**self._resource(to, frm, text), "direction": "outbound-reply"}
        self.replies.append(reply)
        return "STOP" if word in OPT_OUT else "START"

    def _resource(self, to: str, frm: str, body: str) -> dict[str, Any]:
        sid = fake_id("SM", len(self.messages) + len(self.replies) + 1, 32)
        stamp = format_datetime(self.clock().astimezone(UTC))
        return {
            "sid": sid,
            "account_sid": self.account_sid,
            "to": to,
            "from": frm,
            "body": body,
            "status": "queued",
            "date_created": stamp,
            "date_sent": stamp,
            "num_segments": str(segment_count(body)),
            "num_media": "0",
            "direction": "outbound-api",
            "error_code": None,
            "error_message": None,
            "uri": f"/2010-04-01/Accounts/{self.account_sid}/Messages/{sid}.json",
        }

    def status_callback(
        self, sid: str, status: str, error_code: int | None = None
    ) -> tuple[str, dict[str, str]] | None:
        """Move a message to sent, delivered, undelivered or failed; returns the `StatusCallback` URL
        its create gave and the webhook params, or None (nothing moved or recorded) for a message
        created without one, which Twilio never calls back about (D-2761)."""
        msg = next(m for m in self.messages if m["sid"] == sid)
        url = self.status_urls.get(sid)
        if url is None:
            return None
        msg["status"] = status
        params = {"MessageSid": sid, "MessageStatus": status, "To": msg["to"], "From": msg["from"]}
        if error_code is not None:
            msg["error_code"] = error_code
            params["ErrorCode"] = str(error_code)
        self.callbacks.append(params)
        return url, params

    def receive(
        self, frm: str, to: str, body: str, media: list[str] | None = None, *, fixture: bool = False
    ) -> dict[str, str]:
        """A homeowner texts us (media: content types of attached pictures); returns the webhook
        params Twilio posts, with OptOutType when an Advanced Opt-Out keyword matched. With
        `fixture` each picture is `fixture_png()` (the caller has checked every type is PNG)."""
        stored = fixture_png() if fixture else b"fake-image-bytes"
        word = body.strip().upper()
        if word in OPT_OUT:
            self.opted_out.add((to, frm))
        elif word in OPT_IN:
            self.opted_out.discard((to, frm))
        sid = self._received_sid("MM" if media else "SM")
        params = {"MessageSid": sid, "AccountSid": self.account_sid, "From": frm, "To": to, "Body": body}
        params["NumMedia"] = str(len(media or []))
        for n, content_type in enumerate(media or []):
            self.media_count += 1
            media_sid = fake_id("ME", self.media_count, 32)
            path = f"/2010-04-01/Accounts/{self.account_sid}/Messages/{sid}/Media/{media_sid}"
            self.media[path], self.media_types[path] = stored, content_type
            params[f"MediaUrl{n}"], params[f"MediaContentType{n}"] = path, content_type
        self.received[sid] = {
            **self._resource(to, frm, body),
            "sid": sid,
            "status": "received",
            "direction": "inbound",
            "num_media": params["NumMedia"],
            "uri": f"/2010-04-01/Accounts/{self.account_sid}/Messages/{sid}.json",
        }
        opt_type = self._auto_reply(word, frm, to)
        if opt_type:
            params["OptOutType"] = opt_type
        self.inbound.append(params)
        return params

    def _received_sid(self, prefix: str) -> str:
        """A received text's sid, hashed in its own namespace (`<prefix>:received:<n>`), so it can
        never equal a sent or reply sid (`fake_id("SM", n)`) however many texts are sent (D-2158)."""
        digest = hashlib.sha256(f"{prefix}:received:{len(self.inbound) + 1}".encode()).hexdigest()
        return prefix + digest[:32]

    def _message(self, sid: str) -> dict[str, Any] | None:
        """The one Message with this sid: sent and reply sids come from one counter and received
        sids from their own namespace, so at most one store holds it (D-2158)."""
        found = [m for m in self.messages + self.replies if m["sid"] == sid]
        if sid in self.received:
            found.append(self.received[sid])
        assert len(found) <= 1, f"stand-in sid collision: {sid}"
        return found[0] if found else None

    def message(self, sid: str) -> Reply:
        """GET one Message resource (sent, provider reply or received); 404 (20404) if unknown."""
        msg = self._message(sid)
        if msg is None:
            return error(20404, "The requested resource was not found", 404)
        return 200, dict(msg)

    def redact_message(self, sid: str, body: str | None) -> Reply:
        """POST Body="" on a Message: Twilio's documented redaction, which keeps the record and empties
        the body for good; a repeat answers the same 200 (PRIV-027, TXT-020, D-1841). Only redaction is
        modelled: any other Body is refused with a stand-in-only 400 (code 20001), not a Twilio answer."""
        msg = self._message(sid)
        if msg is None:
            return error(20404, "The requested resource was not found", 404)
        if body != "":
            return error(20001, "Stand-in models only redaction: Body must be empty")
        msg["body"] = ""
        return 200, dict(msg)

    def delete_media(self, path: str) -> Reply:
        """DELETE a stored inbound picture; 204, then 404 for any later fetch (D-492)."""
        path = path.removesuffix(".json")
        if self.media.pop(path, None) is None:
            return error(20404, "The requested resource was not found", 404)
        del self.media_types[path]
        return 204, {}

    def media_resource(self, path: str) -> Reply:
        """The Media resource JSON for a stored picture (GET `.../Media/ME....json`), 404 once deleted."""
        if path not in self.media:
            return error(20404, "The requested resource was not found", 404)
        parts = path.split("/")
        return 200, {
            "sid": parts[-1],
            "account_sid": self.account_sid,
            "parent_sid": parts[-3],
            "content_type": self.media_types[path],
            "uri": path + ".json",
        }

    def create_call(self, to: str, frm: str, plan: dict[str, Any] | None = None) -> Reply:
        """Open a voice session (the masked call line stand-in, D-491). `plan` holds the create's
        other form fields: one of `Url`, `Twiml`, `ApplicationSid` is required (D-2762); the
        callback fields are kept for `progress`, never shown in the Call resource."""
        plan = plan or {}
        if not E164.match(to) or not E164.match(frm):
            return error(21211, f"The 'To' number {to} is not a valid phone number.")
        if not any(plan.get(k) for k in ("Url", "Twiml", "ApplicationSid")):
            return error(21205, "Url parameter is required. Provide a Url, Twiml or ApplicationSid.")
        sid = fake_id("CA", len(self.calls) + 1, 32)
        call = {"sid": sid, "account_sid": self.account_sid, "to": to, "from": frm, "status": "queued"}
        self.calls.append(call)
        self.call_plans[sid] = dict(plan)
        return 201, dict(call)

    def progress(self, sid: str, outcome: str) -> list[tuple[str, dict[str, str]]]:
        """The callbacks Twilio would post as call `sid` ends with `outcome` (an `AnsweredBy` value
        such as `human` or `machine_end_beep` for an answered call, or a final status such as
        `no-answer`), each `(url, params)`, only to the URLs its create gave and only for the events
        it asked (`completed` by default): `answered` without `AnsweredBy`, then, when detection was
        asked, the result to `AsyncAmdStatusCallback`, then `completed` (D-2762, D-2771)."""
        call = next(c for c in self.calls if c["sid"] == sid)
        plan = self.call_plans[sid]
        final = outcome if outcome in FINAL_CALL_STATUSES else "completed"
        steps = [("initiated", "initiated"), ("ringing", "ringing")]
        steps += [("answered", "in-progress")] if final == "completed" else []
        posts = self._status_posts(call, plan, steps)
        if final == "completed" and plan.get("MachineDetection") and plan.get("AsyncAmdStatusCallback"):
            detected = {"CallSid": sid, "AccountSid": self.account_sid, "AnsweredBy": outcome}
            posts.append((plan["AsyncAmdStatusCallback"], detected))
        posts += self._status_posts(call, plan, [("completed", final)])
        call["status"] = final
        return posts

    def _status_posts(
        self, call: dict[str, Any], plan: dict[str, Any], steps: list[tuple[str, str]]
    ) -> list[tuple[str, dict[str, str]]]:
        """The status callback posts for `steps` (event, CallStatus) the create asked for."""
        url, events = plan.get("StatusCallback"), plan.get("StatusCallbackEvent") or ["completed"]
        if not url:
            return []
        base = {"CallSid": call["sid"], "AccountSid": self.account_sid, "To": call["to"], "From": call["from"]}
        return [
            (url, {**base, "CallStatus": status, "Direction": "outbound-api"})
            for event, status in steps
            if event in events
        ]

    def update_call(self, sid: str, status: str) -> Reply:
        """POST Status=completed ends a call; an open call stays reusable until then (OPS-017)."""
        call = next((c for c in self.calls if c["sid"] == sid), None)
        if call is None:
            return error(20404, "The requested resource was not found", 404)
        if status not in ("completed", "canceled"):
            return error(21220, "Invalid call state: Status must be completed or canceled")
        call["status"] = status
        return 200, dict(call)

    def signed(self, url: str, params: dict[str, str]) -> tuple[dict[str, str], str]:
        return params, compute_signature(self.auth_token, url, params)

    @property
    def verify_log(self) -> VerifyLog:
        """This fake's own run-local Verify attempt log, made on first use and never shared (D-6341)."""
        log: VerifyLog = self.__dict__.setdefault("_verify_log", VerifyLog())
        return log

    def start_verification(self, to: str, channel: str = "sms") -> Reply:
        """Channel `email` only for a fake email, `sms`/`call` only for E.164, else 60200; every
        start, refused or not, gets a new run-local attempt sid, never the map length (D-6333, D-6341)."""
        email = bool(VerifyLog.FAKE_EMAIL.fullmatch(to))
        if not (E164.match(to) or email):
            return error(60200, "Invalid parameter: To", 400)
        sid = self.verify_log.next_sid()
        if channel not in ("sms", "call", "email"):
            self.verify_log.record(to, None, sid, "start", "invalid_channel")
            return error(60200, "Invalid parameter: Channel", 400)
        if (channel == "email") != email:
            self.verify_log.record(to, channel, sid, "start", "invalid_destination")
            return error(60200, "Invalid parameter: To", 400)
        code = f"{sum(map(ord, to)) % 1000000:06d}"
        self.verifications[to] = {"sid": sid, "code": code, "attempts": 0, "status": "pending", "channel": channel}
        self.verify_log.record(to, channel, sid, "start", "pending")
        return 201, {"sid": sid, "to": to, "channel": channel, "status": "pending", "valid": False}

    def check_verification(self, to: str, code: str) -> Reply:
        """Compare, retry ceiling and approval as Twilio; every check is logged without its code, and a
        missing, already-approved or exhausted one with no bound attempt (D-6341)."""
        record = self.verifications.get(to)
        channel = record["channel"] if record else None
        if record is None or record["status"] == "approved":
            self.verify_log.record(to, channel, None, "check", "not_found")
            return error(20404, "The requested resource was not found", 404)
        if record["attempts"] >= MAX_CHECK_ATTEMPTS:
            self.verify_log.record(to, channel, None, "check", "max_attempts")
            return error(60202, "Max check attempts reached", 429)
        record["attempts"] += 1
        ok = hmac.compare_digest(record["code"], code)
        record["status"] = "approved" if ok else "pending"
        self.verify_log.record(to, channel, record["sid"], "check", record["status"])
        return 200, {"sid": record["sid"], "to": to, "status": record["status"], "valid": ok}

    def last_code(self, to: str) -> str:
        """Test hook standing in for the phone that would receive the code."""
        return str(self.verifications[to]["code"])


class VerifyLog:
    """Code-free evidence of every Verify start and check for fake destinations only (D-6333, D-6341).

    Fake means PRIV-019's set, as `scripts/pii_scan.py` allows: phones 555-0100 to 555-0199 and
    Twilio's 500-555-00xx, emails at example.com, example.org or the .test, .example and .invalid
    TLDs. Rows are `{destination, channel, attempt_id, operation, outcome}`; read through
    `/_stand_in/twilio/verify/attempts` only.
    """

    FAKE_PHONE = re.compile(r"\+1[2-9]\d{2}55501\d{2}|\+150055500\d{2}")
    FAKE_EMAIL = re.compile(
        r"[a-z0-9_+-]+(?:\.[a-z0-9_+-]+)*@(?:[a-z0-9-]+\.)*"
        r"(?:example\.com|example\.org|[a-z0-9-]+\.(?:test|example|invalid))",
        re.IGNORECASE,
    )

    def __init__(self) -> None:
        self.rows: list[dict[str, Any]] = []
        self.sequence = 0

    @classmethod
    def is_fake(cls, to: str) -> bool:
        """True for a PRIV-019 fake phone or email; only those are ever logged or read back."""
        return bool(cls.FAKE_PHONE.fullmatch(to) or cls.FAKE_EMAIL.fullmatch(to))

    def next_sid(self) -> str:
        """The next run-local monotonic attempt sid, distinct for every start."""
        self.sequence += 1
        return fake_id("VE", self.sequence, 32)

    def record(self, to: str, channel: str | None, sid: str | None, operation: str, outcome: str) -> None:
        """Append one row for a fake destination; `sid` None means no bound attempt. Never the code."""
        if self.is_fake(to):
            row = {"destination": to, "channel": channel, "attempt_id": sid, "operation": operation, "outcome": outcome}
            self.rows.append(row)

    def history(self, to: str) -> list[dict[str, Any]]:
        """Copies of one destination's rows, oldest first; reading changes nothing."""
        return [dict(row) for row in self.rows if row["destination"] == to]
