"""D-6129 (T914): scripts/test_timeout.sh gives each smoke test binary a 300 s limit with one retry on a timeout only.

Fake test binaries are small scripts in tmp_path that count their runs; a hang runs under a shortened limit.
"""

from __future__ import annotations

import os
import re
import signal
import subprocess
import time
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "test_timeout.sh"
SMOKE = ROOT / "scripts" / "smoke.sh"


def _binary(tmp_path: Path, body: str, name: str = "fake_tests-0a1b") -> Path:
    """A fake test binary: logs its arguments to runs.log, then runs `body` (which may read the run number $n)."""
    path = tmp_path / name
    log = tmp_path / "runs.log"
    path.write_text(f'#!/usr/bin/env bash\necho "$*" >> "{log}"\nn=$(wc -l < "{log}")\n{body}\n', encoding="utf-8")
    path.chmod(0o755)
    return path


def _run(tmp_path: Path, binary: Path, *args: str, limit: str | None = "1") -> tuple[int, int, str]:
    """Runs the script; returns its exit, the binary's run count and stderr."""
    env = {"PATH": "/usr/bin:/bin"}
    if limit is not None:
        env["TEST_TIMEOUT_SECS"] = limit
    done = subprocess.run(["bash", str(SCRIPT), str(binary), *args], env=env, capture_output=True, text=True,
                          check=False, timeout=120)
    log = tmp_path / "runs.log"
    runs = len(log.read_text(encoding="utf-8").splitlines()) if log.exists() else 0
    return done.returncode, runs, done.stderr


def test_a_pass_runs_once(tmp_path: Path) -> None:
    assert _run(tmp_path, _binary(tmp_path, "exit 0"))[:2] == (0, 1)


def test_an_assertion_failure_is_never_retried(tmp_path: Path) -> None:
    code, runs, err = _run(tmp_path, _binary(tmp_path, "exit 101"))
    assert (code, runs) == (101, 1) and "timed out" not in err


def test_a_hang_runs_twice_and_returns_the_timeout(tmp_path: Path) -> None:
    code, runs, err = _run(tmp_path, _binary(tmp_path, "exec sleep 30"))
    assert (code, runs) == (124, 2)
    assert "fake_tests-0a1b timed out after 1 s" in err and "fake_tests-0a1b timed out twice" in err


def test_a_hang_then_a_pass_returns_the_pass(tmp_path: Path) -> None:
    code, runs, err = _run(tmp_path, _binary(tmp_path, '[ "$n" -gt 1 ] || exec sleep 30'))
    assert (code, runs) == (0, 2)
    assert "fake_tests-0a1b timed out after 1 s" in err and "twice" not in err


def test_a_kill_after_the_timeout_is_retried_once_like_a_timeout(tmp_path: Path) -> None:
    code, runs, err = _run(tmp_path, _binary(tmp_path, "exit 137"))
    assert (code, runs) == (137, 2) and "timed out twice" in err
    code, runs, _ = _run(tmp_path, _binary(tmp_path, '[ "$n" -gt 3 ] || exit 137', name="again"))
    assert (code, runs) == (0, 4)


def test_other_statuses_near_the_timeout_codes_are_not_retried(tmp_path: Path) -> None:
    for status in (123, 125, 136, 138):
        (tmp_path / "runs.log").unlink(missing_ok=True)
        assert _run(tmp_path, _binary(tmp_path, f"exit {status}"))[:2] == (status, 1)


def test_arguments_reach_the_binary_unchanged(tmp_path: Path) -> None:
    args = ("--exact", "a test name", "--nocapture", "")
    log = tmp_path / "args.log"
    body = f'printf "%s\\n" "$#" "$@" > "{log}"'
    assert _run(tmp_path, _binary(tmp_path, body), *args)[0] == 0
    assert log.read_text(encoding="utf-8").split("\n")[:-1] == ["4", *args]


def test_the_limit_defaults_to_300_and_never_lengthens() -> None:
    text = SCRIPT.read_text(encoding="utf-8")
    assert re.search(r"^limit=300$", text, re.M)
    assert "timeout --foreground --kill-after=10 \"${limit}\" \"$@\" || rc=$?" in text


def _alive(pid: int) -> bool:
    """True while `pid` runs; a zombie waiting to be reaped counts as gone."""
    try:
        stat = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8")
    except (FileNotFoundError, ProcessLookupError):
        # The process can exit before open (ENOENT) or during the read (ESRCH).
        return False
    return stat.rsplit(")", 1)[1].split()[0] != "Z"


def test_process_reaped_while_reading_stat_is_gone() -> None:
    with patch.object(Path, "read_text", side_effect=ProcessLookupError):
        assert not _alive(123)


def test_killing_the_wrapper_process_group_ends_the_binary(tmp_path: Path) -> None:
    pid_file = tmp_path / "pid"
    binary = _binary(tmp_path, f'echo $$ > "{pid_file}"\nexec sleep 60')
    wrapper = subprocess.Popen(["bash", str(SCRIPT), str(binary)], env={"PATH": "/usr/bin:/bin"},
                               start_new_session=True)
    try:
        deadline = time.monotonic() + 20
        while not (pid_file.exists() and pid_file.read_text(encoding="utf-8").strip()):
            assert time.monotonic() < deadline, "the fake binary never started"
            time.sleep(0.05)
        pid = int(pid_file.read_text(encoding="utf-8"))
        assert _alive(pid)
        os.killpg(wrapper.pid, signal.SIGKILL)
        wrapper.wait(timeout=10)
        deadline = time.monotonic() + 10
        while _alive(pid) and time.monotonic() < deadline:
            time.sleep(0.05)
        assert not _alive(pid)
    finally:
        if wrapper.poll() is None:
            wrapper.kill()
        left = pid_file.read_text(encoding="utf-8").strip() if pid_file.exists() else ""
        if left and _alive(int(left)):
            os.kill(int(left), signal.SIGKILL)


def _limit_used(tmp_path: Path, value: str | None) -> str:
    """The limit the script passes to `timeout`, read from a fake `timeout` first on PATH."""
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir(exist_ok=True)
    fake = bin_dir / "timeout"
    fake.write_text(f'#!/usr/bin/env bash\necho "$3" > "{tmp_path}/limit"\nexit 0\n', encoding="utf-8")
    fake.chmod(0o755)
    env = {"PATH": f"{bin_dir}:/usr/bin:/bin"} | ({"TEST_TIMEOUT_SECS": value} if value is not None else {})
    subprocess.run(["bash", str(SCRIPT), "/bin/true"], env=env, check=True, timeout=30)
    return (tmp_path / "limit").read_text(encoding="utf-8").strip()


def test_the_limit_variable_only_shortens(tmp_path: Path) -> None:
    cases = {None: "300", "301": "300", "300": "300", "9999": "300", "0": "300", "abc": "300", "-5": "300",
             "1.5": "300", "": "300", "299": "299", "1": "1", "010": "10"}
    assert {value: _limit_used(tmp_path, value) for value in cases} == cases


def test_smoke_exports_the_host_runner_on_the_line_before_cargo_test() -> None:
    lines = [line.strip() for line in SMOKE.read_text(encoding="utf-8").splitlines()]
    at = lines.index("cargo test --workspace --locked")
    assert lines[at - 1] == 'export "CARGO_TARGET_${triple^^}_RUNNER=${PWD}/scripts/test_timeout.sh"'
    assert lines[at - 2] == 'triple="${triple//-/_}"'
    assert lines[at - 4] == "triple=\"$(rustc -vV | sed -n 's/^host: //p')\""
    host = subprocess.run(["bash", "-c", 'h="x86_64-unknown-linux-gnu"; h="${h//-/_}"; echo "${h^^}"'],
                          capture_output=True, text=True, check=True).stdout.strip()
    assert host == "X86_64_UNKNOWN_LINUX_GNU"
    assert lines.count("cargo test --workspace --locked") == 1
