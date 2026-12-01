"""The session prompt's workflow and script checklist (D-6020, D-6055).

Steps 3 (the worker) and 4 (the fresh-eyes reviewer) of the session prompt in
.github/workflows/backup-runner.yml carry the exit-code sentence word for word. Nothing else of the
prompt is asserted here: T884, T886, T887 and T888 edit the same prompt later (D-6035).
"""

from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "backup-runner.yml"
SENTENCE = (
    '"Keep every tool\'s exit code (`rc=0; cmd || rc=$?`, never `|| true` or an unchecked pipe); fail on any'
    " error the tool reports in its output or report, not only on its exit code; never count a skipped,"
    ' missing or flaky result as passed."'
)
WHEN = "When the task owns or changes a path under `.github/workflows/` or `scripts/`, or a `*.sh` file,"


def step(start: str) -> str:
    """The one session-prompt line that starts with `start` (after its indent)."""
    found = [line.strip() for line in WORKFLOW.read_text(encoding="utf-8").splitlines()
             if line.strip().startswith(start)]
    assert len(found) == 1, f"{start!r}: {len(found)} lines"
    return found[0]


def test_the_worker_step_tells_every_worker_the_sentence_word_for_word() -> None:
    line = step("3. If it is `handed_off`")
    assert f"{WHEN} tell the worker and every fix-round worker, word for word: {SENTENCE}" in line


def test_the_reviewer_step_checks_the_sentence_a_miss_being_a_finding() -> None:
    line = step("4. Run the fresh-eyes reviewer")
    assert f"{WHEN} tell the reviewer to check, a miss being a finding: {SENTENCE}" in line
