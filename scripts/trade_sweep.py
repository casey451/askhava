"""Scores where a first message's trade ends up, for a set of AI answers and confidence bars.

Laftly reads a trade from her words by keyword rules, and once by the AI. This script replays both
over the fake golden rows (docs/catalog/intake_golden.yaml) and the held-out openers
(app/intake/src/tests/data/openers_heldout.yaml) and counts, for each pair of bars, what the flow of
app/intake/src/trade_opinion.rs would do (INT-040, INT-013, INT-015, AI-011; D-7614). `act` is the
confidence from which the AI's trade may be used alone, `ask` the one from which a different trade
is asked about. The keyword rules are read from the Rust source, and tests/test_trade_sweep.py pins
their counts, so a change there that this port misses fails.

Usage: python3 scripts/trade_sweep.py [ANSWERS.jsonl ...] [--act 0.6,0.7,0.8,0.9] [--ask 0.3,...]
  ANSWERS  one JSON object a line: id (the row's), trade, trade_confidence, and optionally outcome
           (the ai.call_stat code; any but "ok" counts as no reading). No text belongs in it.
With no answers it prints the keyword counts alone.
"""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter, defaultdict
from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
RULES = Path("app/intake/src/matching.rs")
TRADE_RULES = Path("app/intake/src/trade_rules.rs")
GARAGE_RULES = Path("app/intake/src/trade_rules_garage.rs")  # read after TRADE_RULES (D-7629)
GOLDEN = Path("docs/catalog/intake_golden.yaml")
HELD_OUT = Path("app/intake/src/tests/data/openers_heldout.yaml")
ACT_BARS = "0.6,0.7,0.8,0.9"
ASK_BARS = "0.3,0.4,0.5,0.6,0.7,0.8"
# The opener kinds whose first message says what is wanted (PLAIN_KINDS in trade_recognition.rs).
PLAIN = frozenset(
    (
        "elderly",
        "tenant",
        "spanish",
        "no_photo",
        "no_businesses",
        "outside_area",
        "panicked_non_emergency",
        "calm_real_emergency",
        "misleading_photo",
    )
)
RULE = re.compile(
    r"\b(near_)?rule\(\s*(\"?\w+\"?),\s*(?:None|Some\(\s*\"[^\"]*\",?\s*\)),"
    r"\s*&\[(.*?)\],\s*(?:&\[(.*?)\],\s*)?(?:true|false),?\s*\)",
    re.DOTALL,
)
CLAUSE_MARKS = r"[,.;:!?\u00a1\u00bf\n]"  # reply_words::CLAUSE_MARKS
ACCENTS = str.maketrans("áéíóúüñ", "aeiouun", "'\u2019")


@dataclass(frozen=True)
class Rule:
    """One keyword rule: its trade, its phrases and the words one of which must stand near."""

    trade: str
    words: tuple[str, ...]
    near: tuple[str, ...]


@dataclass(frozen=True)
class Row:
    """One fake first message and the trade it should reach."""

    id: str
    text: str
    trade: str
    group: str
    lang: str
    plain: bool


@dataclass(frozen=True)
class Answer:
    """What the AI read for one row: a trade and its confidence, 0 when it gave no reading."""

    trade: str
    confidence: float


def fold(text: str) -> str:
    """Lower case, accents and apostrophes gone, other marks to single spaces (rules::fold)."""
    plain = text.lower().translate(ACCENTS)
    return " ".join("".join(c if c.isalnum() else " " for c in plain).split())


class Keywords:
    """The keyword reading of matching.rs, over the rules in its source."""

    def __init__(self, root: Path = ROOT) -> None:
        matching = (root / RULES).read_text(encoding="utf-8")
        table = matching[matching.index("const RULES") :]
        table = table[: table.index("\n];")]
        more = (root / TRADE_RULES).read_text(encoding="utf-8")
        entries = more[more.index("const TRADE_RULES") :]
        table += entries
        for group in re.findall(r"(\w+)::RULES", entries):
            part = TRADE_RULES.with_suffix("") / f"{group}.rs"
            table += (root / part).read_text(encoding="utf-8")
        garage = (root / GARAGE_RULES).read_text(encoding="utf-8")
        table += garage[garage.index("const GARAGE_RULES") :]
        names = dict(re.findall(r'const (\w+): &str = "(\w+)";', matching))
        reach = re.search(r"const NEAR_WORDS: usize = (\d+);", matching)
        if reach is None:
            raise ValueError(f"no NEAR_WORDS in {RULES}")
        self.reach = int(reach[1])
        panels = re.search(r"const OTHER_PANELS: &\[&str\] = &\[(.*?)\];", matching)
        if panels is None:
            raise ValueError(f"no OTHER_PANELS in {RULES}")
        self.other_panels = re.compile(rf"(?<= )({'|'.join(re.findall(r'\w+', panels[1]))}) panel(?= )")
        self.rules = [self._rule(found, names) for found in RULE.finditer(table)]
        phrases = [(phrase, rule) for rule in self.rules for phrase in rule.words]
        self.phrases = sorted(phrases, key=lambda p: (-len(p[0].encode()), not p[1].near))

    @staticmethod
    def _rule(found: re.Match[str], names: Mapping[str, str]) -> Rule:
        def quoted(text: str | None) -> tuple[str, ...]:
            return tuple(re.findall(r'"([^"]*)"', text or ""))

        trade = found[2].strip('"')
        near = quoted(found[4]) if found[1] else ()
        return Rule(names.get(trade, trade), quoted(found[3]), near)

    def _stands_near(self, original: str, at: int, near: Iterable[str]) -> bool:
        for word in near:
            for hit in re.finditer(f"(?= {re.escape(word)} )", original):
                low, high = sorted((at, hit.start()))
                if original[low:high].count(" ") <= self.reach:
                    return True
        return False

    def _take(self, working: str, original: str, phrase: str, near: tuple[str, ...]) -> tuple[str, int | None]:
        """Blanks each whole-word `phrase` that counts; the text left and where the first stood."""
        start, first = 0, None
        while (at := working.find(f" {phrase} ", start)) >= 0:
            if near and not self._stands_near(original, at, near):
                start = at + 1
                continue
            end = at + 1 + len(phrase)
            working = working[: at + 1] + " " * len(phrase) + working[end:]
            first = at if first is None else first
        return working, first

    def trades(self, text: str) -> list[str]:
        """The trades `text` names, first-named first."""
        original = f" {fold(text)} "
        clauses = (f" {fold(clause)} " for clause in re.split(CLAUSE_MARKS, text) if fold(clause))
        blanked = "".join(self.other_panels.sub(r"\1      ", clause)[1:] for clause in clauses)
        working = f" {blanked}" if blanked else original
        hits: dict[int, tuple[int, str]] = {}
        for phrase, rule in self.phrases:
            working, at = self._take(working, original, phrase, rule.near)
            if at is not None:
                before = hits.get(id(rule), (at, rule.trade))[0]
                hits[id(rule)] = (min(before, at), rule.trade)
        ordered = [trade for _, trade in sorted(hits.values(), key=lambda hit: hit[0])]
        return list(dict.fromkeys(ordered))


def rows(root: Path = ROOT) -> list[Row]:
    """Every golden and held-out row."""
    golden = yaml.safe_load((root / GOLDEN).read_text(encoding="utf-8"))["rows"]
    held = yaml.safe_load((root / HELD_OUT).read_text(encoding="utf-8"))["rows"]
    out = [Row(r["id"], r["text"], r["trade"], "golden", r["lang"], False) for r in golden]
    for r in held:
        lang = "es" if r["kind"] == "spanish" else "en"
        out.append(Row(r["id"], r["text"], r["trade"], "held-out", lang, r["kind"] in PLAIN))
    return out


def keyword_counts(cases: Iterable[Row], read: Mapping[str, list[str]]) -> Counter[str]:
    """How often the first keyword trade is right, wrong or absent."""
    first = ((row, read[row.id]) for row in cases)
    return Counter("none" if not t else "right" if t[0] == row.trade else "wrong" for row, t in first)


def outcome(row: Row, words: list[str], ai: Answer, bars: tuple[float, float]) -> str:
    """Where `row` ends up at the (act, ask) `bars`."""
    act, ask = bars
    if not words:
        if ai.confidence < act:
            return "open question"
        return "right unasked" if ai.trade == row.trade else "wrong unasked"
    if ai.confidence < ask or ai.trade == words[0]:
        return "right unasked" if words[0] == row.trade else "wrong unasked"
    offered = row.trade in [ai.trade, *words[:2]]
    return "asked, right offered" if offered else "asked, right missing"


def flow(
    cases: Iterable[Row],
    read: Mapping[str, list[str]],
    answers: Mapping[str, Answer],
    bars: tuple[float, float],
) -> Counter[str]:
    """The outcomes of `cases`; "needless ask" also counts asks whose first keyword trade was right."""
    out: Counter[str] = Counter()
    for row in cases:
        words = read[row.id]
        end = outcome(row, words, answers[row.id], bars)
        out[end] += 1
        out["needless ask"] += end.startswith("asked") and words[0] == row.trade
    return +out


def load_answers(paths: Iterable[Path]) -> dict[str, Answer]:
    """The answers by row ID; a call that did not end "ok", or a `none` trade, is no reading."""
    out: dict[str, Answer] = {}
    for path in paths:
        for line in path.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            raw = json.loads(line)
            trade = str(raw.get("trade") or "none")
            read = raw.get("outcome", "ok") == "ok" and trade != "none"
            out[raw["id"]] = Answer(trade, float(raw["trade_confidence"]) if read else 0.0)
    return out


def by_tenth(cases: Iterable[Row], answers: Mapping[str, Answer]) -> dict[str, Counter[str]]:
    """Right and wrong AI trades for each tenth of confidence."""
    out: dict[str, Counter[str]] = defaultdict(Counter)
    for row in cases:
        ai = answers[row.id]
        tenth = min(int(ai.confidence * 10 + 1e-9), 9) / 10
        out[f"{tenth:.1f}"]["right" if ai.trade == row.trade else "wrong"] += 1
    return dict(sorted(out.items()))


def groups(cases: list[Row]) -> dict[str, list[Row]]:
    """The sets reported: each source, the plain held-out kinds, and each source by language."""
    out = {"held-out plain": [r for r in cases if r.plain]}
    for row in cases:
        out.setdefault(row.group, []).append(row)
        out.setdefault(f"{row.group} {row.lang}", []).append(row)
    return dict(sorted(out.items()))


def report(
    cases: list[Row], read: Mapping[str, list[str]], answers: Mapping[str, Answer], bars: list[tuple[float, float]]
) -> None:
    """Prints every group's counts."""
    for name, members in groups(cases).items():
        print(f"\n{name}: {len(members)} rows")
        print(f"  first keyword trade: {dict(keyword_counts(members, read))}")
        scored = [r for r in members if r.id in answers]
        if not scored:
            continue
        print(f"  answered: {len(scored)}")
        for act, ask in bars:
            print(f"  act {act} ask {ask}: {dict(flow(scored, read, answers, (act, ask)))}")
        for tenth, counts in by_tenth(scored, answers).items():
            print(f"  AI at {tenth}: {dict(counts)}")


def main(argv: list[str] | None = None) -> int:
    """Runs the sweep; 1 when an answer names no row."""
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("answers", nargs="*", type=Path)
    parser.add_argument("--act", default=ACT_BARS)
    parser.add_argument("--ask", default=ASK_BARS)
    args = parser.parse_args(argv)
    cases, keywords = rows(), Keywords()
    read = {row.id: keywords.trades(row.text) for row in cases}
    answers = load_answers(args.answers)
    unknown = sorted(answers.keys() - read.keys())
    if unknown:
        print(f"answers for unknown rows: {unknown[:5]}")
        return 1
    bars = [(float(act), float(ask)) for act in args.act.split(",") for ask in args.ask.split(",")]
    report(cases, read, answers, [(act, ask) for act, ask in bars if ask <= act])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
