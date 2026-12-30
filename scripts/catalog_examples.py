"""Fee rules and independent checks for the catalog worked examples."""

from __future__ import annotations

import math
import re
from dataclasses import dataclass, field
from fractions import Fraction
from pathlib import Path
from typing import Any
import yaml
from trace_spec import NOT_A_CONTRACTOR, SUPERSEDED


# libyaml's safe loader when PyYAML was built with it (the CI wheels are), about 10x faster on docs/catalog
# with identical results; the pure-Python SafeLoader otherwise (D-2782).
SAFE_LOADER = getattr(yaml, "CSafeLoader", yaml.SafeLoader)

CATEGORIES_FILE = Path("docs/catalog/categories.yaml")
EXAMPLES_FILE = Path("docs/catalog/worked_examples.yaml")
LICENSE_MAP_FILE = Path("docs/catalog/license_map.yaml")
QUESTION_BANK_FILE = Path("docs/catalog/question_bank.yaml")
MATCHING_FILE = Path("docs/catalog/matching_examples.yaml")  # D-110
ALL_FILES = (CATEGORIES_FILE, EXAMPLES_FILE, LICENSE_MAP_FILE, QUESTION_BANK_FILE, MATCHING_FILE)
MATCHING_IDS = tuple(f"M{n:02d}" for n in range(1, 17))  # D-110: docs/test-design.md 7.2
MATCH_ID = re.compile(r"^M\d{2}$")
MATCH_OUTCOMES = frozenset({"card", "no_card", "refused_at_intake"})
MATCH_KEYS: dict[str, tuple[str, ...]] = {
    "job": ("category", "candidates", "town", "table"),
    "business": ("roc", "agencies", "handyman", "city_list", "ticked", "towns"),
    "expected": ("outcome", "rules", "map_covers"),
}
MATCH_LISTS = (("job", "candidates"), ("business", "roc"), ("business", "agencies"),
               ("business", "ticked"), ("business", "towns"), ("expected", "rules"))
MATCH_NON_EMPTY = frozenset({"candidates", "towns", "rules"})
REQUIREMENT_ID = re.compile(r"^[A-Z]+-\d{3}$")
TRIP_FEE_TIERS = (25, 75)  # FEE-004, D-399: $25 by default, never above $75
QUESTIONS_MIN, QUESTIONS_MAX = 3, 8  # LIC-040, D-394, D-431
QUOTE_FORMATS = frozenset({"range", "monthly", "tiers", "firm", "diagnostic_visit"})  # PICK-053
KB_TRADES_DIR = Path("docs/catalog/trade_kb/trades")  # D-431
SUBCLASS = re.compile(r"^R-\d+R ")  # LIC-035: an R-37R or R-39R subclassification row
MAX_PHOTOS = 3  # INT-044, D-432
JOB_KINDS = frozenset({"repair", "replace", "install"})  # LIC-041, D-257
KIND_SPLIT: dict[str, tuple[str, ...]] = {  # LIC-041, D-605: a split category and its catalog ids
    "plumbing repair": ("plumbing_repair",),
    "heating and cooling": ("hvac_repair", "hvac_replacement"),
    "electrical": ("electrical",),
    "roof repair": ("roof_repair",),
    "painting": ("painting",),
}

TIER_LOW_FROM = Fraction(500)  # FEE-001: $500.00 and up is $75
TIER_HIGH_UP_TO = Fraction(1500)  # FEE-001: up to and including $1,500.00 is $75
FEE_SMALL, FEE_MEDIUM, FEE_LARGE = 25, 75, 199
TIER_FEES = (FEE_SMALL, FEE_MEDIUM, FEE_LARGE)
RECURRING_MONTHS = 4  # REC-002
RECURRING_FEE_CAP = 75  # FEE-039 / D-196: a quote with a period never pays more than this
HANDYMAN_LIMIT = Fraction(1000)  # LIC-019
MONTHLY_FACTOR: dict[str, Fraction] = {  # REC-004
    "weekly": Fraction(52, 12),
    "every_two_weeks": Fraction(26, 12),
    "monthly": Fraction(1),
    "quarterly": Fraction(1, 3),
    "yearly": Fraction(1, 12),
}
EXPECTED_FEE_RULES: dict[str, Any] = {
    "tiers": [
        {"fee": 25, "basis_below": "500.00"},
        {"fee": 75, "basis_from": "500.00", "basis_up_to_and_including": "1500.00"},
        {"fee": 199, "basis_above": "1500.00"},
    ],
    "recurring_months": RECURRING_MONTHS,
    "recurring_fee_cap": RECURRING_FEE_CAP,
    "monthly_conversion": {
        "weekly": "x 52 / 12",
        "every_two_weeks": "x 26 / 12",
        "monthly": "x 1",
        "quarterly": "/ 3",
        "yearly": "/ 12",
    },
    "range_basis": "midpoint",
    "basis_rounding": "round down to the whole cent before choosing the tier (D-033)",
    "handyman_limit": "1000.00",
}

MONEY = re.compile(r"^\d+\.\d{2}$")
CATEGORY_KEYS = (
    "id",
    "name",
    "group",
    "enabled",
    "launch_open",
    "license",
    "handyman_allowed",
    "construction_type",
    "recurring",
    "trip_fee_tier",
    "after_hours_emergency",
    "job_types",
    "refused",
    "quote_format",
    "keywords",
    "review",
)
LICENSE_KINDS = frozenset({"none", "roc", "state_agency", "roc_and_state_agency"})
MUST_BE_OFF = frozenset({"junk_removal"})  # LIC-005 (garage doors on: D-7629)
NOT_AT_LAUNCH = frozenset(
    {  # LIC-004
        "childcare",
        "home care",
        "massage",
        "mobile hair and nails",
        "mobile vets",
        "catering",
        "towing",
        "property management",
    }
)
SALE_INSPECTIONS = frozenset(  # LIC-015, D-376 (RESPA)
    {"buyer inspection", "pre-listing inspection", "refinance inspection"}
)
SALE_WORDS = ("buyer", "pre-listing", "listing", "refinanc", "purchase", "sale")
WARRANTY_WORDS = re.compile(  # LIC-042, D-376
    r"\b(?:warrant(?:y|ies)|protection plans?|service contracts?)\b", re.IGNORECASE
)
BANNED: tuple[tuple[re.Pattern[str], str], ...] = (
    *SUPERSEDED,
    (re.compile(r"\bcommission\b", re.IGNORECASE), "banned wording"),
    (re.compile(r"\bvetted\b", re.IGNORECASE), "banned wording"),
    (re.compile(r"\bbest\b", re.IGNORECASE), "banned wording"),
    (re.compile(r"\bconcierge\b", re.IGNORECASE), "banned wording"),  # WORD-019
    (re.compile(r"\bexclusive\b", re.IGNORECASE), "banned wording"),  # WORD-020, D-300
    (re.compile(r"\bpre-vetted\b", re.IGNORECASE), "banned wording"),  # WORD-020, D-300
    (  # WORD-020, D-300: "lead" in the sales sense; lead paint and lead pipe are allowed
        re.compile(r"\bleads?\b(?![- ](?:paint|pipes?|based)\b)", re.IGNORECASE),
        "banned wording",
    ),
    *NOT_A_CONTRACTOR,  # WORD-022, D-360
)


@dataclass(frozen=True)
class Outcome:
    outcome: str
    fee_basis: Fraction | None
    fee: int
    waived: int


@dataclass
class Report:
    errors: list[str] = field(default_factory=list)
    lines: list[str] = field(default_factory=list)


def money(value: object) -> Fraction:
    """Parse a quoted dollar amount such as "150.00" exactly."""
    if not isinstance(value, str) or not MONEY.match(value):
        raise ValueError(f'money must be a quoted string like "150.00", got {value!r}')
    return Fraction(value)


def cents_down(amount: Fraction) -> Fraction:
    """Round down to the whole cent (D-033)."""
    return Fraction(math.floor(amount * 100), 100)


def show(amount: Fraction | None) -> str:
    return "null" if amount is None else f"{float(amount):.2f}"


def tier_fee(basis: Fraction) -> int:
    """FEE-001 / D-009."""
    if basis < TIER_LOW_FROM:
        return FEE_SMALL
    if basis <= TIER_HIGH_UP_TO:
        return FEE_MEDIUM
    return FEE_LARGE


def hourly_range(quote: dict[str, Any]) -> tuple[Fraction, Fraction]:
    """FEE-043: an hourly rate with estimated hours is the range rate x low to rate x high."""
    rate = money(quote["rate"])
    return rate * Fraction(str(quote["hours_low"])), rate * Fraction(str(quote["hours_high"]))


def is_site_visit(quote: dict[str, Any]) -> bool:
    """FEE-004, FEE-043: a trip-fee quote, or an hourly quote with no estimated hours."""
    return quote["type"] == "trip_fee" or (quote["type"] == "hourly" and "hours_low" not in quote)


def quote_top(quote: dict[str, Any]) -> Fraction:
    """The top of a quote, for the handyman limit (LIC-019)."""
    if quote["type"] == "range":
        return money(quote["high"])
    if quote["type"] == "hourly":
        return hourly_range(quote)[1]
    return money(quote["amount"])


def quote_amount(quote: dict[str, Any]) -> Fraction:
    """A fixed amount, or a range's midpoint (FEE-003, REC-005, FEE-043)."""
    if quote.get("setup") is not None:
        money(quote["setup"])  # FEE-044: shown as written, never in the basis
    if quote["type"] == "hourly":
        low, high = hourly_range(quote)
        if low > high:
            raise ValueError("hours_low is above hours_high")
        return (low + high) / 2
    if quote["type"] == "range":
        low, high = money(quote["low"]), money(quote["high"])
        if low > high:
            raise ValueError("range low is above range high")
        return (low + high) / 2
    if quote["type"] == "fixed":
        return money(quote["amount"])
    raise ValueError(f"unknown quote type {quote['type']!r}")


def fee_basis(quote: dict[str, Any], category: dict[str, Any]) -> Fraction:
    """The fee basis, with the 4-month rule for recurring services (REC-002, REC-004).

    A quote with no period is a one-time job priced at face value, even in a
    recurring category (for example a move-out clean from a house cleaner).
    """
    amount = quote_amount(quote)
    period = quote.get("period")
    if period is not None and not category["recurring"]:
        raise ValueError("a quote has a period but its category is not recurring")
    if period is None:
        return cents_down(amount)
    if period not in MONTHLY_FACTOR:
        raise ValueError(f"unknown period {period!r}")
    return cents_down(amount * MONTHLY_FACTOR[period] * RECURRING_MONTHS)


def over_handyman_limit(example: dict[str, Any], category: dict[str, Any]) -> bool:
    """LIC-019 / LIC-020: top of any range, construction-type unlicensed work only."""
    quote = example["quote"]
    if not category["construction_type"] or is_site_visit(quote):
        return False
    exempt = example["business"] == "handyman_exemption"
    if exempt and not category["handyman_allowed"]:
        raise ValueError(
            "handyman_exemption business in a category that refuses handymen"
        )
    if not exempt and category["license"]["kind"] != "none":
        return False
    return quote_top(quote) >= HANDYMAN_LIMIT


def check_one_time(example: dict[str, Any], category: dict[str, Any]) -> None:
    """A recurring category's quote with no period must name one of its one-time jobs."""
    quote = example["quote"]
    if not category["recurring"] or quote["type"] == "trip_fee" or "period" in quote:
        return
    job = example.get("job_type")
    if job not in category.get("one_time_job_types", []):
        raise ValueError(
            f"recurring category quote with no period must name a one-time job_type, got {job!r}"
        )


def compute(example: dict[str, Any], category: dict[str, Any]) -> Outcome:
    """The outcome the fee rules give for one worked example."""
    check_one_time(example, category)
    if example["quote"]["type"] not in {"fixed", "range", "trip_fee", "hourly"}:
        raise ValueError(f"unknown quote type {example['quote']['type']!r}")
    if over_handyman_limit(example, category):
        return Outcome("refused", None, 0, 0)
    quote = example["quote"]
    if is_site_visit(quote) and category.get("quote_format") != "diagnostic_visit":
        raise ValueError("a visit-fee quote outside a diagnostic_visit category (FEE-004, D-441)")
    if is_site_visit(quote):
        money(quote["amount"] if quote["type"] == "trip_fee" else quote["rate"])
        basis: Fraction | None = None
        fee = int(category["trip_fee_tier"])
    else:
        basis = fee_basis(quote, category)
        fee = tier_fee(basis)
        if quote.get("period") is not None:
            fee = min(fee, RECURRING_FEE_CAP)
    if example.get("job_type") in category.get("fee_free_job_types", []):
        return Outcome("fee_free", basis, 0, 0)  # FEE-045, D-403
    situation = example["situation"]
    if situation == "repeat_customer":
        return Outcome("charged", basis, 0, 0)
    if situation == "free_first_win":
        return Outcome("charged", basis, 0, fee)
    if situation != "new_customer":
        raise ValueError(f"unknown situation {situation!r}")
    return Outcome("charged", basis, fee, 0)


def expected_outcome(example: dict[str, Any]) -> Outcome:
    exp = example["expected"]
    basis = None if exp["fee_basis"] is None else money(exp["fee_basis"])
    return Outcome(str(exp["outcome"]), basis, int(exp["fee"]), int(exp["waived"]))


def check_example(
    example: dict[str, Any], categories: dict[str, dict[str, Any]]
) -> str:
    """Return "" when the example matches the rules, else an error message."""
    ex_id = example.get("id", "?")
    category = categories.get(example.get("category", ""))
    if category is None:
        return f"{ex_id}: unknown category {example.get('category')!r}"
    if not category["enabled"]:
        return f"{ex_id}: category {category['id']} is off at launch"
    try:
        got, want = compute(example, category), expected_outcome(example)
    except (KeyError, TypeError, ValueError) as exc:
        return f"{ex_id}: {exc}"
    if got != want:
        return (
            f"{ex_id}: expected {want.outcome} basis {show(want.fee_basis)} fee ${want.fee} "
            f"waived ${want.waived}, rules give {got.outcome} basis {show(got.fee_basis)} "
            f"fee ${got.fee} waived ${got.waived}"
        )
    return ""


def check_examples(
    data: dict[str, Any], categories: dict[str, dict[str, Any]]
) -> Report:
    report = Report()
    for key, want in EXPECTED_FEE_RULES.items():
        if data.get("fee_rules", {}).get(key) != want:
            report.errors.append(
                f"worked_examples.yaml fee_rules.{key} does not match FEE-001/REC-002"
            )
    seen: set[str] = set()
    for example in data.get("examples", []):
        ex_id = str(example.get("id"))
        if ex_id in seen:
            report.errors.append(f"{ex_id}: duplicate example id")
        seen.add(ex_id)
        problem = check_example(example, categories)
        status = "FAIL" if problem else "ok"
        exp = example.get("expected", {})
        report.lines.append(
            f"{status:4} {ex_id} {example.get('category')}: basis {exp.get('fee_basis') or '-'} "
            f"-> {exp.get('outcome')} ${exp.get('fee')} (waived ${exp.get('waived')})"
        )
        if problem:
            report.errors.append(problem)
    return report
