"""Run Laftly with a small fake town already in it, so every page has something to show.

    python3 dev/demo.py                      (or: make demo)

Starts the same throwaway product as `make run` (dev/local.py: a new local database, fake vendors,
random keys), then plays the people. Three plumbers sign up, four homeowners ask for quotes, three
of them pick, and one plumber pays. Everything goes through the real pages, with the codes and
emails read from the fake vendors, so no row is written past the product. The one exception is the
card: Stripe's own form can't run here, so the script posts the fake card's ID to the Confirm page
and then delivers the fake Stripe's signed event, as Stripe would.

At the end it prints a list of links, served on this computer only. Those that need a sign-in hand
your browser a session this script got by signing in. Nothing was added to the product for it.

It keeps to dev/local.py's own database on this computer and refuses anything else. All people,
businesses, 555-01xx phones and example.com emails are made up.
"""

from __future__ import annotations

import hashlib
import hmac
import html
import json
import os
import re
import shutil
import struct
import sys
import threading
import time
from base64 import b32decode
from collections.abc import Callable
from datetime import datetime, timedelta, timezone
from http.cookiejar import CookieJar, DefaultCookiePolicy
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from html.parser import HTMLParser
from itertools import count
from pathlib import Path
from typing import Any, NamedTuple
from urllib.error import HTTPError
from urllib.parse import quote, urlencode, urljoin, urlsplit
from urllib.request import HTTPCookieProcessor, Request, build_opener, urlopen

import local

FAKES = f"http://127.0.0.1:{local.STAND_IN_PORT}"
LINKS_PORT = 4011
WAIT_SECONDS = 150  # The worker sends a homeowner's emails once a minute.
SESSION = "__Host-laftly-session"
PLUMBERS = [
    ("Example Plumbing Co", "ROC100001", "928-555-0142"),
    ("Sample Drain and Pipe", "ROC100002", "928-555-0143"),
    ("Pretend Pipeworks", "ROC100003", "928-555-0144"),
]
# Each plumber's price in dollars and note, in the same order.
QUOTES = [
    ("245", "New faucet fitted, old one hauled away, tested for leaks."),
    ("310", "Includes new supply lines and a one-year warranty on the work."),
    ("275", "Takes about two hours. We clean up before we go."),
]
# First name, phone and what they typed.
HOMEOWNERS = [
    ("Robin", "+19285550171", "I bought a new kitchen faucet and need someone to put it in"),
    ("Dana", "+19285550172", "I need my old bathroom faucet replaced"),
    ("Morgan", "+19285550173", "Please replace the faucet in my laundry sink"),
    ("Jordan", "+19285550174", "Replace a worn out kitchen faucet"),
]
# In a few days, about the sink, no leak, water off, on a slab, then nothing to add and no photo.
ANSWERS = ("2", "1", "5", "1", "1", "Nothing else", "No photo")
addresses = count(10)


class DemoStopped(Exception):
    """A page or a message was not what the next step needs."""


def refuse_unless_local(env: dict[str, str]) -> None:
    """Stops unless `env` is dev/local.py's own: development mode, its database here, every vendor fake."""
    urls = [env.get(name, "") for name in ("LAFTLY_DATABASE_URL", "LAFTLY_MIGRATION_DATABASE_URL")]
    vendors = [env.get(f"LAFTLY_{name}_BASE_URL", "") for name in ("TWILIO", "TWILIO_VERIFY", "STRIPE", "RESEND")]
    if (
        env.get("LAFTLY_APP_ENV") != "dev"
        or any(local.database_url(local.RUN_DATABASE, url) != url for url in urls)
        or not all(url.startswith(f"{FAKES}/") for url in vendors)
    ):
        sys.exit("The demo fills only the throwaway database that dev/local.py makes on this computer. Nothing was added.")


class Link(NamedTuple):
    """One page to show: its short name, what it is, its path and whose signed-in browser opens it."""

    name: str
    what: str
    path: str
    visitor: Visitor | None


class Page(HTMLParser):
    """The forms of one page, each an action and its (kind, name, value, ticked) fields."""

    def __init__(self, text: str) -> None:
        super().__init__()
        self.forms: list[tuple[str, list[tuple[str, str, str, bool]]]] = []
        self.feed(text)

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        """Keeps each form and the fields inside it."""
        a = dict(attrs)
        if tag == "form":
            self.forms.append((a.get("action") or "", []))
        elif self.forms and tag in ("input", "textarea", "select", "button") and a.get("name"):
            kind = a.get("type") or "text" if tag == "input" else tag
            self.forms[-1][1].append((kind, a["name"] or "", a.get("value") or "", "checked" in a))


class Visitor:
    """One made-up person's browser: it keeps cookies, follows redirects and fills in forms."""

    def __init__(self) -> None:
        # The product's cookies are `Secure`; browsers send those to localhost over plain http too.
        self.cookies = CookieJar(DefaultCookiePolicy(secure_protocols=("http", "https")))
        self.browser = build_opener(HTTPCookieProcessor(self.cookies))
        # Its own test address (RFC 5737), so the per-visitor limits see separate people.
        self.headers = {"X-Real-IP": f"192.0.2.{next(addresses)}", "Sec-Fetch-Site": "same-origin"}
        self.url, self.text = f"http://localhost:{local.web_port()}/", ""

    def open(self, path: str, expect: str, form: list[tuple[str, str]] | None = None) -> str:
        """Opens `path` (posting `form`) and returns the page, which must say `expect`."""
        body = None if form is None else urlencode(form).encode()
        request = Request(urljoin(self.url, path), body, self.headers)
        try:
            reply = self.browser.open(request)
        except HTTPError as refused:
            reply = refused
        with reply:
            self.url, status = reply.url, reply.status
            self.text = html.unescape(reply.read().decode())
        if status != 200 or expect not in self.text:
            where = re.sub(r"[0-9a-f]{32,}", "...", urlsplit(self.url).path)
            raise DemoStopped(f"{where} answered {status} and did not say {expect!r}")
        return self.text

    def send(self, expect: str, action: str = "", **fields: str) -> str:
        """Fills in and sends the page's first form that ends in `action` and has every one of `fields`.

        A hidden field given here must be empty or hold that value, which tells one quote's form from another's.
        """
        for target, inputs in Page(self.text).forms:
            names = {name for _, name, _, _ in inputs}
            fits = all(value in ("", fields.get(name, value)) for kind, name, value, _ in inputs if kind == "hidden")
            if target.endswith(action) and names >= set(fields) and fits:
                kept = [(name, value) for kind, name, value, ticked in inputs
                        if name not in fields and (ticked or kind not in ("checkbox", "radio", "button"))]
                return self.open(target or self.url, expect, [*kept, *fields.items()])
        raise DemoStopped(f"{urlsplit(self.url).path} has no form with {sorted(fields) or action}")


def fake(path: str) -> Any:
    """What a fake vendor answers at `path`."""
    with urlopen(Request(f"{FAKES}/{path}", headers={"Authorization": "Bearer sk_test_demo"})) as reply:
        return json.load(reply)


def code_for(to: str) -> str:
    """The code last sent to a phone or email address."""
    return str(fake(f"_stand_in/twilio/code?to={quote(to)}")["code"])


def wait_for[T](ready: Callable[[], T | None], what: str) -> T:
    """Asks `ready` until it answers; the worker does its part a moment later than the page."""
    deadline = time.monotonic() + WAIT_SECONDS
    while time.monotonic() < deadline:
        if found := ready():
            return found
        time.sleep(0.5)
    raise DemoStopped(f"{what} did not come in {WAIT_SECONDS} seconds")


def mailed(to: str, pattern: str) -> str:
    """The newest match of `pattern` in the emails to `to`."""
    def find() -> str | None:
        texts = [mail["text"] for mail in fake(f"_stand_in/resend/emails?to={quote(to)}")["emails"]]
        return next((found[0] for text in reversed(texts) if (found := re.search(pattern, text))), None)
    return wait_for(find, f"an email to {to} with {pattern}")


def prepare(env: dict[str, str], scratch: Path) -> None:
    """Gives the app a copy of the tests' fake license lists with the three plumbers in it, and enough call numbers."""
    lists = scratch / "licenses"
    shutil.copytree(local.ROOT / "tests" / "fixtures" / "license_source", lists)
    heads = "license_number,business_name,trade_name,phone,phone_kind,email,address,town,zip"
    rows = ["license_number,class,status,issued_on"]
    for name, number, phone in PLUMBERS:
        rows.append(f"{number},R-37,Active,2015-06-01")
        record = f"{number},{name},,{phone},mobile,office@example.com,100 Sample Way,Lake Havasu City,86403"
        (lists / "record" / "roc" / number).write_text(f"{heads}\n{record}\n", encoding="utf-8")
    (lists / "roc").write_text("\n".join(rows) + "\n", encoding="utf-8")
    env |= {
        "LAFTLY_LICENSE_BASE_URL": f"file://{lists}",
        "LAFTLY_LOG_LEVEL": "warn",
        "LAFTLY_MASKED_POOL_SIZE": "4",
        "LAFTLY_MASKED_NUMBERS": "+15005550100,+15005550101,+15005550102,+15005550103",
    }


def sign_up(name: str, number: str, phone: str) -> Visitor:
    """A plumber signs up, signs in by email and chooses plumbing jobs in Lake Havasu City."""
    v, email = Visitor(), f"{number.lower()}@example.com"
    v.open("/b/signup", "Sign up your business")
    v.send("Where your code goes", business_name=name, roc_number=number, email=email,
           category="plumbing_repair", consent="yes")
    v.send("Show this business is yours", "/b/signup/send")
    v.send("How far do you travel for jobs?", code=code_for("+1" + phone.replace("-", "")))
    v.send("Check your email for a code", base_zip="86403", radius="25")
    v.send("You're signed up", code=mailed(email, r"\b\d{6}\b"))
    v.open("/b/sign-in", "Sign in")
    v.send("Check your email", email=email)
    v.open(mailed(email, r"/b/sign-in/[0-9a-f]+"), "Press the button to finish signing in.")
    v.send("Enter your sign-in code", "")
    v.send("You're signed in", code=code_for(email))
    v.open("/b/signup/capability", "Pick the jobs we send you")
    v.send("Check your answers", town="lake_havasu_city", largest="none", recurring="no", after_hours="no")
    v.send("Check that our emails reach you", "step=save")
    mailed(email, "Welcome to")  # Job requests start only once this one is sent.
    return v


def ask(name: str, phone: str, words: str) -> str:
    """A homeowner asks for quotes in the web chat; returns the request's number."""
    v, email = Visitor(), f"{name.lower()}@example.com"
    v.open("/request", "What needs fixing?")
    v.send("What needs fixing?", words=words)
    v.send("The code we texted you", number=phone)
    v.send("ZIP", code=code_for(phone))
    street = f"{name} Fakename {next(addresses)} Sample Street"
    for line in ("86403", *ANSWERS, street, "1", email):
        page = v.send("Your chat with Laftly", words=line)
    number = re.search(r"Here's request (\d+)", page)
    if number is None:
        raise DemoStopped(f"the chat did not reach {name}'s job card")
    v.send("Your chat with Laftly", words="SEND")
    return number[1]


def send_quote(plumber: Visitor, job: str, price: str, note: str) -> None:
    """The plumber opens the job in the portal and sends a quote."""
    def job_page() -> str | None:
        try:
            return plumber.open(f"/b/jobs/{job}", "Send a quote")
        except DemoStopped:
            return None
    wait_for(job_page, f"job {job}")
    visit = datetime.now(timezone(timedelta(hours=-7))).date() + timedelta(days=2)
    plumber.send(f"Quote job {job}", f"/b/jobs/{job}/quote")
    fields = dict(amount=price, trip_fee="none", parts="included", permit="not_needed",
                  may_change="no", visit_date=visit.isoformat(), visit_part="morning", spanish="no",
                  notes=note)
    # The first press shows the fee. The second carries that page's hidden reviewed_fee field.
    plumber.send("Check the fee below", **fields)
    plumber.send("Quotes so far", **fields)


def pick(name: str, number: str, database: str) -> str:
    """The homeowner picks quote `number` by an emailed code; returns the path of the Confirm page."""
    v, email = Visitor(), f"{name.lower()}@example.com"
    v.open(mailed(email, r"/q/[0-9a-f]+"), "Your quotes for request")
    v.send("Check your pick", quote=number)
    v.send("Finish your pick", "/pick", share="yes")
    v.send("Done. The business has your pick.", "/code", reach="call", code=code_for(email), send="pick")
    # The business gets this address by email, but not before 8 a.m., so it is read (never written) here.
    found = local.psql(local.RUN_DATABASE, database, "-c", "SELECT id FROM picks.pick ORDER BY picked_at DESC LIMIT 1")
    return f"/b/picks/{found}/confirm"


def confirm(plumber: Visitor, path: str, webhook_secret: str) -> None:
    """The plumber confirms the pick: free the first time, then with the fake card and Stripe's signed event."""
    plumber.open(path, "Before you confirm")
    if 'data-paid="no"' in plumber.text:
        plumber.send("Confirmed. No fee is due.", "/confirm")
        return
    plumber.send("Payment sent.", "/confirm", payment_method="pm_card_visa")
    events = fake("stripe/v1/events?type=payment_intent.succeeded")["data"]
    event = json.dumps(next(e for e in events if e["data"]["object"]["metadata"].get("pick_id") == path.split("/")[3]))
    now = int(time.time())
    signed = hmac.new(webhook_secret.encode(), f"{now}.{event}".encode(), hashlib.sha256).hexdigest()
    headers = {"Content-Type": "application/json", "Stripe-Signature": f"t={now},v1={signed}"}
    urlopen(Request(f"http://localhost:{local.web_port()}/webhooks/stripe", event.encode(), headers)).close()


def owner_sign_in(login: str) -> Visitor:
    """The owner signs in with this run's password and a code made from its authenticator secret (RFC 6238)."""
    password, secret = (line.split(": ", 1)[1] for line in login.splitlines())
    key = b32decode(secret + "=" * (-len(secret) % 8))
    digest = hmac.new(key, struct.pack(">Q", int(time.time()) // 30), hashlib.sha1).digest()
    at = digest[-1] & 15
    v = Visitor()
    v.open("/owner/sign-in", "Owner sign-in")
    v.send("", password=password, code=f"{(int.from_bytes(digest[at:at + 4]) & 0x7FFFFFFF) % 10**6:06d}")
    return v


def fill(env: dict[str, str], login: str) -> list[Link]:
    """Plays everyone through the pages and returns the pages to show."""
    database, secret = env["LAFTLY_DATABASE_URL"], env["LAFTLY_STRIPE_WEBHOOK_SECRET"]
    print("\nFilling in the demo. Allow about three minutes for the fake emails to arrive.", flush=True)
    imported = "SELECT 1 FROM licensing.list_import WHERE source = 'roc'"
    wait_for(lambda: local.psql(local.RUN_DATABASE, database, "-c", imported), "the license list")
    plumbers = [sign_up(*plumber) for plumber in PLUMBERS]
    print("  Three plumbers signed up.", flush=True)
    jobs = [ask(*homeowner) for homeowner in HOMEOWNERS]
    print("  Four homeowners asked for quotes.", flush=True)
    for job in jobs:
        for plumber, terms in zip(plumbers, QUOTES, strict=True):
            send_quote(plumber, job, *terms)
    print("  Every plumber quoted every request.", flush=True)
    names = [name for name, *_ in HOMEOWNERS]
    confirm(plumbers[0], pick(names[1], "1", database), secret)
    confirm(plumbers[0], pick(names[2], "1", database), secret)
    waiting = pick(names[3], "2", database)
    print("  Three homeowners picked, and two of those jobs are confirmed.", flush=True)
    owner = owner_sign_in(login)
    first, second = plumbers[0], plumbers[1]
    return [
        Link("quotes", "Homeowner: a request with three quotes to compare", mailed("robin@example.com", r"/q/[0-9a-f]+"), None),
        Link("waiting", f"Business: job {jobs[3]} was picked and waits for {PLUMBERS[1][0]} to confirm", waiting, second),
        Link("confirmed", f"Business: job {jobs[2]}, confirmed and paid, now shows the homeowner's details", f"/b/jobs/{jobs[2]}", first),
        Link("business", f"Business: the portal of {PLUMBERS[0][0]}", "/b", first),
        Link("billing", "Business: its introduction fees", "/b/billing", first),
        Link("owner", "Owner: home", "/owner/home", owner),
        Link("money", "Owner: money", "/owner/money", owner),
        Link("health", "Owner: health", "/owner/health", owner),
    ]


def serve_links(links: list[Link]) -> None:
    """Serves the links, to this computer only: each sets its person's session cookie and moves on to the page.

    Browsers share cookies between the ports of one host, which is why this needs nothing from the product.
    """
    class Handler(BaseHTTPRequestHandler):
        """Answers the links."""

        def do_GET(self) -> None:
            """A redirect to the link's page, else 404."""
            link = next((one for one in links if self.path == f"/{one.name}"), None)
            if link is None:
                self.send_error(404)
                return
            self.send_response(302)
            self.send_header("Location", f"http://localhost:{local.web_port()}{link.path}")
            for cookie in link.visitor.cookies if link.visitor else ():
                if cookie.name == SESSION:
                    self.send_header("Set-Cookie", f"{SESSION}={cookie.value}; Path=/; Secure; HttpOnly; SameSite=Lax")
            self.send_header("Content-Length", "0")
            self.end_headers()

        def log_message(self, *_: object) -> None:
            """Keeps the terminal quiet."""

    server = ThreadingHTTPServer(("127.0.0.1", LINKS_PORT), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()


def once_up(env: dict[str, str], login: str) -> None:
    """Fills the running app, then prints what to open."""
    refuse_unless_local(env)
    try:
        links = fill(env, login)
    except (DemoStopped, OSError) as problem:
        sys.exit(f"The demo stopped: {problem}. If a program's own message is above, start with that.")
    serve_links(links)
    listed = "\n".join(f"  http://localhost:{LINKS_PORT}/{link.name:<10} {link.what}" for link in links)
    site = f"http://localhost:{local.web_port()}"
    print(f"\nThe demo is ready. Open these in Chrome, Edge or Firefox:\n\n{listed}\n\n"
          "Each link signs your browser in as the person it names, so the last one you opened decides who you are.\n"
          f"Public site: {site}\nOwner's sign-in, if that session ends: {site}/owner/sign-in\n{login}\n\n"
          "Press Ctrl+C to stop.\n", flush=True)


def main() -> None:
    """Checks that this is a developer's own computer, then starts and fills the app."""
    if admin := os.environ.get("LAFTLY_DEV_ADMIN_URL"):
        local.database_url(local.RUN_DATABASE, admin)  # Refuses another computer's server before anything is built.
    if local.answers(LINKS_PORT):
        sys.exit(f"Port {LINKS_PORT} is already in use. If a demo runs in another window, stop it there first.")
    local.finish(lambda: local.run_app(prepare, once_up))


if __name__ == "__main__":
    main()
