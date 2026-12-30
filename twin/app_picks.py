"""Process quotes, picks, payments and connection outcomes."""

import re

from app_rules import DAY, fee_by_job_size, TERMINAL, LIVE_PICK, SPELLED_CONTACT_RE, PHONE_RE


class Picks:
    """Process quotes, picks, payments and connection outcomes."""

    # ------------------------------------------------------------------ contractor actions
    def contractor_sms(self, coid, b):
        c = self.contractors[coid]
        up = b.upper()
        m0 = re.match(r"^LINK\s+(\d{4})$", up)
        if m0 and self.fx("v93") and m0.group(1) in c.get("pending_links", {}):
            ph = c["pending_links"].pop(m0.group(1))
            c["phones"].append(ph); self.phone_to_co[ph] = coid
            for p in self.picks.values():
                if p["co"] == coid and p.get("session"):
                    self.sim.voice.add_phone(p["session"], ph)
            self.text(c["phones"][0], f"Linked. Calls from the phone ending {m0.group(1)} now go through.", "link_done", None, conversational=True)
            return
        if up == "PAUSE":
            c["status"] = "paused"; c["pause_reason"] = "self"; return
        if up == "RESUME":
            if c.get("pause_reason") == "self":
                c["status"] = "active"
            return
        m = re.match(r"^CONFIRM\s+(\d+)$", up)
        if m:
            return self.contractor_confirm(coid, m.group(1), via="sms")
        m = re.match(r"^(\d{4})\s+OK\s+(FIRM|RANGE|TRIP)$", up)
        if m and (coid, m.group(1)) in getattr(self, "pending_quote_text", {}):
            text, p = self.pending_quote_text.pop((coid, m.group(1)))
            r = self.requests[m.group(1)]
            return self.add_quote(r, coid, dict(type=m.group(2).lower(), amount=p["amount"], high=p["high"], original=text, parsed_by_ai=True, confirmed_by_contractor=True))
        m = re.match(r"^(\d{4})\s+(.+)$", b)
        if m and m.group(1) in self.requests:
            return self.contractor_quote_text(coid, m.group(1), m.group(2))
        if "STOP" in up:
            self.log("possible_stop_intent", co=coid, text=b)      # natural-language 'stop' is not an opt-out keyword
            self.text(c["phones"][0], "To stop all texts reply STOP by itself. To pause job cards reply PAUSE.", "help", conversational=True)
            return
        self.text(c["phones"][0], "Reply with the job number and your quote, e.g. '1042 $150 Thu AM', or use the link.", "help", conversational=True)

    def contractor_quote_text(self, coid, rid, text):
        r = self.requests[rid]
        kid = next((k for k in r["cards"] if self.cards[k]["co"] == coid), None)
        if not kid:
            return
        if PHONE_RE.search(text) or "http" in text.lower() or "www" in text.lower() or (self.fx("hardening") and SPELLED_CONTACT_RE.search(text)):
            self.text(self.contractors[coid]["phones"][0], f"Please resend your quote for {rid} without phone numbers or links. The homeowner can call you after picking you.", "bounce", rid, conversational=True)
            self.log("quote_bounced_contact_info", request=rid, co=coid)
            return
        if not self.sim.ai_parse.available():
            self.schedule_in(30, "contractor_quote_text", coid, rid, text); return
        p = self.sim.ai_parse.parse_quote(text)
        if self.handyman_over_cap(coid, p.get("amount"), p.get("high")):
            return
        if p["confidence"] < 0.8:
            self.text(self.contractors[coid]["phones"][0], f"Is this right for {rid}? '{text}'. Reply {rid} OK FIRM, {rid} OK RANGE or {rid} OK TRIP, or use the link.", "quote_check", rid, conversational=True)
            self.pending_quote_text = getattr(self, "pending_quote_text", {})
            self.pending_quote_text[(coid, rid)] = (text, p)
            return
        self.add_quote(r, coid, dict(type=p["type"], amount=p["amount"], high=p["high"], original=text, parsed_by_ai=True, ai_conf=p["confidence"]))

    def contractor_quote_portal(self, coid, rid, fields):
        self.web("contractor_quote_portal", coid, rid, fields)
        r = self.requests.get(rid)
        if r is None:
            self.log("quote_for_unknown_job", co=coid, request=rid)
            if self.replaying:
                self.restore_lost.add(rid)
            return "unknown_job"
        if not any(self.cards[k]["co"] == coid for k in r["cards"]):
            self.violations_inline.append(("quote_without_card", f"{coid} quoted {rid} without a job card")); return
        if PHONE_RE.search(fields.get("original", "")):
            self.log("quote_bounced_contact_info", request=rid, co=coid)
            return "bounced"
        if self.handyman_over_cap(coid, fields.get("amount"), fields.get("high")):
            return "over_cap"
        self.add_quote(r, coid, dict(fields, parsed_by_ai=False))
        return "ok"

    def handyman_over_cap(self, coid, amount, high):
        c = self.contractors[coid]
        if self.fx("hardening") and c["trade"] == "handyman" and max(amount or 0, high or 0) >= 1000:
            self.text(c["phones"][0], "Handyman quotes must be under $1,000 total (Arizona handyman exemption). For bigger jobs a licensed contractor is needed.", "bounce_cap", None, conversational=True)
            self.log("handyman_quote_blocked", co=coid)
            return True
        return False

    def add_quote(self, r, coid, q):
        if r["status"] in TERMINAL or r["status"] in ("AWAITING_CONFIRM", "PAYMENT_PENDING", "CONNECTED"):
            self.log("late_quote", request=r["id"], co=coid)
            return
        if any(self.quotes[x]["co"] == coid for x in r["quotes"]):
            return
        qid = self.stable_id("Q", r["id"], coid) if self.fx("v93") else self.new_id("Q", len(self.quotes))
        self.quotes[qid] = dict(id=qid, req=r["id"], co=coid, at=self.sim.now, expires=self.sim.now + 3 * DAY, **q)
        r["quotes"].append(qid)
        self.contractors[coid]["quotes"] += 1
        if r["status"] in ("OPEN", "NO_QUOTES_YET"):
            if len(r["quotes"]) >= 3 or self.sim.now >= r.get("cmp_deadline", 1e18):
                self.quotes_ready(r)
        elif r["status"] in ("QUOTES_READY", "AWAITING_YES"):
            self.text(self.phone_of(r), f"Another quote was added to request {r['id']}: laftly.example/q/{r['token']}", "more_quotes", r["id"])

    def quote_label(self, q):
        if q["type"] == "trip":
            return f"TRIP FEE ${q['amount']} + estimate on site (not a repair price)"
        if q["type"] == "range":
            return f"PRICE RANGE ${q['amount']}-{q.get('high')}"
        return f"FIRM PRICE ${q['amount']}"

    def visible_quotes(self, r):
        out = [q for q in r["quotes"] if self.quotes[q]["expires"] > self.sim.now and q not in r.get("rejected_quotes", [])]
        if self.fx("v93"):
            # a quote from a contractor who is paused or whose license isn't currently verified isn't shown
            out = [q for q in out if self.contractors[self.quotes[q]["co"]]["status"] == "active" and self.license_ok(self.contractors[self.quotes[q]["co"]])]
        return out

    def quotes_ready(self, r):
        if r["status"] == "NO_QUOTES_YET" or r["status"] == "OPEN":
            self.set_status(r, "QUOTES_READY")
            r["token"] = self.token_for(r["id"])
            self.view_tokens[r["token"]] = r["id"]
            self.send_quote_link(r)
            self.schedule_in(3 * DAY, "t_quotes_stale", r["id"])

    def send_quote_link(self, r, conversational=False):
        self.text(self.phone_of(r), f"Your quotes for request {r['id']} are ready ({len(r['quotes'])} so far): laftly.example/q/{r['token']} Reply LIST to get them by text.", "quote_link", r["id"], conversational=conversational)

    def t_quotes_stale(self, rid):
        r = self.requests[rid]
        if r["status"] == "QUOTES_READY":
            self.set_status(r, "CLOSED_NONE")

    # ------------------------------------------------------------------ choosing (needs the homeowner's phone)
    def page_set_email(self, token, email):
        """Optional email box on the quote page (used if texting fails)."""
        self.web("page_set_email", token, email)
        rid = self.resolve_token(token)
        if rid and email:
            self.homeowners[self.requests[rid]["ho"]]["email"] = email

    def page_choose(self, token, qid):
        """Someone tapped Choose on a quote page. The page alone can't pick: the homeowner's phone must confirm."""
        self.web("page_choose", token, qid)
        rid = self.resolve_token(token)
        if not rid:
            return
        r = self.requests[rid]
        if r["status"] != "QUOTES_READY" or qid not in self.visible_quotes(r):
            return
        if self.fx("page_code"):
            # a one-time code goes to the homeowner's phone; only someone with the page AND the phone can finish
            if self.fx("v93"):
                r["pending_code"] = dict(code=None, qid=qid, at=self.sim.now, tries=0)
                if self.replaying:
                    return "code_sent"                              # the code was already sent before the restore
                code = self.sim.verify.start(self.phone_of(r), rid)
            else:
                self.sim.costs.add("otp", 0.05)
                code = f"{self.sim.rng.randrange(10**6):06d}"
                r["pending_code"] = dict(code=code, qid=qid, at=self.sim.now, tries=0)
            self.text(self.phone_of(r), f"Your Laftly code is {code}. Enter it on the quote page to choose. Don't share it.", "pick_code", rid)
            return "code_sent"
        r["pending_choice"] = dict(qid=qid, at=self.sim.now)
        self.set_status(r, "AWAITING_YES")
        co = self.contractors[self.quotes[qid]["co"]]
        self.text(self.phone_of(r), f"Reply YES to choose {co['business']} for request {rid}. We'll then ask them to confirm.", "yes_request", rid, conversational=True)
        self.schedule_in(24 * 60, "t_yes_timeout", rid, qid)

    def page_enter_code(self, token, code):
        self.web("page_enter_code", token, code)
        rid = self.resolve_token(token)
        r = self.requests.get(rid) if rid else None
        if not r:
            return "bad_link"
        pc = r.get("pending_code")
        if self.fx("v93"):
            if not pc or r["status"] != "QUOTES_READY":
                return "expired"
            if self.replaying:
                ok = bool(self.sim.verify.approved_since(self.phone_of(r), rid, self.replay_since))
            else:
                ok = self.sim.verify.check(self.phone_of(r), rid, code)
            if not ok:
                pc["tries"] += 1
                if pc["tries"] >= 5:
                    r["pending_code"] = None
                return "wrong"
            pc = dict(pc, code=code)
        if not pc or self.sim.now - pc["at"] > 15 or r["status"] != "QUOTES_READY":
            return "expired"
        if code != pc["code"]:
            pc["tries"] += 1
            if pc["tries"] >= 5:
                r["pending_code"] = None
            return "wrong"
        r["pending_code"] = None
        if pc["qid"] not in self.visible_quotes(r):
            return "expired"
        r["pending_choice"] = dict(qid=pc["qid"], at=self.sim.now)
        self.set_status(r, "AWAITING_YES")
        self.start_pick(r, pc["qid"], self.phone_of(r), auth="code")
        return "ok"

    def t_yes_timeout(self, rid, qid):
        r = self.requests[rid]
        if r["status"] == "AWAITING_YES" and r.get("pending_choice", {}).get("qid") == qid:
            self.set_status(r, "QUOTES_READY")
            r["pending_choice"] = None

    def send_quote_list(self, r, phone):
        """The LIST reply. "<number> YES" picks the quote that number named in the list as sent (PICK-015), so the
        numbering is kept; a quote that expires or is withdrawn later never shifts the others."""
        r["list_qids"] = self.visible_quotes(r)
        lines = [f"{i+1}. {self.contractors[self.quotes[q]['co']]['business']}: {self.quote_label(self.quotes[q])}" for i, q in enumerate(r["list_qids"])]
        self.text(phone, f"Quotes for request {r['id']}:\n" + "\n".join(lines) + "\nReply the number + YES (e.g. 1 YES) to choose.", "quote_list", r["id"], conversational=True)
        r["list_mode"] = True

    def homeowner_yes(self, h, n, phone):
        for rid in reversed(h["requests"]):
            r = self.requests[rid]
            if r["status"] == "AWAITING_YES" and n is None:
                r["last_ho_msg"] = self.sim.now
                return self.start_pick(r, r["pending_choice"]["qid"], phone)
            if r["status"] in ("QUOTES_READY", "AWAITING_YES") and n is not None and r.get("list_mode"):
                listed = r.get("list_qids") or self.visible_quotes(r)
                if 1 <= n <= len(listed):
                    r["last_ho_msg"] = self.sim.now
                    if listed[n - 1] not in self.visible_quotes(r):
                        return self.send_quote_list(r, phone)     # the quote that number named is gone: list them again
                    if r["status"] == "QUOTES_READY":
                        self.set_status(r, "AWAITING_YES")
                    return self.start_pick(r, listed[n - 1], phone)
        self.log("yes_without_pending", homeowner=h["id"])

    def start_pick(self, r, qid, phone, auth="yes_text"):
        q = self.quotes[qid]
        if self.cfg.get("fixes", {}).get("license_check_at_pick"):
            self.check_license(q["co"])
        c0 = self.contractors[q["co"]]
        if self.fx("hardening") and (c0["status"] != "active" or not self.license_ok(c0)):
            # the contractor can't take jobs right now: don't start the pick
            r.setdefault("rejected_quotes", []).append(qid)
            rest = self.visible_quotes(r)
            self.set_status(r, "QUOTES_READY" if rest else "CLOSED_NONE")
            self.text(self.phone_of(r), f"Sorry, {c0['business']} can't take new jobs right now." + (f" Please choose another quote: laftly.example/q/{r['token']}" if rest else " Text us anytime to try again."), "reoffer" if rest else "reoffer_none", r["id"], conversational=True)
            return
        r["fee"] = fee_by_job_size(q)                     # FEE-005: from the chosen quote alone, no AI flag
        n_prev = sum(1 for x in self.picks.values() if x["req"] == r["id"] and x["co"] == q["co"])
        pid = self.stable_id("P", r["id"], q["co"], n_prev) if self.fx("v93") else self.new_id("P", len(self.picks))
        deadline = self.add_business(self.sim.now, self.cfg["confirm_window_business_min"])
        self.picks[pid] = dict(id=pid, req=r["id"], qid=qid, co=q["co"], yes_from=phone, yes_at=self.sim.now, confirm_deadline=deadline,
                               status="awaiting_confirm", charge=None, released=False, fee=r["fee"], free=False, auth=auth)
        r["pick"] = pid; r["picks"].append(pid)
        self.set_status(r, "AWAITING_CONFIRM")
        if self.fx("hardening") and not r.get("onsite"):
            r["onsite_asked"] = True
            self.text(self.phone_of(r), f"Will you be the one meeting the contractor for request {r['id']}? Reply ME, or the first name of who will (they must agree to be called).", "onsite_q", r["id"], conversational=True)
        c = self.contractors[q["co"]]
        self.text(c["phones"][0], f"You were picked for job {r['id']} (${r['fee']}{', FREE first win' if not c['first_win_used'] else ''}). Tap Confirm within 2 business hours: laftly.example/c/{pid} or reply CONFIRM {r['id']}.", "pick_confirm_request", r["id"])
        self.schedule_at(deadline, "t_confirm_deadline", pid)

    def t_confirm_deadline(self, pid):
        p = self.picks[pid]
        if p["status"] == "awaiting_confirm":
            p["status"] = "expired"
            self.reoffer(self.requests[p["req"]], p, "no_confirm")

    def reoffer(self, r, p, reason):
        r.setdefault("rejected_quotes", []).append(p["qid"])
        rest = self.visible_quotes(r)
        if r["status"] in TERMINAL:
            return
        if rest:
            self.set_status(r, "QUOTES_READY")
            self.text(self.phone_of(r), f"{self.contractors[p['co']]['business']} couldn't take request {r['id']}. You can choose another quote: laftly.example/q/{r['token']}", "reoffer", r["id"])
        else:
            if r["status"] in ("AWAITING_CONFIRM", "PAYMENT_PENDING"):
                self.set_status(r, "QUOTES_READY")        # JOB-002, JOB-025: the app's arrows close a failed pick from Quotes ready
            self.set_status(r, "CLOSED_NONE")
            self.text(self.phone_of(r), f"Sorry, the contractor couldn't take request {r['id']} and there are no other quotes. Text us anytime to try again.", "reoffer_none", r["id"])

    def contractor_confirm(self, coid, rid, via="portal"):
        if via == "portal":
            self.web("contractor_confirm", coid, rid, via)
        r = self.requests.get(rid)
        if not r or not r.get("pick"):
            return
        p = self.picks[r["pick"]]
        if p["co"] != coid:
            return
        if p["status"] != "awaiting_confirm":
            self.log("late_or_repeat_confirm", pick=p["id"], status=p["status"])
            if p["status"] == "expired":
                self.text(self.contractors[coid]["phones"][0], f"Sorry, the time to confirm job {rid} ran out and the homeowner was offered other quotes. You weren't charged.", "confirm_late", rid, conversational=True)
            return
        c = self.contractors[coid]
        if self.fx("hardening") and (c["status"] != "active" or not self.license_ok(c)):
            p["status"] = "refused"
            self.text(c["phones"][0], f"We can't send you job {rid} right now (account paused or license not verified). You weren't charged.", "confirm_refused", rid, conversational=(via == "sms"))
            return self.reoffer(r, p, "not_eligible")
        p["confirmed_at"] = self.sim.now
        if self.paused["charging"]:
            p["status"] = "held"; self.alert("high", "charging_paused", f"Pick {p['id']} confirmed while charging is paused"); return
        if self.fx("hardening") and not c["first_win_used"] and c["first_win_eligible"] and \
                any(o["entity"] == c["entity"] and o["id"] != coid and o["first_win_used"] for o in self.contractors.values()):
            c["first_win_eligible"] = False          # checked when the free win is used, not only at sign-up
        if not c["first_win_used"] and c["first_win_eligible"]:
            p["free"] = True; p["status"] = "paid"; c["first_win_used"] = True
            self.ledger.append(dict(t=self.sim.now, type="free_first_win", amount=0.0, waived=p["fee"], co=coid, req=rid, pick=p["id"]))
            self.set_status(r, "PAYMENT_PENDING")
            return self.release(p)
        if not c["card_on_file"]:
            p["status"] = "needs_card"
            self.text(c["phones"][0], f"Add a card to accept job {rid}: laftly.example/billing", "needs_card", rid, conversational=(via == "sms"))
            if self.cfg.get("fixes", {}).get("card_deadline"):
                self.schedule_at(self.add_business(self.sim.now, 60), "t_payment_fix_deadline", p["id"])
            return
        self.charge(p)

    def charge(self, p):
        r = self.requests[p["req"]]
        c = self.contractors[p["co"]]
        H = self.fx("hardening")
        if H and not (r["status"] in ("AWAITING_CONFIRM", "PAYMENT_PENDING") and r.get("pick") == p["id"] and p["status"] in LIVE_PICK):
            self.log("charge_skipped_not_live", pick=p["id"], req_status=r["status"], pick_status=p["status"])
            return
        p["status"] = "charging"
        if r["status"] == "AWAITING_CONFIRM":
            self.set_status(r, "PAYMENT_PENDING")
        if self.cfg.get("fixes", {}).get("idem_per_attempt") and p.get("attempt_failed"):
            p["attempt"] = p.get("attempt", 1) + 1; p["attempt_failed"] = False
        key = f"pick-{p['id']}-try{p.get('attempt', 1)}" if self.cfg.get("fixes", {}).get("idem_per_attempt") else f"pick-{p['id']}"
        res = self.sim.stripe.charge_off_session(c["stripe"], p["fee"], idem_key=key, meta=dict(pick=p["id"], req=r["id"]))
        if not res["ok"]:
            p["status"] = "charge_retry"
            if H:
                p.setdefault("retry_since", self.sim.now)
                if self.sim.now - p["retry_since"] > 240:
                    p["status"] = "cancelled"
                    self.alert("high", "charge_failed", f"Couldn't reach Stripe for 4 hours for job {r['id']}: pick released, homeowner re-offered", r["id"])
                    self.text(c["phones"][0], f"We couldn't process job {r['id']} because of a payment-system outage. You weren't charged.", "payment_outage", r["id"])
                    return self.reoffer(r, p, "stripe_outage")
            self.schedule_in(10, "charge_id", p["id"])          # Stripe unavailable: retry with the same idempotency key
            return
        p["charge"] = res["id"]
        if H:
            self.schedule_in(30, "t_reconcile", p["id"], res["id"])

    def t_reconcile(self, pid, pi_id):
        """If Stripe's notice never arrives, ask Stripe directly."""
        p = self.picks[pid]
        if p["status"] != "charging" or p.get("charge") != pi_id:
            return
        pi = self.sim.stripe.retrieve(pi_id)
        if pi is None:
            return self.schedule_in(30, "t_reconcile", pid, pi_id)
        self.log("reconciled_from_stripe", pick=pid, status=pi["status"])
        typ = {"succeeded": "payment_intent.succeeded", "failed": "payment_intent.payment_failed", "requires_action": "payment_intent.requires_action"}[pi["status"]]
        self.handle_payment_event(typ, pi)

    def on_stripe_webhook(self, ev):
        if ev["id"] in self.processed_events:
            self.log("webhook_duplicate_ignored", ev=ev["id"]); return
        self.processed_events.add(ev["id"])
        self.handle_payment_event(ev["type"], self.sim.stripe.intents[ev["pid"]])

    def record_charge(self, p, pi):
        if any(l["type"] == "charge" and l.get("stripe") == pi["id"] for l in self.ledger):
            return
        self.ledger.append(dict(t=self.sim.now, type="charge", amount=pi["amount"], co=p["co"], req=p["req"], pick=p["id"], stripe=pi["id"]))

    def handle_payment_event(self, typ, pi):
        pid = pi["meta"]["pick"]
        p = self.picks.get(pid)
        if p is None:
            # a payment for a pick this database doesn't know (lost in a restore)
            self.log("payment_for_unknown_pick", pick=pid, stripe=pi["id"])
            if self.fx("v93"):
                self.alert("high", "unknown_payment", f"Stripe payment {pi['id']} for an unknown pick: handled by the restore check", None)
            return
        r = self.requests[p["req"]]
        H = self.fx("hardening")
        if typ == "payment_intent.succeeded" and H and p["status"] in ("charging", "auth_needed", "payment_failed") and \
                (r["status"] != "PAYMENT_PENDING" or r.get("pick") != pid):
            # money arrived for a job that's no longer live: refund it and tell Casey
            self.record_charge(p, pi)
            p["charge"] = pi["id"]; p["status"] = "cancelled"
            self.do_refund(p, "job_no_longer_live")
            self.alert("normal", "late_charge_refunded", f"Charge for job {r['id']} arrived after it closed: refunded", r["id"])
            return
        ev = dict(type=typ)
        if ev["type"] == "payment_intent.succeeded":
            if p["status"] in ("charging", "auth_needed") or (H and p["status"] == "payment_failed" and p.get("charge") == pi["id"]):
                p["status"] = "paid"
                if H:
                    self.record_charge(p, pi); p["charge"] = pi["id"]
                else:
                    self.ledger.append(dict(t=self.sim.now, type="charge", amount=pi["amount"], co=p["co"], req=r["id"], pick=pid, stripe=pi["id"]))
                self.release(p)
            elif p["status"] in ("expired", "cancelled", "payment_failed", "refused"):
                # paid after we gave up: refund automatically
                if H:
                    self.record_charge(p, pi); p["charge"] = pi["id"]
                else:
                    self.ledger.append(dict(t=self.sim.now, type="charge", amount=pi["amount"], co=p["co"], req=r["id"], pick=pid, stripe=pi["id"]))
                self.do_refund(p, "late_payment_after_timeout")
        elif ev["type"] == "payment_intent.payment_failed":
            if p["status"] in ("charging", "auth_needed") and (not H or p.get("charge") in (None, pi["id"])):
                p["status"] = "payment_failed"; p["attempt_failed"] = True
                self.text(self.contractors[p["co"]]["phones"][0], f"Your card didn't go through for job {r['id']}. Update it within 1 business hour: laftly.example/billing", "payment_failed", r["id"])
                self.schedule_at(self.add_business(self.sim.now, 60), "t_payment_fix_deadline", pid)
        elif ev["type"] == "payment_intent.requires_action":
            if p["status"] == "charging":
                p["status"] = "auth_needed"
                self.text(self.contractors[p["co"]]["phones"][0], f"Your bank needs you to approve the charge for job {r['id']}: laftly.example/billing", "auth_needed", r["id"])
                p["pi"] = pi["id"]
                self.schedule_at(self.add_business(self.sim.now, 60), "t_payment_fix_deadline", pid)
        elif ev["type"] == "charge.refunded":
            pass
        elif ev["type"] == "charge.dispute.created":
            self.ledger.append(dict(t=self.sim.now, type="dispute", amount=-(pi["amount"] - pi["refunded"]), fee=self.cfg["dispute_fee"], co=p["co"], req=r["id"], pick=pid, stripe=pi["id"]))
            self.alert("high", "dispute", f"Contractor disputed the charge for job {r['id']}", r["id"])

    def t_payment_fix_deadline(self, pid):
        p = self.picks[pid]
        if self.fx("hardening") and p["status"] in ("payment_failed", "auth_needed") and p.get("charge"):
            pi = self.sim.stripe.retrieve(p["charge"])          # ask Stripe before giving up: the notice may just be late
            if pi and pi["status"] == "succeeded":
                return self.handle_payment_event("payment_intent.succeeded", pi)
        if p["status"] in ("payment_failed", "auth_needed", "needs_card"):
            p["status"] = "cancelled"
            self.reoffer(self.requests[p["req"]], p, "payment")

    def contractor_card_added(self, coid, card):
        self.web("contractor_card_added", coid, card)
        c = self.contractors[coid]
        res = self.sim.stripe.setup_card(c["stripe"], card)
        if not res["ok"] and self.cfg.get("fixes", {}).get("card_deadline"):
            self.text(c["phones"][0], "That card didn't work. Try another card or a bank account: laftly.example/billing", "card_setup_failed", None, conversational=True)
        if res["ok"]:
            c["card_on_file"] = True
            for p in self.picks.values():
                if p["co"] == coid and p["status"] in ("needs_card", "payment_failed"):
                    self.charge(p)
        return res["ok"]

    def release(self, p):
        """Only after: homeowner YES + contractor Confirm + payment succeeded (or free first win)."""
        r = self.requests[p["req"]]
        if p["released"]:
            self.log("release_repeat_blocked", pick=p["id"]); return
        if r["status"] != "PAYMENT_PENDING":
            self.log("release_wrong_state", pick=p["id"], status=r["status"])
            return
        c = self.contractors[p["co"]]
        if self.fx("v93") and not self.license_ok(c):
            # PRIV-005, PICK-020: the license's stored end date passed between Confirm and the payment: no details, fee back
            p["status"] = "license_lapsed"
            self.do_refund(p, "license_lapsed")
            return self.reoffer(r, p, "license_lapsed")
        p["released"] = True; p["released_at"] = self.sim.now
        h = self.homeowners[r["ho"]]
        v = self.vault[h["contact"]]
        sid = None
        if self.replaying:
            sid = next((k for k, s_ in self.sim.voice.sessions.items() if s_["request"] == r["id"] and s_["hphone"] == v["phone"] and s_["open"]
                        and c["phones"][0] in s_["cphones"]), None)
        sid = sid or self.sim.voice.open_session(r["id"], c["phones"], v["phone"])
        p["session"] = sid
        self.set_status(r, "CONNECTED")
        full_photos = [ph["raw"] for ph in r["photos"]]
        p["release_text"] = self.text(c["phones"][0], f"Confirmed: job {r['id']}. Homeowner: {v['name'] or 'the homeowner'}, address on your job page. Call them through (928) 555-0100.", "connect_contractor", r["id"], media=full_photos)
        self.sim.disclosures.append(dict(t=self.sim.now, to_co=c["id"], req=r["id"], pick=p["id"], kind="contact_and_address"))
        when = "by 4 p.m." if self.in_business() else "tomorrow morning"
        self.text(self.phone_of(r), f"{c['business']} confirmed and will call you from (928) 555-0100 {when}.", "who_is_calling", r["id"])
        self.schedule_in(24 * 60, "t_call_reminder", p["id"])
        self.schedule_in(72 * 60, "t_no_call_reoffer", p["id"])
        self.schedule_in(96 * 60, "t_refund_decision", p["id"])
        self.schedule_in(3 * DAY, "t_done_check", r["id"], p["id"])
        self.schedule_in(14 * DAY, "t_done_check", r["id"], p["id"])

    def on_call_completed(self, rec):
        for p in self.picks.values():
            if p.get("session") == rec["sid"]:
                p.setdefault("calls", []).append(rec)
                if rec["rejected"] == "unlinked_phone" and self.fx("v93"):
                    c = self.contractors[p["co"]]
                    last4 = rec["frm"][-4:]
                    c.setdefault("pending_links", {})[last4] = rec["frm"]
                    self.text(c["phones"][0], f"A call about job {p['req']} came from a phone ending {last4} that isn't on your account. Reply LINK {last4} to add it, then call again.", "link_phone", p["req"])
                    self.schedule_in(45, "t_call_followup", p["id"], rec["at"])
                    return
                if rec["rejected"] == "unlinked_phone" and self.cfg.get("fixes", {}).get("job_pin"):
                    return
                if rec["rejected"] == "unlinked_phone":
                    self.text(self.contractors[p["co"]]["phones"][0], "That phone isn't linked to your account. Add it in your portal (Profile > Staff phones) to call homeowners.", "unlinked_phone", p["req"], conversational=True)
                return

    def t_call_followup(self, pid, blocked_at):
        """45 minutes after a blocked call: if nobody has got through yet, ask the business to call from its main phone."""
        p = self.picks.get(pid)
        if p and p["status"] == "paid" and not any(not c_["rejected"] and c_["at"] > blocked_at for c_ in p.get("calls", [])):
            self.text(self.contractors[p["co"]]["phones"][0], f"Job {p['req']} still needs a call. Please call from this phone: (928) 555-0100.", "call_needed", p["req"])

    def connected(self, p):
        return any(c["human"] and c["seconds"] >= 45 for c in p.get("calls", []))

    def t_call_reminder(self, pid):
        p = self.picks[pid]
        if p["status"] == "paid" and not p.get("calls"):
            self.text(self.contractors[p["co"]]["phones"][0], f"Reminder: please call the homeowner for job {p['req']}.", "call_reminder", p["req"])

    def release_sent(self, p):
        """Whether the release text (the homeowner's details) went to the carrier for this pick's business: at once (or, in
        a restore replay, before the restore), or later after a quiet-hours hold."""
        to = self.contractors[p["co"]]["phones"][0]
        return bool(p.get("release_text")) or any(m["kind"] == "connect_contractor" and m["ref"] == p["req"] and m["phone"] == to for m in self.msg_meta.values())

    def t_no_call_reoffer(self, pid):
        """72 hours without a call: a no-show, unless the release never reached the business (texting paused), in which
        case the fee bought no introduction and is refunded (FEE-006, FEE-021)."""
        p = self.picks[pid]
        if p["status"] == "paid" and not p.get("calls"):
            if self.fx("v93") and not self.release_sent(p):
                p["status"] = "not_introduced"
                self.do_refund(p, "release_not_sent")
            else:
                p["status"] = "no_show"
                self.contractors[p["co"]]["no_shows"] += 1
            if self.contractors[p["co"]]["no_shows"] >= 2 and p["status"] == "no_show":
                self.contractors[p["co"]]["status"] = "paused"; self.contractors[p["co"]]["pause_reason"] = "no_shows"
                self.alert("normal", "contractor_no_shows", f"{self.contractors[p['co']]['business']} paused after 2 no-shows")
            r = self.requests[p["req"]]
            if self.fx("hardening"):
                self.close_session(p)
            if r["status"] == "CONNECTED":
                self.reoffer(r, p, "no_call")

    def t_refund_decision(self, pid):
        """FEE-022: decided at 96 hours, also when the homeowner closed the job after the business started calling."""
        p = self.picks[pid]
        if p["status"] not in ("paid", "closed_by_homeowner") or p["free"]:
            return
        calls = [c for c in p.get("calls", []) if not c["rejected"] and c["at"] - p["released_at"] <= 72 * 60]
        days = {int(c["at"] // DAY) for c in calls}
        gap_h = self.cfg.get("fixes", {}).get("refund_attempts_hours_apart")
        if gap_h and len(calls) >= 2:
            ts = sorted(c["at"] for c in calls)
            spread_ok = ts[-1] - ts[0] >= gap_h * 60
        else:
            spread_ok = len(days) >= 2
        if not self.connected(p) and spread_ok:
            self.do_refund(p, "unreachable")

    def do_refund(self, p, reason, attempt=1):
        if p.get("refunded"):
            self.log("refund_repeat_blocked", pick=p["id"]); return
        if not p.get("charge"):
            return
        amt = self.sim.stripe.intents[p["charge"]]["amount"] if self.fx("hardening") else p["fee"]
        res = self.sim.stripe.refund(p["charge"], amt, idem_key=f"refund-{p['id']}")
        if not res.get("ok") and self.fx("hardening"):
            if res.get("error") == "charge_disputed":
                self.alert("normal", "refund_blocked_dispute", f"Refund for job {p['req']} blocked: the charge is already disputed", p["req"]); return
            if attempt == 1:
                self.alert("high", "refund_failed", f"Refund for job {p['req']} failed ({res.get('error')}): retrying hourly", p["req"])
            if attempt < 24:
                self.schedule_in(60, "do_refund_id", p["id"], reason, attempt + 1)
            return
        if res.get("ok"):
            p["refunded"] = True
            self.ledger.append(dict(t=self.sim.now, type="refund", amount=-amt, co=p["co"], req=p["req"], pick=p["id"], reason=reason, stripe=p["charge"]))
            if reason != "late_payment_after_timeout":
                self.text(self.contractors[p["co"]]["phones"][0], f"Refunded ${p['fee']} for job {p['req']} ({reason}).", "refund_notice", p["req"])

    def t_done_check(self, rid, pid):
        r = self.requests[rid]
        p = self.picks[pid]
        if r["status"] == "CONNECTED" and r.get("pick") == pid:
            self.text(self.phone_of(r), f"Did {self.contractors[p['co']]['business']} do the work for request {rid}? Reply DONE, NO, or PROBLEM.", "done_check", rid)

    def homeowner_outcome(self, h, up, phone):
        for rid in reversed(h["requests"]):
            r = self.requests[rid]
            if r["status"] == "CONNECTED":
                p = self.picks[r["pick"]]
                if up == "DONE":
                    self.set_status(r, "DONE")
                    self.text(phone, f"Glad it's fixed. If you'd like, leave {self.contractors[p['co']]['business']} a review: laftly.example/review/{rid}" + ("" if self.fx("v93") else ". Save this number for next time."), "review_request", rid, conversational=True)
                    self.sim.reviews_requested.append(rid)
                elif up.startswith("PROBLEM"):
                    c = self.contractors[p["co"]]
                    c["status"] = "paused"; c["pause_reason"] = "complaint"
                    if self.fx("hardening"):
                        self.close_session(p)
                    self.alert("high", "complaint", f"Complaint on job {rid} about {c['business']}: contractor paused", rid)
                    self.set_status(r, "CLOSED")
                else:
                    self.set_status(r, "CLOSED")
                return

    def close_session(self, p):
        if p.get("session"):
            self.sim.voice.close_session(p["session"])

    def cancel_request(self, r, by):
        if r["status"] in TERMINAL:
            return
        H = self.fx("hardening")
        if r["status"] == "CONNECTED":
            p = self.picks[r["pick"]]
            if not p.get("calls") and not p["free"] and p["status"] == "paid":
                self.do_refund(p, "homeowner_cancelled_before_contact")
            if H:
                if p["status"] == "paid":
                    p["status"] = "closed_by_homeowner"
                self.close_session(p)
                self.text(self.contractors[p["co"]]["phones"][0], f"The homeowner closed job {r['id']}." + (" Your fee was refunded." if p.get("refunded") else ""), "homeowner_closed", r["id"])
        elif r.get("pick"):
            p = self.picks[r["pick"]]
            live = LIVE_PICK if H else ("awaiting_confirm", "needs_card", "payment_failed", "auth_needed", "charging")
            if p["status"] in live:
                p["status"] = "cancelled"
                if H:
                    self.text(self.contractors[p["co"]]["phones"][0], f"The homeowner closed job {r['id']}. You won't be charged.", "homeowner_closed", r["id"])
        self.set_status(r, "CANCELLED")

    def homeowner_stopped(self, phone):
        """STOP (or CANCEL, END...) from a homeowner: no more texts, and close what hasn't reached a contractor yet."""
        h = self.homeowners[self.phone_to_ho[phone]]
        for rid in h["requests"]:
            r = self.requests[rid]
            if r["status"] in TERMINAL:
                continue
            if r["status"] == "CONNECTED" and self.picks[r["pick"]].get("calls"):
                continue
            self.cancel_request(r, "homeowner_stop")
