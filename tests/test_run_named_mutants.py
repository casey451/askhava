"""Check the named mutation runner with captured-style libtest output, without invoking Cargo."""

import subprocess
import tomllib
from pathlib import Path

import pytest

import run_named_mutants as runner


FAILURE = "test tests::fees::tier ... FAILED\n"
SUMMARY = "test result: FAILED. 0 passed; 1 failed; 0 ignored\n"


def test_extracted_consent_rules_still_select_their_mutants(monkeypatch: pytest.MonkeyPatch) -> None:
    """A change confined to an extracted module must exercise its own opt-out rules."""
    monkeypatch.chdir(Path(__file__).resolve().parent.parent)
    mutants = runner.load(runner.MANIFEST)
    dirs = runner.crate_dirs()
    reading = "app/intake/src/rules/reading.rs"
    files = tomllib.loads(runner.MANIFEST.read_text(encoding="utf-8"))["cargo_mutants_files"]
    assert {"app/intake/src/rules.rs", reading} <= set(files)
    expected = {
        reading: {'bare "cancel" closing a job', "an opt-out closing a job (D-005)"},
        "app/intake/src/service/active_jobs.rs": {"a sole-word CANCEL with a live job not pausing the job"},
        "app/messaging/src/optout/followup.rs": {"a 21610 failure retried"},
    }
    for path, names in expected.items():
        selected = [m for m in mutants if runner.touched(m, {path}, dirs)]
        assert names <= {m.name for m in selected}
        assert runner.problems_in_texts([m for m in selected if m.name in names]) == ([], {})


@pytest.mark.parametrize(("code", "output", "expected"), [
    (0, "test result: ok. 1 passed\n", "survived"),
    (101, FAILURE + SUMMARY, "killed"),
    (101, "test td_con_05_opt_out ... FAILED\n" + SUMMARY, "killed"),
    (101, "test tests::unrelated ... FAILED\n" + SUMMARY, "broken"),
    (101, "error: could not execute process\n", "broken"),
    (101, FAILURE, "broken"),
    (-15, FAILURE + SUMMARY, "broken"),
])
def test_only_a_completed_selected_failure_counts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, code: int, output: str, expected: str
) -> None:
    """The source must also be restored after incomplete or interrupted test runs."""
    source = tmp_path / "rules.rs"
    source.write_text("original")
    mutant = runner.Mutant("example", "fees", str(source), "original", "changed", "fees", "--lib",
                           ("tests::fees", "td_con_05"))

    def fake_run(command: list[str]) -> subprocess.CompletedProcess[str]:
        assert source.read_text() == "changed"
        if "--no-run" in command:
            return subprocess.CompletedProcess(command, 0, "")
        assert command[command.index("--") + 1:] == ["--color", "never", "--format", "pretty", *mutant.tests]
        return subprocess.CompletedProcess(command, code, output)

    monkeypatch.setattr(runner, "run", fake_run)
    assert runner.apply_and_test(mutant) == (expected, output)
    assert source.read_text() == "original"
