"""Tests for scripts/check_doc_compaction.py (T499; D-3856, D-3892, D-5676, D-6751, D-6770, D-6772, D-7190, D-7374):
each builds a throwaway git repository with fake content; every failure case fails, every kept-fact case passes."""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "check_doc_compaction.py"
sys.path.insert(0, str(SCRIPT.parent))
import check_doc_compaction as cdc  # noqa: E402

A = ("# Fake guide\n\nA job closes after 4 months (FEE-039, D-3892).\nThe phone never leaves the vault.\n"
     "Plain words about layout here.\n\n- same\n- same\n")
CITES = "See\x0c\u2028 `docs/a.md:1`, `docs/a.md:40-44` (past its end) and `docs/other.md:1`.\n"  # F6: odd line ends
ENV = {k: v for k, v in os.environ.items() if k not in ("GH_TOKEN", "GITHUB_REPOSITORY", "GITHUB_SERVER_URL")}


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", "-c", "user.name=Fake", "-c", "user.email=fake@example.test", *args], cwd=repo,
                          check=True, capture_output=True, text=True).stdout.strip()


def commit(repo: Path, files: dict[str, str | bytes | None]) -> str:
    for path, text in files.items():
        if text is None:
            (repo / path).unlink()
            continue
        (repo / path).parent.mkdir(parents=True, exist_ok=True)
        (repo / path).write_bytes(text if isinstance(text, bytes) else text.encode())
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "--allow-empty", "-m", "fake change")
    return git(repo, "rev-parse", "HEAD")


def entry(path: str, line: str, *targets: str) -> dict:
    return {"path": path, "sha256": hashlib.sha256(line.encode()).hexdigest(), "targets": list(targets)}


def run(repo: Path, *args: str, env: dict | None = None) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, str(SCRIPT), *args], cwd=repo, capture_output=True, text=True,
                          env=env or ENV, check=False)


@pytest.fixture()
def repo(tmp_path: Path) -> Path:
    git(tmp_path, "init", "-q", "-b", "main", "r")
    root = tmp_path / "r"
    commit(root, {"docs/a.md": A, "docs/b.md": "# Fake notes\n", "docs/c.md": CITES, "docs/other.md": "x\n",
                  "app/x/CLAUDE.md": "# Fake crate\nNever log the token (D-12).\n"})
    return root


def check(repo: Path, doc: dict, raw: str | None = None) -> subprocess.CompletedProcess:
    path = repo.parent / "map.json"
    path.write_text(raw if raw is not None else json.dumps({"base": git(repo, "rev-parse", "HEAD~1"), **doc}))
    return run(repo, "--map", str(path))


def drop(text: str, *lines: str) -> str:
    return "".join(f"{line}\n" for line in text.splitlines() if line not in lines)


PLAIN = "Plain words about layout here."
FACT = "A job closes after 4 months (FEE-039, D-3892)."


MOVED, PHONE, RULE = A.splitlines()[2:5], "The phone never leaves the vault.", "Rule A: never text at night."
REWORDED = [  # (old line, its new wording, exit code): D-7190 (a), review F4, rounds 3 to 5, one rule for each token
    *[(f"Texts go out at {w} only.", f"Only at {w} do texts go out.", 0) for w in ("8am", "2nd", "10MB", "24h")],
    ("Texts go out at 8am only.", "Only at 8pm do texts go out.", 1), ("Use `len`.", "Use `maxlen`.", 1),
    ("Texts don't go out at night.", "Texts go out at night.", 1), ("Texts don’t go out.", "Texts do not go out.", 0),
    ("A firm cannot see the phone.", "A firm can see the phone.", 1), ("Sent without a link.", "Sent with a link.", 1),
    ("On PostgreSQL-16 only.", "On PostgreSQL-15 only.", 1), ("On PostgreSQL-16 only.", "Only PostgreSQL-16.", 0),
    ("Read docs/spec/before-launch.md first.", "First read docs/spec/before-launch.md.", 0),
    ("From 8 a.m. to 8 p.m.", "From 8 a.m. to 9 p.m.", 1), ("A $25 fee; cap $25.", "A $25 fee; cap $75.", 1),
    ("By T060 and T060.", "By T060.", 0), ("Only for four reasons.", "Only for five reasons.", 1),
    ("Exactly two apply.", "Two apply, exactly.", 0), ("Per D-3892 after 4 days.", "Per D-3892, D-4 after days.", 1),
    ("A $25 fee.", "A 25 cents fee.", 1), ("Opens at 8 a.m. sharp.", "Opens 8am sharp.", 0),
    ("See https://example.test/terms.", "See https://example.test/privacy", 1), ("No: nothing.", "No: it.", 1),
    ('Reply "don\'t call" now.', 'Now reply "don\'t call".', 0), ("From 8 a.m. to 8 p.m.", "From 8 p.m. to 8 a.m.", 1),
    ("Read docs/spec/rules.md, docs/FEE-039.md and docs/v2/x.md now.", "Now docs/spec/rules.md, docs/FEE-039.md, "
     "docs/v2/x.md.", 0)]
CASES = [  # (files at the base, files now, the map, exit code, text the output holds)
    *[({}, {"docs/a.md": drop(A, PLAIN, FACT), "docs/b.md": f"# Fake notes\n{kept}\n{FACT}\n"},  # tokenless lines
       {"removed": [entry("docs/a.md", FACT, "docs/b.md:3")] + [entry("docs/a.md", PLAIN, "docs/b.md:2")] * bool(kept)},
       code, says) for kept, code, says in [("Layout words, plain, are here.", 0, ""), ("Something else.", 1, ""),
                                            (None, 1, "removed 1x, targeted 0x: 'Plain words")]],
    *[({}, {"docs/a.md": drop(A, FACT), "docs/b.md": f"# Fake notes\n{notes}\n"},  # each token inside the range
       {"removed": [entry("docs/a.md", FACT, "docs/b.md:2")]}, code, "") for notes, code in [
        ("Jobs close 4 months after (FEE-039; D-3892), never sooner.", 0),
        ("Jobs close (FEE-039).\nUnrelated: 4 months after, D-3892.", 1),
        ("Jobs close 4 months after (FEE-039, D-38920).", 1), ("Jobs close 4.5 months after (FEE-039; D-3892).", 1),
        ("Jobs close 2 months after (FEE-039, D-3892, D-4).", 1)]],
    ({}, {"docs/a.md": drop(A, FACT), "docs/b.md": "# Fake notes\n" + "x\n" * 10 + f"{FACT}\n" + "x\n" * 13},  # F7
     {"removed": [entry("docs/a.md", FACT, "docs/b.md:1-25")]}, 0, ""),
    *[({"docs/a.md": A + old + "\n"}, {"docs/a.md": A, "docs/b.md": f"# Fake notes\n{new}\n"},
       {"removed": [entry("docs/a.md", old, "docs/b.md:2")]}, code, "") for old, new, code in REWORDED],
    *[({}, {"docs/a.md": None, "docs/n.md": moved, "docs/c.md": CITES.replace("a.md", "n.md")},  # (h)
       {"moves": {"docs/a.md": "docs/n.md"}}, code, says)
      for moved, code, says in [(A, 0, ""), (A + "extra\n", 1, "the bytes differ")]],
    *[({}, {"docs/a.md": drop(A, gone), "docs/other.md": "y\n", "docs/b.md": f"# Fake notes\n{gone}\n",  # D-6751/72/70
        "docs/decisions.md": "`docs/a.md:5`\n", "docs/handoff/drafts/x.md": "`docs/a.md:5`\n"},
       {"removed": [entry("docs/a.md", gone, "docs/b.md:2")]}, code, says)
      for gone, code, says in [("# Fake guide", 1, "docs/c.md:1 cites `docs/a.md:1`"), (PLAIN, 0, "")]],
    *[({}, {"docs/a.md": drop(A, "# Fake guide"), "docs/b.md": "# Fake notes\n# Fake guide\n", "docs/c.md": None,
        where: "`docs/a.md:1`\n"},
       {"removed": [entry("docs/a.md", "# Fake guide", "docs/b.md:2")]}, code, says)  # D-7344: history cites
      for where, code, says in [
          *[(f"{area}/x.md", 0, "") for area in ("docs/handoff", "docs/audit", "docs/audits", "docs/reviews",
                                                 "docs/archive", "docs/pilot")],
          ("docs/for-casey-review.md", 0, ""), ("docs/PREBUILD.md", 0, ""),
          ("kit/prompts/T001.md", 0, ""),  # D-7374: generated prompts are not scanned
          ("kit/promptsx/T001.md", 1, "kit/promptsx/T001.md:1 cites `docs/a.md:1`"),
          ("kit/prompts.md", 1, "kit/prompts.md:1 cites `docs/a.md:1`"),
          ("docs/spec/x.md", 1, "docs/spec/x.md:1 cites `docs/a.md:1`"),
          ("app/x/NOTES.md", 1, "app/x/NOTES.md:1 cites `docs/a.md:1`"),
          ("kit/tasks.json", 1, "kit/tasks.json:1 cites `docs/a.md:1`"),
          ("docs/reviewsx/x.md", 1, "docs/reviewsx/x.md:1 cites `docs/a.md:1`")]],
    *[({"docs/d.md": "`docs/a.md:5`\n"},  # review F2: the crate-guide split
       {"docs/a.md": drop(A, *MOVED), "docs/d.md": f"`{cite}`\n",
        "docs/b.md": f"# Fake notes\n{MOVED[0]}\n{MOVED[1]}\n{kept}\n"},
       {"removed": [entry("docs/a.md", line, f"docs/b.md:{n}") for n, line in enumerate(MOVED, 2)]}, code, says)
      for cite, kept, code, says in [("docs/b.md:4", PLAIN, 0, ""), ("docs/a.md:5", PLAIN, 1, "docs/d.md:1 cites"),
                                     ("docs/b.md:4", "Layout words, plain, are here.", 1, "docs/d.md:1 cites")]],
    *[({"docs/c.md": cites}, {"docs/a.md": drop(A, PHONE), "docs/b.md": f"# Fake notes\n{PHONE}\n"},  # review F3
       {"removed": [entry("docs/a.md", PHONE, "docs/b.md:2")]}, 1, f"cites {says}: line 4 changed")
      for cites, says in [("`docs/other.md:1` and `:3` of `docs/a.md:1`, also `:4`.\n", "`:4`"),
                          ("`a.md:4`\n", "`a.md:4`")]],  # round 5: a bare name
    *[({"docs/b.md": "# Fake notes\nRule B: fee is $75.\n", "docs/d.md": "`docs/b.md:2`\n",
        "docs/a.md": A + RULE + "\n"},
       {"docs/a.md": A, "docs/b.md": f"# Fake notes\n{RULE}\nRule B: fee is $75.\n", **cite},  # review 2 F1, round 4 F1
       {"removed": [entry("docs/a.md", RULE, "docs/b.md:2")]}, 1, ":1 cites `docs/b.md:2`")
      for cite in [{}, {"docs/d.md": "So: `docs/b.md:2`\n"}, {"docs/d.md": None, "docs/e.md": "`docs/b.md:2`\n"}]],
    *[({}, {"docs/a.md": "# Fake guide\n", "docs/new.md": A}, {"removed": [  # a section with blank and repeated lines
        entry("docs/a.md", "", "docs/new.md:2", "docs/new.md:6"), entry("docs/a.md", "- same", *same),
        *[entry("docs/a.md", line, f"docs/new.md:{n}") for n, line in enumerate(MOVED, 3)]]}, code, says)  # moved whole
      for same, code, says in [(("docs/new.md:7", "docs/new.md:8"), 0, ""),
                               (("docs/new.md:7",), 1, "removed 2x, targeted 1x")]]]


@pytest.mark.parametrize(("before", "after", "doc", "code", "says"), CASES)
def test_a_compaction(repo: Path, before: dict, after: dict, doc: dict, code: int, says: str) -> None:
    """Each case: the base commit, the compaction commit, its map; the run's exit code and a line it prints."""
    commit(repo, before)
    commit(repo, after)
    done = check(repo, doc)
    assert done.returncode == code and says in done.stdout, done.stdout


GOOD = entry("docs/a.md", PLAIN, "docs/b.md:2")


@pytest.mark.parametrize(("doc", "files", "says"), [
    ({"base": "origin/main"}, {}, "never a ref"), ({"base": "HEAD~1"}, {}, "never a ref"),
    ({"remove": []}, {}, "only the keys"), ({"removed": [], "moves": {}}, {}, "names no file"),
    ({"removed": [{**GOOD, "text": PLAIN}]}, {}, "exactly the keys"),
    ({"removed": [{**GOOD, "sha256": GOOD["sha256"].upper()}]}, {}, "lowercase SHA-256"),
    ({"removed": [{**GOOD, "targets": []}]}, {}, "names no target"),
    ({"removed": [GOOD, GOOD]}, {}, "listed 2 times but removed 1"),
    *[({"removed": [{**GOOD, "targets": [t]}]}, {}, says) for t, says in [
        ("docs/b.md:2-9", "not inside a file now"), ("docs/b.md:3-2", "start <= end"), ("docs/b.md:0", "start <="),
        ("../r/docs/b.md:2", "plain relative"), ("/docs/b.md:2", "plain relative"), ("./docs/b.md:2", "plain"),
        ("docs//b.md:2", "plain relative"), ("Docs/B.md:2", "exists neither"),
        ("DOCS/reviews/Doc-Maps/m.json:1", "keep no fact"), ("docs/handoff/drafts/k.md:1", "keep no fact")]],
    ({"removed": [{**GOOD, "path": "docs/gone.md"}]}, {}, "exists neither"),
    ({"removed": [{**GOOD, "targets": ["docs/b.md:1-25"]}]}, {"docs/b.md": "x\n" * 25}, "span over 20"),
    ({}, {"docs/b.md": b"# Fake notes\n\xff\n"}, "not UTF-8"),
    ({"moves": {"docs/a.md": "docs/n.md"}}, {}, "also has removed-line entries"),
    ({"removed": [GOOD, entry("docs/a.md", FACT, "docs/a.md:3")]}, {}, "was not removed"),
    ({"removed": [], "moves": {"docs/a.md": "docs/n.md"}}, {"docs/n.md": A}, "be gone now"),  # review F1
    ({}, {"app/x/CLAUDE.md": "# Fake crate\n"}, "app/x/CLAUDE.md: lost lines, but the map does not name it"),
    ({"removed": [{**GOOD, "targets": ["docs/b.md:1"]}]}, {"docs/b.md": "Layout words, plain.\n"}, "'# Fake notes'"),
    ({"removed": [], "moves": {"docs/c.md": "docs/b.md"}}, {"docs/b.md": CITES, "docs/c.md": None},
     "targeted 0x: '# Fake notes'"),
    ({"removed": [], "moves": {"docs/other.md": "docs/handoff/drafts/o.md"}}, {}, "keep no fact")])
def test_a_bad_map_fails(repo: Path, doc: dict, files: dict, says: str) -> None:
    """D-7190 (c), (d), (e) and the review's loopholes: refs, paths, bounds, spans, keys and encodings."""
    commit(repo, {"docs/a.md": drop(A, PLAIN), "docs/b.md": "# Fake notes\nLayout words, plain, are here.\n",
                  "docs/handoff/drafts/k.md": PLAIN, "docs/reviews/doc-maps/m.json": PLAIN, **files})
    done = check(repo, {"removed": [GOOD], **doc})
    assert done.returncode == 1 and says in done.stdout, done.stdout
    assert check(repo, {"removed": [GOOD]}).returncode == (0 if files.keys() <= {"docs/n.md"} else 1)


def test_a_repeated_map_key_fails(repo: Path) -> None:
    commit(repo, {"docs/a.md": drop(A, PLAIN), "docs/b.md": "# Fake notes\nLayout words, plain, are here.\n"})
    raw = f'{{"base": "{git(repo, "rev-parse", "HEAD~1")}", "removed": [], "removed": {json.dumps([GOOD])}}}'
    assert "repeats a key" in check(repo, {}, raw).stdout


@pytest.mark.parametrize("map_path", ["docs/reviews/doc-maps/m.json", "docs/m.json"])
def test_a_fact_kept_only_in_the_map_fails(repo: Path, map_path: str) -> None:
    """D-7190 (e): the map's `left` list is no place for a fact, nor is the map itself anywhere."""
    doc = {"base": git(repo, "rev-parse", "HEAD"), "removed": [entry("docs/a.md", PLAIN, f"{map_path}:1")],
           "left": [PLAIN]}
    commit(repo, {"docs/a.md": drop(A, PLAIN), map_path: json.dumps(doc, indent=0)})
    done = run(repo, "--map", map_path)
    assert done.returncode == 1 and "keep no fact" in done.stdout


@pytest.mark.parametrize(("links", "target"), [({"docs/notes": "handoff/drafts"}, "docs/notes/k.md:1"),
                                               ({"docs/kept.md": "reviews/doc-maps/o.json"}, "docs/kept.md:1")])
def test_a_target_through_a_symlink_fails(repo: Path, links: dict[str, str], target: str) -> None:
    """(g): a symlink must not lead a target into the maps or the drafts."""
    commit(repo, {"docs/handoff/drafts/k.md": PLAIN + "\n", "docs/reviews/doc-maps/o.json": PLAIN + "\n"})
    for link, points in links.items():
        (repo / link).symlink_to(points)
    commit(repo, {"docs/a.md": drop(A, PLAIN)})
    done = check(repo, {"removed": [entry("docs/a.md", PLAIN, target)]})
    assert done.returncode == 1 and "symlink" in done.stdout, done.stdout


def test_a_git_error_is_not_a_missing_path(repo: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """D-7190 (d): reading tells a missing path from any other git error."""
    monkeypatch.chdir(repo)
    found = cdc.Repo()
    assert found.read("HEAD", "docs/none.md") is None
    with pytest.raises(cdc.Fail, match="ls-tree failed"):
        found.read("f" * 40, "docs/a.md")


def branch(repo: Path, main_files: dict, branch_files: dict) -> str:
    """A compaction branch off main's base (its map in docs/reviews/doc-maps/m.json) and a later main commit."""
    base = git(repo, "rev-parse", "HEAD")
    git(repo, "switch", "-q", "-c", "work")
    doc = {"base": base, "removed": [entry("docs/a.md", PLAIN, "docs/b.md:2")],
           "left": [f"fake deferred item {n}" for n in range(30)]}
    commit(repo, {"docs/a.md": drop(A, PLAIN), "docs/b.md": "# Fake notes\nLayout words, plain, are here.\n",
                  "docs/reviews/doc-maps/m.json": json.dumps(doc, indent=1), **branch_files})
    git(repo, "switch", "-q", "main")
    main = commit(repo, main_files)
    git(repo, "update-ref", "refs/remotes/origin/main", main)
    git(repo, "switch", "-q", "work")
    return base


def test_ci_takes_the_merge_base_after_main_changed_a_cited_line(repo: Path) -> None:
    """Goal (4): a retry branch merged main, whose change to a cited line of a named file is not flagged, nor
    the entry for a line main removed too."""
    branch(repo, {"docs/a.md": drop(A.replace("# Fake guide", "# Fake guide from main"), PLAIN)}, {})
    git(repo, "merge", "-q", "--no-edit", "origin/main")
    done = run(repo, "--ci")
    assert done.returncode == 0 and "checking docs/reviews/doc-maps/m.json" in done.stdout, done.stdout
    assert "cites `docs/a.md:1`" in run(repo, "--map", "docs/reviews/doc-maps/m.json").stdout


def test_ci_checks_a_renamed_and_edited_map(repo: Path) -> None:
    """D-7190 (b): a rename is an add under `--no-renames`, so the edited map is checked."""
    base = branch(repo, {"docs/other.md": "y\n"}, {})
    doc = json.loads((repo / "docs/reviews/doc-maps/m.json").read_text())
    git(repo, "switch", "-q", "main")
    git(repo, "merge", "-q", "--no-edit", "work")
    git(repo, "update-ref", "refs/remotes/origin/main", "HEAD")
    git(repo, "switch", "-q", "-c", "next")
    commit(repo, {"docs/reviews/doc-maps/m.json": None,
                  "docs/reviews/doc-maps/n.json": json.dumps({**doc, "base": base[:12]}, indent=1)})
    done = run(repo, "--ci")
    assert done.returncode == 1 and "n.json: base" in done.stdout, done.stdout


def test_ci_on_main_checks_the_merged_map_then_skips(repo: Path) -> None:
    """Goal (4): on main HEAD^1 is the base; a merged map never breaks a later run; round 3 F3: a HEAD^1 that
    cannot be read, even deepened, fails rather than skips."""
    git(repo, "update-ref", "refs/remotes/origin/main", "HEAD")
    assert "HEAD^1 is not in the history" in run(repo, "--ci").stdout
    branch(repo, {}, {})
    git(repo, "switch", "-q", "main")
    git(repo, "merge", "-q", "--no-ff", "--no-edit", "work")
    git(repo, "update-ref", "refs/remotes/origin/main", "HEAD")
    done = run(repo, "--ci")
    assert done.returncode == 0 and "checking docs/reviews/doc-maps/m.json" in done.stdout, done.stdout
    git(repo, "update-ref", "refs/remotes/origin/main", commit(repo, {"docs/other.md": "y\n"}))
    assert "skipped" in run(repo, "--ci").stdout


def shallow_clone(repo: Path, commits: int, depth: int) -> Path:
    """`repo`'s main `commits` commits past the compaction's base, cloned `depth` deep like Ci's checkout."""
    branch(repo, {}, {})
    git(repo, "switch", "-q", "main")
    stream = "".join(f"commit refs/heads/main\ncommitter Fake <fake@example.test> 0 +0000\ndata 1\nc\n"
                     f"{'from refs/heads/main^0' if n == 0 else ''}\n" for n in range(commits))
    subprocess.run(["git", "fast-import", "--quiet"], cwd=repo, input=stream, text=True, check=True)
    git(repo, "switch", "-q", "work")
    git(repo, "rebase", "-q", "main")
    clone = repo.parent / "clone"
    git(repo.parent, "clone", "-q", f"--depth={depth}", "--no-single-branch", "-b", "work", f"file://{repo}", "clone")
    return clone


def test_ci_deepens_a_checkout_that_lacks_the_map_base(repo: Path) -> None:
    """D-5676: a base outside a 200-commit checkout is fetched, then checked."""
    clone = shallow_clone(repo, 210, 200)
    done = run(clone, "--ci")
    assert done.returncode == 0 and "checking docs/reviews/doc-maps/m.json" in done.stdout, done.stdout


def test_nothing_printed_carries_the_token_or_the_fetch_url(repo: Path, tmp_path: Path) -> None:
    """D-7190 (f): a failed deepen fetch's git error is printed redacted."""
    clone = shallow_clone(repo, 2, 1)
    (tmp_path / "git").write_text(f'#!/bin/sh\ncase " $* " in *" fetch "*) echo "fatal: no fetch $*" >&2; exit 128;; '
                              f'esac\nexec {shutil.which("git")} "$@"\n')
    (tmp_path / "git").chmod(0o755)
    env = {**ENV, "PATH": f"{tmp_path}:{ENV['PATH']}", "GH_TOKEN": "fake-token-0000", "GITHUB_REPOSITORY": "ex/fake",
           "GITHUB_SERVER_URL": "https://example.invalid"}
    done = run(clone, "--ci", env=env)
    out = done.stdout + done.stderr
    assert done.returncode == 1 and "fetch failed" in out and "fake-token-0000" not in out
    assert "x-access-token" not in out and "example.invalid/ex/fake" not in out


