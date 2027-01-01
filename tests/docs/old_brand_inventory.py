#!/usr/bin/env python3
"""Inventory of the old brand ("Ask Hava", askhava) left in the repository.

The brand is Laftly (app/core/data/brand.json). Customer-visible text already takes it from the brand
file and tests/docs/test_brand_literals.py guards that. This script finds everything else: prose
that still says the old name, the internal `askhava` identifiers that D-7316 renames before T127,
the external names that stay Casey's steps, and files that keep the old name on purpose. docs/reviews/old-brand-switch-plan.md says how each kind is
switched before launch.

Usage (standard library only, run from anywhere):
    python3 tests/docs/old_brand_inventory.py                      # write docs/reviews/old-brand-inventory.md
    python3 tests/docs/old_brand_inventory.py --stdout             # print it instead
    python3 tests/docs/old_brand_inventory.py --write-baseline F   # save the counts to F (JSON)
    python3 tests/docs/old_brand_inventory.py --check F            # report growth against F, exit 1 if any
    python3 tests/docs/old_brand_inventory.py --zero               # exit 1 if a rename form is left outside KEPT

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

# The external names that stay Casey's steps (switch plan step 5): the GitHub repository
# casey451/askhava, its URLs and the repo named alone, the routine "Ask Hava build runner", the cloud
# environment ask-hava-build, Casey's other, older askhava project, and the names of frozen files in
# sources/ (their paths, and the prototype folder and briefs named alone), which kit/sources.sha256 and
# requirement citations must match. scripts/old_brand_rename.py never rewrites a span this matches.
EXTERNAL = re.compile(
    r"casey451/askhava\b|\bAsk Hava build runner\b|\bask-hava-build\b|`askhava`|\*\*askhava\*\*"
    r"|\bold askhava\b|\bsources/[\w./-]*[Aa]sk[_-][Hh]ava[\w./-]*|\bAsk_Hava_[A-Z]\w*\.md\b"
    r"|\bask-hava-clearwater-modern-prototype\b")
# "Hava" on its own is never rewritten, only reported (WEB-025, brand.json forbidden_alone).
HAVA_ALONE = re.compile(r"(?<![Aa]sk )(?<!ask-)\b(?:Hava|HAVA)\b")

# Each form: (name, pattern, tag). The order matters: a span is counted by the first form that matches it.
# `rename` forms are what scripts/old_brand_rename.py rewrites and --zero holds at zero outside KEPT;
# `needs care` forms are left for a person (D-7316).
FORMS: list[tuple[str, re.Pattern[str], str]] = [
    ("external name", EXTERNAL, "needs care"),
    ("domain askhava.com", re.compile(r"askhava\.com", re.I), "rename"),
    ("fake domain askhava.test/.example", re.compile(r"\baskhava\.(?:test|example)\b", re.I), "rename"),
    ("prose Ask Hava", re.compile(r"\b[Aa]sk [Hh]ava\b|\bASK HAVA\b|\bAskHava\b"), "rename"),
    ("name ask-hava-*", re.compile(r"\bask-hava\b", re.I), "rename"),
    ("name ask_hava_*", re.compile(r"ask_hava", re.I), "rename"),
    ("prose Hava alone", HAVA_ALONE, "needs care"),
    ("env var ASKHAVA_*", re.compile(r"\bASKHAVA_[A-Z0-9_]*"), "rename"),
    ("header X-Askhava-*", re.compile(r"\bX-Askhava-[A-Za-z-]+", re.I), "rename"),
    ("crate askhava-<name>", re.compile(r"\baskhava-[a-z][a-z-]*"), "rename"),
    ("identifier askhava_<name>", re.compile(r"\baskhava_[a-z0-9_]*"), "rename"),
    ("setting askhava.<name>", re.compile(r"\baskhava\.(?!com\b)[a-z_]+"), "rename"),
    ("other askhava", re.compile(r"\baskhava\b", re.I), "rename"),
    # Last: the name inside a longer word, such as x_askhava_message_key or libaskhava_core.
    ("embedded askhava", re.compile(r"ask[ _-]?hava(?!su)", re.I), "rename"),
]

# Where a file sits decides whether its old name is renamed, waits, or stays as written.
AREAS: list[tuple[str, re.Pattern[str]]] = [
    ("keeps it on purpose", re.compile(
        r"^(app/core/data/brand\.json|app/ai/data/word_022_phrases\.json|scripts/(trace_spec|old_brand_rename)\.py"
        r"|scripts/pii_scan\.py|kit/superseded_decisions\.json|tests/test_old_brand_rename\.py"
        r"|tests/test_(pii_scan|check_catalog|trace_spec)\.py"
        r"|tests/docs/(test_brand_literals|test_old_brand|old_brand_inventory)\.py"
        r"|tests/docs/(test_runbook|test_wording_scan|test_word_022_phrases)\.py"
        r"|docs/reviews/old-brand-[a-z-]+\.md)$")),
    ("history (stays as written)", re.compile(
        r"^docs/(decisions\.md|decisions-current\.md|for-casey-review\.md|handoff/|audit/|audits/|reviews/"
        r"|archive/|claude-diagnostics/|PREBUILD\.md|pilot/|rehearsal\.md)")),
    ("generated prompts (regenerate)", re.compile(r"^kit/prompts/(?!TEMPLATE\.md$)")),
    ("sources (protected, stays)", re.compile(r"^sources/")),
    ("migrations (renamed in place)", re.compile(r"^migrations/")),
    ("app code", re.compile(r"^app/")),
    ("tests", re.compile(r"^tests/")),
    ("build kit and scripts", re.compile(r"^(kit/|scripts/|runner/|stand_ins/|twin/|wargames/|\.github/|perf/)")),
    ("docs", re.compile(r"^(docs/|[^/]+\.md$)")),
    ("other config", re.compile(r".")),
]

# Areas whose old name stays as written: no rename touches them and --zero does not count them.
# Generated prompts are regenerated by scripts/gen_prompts.py, never edited, and paste history.
KEPT = frozenset({"keeps it on purpose", "history (stays as written)", "generated prompts (regenerate)",
                  "sources (protected, stays)"})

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
        "## Prose and domain by file, outside history, generated prompts and sources",
        "",
        "Doc files are listed one by one; code and tests are grouped by folder. Identifiers are not listed "
        "here (see the counts above): they change in one pass at the switch.",
        "",
    ]
    skip = KEPT - {"keeps it on purpose"}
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
    lines += ["", f"Tags: `rename` is what `scripts/old_brand_rename.py` rewrites and `--zero` holds at zero "
              f"outside the kept areas; `needs care` is left for a person: the external names (Casey's "
              f"steps) and \"Hava\" alone (see the switch plan, D-7316). Forms counted: {len(tag)}.", ""]
    return "\n".join(lines)


def growth(base: dict[str, dict[str, int]], now: dict[str, dict[str, int]]) -> list[str]:
    out = []
    for area, forms in now.items():
        for form, n in forms.items():
            was = base.get(area, {}).get(form, 0)
            if n > was:
                out.append(f"{area}: {form} {was} -> {n}")
    return out


def left_outside_kept(per_file: dict[str, Counter[str]]) -> list[str]:
    """Each area outside KEPT and rename-tagged form still above zero, as `area: form count` (D-7316)."""
    tag = {name: t for name, _p, t in FORMS}
    return [f"{area}: {form} {n}" for area, forms in totals(per_file).items() if area not in KEPT
            for form, n in forms.items() if n and tag[form] == "rename"]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = ap.add_mutually_exclusive_group()
    group.add_argument("--stdout", action="store_true", help="print the report instead of writing it")
    group.add_argument("--write-baseline", metavar="FILE", help="save area and form counts as JSON")
    group.add_argument("--check", metavar="FILE", help="report growth against a saved baseline; exit 1 on growth")
    group.add_argument("--zero", action="store_true", help="exit 1 if a rename form is left outside the kept areas")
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
    if args.zero:
        left = left_outside_kept(per_file)
        for line in left:
            print(f"left: {line}")
        print("old brand: zero outside the kept areas" if not left else f"old brand: {len(left)} counts not zero")
        return 1 if left else 0
    text = render(per_file, head_sha(root))
    if args.stdout:
        sys.stdout.write(text)
    else:
        (root / REPORT).write_text(text)
        print(f"wrote {REPORT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
