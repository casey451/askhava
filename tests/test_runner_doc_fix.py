"""A reviewer's doc-only fix after the findings round (runner/review_proof.py `doc_fixes`, `doc_only`; D-6021,
D-6091): accepted only for a tagged in-place edit of owned or shared `.md` files, read against main's and the
parent's lists and Rust files; anything else stays refused as review_missing. Real git in tmp_path, fake data.
"""

from __future__ import annotations

import importlib.util
import json
import os
import subprocess
from pathlib import Path
from typing import Any

import pytest

from runner import review_proof as rp
from test_runner_live import MODELS, TASK, git, ident
from test_runner_review_proof import approve, commit, gitter

ROOT = Path(__file__).resolve().parent.parent
SENTENCE = ("Tag a finding `DOC-ONLY: <file>:<line>` with its exact replacement text only when it changes nothing but "
            "prose in a `.md` file; when every remaining finding is so tagged, make exactly those edits, commit with plain "
            "`git commit` in its own Bash call, re-run `python3 scripts/check_code_docs.py` and "
            "`python3 scripts/pii_scan.py --root .`, both of which must exit 0 and print no problem, run `git rev-parse HEAD` and end with "
            "`REVIEW-VERDICT: APPROVED <new head>`.")
BRANCH = TASK["branch"]
PLAN = {"protected_paths": ["docs/k10/guard/"], "shared_paths": ["docs/architecture.md", "app/intake/CLAUDE.md"],
        "tasks": [{"id": "K10", "owns": ["docs/k10/", "tests/k10/", "app/intake/src/tests/"]}]}
LIB = ('//! Fake crate.\nconst A: &str = include_str!("../../../docs/k10/inc.md");\n'
       '#[doc = include_str!("../../../docs/k10/doc.md")]\npub struct B;\n'
       'const C: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/k10/env.md");\n'
       'const R: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");\n'
       'const S: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app");\n')
DOCS = ("a.md", "inc.md", "doc.md", "env.md", "locked.md", "guard/p.md", "b.md")
FILES = {"kit/tasks.json": json.dumps(PLAN), "app/intake/Cargo.toml": "[package]\n", "app/intake/src/lib.rs": LIB,
         "scripts/check_plan_lock.py": 'LOCKED_FILES = ("docs/k10/locked.md",)\nLOCKED_GLOBS = ("docs/spec/*.md",)\n',
         "docs/architecture.md": "arch\n", "app/intake/CLAUDE.md": "guide\n", "app/intake/NOTES.md": "notes\n",
         "docs/other/x.md": "x\n", "tests/k10/n.md": "t\n", "app/intake/src/tests/n.md": "t\n",
         **{f"docs/k10/{name}": "".join(f"line {i}\n" for i in range(20)) for name in DOCS}, "docs/k10/x.rs": "/// old\n"}


def run(root: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=True).stdout


def rtx(home: Path, agent: str, events: list[tuple[str, str]], model: str = MODELS["opus"]) -> str:
    """A subagent transcript with assistant texts and tool results in the given order."""
    path = home / "proj" / "sess" / "subagents" / f"agent-{agent}.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    rows = [{"type": "user", "message": {"role": "user", "content": "review"}}]
    for kind, body in events:
        block = {"type": "text", "text": body} if kind == "text" else {"type": "tool_result", "content": body}
        rows.append({"type": "assistant" if kind == "text" else "user",
                     "message": {"role": "assistant" if kind == "text" else "user", "model": model, "content": [block]}})
    path.write_text("".join(json.dumps(r) + "\n" for r in rows))
    return str(path)


@pytest.fixture()
def w(tmp_path: Path) -> dict[str, Any]:
    """Main with the lists and a crate compiling three docs in, the task branch and a worker's commit c1."""
    root = tmp_path / "w"
    git(tmp_path, "init", "-q", "-b", "main", str(root))
    ident(root)
    for path, text in FILES.items():
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    os.symlink("a.md", root / "docs/k10/link.md")
    run(root, "add", "-A")
    run(root, "commit", "-qm", "main")
    git(root, "checkout", "-q", "-b", BRANCH)
    c1, out1 = commit(root, "docs/k10/other.md", "work\n", "first work")
    worker = rtx(tmp_path / "home", "w1", [("result", out1), ("text", "done")], MODELS["sonnet"])
    return {"root": root, "main": git(root, "rev-parse", "main"), "c1": c1, "home": tmp_path / "home", "w1": worker}


def edit(root: Path, path: str, lines: int = 3) -> None:
    text = (root / path).read_text().splitlines(keepends=True)
    (root / path).write_text("".join(f"fixed {i}\n" for i in range(lines)) + "".join(text[lines:]))


def fix(w: dict[str, Any], paths: tuple[str, ...], approve_head: bool = True, tag: Any = True) -> tuple[str, str]:
    """The reviewer tags each path, commits the change made in the tree and approves the new head."""
    run(w["root"], "add", "-A")
    out = run(w["root"], "commit", "-m", "doc fix")
    head = git(w["root"], "rev-parse", "HEAD")
    tags = "\n".join(f"DOC-ONLY: {p}:1 replace with `fixed`" for p in paths) if tag else "a finding"
    events = [("result", w["c1"]), ("text", f"{tags}\nREVIEW-VERDICT: FINDINGS"), ("result", out)]
    events = [events[0], events[2], events[1]] if tag == "after" else events
    events += [("result", head), ("text", approve(head))] if approve_head else [("text", approve(w["c1"]))]
    return head, rtx(w["home"], f"r{len(list(w['home'].rglob('agent-r*')))}", events)


def verdict(w: dict[str, Any], head: str, reviewers: list[str], git_fn: rp.Git | None = None) -> str:
    proof = rp.Proof([w["w1"]], reviewers, w["main"], dict(MODELS))
    return rp.check(TASK, BRANCH, head, w["main"], proof, git_fn or gitter(w["root"]), [])


@pytest.mark.parametrize("path, lines", [("docs/k10/a.md", 3), ("docs/k10/a.md", 5), ("docs/k10/a.md", 10),
                                         ("app/intake/CLAUDE.md", 1), ("app/intake/NOTES.md", 1)])
def test_a_tagged_owned_or_shared_md_fix_approved_over_the_new_head_is_accepted(w: dict[str, Any], path: str,
                                                                                lines: int) -> None:
    if lines == 10:
        (w["root"] / path).write_text((w["root"] / path).read_text() + "".join(f"new {i}\n" for i in range(10)))
    else:
        edit(w["root"], path, lines)
    head, reviewer = fix(w, (path,))
    assert verdict(w, head, [reviewer]) == ""



def test_a_shared_crate_guide_under_a_folder_the_rust_code_resolves_is_accepted(w: dict[str, Any]) -> None:
    assert "app" in (rp.compiled_in(w["main"], gitter(w["root"])) or [])
    edit(w["root"], "app/intake/CLAUDE.md", 1)
    head, reviewer = fix(w, ("app/intake/CLAUDE.md",))
    assert rp.doc_only(head, TASK, gitter(w["root"]), w["main"]) == ""
    assert verdict(w, head, [reviewer]) == ""

PATH_REFUSED = {
    "11 added lines": ("docs/k10/a.md", lambda p: p.write_text(p.read_text() + "x\n" * 11)),
    "6 lines replaced (12 changed)": ("docs/k10/a.md", lambda p: edit(p.parents[2], "docs/k10/a.md", 6)),
    "a Rust /// line": ("docs/k10/x.rs", lambda p: p.write_text("/// fixed\n")),
    "a Rust //! line": ("docs/k10/x.rs", lambda p: p.write_text("//! fixed\n")),
    "a test file": ("tests/k10/n.md", None), "a src/tests file": ("app/intake/src/tests/n.md", None),
    "a locked file": ("docs/k10/locked.md", None), "a protected file": ("docs/k10/guard/p.md", None),
    "a file not owned": ("docs/other/x.md", None), "docs/architecture.md": ("docs/architecture.md", None),
    "include_str!": ("docs/k10/inc.md", None), "#[doc = include_str!]": ("docs/k10/doc.md", None),
    "concat!(env!(CARGO_MANIFEST_DIR))": ("docs/k10/env.md", None),
    "an added .md": ("docs/k10/new.md", lambda p: p.write_text("new\n")),
    "a deleted .md": ("docs/k10/a.md", lambda p: p.unlink()),
    "a renamed .md": ("docs/k10/a.md", lambda p: p.rename(p.with_name("moved.md"))),
    "a mode change": ("docs/k10/a.md", lambda p: p.chmod(0o755)),
    "a symlinked .md": ("docs/k10/link.md", lambda p: (p.unlink(), os.symlink("b.md", p))),
    "a binary .md": ("docs/k10/a.md", lambda p: p.write_bytes(b"\0\1\2")),
}


REASONS = {"lines": "more than 10 lines", "binary": "a binary", "include": "compiled into", "concat": "compiled into",
           "locked": "protected or locked", "protected": "protected or locked", "test": "not an owned or shared doc",
           "not owned": "not an owned or shared doc", "architecture": "not an owned or shared doc"}


@pytest.mark.parametrize("case", sorted(PATH_REFUSED))
def test_a_fix_outside_the_doc_only_limits_is_refused(w: dict[str, Any], case: str) -> None:
    path, change = PATH_REFUSED[case]
    target = w["root"] / path
    change(target) if change else edit(w["root"], path, 1)
    head, reviewer = fix(w, (path,))
    why = next(v for k, v in REASONS.items() if k in case) if any(k in case for k in REASONS) else "same-mode edit"
    assert why in rp.doc_only(head, TASK, gitter(w["root"]), w["main"])
    log = verdict(w, head, [reviewer])
    assert log.startswith(rp.REVIEW_MISSING) and rp.rules_in(log) == {"a", "b"}


def test_a_md_that_the_worker_commit_compiles_in_is_refused(w: dict[str, Any]) -> None:
    c1, out = commit(w["root"], "app/intake/src/more.rs", 'const D: &str = include_str!("../../../docs/k10/a.md");\n', "more")
    w["c1"], w["w1"] = c1, rtx(w["home"], "w2", [("result", out), ("text", "done")], MODELS["sonnet"])
    edit(w["root"], "docs/k10/a.md")
    head, reviewer = fix(w, ("docs/k10/a.md",))
    assert "compiled into" in rp.doc_only(head, TASK, gitter(w["root"]), w["main"])
    assert rp.rules_in(verdict(w, head, [reviewer])) == {"a", "b"}


def test_a_merge_commit_is_refused(w: dict[str, Any]) -> None:
    root = w["root"]
    git(root, "checkout", "-q", "-b", "side", w["c1"])
    edit(root, "docs/k10/a.md", 1)
    run(root, "commit", "-qam", "side")
    git(root, "checkout", "-q", BRANCH)
    run(root, "merge", "-q", "--no-ff", "--no-commit", "side")
    head, reviewer = fix(w, ("docs/k10/a.md",))
    assert "exactly one parent" in rp.doc_only(head, TASK, gitter(root), w["main"])
    assert rp.REVIEW_MISSING in verdict(w, head, [reviewer])


@pytest.mark.parametrize("ref, path", [("main", "kit/tasks.json"), ("c1", "scripts/check_plan_lock.py"), ("", "grep")])
def test_an_unreadable_list_or_include_scan_is_refused(w: dict[str, Any], ref: str, path: str) -> None:
    edit(w["root"], "docs/k10/a.md")
    head, reviewer = fix(w, ("docs/k10/a.md",))
    real, hidden = gitter(w["root"]), f"{w[ref]}:{path}" if ref else path
    def git_fn(*args: str) -> str | None:
        return None if hidden in args else real(*args)
    assert rp.doc_only(head, TASK, git_fn, w["main"]) != ""
    assert rp.REVIEW_MISSING in verdict(w, head, [reviewer], git_fn)


@pytest.mark.parametrize("tag, approve_head, rules", [(False, True, {"a", "b"}), ("after", True, {"a", "b"}),
                                                      (True, False, {"a"})])
def test_an_untagged_late_tagged_or_unapproved_fix_is_refused(w: dict[str, Any], tag: Any, approve_head: bool,
                                                               rules: set[str]) -> None:
    edit(w["root"], "docs/k10/a.md")
    head, reviewer = fix(w, ("docs/k10/a.md",), approve_head, tag)
    assert rp.rules_in(verdict(w, head, [reviewer])) == rules


def test_a_second_doc_only_commit_in_one_round_or_on_a_fix_is_refused(w: dict[str, Any]) -> None:
    edit(w["root"], "docs/k10/a.md")
    first, r0 = fix(w, ("docs/k10/a.md",))
    edit(w["root"], "docs/k10/b.md")
    second, r1 = fix(w, ("docs/k10/b.md",))
    both = rtx(w["home"], "rx", [("text", "DOC-ONLY: docs/k10/a.md:1\nDOC-ONLY: docs/k10/b.md:1"),
                                  ("result", f"[{BRANCH} {first[:9]}] doc fix"), ("result", f"[{BRANCH} {second[:9]}] doc fix"),
                                  ("result", second), ("text", approve(second))])
    assert rp.rules_in(verdict(w, second, [both])) == {"a", "b"}, "two commits by one reviewer"
    log = verdict(w, second, [r0, r1])
    assert rp.rules_in(log) == {"a", "b"} and second[:12] in log and first[:12] not in log, "a fix on a fix"


def test_the_include_scan_matches_scripts_check_include_paths() -> None:
    spec = importlib.util.spec_from_file_location("cip", ROOT / "scripts" / "check_include_paths.py")
    assert spec and spec.loader
    cip = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(cip)
    for name in ("RUST_DIRS", "LITERAL", "INCLUDE", "INCLUDE_ARG", "CONCAT_ENV", "MANIFEST_ARG", "CONCAT_REST", "SKIPPED"):
        assert getattr(rp, name) == getattr(cip, name), name


def test_the_workflow_tells_the_findings_round_reviewer_the_doc_only_rule() -> None:
    text = (ROOT / ".github" / "workflows" / "backup-runner.yml").read_text(encoding="utf-8")
    assert SENTENCE in text
