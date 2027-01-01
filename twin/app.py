"""
The Laftly app as specified in Plan v9 / Technical Blueprint v9 - the system under test.
It talks to the outside world ONLY through the vendor objects (sim.sms, sim.ai_intake, sim.stripe, sim.voice, ...),
exactly as the real app would talk to Twilio, Stripe, the AI provider and the ROC site.
"""
import re, math, json, os
import rules_bridge as RB   # T074: the app's own rules when LAFTLY_RULES_BRIDGE names the binary (D-491)

from app_rules import (
    SPANISH_KINDS, CoRecord, DAY, OPEN_H, CLOSE_H, QH_CLOSE_H, ZIP_TOWN, TRIP_FEE, RECURRING_MONTHS,
    fee_by_job_size, JOB_TYPES, CLASS_ALLOWS, KEYWORD_TYPES, JT_NAMES, TRADE_WORDS, CLASS_TRADE, JT_TRADE,
    TRADE_NAMES, keyword_trades, boundary_types, EDGES, TERMINAL, EMERGENCY_WORDS, CONSERVATIVE_WORDS,
    STOP_WORDS, STALE_IF_CLOSED, up_cmd_free, NATURAL_OPTOUT, LIVE_PICK, SPELLED_CONTACT_RE, PHONE_RE, EMAIL_RE,
    ADDR_RE,
)
from app_intake import Intake
from app_picks import Picks


class App(Intake, Picks):
    def __init__(self, sim, cfg):
        self.sim, self.cfg = sim, cfg
        CoRecord.stream = sim.co_stream; CoRecord.clock = lambda: sim.now
        # private stores
        self.vault = {}                # contact id -> dict(name, phone, addresses)  (plain code only, never sent to AI except ZDR intake)
        self.phone_to_ho = {}          # routing index
        self.homeowners = {}
        self.requests = {}
        self.contractors = {}
        self.phone_to_co = {}
        self.cards = {}                # job cards
        self.quotes = {}
        self.picks = {}
        self.ledger = []               # app's own money records
        self.alerts = []
        self.audit = []
        self.msg_meta = {}             # sms id -> meta
        self.processed_events = set()  # webhook idempotency
        self.processed_inbound = set()
        self.stopped = set()
        self.paused = dict(all=False, towns=set(), trades=set(), charging=False, texting=False)
        self.safe_mode = False
        self.req_seq = 1040
        self.view_tokens = {}          # quote-page link token -> request id (view only)
        self.violations_inline = []
        self.last_inbound = {}         # phone -> time of their last text to us (for the 'direct reply' quiet-hours rule)
        self.timers = {}               # timer table (lives in the database): id -> (due time, action, args)
        self.replaying = False
        self.replay_sent = None
        self.timer_seq = 0
        self.epoch = 0                 # bumps on a database restore; timers from before the restore are ignored
        self.uid_n = 0

    # ------------------------------------------------------------------ timers live in the database
    def schedule_at(self, t, name, *args):
        self.timer_seq += 1
        tid = self.timer_seq
        self.timers[tid] = (t, name, args)
        self.sim.at(t, self._fire, tid, self.epoch)
        return tid

    def schedule_in(self, d, name, *args):
        return self.schedule_at(self.sim.now + d, name, *args)

    def _fire(self, tid, epoch):
        if epoch != self.epoch or tid not in self.timers:
            return
        t, name, args = self.timers.pop(tid)
        getattr(self, name)(*args)

    def stable_id(self, prefix, *parts):
        """v9.3: IDs derived from what they identify (plus a server secret), so a replay after a restore recreates the
        same job-card links, quote IDs and pick IDs, and Stripe's idempotency keys line up."""
        import hashlib
        return prefix + hashlib.sha256(("hhq-server-secret|" + "|".join(map(str, parts))).encode()).hexdigest()[:10]

    def token_for(self, rid):
        return f"tok{rid}x{self.stable_id('', 'quote-page', rid)}" if self.fx("v93") else f"tok{rid}x{self.sim.rng.randrange(10**8)}"

    def resolve_token(self, token):
        if self.fx("v93"):
            m = re.match(r"^tok(\d+)x([0-9a-f]{10})$", token or "")
            return m.group(1) if m and self.token_for(m.group(1)) == token and m.group(1) in self.requests else None
        return self.view_tokens.get(token)

    def web(self, name, *args):
        """Every website action is also written to the web server's request log, which lives outside the database."""
        if not self.replaying:
            self.sim.web_log.append((self.sim.now, name, args))

    def new_id(self, prefix, n_existing):
        """v9.3: IDs that can never repeat, even after a database restore rolls counters back."""
        if self.fx("v93"):
            return f"{prefix}{self.sim.rng.getrandbits(40):010x}"
        return f"{prefix}{n_existing + 1}"

    # wrappers so timers carry only ids (as a database row would)
    def run_intake_id(self, hid, phone, onsite_done=False):
        return self.run_intake(self.homeowners[hid], phone, onsite_done)

    def charge_id(self, pid):
        return self.charge(self.picks[pid])

    def do_refund_id(self, pid, reason, attempt=1):
        return self.do_refund(self.picks[pid], reason, attempt)

    def fx(self, k):
        return self.cfg.get("fixes", {}).get(k)

    def emergency_words(self, text):
        low = text.lower()
        words = EMERGENCY_WORDS + (CONSERVATIVE_WORDS if self.fx("conservative_emergency") else [])
        return any(w in low for w in words)

    # ------------------------------------------------------------------ helpers
    def log(self, what, **kw):
        self.audit.append(dict(t=self.sim.now, what=what, **kw))

    def hour(self, t=None):
        t = self.sim.now if t is None else t
        return (t % DAY) / 60

    def in_business(self, t=None):
        """Inside the twin's window. With the bridge on, the app's quiet hours (QH-001) are asked too, and any
        difference but the known one is a violation: the app holds 8 to 9 p.m., where the twin still sends (T074)."""
        mine = OPEN_H <= self.hour(t) < CLOSE_H
        bridge = RB.active()
        if bridge:
            at = self.sim.now if t is None else t
            theirs = RB.quiet(bridge, at)[0]
            if theirs != mine and not (mine and QH_CLOSE_H <= self.hour(at) < CLOSE_H):
                self.violations_inline.append(("text_in_quiet_hours", f"the app's quiet hours {'send' if theirs else 'hold'} at {self.hour(at):.2f} h"))
        return mine

    def quiet_until(self, t):
        """When a held text may go: the app's next window start with the bridge on (QH-006), else 8 a.m."""
        bridge = RB.active()
        held = RB.quiet(bridge, t) if bridge else (True, t)
        return self.next_open(t) if held[0] else held[1]

    def next_open(self, t):
        h = (t % DAY) / 60; d0 = t - t % DAY
        if h < OPEN_H:
            return d0 + OPEN_H * 60
        if h >= CLOSE_H:
            return d0 + DAY + OPEN_H * 60
        return t

    def add_business(self, t, minutes):
        t = self.next_open(t)
        while minutes > 0:
            d0 = t - t % DAY
            left = d0 + CLOSE_H * 60 - t
            if minutes < left:
                return t + minutes
            minutes -= left
            t = d0 + DAY + OPEN_H * 60
        return t

    def set_status(self, r, new):
        old = r["status"]
        bridge = RB.active()
        if old in TERMINAL or new not in EDGES.get(old, set()) or (bridge and not RB.move_allowed(bridge, old, new)):
            self.violations_inline.append(("illegal_status_change", f"request {r['id']}: {old} -> {new}"))
            return False
        r["status"] = new
        r["history"].append((self.sim.now, new))
        self.sim.audit_stream.append((self.sim.now, r["id"], new))     # shipped off the database as it happens
        return True

    def alert(self, level, kind, text, ref=None):
        a = dict(id=len(self.alerts) + 1, t=self.sim.now, level=level, kind=kind, text=text, ref=ref, done=False)
        self.alerts.append(a)
        self.sim.owner_notify(a)
        return a

    # ------------------------------------------------------------------ outbound texting (all goes through here)
    def text(self, phone, body, kind, ref=None, conversational=False, media=None, tries=1):
        """Every outbound text. Nothing but the opt-out confirmation goes to an opted-out number, not even the HELP reply
        (CON-013, CON-018, D-5280: the provider's Advanced Opt-Out refuses it with 21610)."""
        H = self.fx("hardening")
        if self.replaying and self.replay_sent is not None and self.replay_sent.get((phone, kind, ref), 0) > 0:
            self.replay_sent[(phone, kind, ref)] -= 1                     # already sent before the restore: don't send twice
            self.log("replay_text_already_sent", kind=kind, request=ref)
            return "already_sent"
        if self.fx("v93") and ref and kind in STALE_IF_CLOSED:
            r_ = self.requests.get(ref)
            if r_ is None or r_["status"] in ("CANCELLED", "CLOSED", "CLOSED_NONE", "CLOSED_NO_QUOTES", "DUPLICATE", "EMERGENCY"):
                self.log("stale_text_dropped", kind=kind, request=ref)      # a held or retried text about a job that has since closed
                return None
        if H and conversational and kind not in ("safety", "stop_confirm", "pick_code"):
            # only a direct reply (they texted us in the last 15 minutes) may go out at night
            if self.sim.now - self.last_inbound.get(phone, -1e9) > 15:
                conversational = False
        if phone in self.stopped and kind not in ("stop_confirm",):
            self.log("text_suppressed_stop", phone=phone, kind=kind)
            return None
        if self.paused["texting"] and kind not in ("safety",):
            self.log("text_suppressed_pause", kind=kind)
            hid = self.phone_to_ho.get(phone)
            if self.cfg.get("fixes", {}).get("email_fallback") and hid and self.homeowners[hid].get("email"):
                self.sim.email.send(self.homeowners[hid]["email"], "Laftly update", body)
                self.sim.email_deliveries.append(dict(t=self.sim.now, phone=phone, kind=kind, ref=ref))
                self.sim.homeowners[phone].on_email(dict(kind=kind, body=body, meta=dict(ref=ref)))
            return None
        if kind not in ("safety", "stop_confirm", "pick_code") and not conversational and not self.in_business():
            # quiet hours: hold until 8 a.m.
            self.schedule_at(self.quiet_until(self.sim.now) + self.sim.rng.uniform(0, 10), "text", phone, body, kind, ref, False, media, tries)
            return None
        lang = "en"
        hid = self.phone_to_ho.get(phone)
        if hid and self.cfg.get("fixes", {}).get("spanish_templates") and self.homeowners[hid].get("lang") == "es":
            lang = "es" if (not self.fx("v93") or kind in SPANISH_KINDS) else "en"      # v9.3: only kinds with a real Spanish template
        sid = self.sim.sms.send(phone, body, kind, meta=dict(ref=ref, conversational=conversational, lang=lang), media=media)
        self.sent_log = getattr(self, "sent_log", []); self.sent_log.append((self.sim.now, phone))
        self.msg_meta[sid] = dict(kind=kind, ref=ref, phone=phone, body=body, media=media, tries=tries, conversational=conversational)
        return sid

    def on_sms_status(self, sid, status, err):
        m = self.msg_meta.get(sid)
        if not m:
            return
        if status in ("failed", "undelivered"):
            m["failed"] = m.get("failed", 0) + 1
            fx = self.cfg.get("fixes", {})
            critical = self.fx("v93") or m["kind"] in ("quote_link", "pick_confirm_request", "connect_contractor", "who_is_calling", "yes_request", "needs_card", "payment_failed", "reoffer", "status", "no_quotes_yet")
            if self.fx("v93") and m["tries"] >= 3 and m["phone"] in self.phone_to_ho and not self.paused["texting"]:
                hid = self.phone_to_ho[m["phone"]]
                key_ = m.get("ref") or (self.homeowners[hid].get("convo") or {}).get("started")
                if not self.homeowners[hid].get("email") and self.homeowners[hid].get("_undeliverable_alerted") != key_:
                    self.homeowners[hid]["_undeliverable_alerted"] = key_
                    self.alert("normal", "call_back", "Texts to a homeowner keep failing: call them", m["phone"])
            if fx.get("retry_critical_texts") and critical and m["tries"] < 3 and err not in ("21610", "campaign suspended"):
                m["tries"] += 1
                self.schedule_in(10 * m["tries"], "_resend", sid)
            if fx.get("email_fallback") and critical:
                hid = self.phone_to_ho.get(m["phone"])
                if hid and self.homeowners[hid].get("email"):
                    self.sim.email.send(self.homeowners[hid]["email"], "Laftly update", m["body"])
                    self.sim.email_deliveries.append(dict(t=self.sim.now, phone=m["phone"], kind=m["kind"], ref=m["ref"]))
                    self.sim.homeowners[m["phone"]].on_email(m)
            if m["kind"] in ("pick_confirm_request", "connect_contractor") and m["failed"] == 1:
                r = self.requests.get(m["ref"])
                self.alert("high", "delivery_failed", f"Text to contractor for request {m['ref']} failed ({err}); portal shows it, email sent", m["ref"])
                co = self.phone_to_co.get(m["phone"])
                if co:
                    self.sim.email.send(self.contractors[co]["email"], "Action needed", f"Request {m['ref']}")
            if err == "campaign suspended" and not self.paused["texting"]:
                self.paused["texting"] = True
                self.alert("critical", "texting_suspended", "Texting provider suspended the number: all texting paused, email + portal fallback on")

    def _resend(self, sid):
        m = self.msg_meta[sid]
        if self.fx("hardening"):
            # retries go through the normal texting rules (STOP, pause, quiet hours)
            return self.text(m["phone"], m["body"], m["kind"], m["ref"], m.get("conversational", False), m["media"], tries=m["tries"])
        nsid = self.sim.sms.send(m["phone"], m["body"], m["kind"], meta=dict(ref=m["ref"], conversational=True, retry=True), media=m["media"])
        self.msg_meta[nsid] = dict(m, tries=m["tries"])

    # ------------------------------------------------------------------ contractor onboarding and checks
    def contractor_signup(self, actor):
        self.web("contractor_signup", actor)
        coid = f"B{len(self.contractors)+1}"
        cust = self.sim.stripe.create_customer(coid, idem_key=f"customer-{actor.phone}")
        self.contractors[coid] = CoRecord(id=coid, business=actor.business, trade=actor.trade, towns=set(actor.towns), neighbor_towns=actor.neighbor_towns,
                                      roc=actor.roc, phones=[actor.phone], email=actor.email, status="pending", stripe=cust, card_on_file=False,
                                      first_win_used=False, first_win_eligible=True, cards_sent=0, quotes=0, no_shows=0,
                                      license_status=None, license_checked_at=None, insurance_expiry=actor.insurance_expiry, entity=actor.entity,
                                      checklist=set(actor.checklist),            # job types they asked for, from the sign-up form
                                      overflow=actor.overflow,                   # 'also send me jobs nobody else covers' (on by default)
                                      license_class="HANDYMAN" if actor.trade == "handyman" else None)
        self.contractors[coid]["_live"] = True
        self.sim.co_stream.append((self.sim.now, coid, self.contractors[coid]["status"]))
        self.phone_to_co[actor.phone] = coid
        self.sim.contractors[coid] = actor            # (simulator bookkeeping: which simulated person owns this account)
        actor.coid = coid
        # one free first win per verified business entity
        if any(c["entity"] == actor.entity and c["id"] != coid and c["first_win_used"] for c in self.contractors.values()):
            self.contractors[coid]["first_win_eligible"] = False
        # cap per trade per town
        for town in actor.towns:
            n = sum(1 for c in self.contractors.values() if c["status"] == "active" and c["trade"] == actor.trade and town in c["towns"])
            if not self.fx("v93") and n >= self.cfg["cap_per_trade_town"]:      # v9.3: no cap; every qualified business can join
                self.contractors[coid]["status"] = "waitlist"
                return coid
        self.check_license(coid, first=True)
        return coid

    def check_license(self, coid, first=False):
        c = self.contractors[coid]
        if c["trade"] == "handyman":
            c["license_status"] = "ACTIVE"; c["license_checked_at"] = self.sim.now      # business license path (simplified)
            if first:
                self.verify_identity(coid, c.get("_record_phone_override"))
            return
        res = self.sim.roc.lookup(c["roc"])
        self.sim.costs.add("license_checks", 0)
        if not res["ok"]:
            c.setdefault("check_failures", 0); c["check_failures"] += 1
            self.log("license_check_failed", co=coid, error=res["error"])
            if c["status"] == "active" and self.sim.now - (c["license_checked_at"] or 0) > self.cfg["license_recheck_days"] * DAY:
                c["status"] = "paused"; c["pause_reason"] = "license_check_failed"
            self.schedule_in(60, "check_license", coid, first)                           # retry; never guess
            return
        rec = res["record"]
        cls_trade = CLASS_TRADE.get(rec["cls"], rec["cls"]) if rec else None
        if self.fx("v93") and rec and rec["status"] == "UNKNOWN":
            self.log("license_page_unreadable", co=coid)               # misread page: keep what we knew, try again
            self.schedule_in(60, "check_license", coid, first); return
        if rec is None or rec["status"] != "ACTIVE" or (rec["name"] and rec["name"] != c["business"]) or (rec["cls"] and cls_trade != c["trade"]):
            c["license_status"] = rec["status"] if rec else "NOT_FOUND"
            c["license_checked_at"] = self.sim.now
            if rec and rec["status"] == "UNKNOWN":
                self.schedule_in(60, "check_license", coid, first); return
            if c["status"] == "active":
                c["status"] = "paused"; c["pause_reason"] = "license"
                self.alert("high", "license_lapsed", f"{c['business']} license now {c['license_status']}: paused", coid)
            elif first:
                self.alert("normal", "signup_flagged", f"{c['business']} sign-up: license record doesn't match", coid)
            return
        c["license_status"] = "ACTIVE"; c["license_checked_at"] = self.sim.now
        if rec.get("cls"):
            c["license_class"] = rec["cls"]                    # read from the state record, never self-reported
        c["license_expires"] = rec.get("expires"); c["bond_cancel"] = rec.get("bond_cancel")
        if self.fx("v93") and not self.license_ok(c) and c["status"] == "active":
            c["status"] = "paused"; c["pause_reason"] = "license"
            self.alert("normal", "license_dates", f"{c['business']}: license or bond end date reached: paused", coid)
        if first:
            self.verify_identity(coid, rec["contact_phone"])

    def verify_identity(self, coid, record_phone):
        """Send a code to the phone on the state record, not the applicant's phone."""
        self.sim.costs.add("otp", 0.05)
        actor = self.sim.contractor_actor(coid)
        if record_phone and actor.controls_phone(record_phone):
            self.activate(coid)
        else:
            self.alert("normal", "identity_unverified", f"{self.contractors[coid]['business']}: couldn't verify through the state record contact", coid)
            self.contractors[coid]["status"] = "needs_review"

    def activate(self, coid):
        c = self.contractors[coid]
        c["status"] = "active"
        self.log("contractor_active", co=coid)
        if self.fx("v93") and not c.get("welcomed"):
            c["welcomed"] = True
            c["welcome_at"] = self.sim.now if self.in_business() else self.next_open(self.sim.now) + 11      # quiet hours hold it until 8 a.m.
            self.text(c["phones"][0], "Laftly: you're set up to get job cards for the job types you picked. Msg frequency varies. Msg & data rates may apply. "
                      "Reply PAUSE to pause job cards, STOP to opt out, HELP for help.", "co_welcome", None)

    def recheck_all(self):
        for coid, c in self.contractors.items():
            if c["status"] in ("active", "paused") and c.get("pause_reason") in (None, "license", "license_check_failed"):
                self.check_license(coid)
            if c["insurance_expiry"] is not None and c["insurance_expiry"] < self.sim.now and c["status"] == "active":
                c["status"] = "paused"; c["pause_reason"] = "insurance_expired"
                self.alert("normal", "insurance_expired", f"{c['business']} insurance expired: paused", coid)

    def hourly(self):
        if self.cfg.get("safe_mode_enabled", True):
            stale = [a for a in self.alerts if not a["done"] and a["level"] in ("high", "critical") and self.sim.now - a["t"] > 24 * 60]
            if stale and not self.safe_mode:
                self.safe_mode = True
                self.log("safe_mode_on", n=len(stale))
                self.sim.backup_notified.append(self.sim.now)
            if self.safe_mode and not stale:
                self.safe_mode = False
        self.schedule_in(60, "hourly")

    def daily(self):
        self.sim.stripe.payout()
        if self.fx("v93"):
            # compliance monitor: weekly opt-out rate per audience (internal alarm levels, set well below anything carriers act on)
            wk = self.sim.now - 7 * DAY
            texted = {p for t, p in getattr(self, "sent_log", []) if t >= wk}
            stops = {a["phone"] for a in self.audit if a["what"] == "stop" and a["t"] >= wk}
            for who, phones, limit in (("homeowners", {p for p in texted if p in self.phone_to_ho}, 0.03), ("contractors", {p for p in texted if p in self.phone_to_co}, 0.05)):
                rate = len(stops & phones) / max(1, len(phones))
                self.optout_rates = getattr(self, "optout_rates", []) + [(self.sim.now, who, round(rate, 4), len(phones))]
                if len(phones) >= 30 and rate > limit:
                    self.alert("high", "optout_rate", f"Opt-out rate for {who} is {rate:.1%} this week (alarm at {limit:.0%}): review message volume and wording", None)
        if self.cfg["license_recheck_mode"] in ("daily", "twice_daily") or int(self.sim.now // DAY) % 30 == 0:
            self.recheck_all()
        if self.cfg["license_recheck_mode"] == "twice_daily":
            self.schedule_in(19 * 60, "recheck_all")            # noon and 7 a.m.
        if int(self.sim.now // DAY) % 7 == 0:
            stats = f"week {int(self.sim.now // DAY)//7}: requests {len(self.requests)}, picks {len(self.picks)}, alerts {sum(1 for a in self.alerts if not a['done'])}"
            if self.cfg.get("summary_includes_examples") and not self.cfg.get("fixes", {}).get("summary_counts_only"):
                # a tempting shortcut: paste recent job descriptions into the summary prompt
                stats += " examples: " + " | ".join(r["original_text"] for r in list(self.requests.values())[-3:])
            self.sim.ai_summary.weekly_summary(stats)
        self.schedule_in(DAY, "daily")

    # ------------------------------------------------------------------ texting down: Casey's call list (person-to-person calls)
    def manual_call_list(self):
        """Owner portal list while texting is paused: who needs a personal call from Casey (TXT-023). An emergency whose
        safety text never arrived is on it too, as an urgent call-back (INT-023, D-277)."""
        if not self.paused["texting"]:
            return []
        out = []
        answered = set()
        for m in self.sim.sms.log:                     # (the app's own message log; delivered replies)
            if m["status"] == "delivered":
                answered.add(m["to"])
        last_out = {}
        for m in self.sim.sms.log:
            if m["status"] == "delivered":
                last_out[m["to"]] = max(last_out.get(m["to"], -1e9), m["at"])
        for phone, hid in self.phone_to_ho.items():
            h = self.homeowners[hid]
            if phone in self.stopped:
                continue
            cv = h.get("convo")
            if cv and last_out.get(phone, -1e9) < cv.get("started", 0) and self.sim.now - h.get("_called_at", -1e9) > 2 * 60:
                out.append(("new_texter", phone, None))            # texted us for help; our reply never arrived
            if h.get("email"):
                continue
            for rid in h["requests"]:
                r = self.requests[rid]
                due = r["status"] in ("OPEN", "NO_QUOTES_YET", "QUOTES_READY") or (r["status"] == "EMERGENCY" and last_out.get(phone, -1e9) < r["created"])
                if due and r.get("manual_contact_status") != r["status"]:
                    out.append(("update", phone, rid))
        return out

    def owner_set_email(self, phone, email):
        hid = self.phone_to_ho.get(phone)
        if hid and email:
            self.homeowners[hid]["email"] = email

    def owner_logged_call(self, kind, phone, rid, reached, info=None):
        hid = self.phone_to_ho.get(phone)
        h = self.homeowners.get(hid) if hid else None
        if kind == "new_texter" and h:
            h["_called_at"] = self.sim.now
            if reached:
                # Casey takes the request by phone: consent, ZIP and an optional email, then the normal flow continues
                h["consented"] = True
                if info and info.get("email"):
                    h["email"] = info["email"]
                if h.get("convo"):
                    if info and info.get("zip"):
                        h["convo"]["zip"] = info["zip"]
                    if info and info.get("onsite"):
                        h["convo"]["onsite"] = info["onsite"]
                    h["convo"]["stage"] = "new"
                    self.run_intake(h, phone, onsite_done=True)
        elif kind == "update" and rid and reached:
            r = self.requests[rid]
            r["manual_contact_status"] = r["status"]
            if info and info.get("email") and h:
                h["email"] = info["email"]
                if r["status"] == "QUOTES_READY":
                    self.send_quote_link(r)                  # texting is down, so the link goes to the email just given (TXT-023)
        self.log("owner_call", kind=kind, request=rid, reached=reached)

    # ------------------------------------------------------------------ database restore
    def snapshot(self):
        import copy
        return copy.deepcopy({k: v for k, v in self.__dict__.items() if k not in ("sim", "cfg", "epoch")})

    def restore(self, snap, restore_point):
        """Point-in-time restore: the database goes back to restore_point. Vendors (Stripe, Twilio) keep everything since."""
        import copy
        self.__dict__.update(copy.deepcopy(snap))
        self.epoch += 1
        for tid, (t, name, args) in self.timers.items():       # the timer table came back with the database
            self.sim.at(max(t, self.sim.now), self._fire, tid, self.epoch)
        self.log("database_restored", to=restore_point)
        if self.fx("v93"):
            self.reconcile_after_restore(restore_point)

    def reconcile_after_restore(self, t0):
        """v9.3: replay, in time order, everything that happened in the lost window, from records kept outside the database:
        Twilio (texts in and out, calls, Verify codes), Stripe's event feed, and the web server's request log.
        IDs are derived from content, so replays recreate the same IDs; texts already sent aren't sent again."""
        from collections import Counter
        evs = self.sim.stripe.list_events(since=t0)
        if evs is None:                                             # Stripe unreachable: try again shortly, never guess
            self.alert("high", "restore_waiting", "Restore check waiting for Stripe; will retry in 15 minutes", None)
            return self.schedule_in(15, "reconcile_after_restore", t0)
        out = self.sim.sms.list_outbound(since=t0)
        self.replay_sent = Counter((m["to"], m["kind"], m["meta"].get("ref")) for m in out)
        self.replay_rid_hints = {}
        refs = [m["meta"].get("ref") for m in out if str(m["meta"].get("ref") or "").isdigit()]
        self.replay_max_rid = max([int(x) for x in refs] + [self.req_seq])
        for m in out:
            ref = m["meta"].get("ref")
            if m["to"] in self.sim.homeowners and str(ref or "").isdigit() and ref not in self.requests:
                lst = self.replay_rid_hints.setdefault(m["to"], [])
                if ref not in lst:
                    lst.append(ref)
        timeline = []
        for frm, body, t, sid, media in self.sim.sms.list_inbound(since=t0):
            timeline.append((t, 0, "sms", (frm, body, media, sid)))
        for t, name, args in self.sim.web_log:
            if t >= t0:
                timeline.append((t, 1, "web", (name, args)))
        for e in evs:
            timeline.append((e["created"], 2, "stripe", e))
        for c in self.sim.voice.list_calls(since=t0):
            timeline.append((c["at"], 3, "call", c))
        timeline.sort(key=lambda x: (x[0], x[1]))
        self.replaying = True; self.replay_since = t0; self.restore_lost = set()
        try:
            for t, _, kind, item in timeline:
                self.run_due_timers(t)                              # let deadlines that fell before this event act first
                if kind == "sms":
                    frm, body, media, sid = item
                    self.on_inbound_sms(frm, body, media, False, sid)
                elif kind == "web":
                    name, args = item
                    try:
                        getattr(self, name)(*args)
                    except KeyError as e:                            # the action points at something the replay couldn't recreate
                        self.restore_lost.add(str(e).strip("'"))
                elif kind == "stripe":
                    self.replay_stripe_event(item)
                elif kind == "call":
                    self.on_call_completed(item)
        finally:
            self.replaying = False; self.replay_sent = None; self.replay_ended = self.sim.now
            self.req_seq = max(self.req_seq, self.replay_max_rid)
        # any kept payment still unknown after the replay is refunded and flagged
        for pi in self.sim.stripe.list_intents(since=t0) or []:
            if pi["status"] == "succeeded" and pi["meta"]["pick"] not in self.picks:
                co = next((cid for cid, c in self.contractors.items() if c["stripe"] == pi["cid"]), None)
                self.ledger.append(dict(t=self.sim.now, type="charge", amount=pi["amount"], co=co, req=pi["meta"].get("req"), pick=pi["meta"]["pick"], stripe=pi["id"], reconciled=True))
                owed = pi["amount"] - pi["refunded"]
                if owed > 0 and not pi["disputed"]:
                    res = self.sim.stripe.refund(pi["id"], owed, idem_key=f"refund-orphan-{pi['id']}")
                    if res.get("ok"):
                        self.ledger.append(dict(t=self.sim.now, type="refund", amount=-owed, co=co, req=pi["meta"].get("req"), pick=pi["meta"]["pick"], reason="lost_in_restore", stripe=pi["id"]))
                self.alert("high", "restore_orphan_payment", f"Payment {pi['id']} had no matching job after the restore: refunded", None)
        touched = {m["meta"].get("ref") for m in out if m["meta"].get("ref")}
        if self.restore_lost:
            self.alert("high", "restore_lost_jobs", f"Restore: {len(self.restore_lost)} job(s) from the lost window couldn't be rebuilt automatically: {sorted(self.restore_lost)[:5]}. Call those homeowners.", None)
        self.alert("high", "restore_review", f"Database restored; {len(touched)} jobs had activity in the lost window and were replayed. Spot-check them.", None)
        self.log("restore_replayed", events=len(timeline), jobs=len(touched))

    def run_due_timers(self, t):
        due = sorted((v[0], k) for k, v in self.timers.items() if v[0] <= t)
        for _, tid in due:
            if tid in self.timers:
                _, name, args = self.timers.pop(tid)
                getattr(self, name)(*args)

    def replay_stripe_event(self, e):
        if e["id"] in self.processed_events:
            return
        self.processed_events.add(e["id"])
        pi = self.sim.stripe.retrieve(e["pid"]) or dict(self.sim.stripe.intents[e["pid"]])
        if e["type"] == "charge.refunded":
            p = self.picks.get(pi["meta"]["pick"])
            booked = -sum(l["amount"] for l in self.ledger if l["type"] == "refund" and l.get("stripe") == pi["id"])
            if p and pi["refunded"] - booked > 0.01:
                self.ledger.append(dict(t=self.sim.now, type="refund", amount=-(pi["refunded"] - booked), co=p["co"], req=p["req"], pick=p["id"], reason="reconciled", stripe=pi["id"]))
                p["refunded"] = True
            return
        if e["type"] == "charge.dispute.created" and any(l["type"] == "dispute" and l.get("stripe") == pi["id"] for l in self.ledger):
            return
        self.handle_payment_event(e["type"], pi)

    # ------------------------------------------------------------------ owner actions
    def owner_resolve(self, alert, decision="approve"):
        alert["done"] = True; alert["done_at"] = self.sim.now
        if alert["kind"] in ("identity_unverified", "signup_flagged") and decision == "approve":
            self.activate(alert["ref"])
        elif alert["kind"] in ("identity_unverified", "signup_flagged"):
            self.contractors[alert["ref"]]["status"] = "removed"

    # ------------------------------------------------------------------ portals (what each person would see)
    def homeowner_portal(self, hid):
        h = self.homeowners[hid]
        return [dict(request=rid, status=self.requests[rid]["status"], quotes=len(self.requests[rid]["quotes"]),
                     picked=(self.contractors[self.picks[self.requests[rid]["pick"]]["co"]]["business"] if self.requests[rid].get("pick") else None))
                for rid in h["requests"]]

    def contractor_portal(self, coid):
        cards = [k for k in self.cards.values() if k["co"] == coid]
        charges = [l for l in self.ledger if l["co"] == coid]
        return dict(cards=len(cards), quotes=self.contractors[coid]["quotes"], wins=sum(1 for p in self.picks.values() if p["co"] == coid and p["status"] in ("paid", "no_show")),
                    net_billed=round(sum(l["amount"] for l in charges if l["type"] in ("charge", "refund")), 2),
                    statement_lines=len(charges), license=self.contractors[coid]["license_status"], status=self.contractors[coid]["status"])

    def owner_portal(self):
        charged = sum(l["amount"] for l in self.ledger if l["type"] == "charge")
        refunded = -sum(l["amount"] for l in self.ledger if l["type"] == "refund")
        disputes = -sum(l["amount"] for l in self.ledger if l["type"] == "dispute")
        return dict(requests=len(self.requests), charged=round(charged, 2), refunded=round(refunded, 2), disputes=round(disputes, 2),
                    open_alerts=sum(1 for a in self.alerts if not a["done"]),
                    active_contractors=sum(1 for c in self.contractors.values() if c["status"] == "active"))
