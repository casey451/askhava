"""Stage C of two lanes (D-620): keep a task's pull request current by merging main into its branch.

With strict up-to-date branches (ruleset protect-main), one task's merge leaves another task's pull
request behind or conflicted, and it can never merge. The runner merges main into the branch itself:
a normal two-parent merge commit (reviewed head first, main second), never a rebase or a force-push.

The merge's tree is one deterministic function of the reviewed commit and the main commit,
`UpdateMerge.tree`, so the same function both builds the merge and later checks any head that claims
to be "the reviewed work plus main" (`reviewed_plus_main`, D-584):

1. `git merge-tree --write-tree` of the two commits;
2. when both sides changed docs/decisions.md, its text is main's file followed by the branch's own
   new lines (`decisions_after_main`), whatever git's union driver made of it, so main's entries stay
   in main's order and the branch's come after (scripts/check_pr_change.py's append-only rule); a
   branch that did more than append, or appended a number main already has, is a real conflict;
3. when both sides changed kit/plan.lock, or it conflicted, the lock is recomputed from the merged
   tree with scripts/check_plan_lock.py, but only when each side's own lock matched its own tree, so
   a stale lock is never papered over, and never when either side changed check_plan_lock.py itself
   (the runner's copy could compute a different lock); otherwise the lock is a real conflict;
4. a conflicting docs/for-casey-review.md, docs/architecture.md or Cargo.toml is resolved only when
   every conflict in it is a pure insertion on both sides at the same place (git's diff3 view holds
   no base line between them, `insertions_after_main`): both inserted blocks are kept verbatim, main's
   first and the branch's after, as for docs/decisions.md; when main's block opens a section (a
   heading or a TOML table) the branch's must open its own, and a Markdown table row may not meet a
   non-row across the join (D-3269). No side's file may hold a line whose first
   word is a 40-character conflict marker (`marker_shaped`), which could be misread as git's own. A
   resolved Cargo.toml must still parse as TOML (a key both sides added twice does not) and no inserted
   line may assign a dotted key (`dotted_key`), and every locked section of a resolved
   docs/architecture.md (scripts/check_plan_lock.py) must be the branch's or main's (D-891);
5. a conflicting crate `app/<crate>/CLAUDE.md` or `app/<crate>/src/api.rs` (D-3269: nearly every resync
   on November 12 was one of these) is resolved by the same pure-insertion rule, then checked again: a
   crate CLAUDE.md must still pass scripts/check_code_docs.py's crate-doc check (`check_crate_doc`: the
   120-line limit and the six headings in order) from the runner's own checkout; an api.rs only when
   no non-blank line is inserted by both sides (`joinable`'s `distinct`), and an api.rs only when
   every line either side inserted is a one-line `pub use`/`pub mod` re-export (`REEXPORT`), no name
   is exported twice by the inserted lines (`exported`), and `rustfmt` (the edition in the runner's
   Cargo.toml) leaves the merged file unchanged, so `cargo fmt --check` and the build stay green.
   A check that fails, or cannot run (no tool, no rustfmt), is a real conflict. A crate CLAUDE.md both
   sides changed that git merged without a conflict is checked the same way (`_docs_broken`).
Any other conflicting path is a real conflict: nothing is resolved by guesswork. The cycle then hands
the branch to a worker on the same attempt to merge main in itself (a resync, runner/cycle.py, D-891).

`in_order` is the same rule for one branch on its own (D-1029): when a branch's docs/decisions.md is its
merge base's file with new entry lines inserted before the base's last entry (a worker that filed its
reserved, lower numbers in numeric order above a plan change's higher one, T184's PR #187), it builds a
commit on top of the branch whose file is the base's text followed by those entries in the branch's
order (`decisions_appended`). The runner uses it on a retry's prepared branch and on a hand-in before
the push (runner/github_env.py); a file that changed or removed an entry is left alone, so
scripts/check_pr_change.py still fails it.

The commit's author and committer dates are main's commit date, so two runners that build the same
update make the same commit and the second push is a no-op instead of a rejected race.
"""

from __future__ import annotations

import importlib.util
import re
import subprocess
import tempfile
import tomllib
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

from runner import state as st

Runner = Callable[[list[str], "str | None", Path], tuple[int, str, str]]
DECISIONS = "docs/decisions.md"
PLAN_LOCK = "kit/plan.lock"
LOCK_TOOL = "scripts/check_plan_lock.py"
LOCK_TREES = ("docs/", "scripts/", "kit/")  # where locked files live; root files are checked out too
ARCHITECTURE = "docs/architecture.md"
# Shared files where two tasks finishing close together each insert lines at the same place (D-891).
INSERT_ONLY = ("docs/for-casey-review.md", ARCHITECTURE, "Cargo.toml")
CODE_DOCS_TOOL = "scripts/check_code_docs.py"
CRATE_DOC = re.compile(r"app/[a-z0-9_-]+/CLAUDE\.md")  # a crate's CLAUDE.md (docs/code-docs.md section 2, D-3269)
CRATE_API = re.compile(r"app/[a-z0-9_-]+/src/api\.rs")  # a crate's public face (D-481, D-3269)
ARCH_PART = re.compile(r"docs/architecture/[A-Za-z0-9_-]+\.md")  # a part file split out of the index (D-6022)
# A one-line re-export: `pub mod name;`, `pub use a::b::C;`, `pub use a::b::C as D;`, `pub use a::{B, C as D};`
# or `pub use a::*;` (D-3269). Anything else an api.rs side inserted is a real conflict.
REEXPORT = re.compile(r"pub mod \w+;|pub use [\w:]+(?:::\{[\w, :]*\}|::\*)?(?: as \w+)?;")
MARK = 40  # conflict marker size for `git merge-file`; a file with a line shaped like one is never resolved
MARKERS = tuple(c * MARK for c in "<|=>")  # the four marker lines of a `--diff3` conflict (D-891)


def decisions_after_main(base: str, ours: str, theirs: str) -> str | None:
    """docs/decisions.md for a merge of main (`theirs`) into a branch (`ours`) from their merge base:
    main's text, then the lines the branch appended after the base. None when the branch changed more
    than its end, or appended an entry whose D-number main already uses (a real conflict, D-620)."""
    if not ours.startswith(base):
        return None
    added = ours[len(base):]
    if not added.strip():
        return theirs
    if set(st.decision_numbers(added)) & set(st.decision_numbers(theirs)):
        return None
    if not base.endswith("\n") and added.startswith("\n"):
        added = added[1:]
    return theirs + ("" if not theirs or theirs.endswith("\n") else "\n") + added


def entry_lines(text: str) -> list[str]:
    """The entry lines (`- **D-###** ...`) of a docs/decisions.md text, in file order."""
    return [line for line in text.splitlines() if st.DECISION_ENTRY.match(line)]


def decisions_appended(base: str, head: str) -> str | None:
    """docs/decisions.md for a branch whose file is `base` with new entry lines inserted before the base's
    last entry: `base`, then the inserted entries in the branch's order, so the base's entries stay an
    unchanged prefix (scripts/check_pr_change.py's append-only rule, D-1029). None when there is nothing
    to fix (the base's entries already lead) or nothing safe to do: a base line changed or removed, an
    inserted line that is not an entry (a heading would leave its section), or an inserted entry whose
    D-number the base already uses. Blank lines the branch inserted are dropped."""
    if not base or entry_lines(head)[: len(entry_lines(base))] == entry_lines(base):
        return None
    wanted, added = iter(base.splitlines()), []
    want = next(wanted, None)
    for line in head.splitlines():
        if want is not None and line == want:
            want = next(wanted, None)
        elif line.strip():
            added.append(line)
    if want is not None or not added or any(not st.DECISION_ENTRY.match(line) for line in added):
        return None
    if set(st.decision_numbers("\n".join(added))) & set(st.decision_numbers(base)):
        return None
    return base + ("" if base.endswith("\n") else "\n") + "\n".join(added) + "\n"


def opens_section(line: str) -> bool:
    """A Markdown heading or a TOML table header: what the lines after it belong to."""
    return line.startswith(("#", "["))


def table_row(line: str) -> bool:
    """A Markdown table row: its text starts with `|` (review round 1, D-3269)."""
    return line.lstrip().startswith("|")


def joinable(branch: list[str], base: list[str], main: list[str], distinct: bool = False) -> bool:
    """Whether one conflict is two pure insertions that can stand one after the other: no base line
    between the markers, each block ending in a newline, and, when main's block opens a section, the
    branch's block opening its own (else the branch's lines would move into main's new section). Since
    D-3269 also refused: main's block ending in a Markdown table row with the branch's not starting with
    one (the branch's text would be read as part of main's table, or end it), or the branch's block
    starting with a row main's does not end with (the row would no longer follow the table it was written
    after); and, with `distinct`, a non-blank line both blocks hold (the same bullet or re-export twice)."""
    if base or any(b and not b[-1].endswith("\n") for b in (branch, main)):
        return False
    first = next((line for line in branch if line.strip()), "")
    last = next((line for line in reversed(main) if line.strip()), "")
    if table_row(last) != table_row(first) and first and last:
        return False
    if distinct and {line for line in branch if line.strip()} & {line for line in main if line.strip()}:
        return False
    return not any(opens_section(line) for line in main) or opens_section(first)


def insertions_after_main(merged: str, sources: tuple[str, ...] = (), inserted: list[str] | None = None,
                          distinct: bool = False) -> str | None:
    """A `git merge-file -p --diff3 --marker-size=MARK <branch> <base> <main>` result with each conflict
    replaced by main's lines and then the branch's (D-891); None when any of the `sources` (the three
    texts merged) has a line shaped like a conflict marker (`marker_shaped`: it would be read as git's
    own), any conflict is not `joinable` (with `distinct`, D-3269), or the markers do not close. Each line a
    conflict inserted is appended to `inserted` when given."""
    if any(marker_shaped(text) for text in sources):
        return None
    out: list[str] = []
    kept: list[str] = [] if inserted is None else inserted
    part, block = "", {"ours": [], "base": [], "theirs": []}  # type: str, dict[str, list[str]]
    opens = {"<" * MARK: "ours", "|" * MARK: "base", "=" * MARK: "theirs"}
    for line in merged.splitlines(keepends=True):
        mark = line.rstrip("\n").split(" ", 1)[0]
        if mark in opens and (part or mark == "<" * MARK):
            part = opens[mark]
        elif mark == ">" * MARK and part == "theirs":
            if not joinable(block["ours"], block["base"], block["theirs"], distinct):
                return None
            out += block["theirs"] + block["ours"]
            kept += block["theirs"] + block["ours"]
            part, block = "", {"ours": [], "base": [], "theirs": []}
        elif part:
            block[part].append(line)
        else:
            out.append(line)
    return None if part else "".join(out)


def marker_shaped(text: str) -> bool:
    """Whether any line's first word is one of the four conflict markers (`MARKERS`). Such a line (a
    Markdown underline of 40 "="s, say) cannot be told apart from git's own in the merged text, so the
    file is refused and the conflict goes to a resync worker (D-891)."""
    return any(line.split(" ", 1)[0] in MARKERS for line in text.splitlines())


def dotted_key(line: str) -> bool:
    """Whether a TOML line assigns a dotted key (`serde.version = "1"`): a `.` outside quotes before the
    first `=`. Table headers, comments and lines without `=` are not assignments (D-891)."""
    stripped = line.strip()
    if not stripped or stripped.startswith(("#", "[")) or "=" not in stripped:
        return False
    quote = ""
    for char in stripped.split("=", 1)[0]:
        if quote:
            quote = "" if char == quote else quote
        elif char in "\"'":
            quote = char
        elif char == ".":
            return True
    return False


def insert_only(path: str) -> bool:
    """Whether a conflict in `path` may be resolved as insertions on both sides (D-891; a crate's
    CLAUDE.md and api.rs since D-3269, each then checked again by `UpdateMerge._crate_ok`; a
    docs/architecture/ part since D-6022, whose locked sections stay in the index)."""
    if path in INSERT_ONLY or path.endswith("/Cargo.toml") or ARCH_PART.fullmatch(path):
        return True
    return bool(CRATE_DOC.fullmatch(path) or CRATE_API.fullmatch(path))


def exported(line: str) -> list[str]:
    """The names one `REEXPORT` line brings into scope: a module's name, an alias, each braced item's last
    segment or alias, or a path's last segment; none for a glob (D-3269)."""
    body = line.strip().removesuffix(";")
    if body.startswith("pub mod "):
        return [body.removeprefix("pub mod ").strip()]
    path = body.removeprefix("pub use ").strip()
    if path.endswith("*"):
        return []
    if "{" in path and not path.endswith("}"):
        return [path.rsplit(" as ", 1)[1].strip()]
    items = path[path.index("{") + 1:-1].split(",") if "{" in path else [path]
    names = [item.rsplit(" as ", 1)[1] if " as " in item else item.rsplit("::", 1)[-1] for item in items if item.strip()]
    module = path.split("::{", 1)[0].rsplit("::", 1)[-1]  # `a::{self, B}` brings in `a` itself
    return [module if n.strip() == "self" else n.strip() for n in names]


def reexports_only(inserted: list[str]) -> bool:
    """Whether every inserted line is a one-line re-export and no name is exported by two of them (D-3269):
    `pub use a::X;` from one side and `pub use b::X;` from the other merge cleanly as text but do not compile."""
    if not inserted or not all(REEXPORT.fullmatch(line.strip()) for line in inserted):
        return False
    names = [name for line in inserted for name in exported(line)]
    return len(names) == len(set(names))


def toml_ok(path: str, text: str, inserted: list[str]) -> bool:
    """A resolved Cargo.toml must still parse (tomllib refuses a key defined twice) and no `inserted`
    line may assign a dotted key: `serde.version` from one side and `serde.features` from the other
    parse into one dependency neither side wrote (D-891). Other files pass."""
    if not path.endswith("Cargo.toml"):
        return True
    if any(dotted_key(line) for line in inserted):
        return False
    try:
        tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return False
    return True


class UpdateMerge:
    """The update merge over git plumbing (no working tree is touched); `run` is the Env's command runner."""

    def __init__(self, run: Runner, root: Path, identity: Callable[[], dict[str, str]]) -> None:
        self._run, self.root, self.identity = run, root, identity
        self._modules: dict[str, ModuleType] = {}

    def _git(self, *args: str, stdin: str | None = None, env: dict[str, str] | None = None) -> tuple[int, str, str]:
        prefix = ["env", *[f"{k}={v}" for k, v in env.items()]] if env else []
        return self._run([*prefix, "git", *args], stdin, self.root)

    def _ok(self, *args: str, stdin: str | None = None, env: dict[str, str] | None = None) -> str:
        code, out, err = self._git(*args, stdin=stdin, env=env)
        if code != 0:
            raise RuntimeError(f"git {' '.join(args[:3])} failed: {err.strip()[:200]}")
        return out.strip()

    def _blob(self, commit: str, path: str) -> str:
        code, out, _ = self._git("rev-parse", "--verify", "--quiet", f"{commit}:{path}")
        return out.strip() if code == 0 else ""

    def _text(self, commit: str, path: str) -> str:
        code, out, _ = self._git("show", f"{commit}:{path}")
        return out if code == 0 else ""

    def merge_base(self, first: str, second: str) -> str:
        return self._ok("merge-base", first, second)

    def tree(self, reviewed: str, main: str) -> tuple[str | None, list[str]]:
        """(the update merge's tree, []) or (None, the conflicting paths); RuntimeError when git fails."""
        base = self.merge_base(reviewed, main)
        code, out, err = self._git("merge-tree", "--write-tree", "--name-only", "--no-messages", reviewed, main)
        if code not in (0, 1):
            raise RuntimeError(f"git merge-tree failed: {err.strip()[:200]}")
        lines = out.splitlines()
        merged, conflicts = lines[0].strip(), set(lines[1:]) if code == 1 else set()
        both = {p for p in (DECISIONS, PLAN_LOCK) if self._changed(base, reviewed, p) and self._changed(base, main, p)}
        writes: dict[str, str] = {}
        if DECISIONS in both:
            text = decisions_after_main(self._text(base, DECISIONS), self._text(reviewed, DECISIONS), self._text(main, DECISIONS))
            if text is None:
                conflicts.add(DECISIONS)
            else:
                conflicts.discard(DECISIONS)
                writes[DECISIONS] = text
        for path in sorted(p for p in conflicts if insert_only(p)):
            text = self._insertions((base, reviewed, main), path)
            if text is not None:
                conflicts.discard(path)
                writes[path] = text
        if conflicts - {PLAN_LOCK}:
            return None, sorted(conflicts)
        merged = self._replace(merged, writes)
        broken = self._docs_broken(base, (reviewed, main), merged)
        if broken:
            return None, broken  # a crate CLAUDE.md both sides grew is over its limit once merged (D-3269)
        if PLAN_LOCK in conflicts or PLAN_LOCK in both:
            if self._changed(base, reviewed, LOCK_TOOL) or self._changed(base, main, LOCK_TOOL):
                return None, [PLAN_LOCK]  # the lock tool itself changed: the runner's copy cannot speak for the merge
            lock = self._relock(merged, reviewed, main)
            if lock is None and PLAN_LOCK in conflicts:
                return None, [PLAN_LOCK]
            merged = self._replace(merged, {PLAN_LOCK: lock} if lock is not None else {})
        return merged, []

    def _insertions(self, commits: tuple[str, str, str], path: str) -> str | None:
        """`path` merged with both sides' insertions kept, main's first (D-891); None when its conflicts
        are not all pure insertions, a side lacks the file, any side has a line shaped like a conflict
        marker, a Cargo.toml no longer parses or an inserted line assigns a dotted key, or a locked
        section of docs/architecture.md would be neither side's (a resolution never writes locked text)."""
        base, reviewed, main = commits
        texts = [self._file(reviewed, path), self._file(base, path), self._file(main, path)]
        if any(t is None for t in texts):
            return None
        with tempfile.TemporaryDirectory() as tmp:
            names = [str(Path(tmp) / n) for n in ("branch", "base", "main")]
            for name, text in zip(names, texts):
                Path(name).write_text(str(text), encoding="utf-8")
            code, out, _ = self._run(["git", "merge-file", "-p", "--diff3", f"--marker-size={MARK}", *names], None, self.root)
        inserted: list[str] = []
        crate = bool(CRATE_DOC.fullmatch(path) or CRATE_API.fullmatch(path))  # no line added twice there (D-3269)
        text = insertions_after_main(out, tuple(str(t) for t in texts), inserted, crate) if 0 <= code < 128 else None
        if text is None or not toml_ok(path, text, inserted) or not self._crate_ok(path, text, inserted):
            return None
        if path == ARCHITECTURE and not self._sections_kept(text, str(texts[0]), str(texts[2])):
            return None
        return text

    def _docs_broken(self, base: str, sides: tuple[str, str], merged: str) -> list[str]:
        """The crate CLAUDE.md files both sides changed whose merged text fails `_doc_problems` (D-3269): git
        merges two additions at different places without a conflict, and two lines under the 120-line limit on
        each side can be over it together, which would fail `Ci` on the update merge. [] when none."""
        changed = [set(self._ok("diff", "--name-only", base, side).splitlines()) for side in sides]
        docs = sorted(p for p in changed[0] & changed[1] if CRATE_DOC.fullmatch(p))
        return [p for p in docs if self._file(merged, p) is not None and self._doc_problems(p, str(self._file(merged, p)))]

    def _crate_ok(self, path: str, text: str, inserted: list[str]) -> bool:
        """A resolved crate file still passes its checks (D-3269): a crate CLAUDE.md scripts/check_code_docs.py's
        `check_crate_doc` (the line limit and headings); an api.rs only re-export lines (`reexports_only`) and
        rustfmt leaving it as it is. Any other file passes."""
        if CRATE_API.fullmatch(path):
            return reexports_only(inserted) and self._rustfmt_clean(text)
        if CRATE_DOC.fullmatch(path):
            return not self._doc_problems(path, text)
        return True

    def _doc_problems(self, path: str, text: str) -> list[str]:
        """scripts/check_code_docs.py's crate-doc problems for `text` as `path` (the runner's own copy of the
        check, as for the plan lock); a refusal when the check cannot be loaded. The check's "named in
        docs/architecture.md" part is about that file, not this one, so the crate's path stands in for it."""
        tool = self._tool("runner_update_code_docs", CODE_DOCS_TOOL)
        if tool is None:
            return [f"{CODE_DOCS_TOOL} is not in the runner's checkout"]
        crate = path.rsplit("/", 1)[0]
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / crate).mkdir(parents=True)
            (Path(tmp) / path).write_text(text, encoding="utf-8")
            return list(tool.check_crate_doc(Path(tmp), Path(tmp) / crate, crate))

    def _rustfmt_clean(self, text: str) -> bool:
        """Whether rustfmt, in the edition of the runner's Cargo.toml, leaves `text` unchanged: two sides' `pub use`
        lines kept main's first may be out of rustfmt's order, which `cargo fmt --check` would fail (D-3269).
        False when rustfmt cannot run."""
        try:
            code, out, _ = self._run(["rustfmt", "--edition", self._edition(), "--emit", "stdout"], text, self.root)
        except (OSError, subprocess.SubprocessError):
            return False
        return code == 0 and out == text

    def _edition(self) -> str:
        """The workspace's Rust edition from the runner's Cargo.toml (`[workspace.package] edition`), "2024"
        when it cannot be read (the edition the workspace is on, docs/architecture.md section 11)."""
        try:
            doc = tomllib.loads((self.root / "Cargo.toml").read_text(encoding="utf-8"))
            return str(doc["workspace"]["package"]["edition"])
        except (OSError, tomllib.TOMLDecodeError, KeyError, TypeError):
            return "2024"

    def _sections_kept(self, merged: str, ours: str, theirs: str) -> bool:
        """Whether each locked section of docs/architecture.md (scripts/check_plan_lock.py) in the merged
        text is the branch's or main's, so the lock one side carries still holds for it (D-891)."""
        tool = self._lock_tool()
        if tool is None:
            return False
        for heading in tool.LOCKED_SECTIONS:
            found = tool.section_text(merged, heading)
            if found not in (tool.section_text(ours, heading), tool.section_text(theirs, heading)):
                return False
        return True

    def _file(self, commit: str, path: str) -> str | None:
        """The file's text in that commit, None when the commit has no such file."""
        code, out, _ = self._git("show", f"{commit}:{path}")
        return out if code == 0 else None

    def _changed(self, base: str, side: str, path: str) -> bool:
        return self._blob(base, path) != self._blob(side, path)

    def _replace(self, tree: str, writes: dict[str, str]) -> str:
        """`tree` with each path's content replaced, built in a private index."""
        if not writes:
            return tree
        with tempfile.TemporaryDirectory() as tmp:
            env = {"GIT_INDEX_FILE": str(Path(tmp) / "index")}
            self._ok("read-tree", tree, env=env)
            for path, text in sorted(writes.items()):
                blob = self._ok("hash-object", "-w", "--stdin", stdin=text)
                self._ok("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}", env=env)
            return self._ok("write-tree", env=env)

    def _relock(self, merged: str, reviewed: str, main: str) -> str | None:
        """The merged tree's kit/plan.lock recomputed, when both sides' own locks matched their trees; else None."""
        tool = self._lock_tool()
        if tool is None or not all(self._lock_matches(tool, side) for side in (reviewed, main)):
            return None
        with tempfile.TemporaryDirectory() as tmp:
            self._checkout(merged, Path(tmp))
            tool.write_lock(Path(tmp))
            return (Path(tmp) / PLAN_LOCK).read_text(encoding="utf-8")

    def _lock_matches(self, tool: ModuleType, commit: str) -> bool:
        with tempfile.TemporaryDirectory() as tmp:
            self._checkout(commit, Path(tmp))
            return not tool.differences(Path(tmp))

    def _checkout(self, tree: str, dest: Path) -> None:
        """Write the files a plan lock can name (root files, docs/, scripts/, kit/) of `tree` under `dest`."""
        with tempfile.TemporaryDirectory() as tmp:
            env = {"GIT_INDEX_FILE": str(Path(tmp) / "index")}
            self._ok("read-tree", tree, env=env)
            names = [n for n in self._ok("ls-files", env=env).splitlines() if "/" not in n or n.startswith(LOCK_TREES)]
            if names:
                self._ok("checkout-index", "-f", f"--prefix={dest}/", "--stdin", stdin="\n".join(names) + "\n", env=env)

    def _lock_tool(self) -> ModuleType | None:
        """scripts/check_plan_lock.py of the runner's own checkout (main), loaded once; None when absent."""
        return self._tool("runner_update_plan_lock", LOCK_TOOL)

    def _tool(self, name: str, rel: str) -> ModuleType | None:
        """A script of the runner's own checkout (main) loaded as a module once; None when absent."""
        if name not in self._modules:
            path = self.root / rel
            spec = importlib.util.spec_from_file_location(name, path)
            if spec is None or spec.loader is None or not path.is_file():
                return None
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            self._modules[name] = module
        return self._modules[name]

    def commit(self, reviewed: str, main: str, branch: str) -> tuple[str | None, list[str]]:
        """(the merge commit of main into the reviewed head, []) or (None, the conflicting paths)."""
        tree, conflicts = self.tree(reviewed, main)
        if tree is None:
            return None, conflicts
        stamp = f"@{self._ok('show', '-s', '--format=%ct', main)} +0000"
        env = {**self.identity(), "GIT_AUTHOR_DATE": stamp, "GIT_COMMITTER_DATE": stamp}
        message = f"Merge main into {branch} (runner update merge, D-620)\n\nReviewed: {reviewed}\nMain: {main}\n"
        return self._ok("commit-tree", tree, "-p", reviewed, "-p", main, "-m", message, env=env), []

    def in_order(self, head: str, main: str, branch: str) -> str | None:
        """A commit on top of `head` whose docs/decisions.md is `decisions_appended` of the file at the
        merge base of `head` and `main`, or None when that leaves nothing to fix or nothing safe to do
        (D-1029). Its dates are `head`'s, so two runners make the same commit. RuntimeError when git fails."""
        base = self.merge_base(head, main)
        before, after = self._file(base, DECISIONS), self._file(head, DECISIONS)
        text = decisions_appended(before, after) if before is not None and after is not None else None
        if text is None:
            return None
        tree = self._replace(self._ok("rev-parse", f"{head}^{{tree}}"), {DECISIONS: text})
        stamp = f"@{self._ok('show', '-s', '--format=%ct', head)} +0000"
        env = {**self.identity(), "GIT_AUTHOR_DATE": stamp, "GIT_COMMITTER_DATE": stamp}
        message = (f"Move {branch}'s new decision entries after main's last entry (runner, D-1029)\n\n"
                   "docs/decisions.md is append-only: the merge base's file first, then the branch's new entries.\n")
        return self._ok("commit-tree", tree, "-p", head, "-m", message, env=env)

    def parents(self, commit: str) -> list[str]:
        return self._ok("rev-list", "--parents", "-n", "1", commit).split()[1:]

    def is_update_merge(self, reviewed: str, head: str) -> tuple[bool, str]:
        """(True, its main commit) when `head` is a merge of exactly the reviewed commit and one other
        commit whose tree is `tree(reviewed, that commit)`; (False, '') otherwise. Whether that other
        commit is on main is the caller's check (GitHubEnv.in_main). RuntimeError when git fails."""
        parents = self.parents(head)
        if len(parents) != 2 or parents[0] != reviewed:
            return False, ""
        tree, _ = self.tree(reviewed, parents[1])
        return tree is not None and tree == self._ok("rev-parse", f"{head}^{{tree}}"), parents[1]
