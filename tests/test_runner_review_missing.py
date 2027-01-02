"""`--after`'s hold for a missing review proof (runner/__main__.py `hold_review`, D-3728, D-4796): a rule (b)
commit at the branch head holds the hand-in once, and so does one below the head, with a line naming it that says to
re-name every `--worker-agent` id, else a NEW worker must redo it (D-4908, an omitted id, D-1328); and the
backup-runner workflow tells every fix-round worker to commit plainly and names the `fable` alias with its
Opus fallback (D-4767). Fake data only.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest
import yaml

from runner import __main__ as entry, cycle, review_proof as rp

ROOT = Path(__file__).resolve().parent.parent
HEAD = "a1b2c3d4e5f6" + "0" * 28
BELOW = "0f1e2d3c4b5a" + "1" * 28
SENTENCE = ("Commit with plain `git commit` in its own Bash call, never `-q`, redirected or piped, so Git's "
            "`[<branch> <abbrev>]` line is in your transcript (D-3728).")


def refusal(*shas: str) -> str:
    rows = [f"(b) {sha[:12]} Fake commit: no --worker-agent transcript holds Git's line" for sha in shas]
    return f"{rp.REVIEW_MISSING} on {HEAD[:12]} (D-3728): not proven reviewed or worker-made\n" + "\n".join(rows)


@pytest.fixture
def handoff(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    monkeypatch.setattr(entry, "ROOT", tmp_path)
    path = tmp_path / entry.HANDOFF
    path.parent.mkdir(parents=True)
    path.write_text(json.dumps({"task": "K10"}), encoding="utf-8")
    return path


def test_a_head_commit_under_rule_b_holds_once(handoff: Path) -> None:
    res = cycle.WorkerResult(outcome="submitted", log=refusal(HEAD))
    assert entry.buried_commits(res.log) == []
    assert entry.hold_review(res) == entry.REVIEW_HELD
    assert json.loads(handoff.read_text(encoding="utf-8"))["review_holds_b"] == 1
    assert entry.hold_review(res) == "", "the second refusal fails the attempt"


def test_a_commit_below_the_head_holds_once_naming_it(handoff: Path, capsys: pytest.CaptureFixture[str]) -> None:
    res = cycle.WorkerResult(outcome="submitted", log=refusal(BELOW, HEAD))
    assert entry.buried_commits(res.log) == [BELOW[:12]]
    assert entry.hold_review(res) == entry.REVIEW_HELD
    first = capsys.readouterr().out.splitlines()[0]
    assert BELOW[:12] in first and HEAD[:12] not in first
    assert "naming every --worker-agent id" in first and "a NEW worker must redo" in first
    assert json.loads(handoff.read_text(encoding="utf-8"))["review_holds_b"] == 1
    assert entry.hold_review(res) == "", "the second refusal fails the attempt"


def test_an_omitted_worker_id_holds_and_a_rerun_naming_it_passes(handoff: Path) -> None:
    branch = "claude/task/K10-fake"
    shas = {"c1": BELOW, "c2": HEAD}

    def git(*args: str) -> str | None:
        if args[0] == "rev-list":
            return f"{HEAD} {BELOW}\n{BELOW} {'f' * 40}"
        return next(s for s in shas.values() if s.startswith(args[1].split("=", 1)[1]))

    def worker(sha: str) -> rp.Transcript:
        return rp.Transcript(path=f"agent-{sha[:4]}.jsonl", models=[], texts=[],
                             results=[f"[{branch} {sha[:9]}] Fake commit"])

    omitted = rp.authorship_problems(branch, HEAD, ["e" * 40], [worker(HEAD)], git)
    assert [sha for sha, rule, _ in omitted] == [BELOW] and omitted[0][1] == "b"
    res = cycle.WorkerResult(outcome="submitted", log=refusal(BELOW))
    assert entry.hold_review(res) == entry.REVIEW_HELD, "one hold lets the session re-name every id"
    assert rp.authorship_problems(branch, HEAD, ["e" * 40], [worker(BELOW), worker(HEAD)], git) == []


BRANCH = "claude/task/K10-fake"


def reviewer_log(*shas: str) -> str:
    """The log `check` writes when a reviewer's transcript, and no worker's, shows each commit."""
    def git(*args: str) -> str | None:
        if args[0] == "rev-list":
            return f"{HEAD} {BELOW}\n{BELOW} {'f' * 40}"
        if args[0] == "log":
            return "Fake subject: with a colon"
        return next(s for s in (HEAD, BELOW) if s.startswith(args[1].split("=", 1)[1]))

    def made(sha: str) -> rp.Transcript:
        return rp.Transcript(path=f"agent-{sha[:4]}.jsonl", models=[], texts=[], results=[f"[{BRANCH} {sha[:9]}] x"])

    workers = [made(s) for s in (HEAD, BELOW) if s not in shas]
    found = rp.authorship_problems(BRANCH, HEAD, ["e" * 40], workers, git, reviewers=[made(s) for s in shas])
    assert [sha for sha, _, _ in found] == [s for s in (HEAD, BELOW) if s in shas], "a reviewer's commit is still refused"
    rows = [f"({rule}) {rp._named(sha, git)}: {why}" for sha, rule, why in found]
    return f"{rp.REVIEW_MISSING} on {HEAD[:12]} (D-3728): not proven reviewed or worker-made\n" + "\n".join(rows)


def test_a_reviewers_head_commit_is_named_and_amended_by_a_new_worker(handoff: Path, capsys: pytest.CaptureFixture[str]) -> None:
    res = cycle.WorkerResult(outcome="submitted", log=reviewer_log(HEAD))
    assert entry.reviewer_commits(res.log) == [HEAD[:12]]
    assert entry.hold_review(res) == entry.REVIEW_HELD
    first = capsys.readouterr().out.splitlines()[0]
    assert f"a reviewer made commit {HEAD[:12]}" in first and "git commit --amend -m" in first
    assert entry.hold_review(res) == "", "the second refusal fails the attempt"


def test_a_reviewers_commit_below_the_head_ends_the_attempt(handoff: Path, capsys: pytest.CaptureFixture[str]) -> None:
    res = cycle.WorkerResult(outcome="submitted", log=reviewer_log(BELOW))
    assert entry.reviewer_commits(res.log) == entry.buried_commits(res.log) == [BELOW[:12]]
    assert entry.hold_review(res) == entry.REVIEW_HELD
    out = capsys.readouterr().out.splitlines()
    assert f"a reviewer made commit(s) {BELOW[:12]}" in out[0] and "--outcome tests_failed" in out[0]
    assert "--amend" not in out[0] and out[1].startswith(rp.REVIEW_MISSING), "no advice to re-run follows"


def test_two_reviewer_commits_end_the_attempt_with_one_line(handoff: Path, capsys: pytest.CaptureFixture[str]) -> None:
    res = cycle.WorkerResult(outcome="submitted", log=reviewer_log(HEAD, BELOW))
    assert entry.reviewer_commits(res.log) == [HEAD[:12], BELOW[:12]]
    assert entry.hold_review(res) == entry.REVIEW_HELD
    out = capsys.readouterr().out
    assert "cannot be fixed in this session" in out and "--amend" not in out and "no worker's id was passed" in out


def test_a_reviewers_head_over_an_omitted_worker_amends_before_one_rerun() -> None:
    rows = reviewer_log(HEAD) + f"\n(b) {BELOW[:12]} Fake: no --worker-agent transcript holds Git's line"
    lines = entry.review_advice(rows, {"b"})
    assert len(lines) == 3 and "before any re-run" in lines[0] and "--amend" in lines[0]
    assert BELOW[:12] in lines[1] and "naming every --worker-agent id" in lines[1] and "again, once," in lines[2]


def test_step_5b_amends_the_head_and_adds_no_commit_on_top() -> None:
    step = _steps()["5b."]
    assert "`git commit --amend -m <message>`" in step and "redo each named commit" not in step


def test_a_subject_quoting_the_reason_names_no_reviewer() -> None:
    row = f"(b) {HEAD[:12]} Fix: {rp.REVIEWER_MADE}, really: no --worker-agent transcript holds Git's line"
    assert entry.reviewer_commits(f"{rp.REVIEW_MISSING} on {HEAD[:12]} (D-3728): x\n{row}") == []
    assert entry.reviewer_commits(f"prehandin_red\n(b) {HEAD[:12]} x: {rp.REVIEWER_MADE}, y") == []


def test_every_reviewer_is_told_never_to_commit() -> None:
    step = _steps()["4."]
    rule = ('Tell every reviewer also, word for word: "Never edit, stage or commit anything on the task branch, however small: '
            "write it as a finding in your report. The only exception is the tagged DOC-ONLY fix, and only when this prompt "
            'tells you how to make it."')
    assert step.count(rule) == 1
    assert step.index(rule) < step.index("Tell the reviewer of the findings round")


def test_other_logs_name_no_buried_commit() -> None:
    assert entry.buried_commits("prehandin_red\n(b) 0f1e2d3c4b5a x") == []
    assert entry.buried_commits(f"{rp.REVIEW_MISSING} on {HEAD[:12]} (D-3728): x\n(a) {BELOW[:12]} y") == []


def _steps() -> dict[str, str]:
    text = "\n".join(str(v) for v in _strings(yaml.safe_load((ROOT / ".github/workflows/backup-runner.yml").read_text(encoding="utf-8"))))
    found: dict[str, str] = {}
    for line in text.splitlines():
        head = line.strip().split(" ", 1)[0]
        if head in ("3.", "4.", "4c.", "5a.", "5b."):
            found[head] = line
    return found


def _strings(node: object) -> list[str]:
    if isinstance(node, str):
        return [node]
    if isinstance(node, dict):
        node = list(node.values())
    return [s for item in node for s in _strings(item)] if isinstance(node, list) else []


def test_the_workflow_fix_rounds_commit_plainly_and_step_3_knows_fable() -> None:
    steps = _steps()
    for name in ("4c.", "5a.", "5b."):
        assert SENTENCE in steps[name], name
    assert "alias haiku, sonnet, opus or fable" in steps["3."]
    assert "refuses Fable" in steps["3."] and "on `opus` and add `--model-fallback" in steps["3."]
