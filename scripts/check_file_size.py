"""No code file grows without limit (D-7613).

Counts lines in every tracked product or tooling code file: `app/*/src/**/*.rs`, `app/*/static/**/*.ts`
and the Python in `runner/`, `scripts/`, `stand_ins/`, `twin/`, `perf/` and `dev/`. A file may hold LIMIT lines.
Test files are left out: a long list of cases reads top to bottom and has no parts to find.
All production and tooling modules now meet the same limit. CEILINGS stays empty (D-7726).
This script is locked (kit/plan.lock), so raising a ceiling takes a plan change and a decision.
Usage: python3 scripts/check_file_size.py [--root .] [--print-ceilings]
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

LIMIT = 800
STEP, SPARE = 50, 20
CHECKED = re.compile(r"^(?:app/[^/]+/src/.+\.rs|app/[^/]+/static/.+\.ts|(?:runner|scripts|stand_ins|twin|dev|perf)/.+\.py)$")
TESTS = re.compile(r"/tests/|/tests\.rs$|(?:^|/)test_[^/]+\.py$")
CEILINGS: dict[str, int] = {}


def overflow_folders(owns: list[str]) -> dict[str, str]:
    """Each owned folder that is only room for an owned file to grow: `x/` beside `x.rs` (D-7627), with its file.
    CEILINGS is not asked: a rename or a split takes the file off it while tasks still hold the folder."""
    return {o: f"{o[:-1]}.rs" for o in owns if o.endswith("/") and f"{o[:-1]}.rs" in owns}


def checked_files(root: Path) -> list[str]:
    done = subprocess.run(["git", "-C", str(root), "ls-files", "-z"], capture_output=True, text=True, check=True)
    names = [n for n in done.stdout.split("\0") if CHECKED.match(n) and not TESTS.search(n)]
    return sorted(n for n in names if (root / n).is_file())


def lengths(root: Path) -> dict[str, int]:
    return {name: len((root / name).read_text(encoding="utf-8").splitlines()) for name in checked_files(root)}


def ceiling_for(lines: int) -> int:
    return -(-(lines + SPARE) // STEP) * STEP


def problems(sizes: dict[str, int], ceilings: dict[str, int]) -> list[str]:
    out = []
    for name, lines in sizes.items():
        top = ceilings.get(name, LIMIT)
        if lines > top:
            out.append(f"{name}: {lines} lines, over its limit of {top}; move a part into a new module")
    for name in sorted(ceilings):
        lines = sizes.get(name, 0)
        if lines <= LIMIT:
            why = f"now {lines} lines" if name in sizes else "gone"
            out.append(f"{name}: {why}, so remove its entry from CEILINGS in scripts/check_file_size.py")
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=".")
    parser.add_argument("--print-ceilings", action="store_true", help="print the list as it would be written today")
    args = parser.parse_args(argv)
    sizes = lengths(Path(args.root))
    if args.print_ceilings:
        for name, lines in sizes.items():
            if lines > LIMIT:
                print(f'    "{name}": {ceiling_for(lines)},')
        return 0
    found = problems(sizes, CEILINGS)
    for line in found:
        print(f"ERROR {line}")
    oversized = sum(lines > LIMIT for lines in sizes.values())
    errors = "error" if len(found) == 1 else "errors"
    print(f"file size: {len(sizes)} files checked, {oversized} over {LIMIT} lines, {len(found)} {errors}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
