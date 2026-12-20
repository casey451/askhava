"""A red smoke's kept output (D-7447, T1022): `_smoke_tail` keeps every panic message, failing test name,
`failures:` block and `error: test failed, to rerun pass ...` line of the whole smoke log before its last-lines
tail, each redacted and cut, the whole within SMOKE_RED_CAP; a log without them, or a green smoke, keeps the
earlier output exactly. Fake data only; no real cargo, network or state branch."""

from __future__ import annotations

from pathlib import Path
from typing import Any

import pytest

from runner import github_env as ge

TOKEN = "ghp_" + "b" * 30  # token-shaped, built so no scanner reads a literal
PANIC = [
    "thread 'fake_crate::tests::fake_red' panicked at tests/fake.rs:12:5:",
    "assertion `left == right` failed: fake leaked",
    '  left: ["log@1"]',
    " right: []",
    "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
]
FILLER = [f"test fake_crate::tests::green_{n} ... ok" for n in range(60)]


@pytest.fixture
def log_dir(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    """The smoke log's folder (`smoke_target_dir().parent`) inside this test's own folder."""
    monkeypatch.setenv("CARGO_TARGET_DIR", str(tmp_path / "target"))
    folder = tmp_path / "target"
    folder.mkdir()
    return folder


def _tail(folder: Path, rows: list[str], code: Any = 1) -> str:
    """`_smoke_tail` over a smoke log of `rows` that ended with exit `code`."""
    (folder / ge.SMOKE_PRE_LOG).write_text("\n".join(rows) + "\n")
    return ge._smoke_tail({"exit": code, "last": "smoke: red"})


def _old(rows: list[str]) -> str:
    """The output before D-7447: the last PREHANDIN_LINES rows, redacted and cut, within PREHANDIN_CAP."""
    shown = [ge._redact_gate_row(r)[: ge.EXCERPT_WIDTH] for r in rows]
    return "\n".join(shown[-ge.PREHANDIN_LINES:])[-ge.PREHANDIN_CAP:]


def test_a_panic_and_failing_test_above_the_last_lines_are_kept_before_the_tail(log_dir: Path) -> None:
    rows = ["test fake_crate::tests::fake_red ... FAILED", *FILLER[:5], "failures:", "",
            "---- fake_crate::tests::fake_red stdout ----", *PANIC, "", "failures:", "    fake_crate::tests::fake_red",
            "", "error: test failed, to rerun pass `-p fake_crate --lib`", *FILLER]
    out = _tail(log_dir, rows)
    for row in ("test fake_crate::tests::fake_red ... FAILED", "---- fake_crate::tests::fake_red stdout ----",
                *PANIC[:4], "    fake_crate::tests::fake_red", "error: test failed, to rerun pass `-p fake_crate --lib`"):
        assert row in out.splitlines(), row
    assert PANIC[4] not in out and FILLER[0] not in out, "only failure lines are kept above the tail"
    assert out.endswith(_old(rows)) and out.index(PANIC[0]) < out.index(_old(rows))


def test_two_failing_binaries_are_both_named(log_dir: Path) -> None:
    rows = ["error: test failed, to rerun pass `-p fake_one --test alpha`", *FILLER,
            "error: test failed, to rerun pass `-p fake_two --test beta`", *FILLER]
    out = _tail(log_dir, rows)
    assert "--test alpha" in out and "--test beta" in out
    assert out.count("--test beta") == 1, "a line the tail already shows is not kept twice"


def test_output_over_the_cap_stays_within_it_dropping_the_oldest_kept_lines(log_dir: Path) -> None:
    panics = [f"thread 'fake_{n:03}' panicked at tests/fake.rs:{n}:5: " + "x" * 150 for n in range(120)]
    rows = [*panics, *FILLER]
    out = _tail(log_dir, rows)
    assert len(out) <= ge.SMOKE_RED_CAP
    assert "fake_000" not in out and "fake_119" in out and out.endswith(_old(rows))
    assert len(out) > ge.SMOKE_RED_CAP - ge.EXCERPT_WIDTH - 1, "the cap is filled, not emptied"


def test_a_fake_phone_email_and_token_in_a_panic_line_are_redacted(log_dir: Path) -> None:
    secret = f"thread 'fake' panicked at fake.rs:1:1: call 928-555-0147 or fake598@example.com with {TOKEN}"
    out = _tail(log_dir, [secret, *FILLER])
    kept = out.splitlines()[0]
    assert kept.startswith("thread 'fake' panicked at") and "[redacted]" in kept
    for value in ("928-555-0147", "fake598@example.com", TOKEN, "ghp_"):
        assert value not in out, value


def test_a_long_panic_line_is_cut_to_the_excerpt_width(log_dir: Path) -> None:
    out = _tail(log_dir, ["thread 'fake' panicked at " + "y" * 400, *FILLER])
    assert len(out.splitlines()[0]) == ge.EXCERPT_WIDTH


@pytest.mark.parametrize("code", [1, 0, None])
def test_a_log_with_no_cargo_failure_or_a_green_smoke_gives_the_earlier_output(log_dir: Path, code: Any) -> None:
    plain = ["compiling", "error: test failed in crate fake_one " + TOKEN, "FAILED: cargo test", *FILLER]
    assert _tail(log_dir, plain, code) == _old(plain)
    red = [*PANIC, *FILLER]
    assert (_tail(log_dir, red, 0) == _old(red)) and (_tail(log_dir, red, 1) != _old(red))


def test_a_missing_log_keeps_the_last_line(log_dir: Path) -> None:
    assert ge._smoke_tail({"exit": 1, "last": "smoke: red"}) == "smoke: red"
