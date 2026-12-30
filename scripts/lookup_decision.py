"""Find decisions in the checked digest and the append-only ledger."""

from __future__ import annotations

import argparse
import heapq
import json
import re
import sys
from collections import defaultdict
from itertools import islice
from pathlib import Path

from check_decision_digest import (
    DIGEST,
    ENTRY,
    LOG,
    PAIRS,
    count_problems,
    header_number,
    load_task_ids,
    pair_problems,
    parse_digest,
)

ID = re.compile(r"D-(\d+)", re.IGNORECASE)
WATERMARK = re.compile(r"^Through D-(\d+)(?:\.(?:\s|$)|\s*$)")
EXCERPT_LENGTH = 220
DIAGNOSTIC_LENGTH = 750


def decision_number(value: str) -> int:
    found = ID.fullmatch(value)
    if not found:
        raise ValueError(f"expected a decision ID such as D-041, got {value!r}")
    return int(found[1])


def excerpt(line: str, match: re.Match[str] | None = None) -> str:
    start = max(0, match.start() - 45) if match else 0
    end = start + EXCERPT_LENGTH
    return ("…" if start else "") + line[start:end].strip() + ("…" if end < len(line) else "")


def ledger_entries(path: Path, term: re.Pattern[str] | None):
    """Yield the numeric ID, ledger span, and first literal match of each entry."""
    number, start, hit = None, 0, None
    last = 0
    with path.open(encoding="utf-8") as source:
        for last, raw in enumerate(source, 1):
            line = raw.rstrip("\n")
            found = ENTRY.match(line)
            if found:
                if number is not None:
                    yield number, start, last - 1, hit
                number, start, hit = int(found[1]), last, None
            elif line.startswith("## ") and number is not None:
                yield number, start, last - 1, hit
                number = None
            if number is not None and term is not None and hit is None:
                match = term.search(line)
                if match:
                    hit = last, excerpt(line, match)
    if number is not None:
        yield number, start, last, hit


def report(title: str, rows: list[str], total: int, limit: int) -> None:
    print(f"\n{title} ({total})")
    for row in rows[:limit]:
        print(row)
    if total > limit:
        print(f"… {total - limit} more matches omitted (limit {limit}).")


def lookup(root: Path, digest_path: Path, exact: int | None, literal: str | None,
           full: bool, limit: int) -> int:
    ledger_path = root / LOG
    pairs_path = root / PAIRS
    digest_text = digest_path.read_text(encoding="utf-8")
    digest_lines = digest_text.splitlines()
    heading = next((i for i, line in enumerate(digest_lines) if line.startswith("## ")),
                   len(digest_lines))
    candidates = [line for line in digest_lines[:heading] if line.startswith("Through")]
    bound = header_number(digest_text)
    if len(candidates) != 1 or not (match := WATERMARK.match(candidates[0])) or bound != int(match[1]):
        raise ValueError(f"{digest_path}: expected one valid 'Through D-####' watermark")

    digest = parse_digest(digest_text, load_task_ids(root))
    links = json.loads(pairs_path.read_text(encoding="utf-8"))
    pairs = {decision_number(old): decision_number(new)
             for old, new in links["superseded"].items()}
    partial = {decision_number(old): decision_number(data["by"])
               for old, data in links.get("partial", {}).items()}
    term = re.compile(re.escape(literal), re.IGNORECASE) if literal is not None else None
    pending = []
    ledger_starts = {}
    selected_span = None
    pending_total = 0
    duplicate_count, duplicates = 0, []
    for number, start, end, hit in ledger_entries(ledger_path, term):
        if number in ledger_starts:
            duplicate_count += 1
            if len(duplicates) < 3:
                duplicates.append(f"D-{number:03d} at {ledger_path}:{ledger_starts[number]} and :{start}")
        ledger_starts.setdefault(number, start)
        if number == exact:
            selected_span = start, end
        if number > bound and hit is not None:
            pending_total += 1
            entry = (number, start, *hit)
            if len(pending) < limit:
                heapq.heappush(pending, entry)
            else:
                heapq.heappushpop(pending, entry)

    if not ledger_starts:
        raise ValueError(f"{ledger_path}: no recognized decision entries")
    if duplicate_count:
        raise ValueError(f"{duplicate_count} duplicate ledger ID occurrence(s): " + "; ".join(duplicates))
    entries = set(ledger_starts)
    problems = digest.problems + count_problems(digest, entries, bound)
    problems += pair_problems(digest, pairs, entries, bound)
    if problems:
        details = "; ".join(excerpt(p.replace(DIGEST, str(digest_path), 1)) for p in problems[:3])
        raise ValueError(f"{len(problems)} digest problem(s): {details}")

    rows_by_line = defaultdict(list)
    for number, (place,) in digest.counted.items():
        line_index = int(place.split(":", 1)[1].split()[0])
        rows_by_line[line_index].append(number)

    print(f"Digest watermark D-{bound:03d} ({digest_path}). Pending means above this number.")
    reviewed, beyond = [], []
    shown_ids = set()
    for line_index, numbers in sorted(rows_by_line.items()):
        line = digest_lines[line_index - 1]
        match = term.search(line) if term is not None else None
        selected = [exact] if exact in numbers else numbers if match else []
        if not selected:
            continue
        row = f"{digest_path}:{line_index} {excerpt(line, match)}"
        for group_name, results, group in (
            ("reviewed IDs", reviewed, [n for n in selected if n <= bound]),
            ("pending IDs", beyond, [n for n in selected if n > bound]),
        ):
            if group:
                if len(results) < limit:
                    shown_ids.update(group)
                ids = excerpt(", ".join(f"D-{number:03d}" for number in group))
                results.append(f"[{group_name}: {ids}] {row}")
    report("Reviewed digest rows", reviewed, len(reviewed), limit)
    if beyond:
        report("Digest rows containing pending decision IDs", beyond, len(beyond), limit)

    if exact is not None:
        if selected_span is None:
            print(f"\nNo ledger entry for D-{exact:03d}.")
            return 1
        start, end = selected_span
        status = "Pending" if exact > bound else "Reviewed"
        print(f"\n{status} ledger entry D-{exact:03d} at {ledger_path}:{start}-{end}")
        shown_ids.add(exact)
        if full:
            with ledger_path.open(encoding="utf-8") as source:
                sys.stdout.writelines(islice(source, start - 1, end))
            print()
    else:
        pending_rows = []
        for number, entry_line, match_line, snippet in sorted(pending, reverse=True):
            shown_ids.add(number)
            location = f"{ledger_path}:{entry_line}"
            if match_line != entry_line:
                location += f" (match on line {match_line})"
            pending_rows.append(f"D-{number:03d} {location} {snippet}")
        report("Pending ledger entries", pending_rows, pending_total, limit)

    replacements = []
    for older in sorted(shown_ids):
        for kind, known in (("superseded", pairs), ("partial replacement", partial)):
            newer = known.get(older)
            if newer is None:
                continue
            if newer not in entries:
                kind += ", replacement absent from ledger"
            elif newer > bound:
                kind += ", replacement above watermark"
            replacements.append(f"D-{older:03d} -> D-{newer:03d} ({kind})")
    if replacements:
        report(f"Recorded replacements from {pairs_path}", replacements, len(replacements), limit)
    if term is not None:
        print("\nLiteral matches cover counted digest rows and pending ledger entries. "
              "A miss can overlook different wording or unrecorded replacements.")
        return int(not (reviewed or beyond or pending_total))
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    query = parser.add_mutually_exclusive_group(required=True)
    query.add_argument("--id", dest="exact", help="exact numeric decision ID")
    query.add_argument("--term", help="case-insensitive literal text, such as PICK-046")
    parser.add_argument("--full", action="store_true", help="print the complete ledger entry for --id")
    parser.add_argument("--limit", type=int, default=8, help="maximum results per section (1–25)")
    parser.add_argument("--root", type=Path, default=Path("."), help="repository root")
    parser.add_argument("--digest", type=Path, help="use this digest instead of ROOT/docs/decisions-current.md")
    args = parser.parse_args(argv)
    if args.term is not None and (not args.term.strip() or len(args.term) > 120):
        parser.error("--term must contain 1–120 characters")
    if args.term is not None and ("\r" in args.term or "\n" in args.term):
        parser.error("--term must be a single line")
    if args.full and args.exact is None:
        parser.error("--full requires --id")
    if not 1 <= args.limit <= 25:
        parser.error("--limit must be between 1 and 25")
    try:
        exact = decision_number(args.exact) if args.exact is not None else None
        return lookup(args.root, args.digest or args.root / DIGEST, exact, args.term, args.full, args.limit)
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        message = " ".join(str(error).splitlines())
        if len(message) > DIAGNOSTIC_LENGTH:
            message = message[:DIAGNOSTIC_LENGTH] + "…"
        print(f"lookup_decision: {message}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
