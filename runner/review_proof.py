"""The review proof `--after` asks of a hand-in before it is pushed (D-3728; D-3475, D-1328, D-3444).

Over the worker's head H, from the subagent transcripts (`find_transcripts`) and git on the checkout:
(a) when the task has a reviewer, a `--reviewer-agent` transcript approved exactly H after its own
`git rev-parse HEAD`; (b) a `--worker-agent` transcript shows Git's `[<branch> <abbrev>]` line for each
commit since main and the hand-off's `branch_start` (or T897's quiet commit evidence; clean main merges exempt; skipped with a log line
when there is no `branch_start`). `check` answers '' or the refusal log, which starts with REVIEW_MISSING
and holds one `(a)` or `(b)` line per failing commit; `rules_in` reads the rules back for `--after`'s
hold (runner/__main__.py). The full rule is D-3728 in docs/decisions.md.

A reviewer's own commit counts only as a doc-only fix after the findings round (D-6021, D-6091): its text tags
each changed path `DOC-ONLY: <path>:<line>` before the commit's line, the commit's first parent is
worker-made, `doc_only` passes, and it is that reviewer's only commit (`doc_fixes`); rule (a) then takes
its later approval of the head and rule (b) takes the commit.
"""

from __future__ import annotations

import json
import os
import posixpath
import re
import shlex
from collections import Counter
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path, PurePosixPath
from typing import Any

from runner import cycle, verify, wip

REVIEW_MISSING = "review_missing"
REVIEWER_MADE = "a --reviewer-agent transcript made it"  # the reason of a refused reviewer's commit (D-7754)
VERDICT = re.compile(r"^REVIEW-VERDICT: (?:APPROVED ([0-9a-f]{40})|FINDINGS)[ \t]*$", re.M)
SUBAGENT_FILE = re.compile(r"agent-[0-9a-z]+\.jsonl")
RULE_LINE = re.compile(r"^\((a|b)\) ", re.M)
PIPED_HEAD = re.compile(r"[ \t]+(?:2>&1[ \t]+)?\|[ \t]+head[ \t]+-1[ \t]*$")
COMMIT_OK = re.compile(r"(?:\(Bash completed with no output\))?|\[[^\]\n]+ [0-9a-f]{7,40}\] [^\n]*")
MIN_ABBREV = 7
MAX_DOC_LINES = 10  # added plus deleted lines a doc-only fix may change (D-6091)
NEVER_DOC = ("docs/architecture.md",)  # compiled in by app/server/tests and read by runner/cycle.py (D-6091)
DOC_MODES = ("100644", "100755")
# The include scan of scripts/check_include_paths.py (D-1867), over git text instead of the disk; the runner
# stays standard-library only, so tests/test_runner_doc_fix.py holds these equal to the script's.
RUST_DIRS = ("app", "tests/integration", "tests/security", "tests/recovery", "tests/fixtures")
INCLUDE_GREP = r"include(_str|_bytes)?!|CARGO_MANIFEST_DIR"
LITERAL = r'"([^"\\]*)"'
INCLUDE = re.compile(r"\b(include_str|include_bytes|include)!\s*\(")
INCLUDE_ARG = re.compile(r"\s*" + LITERAL + r"\s*,?\s*\)")
CONCAT_ENV = re.compile(r"\bconcat!\s*\(\s*env!\s*\(")
MANIFEST_ARG = re.compile(r'\s*"CARGO_MANIFEST_DIR"\s*\)\s*')
CONCAT_REST = re.compile(r"((?:,\s*" + LITERAL + r"\s*)*),?\s*\)")
SKIPPED = re.compile(r"//[^\n]*|/\*.*?\*/|\b(?:b|c)?r(#*)\".*?\"\1|\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\\n]|\\[^']*)'", re.DOTALL)

# Runs `git <args>` on the runner's checkout: its stripped stdout, or None when git exits non-zero.
Git = Callable[..., "str | None"]


@dataclass(frozen=True)
class Proof:
    """What `--after` hands `collect_result` for the check: the `--worker-agent` and `--reviewer-agent`
    transcript paths, the hand-off's `branch_start` and kit/tasks.json `models` (for `known_models`)."""

    workers: list[str] = field(default_factory=list)
    reviewers: list[str] = field(default_factory=list)
    branch_start: str | None = None
    models: dict[str, str] = field(default_factory=dict)


@dataclass(frozen=True)
class Transcript:
    """One transcript as the rules read it: its models, assistant text blocks and tool-result texts, and
    both in transcript order as ("text" or "result", body) pairs."""

    path: str
    models: list[str]
    texts: list[str]
    results: list[str]
    order: list[tuple[str, str]] = field(default_factory=list)
    quiet_calls: list[tuple[int, str]] = field(default_factory=list)


def check(task: dict[str, Any], branch: str, head: str, main: str, proof: Proof, git: Git, log: list[str]) -> str:
    """'' when the head passes rules (a) and (b), else the refusal log (D-3728). `log` gets (b)'s skip line."""
    workers = [read(p) for p in proof.workers if is_subagent(p)]
    worker_paths = {Path(p).resolve() for p in proof.workers}
    reviewers = [read(p) for p in proof.reviewers if is_subagent(p) and Path(p).resolve() not in worker_paths]
    problems: list[tuple[str, str, str]] = []
    fixes = doc_fixes(task, branch, main, reviewers, workers, git) if reviewers else {}
    if cycle.reviewer_model(task):
        problems += approval_problems(task, branch, head, proof, reviewers, git, fixes)
    if proof.branch_start:
        reviewer_paths = {Path(p).resolve() for p in proof.reviewers}
        quiet_workers = [t for t in workers if Path(t.path).resolve() not in reviewer_paths]
        problems += authorship_problems(branch, head, [main, proof.branch_start], workers, git,
                                        set(fixes.values()), quiet_workers, reviewers)
    else:
        line = "review proof (b) skipped: the hand-off has no branch_start (prepare_branch returned {}: a dry run or a git failure)"
        print(f"runner: {line}")
        log.append(line)
    if not problems:
        return ""
    rows = [f"({rule}) {_named(sha, git)}: {why}" for sha, rule, why in problems]
    return f"{REVIEW_MISSING} on {head[:12]} (D-3728): not proven reviewed or worker-made\n" + "\n".join(rows)


def rules_in(log: str) -> set[str]:
    """The rules ('a', 'b') a refusal log from `check` names."""
    return set(RULE_LINE.findall(log)) if log.startswith(REVIEW_MISSING) else set()


def is_subagent(path: str) -> bool:
    """Whether the path is a subagent transcript, `.../subagents/agent-<id>.jsonl` (D-170 layout)."""
    found = Path(path)
    return found.parent.name == "subagents" and bool(SUBAGENT_FILE.fullmatch(found.name))


def read(path: str) -> Transcript:
    """The transcript's models (verify.models_in_transcript), its assistant text blocks in order, and the
    text of each tool result; a line that is not a JSON object is skipped."""
    lines = Path(path).read_text(encoding="utf-8").splitlines()
    texts: list[str] = []
    results: list[str] = []
    order: list[tuple[str, str]] = []
    for record in verify.transcript_records(lines):
        message = record.get("message")
        content = message.get("content") if isinstance(message, dict) else None
        for block in content if isinstance(content, list) else []:
            if not isinstance(block, dict):
                continue
            if block.get("type") == "text" and message.get("role") == "assistant":
                texts.append(str(block.get("text", "")))
                order.append(("text", texts[-1]))
            elif block.get("type") == "tool_result":
                results.append(_result_text(block.get("content")))
                order.append(("result", results[-1]))
    return Transcript(path, verify.models_in_transcript(lines), texts, results, order, _quiet_calls(lines))


def _seconds(value: Any) -> int | None:
    """D-6117: parse offset-aware timestamps at reflog second resolution."""
    try:
        stamp = datetime.fromisoformat(value)
        return int(stamp.timestamp() // 1) if stamp.utcoffset() is not None else None
    except (TypeError, ValueError, OverflowError, OSError):
        return None


def _quiet_calls(lines: list[str]) -> list[tuple[int, str]]:
    """T897: only unique assistant Bash calls with one later successful user result."""
    calls: dict[str, list[tuple[int, str] | None]] = {}
    results: dict[str, list[bool]] = {}
    for record in verify.transcript_records(lines):
        if not isinstance(message := record.get("message"), dict):
            continue
        content = message.get("content")
        for block in content if isinstance(content, list) else []:
            if not isinstance(block, dict):
                continue
            if message.get("role") == "assistant" and block.get("type") == "tool_use":
                ident = block.get("id")
                if not isinstance(ident, str) or not ident:
                    continue
                args = block.get("input")
                cmd = args.get("command") if isinstance(args, dict) else None
                stamp = _seconds(record.get("timestamp"))
                valid = (block.get("name") == "Bash" and isinstance(cmd, str) and stamp is not None
                         and ident not in results)
                calls.setdefault(ident, []).append((stamp, cmd) if valid else None)
            elif message.get("role") == "user" and block.get("type") == "tool_result":
                ident = block.get("tool_use_id")
                if isinstance(ident, str):
                    results.setdefault(ident, []).append(_result_proves(calls.get(ident, [None])[-1], block))
    return [values[0] for ident, values in calls.items()
            if len(values) == 1 and values[0] is not None and results.get(ident) == [True]]


def _result_proves(call: tuple[int, str] | None, block: dict[str, Any]) -> bool:
    """T897: a non-error result for a valid call; a `| head -1` call exits with head's status, so its
    output must also be empty or Git's `[<branch> <sha>] ` success line, never a failure message."""
    if call is None or block.get("is_error", False) is not False:
        return False
    text = _result_text(block.get("content")).strip()
    return not PIPED_HEAD.search(call[1]) or bool(COMMIT_OK.fullmatch(text))


def _cd_prefix(command: str, top: Callable[[], str | None]) -> str:
    """T897: drop one leading `cd <absolute path> && ` only when the path is the checkout's top level,
    so a commit made in another repository proves nothing; `top` is asked only when a prefix is found."""
    found = re.match(r"cd[ \t]+(/[\w./-]*)[ \t]+&&[ \t]+", command)
    if not found:
        return command
    root = top()
    same = root is not None and os.path.realpath(found.group(1)) == os.path.realpath(root.strip())
    return command[found.end():] if same else ""


def _commit_subject(command: str, top: Callable[[], str | None]) -> str | None:
    """T897: narrow literal commit invocation in the checkout `top`, not echoed/logged text or dry runs."""
    command = PIPED_HEAD.sub("", _cd_prefix(command, top))
    if any(token in command for token in ("$", "`", "\n", ";", "&", "|", "<", ">", "\\", "*", "?", "[", "~", "{", "}")):
        return None
    try:
        words = shlex.split(command)
    except ValueError:
        return None
    if words[:2] != ["git", "commit"]:
        return None
    args = words[2:]
    messages = []
    while args:
        arg = args.pop(0)
        if arg in ("-m", "--message") or re.fullmatch(r"-[aq]+m", arg):
            if not args:
                return None
            messages.append(args.pop(0))
        elif arg.startswith("--message="):
            messages.append(arg.removeprefix("--message="))
        elif arg not in ("--amend", "--quiet", "--all") and not re.fullmatch(r"-[aq]+", arg):
            return None
    return messages[0].splitlines()[0] if messages and messages[0].strip() else None


def _reflog_commits(git: Git) -> list[tuple[str, int, str]]:
    """T897: HEAD reflog commit entries, oldest first (including same-second ties)."""
    rows = []
    log = git("reflog", "--date=iso-strict", "--format=%H%x09%gd%x09%gs") or ""
    for line in reversed(log.splitlines()):
        parts = line.split("\t", 2)
        if len(parts) != 3:
            return []
        sha, selector, message = parts
        if not message.startswith(("commit: ", "commit (amend): ", "commit (initial): ", "commit (merge): ")):
            continue
        stamp = re.search(r"@\{(.*)\}$", selector)
        second = _seconds(stamp.group(1)) if stamp else None
        if second is None:
            return []
        rows.append((sha, second, message))
    return rows


def _quiet_proven(head: str, start: str, workers: list[Transcript], git: Git) -> set[str]:
    """T897: require a unique subject, exact reflog commit and earliest commit after call."""
    known: list[str | None] = []

    def top() -> str | None:
        if not known:
            known.append(git("rev-parse", "--show-toplevel"))
        return known[0]

    calls = [(second, _commit_subject(cmd, top)) for t in workers for second, cmd in t.quiet_calls]
    if not any(message is not None for _, message in calls):
        return set()
    entries = _reflog_commits(git)
    if not entries:
        return set()
    history = git("log", "--format=%H%x09%s", head, f"^{start}")
    if history is None:
        return set()
    subjects = {}
    for row in history.splitlines():
        sha, sep, subject = row.partition("\t")
        if not sep:
            return set()
        subjects[sha] = subject
    counts = Counter(subjects.values())
    occurrences = Counter(sha for sha, _, _ in entries)
    proven = set()
    for second, message in calls:
        if message is None or counts[message] != 1:
            continue
        first = next((row for row in entries if row[1] >= second), None)
        if first is None:
            continue
        sha, stamp, action = first
        if (occurrences[sha] == 1 and subjects.get(sha) == message and stamp - second <= 300
                and action in (f"commit: {message}", f"commit (amend): {message}")):
            proven.add(sha)
    return proven


def _result_text(content: Any) -> str:
    if isinstance(content, list):
        return "\n".join(str(part.get("text", "")) for part in content if isinstance(part, dict))
    return str(content or "")


def last_verdict(transcript: Transcript) -> str | None:
    """The last verdict line of the assistant's own text: the approved SHA, 'FINDINGS', or None for none."""
    found = [m.group(1) or "FINDINGS" for text in transcript.texts for m in VERDICT.finditer(text)]
    return found[-1] if found else None


def _commit_line(branch: str) -> re.Pattern[str]:
    return re.compile(r"\[" + re.escape(branch) + r"(?: \(root-commit\))? ([0-9a-f]{%d,40})\]" % MIN_ABBREV)


def commit_abbrevs(branch: str, transcript: Transcript) -> list[str]:
    """The abbreviated SHAs of Git's commit summary lines `[<branch> <abbrev>]` in the tool results."""
    return [m.group(1) for text in transcript.results for m in _commit_line(branch).finditer(text)]


def approval_problems(task: dict[str, Any], branch: str, head: str, proof: Proof, reviewers: list[Transcript],
                      git: Git, fixes: dict[str, str] | None = None) -> list[tuple[str, str, str]]:
    """Rule (a): [] when an eligible reviewer approved exactly `head`, else one problem per commit since
    the last approval an eligible reviewer gave (the head alone when there is none). A reviewer in `fixes`
    (`doc_fixes`) is eligible, its approval counting only with a `head` result after its commit's line."""
    want, known = str(cycle.reviewer_model(task)), cycle.known_models(task, proof.models)
    fixes = fixes or {}
    eligible = [t for t in reviewers if (t.path in fixes or not commit_abbrevs(branch, t))
                and not verify.check_model(t.models, want, known)]
    if any(last_verdict(t) == head and _read_head(t, branch, head, t.path in fixes) for t in eligible):
        return []
    approved = [v for v in (last_verdict(t) for t in eligible) if v and v != "FINDINGS"]
    since = git("rev-list", head, *[f"^{sha}" for sha in approved[-1:]]) if approved else None
    commits = since.split() if since else [head]
    why = (f"no --reviewer-agent transcript on {want} ends in `REVIEW-VERDICT: APPROVED {head}` "
           "with its own `git rev-parse HEAD` result")
    return [(sha, "a", why) for sha in commits]


def _read_head(transcript: Transcript, branch: str, head: str, fixer: bool) -> bool:
    """Whether a tool result holds `head`; for a doc fixer, one after its commit's line."""
    if not fixer:
        return any(head in r for r in transcript.results)
    start = _commit_at(transcript, branch)
    return start is not None and any(k == "result" and head in body for k, body in transcript.order[start + 1:])


def _commit_at(transcript: Transcript, branch: str) -> int | None:
    found = [i for i, (k, body) in enumerate(transcript.order) if k == "result" and _commit_line(branch).search(body)]
    return found[0] if found else None


def authorship_problems(branch: str, head: str, excluded: list[str], workers: list[Transcript],
                        git: Git, doc_fixed: set[str] | None = None,
                        quiet_workers: list[Transcript] | None = None,
                        reviewers: list[Transcript] | None = None) -> list[tuple[str, str, str]]:
    """Rule (b): one problem per commit since the branch start and main that no worker transcript shows
    being made; a clean merge of main passes without one, and so does a `doc_fixes` commit in `doc_fixed`.
    The problem of a commit a `reviewers` transcript shows opens with REVIEWER_MADE (D-7754): only the words
    differ, it is refused all the same."""
    listed = git("rev-list", "--parents", head, *[f"^{sha}" for sha in excluded if sha])
    if listed is None:
        return [(head, "b", "git could not list the commits since the branch start")]
    abbrevs = [a for t in workers for a in commit_abbrevs(branch, t)]
    by_reviewer = [a for t in reviewers or [] for a in commit_abbrevs(branch, t)]
    quiet = _quiet_proven(head, excluded[-1], workers if quiet_workers is None else quiet_workers, git)
    problems: list[tuple[str, str, str]] = []
    for row in listed.splitlines():
        sha, *parents = row.split()
        if (len(parents) >= 2 and clean_merge(sha, parents, excluded[0], git)) or sha in (doc_fixed or set()):
            continue
        if len(parents) < 2 and sha in quiet:
            continue
        if any(sha.startswith(a) and unique(a, git) for a in abbrevs):
            continue
        made = any(sha.startswith(a) and unique(a, git) for a in by_reviewer)
        why = (f"{REVIEWER_MADE}, and it does not count as a tagged doc-only fix" if made
               else f"no --worker-agent transcript holds Git's `[{branch} <abbrev>]` line for it")
        problems.append((sha, "b", why))
    return problems


def clean_merge(sha: str, parents: list[str], main: str, git: Git) -> bool:
    """Whether the commit merges a commit on main cleanly and unedited: two parents, the second an
    ancestor of main, and its tree that of `git merge-tree --write-tree` of the parents."""
    if len(parents) != 2 or not main or git("merge-base", "--is-ancestor", parents[1], main) is None:
        return False
    merged = git("merge-tree", "--write-tree", parents[0], parents[1])
    return bool(merged) and merged.splitlines()[0] == git("rev-parse", f"{sha}^{{tree}}")


def unique(abbrev: str, git: Git) -> bool:
    """Whether the abbreviation names exactly one object (`git rev-parse --disambiguate`)."""
    found = git("rev-parse", f"--disambiguate={abbrev}")
    return found is not None and len(found.split()) == 1


def _named(sha: str, git: Git) -> str:
    return f"{sha[:12]} {git('log', '-1', '--format=%s', sha) or ''}".rstrip()


def doc_fixes(task: dict[str, Any], branch: str, main: str, reviewers: list[Transcript], workers: list[Transcript],
              git: Git) -> dict[str, str]:
    """{reviewer transcript path: commit SHA} for each reviewer whose only commit line names a doc-only fix
    (D-6021, D-6091): its first parent is a commit a worker transcript shows, its text tags each changed
    path `DOC-ONLY: <path>:<line>` before that line, and `doc_only` passes."""
    made = [a for t in workers for a in commit_abbrevs(branch, t)]
    found: dict[str, str] = {}
    for transcript in reviewers:
        abbrevs = commit_abbrevs(branch, transcript)
        if len(abbrevs) != 1 or not unique(abbrevs[0], git):
            continue
        sha = git("rev-parse", "--verify", "--quiet", f"{abbrevs[0]}^{{commit}}")
        parent = git("rev-parse", "--verify", "--quiet", f"{sha}^1") if sha else None
        if not sha or not parent or not any(parent.startswith(a) and unique(a, git) for a in made):
            continue
        if _tagged(transcript, branch, parent, sha, git) and not doc_only(sha, task, git, main):
            found[transcript.path] = sha
    return found


def _tagged(transcript: Transcript, branch: str, parent: str, sha: str, git: Git) -> bool:
    """Whether the assistant text before the commit's line tags every path the commit changes `DOC-ONLY:`."""
    names = git("diff", "--name-only", "-z", "--no-renames", parent, sha)
    at = _commit_at(transcript, branch)
    if not names or at is None:
        return False
    before = "\n".join(body for kind, body in transcript.order[:at] if kind == "text")
    tag = r"DOC-ONLY: `?{}:[0-9]+"
    return all(re.search(tag.format(re.escape(p)), before) for p in names.split("\0") if p)


def doc_only(sha: str, task: dict[str, Any], git: Git, main: str) -> str:
    """'' when the commit is a doc-only fix (D-6091), else why not: exactly one parent; in-place text edits of
    existing `.md` files, at most MAX_DOC_LINES lines; and, by main's and by the parent's lists and Rust
    files, every path owned or a shared doc, never locked, protected, a test, NEVER_DOC or compiled in."""
    parents = (git("rev-list", "--parents", "-n", "1", sha) or "").split()[1:]
    if len(parents) != 1:
        return f"{sha[:12]} does not have exactly one parent"
    paths, why = _md_edits(parents[0], sha, git)
    for rev in (main, parents[0]):
        why = why or _rev_refuses(rev, paths, task, git)
    return why


def _md_edits(parent: str, sha: str, git: Git) -> tuple[list[str], str]:
    """The changed paths, and '' when each is a same-mode text edit of an existing `.md` within the line limit."""
    raw = git("diff-tree", "-r", "-z", "--no-renames", "--raw", parent, sha)
    numstat = git("diff", "--numstat", "-z", "--no-renames", parent, sha)
    if not raw or numstat is None:
        return [], "git could not list the commit's changes"
    fields = raw.split("\0")
    paths: list[str] = []
    for meta, path in zip(fields[0::2], fields[1::2]):
        old, new, _, _, status = (meta.lstrip(":").split() + ["", "", "", "", ""])[:5]
        if status != "M" or old != new or new not in DOC_MODES or not path.endswith(".md"):
            return [], f"{path}: not a same-mode edit of an existing .md file"
        paths.append(path)
    rows = [r.split("\t", 2) for r in numstat.split("\0") if r.count("\t") >= 2]
    if wip.binary_paths(numstat) or any(not (a.isdigit() and d.isdigit()) for a, d, *_ in rows):
        return [], "the commit changes a binary"
    if sum(int(a) + int(d) for a, d, *_ in rows) > MAX_DOC_LINES:
        return [], f"the commit changes more than {MAX_DOC_LINES} lines"
    return paths, ""


def _rev_refuses(rev: str, paths: list[str], task: dict[str, Any], git: Git) -> str:
    """Why `rev`'s kit/tasks.json, plan-lock list or Rust files refuse a path; '' when none does."""
    try:
        plan = json.loads(git("show", f"{rev}:kit/tasks.json") or "")
        owns = next(t["owns"] for t in plan["tasks"] if t["id"] == task.get("id"))
        shared, protected = tuple(plan["shared_paths"]), plan["protected_paths"]
        locked = wip.locked_patterns(git("show", f"{rev}:scripts/check_plan_lock.py") or "")
    except (ValueError, KeyError, TypeError, StopIteration, SyntaxError):
        return f"{rev[:12]}: kit/tasks.json or scripts/check_plan_lock.py cannot be read"
    compiled = compiled_in(rev, git)
    if compiled is None:
        return f"{rev[:12]}: the compiled-in paths cannot be resolved"
    for path in paths:
        doc = (verify._under(path, shared) and path.startswith(("docs/", "app/"))) or verify._shared_notes(path, shared)
        if not (verify._under(path, owns) or doc) or path in NEVER_DOC or _is_test(path):
            return f"{path}: not an owned or shared doc path"
        if wip.blocked_paths([path], protected, locked):
            return f"{path}: protected or locked"
        if path in compiled:
            return f"{path}: compiled into the Rust code"
    return ""


def _is_test(path: str) -> bool:
    """Whether the path lies in a `tests/` folder (the top one, a crate's or a `src/tests/` one)."""
    return path.startswith("tests/") or "/tests/" in path


def compiled_in(rev: str, git: Git) -> list[str] | None:
    """Every path `rev`'s Rust files under RUST_DIRS compile in, as find_paths in scripts/check_include_paths.py
    resolves it (D-1867), repository-relative ('.' for the root); None when git fails, finds no file (main
    always has one) or a path cannot be resolved."""
    listed = git("grep", "-lE", INCLUDE_GREP, rev, "--", *RUST_DIRS)
    tree = git("ls-tree", "-r", "--name-only", rev, "--", *RUST_DIRS)
    if not listed or tree is None:
        return None
    crates = {posixpath.dirname(p) for p in tree.splitlines() if PurePosixPath(p).name == "Cargo.toml"}
    found: list[str | None] = []
    for row in listed.splitlines():
        source = row.removeprefix(f"{rev}:")
        text = git("show", f"{rev}:{source}") if source.endswith(".rs") else ""
        if text is None:
            return None
        found += _include_paths(text, source, crates)
    return None if None in found else [p for p in found if p is not None]


def _include_paths(text: str, source: str, crates: set[str]) -> list[str | None]:
    code = SKIPPED.sub(lambda m: re.sub(r"[^\n]", " ", m.group(0)), text)
    base = posixpath.dirname(source)
    found: list[str | None] = []
    for match in INCLUDE.finditer(code):
        arg = INCLUDE_ARG.match(text, match.end())
        found.append(posixpath.normpath(posixpath.join(base, arg.group(1))) if arg else None)
    for match in CONCAT_ENV.finditer(code):
        manifest = MANIFEST_ARG.match(text, match.end())
        rest = CONCAT_REST.match(text, manifest.end()) if manifest else None
        if manifest:
            crate = next((d for d in _parents(source) if d in crates), ".")
            found.append(posixpath.normpath(crate + "".join(re.findall(LITERAL, rest.group(1)))) if rest else None)
    return found


def _parents(source: str) -> list[str]:
    return [p.as_posix() for p in PurePosixPath(source).parents if p.as_posix() != "."]
