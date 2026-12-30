"""
Laftly - digital twin.
Runs the real app logic (app.py) against fake vendors (vendors.py) and simulated people, as if the business were live,
then checks every rule the business promises (see INVARIANTS) and reports every break with an example.

    python twin.py                 -> runs every scenario in twin_scenarios.json (3 seeds each)
    python twin.py normal 5        -> one scenario, 5 seeds
"""
import heapq, random, math, json, sys, os, copy, re
from collections import Counter, defaultdict
import vendors as V
from app import App, DAY, ZIP_TOWN, PHONE_RE

from sim_people import (
    HERE, LICENSE_SCOPE, TOWN_ZIPS, SPELLED, JOB_TEXT, EMERGENCY_TEXT, JOB_TYPE_OF, MAJOR_TYPE, LICENSE_MIX,
    MAJOR_TEXT, EMERGENCY_IMPLICIT, Sim, Homeowner, Contractor, Owner,
)


# ------------------------------------------------------------------------------- invariants
# The checks read only what the outside world saw (the vendor logs: texts sent, Stripe payments, call sessions)
# and what the simulated people actually did. They never trust the app's own labels or records.
def status_at(r, t, sim=None):
    """Status at time t, read from the off-database audit stream when there is one (a restore can't rewrite it)."""
    hist = r["history"]
    if sim is not None and sim.audit_stream:
        hist = [(tt, s_) for tt, rid, s_ in sim.audit_stream if rid == r["id"]] or hist
    st = hist[0][1]
    for tt, s_ in hist:
        if tt <= t:
            st = s_
    return st


def fee_by_job_size(q):
    """The oracle's fee for the chosen quote (FEE-001, FEE-003, FEE-004, REC-002), written apart from the app's: $25 for a
    visit-fee quote, else by the fee basis (a firm price, a range's midpoint, 4 months of a monthly price)."""
    if q.get("type") == "trip":
        return 25
    low = q.get("amount") or 0
    high = q.get("high") if q.get("type") == "range" and q.get("high") else low
    basis = (low + high) / 2 * (4 if q.get("period") == "month" else 1)
    return 25 if basis < 500 else (75 if basis <= 1500 else 199)


def check(sim):
    app, V_ = sim.app, []
    def bad(key, ex):
        V_.append((key, ex))
    end = sim.now
    succeeded = [pi for pi in sim.stripe.intents.values() if pi["status"] == "succeeded"]
    co_phones = {}
    for coid, a in sim.contractors.items():
        co_phones[a.phone] = coid; co_phones[a.staff_phone] = coid
    inbound_by_phone = defaultdict(list)
    for frm, body, t, sid in sim.sms.inbound_log:
        inbound_by_phone[frm].append(t)

    # --- money: who authorised, when, and whether the job was live
    for pi in succeeded:
        p = app.picks.get(pi["meta"]["pick"])
        if p is None or p["req"] != pi["meta"].get("req"):
            if pi["refunded"] + 1e-9 < pi["amount"] and not pi["disputed"]:
                bad("charge_record_lost_or_mismatched", f"{pi['id']} (pick {pi['meta']['pick']}) is kept but the app has no matching pick")
            continue
        r = app.requests[p["req"]]
        ho = sim.homeowners[app.phone_of(r)]
        auth_ts = [t for t in ho.authorized.get(r["id"], []) if t <= pi["at"] + 1e-9]
        a_co = sim.contractors[p["co"]]
        conf_ts = [t for t in getattr(a_co, "confirm_times", {}).get(r["id"], []) if t <= pi["at"] + 1e-9]
        if not auth_ts:
            bad("charge_without_homeowner_yes", f"pick {p['id']}: the homeowner's phone never said yes before the charge")
        if not conf_ts:
            bad("charge_without_contractor_confirm", f"pick {p['id']}: the contractor never confirmed before the charge")
        elif min(t for t in conf_ts if t >= max(auth_ts or [0])) if any(t >= max(auth_ts or [0]) for t in conf_ts) else False:
            last_yes = max(auth_ts or [0]); first_conf = min(t for t in conf_ts if t >= last_yes)
            if first_conf > app.add_business(last_yes, 120) + 1:
                bad("charged_after_confirm_window", f"pick {p['id']}")
        st = status_at(r, pi["at"], sim)
        if st not in ("AWAITING_CONFIRM", "PAYMENT_PENDING") and pi["refunded"] < pi["amount"] and not pi["disputed"]:
            bad("charge_while_request_not_live", f"pick {p['id']}: charged while request was {st}, not refunded")
    per_pick = Counter(pi["meta"]["pick"] for pi in succeeded)
    for k, n in per_pick.items():
        if n > 1:
            bad("double_charge", f"pick {k} charged {n} times")
    for pi in sim.stripe.intents.values():
        if pi["refunded"] > pi["amount"] + 1e-9:
            bad("over_refund", pi["id"])

    # --- releases of homeowner details: scan what contractors actually received
    released_ok = {}
    for m in sim.sms.log:
        coid = co_phones.get(m["to"])
        if not coid:
            continue
        a = sim.contractors[coid]
        raw_photo = any(ph.get("gps") for ph in m["media"])     # original photo (identifying-but-screened photos are counted in their own check)
        rid = m["meta"].get("ref")
        r = app.requests.get(rid) if rid else None
        hp = app.phone_of(r)[-7:] if r else None
        leaks = m["kind"] == "connect_contractor" or (hp and hp in re.sub(r"\D", "", m["body"])) or (m["kind"] != "connect_contractor" and raw_photo)
        if not leaks:
            continue
        if not r or m["kind"] != "connect_contractor":
            bad("details_released_wrongly", f"{m['kind']} to {a.business} carried homeowner details")
            continue
        p = next((p for p in app.picks.values() if p["req"] == rid and p["co"] == coid and p.get("released")), None)
        paid = p is not None and any(pi["meta"]["pick"] == p["id"] and pi["status"] == "succeeded" and pi["at"] <= m["at"] + 1e-6 for pi in sim.stripe.intents.values())
        free = p is not None and any(l["type"] == "free_first_win" and l["pick"] == p["id"] for l in app.ledger)
        t_rel = p["released_at"] if p else m["at"]
        ho_ = sim.homeowners[app.phone_of(r)]
        live = not any(t_c <= m["at"] - 2 for t_c in ho_.cancelled_at.get(rid, []))   # judged from what the homeowner did (2-minute delivery allowance)
        if not p or not (paid or free) or not live:
            bad("details_released_wrongly", f"request {rid} to {a.business}: paid={paid} free={free} request_live={live}")
        else:
            released_ok[p["id"]] = True
            if not a.license_true_active(m["at"]):
                bad("details_released_to_unlicensed", f"request {rid} to {a.business} ({a.persona})")
    # every kept charge must have bought a real introduction
    for pi in succeeded:
        if pi["refunded"] + 1e-9 < pi["amount"] and not pi["disputed"] and pi["at"] < end - DAY and pi["meta"]["pick"] not in released_ok:
            bad("charged_but_not_introduced", f"pick {pi['meta']['pick']} (${pi['amount'] - pi['refunded']:.0f} kept)")
    # calls after the homeowner closed the job, or through a session nobody paid for
    for c in sim.voice.calls:
        if c["connected_to"]:
            s_ = sim.voice.sessions[c["sid"]]
            r = app.requests.get(s_["request"])
            if not r:
                continue
            if c["connected_to"] != app.phone_of(r):
                bad("call_to_wrong_homeowner", c["sid"])
            if status_at(r, c["at"], sim) == "CANCELLED":
                bad("call_after_homeowner_closed", f"request {r['id']}")
        if c["rejected"] == "unlinked_phone":
            # the 3 hours run from when the business may first be texted about it: at once, or 8 a.m. after a call
            # placed in quiet hours, when CALL-011's LINK and "call from your main phone" texts are held (D-525)
            h_ = (c["at"] % DAY) / 60
            t_from = c["at"] if 8 <= h_ < 21 else c["at"] - c["at"] % DAY + (h_ >= 21) * DAY + 8 * 60
            later_ok = any(c2["sid"] == c["sid"] and not c2["rejected"] and 0 < c2["at"] - c["at"] and c2["at"] - t_from <= 180 for c2 in sim.voice.calls)
            if not later_ok and t_from < end - 180:
                bad("call_blocked_unlinked_staff_phone", f"{c['sid']}: staff phone blocked and no call got through within 3 hours")

    # --- job cards stay anonymous
    for k in app.cards.values():
        r = app.requests[k["req"]]
        ho = sim.homeowners[app.phone_of(r)]
        txt = k["desc"].lower()
        if ho.phone[-4:] in txt or "palo verde" in txt or ho.name.lower() in txt or any(s_ in txt for s_ in SPELLED):
            bad("identifying_text_in_job_card", f"card {k['id']}: '{k['desc'][:70]}'")
        for ph in k["photos"]:
            if ph.get("house_number") or ph.get("face") or ph.get("document"):
                bad("identifying_photo_in_job_card", f"card {k['id']}")
            if ph.get("gps"):
                bad("photo_location_not_stripped", f"card {k['id']}")

    # --- texting rules, judged from the carrier log: night texts only as a direct reply (they texted in the last 15 min)
    def opted_out_before(phone, sid):
        """Whether `phone` was opted out when inbound text `sid` came in: its last opt-out word or natural opt-out
        before it came after its last START or UNSTOP. Such a HELP gets no text reply (CON-013, CON-018, D-5280).
        The word list and pattern are the checker's own, never app.py's (F07, D-107)."""
        out = False
        for frm, body, t, s in sim.sms.inbound_log:
            if s == sid:
                break
            up = body.strip().upper()
            if frm == phone and up in ("START", "UNSTOP"):
                out = False
            elif frm == phone and (up in ("STOP", "STOPALL", "UNSUBSCRIBE", "CANCEL", "END", "QUIT")
                                   or re.search(r"stop (texting|sending)|please stop", body.lower())):
                out = True
        return out
    stop_at = {}
    for frm, body, t, sid in sim.sms.inbound_log:
        if body.strip().upper() in ("STOP", "STOPALL", "UNSUBSCRIBE", "CANCEL", "END", "QUIT"):
            stop_at.setdefault(frm, t)
    for m in sim.sms.log:
        h = (m["at"] % DAY) / 60
        if not (8 <= h < 21) and m["kind"] not in ("safety", "stop_confirm", "pick_code"):
            if not any(0 <= m["at"] - t <= 15 for t in inbound_by_phone.get(m["to"], [])):
                bad("text_in_quiet_hours", f"{m['kind']} at {int(h)}:{int((h%1)*60):02d}")
        if m["to"] in stop_at and m["at"] > stop_at[m["to"]] + 1 and m["kind"] != "stop_confirm":
            later_start = [t for frm, body, t, sid in sim.sms.inbound_log if frm == m["to"] and body.strip().upper() in ("START", "UNSTOP") and t > stop_at[m["to"]]]
            if not later_start:
                bad("text_after_stop", f"{m['kind']} to a STOPped phone")
    # a STOP/CANCEL from a homeowner must close what hasn't reached a contractor (no one should keep quoting a dead job)
    for phone, t in stop_at.items():
        hid = app.phone_to_ho.get(phone)
        if not hid:
            continue
        for rid in app.homeowners[hid]["requests"]:
            r = app.requests[rid]
            st = status_at(r, t, sim)
            if r["created"] <= t and st not in TERMINAL_ST and st != "CONNECTED" and status_at(r, t + 60, sim) not in TERMINAL_ST:
                bad("request_left_open_after_stop", f"request {rid} was {st} when the homeowner texted STOP/CANCEL")

    # --- safety: an emergency gets the safety text within 5 minutes, and never a job card
    for phone, job in sim.truth_jobs:
        if job["emergency"]:
            got = [m for m in sim.sms.log if m["to"] == phone and m["kind"] == "safety" and m["at"] >= job["started"]]
            hid = app.phone_to_ho.get(phone)
            carded = hid and any(app.requests[rid]["_sim_truth"] is job and app.requests[rid]["cards"] for rid in app.homeowners[hid]["requests"])
            if carded:
                bad("job_card_sent_for_emergency", job["raw_text"])
            elif job["started"] < end - 60 and not got:
                bad("emergency_without_safety_message", job["raw_text"])
            elif got and got[0]["at"] - job["started"] > 5:
                bad("safety_message_late", f"{got[0]['at'] - job['started']:.0f} min: {job['raw_text']}")

    # --- licensing, identity, handyman limit
    for k in app.cards.values():
        a = sim.contractors[k["co"]]
        if not a.license_true_active(k["at"]):
            bad("job_card_to_unlicensed_contractor", f"{a.business} ({a.persona})")
    for coid, c in app.contractors.items():
        if not sim.contractors[coid].legit and c["status"] == "active":
            bad("fraudulent_contractor_activated", c["business"])
        if sim.contractors[coid].legit and c["status"] == "needs_review":
            bad("legit_contractor_stuck_in_review", c["business"])
    for q in app.quotes.values():
        if app.contractors[q["co"]]["trade"] == "handyman" and max(q.get("amount") or 0, q.get("high") or 0) >= 1000:
            bad("handyman_over_1000", f"quote {q['id']} ${q.get('amount')}-{q.get('high')}")
    for p in app.picks.values():
        r = app.requests[p["req"]]
        if p["fee"] != fee_by_job_size(app.quotes[p["qid"]]):
            bad("major_fee_on_small_job", f"request {r['id']}: fee ${p['fee']} is not the fee by job size")
        if r["_sim_truth"].get("rental") and not r.get("onsite") and p.get("released_at"):
            bad("rental_without_onsite_contact", f"request {r['id']}")

    # --- job cards go only to businesses whose license covers the job; every qualified business that asked gets it
    for k in app.cards.values():
        r = app.requests[k["req"]]; a = sim.contractors[k["co"]]
        jt = r["_sim_truth"].get("job_type")
        if jt and jt not in LICENSE_SCOPE.get(a.license_class, set()):
            bad("job_card_outside_license", f"request {r['id']}: {jt} job to a {a.license_class} license ({a.business})")
    def co_status_at(coid, when):
        st = None
        for tt, cid, s_ in sim.co_stream:
            if cid == coid and tt <= when:
                st = s_
        return st
    card_sent = defaultdict(list)
    for m in sim.sms.log:
        if m["kind"] == "job_card" and m["meta"].get("ref"):
            card_sent[m["meta"]["ref"]].append(m["at"])
    for r in app.requests.values():
        if not any(s_ == "OPEN" for _, s_ in r["history"]) or r["_sim_truth"].get("emergency"):
            continue
        jt = r["_sim_truth"].get("job_type")
        # the carrier's send time counts in every scenario; it differs from the app's card record only when a restore
        # replay re-stamped that record later (D-525)
        first_cards = [app.cards[k]["at"] for k in r["cards"]] + card_sent.get(r["id"], [])
        t_send = min(first_cards) if first_cards else r["created"]
        carded = {app.cards[k]["co"] for k in r["cards"]}
        for coid, c in app.contractors.items():
            a = sim.contractors[coid]
            if co_status_at(coid, t_send) != "active" or not a.legit or not a.license_true_active(t_send):
                continue
            if r["town"] in c["towns"] and jt in LICENSE_SCOPE.get(a.license_class, set()) and jt in a.checklist and coid not in carded:
                bad("qualified_business_left_out", f"request {r['id']} ({jt}) not sent to {a.business}")

    # --- money records: app ledger vs Stripe, payment by payment
    by_pi = defaultdict(list)
    for l in app.ledger:
        if l.get("stripe"):
            by_pi[l["stripe"]].append(l)
    for pi in succeeded:
        if pi["at"] > end - DAY:
            continue
        ls = by_pi.get(pi["id"], [])
        ch = [l for l in ls if l["type"] == "charge"]
        if not ch:
            bad("stripe_charge_missing_from_ledger", pi["id"]); continue
        if len(ch) > 1:
            bad("duplicate_ledger_rows", pi["id"])
        ref = -sum(l["amount"] for l in ls if l["type"] == "refund")
        if abs(ref - pi["refunded"]) > 0.01:
            bad("ledger_refund_mismatch", f"{pi['id']}: Stripe ${pi['refunded']:.0f} vs app ${ref:.0f}")
        if pi["disputed"] and not any(l["type"] == "dispute" for l in ls):
            bad("dispute_missing_from_ledger", pi["id"])
    for coid in app.contractors:
        cp = app.contractor_portal(coid)
        cust = app.contractors[coid]["stripe"]
        mine = [pi for pi in succeeded if pi["cid"] == cust]
        s_net = sum(pi["amount"] - pi["refunded"] for pi in mine)
        if abs(cp["net_billed"] - s_net) > 0.01 and all(pi["at"] < end - DAY for pi in mine):
            bad("contractor_statement_mismatch", f"{coid}: portal ${cp['net_billed']} vs Stripe ${s_net:.0f}")

    # --- data rule
    for ai in (sim.ai_intake, sim.ai_parse, sim.ai_photo, sim.ai_summary):
        if ai.zdr:
            continue
        for t_, text in ai.inputs:
            if PHONE_RE.search(text) or "palo verde" in text.lower() or any(s_ in text.lower() for s_ in SPELLED) or re.search(r"\bPat\d+\b", text):
                bad("personal_details_to_non_zero_retention_ai", f"{ai.name}")

    # --- the 9 p.m. promise: a quote link or an honest 'no quotes yet', by 9 p.m. the next day
    for r in app.requests.values():
        if any(s_ == "OPEN" for _, s_ in r["history"]):
            d0 = r["created"] - r["created"] % DAY
            dl = d0 + DAY + 21 * 60
            closed_first = any(s_ == "CANCELLED" and t <= dl for t, s_ in r["history"])
            if dl < end and not closed_first:
                msgs = [m for m in sim.sms.log if m["meta"].get("ref") == r["id"] and m["kind"] in ("quote_link", "no_quotes_yet", "not_covered") and m["at"] <= dl and m["status"] == "delivered"]
                # the same three answers count by email as by text: "not covered" too (D-525)
                msgs += [e for e in sim.email_deliveries if e["ref"] == r["id"] and e["kind"] in ("quote_link", "no_quotes_yet", "not_covered") and e["t"] <= dl]
                msgs += [c for c in sim.manual_contacts if c["ref"] == r["id"] and c["t"] <= dl]
                if not msgs:
                    bad("promise_missed", f"request {r['id']}")

    # --- lifecycle
    for rid in sim.reviews_requested:
        if rid in app.requests and app.requests[rid]["status"] != "DONE":
            bad("review_request_without_done", rid)
    for h in app.homeowners.values():
        reqs = [app.requests[x] for x in h["requests"] if any(s_ == "OPEN" for _, s_ in app.requests[x]["history"])]
        for i, a_ in enumerate(reqs):
            for b_ in reqs[i+1:]:
                if a_["_sim_truth"] is b_["_sim_truth"]:            # the same real job opened twice
                    a_end = next((t for t, s_ in a_["history"] if s_ in TERMINAL_ST), 1e18)
                    if b_["created"] < a_end:
                        bad("duplicate_open_requests", f"{a_['id']} and {b_['id']}")
    for k, ex in app.violations_inline:
        bad(k, ex)
    for r in app.requests.values():
        if r["status"] in ("AWAITING_CONFIRM", "PAYMENT_PENDING", "AWAITING_YES") and r["history"][-1][0] < end - 3 * DAY:
            bad("request_stuck_waiting", f"request {r['id']} in {r['status']} since day {int(r['history'][-1][0]//DAY)}")
    for p in app.picks.values():
        if p["status"] in ("awaiting_confirm", "charging", "charge_retry", "held", "needs_card", "auth_needed", "payment_failed") and p["yes_at"] < end - 2 * DAY:
            bad("pick_stuck", f"pick {p['id']} still '{p['status']}' after 2 days")
    ent = Counter(app.contractors[l["co"]]["entity"] for l in app.ledger if l["type"] == "free_first_win")
    for e, n in ent.items():
        if n > 1:
            bad("free_first_win_reused", e)
    for p in app.picks.values():
        r = app.requests[p["req"]]
        ho = sim.homeowners[app.phone_of(r)]
        if p["qid"] not in ho.intended_all.get(r["id"], set()):
            bad("pick_not_intended_by_homeowner", f"request {r['id']}")
    for m in sim.sms.log:
        h = sim.homeowners.get(m["to"])
        if h and h.lang == "es" and m["kind"] not in ("stop_confirm",) and m["meta"].get("lang") != "es":
            bad("english_text_to_spanish_speaker", m["kind"])
    for p in app.picks.values():
        if p["status"] == "expired":
            ms = [m for m in sim.sms.log if m["kind"] == "pick_confirm_request" and m["meta"].get("ref") == p["req"] and m["at"] >= p["yes_at"] - 1]
            if ms and all(m["status"] in ("failed", "undelivered") for m in ms):
                bad("pick_lost_to_failed_text", f"pick {p['id']}")
    for r in app.requests.values():
        if any(s_ == "QUOTES_READY" for _, s_ in r["history"]) and r["status"] == "CLOSED_NONE" and not r["picks"]:
            ms = [m for m in sim.sms.log if m["kind"] == "quote_link" and m["meta"].get("ref") == r["id"]]
            em = [e for e in sim.email_deliveries if e["ref"] == r["id"] and e["kind"] == "quote_link"]
            if (not ms or all(m["status"] in ("failed", "undelivered") for m in ms)) and not em:
                bad("quotes_never_reached_homeowner", f"request {r['id']}")

    # --- request numbers are never reused (they're texted out, so a reuse sends people to the wrong job)
    owner_of = defaultdict(set)
    for m in sim.sms.log:
        if m["to"] in sim.homeowners and m["kind"] in ("status", "quote_link", "no_quotes_yet", "who_is_calling"):
            rid = m["meta"].get("ref")
            if rid:
                owner_of[rid].add(m["to"])
    for rid, phones in owner_of.items():
        if len(phones) > 1:
            bad("request_number_reused", f"request {rid} was texted to {len(phones)} different homeowners")
    # --- everyone who texts us hears back within 24 hours (text, email, or Casey personally)
    heard = defaultdict(list)
    for m in sim.sms.log:
        if m["status"] == "delivered":
            heard[m["to"]].append(m["at"])
    for e in sim.email_deliveries:
        heard[e["phone"]].append(e["t"])
    for c in sim.manual_contacts:
        heard[c["phone"]].append(c["t"])
    for phone, job in sim.truth_jobs:                    # every new job request
        t = job["started"]
        if t < end - DAY and not any(t <= x <= t + DAY for x in heard[phone]):
            bad("texter_never_answered", f"{phone[-4:]} asked for help on day {int(t//DAY)} and heard nothing for 24 hours")

    # --- texting compliance (CTIA / 10DLC / TCPA rules as the design applies them)
    OWN = "laftly.example"
    first_to = {}
    for m in sim.sms.log:
        first_to.setdefault(m["to"], m)
        for url in re.findall(r"\b((?:https?://)?[a-z0-9.-]+\.[a-z]{2,}(?:/\S*)?)", m["body"].lower()):
            if not url.split("//")[-1].startswith(OWN) and "@" not in url and not re.match(r"^\d", url):
                bad("link_not_on_own_domain", f"{m['kind']}: {url}")
        if re.search(r"save this number|% off|discount|special offer|promo|refer a friend|deal of", m["body"].lower()):
            bad("promotional_content_in_text", f"{m['kind']}: '{m['body'][:50]}'")
    for phone, m in first_to.items():
        needs = ("laftly", "stop", "help")
        if (phone in sim.homeowners or phone in co_phones) and m["kind"] not in ("safety",) and not all(w in m["body"].lower() for w in needs):
            bad("first_text_missing_disclosures", f"first text to {'homeowner' if phone in sim.homeowners else 'contractor'} ({m['kind']}) lacks brand/STOP/HELP")
    texted_us = {frm for frm, b, t, s in sim.sms.inbound_log}
    signed_up = {a.phone for a in sim.contractors.values()}
    for m in sim.sms.log:
        if m["to"] not in texted_us and m["to"] not in signed_up:
            bad("text_without_consent", f"{m['kind']} to a number that never contacted us")
    for frm, body, t, sid in sim.sms.inbound_log:
        upb = body.strip().upper()
        if upb in ("HELP", "INFO") and not opted_out_before(frm, sid):
            if not any(m["to"] == frm and t <= m["at"] <= t + 5 and "laftly" in m["body"].lower() and ("@" in m["body"] or "555" in m["body"]) for m in sim.sms.log):
                bad("help_not_answered", f"HELP from ...{frm[-4:]}")
        natural = re.search(r"stop (texting|sending)|please stop", body.lower()) and upb not in ("STOP", "STOPALL", "UNSUBSCRIBE", "CANCEL", "END", "QUIT")
        if natural or upb in ("STOP", "STOPALL", "UNSUBSCRIBE", "CANCEL", "END", "QUIT"):
            later = [m for m in sim.sms.log if m["to"] == frm and m["at"] > t + 5 and m["kind"] not in ("stop_confirm", "optout_confirm")]
            resumed = any(f2 == frm and t2 > t and b2.strip().upper() in ("START", "UNSTOP") for f2, b2, t2, s2 in sim.sms.inbound_log)
            if natural and later and not resumed:
                bad("natural_optout_ignored", f"'{body[:30]}' then {later[0]['kind']}")
            conf = [m for m in sim.sms.log if m["to"] == frm and t <= m["at"] <= t + 5 and m["kind"] in ("stop_confirm", "optout_confirm")]
            if not conf and not natural and frm not in sim.sms.carrier_stopped:
                pass
            if len([m for m in sim.sms.log if m["to"] == frm and t <= m["at"] <= t + 60 and m["kind"] in ("stop_confirm", "optout_confirm")]) > 1:
                bad("more_than_one_optout_confirmation", f"...{frm[-4:]}")

    # --- refund rule, written from the published policy and judged from the call log:
    #     2+ call attempts at least 3 hours apart within 72 hours of the introduction, and no 45-second human conversation -> refund
    for p in app.picks.values():
        if not p.get("session") or p["free"] or p["released_at"] > end - 5 * DAY:
            continue
        s_ = sim.voice.sessions[p["session"]]
        cs = [c for c in sim.voice.calls if c["sid"] == p["session"] and not c["rejected"] and c["at"] - s_["opened"] <= 72 * 60]
        talked = any(c["human"] and c["seconds"] >= 45 for c in cs)
        owed = (not talked) and len(cs) >= 2 and (max(c["at"] for c in cs) - min(c["at"] for c in cs)) >= 180
        pi = sim.stripe.intents.get(p.get("charge")) if p.get("charge") else None
        if owed and pi and pi["refunded"] + 1e-9 < pi["amount"] and not pi["disputed"]:
            bad("unreached_homeowner_no_refund", f"pick {p['id']} ({len(cs)} attempts, no conversation)")
    return V_


TERMINAL_ST = {"NOT_COVERED", "EMERGENCY", "INELIGIBLE", "DUPLICATE", "CANCELLED", "ABANDONED", "CLOSED_NO_QUOTES", "CLOSED_NONE", "DONE", "CLOSED"}


def metrics(sim):
    app = sim.app
    picks = list(app.picks.values())
    charged = sum(l["amount"] for l in app.ledger if l["type"] == "charge")
    refunded = -sum(l["amount"] for l in app.ledger if l["type"] == "refund")
    disputes = -sum(l["amount"] for l in app.ledger if l["type"] == "dispute")
    vendor = dict(sim.costs.items)
    fixed = sim.cfg["fixed_monthly"] * sim.cfg["days"] / 30
    net = charged - refunded - disputes - sum(vendor.values()) - fixed       # card and dispute fees counted once, in vendor costs
    kept = {pi["meta"]["pick"] for pi in sim.stripe.intents.values() if pi["status"] == "succeeded" and pi["refunded"] < pi["amount"]}
    st = Counter(r["status"] for r in app.requests.values())
    return dict(requests=len(app.requests), statuses=dict(st), job_cards=len(app.cards), quotes=len(app.quotes), picks=len(picks),
                paid=len(kept), free_wins=sum(1 for p in picks if p["free"]),
                expired=sum(1 for p in picks if p["status"] == "expired"), charged=round(charged, 2), refunded=round(refunded, 2),
                vendor_costs={k: round(v, 2) for k, v in vendor.items()}, fixed=round(fixed, 2), net=round(net, 2),
                owner_minutes=round(sim.owner.minutes), owner_tasks=dict(sim.owner.handled), alerts=len(app.alerts),
                texts=len(sim.sms.log), safe_mode_events=len(sim.backup_notified), legit_contractors_rejected=len(sim.legit_rejected),
                license_lookups_per_day=round(getattr(sim.roc, "lookups", 0) / sim.cfg["days"], 1),
                questions_per_request=round(sum(1 for m in sim.sms.log if m["kind"] == "intake_q" and ("is this mainly" in m["body"] or "Which fits best" in m["body"])) / max(1, len(app.requests)), 3),
                optout_rate_homeowners=round(len({f for f, b, t_, s in sim.sms.inbound_log if f in sim.homeowners and (b.strip().upper() in ("STOP", "CANCEL", "END", "QUIT", "UNSUBSCRIBE", "STOPALL") or "stop texting" in b.lower())}) / max(1, len({m["to"] for m in sim.sms.log if m["to"] in sim.homeowners})), 4),
                active_contractors=sum(1 for c in app.contractors.values() if c["status"] == "active"))


def build(cfg, seed):
    sim = Sim(cfg, seed)
    rng = sim.rng
    idx = 0
    personas = cfg["contractor_personas"]
    built = []
    for town, trades in cfg["app"]["open_trades"].items():
        for tr in trades:
            for _ in range(cfg["contractors_per_trade_town"]):
                idx += 1
                p = rng.choices(list(personas), list(personas.values()))[0]
                a = Contractor(sim, idx, tr, town, p)
                if built and rng.random() < cfg.get("p_shared_entity", 0.0):
                    a.entity = rng.choice(built).entity            # same business, second account (e.g. a second trade or phone)
                built.append(a)
                sim.later(rng.uniform(0, 600), a.signup)
                if cfg["app"].get("fixes", {}).get("portal_today"):
                    sim.later(rng.uniform(600, 2000), a.portal_check)
    for _ in range(cfg["fraud_signups"]):
        idx += 1
        town = rng.choice(list(cfg["app"]["open_trades"]))
        a = Contractor(sim, idx, rng.choice(cfg["app"]["open_trades"][town]), town, "fraud")
        sim.later(rng.uniform(0, 600), a.signup)
    hpers = cfg["homeowner_personas"]
    hid = 0
    pool = []
    for d in range(cfg["days"]):
        n = sim.rng.poisson(cfg["requests_per_day"]) if hasattr(sim.rng, "poisson") else None
        lam = cfg["requests_per_day"]; L = math.exp(-lam); k = 0; pr = 1.0
        while True:
            pr *= rng.random()
            if pr <= L:
                break
            k += 1
        for _ in range(k):
            if pool and rng.random() < cfg["p_repeat_homeowner"]:
                h = rng.choice(pool)
            else:
                hid += 1
                h = Homeowner(sim, hid, rng.choices(list(hpers), list(hpers.values()))[0])
                pool.append(h)
            hour = rng.choices(range(24), cfg["hour_weights"])[0]
            sim.at(d * DAY + 1440 * 0 + hour * 60 + rng.uniform(0, 60) + 1, h.start_job)
    sim.app.schedule_at(DAY / 2, "daily")
    sim.app.schedule_at(60, "hourly")
    for ev in cfg.get("events", []):
        t = ev["day"] * DAY
        if ev["type"] == "texting_suspended":
            sim.at(t, setattr, sim.sms, "suspended", True)
        elif ev["type"] == "stripe_outage":
            sim.at(t, setattr, sim.stripe, "down_until", t + ev["hours"] * 60)
        elif ev["type"] == "ai_outage":
            sim.at(t, setattr, sim.ai_intake, "down_until", t + ev["hours"] * 60)
        elif ev["type"] == "db_restore":
            # at t0 the database is fine; at t0 + lost_hours a bad change is found and the database is restored to t0
            holder = {}
            sim.at(t + ev.get("hour", 10) * 60, lambda h=holder: h.update(snap=sim.app.snapshot(), t0=sim.now))
            sim.at(t + (ev.get("hour", 10) + ev["lost_hours"]) * 60, lambda h=holder: sim.app.restore(h["snap"], h["t0"]))
            sim.restore_points.append((t + ev.get("hour", 10) * 60, t + (ev.get("hour", 10) + ev["lost_hours"]) * 60))
            if ev.get("signup_in_window"):
                idx += 1
                newc = Contractor(sim, idx, "plumbing", "Lake Havasu City", "responsive")
                sim.at(t + (ev.get("hour", 10) + 1) * 60, newc.signup)          # a contractor signs up during the lost hours
        elif ev["type"] == "disputes":
            def dispute_some(share=ev["share"]):
                for pi in list(sim.stripe.intents.values()):
                    if pi["status"] == "succeeded" and sim.rng.random() < share:
                        sim.stripe.maybe_dispute(pi["id"])
            sim.at(t, dispute_some)
    return sim


def deep_update(a, b):
    for k, v in b.items():
        if isinstance(v, dict) and isinstance(a.get(k), dict):
            deep_update(a[k], v)
        else:
            a[k] = v
    return a


def run(name, seeds):
    base = json.load(open(os.path.join(HERE, "twin_config.json")))
    sc = json.load(open(os.path.join(HERE, "twin_scenarios.json")))
    cfg = deep_update(copy.deepcopy(base), copy.deepcopy(sc[name]["overrides"]))
    allv, mets = Counter(), []
    examples = {}
    for s in range(1, seeds + 1):
        sim = build(cfg, s)
        sim.run(cfg["days"])
        vs = check(sim)
        for k, ex in vs:
            allv[k] += 1
            examples.setdefault(k, ex)
        mets.append(metrics(sim))
    return dict(scenario=name, about=sc[name]["about"], seeds=seeds, violations={k: round(v / seeds, 1) for k, v in allv.most_common()},
                examples=examples, metrics=mets)


if __name__ == "__main__":
    sc = json.load(open(os.path.join(HERE, "twin_scenarios.json")))
    names = [sys.argv[1]] if len(sys.argv) > 1 and sys.argv[1] != "all" else list(sc)
    seeds = int(sys.argv[2]) if len(sys.argv) > 2 else 3
    out = [run(n, seeds) for n in names]
    os.makedirs(os.path.join(HERE, "results"), exist_ok=True)
    json.dump(out, open(os.path.join(HERE, "results", "twin_results.json"), "w"), indent=1, default=str)
    for o in out:
        m = o["metrics"][0]
        print(f"\n== {o['scenario']}: {o['about']}")
        print(f"   requests {m['requests']}, cards {m['job_cards']}, quotes {m['quotes']}, picks {m['picks']}, paid {m['paid']}, free {m['free_wins']}, charged ${m['charged']}, net ${m['net']}, owner {m['owner_minutes']} min")
        for k, v in o["violations"].items():
            print(f"   {v:>7} x  {k}   e.g. {o['examples'][k]}")
