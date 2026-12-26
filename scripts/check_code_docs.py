"""Check the code documentation standard (docs/code-docs.md, D-473).

Checks, for the code that exists so far (nothing fails before the workspace exists):
- every crate under app/ (a folder with Cargo.toml) has a CLAUDE.md of at most
  120 lines and 8,192 bytes with the three headings, in order, and is named in
  docs/architecture.md; its NOTES.md, where there is one, holds one entry per line
  (`- [REQ-IDS] (section) text`, at most 600 characters), D-3474;
- every .rs file under app/ and tests/ starts with a //! module comment;
- no comment in the product's code, and no page template, holds a build code (`D-`, `L-` or `T` and a
  number), the owner's first name or the name of an AI tool, model or review robot; test files are left
  out, and the AI provider's name may stand only where the product uses or names that service;
- every SQL file in migrations/ starts with a -- comment;
- every requirement ID named in app/ code or a crate CLAUDE.md or NOTES.md exists in docs/spec/;
- once every file a build task owns exists, each of the task's requirements is
  named in one of those files.

Usage: python3 scripts/check_code_docs.py [--root REPO_ROOT]
Exit status 1 lists each problem.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_file_size import overflow_folders  # sibling script, imported after its folder is on the path

HEADINGS = ("## Purpose", "## Never break", "## Detail")  # D-3474: the rest lives in the crate's NOTES.md
MAX_CRATE_DOC_LINES = 120
# D-3474: Claude Code loads a crate's CLAUDE.md into every session that reads a file in the crate, so it
# stays small; the detail goes in NOTES.md, which a session greps by requirement ID.
MAX_CRATE_DOC_BYTES = 8_192
CRATE_DOC_TASK_BYTES = 400  # room one task in flight may take in a crate CLAUDE.md: one Never-break bullet (T437)
NOTE_SAME_OPENING = 80  # characters of entry text that mark two entries as versions of one (note_duplicates)
MAX_NOTE_LINE_CHARS = 600  # one NOTES.md entry: its ID prefix and section tag plus at most 400 characters of text
NOTE_ENTRY = re.compile(r"^- \[(?:-|[A-Z][A-Z0-9]{1,5}-\d{3}(?: [A-Z][A-Z0-9]{1,5}-\d{3})*)\] \([a-z]+(?: \d+)?\) \S")
REQ_DEF = re.compile(r"^- \*\*([A-Z0-9]+-\d{3})\*\*", re.MULTILINE)
REQ_REF = re.compile(r"\b(?!TD-)(?!D-)([A-Z][A-Z0-9]{1,5}-\d{3})\b")
SKIP_DIRS = {"target", "node_modules", ".git"}

# What no comment may hold (docs/code-docs.md section 3): a reader has nowhere to look these up.
BANNED = (
    ("a build code", re.compile(r"(?<![\w-])(?:[DL]-\d{3,4}|T\d{3,4})(?!\w)"), "write the reason in words"),
    ("the owner's name", re.compile(r"\bCasey\b"), "write `the owner`"),
    (
        "an AI tool or model name",
        re.compile(
            r"\b(?:Hermes|Fable|Opus|Sonnet|Haiku|ChatGPT|GPT-\d\w*|OpenAI|Codex|Copilot|Gemini|Claude Code)\b"
        ),
        "leave it out",
    ),
)
PROVIDER = re.compile(r"\b(?:Claude|Anthropic)\b")  # the AI service the product itself calls
# The code that calls the service, and the public pages that tell people about it.
PROVIDER_PLACES = ("app/adapters/src/", "app/ai/src/", "app/server/src/ai_client.rs", "app/site/")
# Comments and the literals that may hold a comment mark, so a `//` in a web address is no comment.
CODE_TOKENS = re.compile(
    r"(?P<note>//[^\n]*|/\*.*?\*/)"
    r"|(?<!\w)(?:b|c)?r(?P<hashes>#*)\".*?\"(?P=hashes)"
    r"|\"(?:\\.|[^\"\\])*\""
    r"|'(?:\\u\{\w+\}|\\x\w\w|\\.|[^'\\\n])'",
    re.DOTALL,
)


def spec_ids(root: Path) -> set[str]:
    """Every requirement ID defined in docs/spec/*.md."""
    ids: set[str] = set()
    for path in sorted((root / "docs/spec").glob("*.md")):
        ids.update(REQ_DEF.findall(path.read_text(encoding="utf-8")))
    return ids


def files_under(root: Path, folder: str, suffix: str) -> list[Path]:
    base = root / folder
    if not base.is_dir():
        return []
    return [p for p in sorted(base.rglob(f"*{suffix}")) if not SKIP_DIRS & set(p.relative_to(root).parts)]


def first_text_line(path: Path) -> str:
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            return line.strip()
    return ""


def check_crate_doc(root: Path, crate: Path, architecture: str) -> list[str]:
    rel = crate.relative_to(root).as_posix()
    named = (rel, f"`{crate.name}`", f"  {crate.name}/")
    problems = [] if any(n in architecture for n in named) else [f"{rel}: crate not named in docs/architecture.md"]
    doc = crate / "CLAUDE.md"
    if not doc.is_file():
        return problems + [f"{rel}/CLAUDE.md: missing (docs/code-docs.md section 2)"]
    text = doc.read_text(encoding="utf-8")
    lines = text.splitlines()
    if len(lines) > MAX_CRATE_DOC_LINES:
        problems.append(f"{rel}/CLAUDE.md: {len(lines)} lines, limit {MAX_CRATE_DOC_LINES}")
    if len(text.encode("utf-8")) > MAX_CRATE_DOC_BYTES:
        problems.append(f"{rel}/CLAUDE.md: {len(text.encode('utf-8'))} bytes, limit {MAX_CRATE_DOC_BYTES}; move detail to NOTES.md")
    found = [h for h in (line.strip() for line in lines) if h in HEADINGS]
    if found != list(HEADINGS):
        problems.append(f"{rel}/CLAUDE.md: headings must be, in order: {', '.join(HEADINGS)}")
    return problems + check_crate_notes(root, crate)


def check_crate_notes(root: Path, crate: Path) -> list[str]:
    """A crate's NOTES.md (D-3474), where there is one: a `# ` title line, then one entry per line."""
    path = crate / "NOTES.md"
    if not path.is_file():
        return []
    rel = path.relative_to(root).as_posix()
    lines = path.read_text(encoding="utf-8").splitlines()
    problems = [] if lines and lines[0].startswith("# ") else [f"{rel}: line 1 must be a `# ` title"]
    return problems + note_line_problems(rel, lines) + note_duplicates(rel, lines)


def note_line_problems(rel: str, lines: list[str]) -> list[str]:
    """Each NOTES.md line after the title: an entry, at most MAX_NOTE_LINE_CHARS long."""
    problems: list[str] = []
    for number, line in enumerate(lines[1:], 2):
        if line.strip() and not NOTE_ENTRY.match(line):
            problems.append(f"{rel}:{number}: not an entry `- [REQ-IDS or -] (section) text`")
        elif len(line) > MAX_NOTE_LINE_CHARS:
            problems.append(f"{rel}:{number}: {len(line)} characters, limit {MAX_NOTE_LINE_CHARS}; make it two entries")
    return problems


def note_duplicates(rel: str, lines: list[str]) -> list[str]:
    """Errors for an entry repeated exactly, or two entries with the same IDs and section whose text opens
    with the same NOTE_SAME_OPENING characters but differs: the shape git's union merge (.gitattributes) leaves
    when two tasks edit one entry, keeping both versions (D-3474). The task that merged them keeps one."""
    problems: list[str] = []
    seen: dict[str, int] = {}
    for number, line in enumerate(lines[1:], 2):
        match = NOTE_ENTRY.match(line)
        if not match:
            continue
        head, text = line[: match.end() - 1], line[match.end() - 1 :]
        key = head + text[:NOTE_SAME_OPENING]
        if key in seen:
            kind = "repeats" if lines[seen[key] - 1] == line else "is another version of"
            problems.append(f"{rel}:{number}: {kind} line {seen[key]}; keep one entry")
        else:
            seen[key] = number
    return problems


def check_crates(root: Path) -> list[str]:
    arch_path = root / "docs/architecture.md"
    architecture = arch_path.read_text(encoding="utf-8") if arch_path.is_file() else ""
    problems: list[str] = []
    for manifest in sorted((root / "app").glob("*/Cargo.toml")) if (root / "app").is_dir() else []:
        problems += check_crate_doc(root, manifest.parent, architecture)
    return problems


def check_headers(root: Path) -> list[str]:
    problems: list[str] = []
    for folder in ("app", "tests"):
        for path in files_under(root, folder, ".rs"):
            if not first_text_line(path).startswith("//!"):
                problems.append(f"{path.relative_to(root)}: must start with a //! module comment")
    for path in files_under(root, "migrations", ".sql"):
        if not first_text_line(path).startswith("--"):
            problems.append(f"{path.relative_to(root)}: must start with a -- comment")
    return problems


def is_test_file(path: Path) -> bool:
    return "tests" in path.parts or path.name == "tests.rs" or path.name.endswith("_tests.rs")


def product_text(path: Path) -> list[tuple[int, str]]:
    """(line, text) of each comment in a code file, or of every line of a page template."""
    source = path.read_text(encoding="utf-8")
    if path.suffix == ".html":
        return list(enumerate(source.splitlines(), 1))
    found: list[tuple[int, str]] = []
    line, seen = 1, 0
    for token in CODE_TOKENS.finditer(source):
        if token["note"] is None:
            continue
        line += source.count("\n", seen, token.start())
        seen = token.start()
        found += [(line + i, text) for i, text in enumerate(token["note"].split("\n"))]
    return found


def check_comments(root: Path) -> list[str]:
    """Comments and templates explain themselves: no build codes, no owner's name, no AI tool names."""
    problems: list[str] = []
    for path in [p for suffix in (".rs", ".ts", ".css", ".html") for p in files_under(root, "app", suffix)]:
        rel = path.relative_to(root)
        if is_test_file(rel):
            continue
        provider_ok = rel.as_posix().startswith(PROVIDER_PLACES)
        for number, text in product_text(path):
            for what, pattern, fix in BANNED:
                problems += [f"{rel}:{number}: {what} ({word}); {fix}" for word in pattern.findall(text)]
            if not provider_ok and (name := PROVIDER.search(text)):
                problems.append(f"{rel}:{number}: the AI provider's name ({name[0]}) where the product does not use it")
    return problems


def check_references(root: Path, known: set[str]) -> list[str]:
    problems: list[str] = []
    sources = files_under(root, "app", ".rs") + files_under(root, "app", "CLAUDE.md") + files_under(root, "app", "NOTES.md")
    for path in sources:
        for ref in sorted(set(REQ_REF.findall(path.read_text(encoding="utf-8")))):
            if ref not in known:
                problems.append(f"{path.relative_to(root)}: names {ref}, which is not in docs/spec/")
    return problems


def check_trace(root: Path) -> list[str]:
    tasks_path = root / "kit/tasks.json"
    if not tasks_path.is_file():
        return []
    problems: list[str] = []
    for task in json.loads(tasks_path.read_text(encoding="utf-8"))["tasks"]:
        files = [root / p for p in task.get("owns", []) if not p.endswith("/")]
        if task.get("type") != "build" or not files or not all(p.is_file() for p in files):
            continue
        files += [p for o in overflow_folders(task["owns"]) for p in sorted((root / o).rglob("*.rs"))]  # D-7627
        text = "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in files)
        for req in task.get("requirements", []):
            if not re.search(rf"\b{re.escape(req)}\b", text):
                problems.append(f"{task['id']}: {req} is named in none of its owned files")
    return problems


ROOT_CLAUDE_MD_MAX_LINES = 200  # BUILD_BRIEF.md:491


def check_root_claude_md(root: Path) -> list[str]:
    """The session rules file stays short enough to be read every session (BUILD_BRIEF.md:491, D-479)."""
    path = root / "CLAUDE.md"
    if not path.is_file():
        return []  # a fixture tree; the real repository always has one
    count = len(path.read_text(encoding="utf-8").splitlines())
    if count > ROOT_CLAUDE_MD_MAX_LINES:
        return [f"CLAUDE.md: {count} lines, limit {ROOT_CLAUDE_MD_MAX_LINES}"]
    return []


def run(root: Path) -> list[str]:
    return (
        check_root_claude_md(root)
        + check_crates(root)
        + check_headers(root)
        + check_comments(root)
        + check_references(root, spec_ids(root))
        + check_trace(root)
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = parser.parse_args(argv)
    problems = run(args.root)
    for problem in problems:
        print(problem)
    print(f"check_code_docs: {len(problems)} problem(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
