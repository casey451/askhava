#!/usr/bin/env python3
"""Switch the old name "Ask Hava" / askhava to Laftly across the tracked tree (D-7316).

The sweep pull request runs this once with --apply; --check then reports any old name that comes back. One ordered table,
RULES, holds the D-7316 name scheme, longest and most specific forms first; on each line a span
taken by an earlier rule is never matched again, so every rewrite is deterministic. The new name
takes the old name's case: `askhava` -> `laftly`, `ASKHAVA` -> `LAFTLY`, any other casing
(`Askhava`, `AskHava`, `Ask Hava`) -> `Laftly`.

What it never rewrites:
- the areas tests/docs/old_brand_inventory.py keeps (`KEPT`: history, sources/, generated prompts,
  the files that keep the old name on purpose), listed with their file counts in the output;
- the external names that stay Casey's steps (`EXTERNAL` there: the repository casey451/askhava and
  its URLs, the routine "Ask Hava build runner", the environment ask-hava-build);
- "Hava" alone (WEB-025; counted only) and anything not prefixed by "ask" (Havasu, Havasupai);
- in docs and kit/tasks.json only, the prose form "Ask Hava" on a line that records the rename itself
  (it already says Laftly, or says "formerly" or "renamed"), and askhava.com on such a line when the
  prose form is there too. Identifier forms change on every line.
A path whose name holds the old name is listed, never renamed.

Usage (standard library only, run from anywhere; reads only files tracked by git):
    python3 scripts/old_brand_rename.py                  # dry run: counts by form and by area
    python3 scripts/old_brand_rename.py --apply          # rewrite files in place (UTF-8, line endings kept)
    python3 scripts/old_brand_rename.py --check          # exit 1 if --apply would change anything
    python3 scripts/old_brand_rename.py --spec-ids       # requirement IDs whose docs/spec/ lines --apply changes
    python3 scripts/old_brand_rename.py --paths app docs # limit any mode to these files or folders
It prints counts, form names and paths, never the matched lines. Exit 2 if git cannot list files.
"""

from __future__ import annotations

import argparse
import importlib.util
import re
import subprocess
import sys
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from types import ModuleType

ROOT = Path(__file__).resolve().parents[1]
TASK_LIST = "kit/tasks.json"  # finished rename tasks quote the old name (D-3347, D-7316)
INVENTORY = ROOT / "tests" / "docs" / "old_brand_inventory.py"


def _load_inventory() -> ModuleType:
    spec = importlib.util.spec_from_file_location("old_brand_inventory", INVENTORY)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


inv = _load_inventory()

EXTERNAL_FORM = "external name (kept)"
RECORD_FORM = "old name on a rename-record line in docs or the task list (kept)"
PROSE_FORM = "prose Ask Hava"
DOMAIN_FORM = "domain askhava.com"
PROSE = re.compile(r"\b(?P<old>ask hava)\b", re.I)
# Each rule: (form, pattern). Group `old` is the part swapped for the new name; a rule with no `old`
# group only claims its span so no later rule rewrites it.
RULES: list[tuple[str, re.Pattern[str]]] = [
    (EXTERNAL_FORM, inv.EXTERNAL),
    ("cookie __Host-askhava-*", re.compile(r"__Host-(?P<old>askhava)-", re.I)),
    ("header X-Askhava-*", re.compile(r"\bX-(?P<old>Askhava)-", re.I)),
    (DOMAIN_FORM, re.compile(r"(?P<old>askhava)\.com\b", re.I)),
    ("fake domain askhava.test/.example", re.compile(r"\b(?P<old>askhava)\.(?:test|example)\b", re.I)),
    ("env var ASKHAVA_*", re.compile(r"\b(?P<old>ASKHAVA)_")),
    ("identifier askhava_<name>", re.compile(r"\b(?P<old>askhava)_")),
    ("crate askhava-<name>", re.compile(r"\b(?P<old>askhava)-(?=[a-z])")),
    ("path /srv/askhava", re.compile(r"/srv/(?P<old>askhava)\b")),
    ("setting askhava.<name>", re.compile(r"\b(?P<old>askhava)\.(?=[a-z_])")),
    ("name ask_hava / ask-hava", re.compile(r"(?P<old>ask[_-]hava)(?!su)", re.I)),
    (PROSE_FORM, PROSE),
    # Last: any askhava left, by case, alone or inside a longer word (x_askhava_key, libaskhava_core).
    ("other askhava", re.compile(r"(?P<old>askhava)(?!su)", re.I)),
]
RECORD_LINE = re.compile(r"laftly|formerly|renamed", re.I)
OLD_IN_PATH = re.compile(r"ask[ _-]?hava(?!su)", re.I)
SPEC_ID = re.compile(r"^\s*- \*\*([A-Z][A-Z0-9]*-\d+)\*\*")


def new_name(old: str) -> str:
    """The new name in the old name's case."""
    if old.isupper():
        return "LAFTLY"
    if old.islower():
        return "laftly"
    return "Laftly"


@dataclass
class Result:
    """What a run found: rewrites by form and area, kept spans, and the files and IDs touched."""

    forms: Counter[str] = field(default_factory=Counter)
    areas: Counter[str] = field(default_factory=Counter)
    kept: Counter[str] = field(default_factory=Counter)
    skipped: Counter[str] = field(default_factory=Counter)
    changed: dict[str, str] = field(default_factory=dict)
    spec_ids: set[str] = field(default_factory=set)
    paths: set[str] = field(default_factory=set)


def rewrite_line(line: str, keep_prose: bool, found: Counter[str]) -> str:
    """The line with every rule applied once, left to right; counts each span's form into found."""
    taken: list[tuple[int, int, str]] = []
    record = {PROSE_FORM, DOMAIN_FORM} if keep_prose and PROSE.search(line) else set()
    for form, pattern in RULES:
        for m in pattern.finditer(line):
            if any(m.start() < e and s < m.end() for s, e, _ in taken):
                continue
            if "old" not in pattern.groupindex or form in record:
                taken.append((m.start(), m.end(), m.group(0)))
                found[RECORD_FORM if form in record else form] += 1
                continue
            o_start, o_end = m.span("old")
            new = line[m.start():o_start] + new_name(m.group("old")) + line[o_end:m.end()]
            taken.append((m.start(), m.end(), new))
            found[form] += 1
    out, at = [], 0
    for start, end, new in sorted(taken):
        out.append(line[at:start] + new)
        at = end
    return "".join(out) + line[at:]


def rewrite_text(text: str, records: bool) -> tuple[str, Counter[str], list[int]]:
    """The rewritten text (line endings kept), the forms found and the changed line numbers (1-based)."""
    found: Counter[str] = Counter()
    lines, changed = [], []
    for number, line in enumerate(text.splitlines(keepends=True), start=1):
        keep_prose = records and bool(RECORD_LINE.search(line))
        new = rewrite_line(line, keep_prose, found)
        if new != line:
            changed.append(number)
        lines.append(new)
    found["prose Hava alone (reported only)"] = sum(len(inv.HAVA_ALONE.findall(x)) for x in lines)
    return "".join(lines), +found, changed


def tracked_files(root: Path, paths: list[str]) -> list[str]:
    """Files git tracks under root, limited to paths when given; a path matching no file raises."""
    cmd = ["git", "ls-files", "-z", *(["--error-unmatch"] if paths else []), "--", *paths]
    out = subprocess.run(cmd, cwd=root, capture_output=True, check=True).stdout
    return sorted(p for p in out.decode("utf-8").split("\0") if p)


def read_text(path: Path) -> str | None:
    """The file as UTF-8 text, or None for a binary, unreadable or non-regular file."""
    if path.suffix.lower() in inv.BINARY or path.is_symlink() or not path.is_file():
        return None
    data = path.read_bytes()
    if b"\0" in data:
        return None
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError:
        return None


def is_kept(rel: str, area: str) -> bool:
    """True for a file no rename may touch: a KEPT area, and sources/ whatever the area table says."""
    return area in inv.KEPT or rel.startswith("sources/")


def spec_ids(text: str, changed: list[int]) -> set[str]:
    """The requirement ID each changed line belongs to: its own leading ID or the last one above it."""
    ids, current = set(), None
    wanted = set(changed)
    for number, line in enumerate(text.splitlines(), start=1):
        m = SPEC_ID.match(line)
        current = m.group(1) if m else current
        if number in wanted and current:
            ids.add(current)
    return ids


def run(root: Path, paths: list[str]) -> Result:
    """Scan the tracked files under root (or paths) and compute every rewrite, writing nothing."""
    result = Result()
    for rel in tracked_files(root, paths):
        area = inv.area_of(rel)
        if is_kept(rel, area):
            result.skipped[area] += 1
            continue
        if OLD_IN_PATH.search(rel):
            result.paths.add(rel)
        text = read_text(root / rel)
        if text is None:
            continue
        new, found, changed = rewrite_text(text, area == "docs" or rel == TASK_LIST)
        for form, n in found.items():
            target = result.kept if "(kept)" in form or "(reported only)" in form else result.forms
            target[form] += n
            if target is result.forms:
                result.areas[area] += n
        if new != text:
            result.changed[rel] = new
            if rel.startswith("docs/spec/"):
                result.spec_ids |= spec_ids(text, changed)
    return result


def report(result: Result, mode: str) -> list[str]:
    """The summary lines: forms, areas, kept spans, skipped areas and paths to rename by hand."""
    lines = [f"old brand rename ({mode}): {sum(result.forms.values())} rewrites in {len(result.changed)} files"]
    lines += ["rewrites by form:"] + [f"  {f}: {n}" for f, n in sorted(result.forms.items())]
    lines += ["rewrites by area:"] + [f"  {a}: {n}" for a, n in sorted(result.areas.items())]
    lines += ["kept, not rewritten:"] + [f"  {f}: {n}" for f, n in sorted(result.kept.items())]
    lines += ["skipped areas (stay as written), files:"]
    lines += [f"  {a}: {n}" for a, n in sorted(result.skipped.items())]
    lines += [f"paths holding the old name (rename by hand): {len(result.paths)}"]
    lines += [f"  {p}" for p in sorted(result.paths)]
    return lines


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = ap.add_mutually_exclusive_group()
    group.add_argument("--apply", action="store_true", help="rewrite the files in place")
    group.add_argument("--check", action="store_true", help="exit 1 if --apply would change anything")
    group.add_argument("--spec-ids", action="store_true", help="print the requirement IDs --apply changes")
    ap.add_argument("--paths", nargs="+", default=[], metavar="P", help="limit the run to these paths")
    ap.add_argument("--root", default=str(ROOT), help="repository root (default: this checkout)")
    args = ap.parse_args(argv)
    root = Path(args.root)
    try:
        result = run(root, args.paths)
    except (subprocess.CalledProcessError, FileNotFoundError) as err:
        print(f"old brand rename: cannot list tracked files: {err}", file=sys.stderr)
        return 2
    if args.spec_ids:
        print("\n".join(sorted(result.spec_ids)) if result.spec_ids else "no spec requirement changes")
        return 0
    if args.apply:
        for rel, text in result.changed.items():
            with open(root / rel, "w", encoding="utf-8", newline="") as handle:
                handle.write(text)
    print("\n".join(report(result, "applied" if args.apply else "dry run, no file changed")))
    return 1 if args.check and result.changed else 0


if __name__ == "__main__":
    raise SystemExit(main())
