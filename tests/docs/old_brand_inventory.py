#!/usr/bin/env python3
"""Inventory of the old brand ("Ask Hava", askhava) left in the repository.

The brand is Laftly (app/core/data/brand.json). Customer-visible text already takes it from the brand
file and tests/docs/test_brand_literals.py guards that. This script finds everything else: prose
that still says the old name, the internal `askhava` identifiers that D-3347 kept for the build, and
files that keep the old name on purpose. docs/reviews/old-brand-switch-plan.md says how each kind is
switched before launch.

Usage (standard library only, run from anywhere):
    python3 tests/docs/old_brand_inventory.py                      # write docs/reviews/old-brand-inventory.md
    python3 tests/docs/old_brand_inventory.py --stdout             # print it instead
    python3 tests/docs/old_brand_inventory.py --write-baseline F   # save the counts to F (JSON)
    python3 tests/docs/old_brand_inventory.py --check F            # report growth against F, exit 1 if any

It reads only files tracked by git. It prints counts and file names, never the matched lines.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPORT = Path("docs/reviews/old-brand-inventory.md")

# Each form: (name, pattern, tag). The order matters: a span is counted by the first form that matches it.
FORMS: list[tuple[str, re.Pattern[str], str]] = [
    ("domain askhava.com", re.compile(r"askhava\.com", re.I), "needs care"),
    ("fake domain askhava.test/.example", re.compile(r"\baskhava\.(?:test|example)\b", re.I), "rename"),
    ("prose Ask Hava", re.compile(r"\b[Aa]sk [Hh]ava\b|\bASK HAVA\b|\bAskHava\b"), "rename"),
    ("name ask-hava-*", re.compile(r"\bask-hava\b", re.I), "needs care"),
    ("name ask_hava_*", re.compile(r"ask_hava", re.I), "needs care"),
    ("prose Hava alone", re.compile(r"(?<![Aa]sk )(?<!ask-)\b(?:Hava|HAVA)\b"), "rename"),
    ("env var ASKHAVA_*", re.compile(r"\bASKHAVA_[A-Z0-9_]*"), "needs care"),
    ("header X-Askhava-*", re.compile(r"\bX-Askhava-[A-Za-z-]+", re.I), "needs care"),
    ("crate askhava-<name>", re.compile(r"\baskhava-[a-z][a-z-]*"), "needs care"),
    ("identifier askhava_<name>", re.compile(r"\baskhava_[a-z0-9_]*"), "needs care"),
    ("setting askhava.<name>", re.compile(r"\baskhava\.(?!com\b)[a-z_]+"), "needs care"),
    ("other askhava", re.compile(r"\baskhava\b", re.I), "needs care"),
    # Last: the name inside a longer word, such as x_askhava_message_key or libaskhava_core.
    ("embedded askhava", re.compile(r"ask[ _-]?hava(?!su)", re.I), "needs care"),
]

# Where a file sits decides whether its old name is renamed, waits, or stays as written.
AREAS: list[tuple[str, re.Pattern[str]]] = [
    ("keeps it on purpose", re.compile(
        r"^(app/core/data/brand\.json|app/ai/data/word_022_phrases\.json|scripts/trace_spec\.py"
        r"|tests/docs/(test_brand_literals|test_old_brand|old_brand_inventory)\.py"
        r"|docs/reviews/old-brand-[a-z-]+\.md)$")),
    ("history (stays as written)", re.compile(
        r"^docs/(decisions\.md|decisions-current\.md|for-casey-review\.md|handoff/|audit/|audits/|reviews/"
        r"|archive/|PREBUILD\.md|pilot/|rehearsal\.md)")),
    ("generated prompts (regenerate)", re.compile(r"^kit/prompts/")),
    ("sources (protected, stays)", re.compile(r"^sources/")),
    ("applied migrations (stay)", re.compile(r"^migrations/")),
    ("app code", re.compile(r"^app/")),
    ("tests", re.compile(r"^tests/")),
    ("build kit and scripts", re.compile(r"^(kit/|scripts/|runner/|stand_ins/|twin/|wargames/|\.github/|perf/)")),
    ("docs", re.compile(r"^(docs/|[^/]+\.md$)")),
    ("other config", re.compile(r".")),
]

BINARY = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".pdf", ".woff", ".woff2", ".ttf", ".zip", ".gz"}


def area_of(path: str) -> str:
    for name, pattern in AREAS:
        if pattern.search(path):
            return name
    return "other config"


def count_text(text: str) -> Counter[str]:
    """Counts each form once per occurrence; a span taken by an earlier form is not counted again."""
    counts: Counter[str] = Counter()
    for line in text.splitlines():
        taken: list[tuple[int, int]] = []
        for name, pattern, _tag in FORMS:
            for m in pattern.finditer(line):
                if any(m.start() < e and s < m.end() for s, e in taken):
                    continue
                taken.append((m.start(), m.end()))
                counts[name] += 1
    return counts


def tracked_files(root: Path) -> list[str]:
    out = subprocess.run(["git", "ls-files", "-z"], cwd=root, capture_output=True, check=True).stdout
    return [p for p in out.decode().split("\0") if p]


def scan(root: Path, files: list[str] | None = None) -> dict[str, Counter[str]]:
    """Per file, the count of each form. Files with no hit are left out."""
    result: dict[str, Counter[str]] = {}
    for path in files if files is not None else tracked_files(root):
        if Path(path).suffix.lower() in BINARY:
            continue
        try:
            text = (root / path).read_text(encoding="utf-8")
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue
        counts = count_text(text)
        if counts:
            result[path] = counts
    return result


def totals(per_file: dict[str, Counter[str]]) -> dict[str, dict[str, int]]:
    """Area -> form -> count, the shape a baseline holds."""
    out: dict[str, Counter[str]] = defaultdict(Counter)
    for path, counts in per_file.items():
        out[area_of(path)].update(counts)
    return {area: dict(sorted(c.items())) for area, c in sorted(out.items())}


def head_sha(root: Path) -> str:
    try:
        return subprocess.run(["git", "rev-parse", "--short=9", "HEAD"], cwd=root,
                              capture_output=True, text=True, check=True).stdout.strip()
    except (subprocess.CalledProcessError, FileNotFoundError):
        return "unknown"


def render(per_file: dict[str, Counter[str]], sha: str) -> str:
    tag = {name: t for name, _p, t in FORMS}
    by_area = totals(per_file)
    files_in_area: Counter[str] = Counter(area_of(p) for p in per_file)
    lines = [
        "# Old brand inventory",
        "",
        f"Snapshot of the checkout at `{sha}`, written by `python3 tests/docs/old_brand_inventory.py`. "
        "It goes stale with every merge: run it again rather than trusting these numbers. "
        "What to do with each kind is in `docs/reviews/old-brand-switch-plan.md`. "
        "Customer-visible text already says Laftly (`app/core/data/brand.json`, guarded by "
        "`tests/docs/test_brand_literals.py`); this lists what is left.",
        "",
        "## Counts by form",
        "",
        "| Form | Tag | Files | Matches |",
        "|---|---|---|---|",
    ]
    for name, _p, t in FORMS:
        files = sum(1 for c in per_file.values() if c.get(name))
        hits = sum(c.get(name, 0) for c in per_file.values())
        if hits:
            lines.append(f"| {name} | {t} | {files} | {hits} |")
    lines += ["", "## Counts by area", "", "| Area | Files | Matches by form |", "|---|---|---|"]
    for area, forms in by_area.items():
        parts = ", ".join(f"{k} {v}" for k, v in sorted(forms.items(), key=lambda kv: -kv[1]))
        lines.append(f"| {area} | {files_in_area[area]} | {parts} |")

    prose = {"prose Ask Hava", "prose Hava alone", "domain askhava.com"}
    lines += [
        "",
        "## Prose and domain by file, outside history, generated prompts, sources and old migrations",
        "",
        "Doc files are listed one by one; code and tests are grouped by folder. Identifiers are not listed "
        "here (see the counts above): they change in one pass at the switch.",
        "",
    ]
    skip = {"history (stays as written)", "generated prompts (regenerate)", "sources (protected, stays)",
            "applied migrations (stay)"}
    docs_rows: list[tuple[int, str]] = []
    folders: Counter[str] = Counter()
    folder_files: Counter[str] = Counter()
    for path, counts in per_file.items():
        n = sum(v for k, v in counts.items() if k in prose)
        area = area_of(path)
        if not n or area in skip:
            continue
        if area in {"docs", "keeps it on purpose"}:
            docs_rows.append((n, f"{path} ({area})" if area != "docs" else path))
        else:
            folder = "/".join(path.split("/")[:2])
            folders[folder] += n
            folder_files[folder] += 1
    lines += ["| Doc | Matches |", "|---|---|"]
    lines += [f"| `{p}` | {n} |" for n, p in sorted(docs_rows, key=lambda r: (-r[0], r[1]))]
    lines += ["", "| Code or test folder | Files | Matches |", "|---|---|---|"]
    lines += [f"| `{f}` | {folder_files[f]} | {n} |" for f, n in sorted(folders.items(), key=lambda r: (-r[1], r[0]))]
    lines += ["", f"Tags: `rename` is plain wording; `needs care` changes a name something else depends on "
              f"(see the switch plan). Forms counted: {len(tag)}.", ""]
    return "\n".join(lines)


def growth(base: dict[str, dict[str, int]], now: dict[str, dict[str, int]]) -> list[str]:
    out = []
    for area, forms in now.items():
        for form, n in forms.items():
            was = base.get(area, {}).get(form, 0)
            if n > was:
                out.append(f"{area}: {form} {was} -> {n}")
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = ap.add_mutually_exclusive_group()
    group.add_argument("--stdout", action="store_true", help="print the report instead of writing it")
    group.add_argument("--write-baseline", metavar="FILE", help="save area and form counts as JSON")
    group.add_argument("--check", metavar="FILE", help="report growth against a saved baseline; exit 1 on growth")
    ap.add_argument("--root", default=str(ROOT), help="repository root (default: this checkout)")
    args = ap.parse_args(argv)
    root = Path(args.root)
    per_file = scan(root)
    if args.write_baseline:
        Path(args.write_baseline).write_text(json.dumps(totals(per_file), indent=1, sort_keys=True) + "\n")
        return 0
    if args.check:
        grew = growth(json.loads(Path(args.check).read_text()), totals(per_file))
        for line in grew:
            print(f"grew: {line}")
        print("old brand: no growth" if not grew else f"old brand: {len(grew)} counts grew")
        return 1 if grew else 0
    text = render(per_file, head_sha(root))
    if args.stdout:
        sys.stdout.write(text)
    else:
        (root / REPORT).write_text(text)
        print(f"wrote {REPORT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
