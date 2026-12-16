"""Check that a doc compaction lost no fact: every removed line is kept where its map says (D-3856, T499).

Usage:
  python3 scripts/check_doc_compaction.py --map FILE [--base REF]   # one map; REF defaults to the map's base
  python3 scripts/check_doc_compaction.py --ci                      # Ci: every map the change adds or edits
A compaction's acceptance passes `--base $(git merge-base origin/main HEAD)`. "Now" is the committed HEAD, read from
git objects (no symlink followed). Exit 1 names each problem.

The map is JSON under docs/reviews/doc-maps/, with no other keys and no repeated key:
  {"base": "<the full 40-character SHA it was made against, never a ref such as origin/main>",
   "removed": [{"path": "app/x/CLAUDE.md", "sha256": "<SHA-256 of the line's UTF-8 bytes, no newline>",
                "targets": ["app/x/NOTES.md:12-14", "docs/y.md:3"]}],
   "moves": {"old/path.md": "new/path.md"},
   "left": ["deferred work, routed by D-6769; the check ignores this list"]}
It names its entries' paths, their targets and its moves, at least one: each plain and relative (no `..`, `.`, empty
part), a UTF-8 regular file at the base or now reached through no symlink, not the map nor under docs/reviews/doc-maps/
or docs/handoff/drafts/. An app/*/CLAUDE.md or app/*/NOTES.md that lost lines is named. For each named path but a move's
old one, every line at the base gone or changed now (per file) is listed, identical lines each or in one entry with a
target per copy; an entry for a line not removed (since the check base or the map's base) fails. Targets lie in the file
now. An entry passes when its line is blank or whole in a target; else its targets (20 lines at most) yield the line's
URLs, IDs, paths, file names, words with a digit (8am, T060; not a number inside an ID), backticked or quoted text and
modal words (never, not, n't, cannot, no, none, nor, nothing, nobody, neither, without, only, must, may, unless, except,
before, after), and its bare numbers, amounts, times ("8 a.m." is 8am) and number words (one to twenty, first to
tenth...) in order, by the same rule; or a tokenless line shares 60% of its content words with one range. A move's old
path is gone now, its bytes those of the new path. Each backticked `path:N`, `path:N-M`, following `:N` or bare
`name.md:N` (each named path so named) in the tree but the history files (docs/decisions.md, docs/handoff/,
docs/audit/, docs/audits/, docs/reviews/, docs/archive/, docs/for-casey-review.md, docs/PREBUILD.md, docs/pilot/;
D-6751, D-6770, D-7344) and the generated kit/prompts/ (each source is scanned itself or is history; D-7374)
citing a named path shows the same text at the base and now (a moved path's from its old path; a line missing at
both is equal), unless that path and span were cited nowhere at the base and the line now is a listed one its
entry keeps whole.
`--ci` checks the maps base..HEAD adds or changes (`--no-renames`) from `git merge-base origin/main HEAD`, or HEAD^1 on
main; the map's base is its ancestor; missing history is deepened (D-5676), then fails.

Known limits (D-7202; a finding inside one is a docs/for-casey-review.md line, not a defect): 1. a line that only
shifts above a backticked citation of a named file cannot be listed, so compact below the last cited line; 2. any file
existing now may be a target; 3. rewording that keeps every token passes (swapped clauses, a moved negation, a set token
in another sentence of the span); 4. a claude/train/* range carries two tasks' changes; 5. unnamed files are checked
only for app/*/CLAUDE.md and app/*/NOTES.md, and a changed citing line there must be named; 6. a change with no map is
never checked; 7. "four" is not "4", and reordered numbers fail; 8. a bare-name citation matches every named path of
that name; 9. "one", "first", "no" and "only" are tokens; 10. the check is lexical within the 20-line span; 11. "now"
is the committed HEAD; 12. `left` is not checked; 13. the history files and kit/prompts/ above are not scanned.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from collections import Counter
from collections.abc import Iterator
from pathlib import Path

MAPS_DIR = "docs/reviews/doc-maps/"
NO_NAMED_DIRS = (MAPS_DIR, "docs/handoff/drafts/")  # D-7190 (e), D-6770: never where a kept fact lives
HISTORY = ("docs/decisions.md", "docs/handoff", "docs/audit", "docs/audits", "docs/reviews", "docs/archive",
           "docs/for-casey-review.md", "docs/PREBUILD.md", "docs/pilot")  # D-6751, D-6770, D-7344: never kept current
GENERATED = ("kit/prompts",)  # D-7374: scripts/gen_prompts.py output; its sources are scanned or history
CITE_EXCLUDES = tuple(f":(exclude){path}" for path in HISTORY + GENERATED)
MAP_KEYS, ENTRY_KEYS = {"base", "removed", "moves", "left"}, {"path", "sha256", "targets"}
MAX_FACT_LINES, WORD_SHARE = 20, 0.6
FULL_SHA, LINE_SHA = re.compile(r"[0-9a-f]{40}"), re.compile(r"[0-9a-f]{64}")
TARGET = re.compile(r"(?P<path>.+):(?P<start>[1-9]\d*)(?:-(?P<end>[1-9]\d*))?")
CITATION = re.compile(r"`(?P<path>[^`\s]*?):(?P<start>[1-9]\d*)(?:-(?P<end>[1-9]\d*))?`")  # `:N` cites the last path
PHRASES = re.compile(r'`([^`\n]+)`|"([^"\n]+)"|“([^”\n]+)”')  # backticked names, quoted text
URL = re.compile(r"https?://[^\s`<>\"')]*[^\s`<>\"').,;:!?]")
AMOUNT = re.compile(r"\$?[\d.,:]+(?:am|pm)?%?")  # counted and in order: "8am to 8pm" keeps both 8s (rounds 4, 5)
NUMWORD = re.compile(r"(?i)\b(?:zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|(?:thir|four|"
                     r"fif|six|seven|eigh|nine)teen|twenty|hundred|thousand|once|twice|half|first|second|third|(?:four|"
                     r"fif|six|seven|eigh|nin|ten)th)\b")
PATH = re.compile(r"(?<![\w/.-])[\w.-]*\w/[\w./-]*\w|\b[\w-]+\.(?:md|rs|py|json|ya?ml|toml|sql|ts|sh|txt|html)\b")
ID = re.compile(r"\b[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*-\d+\b")  # requirement, TD- and D- IDs
NUMBER = re.compile(r"(?<![\w$])\$?\w*\d\w*(?:[.,:]\d\w*)*%?")  # whole words: 8am, $25, T499 (D-7190 a)
WORDS = re.compile(r"(?i)\b(?:never|neither|no(?:t|ne|r|thing|body)?|without|only|must|may|unless|except|before|"
                   r"after)\b")
CONTENT = re.compile(r"[^\W\d_]{3,}")
STOP = {"the", "and", "for", "are", "was", "were", "has", "have", "had", "this", "that", "with", "from", "its",
        "into", "than", "then", "them", "they", "their", "there", "these", "those", "which", "when", "where",
        "what", "who", "will", "would", "can", "could", "should", "each", "every", "any", "all", "but", "also"}
SECRETS: list[str] = []  # the authenticated fetch URL and its token, never printed (D-7190 f)


class Fail(Exception):
    """A problem that stops the check of one map (or the run); its message is printed redacted."""


def redact(text: str) -> str:
    for secret in SECRETS:
        text = text.replace(secret, "***")
    return text


def clean(path: object) -> str:
    """`path` itself when it is a plain relative repository path; else Fail."""
    parts = path.split("/") if isinstance(path, str) else [""]
    if any(p in ("", ".", "..") or "\\" in p or "\0" in p for p in parts):
        raise Fail(f"{path!r} is not a plain relative path (no leading /, `..`, `.` or empty part)")
    return path


class Repo:
    """The git objects of the repository holding the current directory, read without following a symlink."""

    def __init__(self) -> None:
        self.root, self.code, self.cache = None, 0, {}
        self.root = Path(self.git("rev-parse", "--show-toplevel").decode().strip())

    def git(self, *args: str, codes: tuple[int, ...] = (0,)) -> bytes:
        done = subprocess.run(["git", *args], cwd=self.root, capture_output=True, check=False,
                              env=dict(os.environ, GIT_TERMINAL_PROMPT="0"))
        self.code = done.returncode
        if done.returncode not in codes:
            command = next(a for a in args if not a.startswith("-"))
            raise Fail(redact(f"git {command} failed: {done.stderr.decode(errors='replace').strip()}"))
        return done.stdout

    def commit(self, ref: str) -> str | None:
        return self.git("rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}", codes=(0, 1)).decode().strip() or None

    def is_ancestor(self, old: str, new: str) -> bool:
        self.git("merge-base", "--is-ancestor", old, new, codes=(0, 1))
        return self.code == 0

    def read(self, commit: str, path: str) -> tuple[str, list[str]] | None:
        """(object id, lines) of `path` at `commit`; None when there is no such path, Fail on anything else
        (a git error, a symlink on the way, a directory, text not UTF-8: D-7190 d, g)."""
        if (commit, path) not in self.cache:
            self.cache[commit, path] = self._read(commit, path)
        return self.cache[commit, path]

    def _read(self, commit: str, path: str) -> tuple[str, list[str]] | None:
        parts, meta = path.split("/"), []
        for depth in range(1, len(parts) + 1):
            out = self.git("--literal-pathspecs", "ls-tree", "-z", commit, "--", "/".join(parts[:depth]))
            meta, _, name = out.rstrip(b"\0").decode().partition("\t")
            if name != "/".join(parts[:depth]):
                return None
            if meta.split()[0] == "120000":
                raise Fail(f"{path} passes through a symlink at {commit[:12]} (D-7190 g)")
        _, kind, oid = meta.split()
        if kind != "blob":
            raise Fail(f"{path} is not a regular file at {commit[:12]}")
        try:
            lines = self.git("cat-file", "blob", oid).decode("utf-8").split("\n")
        except UnicodeDecodeError:
            raise Fail(f"{path} is not UTF-8 text at {commit[:12]}") from None
        return oid, lines[:-1] if lines[-1] == "" else lines

    def lines(self, commit: str, path: str) -> list[str] | None:
        return (self.read(commit, path) or ("", None))[1]


def no_duplicates(pairs: list[tuple[str, object]]) -> dict[str, object]:
    keys = [k for k, _ in pairs]
    if len(set(keys)) != len(keys):
        raise Fail(f"the map repeats a key: {sorted(k for k in set(keys) if keys.count(k) > 1)}")
    return dict(pairs)


def parse_target(text: object) -> tuple[str, int, int]:
    m = TARGET.fullmatch(text) if isinstance(text, str) else None
    if not m or int(m["end"] or m["start"]) < int(m["start"]):
        raise Fail(f"target {text!r} is not `path:start-end` with 1 <= start <= end")
    return clean(m["path"]), int(m["start"]), int(m["end"] or m["start"])


def parse_entry(item: object) -> tuple[str, str, list[tuple[str, int, int]]]:
    if not isinstance(item, dict) or set(item) != ENTRY_KEYS:
        raise Fail(f"a removed entry must have exactly the keys {sorted(ENTRY_KEYS)}: {item!r}")
    if not isinstance(item["sha256"], str) or not LINE_SHA.fullmatch(item["sha256"]):
        raise Fail(f"{item['sha256']!r} is not a lowercase SHA-256")
    if not isinstance(item["targets"], list) or not item["targets"]:
        raise Fail(f"the entry for {item['sha256'][:12]} names no target")
    return clean(item["path"]), item["sha256"], [parse_target(t) for t in item["targets"]]


def load_map(raw: bytes) -> tuple[str, list, dict[str, str], set[str]]:
    """(base, removed entries, moves, every path it names) of a map, its schema checked (module docstring)."""
    try:
        doc = json.loads(raw.decode("utf-8"), object_pairs_hook=no_duplicates)
    except ValueError as err:  # UnicodeDecodeError and JSONDecodeError both
        raise Fail(f"the map is not UTF-8 JSON: {err}") from None
    if not isinstance(doc, dict) or not set(doc) <= MAP_KEYS or "base" not in doc:
        raise Fail(f"the map is an object with `base` and only the keys {sorted(MAP_KEYS)}")
    if not isinstance(doc["base"], str) or not FULL_SHA.fullmatch(doc["base"]):
        raise Fail(f"base {doc['base']!r} is not a full 40-character SHA, never a ref (D-7190 c)")
    removed, moves = doc.get("removed", []), doc.get("moves", {})
    if not isinstance(removed, list) or not isinstance(moves, dict) or not isinstance(doc.get("left", []), list):
        raise Fail("`removed` and `left` are lists and `moves` an object")
    entries = [parse_entry(item) for item in removed]
    moves = {clean(old): clean(new) for old, new in moves.items()}
    if set(moves) & {path for path, _, _ in entries}:
        raise Fail("a moved path also has removed-line entries")
    named = set(moves) | set(moves.values()) | {p for e in entries for p in [e[0], *(t[0] for t in e[2])]}
    if not named:
        raise Fail("the map names no file")
    return doc["base"], entries, moves, named


def path_problems(repo: Repo, ctx: dict, entries: list, moves: dict[str, str]) -> list[str]:
    """Every named path's place, existence and bounds (D-7190 d, e, g)."""
    problems, base, head = [], ctx["base"], ctx["head"]
    for path in sorted(ctx["named"]):
        low = path.casefold()
        if low == ctx["map"].casefold() or low.startswith(NO_NAMED_DIRS):
            problems.append(f"{path}: the map, docs/reviews/doc-maps/ and docs/handoff/drafts/ keep no fact")
        elif repo.read(base, path) is None and repo.read(head, path) is None:
            problems.append(f"{path}: exists neither at the base nor now")
    for tpath, start, end in sorted({t for e in entries for t in e[2]}):
        now = repo.lines(head, tpath)
        if now is None or end > len(now):
            problems.append(f"target {tpath}:{start}-{end} is not inside a file now")
    for old, new in moves.items():
        if repo.read(base, old) is None or repo.read(head, old) is not None or repo.read(head, new) is None:
            problems.append(f"move {old} -> {new}: the old path must be at the base and be gone now, the new now")
    return problems


def removed(repo: Repo, base: str, head: str, path: str) -> Counter[str]:
    """Each line of `path` at `base` with how many of its copies are gone now."""
    return Counter(repo.lines(base, path) or []) - Counter(repo.lines(head, path) or [])


def found(phrase: str, text: str) -> bool:
    """Whether a backticked or quoted `phrase` occurs in `text` with no letter, digit, `_` or `/` beside it."""
    left, right = r"(?<![\w/])" if re.match(r"\w", phrase) else "", r"(?![\w/])" if re.search(r"\w$", phrase) else ""
    return re.search(left + re.escape(phrase) + right, text) is not None


def plain_tokens(text: str) -> tuple[set[str], list[str]]:
    """The URL, path, file name, ID, number-word (but a number inside an ID) and modal-word tokens of `text`, and
    in order its bare numbers, amounts, times and number words. A range holds them when it yields the same set
    and the numbers as a subsequence, by this same rule."""
    ids = [m.span() for m in ID.finditer(text)]
    out = {m[0] for p in (URL, PATH, ID) for m in p.finditer(text)} | {w.lower() for w in WORDS.findall(text)}
    numbers = [m for m in NUMBER.finditer(text) if not any(a <= m.start() and m.end() <= b for a, b in ids)]
    counted = [(m.start(), m[0]) for m in numbers if AMOUNT.fullmatch(m[0])]
    counted = sorted(counted + [(m.start(), m[0].lower()) for m in NUMWORD.finditer(text)])
    return out | {m[0] for m in numbers if not AMOUNT.fullmatch(m[0])}, [t for _, t in counted]


def negations(text: str) -> str:
    """`text` with "n't" and "cannot" spelt with "not" and "8 a.m." as "8am", so the line and its ranges agree."""
    text = re.sub(r"(?i)(\d)\s*([ap])\.?\s?m\.?(?!\w)", lambda m: f"{m[1]}{m[2].lower()}m", text)
    return re.sub(r"(?i)\bcannot\b", "can not", re.sub(r"(?i)n['’]t\b", " not", text))


def content_words(text: str) -> set[str]:
    return {w.lower() for w in CONTENT.findall(text)} - STOP


def kept_problem(line: str, ranges: list[list[str]]) -> str | None:
    """Why `line` is not kept in `ranges` (the target lines now), or None when it is."""
    if not line.strip() or any(line in lines for lines in ranges):
        return None
    if sum(len(lines) for lines in ranges) > MAX_FACT_LINES:
        return f"its targets span over {MAX_FACT_LINES} lines; name the lines that keep each fact"
    norm = negations(line)  # the ranges are read spelt the same way
    (plain, numbers), phrases = plain_tokens(norm), [m[m.lastindex] for m in PHRASES.finditer(norm)]
    if plain or numbers or phrases:
        text = negations("\n".join(kept for lines in ranges for kept in lines))
        (have, kept), missing = plain_tokens(text), [p for p in phrases if not found(p, text)]
        seq = iter(kept)  # the line's numbers, as a subsequence of the ranges' ones
        missing += sorted(plain - have) + ([] if all(n in seq for n in numbers) else [f"in order: {numbers}"])
        return f"fact tokens not in its targets: {missing}" if missing else None
    words = content_words(line)
    if not words or any(len(words & content_words(" ".join(r))) >= WORD_SHARE * len(words) for r in ranges):
        return None
    return f"no target shares {WORD_SHARE:.0%} of its content words"


def entry_problems(repo: Repo, ctx: dict, path: str, group: list, gone: list[Counter]) -> list[str]:
    """One file's entries for one line hash, against its lines removed since the check base and the map's."""
    sha = group[0][1]
    line = next((t for c in gone for t in c if hashlib.sha256(t.encode()).hexdigest() == sha), None)
    copies = max(c[line] for c in gone) if line is not None else 0
    if not copies:
        return [f"{path}: entry {sha[:12]} names a line that was not removed"]
    if len(group) > copies:
        return [f"{path}: line {sha[:12]} is listed {len(group)} times but removed {copies}"]
    problems = []
    for _, _, targets in group:
        why = kept_problem(line, [repo.lines(ctx["head"], p)[s - 1:e] for p, s, e in targets])
        problems += [f"{path}: {line[:80]!r} ({sha[:12]}): {why}"] if why else []
    return problems


def removed_problems(repo: Repo, ctx: dict, entries: list, moves: dict[str, str]) -> list[str]:
    """Every removed line of every named path (but a move's old path) is listed and kept; moves keep bytes."""
    problems = []
    for path in sorted(ctx["named"] - set(moves)):
        gone = [removed(repo, ctx[base], ctx["head"], path) for base in ("base", "recorded")]
        groups: dict[str, list] = {}
        for entry in (e for e in entries if e[0] == path):
            groups.setdefault(entry[1], []).append(entry)
        for group in groups.values():
            problems += entry_problems(repo, ctx, path, group, gone)
        for line, copies in gone[0].items():
            sha = hashlib.sha256(line.encode()).hexdigest()
            listed = sum(len(e[2]) for e in groups.get(sha, []))
            if listed < copies:
                problems.append(f"{path}: removed {copies}x, targeted {listed}x: {line[:80]!r} sha256 {sha}")
    for old, new in moves.items():
        if repo.read(ctx["base"], old)[0] != repo.read(ctx["head"], new)[0]:
            problems.append(f"move {old} -> {new}: the bytes differ")
    return problems


def moved_lines(repo: Repo, ctx: dict, entries: list) -> set[tuple[str, int]]:
    """(path, line number) of each line now that is, byte for byte, a listed removed line its entry targets."""
    out = set()
    for _, sha, targets in entries:
        for path, start, end in targets:
            now = repo.lines(ctx["head"], path) or []
            out |= {(path, n) for n in range(start, end + 1) if hashlib.sha256(now[n - 1].encode()).hexdigest() == sha}
    return out


def cited_problem(repo: Repo, ctx: dict, moves: dict[str, str], path: str, span: tuple[int, int],
                  moved: set[tuple[str, int]]) -> int | None:
    """The first line of `path` cited by `span` whose text differs between the base and now and is not in
    `moved` (a new citation's leave to cite a moved line where the map keeps it), if any."""
    old = repo.lines(ctx["base"], {n: o for o, n in moves.items()}.get(path, path)) or []
    new = repo.lines(ctx["head"], moves.get(path, path)) or []
    for n in range(span[0], min(span[1], max(len(old), len(new))) + 1):
        now = new[n - 1] if n <= len(new) else None
        if (old[n - 1] if n <= len(old) else None) != now and (moves.get(path, path), n) not in moved:
            return n
    return None


def citations(repo: Repo, commit: str) -> Iterator[tuple[str, str, str, tuple[int, int], str]]:
    """(citing file, line number, cited path, (start, end), text) of each backticked `path:N(-M)` at `commit`
    outside the history files and kit/prompts/, a `:N` after one citing the same line's last path."""
    out = repo.git("grep", "-I", "-n", "-z", "-E", r"`[^`[:space:]]+:[0-9]+(-[0-9]+)?`", commit, "--", ".",
                   *CITE_EXCLUDES, codes=(0, 1))
    for record in filter(None, out.decode("utf-8", errors="replace").split("\n")):
        where, lineno, text = record.split("\0", 2)
        last = ""
        for m in CITATION.finditer(text):
            last = m["path"] or last
            yield where.partition(":")[2], lineno, last, (int(m["start"]), int(m["end"] or m["start"])), m[0]


def citation_problems(repo: Repo, ctx: dict, entries: list, moves: dict[str, str]) -> list[str]:
    """Citations of named paths (a bare file name cites each named path so named) keep their text, or, cited
    nowhere at the base (path and lines), cite a listed removed line where its entry keeps it whole (D-6751)."""
    ctx["moved"] = moved_lines(repo, ctx, entries)
    old = {(cited.casefold(), span) for _, _, cited, span, _ in citations(repo, ctx["base"])}
    problems = []
    for where, lineno, cited, span, text in citations(repo, ctx["head"]):
        cited = cited.casefold()
        moved = set() if (cited, span) in old else ctx["moved"]
        for path in [p for p in ctx["named"] if (p if "/" in cited else p.rsplit("/")[-1]).casefold() == cited]:
            changed = cited_problem(repo, ctx, moves, path, span, moved)
            problems += [] if changed is None else [f"{where}:{lineno} cites {text}: line {changed} changed"]
    return problems


def unnamed_problems(repo: Repo, ctx: dict) -> list[str]:
    """Each crate guide or notes file that lost lines the map does not name (round 5)."""
    out = repo.git("diff", "--no-renames", "--name-only", "-z", "--diff-filter=DMT", ctx["base"], ctx["head"], "--",
                   ":(glob)app/*/CLAUDE.md", ":(glob)app/*/NOTES.md")
    return [f"{path}: lost lines, but the map does not name it; name it" for path in out.decode().split("\0")
            if path and path not in ctx["named"] and removed(repo, ctx["base"], ctx["head"], path)]


def check_map(repo: Repo, map_rel: str, raw: bytes, base: str | None, head: str) -> list[str]:
    """Every problem of one map, checked from `base` (the map's own base when None) to `head`."""
    recorded, entries, moves, named = load_map(raw)
    need(repo, recorded)
    base = base or recorded
    if not repo.is_ancestor(recorded, base) or not repo.is_ancestor(base, head):
        raise Fail(f"the map's base {recorded[:12]} must be an ancestor of the check base {base[:12]}, it of HEAD")
    ctx = {"map": map_rel, "recorded": recorded, "base": base, "head": head, "named": named}
    problems = path_problems(repo, ctx, entries, moves) + unnamed_problems(repo, ctx)
    return problems or removed_problems(repo, ctx, entries, moves) + citation_problems(repo, ctx, entries, moves)


def deepen(repo: Repo) -> None:
    """Fetch origin/main's whole history into a shallow checkout (Ci fetches 200 commits, D-5676), from the
    "Fetch main" step's token URL in Ci, else from the `origin` remote."""
    if repo.git("rev-parse", "--is-shallow-repository").strip() != b"true":
        return
    token, name, source = os.environ.get("GH_TOKEN"), os.environ.get("GITHUB_REPOSITORY"), "origin"
    if token and name:
        scheme, _, host = os.environ.get("GITHUB_SERVER_URL", "https://github.com").partition("://")
        source = f"{scheme}://x-access-token:{token}@{host}/{name}"
        SECRETS[:] = [source, token]
    repo.git("fetch", "--no-tags", "--unshallow", source, "main:refs/remotes/origin/main")


def need(repo: Repo, ref: str) -> str:
    """`ref`'s commit, after deepening a shallow checkout when it is not in the history; else Fail."""
    found = repo.commit(ref) or deepen(repo) or repo.commit(ref)
    if not found:
        raise Fail(f"{ref[:12]} is not in the history, even unshallowed")
    return found


def ci_base(repo: Repo, head: str) -> str:
    """HEAD^1 on main itself (the nightly's run), else `git merge-base origin/main HEAD` (goal (4))."""
    if need(repo, "origin/main") == head:
        return need(repo, "HEAD^1")
    found = repo.git("merge-base", "origin/main", head, codes=(0, 1)).decode().strip()
    return found or deepen(repo) or repo.git("merge-base", "origin/main", head).decode().strip()


def run_ci(repo: Repo) -> list[str]:
    """Check each map base..HEAD adds or changes; a renamed map counts as added (D-7190 b)."""
    base = ci_base(repo, head := repo.commit("HEAD") or "")
    out = repo.git("diff", "--no-renames", "--name-only", "-z", "--diff-filter=AMT", base, head, "--",
                   f":(icase){MAPS_DIR}")
    maps = [m for m in out.decode().split("\0") if m]
    print("doc compaction: " + (f"checking {', '.join(maps)} from {base}" if maps else "no map changed; skipped"))
    problems = []
    for rel in maps:
        try:
            raw = "\n".join(repo.lines(head, rel) or []).encode()
            problems += [f"{rel}: {p}" for p in check_map(repo, rel, raw, base, head)]
        except Fail as err:
            problems.append(f"{rel}: {err}")
    return problems


def run_map(repo: Repo, map_file: str, base_ref: str | None) -> list[str]:
    path = Path(map_file).resolve()
    rel = path.relative_to(repo.root).as_posix() if path.is_relative_to(repo.root) else path.as_posix()
    base = None if base_ref is None else need(repo, base_ref)
    return check_map(repo, rel, path.read_bytes(), base, repo.commit("HEAD") or "")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--map", help="the map to check")
    mode.add_argument("--ci", action="store_true", help="check every map the change adds or edits")
    parser.add_argument("--base", help="the commit to compare with (default: the map's base)")
    args = parser.parse_args(argv)
    try:
        problems = run_ci(Repo()) if args.ci else run_map(Repo(), args.map, args.base)
    except Fail as err:
        problems = [str(err)]
    summary = f"doc compaction: {len(problems)} problem(s)" if problems else "doc compaction: ok"
    print("\n".join(redact(problem) for problem in [*problems, summary]))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
