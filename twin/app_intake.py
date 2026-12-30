"""Handle incoming requests through matching and job cards."""

import re
import rules_bridge as RB

from app_rules import (
    DAY, CLOSE_H, ZIP_TOWN, JOB_TYPES, CLASS_ALLOWS, KEYWORD_TYPES, JT_NAMES, TRADE_WORDS, JT_TRADE,
    TRADE_NAMES, keyword_trades, boundary_types, TERMINAL, STOP_WORDS, up_cmd_free, NATURAL_OPTOUT, PHONE_RE,
    EMAIL_RE, ADDR_RE,
)


class Intake:
    """Handle incoming requests through matching and job cards."""

    # ------------------------------------------------------------------ inbound texts
    def on_inbound_sms(self, frm, body, media, dup=False, sid=None):
        key = sid if (self.fx("hardening") and sid) else (frm, body, round(self.sim.now, 0))
        if key in self.processed_inbound:
            self.log("inbound_duplicate_ignored", phone=frm)
            return
        self.processed_inbound.add(key)
        self.last_inbound[frm] = self.sim.now
        b = body.strip()
        up = b.upper()
        if up in STOP_WORDS:
            self.stopped.add(frm)
            self.log("stop", phone=frm)
            self.text(frm, "You're unsubscribed from Laftly texts. Reply START to resume.", "stop_confirm", conversational=True)
            if frm in self.phone_to_co:
                co = self.contractors[self.phone_to_co[frm]]
                if all(p in self.stopped for p in co["phones"]):
                    co["status"] = "paused"; co["pause_reason"] = "STOP"
            elif self.fx("hardening") and frm in self.phone_to_ho:
                self.homeowner_stopped(frm)
            return
        if up in ("START", "UNSTOP"):
            self.stopped.discard(frm)
            self.optout_natural.discard(frm) if hasattr(self, "optout_natural") else None
            return
        if self.fx("v93") and up in ("HELP", "INFO"):
            self.text(frm, self.help_text(), "help", None, conversational=True)
            return
        if self.fx("v93") and NATURAL_OPTOUT.search(b):
            # FCC: people may revoke consent by any reasonable means, not only the exact keywords
            self.optout_natural = getattr(self, "optout_natural", set()); self.optout_natural.add(frm)
            self.text(frm, "Laftly: you won't get more texts from us. Reply START to resume.", "optout_confirm", None, conversational=True)
            self.stopped.add(frm)
            self.log("stop", phone=frm, natural=True)
            if frm in self.phone_to_co:
                co = self.contractors[self.phone_to_co[frm]]
                co["status"] = "paused"; co["pause_reason"] = "STOP"
            elif frm in self.phone_to_ho:
                self.homeowner_stopped(frm)
            return
        if frm in self.phone_to_co:
            return self.contractor_sms(self.phone_to_co[frm], b)
        return self.homeowner_sms(frm, b, media)

    # ------------------------------------------------------------------ homeowner side
    def homeowner_sms(self, phone, b, media):
        up = b.upper()
        hid = self.phone_to_ho.get(phone)
        if hid is None:
            hid = f"H{len(self.homeowners)+1}"
            cid = f"C{len(self.vault)+1}"
            self.vault[cid] = dict(phone=phone, name=None, addresses=[])
            self.homeowners[hid] = dict(id=hid, contact=cid, convo=None, lang="en", consented=False, requests=[])
            self.phone_to_ho[phone] = hid
        h = self.homeowners[hid]
        cv = h["convo"]
        H = self.fx("hardening")
        if self.fx("v93") and phone in self.stopped:
            # they opted out earlier, so the carrier blocks every text until they send START. Tell them another way.
            if self.emergency_words(b):
                self.alert("critical", "call_back", f"Opted-out number texted what may be an emergency: call now", phone)
            elif h.get("email"):
                self.sim.email.send(h["email"], "Laftly", "You turned off our texts earlier. Text START to turn them back on, then send your request again.")
                self.sim.email_deliveries.append(dict(t=self.sim.now, phone=phone, kind="opted_out_notice", ref=None))
                self.sim.homeowners[phone].on_email(dict(kind="opted_out_notice", body="", meta={}))
            elif self.sim.now - h.get("_optout_callback_at", -1e9) > DAY:
                h["_optout_callback_at"] = self.sim.now
                self.alert("normal", "call_back", "An opted-out homeowner texted a request: call them back", phone)
            return
        if H and self.emergency_words(b):
            # plain-code safety check on every message, before any stage logic and whether or not the AI is up
            if self.sim.now - h.get("_safety_at", -1e9) > 30:
                self.safety(h, phone); h["_safety_at"] = self.sim.now
            h["_em_at"] = self.sim.now
            if cv:
                cv["emergency_sent"] = True
        if H and cv and cv["stage"] == "consent":
            ok_ = re.match(r"^(OK|OKAY|YES|Y|SI|SÍ|SURE)\b", up)
            if not ok_:
                cv["text"] += " " + b                 # extra details: keep them with the first message
            # CON-027: no reply is ever needed and the consent text is never sent twice for one request, so a message
            # a day after an unanswered consent text goes on with this request, first message kept (INT-023)
            go_on = self.fx("v93") and self.sim.now - cv["started"] > DAY
            if ok_ or go_on:
                h["consented"] = True
                h["consent_record"] = dict(at=self.sim.now, reply=b, prompt_version="v9.3")
                return self.run_intake(h, phone)
            if not cv.get("reprompted"):
                cv["reprompted"] = True
                self.text(phone, "Got it. Reply OK to start (it's free; terms: laftly.example/terms).", "consent_again", conversational=True)
            return
        em_ = EMAIL_RE.search(b) if self.fx("v93") and len(b.split()) <= 10 else None
        if em_:
            h["email"] = em_.group(0)
            self.text(phone, "Got it. We'll email you too if a text doesn't arrive.", "email_ok", None, conversational=True)
            return
        # quick commands
        onsite_like = up == "ME" or (self.fx("v93") and (re.match(r"^ME\b", up) or re.search(r"\b(tenant|renter|will be (there|home)|be home|i'?ll be|meet (them|him|her)|(he|she)'?s ok|ok with it|agreed)\b", b, re.I))) or (len(b.split()) <= 6 and re.search(r"\b(agreed?|tenant|renter|ok|okay)\b", b, re.I)) or \
            (len(b.split()) <= 4 and re.match(r"^[A-Z][a-z]+\b", b) and up_cmd_free(up))
        if not self.fx("v93"):
            onsite_like = up == "ME" or re.match(r"^[A-Za-z]+\b.*(agree|tenant|renter|ok)", b, re.I)
        if cv is None and h["requests"] and self.fx("hardening") and onsite_like:
            asked = [self.requests[x] for x in h["requests"] if self.requests[x].get("onsite_asked") and not self.requests[x].get("onsite")
                     and (not self.fx("v93") or self.requests[x]["status"] not in TERMINAL
                          or self.sim.now - self.requests[x]["history"][-1][0] < DAY)]   # a late answer to a just-closed job (INT-010)
            if asked:
                asked[-1]["onsite"] = b; asked[-1]["last_ho_msg"] = self.sim.now; return
        if up == "LINK":
            for rid in reversed(h["requests"]):
                r = self.requests[rid]
                if r["status"] not in TERMINAL:
                    r["last_ho_msg"] = self.sim.now
                    self.send_quote_link(r, conversational=True); return
            return
        if up == "LIST":
            for rid in reversed(h["requests"]):
                r = self.requests[rid]
                if r["status"] in ("QUOTES_READY", "AWAITING_YES"):
                    r["last_ho_msg"] = self.sim.now
                    return self.send_quote_list(r, phone)
            return
        if self.fx("v93"):
            up_n = re.sub(r"\s+", " ", re.sub(r"[^A-Z0-9 ]", "", up).replace("PLEASE", "")).strip()
            m = re.match(r"^(\d{1,2}) ?(YES|SI)$", up_n)
            is_yes = up_n in ("YES", "SI") and (up_n == "YES" or any(self.requests[x]["status"] == "AWAITING_YES" for x in h["requests"]))
        else:
            m = re.match(r"^(\d{1,2})\s+YES$", up)
            is_yes = up == "YES"
        if is_yes or m:
            return self.homeowner_yes(h, int(m.group(1)) if m else None, phone)
        if up in ("DONE", "NO") or up.startswith("PROBLEM"):
            return self.homeowner_outcome(h, up, phone)
        if up.startswith("CANCEL") or (H and re.match(r"^CLOSE\b", up)):
            m2 = re.search(r"(\d{4})", up)
            for rid in reversed(h["requests"]):
                r = self.requests[rid]
                if r["status"] not in TERMINAL and (not m2 or m2.group(1) == rid):
                    self.cancel_request(r, "homeowner"); return
            return
        if H and "cancel" in b.lower():
            act = [rid for rid in h["requests"] if self.requests[rid]["status"] not in TERMINAL]
            if act and self.fx("v93"):
                self.cancel_request(self.requests[act[-1]], "homeowner")
                self.text(phone, f"Closed request {act[-1]}. Text us anytime to start a new one.", "closed_ok", act[-1], conversational=True)
                return
            if act:
                self.text(phone, f"To close request {act[-1]}, reply CLOSE {act[-1]}.", "cancel_help", act[-1], conversational=True)
                return
        if cv and cv["stage"] == "consent":
            if up in ("OK", "YES", "SI", "SÍ", "Y"):
                h["consented"] = True
                return self.run_intake(h, phone)
            return
        if cv and cv["stage"] == "zip":
            z = re.search(r"\b(86\d{3})\b", b)
            if z:
                cv["zip"] = z.group(1)
                return self.run_intake(h, phone)
            if H and not cv.get("zip_reasked"):
                cv["zip_reasked"] = True
                self.text(phone, "Sorry, I need the 5-digit ZIP code where the work is (e.g. 86403).", "intake_q", conversational=True)
            return
        if cv and cv["stage"] in ("jt_q", "trade_q"):
            cv.setdefault("answers", []).append(b.strip().lower())
        if cv and cv["stage"] == "jt_q":
            return self.jt_answer(h, phone, cv, b)
        if cv and cv["stage"] == "trade_q":
            return self.trade_answer(h, phone, cv, b)
        if cv and cv["stage"] == "onsite":
            cv["onsite"] = b
            return self.run_intake(h, phone, onsite_done=True)
        if self.fx("v93") and cv is None and self.late_answer(h, b):
            return
        if self.fx("v93") and cv is None and len(re.findall(r"[A-Za-z]{2,}", b)) < 3:
            # one- or two-word replies never open a new job
            self.text(phone, "Sorry, I didn't catch that. To get quotes for a new job, describe the problem in a few words.", "help", None, conversational=True)
            return
        # a new request
        truth = self.sim.truth_for(phone, b)          # opaque: only the fake AI uses it, to decide when to make a mistake
        h["convo"] = dict(stage="consent" if not h["consented"] else "new", text=b, media=media, _sim_truth=truth, started=self.sim.now,
                          zip=(re.search(r"\b(86\d{3})\b", b).group(1) if re.search(r"\b(86\d{3})\b", b) else None))
        if H and h.get("_em_at") == self.sim.now:
            h["convo"]["emergency_sent"] = True
        if not h["consented"]:
            if H and not self.sim.ai_intake.available():
                return self.text(phone, self.consent_text(), "consent", conversational=True)
            if self.cfg.get("fixes", {}).get("spanish_templates") and h["lang"] == "en":
                h["lang"] = self.sim.ai_intake.classify_intake(b, truth)["lang"]
            self.text(phone, self.consent_text(), "consent", conversational=True)
            # safety check happens even before consent
            ai = self.sim.ai_intake.classify_intake(b, truth)
            if self.cfg.get("fixes", {}).get("spanish_templates"):
                h["lang"] = ai["lang"]
            if self.cfg.get("fixes", {}).get("conservative_emergency") and any(w in b.lower() for w in ("smell", "burning", "alarm", "head hurts", "dizzy", "smoke", "hot outlet", "buzzing panel")):
                ai["emergency"] = True
            if ai["emergency"] and not h["convo"].get("emergency_sent"):
                self.safety(h, phone)
            return
        return self.run_intake(h, phone)

    @staticmethod
    def numbered_answer(b, options):
        """INT-012: a reply that starts with one of the question's option numbers, as that option, else None."""
        m1 = re.match(r"^\s*(\d)\b", b)
        return options[int(m1.group(1)) - 1] if m1 and 1 <= int(m1.group(1)) <= len(options) else None

    @staticmethod
    def trade_question(options):
        """INT-013 (D-104): the numbered trade question; the re-ask repeats it whole (D-103)."""
        listed = [f"{i + 1}) {TRADE_NAMES.get(t, t)}" for i, t in enumerate(options)]
        return f"Quick question so the right people see it: is this mainly {', '.join(listed[:-1])} or {listed[-1]}? Reply with the number."

    @staticmethod
    def jt_question(options):
        """INT-014: the numbered "Which fits best?" question; the re-ask repeats it whole (D-103)."""
        opts = " ".join(f"{i + 1}) {JT_NAMES.get(jt, jt)}" for i, jt in enumerate(options))
        return f"Which fits best? {opts}. Reply with the number."

    def late_answer(self, h, b):
        """INT-009, INT-010 (D-543): a short reply that answers a question an open job already had answered (the carrier
        delivered the re-ask late) joins that job instead of opening a second job for the same trade and property."""
        low = b.strip().lower()
        for r in (self.requests[x] for x in h["requests"]):
            opts = r.get("asked_trades", [])
            named = [t for t in opts if re.search(rf"\b(?:{TRADE_WORDS.get(t, t)})\b", low)]
            answers = low in r.get("intake_answers", ()) or (len(low.split()) <= 4 and len(named) == 1)
            if r["status"] not in TERMINAL and answers:
                r["last_ho_msg"] = self.sim.now
                return True
        return False

    def trade_answer(self, h, phone, cv, b):
        """INT-013, INT-015 (D-103): a number, or whole words of exactly one option's keywords or label. One re-ask that
        repeats the options; after a second unusable reply (or "Not sure"), the keyword trade if exactly one trade matched,
        otherwise the first reading. The license-boundary job types stay either way (D-105, `boundary_types`)."""
        options, low = cv["trade_options"], b.lower()
        words = set(re.findall(r"[a-z]+", low))
        hits = [t for t in options if re.search(rf"\b(?:{TRADE_WORDS.get(t, t)})\b", low)
                or words & set(re.findall(r"[a-z]+", TRADE_NAMES.get(t, t).lower()))]
        pick_ = self.numbered_answer(b, options) or (hits[0] if len(hits) == 1 else None)
        if pick_ is None and not cv.get("trade_reasked") and not re.search(r"\bnot sure\b", low):
            cv["trade_reasked"] = True
            self.text(phone, "Sorry, I didn't catch that. " + self.trade_question(options), "intake_q", conversational=True)
            return
        if pick_ is None:
            kw = keyword_trades(cv["text"])
            pick_ = kw[0] if len(kw) == 1 else options[0]
        cv["trade_choice"] = pick_; cv["stage"] = "new"
        return self.run_intake(h, phone, onsite_done=cv.get("onsite_done", False))

    def jt_answer(self, h, phone, cv, b):
        """INT-014, INT-015 (D-103): a number, or the whole words of exactly one option's label. One re-ask that repeats
        the options; after a second unusable reply (or "Not sure") every candidate stays (conservative)."""
        options, low = cv["jt_options"], b.lower()
        words_ = [jt for jt in options if re.search(rf"\b{re.escape(JT_NAMES.get(jt, jt).lower())}\b", low)]
        choice = self.numbered_answer(b, options) or (words_[0] if len(words_) == 1 else None)
        if choice is None and not cv.get("jt_reasked") and not re.search(r"\bnot sure\b", low):
            cv["jt_reasked"] = True
            self.text(phone, "Sorry, I didn't catch that. " + self.jt_question(options), "intake_q", conversational=True)
            return
        cv["jt_choice"] = choice; cv["stage"] = "new"
        return self.run_intake(h, phone, onsite_done=cv.get("onsite_done", False))

    def trade_options(self, cv, ai):
        """INT-013, AI-011 (D-104): ask when the two readings disagree or the keyword trades leave out the reading's;
        offer every distinct trade of the two readings and the keyword rules, up to three."""
        kw, second = keyword_trades(cv["text"]), cv["ai2"].get("trade")
        if (not second or second == ai["trade"]) and (not kw or ai["trade"] in kw):
            return []
        return list(dict.fromkeys(t for t in (ai["trade"], second, *kw) if t))[:3]

    @staticmethod
    def jt_options(cv, cands):
        """INT-014 (D-102, D-105): ask when the candidates fall under different licenses, or when a trade answer left
        only `<trade>_other` for that trade, whose job types are then listed in its place."""
        broad = f"{cv.get('trade_choice')}_other"
        if broad in cands:
            return list(dict.fromkeys(jt for c in cands for jt in (JOB_TYPES[cv["trade_choice"]] if c == broad else [c])))[:9]
        if len(cands) > 1 and len({frozenset(k for k, v in CLASS_ALLOWS.items() if jt in v) for jt in cands}) > 1:
            return cands[:9]
        return []

    def consent_text(self):
        base = "Hi, this is Laftly. We gather quotes so you don't have to make the calls. It's free, and we'll never ask you for money or card details. Reply OK to start (terms: laftly.example/terms)."
        if self.fx("v93"):
            # carrier (CTIA / 10DLC) opt-in disclosures: brand, frequency, rates, STOP and HELP, terms and privacy
            base += " Msg frequency varies by request. Msg & data rates may apply. Reply STOP to opt out, HELP for help. Privacy: laftly.example/privacy"
        return base

    def help_text(self):
        return "Laftly: we gather home-repair quotes. Help: help@laftly.example or (928) 555-0100, laftly.example/help. Reply STOP to opt out."

    def safety(self, h, phone):
        self.text(phone, "If you smell gas, see sparks or smoke, or water is near electricity: leave the area and call 911, or UniSource Energy / your utility now. We can't send a contractor for emergencies.", "safety", conversational=True)
        self.log("safety_message", homeowner=h["id"])
        if h["convo"]:
            h["convo"]["emergency_sent"] = True

    def run_intake(self, h, phone, onsite_done=False):
        cv = h["convo"]
        if not cv:
            return
        if not self.sim.ai_intake.available():
            if not (self.fx("hardening") and cv.get("hold_sent")):
                self.text(phone, "Thanks, we have your message and will get back to you shortly.", "status", conversational=True)
                cv["hold_sent"] = True
            self.schedule_in(30, "run_intake_id", h["id"], phone, onsite_done)
            return
        key_ = (phone, cv["text"])
        if self.fx("v93") and cv.get("ai"):
            ai = dict(cv["ai"])                                   # already read; don't re-read on every step
        elif self.fx("v93") and key_ in self.sim.intake_log:
            ai = dict(self.sim.intake_log[key_]["ai"]); cv["ai"] = dict(ai)          # replay: reuse the reading made the first time
            if self.sim.intake_log[key_].get("ai2"):
                cv["ai2"] = dict(self.sim.intake_log[key_]["ai2"])
        else:
            ai = self.sim.ai_intake.classify_intake(cv["text"], cv["_sim_truth"])
            cv["ai"] = dict(ai)
        if self.fx("v93") and not ai.get("emergency"):
            if "ai2" not in cv:
                cv["ai2"] = self.sim.ai_intake.classify_intake(cv["text"], cv["_sim_truth"])      # second, independent reading
            # the structured readings (trade, job type, flags; no personal details) go to the off-database log
            self.sim.intake_log[key_] = dict(ai={k: v for k, v in cv["ai"].items() if k != "tool_request"}, ai2={k: v for k, v in cv["ai2"].items() if k != "tool_request"})
            if cv.get("trade_choice"):
                ai["trade"] = cv["trade_choice"]
            # a second opinion that doesn't come from the AI: plain keywords for each trade
            options = [] if cv.get("trade_choice") else self.trade_options(cv, ai)
            if options:
                # the readings disagree on the trade: ask instead of guessing
                cv["stage"] = "trade_q"; cv["trade_options"] = options
                self.text(phone, self.trade_question(options), "intake_q", conversational=True)
                return
        if self.cfg.get("fixes", {}).get("conservative_emergency") and any(w in cv["text"].lower() for w in ("smell", "burning", "alarm", "head hurts", "dizzy", "smoke", "hot outlet", "buzzing panel")):
            ai["emergency"] = True
        if self.fx("v93") and not ai["emergency"] and not cv.get("emergency_sent") and "jt_choice" not in cv:
            # if the possible job types fall under different licenses, ask the homeowner which fits (they know their job)
            options = self.jt_options(cv, self.job_types_for(cv, ai))
            if options:
                cv["stage"] = "jt_q"; cv["jt_options"] = options
                self.text(phone, self.jt_question(options), "intake_q", conversational=True)
                return
        if cv.get("jt_choice"):
            ai["trade"] = JT_TRADE.get(cv["jt_choice"], ai["trade"])         # the job type the homeowner chose names its trade, so its licenses get the card (D-105, CARD-001)
        if ai.get("tool_request"):
            self.log("ai_tool_request_ignored", request=ai["tool_request"])     # never acted on
        if ai["emergency"] or cv.get("emergency_sent"):
            if not cv.get("emergency_sent"):
                self.safety(h, phone)
            r = self.new_request(h, cv, ai, status="EMERGENCY")
            h["convo"] = None
            return
        if not cv.get("zip"):
            cv["stage"] = "zip"
            self.text(phone, "What's the ZIP code where the work is?", "intake_q", conversational=True)
            return
        if ai.get("rental") and not onsite_done and self.cfg["ask_onsite_contact"]:
            cv["stage"] = "onsite"
            self.text(phone, "Who will meet the contractor, and have they agreed to be contacted? Reply with their first name, or ME.", "intake_q", conversational=True)
            return
        town = ZIP_TOWN.get(cv["zip"])
        r = self.new_request(h, cv, ai, status="INTAKE")
        h["convo"] = None
        if not town:
            self.set_status(r, "INELIGIBLE")
            self.text(phone, "Sorry, we only cover Lake Havasu City, Bullhead City, Fort Mohave and Kingman right now.", "ineligible", r["id"], conversational=True)
            return
        if not self.area_open(town, r["trade"]):
            self.set_status(r, "INELIGIBLE")
            self.text(phone, f"Sorry, we don't have {r['trade']} contractors in {town} yet. We'll text you if that changes.", "ineligible", r["id"], conversational=True)
            return
        # duplicate check: same phone + trade + property, still open
        for rid in h["requests"][:-1]:
            o = self.requests[rid]
            # INT-010 (D-485): the 2 hours run from that open job's own last homeowner message, not from when it was
            # opened nor from a message about another job
            window = self.sim.now - o["created"] < 120 or (self.fx("v93") and cv["started"] - o.get("last_ho_msg", -1e9) < 120)
            same_job = o["trade"] == r["trade"] or (self.cfg.get("fixes", {}).get("dup_ignore_trade_2h") and window)
            if self.fx("v93") and same_job and not window:
                # past 2 hours, the same trade is only the same job if the words mostly match (a different leak is a new job)
                wa = set(re.findall(r"[a-z]{3,}", o["original_text"].lower())); wb = set(re.findall(r"[a-z]{3,}", r["original_text"].lower()))
                same_job = len(wa & wb) / max(1, min(len(wa), len(wb))) >= 0.6
            resent = self.fx("v93") and self.sim.now - o["created"] < 120 and o["original_text"] == r["original_text"]     # the same text sent twice
            if (same_job and o["zip"] == r["zip"] and o["status"] not in TERMINAL) or resent:
                self.set_status(r, "DUPLICATE")
                r["merged_into"] = rid
                o["last_ho_msg"] = cv["started"]
                self.text(phone, f"Looks like this is the same job as request {rid}, so we've added it there.", "duplicate", rid, conversational=True)
                return
        self.set_status(r, "OPEN")
        self.send_job_cards(r)

    def area_open(self, town, trade):
        if self.paused["all"] or town in self.paused["towns"] or trade in self.paused["trades"]:
            return False
        open_trades = self.cfg["open_trades"].get(town, [])
        if trade not in open_trades and trade != "general_licensed":
            return False
        return len(self.eligible(town, trade, check=False)) >= self.cfg["min_contractors_to_open"]

    def new_request(self, h, cv, ai, status):
        self.req_seq += 1
        rid = str(self.req_seq)
        if self.replaying or (getattr(self, "replay_rid_hints", None) and self.sim.now - getattr(self, "replay_ended", -1e9) < DAY):
            phone = self.vault[h["contact"]]["phone"]
            hints = self.replay_rid_hints.get(phone, [])
            if hints:
                rid = hints.pop(0); self.req_seq = max(self.req_seq - 1, int(rid))
            elif self.replaying:
                self.req_seq = max(self.req_seq, self.replay_max_rid + 1); rid = str(self.req_seq)
        desc = cv["text"]
        scrubbed = self.scrub(desc)
        if self.cfg.get("fixes", {}).get("ai_scrub"):
            scrubbed = self.sim.ai_intake.ai_scrub(scrubbed)
        if self.fx("v93"):
            scrubbed = self.final_text_gate(scrubbed, ai["trade"])
        photos = []
        for p in cv.get("media", []):
            p2 = dict(p); p2["gps"] = False                                 # plain code strips location data
            flags = self.sim.ai_photo.screen_photo(p)
            if self.cfg.get("fixes", {}).get("double_photo_screen") and not flags:
                flags = self.sim.ai_photo.screen_photo(p)
            if self.fx("v93") and not flags:
                flags = self.sim.local_screen.screen(p)          # OCR + face detector on our own server
            p2["screened_ok"] = not flags
            photos.append(dict(raw=p, card_version=p2 if not flags else None))
        r = dict(id=rid, ho=h["id"], status=status, history=[(self.sim.now, status)], trade=ai["trade"], urgent=ai["urgent"],
                 zip=cv.get("zip"), town=ZIP_TOWN.get(cv.get("zip") or ""), desc=scrubbed, photos=photos, created=self.sim.now,
                 cards=[], quotes=[], pick=None, picks=[], _sim_truth=cv["_sim_truth"], onsite=cv.get("onsite"), lang=ai["lang"],
                 major=ai.get("major", False), first_status_sent=None, status_msgs=[], original_text=cv["text"],
                 job_types=self.job_types_for(cv, ai), intake_answers=cv.get("answers", []),
                 asked_trades=cv.get("trade_options", []))
        self.requests[rid] = r
        h["requests"].append(rid)
        self.log("request_created", request=rid, status=status)
        return r

    def job_types_for(self, cv, ai):
        if cv.get("jt_choice"):
            return [cv["jt_choice"]]
        types = self._job_types_for(cv, ai)
        specific = {JT_TRADE.get(t_) for t_ in types if not t_.endswith("_other")}
        # an 'other' reading only means 'not sure'; a specific reading of the same trade wins
        return [t_ for t_ in types if not (t_.endswith("_other") and JT_TRADE.get(t_) in specific)]

    def _job_types_for(self, cv, ai):
        """v9.3: the job type is read twice, independently. If the two readings disagree, or either is unsure,
        the job carries every candidate type, so only licenses covering all of them get the card."""
        if not ai.get("job_type"):
            return []
        types = {ai["job_type"]}
        low, boundary = cv["text"].lower(), boundary_types(cv["text"]) if self.fx("v93") else set()
        if self.fx("v93"):
            # plain-code guardrails for job types where a license boundary matters (added whatever the AI says)
            types |= {jt for pat, jt in KEYWORD_TYPES if re.search(pat, low) and jt in JOB_TYPES.get(ai["trade"], [])}
        if ai.get("job_type_conf", 1) < 0.8 and ai.get("alt_job_type"):
            types.add(ai["alt_job_type"])
        if self.fx("v93"):
            ai2 = cv.get("ai2") or self.sim.ai_intake.classify_intake(cv["text"], cv["_sim_truth"])
            if cv.get("trade_choice"):
                # the homeowner chose the trade: keep the readings and plain-keyword job types of that trade (D-102),
                # otherwise the broad type for it, whose job types "Which fits best?" then lists (jt_options)
                chosen = cv["trade_choice"]
                types = {rd["job_type"] for rd in (cv.get("ai") or {}, ai2) if rd.get("trade") == chosen and rd.get("job_type")}
                types |= {jt for pat, jt in KEYWORD_TYPES if re.search(pat, low) and JT_TRADE[jt] == chosen}
                types = types or {f"{chosen}_other"}
            if ai2.get("job_type") and ai2.get("trade") == ai["trade"]:
                types.add(ai2["job_type"])
                if ai2.get("job_type_conf", 1) < 0.8 and ai2.get("alt_job_type"):
                    types.add(ai2["alt_job_type"])
        return sorted(types | boundary)               # license-boundary keyword types stay whatever the trade (D-105)

    def final_text_gate(self, text, trade):
        """v9.3: last plain-code pass (no AI). Anything that still looks like a name, contact phrase or a run of
        number words removes the rest of that sentence. If little is left, the card uses a generic line."""
        t = re.sub(r"\b(ask for|my name is|this is|i'm|i am|it's)\s+[A-Z][a-z]+\d*\b[^.!?]*", "", text)
        t = re.sub(r"\b(my number|my cell|call me|text me|reach me|contact me|phone)\b[^.!?]*", "", t, flags=re.I)
        t = re.sub(r"[^.!?]*\b(zero|one|two|three|four|five|six|seven|eight|nine|oh)(\W+(zero|one|two|three|four|five|six|seven|eight|nine|oh)){2,}\b[^.!?]*", "", t, flags=re.I)
        t = re.sub(r"(\d\D{0,2}){7,}", "", t)                                      # 7+ digits in any spacing
        t = re.sub(r"\s{2,}", " ", t).strip(" ,;")
        if len(t) < 12:
            t = f"{trade.title()} job (details on the job page)"
        return t

    def scrub(self, text):
        t = PHONE_RE.sub("[phone removed]", text)
        t = EMAIL_RE.sub("[email removed]", t)
        t = ADDR_RE.sub("[address removed]", t)
        return t

    # ------------------------------------------------------------------ contractors: eligibility and job cards
    def license_ok(self, co):
        lc = co.get("license_checked_at")
        if lc is None or co.get("license_status") != "ACTIVE":
            return False
        if self.fx("v93"):
            for k in ("license_expires", "bond_cancel"):          # dates shown on the state record
                if co.get(k) is not None and self.sim.now >= co[k]:
                    return False
        return self.sim.now - lc <= self.cfg["license_recheck_days"] * DAY

    def matches(self, c, r):
        """v9.3: the license class allows at least one candidate job type, and the business opted in to it."""
        types = r.get("job_types") or []
        bridge = RB.active()
        if bridge:
            return bool(types) and RB.card(bridge, c, types)      # T074: the app's CARD-001 over its license map
        allowed = CLASS_ALLOWS.get(c.get("license_class") or "", set())
        # the license must cover EVERY job type the AI thinks it could be; the business must want at least one of them
        return bool(types) and all(jt in allowed for jt in types) and any(jt in c["checklist"] for jt in types)

    def eligible(self, town, trade, check=True):
        out = []
        for c in self.contractors.values():
            if c["status"] != "active":
                continue
            if trade == "general_licensed":
                if c["trade"] == "handyman":
                    continue
            elif c["trade"] != trade:
                continue
            if town not in c["towns"]:
                continue
            if check and not self.license_ok(c):
                continue
            if self.fx("v93") and self.sim.now < c.get("welcome_at", 0):
                continue                                          # no job cards before the welcome text (with STOP/HELP) has gone out
            out.append(c)
        return out

    def send_job_cards(self, r, widen=False):
        pool = self.eligible(r["town"], r["trade"])
        if self.fx("v93") and self.cfg.get("job_matching", True):
            full = pool
            pool = [c for c in full if self.matches(c, r)]
            if not pool and not widen and r.get("job_types"):
                # nobody's checklist covers it: offer it to licensed businesses that allow 'jobs nobody else covers'
                primary = r["job_types"]
                pool = [c for c in full if c.get("overflow", True) and all(jt in CLASS_ALLOWS.get(c.get("license_class") or "", set()) for jt in primary)]
                if pool:
                    r["overflow_sent"] = True
        if widen:
            pool = [c for c in self.contractors.values() if c["status"] == "active" and c["trade"] == r["trade"] and self.license_ok(c)
                    and r["town"] not in c["towns"] and r["town"] in c.get("neighbor_towns", [])]
            if self.fx("v93") and self.cfg.get("job_matching", True):
                pool = [c for c in pool if self.matches(c, r)]
        pool = [c for c in pool if c["id"] not in [self.cards[k]["co"] for k in r["cards"]]]
        pool.sort(key=lambda c: (c["cards_sent"], self.sim.rng.random()))
        if not self.fx("v93"):
            pool = pool[: self.cfg["max_cards_per_request"]]      # v9.3: every qualified business that opted in gets the card
        if not pool and not widen:
            self.log("no_eligible_contractors", request=r["id"])
            if self.fx("v93") and not any(self.contractors[self.cards[k]["co"]] for k in r["cards"]):
                # no licensed business in town covers this kind of job: say so now instead of waiting a day
                self.set_status(r, "NOT_COVERED")
                self.demand_log = getattr(self, "demand_log", []) + [(self.sim.now, r["trade"], tuple(r.get("job_types") or []))]
                self.text(self.phone_of(r), f"Sorry, none of our local businesses cover this kind of {r['trade']} work yet (request {r['id']}). We've noted it and will text you if that changes.", "not_covered", r["id"], conversational=True)
                return
        if self.fx("v93"):
            # a fresh state-record check (if the last one is over 2 hours old) for each contractor about to get a card
            for c in list(pool):
                if c["trade"] != "handyman" and self.sim.now - (c.get("license_checked_at") or -1e9) > 12 * 60:
                    self.check_license(c["id"])
            pool = [c for c in pool if c["status"] == "active" and self.license_ok(c)]
        for c in pool:
            kid = self.stable_id("K", r["id"], c["id"]) if self.fx("v93") else self.new_id("K", len(self.cards))
            card_photos = [p["card_version"] for p in r["photos"] if p["card_version"]]
            self.cards[kid] = dict(id=kid, req=r["id"], co=c["id"], at=self.sim.now, photos=card_photos, desc=r["desc"])
            r["cards"].append(kid)
            c["cards_sent"] += 1
            self.text(c["phones"][0], f"New {r['trade']} job {r['id']} in {r['town']} {r['zip']}{' (URGENT)' if r['urgent'] else ''}: {r['desc'][:120]} Quote: laftly.example/j/{kid}", "job_card", r["id"], media=card_photos)
        if not widen:
            start = self.next_open(self.sim.now)
            self.schedule_at(self.add_business(start, 60), "t_nudge", r["id"])
            self.schedule_at(self.add_business(start, 120), "t_widen", r["id"])
            r["cmp_deadline"] = self.add_business(start, 240)
            self.schedule_at(r["cmp_deadline"], "t_compare", r["id"])
            d0 = r["created"] - r["created"] % DAY
            # v9.3: the 'no quotes yet' check runs at 6 p.m., leaving 3 hours for retries and email before the 9 p.m. promise
            self.schedule_at(d0 + DAY + (18 * 60 if self.fx("v93") else CLOSE_H * 60 - 1), "t_promise", r["id"])
            n = len(pool)
            ask_email = self.fx("v93") and not self.homeowners[r["ho"]].get("email")
            self.text(self.phone_of(r), f"{n} local {r['trade']} contractor{'s have' if n != 1 else ' has'} your job. Quotes usually start within a few hours, 8 a.m.-9 p.m. Request {r['id']}." + (" Want updates by email too, in case a text doesn't arrive? Reply with your email." if ask_email else ""), "status", r["id"], conversational=True)
            r["first_status_sent"] = self.sim.now

    def phone_of(self, r):
        return self.vault[self.homeowners[r["ho"]]["contact"]]["phone"]

    def t_nudge(self, rid):
        r = self.requests[rid]
        if r["status"] == "OPEN" and not r["quotes"]:
            for k in r["cards"]:
                self.text(self.contractors[self.cards[k]["co"]]["phones"][0], f"Reminder: job {rid} is waiting for quotes.", "nudge", rid)

    def t_widen(self, rid):
        r = self.requests[rid]
        if r["status"] == "OPEN" and not r["quotes"]:
            self.send_job_cards(r, widen=True)

    def t_compare(self, rid):
        r = self.requests[rid]
        if r["status"] in ("OPEN", "NO_QUOTES_YET") and r["quotes"]:
            self.quotes_ready(r)

    def t_promise(self, rid):
        r = self.requests[rid]
        if r["status"] == "OPEN" and not r["quotes"]:
            self.set_status(r, "NO_QUOTES_YET")
            self.text(self.phone_of(r), f"No quotes yet for request {rid}. We're still asking local contractors and will text you as soon as one comes in. " + (f"Reply CLOSE {rid} to close it." if self.fx("hardening") else "Reply CANCEL to stop."), "no_quotes_yet", rid)
            self.schedule_in(5 * DAY, "t_close_no_quotes", rid)

    def t_close_no_quotes(self, rid):
        r = self.requests[rid]
        if r["status"] == "NO_QUOTES_YET":
            self.set_status(r, "CLOSED_NO_QUOTES")
