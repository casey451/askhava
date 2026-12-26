"""Writes and checks THIRD_PARTY_NOTICES.md: the licenses of the other people's code Laftly ships.

It lists every Rust package compiled into `laftly-server` and `worker` for Linux, with its version,
license, source and the license text found in the package. Packages used only to build or test are left
out. Cargo names the packages from `Cargo.lock`, so a dependency change makes the page stale.

Never break: the output depends only on the lock file and the packages, never on the date or the
machine, or `--check` would fail for no reason. Email addresses in license texts are written "name at
domain", because no real address may stand in this repository (`scripts/pii_scan.py`).

Usage (needs the Rust toolchain and the packages `cargo build` downloads):
  python3 scripts/third_party_notices.py --write   # after a change to Cargo.lock
  python3 scripts/third_party_notices.py --check   # exit 1 when the page is stale
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = "THIRD_PARTY_NOTICES.md"
PROGRAM = "laftly-server"
TARGET = "x86_64-unknown-linux-gnu"
LICENSE_FILE = re.compile(r"(?:un)?licen[cs]e|copying|notice|copyright", re.IGNORECASE)
REFUSED = re.compile(r"gpl", re.IGNORECASE)  # `deny.toml` allows no GPL license, also not as one of two offered
NOT_TEXT = {".rs", ".go", ".py", ".toml", ".html"}
EMAIL = re.compile(r"(?<=[\w.+-])@(?=[\w-]+\.)")
APACHE_END = "END OF TERMS AND CONDITIONS"
COPYRIGHT_LINE = re.compile(r"^\s*copyright (?![\[{]yyyy|\[year|owner|notice|license)", re.IGNORECASE | re.MULTILINE)

INTRO = """# Third-party notices

Laftly includes work by other people. This page names it, with the license each author chose.

Made by `scripts/third_party_notices.py` from `Cargo.lock`. Do not edit it by hand. The checks on GitHub fail when it no longer matches.

- **Rust packages:** the {count} below are compiled into `laftly-server` and `worker` for Linux. Packages used only to build or test are not listed. Where a license says "OR", its author offers a choice. This page repeats every text offered, except a GPL one: `deny.toml` allows no GPL license, and only `self_cell` offers one, beside Apache-2.0.
- **The Rust standard library** is compiled in too: MIT OR Apache-2.0, <https://github.com/rust-lang/rust>.
- **Fonts:** Gelasio and DM Sans, under the SIL Open Font License 1.1. The license texts are beside the font files, in `app/site/static/fonts/`.
- **JavaScript packages:** none ship. Those in `package-lock.json` only build and test.
- **The production image** also holds Debian, PostgreSQL 16's client programs and the system libraries they use. Each keeps its license in the image, under `/usr/share/doc/`.

An email address inside a license text is written "name at domain". Nothing else in a text is changed, apart from line endings and spaces at the ends of lines.

## Packages

The last column gives the numbers of the license texts further down. "None in package" means that the author published no license file with it. The license name is still the author's own, and `https://spdx.org/licenses/` has the standard text.

| Package | Version | License | Source | Texts |
|---|---|---|---|---|
"""


def cargo(*args: str) -> str:
    """One cargo command's output; the lock file is never changed. A failure ends the script."""
    done = subprocess.run(["cargo", *args, "--locked"], cwd=ROOT, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise SystemExit(f"third_party_notices: cargo {args[0]} failed:\n{done.stderr.strip()}")
    return done.stdout


def shipped() -> list[dict]:
    """The outside packages compiled into the programs, by name and version, as cargo describes them."""
    tree = cargo("tree", "-p", PROGRAM, "-e", "normal,no-proc-macro", "--target", TARGET, "--prefix", "none", "-f", "{p}")
    names = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    known = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))["packages"]
    found = [p for p in known if p["source"] and (p["name"], "v" + p["version"]) in names]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def license_texts(folder: Path) -> list[str]:
    """The license files anywhere in a package, cleaned: LF line ends, no trailing space, no "@" address."""
    files = [p for p in folder.rglob("*") if p.is_file() and LICENSE_FILE.match(p.name)
             and p.suffix not in NOT_TEXT and not REFUSED.search(p.name)]
    texts = []
    for path in sorted(files):
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        text = EMAIL.sub(" at ", "\n".join(line.rstrip() for line in lines).strip("\n"))
        if text.strip():
            texts.append(text)
    return texts


def same_text_key(text: str) -> str:
    """Equal for two copies of one text that differ only in spacing, or, for the Apache license, in the
    unfilled example after its terms. A copy with its own copyright line stays separate."""
    terms, end, example = text.partition(APACHE_END)
    if end and not COPYRIGHT_LINE.search(example):
        text = terms
    return " ".join(text.split()).lower()


def render(packages: list[dict]) -> str:
    """The whole page: one row per package, then each different license text once."""
    numbers: dict[str, int] = {}
    texts: list[tuple[str, list[str]]] = []
    rows = []
    for package in packages:
        label, used = f"{package['name']} {package['version']}", []
        for text in license_texts(Path(package["manifest_path"]).parent):
            number = numbers.setdefault(same_text_key(text), len(numbers) + 1)
            if number > len(texts):
                texts.append((text, []))
            if number not in used:
                used.append(number)
                texts[number - 1][1].append(label)
        source = package["repository"] or f"https://crates.io/crates/{package['name']}"
        rows.append(f"| {package['name']} | {package['version']} | {package['license'] or 'see the texts'} | <{source}> "
                    f"| {', '.join(map(str, used)) or 'None in package'} |")
    page = INTRO.format(count=len(packages)) + "\n".join(rows) + "\n\n## License texts\n"
    for number, (text, labels) in enumerate(texts, 1):
        page += f"\n### Text {number}\n\nFrom: {', '.join(labels)}\n\n~~~~text\n{text}\n~~~~\n"
    return page


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--write", action="store_true", help=f"write {PAGE}")
    mode.add_argument("--check", action="store_true", help=f"exit 1 when {PAGE} is stale")
    args = parser.parse_args(argv)
    page, path = render(shipped()), ROOT / PAGE
    if args.write:
        path.write_text(page, encoding="utf-8")
        print(f"wrote {PAGE}")
        return 0
    if not path.is_file() or path.read_text(encoding="utf-8") != page:
        print(f"{PAGE} does not match Cargo.lock: run python3 scripts/third_party_notices.py --write")
        return 1
    print(f"{PAGE} matches Cargo.lock")
    return 0


if __name__ == "__main__":
    sys.exit(main())
