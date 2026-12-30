"""Shared service rules, trade vocabulary and simulation data."""

import re, json, os
import rules_bridge as RB


# homeowner texts that have an approved Spanish version (drafts in templates_es.json, for native-speaker review)
SPANISH_KINDS = {k for k in json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "templates_es.json"))) if not k.startswith("_")}


class CoRecord(dict):
    """A contractor record. Status changes are also written to an audit stream outside the database."""
    stream = None
    clock = None

    def __setitem__(self, k, v):
        if k == "status" and dict.get(self, "_live") and dict.get(self, "status") != v and CoRecord.stream is not None:
            CoRecord.stream.append((CoRecord.clock(), dict.get(self, "id"), v))
        dict.__setitem__(self, k, v)

DAY = 1440
OPEN_H, CLOSE_H = 8, 21
QH_CLOSE_H = 20        # QH-001: the app's texting window ends at 8 p.m.; the twin's texts still go until CLOSE_H (D-1593)

ZIP_TOWN = {"86403": "Lake Havasu City", "86404": "Lake Havasu City", "86405": "Lake Havasu City", "86406": "Lake Havasu City",
            "86429": "Bullhead City", "86442": "Bullhead City", "86426": "Fort Mohave", "86401": "Kingman", "86409": "Kingman"}

TRIP_FEE = 25          # FEE-004: the set tier for a visit-fee quote (the catalog's trip_fee_tier, $25 by default)
RECURRING_MONTHS = 4   # REC-002: a monthly quote's fee basis is 4 months of its price


def fee_by_job_size(q):
    """FEE-001 to FEE-005, REC-002, REC-003: the introduction fee by job size, set from the chosen quote alone: $25 under a
    $500.00 fee basis, $75 from $500.00 to $1,500.00, $199 over; never a percentage (FEE-002). The basis is a firm price,
    a range's midpoint (FEE-003) or 4 months of a monthly price (a $150-a-month pool account: $600, so $75).
    With the bridge on, the app's `payments::rules` decides (T074)."""
    bridge = RB.active()
    if bridge:
        return RB.fee(bridge, q)
    if q.get("type") == "trip":
        return TRIP_FEE
    cents = round(100 * (q.get("amount") or 0))
    if q.get("type") == "range" and q.get("high"):
        cents = (cents + round(100 * q["high"])) // 2
    if q.get("period") == "month":
        cents *= RECURRING_MONTHS
    return 25 if cents < 50000 else (75 if cents <= 150000 else 199)

# v9.3 job types and which Arizona residential license classes may do them (Ariz. Admin. Code R4-9-103).
# This table must be reviewed with the attorney / ROC before launch; it is deliberately conservative.
JOB_TYPES = {
    "plumbing": ["leak_repair", "toilet_fixture", "water_heater", "drain_sewer", "repipe", "plumbing_other"],
    "hvac": ["ac_repair", "heating_repair", "thermostat", "system_replacement", "hvac_other"],
    "electrical": ["outlets_breakers", "fixture_install", "panel_upgrade", "electrical_other"],
    "pool": ["pool_equipment", "pool_leak", "pool_other"],
    "handyman": ["drywall", "mounting", "doors", "handyman_other"],
}
CLASS_ALLOWS = {
    "R-37": set(JOB_TYPES["plumbing"]),                      # plumbing
    "R-37R-drains": {"drain_sewer"},                         # sewers and drains only
    "R-39": set(JOB_TYPES["hvac"]),                          # air conditioning and heating
    "R-39R-ac": {"ac_repair", "thermostat", "system_replacement"},
    "R-11": set(JOB_TYPES["electrical"]),                    # electrical
    "R-6": set(JOB_TYPES["pool"]),                           # pool service and repair
    "B-6": set(JOB_TYPES["pool"]),                           # pools and spas
    "HANDYMAN": set(JOB_TYPES["handyman"]),                  # no state license: small non-trade jobs under $1,000
}
KEYWORD_TYPES = [(r"\b(pool level|losing water|pool leak)", "pool_leak"),
                 (r"\b(repipe|re-pipe|whole house (plumbing|pipes))", "repipe"),
                 (r"\b(panel upgrade|new panel|upgrade (the )?panel|200 ?amp)", "panel_upgrade"),
                 (r"\b(new (ac|a/c|unit|system|furnace)|replace (the )?(ac|a/c|unit|system|furnace)|whole new)", "system_replacement"),
                 (r"\b(drain|clog|sewer|backing up|backed up)", "drain_sewer"),
                 (r"\b(toilet|sink|faucet|shower|tub)\b", "toilet_fixture"), (r"\bwater heater|no hot water", "water_heater"),
                 (r"\b(leak|leaking|drip|dripping|burst)", "leak_repair"), (r"\b(blowing warm|not cooling|ac not|a/c not|no cool|ac blowing|warm air)", "ac_repair"),
                 (r"\b(heater|heating|furnace|no heat)\b", "heating_repair"), (r"\bthermostat", "thermostat"),
                 (r"\b(outlet|breaker|tripping|no power)", "outlets_breakers"), (r"\b(install|ceiling fan|light fixture|new light)", "fixture_install"),
                 (r"\b(pump|filter|heater|motor)\b", "pool_equipment"), (r"\bdrywall|patch", "drywall"), (r"\b(hang|mount|shel|mirror|tv)", "mounting"),
                 (r"\bdoor", "doors")]
JT_NAMES = {"leak_repair": "a leak", "toilet_fixture": "toilet, sink or faucet", "water_heater": "water heater", "drain_sewer": "clogged drain or sewer line",
            "repipe": "replacing the pipes", "plumbing_other": "other plumbing", "ac_repair": "AC repair", "heating_repair": "heating repair",
            "thermostat": "thermostat", "system_replacement": "replacing the whole AC/heating system", "hvac_other": "other heating/AC",
            "outlets_breakers": "outlets or breakers", "fixture_install": "installing a light or fan", "panel_upgrade": "electrical panel upgrade",
            "electrical_other": "other electrical", "pool_equipment": "pool pump, filter or equipment", "pool_leak": "pool leak",
            "pool_other": "other pool work", "drywall": "drywall", "mounting": "hanging or mounting things", "doors": "doors", "handyman_other": "other small repair"}
TRADE_WORDS = {"plumbing": r"plumb|pipe|repip|re-pip|leak|water|drain|toilet|faucet|fontaner|plomer", "hvac": r"\bac\b|a/c|air|heat|cool|hvac|furnace|aire|calefacc",
               "electrical": r"electric|outlet|breaker|wire|light|panel|ceiling fan", "pool": r"pool|spa|piscina",
               "handyman": r"handyman|drywall|\bdoor|shel(f|ves)|mirror|\bpatch|\bhang\b"}
CLASS_TRADE = {k: next(t for t, v in JOB_TYPES.items() if CLASS_ALLOWS[k] <= set(v)) for k in CLASS_ALLOWS}
JT_TRADE = {jt: t for t, v in JOB_TYPES.items() for jt in v}
TRADE_NAMES = {"hvac": "heating/AC", "plumbing": "plumbing", "electrical": "electrical", "pool": "pool", "handyman": "handyman (small repairs)"}


def keyword_trades(text):
    """AI-011: the trades whose plain keywords start a word of the text, so "repair" never reads as "air" (D-103)."""
    low = text.lower()
    return [t for t, pat in TRADE_WORDS.items() if re.search(rf"\b(?:{pat})", low)]


def boundary_types(text):
    """D-105, D-517: the keyword job types that mark a license boundary, kept whatever trade is read or answered. The
    twin's keyword patterns are trade-relative (a bare "heater" or "install"), so one counts when the homeowner's words
    also name its trade, the stand-in for the catalog's trade-specific keyword lists (LIC-001) until T007."""
    low, named = text.lower(), keyword_trades(text)
    return {jt for pat, jt in KEYWORD_TYPES if re.search(pat, low) and JT_TRADE[jt] in named}

# allowed request status changes (anything else is a bug)
EDGES = {
    "INTAKE": {"EMERGENCY", "INELIGIBLE", "DUPLICATE", "OPEN", "CANCELLED", "ABANDONED"},
    "OPEN": {"QUOTES_READY", "NO_QUOTES_YET", "CANCELLED", "NOT_COVERED"},
    "NO_QUOTES_YET": {"QUOTES_READY", "CLOSED_NO_QUOTES", "CANCELLED"},
    "QUOTES_READY": {"AWAITING_YES", "CLOSED_NONE", "CANCELLED", "CLOSED_NO_QUOTES"},
    "AWAITING_YES": {"AWAITING_CONFIRM", "QUOTES_READY", "CANCELLED", "CLOSED_NONE"},
    "AWAITING_CONFIRM": {"PAYMENT_PENDING", "QUOTES_READY", "CLOSED_NONE", "CANCELLED"},
    "PAYMENT_PENDING": {"CONNECTED", "AWAITING_CONFIRM", "QUOTES_READY", "CLOSED_NONE", "CANCELLED"},
    "CONNECTED": {"DONE", "QUOTES_READY", "CLOSED", "CANCELLED", "CLOSED_NONE"},
}
TERMINAL = {"NOT_COVERED", "EMERGENCY", "INELIGIBLE", "DUPLICATE", "CANCELLED", "ABANDONED", "CLOSED_NO_QUOTES", "CLOSED_NONE", "DONE", "CLOSED"}

# plain-code emergency words (checked on EVERY homeowner message, before anything else, no AI needed)
EMERGENCY_WORDS = ["gas", "carbon monoxide", "co alarm", "co detector", "sparks", "sparking", "smoke", "burning smell",
                   "smells like burning", "fire", "flooding", "water everywhere", "exposed wire", "electrocuted", "shock",
                   "fuga de gas", "huele a gas", "chispas", "inundacion"]
CONSERVATIVE_WORDS = ["smell", "burning", "alarm", "head hurts", "dizzy", "hot outlet", "buzzing panel"]
STOP_WORDS = ("STOP", "STOPALL", "UNSUBSCRIBE", "CANCEL", "END", "QUIT")   # carrier/Twilio opt-out words: we can't change these
STALE_IF_CLOSED = ("connect_contractor", "who_is_calling", "pick_confirm_request", "job_card", "nudge", "quote_link", "more_quotes",
                   "reoffer", "no_quotes_yet", "call_reminder", "needs_card", "payment_failed", "auth_needed", "onsite_q", "done_check")


def up_cmd_free(up):
    return not re.match(r"^(YES|NO|DONE|PROBLEM|CLOSE|CANCEL|STOP|LIST|LINK|START|HELP|OK|SI|ME)\b", up)


NATURAL_OPTOUT = re.compile(r"\b(stop (texting|messaging|sending|contacting)|(don'?t|do not) (text|message|contact)|no more (texts|messages|job cards)|"
                            r"unsubscribe|opt ?out|remove me|take me off|revoke|leave me alone|quit texting)\b", re.I)
LIVE_PICK = ("awaiting_confirm", "charge_retry", "needs_card", "payment_failed", "auth_needed", "charging", "held")

SPELLED_CONTACT_RE = re.compile(r"\b(call|text|reach|contact)\s+me\b|\b(zero|one|two|three|four|five|six|seven|eight|nine)(\s+(zero|one|two|three|four|five|six|seven|eight|nine)){2,}\b", re.I)
PHONE_RE = re.compile(r"(\+?1[\s.-]?)?\(?\d{3}\)?[\s.-]?\d{3}[\s.-]?\d{4}")
EMAIL_RE = re.compile(r"[\w.+-]+@[\w-]+\.[\w.]+")
ADDR_RE = re.compile(r"\b\d{2,6}\s+[A-Za-z]+(\s[A-Za-z]+)?\s(st|street|ave|avenue|dr|drive|rd|road|ln|lane|blvd|way|ct|court|pl|place)\b", re.I)
