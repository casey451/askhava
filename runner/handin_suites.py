"""The runner's own E2e and Ally run on a worker's hand-in head (D-6028, T888).

The three runaway attempts of D-6028 failed E2e and Ally in `Ci` only after hand-in. So when main's own E2e/Ally
path rule (the one `grep -Eq` of `.github/workflows/a11y.yml`'s `id: changes` step, read from main at run time and
run with the real `grep -Eq` over `git diff --no-renames --name-only main...head`) matches the head, the runner runs
`tests/e2e` and `tests/a11y` on it, outside the model: `python3 -m runner --suites` before the review and `--after`
for a head with no result of its own. An unreadable rule, a failed fetch, diff or grep runs both (fail closed).

The run is detached as D-2560's background smoke: `python3 -m runner.handin_suites` from the runner's checkout, in
its own session, in a detached worktree of the exact head, E2e then Ally (they share ports and the database), each
with `scripts/prehandin.sh --ally`'s set-up (`pg16_path`, `ally_ready`: tools, Chromium, `DATABASE_URL`; then
`npm run build`), without the job's tokens (SMOKE_DROPPED_ENV). Each runner call waits at most WAIT seconds; the
whole run at most LIMIT. Verdicts: `green`, `red` (a Playwright `N failed` line), `flaky`, `timeout`,
`unavailable` (a missing tool or a suite that did not build or start): only `red` holds the hand-in, once
(`suites_red`, the spec names and the last TAIL rows, each through `_redact_gate_row`); after that fix round any red
ends the attempt `suites_failed` (D-6101, D-6103). A suite with a finished non-red result on an earlier head of the
attempt is not run again and keeps that head's SHA; `Ci` and `Ally` decide on the new head.

  python3 -m runner.handin_suites --head SHA --out DIR --root PATH SUITE...   the detached child (never by hand)
"""

from __future__ import annotations

import argparse
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import uuid
from collections.abc import Callable
from pathlib import Path
from typing import Any

from runner.github_env import EXCERPT_WIDTH, SMOKE_DROPPED_ENV, _redact_gate_row, job_id, process_alive

RUNNER_ROOT = Path(__file__).resolve().parent.parent  # the trusted checkout the child runs from, never the task's tree
RULE_PATH = ".github/workflows/a11y.yml"  # main's E2e/Ally rule (tests/test_ci_workflow.py keeps it equal to ci.yml's)
COMMANDS = {
    "e2e": "npx playwright test --config tests/e2e/playwright.config.ts tests/e2e",  # as ci.yml's journeys step
    "ally": "npx playwright test --config tests/a11y/playwright.config.ts",  # as a11y.yml and prehandin.sh --ally
}
SUITES = tuple(COMMANDS)  # run in this order, one at a time
LIMIT = 1800  # seconds for the whole run; past it the child is stopped and each unfinished suite is `timeout`
WAIT = 540  # seconds one `--suites` or `--after` call waits before answering `suites_pending`
POLL = 10  # seconds between two reads of the child's result while a call waits
TAIL = 150  # the red suite's last log rows a fix-round worker gets
BASE = Path(tempfile.gettempdir()) / "runner-suites"  # job-private run directories and the BG record
BG = "suites-bg.json"  # this job's running child {job, pid}, for `stop` before the cache save
UNSET = 3  # the child's exit for a set-up that failed: `unavailable`
PENDING, HELD, FAILED, DONE, NONE = "suites_pending", "suites_red", "suites_failed", "suites_done", "suites_none"
PENDING_LOG = "hand-in suites running"  # opens a pending answer's text (the hold reads it)
RED_LOG = "hand-in suites red"  # opens a red answer's text
FAILED_LINE = re.compile(r"^\s*\d+ failed\b")  # Playwright's summary of failed tests
FLAKY_LINE = re.compile(r"^\s*\d+ flaky\b")
SPEC = re.compile(r"\S+\.spec\.ts")
CLOCK: Callable[[], float] = time.time
SLEEP: Callable[[float], None] = time.sleep
ALIVE: Callable[[int], bool] = process_alive
SETUP = (  # prehandin.sh --ally's own set-up functions, taken from the runner's checkout, then the suite
    "eval \"$(sed -n '/^pg16_path() {/,/^}/p;/^ally_database() {/,/^}/p;/^chromium_launches() {/,/^}/p;"
    "/^ally_ready() {/,/^}/p' \"$RUNNER_PREHANDIN\")\"\n"
    "declare -F ally_ready >/dev/null || { echo \"unavailable: no ally_ready in $RUNNER_PREHANDIN\"; exit 3; }\n"
    "pg16_path\nally_ready || exit 3\n"
    "npm run build || { echo 'unavailable: npm run build failed'; exit 3; }\n"
    "left=$((SUITE_LEFT - SECONDS)); [ \"$left\" -gt 30 ] || exit 124\n"
    # GNU timeout leads its own process group (D-6130): a SIGTERM to this bash is passed on to it.
    "timeout --kill-after=20 \"$left\" bash -c \"$SUITE_CMD\" & tpid=$!\n"
    "trap 'kill -TERM -- \"-$tpid\"; exit 143' TERM\n"
    "rc=0; wait \"$tpid\" || rc=$?\nexit \"$rc\"\n"
)


def rule_pattern(text: str) -> str | None:
    """The one `grep -Eq '<pattern>'` of the `id: changes` step in main's a11y.yml, else None (fail closed)."""
    lines = text.splitlines()
    starts = [i for i, row in enumerate(lines) if row.strip() == "id: changes"]
    if len(starts) != 1:
        return None
    step = []
    for row in lines[starts[0] + 1:]:
        if row.lstrip().startswith("- name:"):
            break
        step.append(row)
    hits = re.findall(r"grep -Eq '([^']+)'", "\n".join(step))
    return hits[0] if len(hits) == 1 else None


def needs_suites(root: Path, base: str, head: str) -> bool:
    """False only when main's rule was read and a successful `main...head` diff has no path it matches (grep exit 1);
    an empty base, an unreadable rule, a failed show, diff or grep (exit 2) runs the suites (D-6028)."""
    if not base or not head:
        return True
    try:
        rule = subprocess.run(["git", "show", f"{base}:{RULE_PATH}"], cwd=root, capture_output=True, text=True, timeout=30)
        pattern = rule_pattern(rule.stdout) if rule.returncode == 0 else None
        if not pattern:
            return True
        diff = subprocess.run(["git", "diff", "--no-renames", "--name-only", f"{base}...{head}"], cwd=root,
                              capture_output=True, timeout=30)
        if diff.returncode != 0:
            return True
        return subprocess.run(["grep", "-Eq", "--", pattern], input=diff.stdout, timeout=30).returncode != 1
    except (OSError, subprocess.SubprocessError):
        return True


def child_env(root: Path) -> dict[str, str]:
    """The suites' environment: the session's without SMOKE_DROPPED_ENV (the job's GitHub, OIDC and Claude tokens:
    tests/e2e/webserver.ts hands its environment to the app's binaries), as Ci runs them (D-6101)."""
    kept = {k: v for k, v in os.environ.items() if k not in SMOKE_DROPPED_ENV}
    kept.setdefault("CARGO_TARGET_DIR", str(root / "target"))
    return {**kept, "CI": "true", "SQLX_OFFLINE": "true", "RUNNER_PREHANDIN": str(RUNNER_ROOT / "scripts" / "prehandin.sh")}


def verdict(code: int, text: str) -> tuple[str, list[str]]:
    """A suite's verdict and its failing spec names from its exit status and log."""
    lines = text.splitlines()
    first = next((i for i, row in enumerate(lines) if FAILED_LINE.match(row)), None)
    if first is not None:
        return "red", sorted({m for row in lines[first + 1:] for m in SPEC.findall(row)})
    if code in (124, 137):
        return "timeout", []
    if code == 0:
        return ("flaky" if any(FLAKY_LINE.match(row) for row in lines) else "green"), []
    return "unavailable", []  # no test verdict: the set-up, the build, the migrations or a server did not start


def run_suite(name: str, tree: Path, out: Path, env: dict[str, str], left: int) -> dict[str, Any]:
    """One suite in `tree`, its output to `out/<name>.log`; killed with its process group past `left` seconds."""
    log = out / f"{name}.log"
    with log.open("wb") as sink:
        proc = subprocess.Popen(["bash", "-c", SETUP], cwd=tree, env={**env, "SUITE_LEFT": str(left), "SUITE_CMD": COMMANDS[name]},
                                stdin=subprocess.DEVNULL, stdout=sink, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            code = proc.wait(timeout=left + 60)
        except subprocess.TimeoutExpired:
            end_tree(proc.pid)
            proc.wait()
            code = 124
        except BaseException:  # a stop's SIGTERM (`main`'s handler): the suite's whole tree goes before the child does
            end_tree(proc.pid)
            raise
    rows = log.read_text(encoding="utf-8", errors="replace").splitlines()
    found, specs = ("unavailable", []) if code == UNSET else verdict(code, "\n".join(rows))
    why = _redact_gate_row(next((r for r in reversed(rows) if r.strip()), ""))[:EXCERPT_WIDTH]
    return {"verdict": found, "specs": specs, **({} if found in ("green", "red") else {"why": why})}


def _stat(pid: int) -> tuple[str, int] | None:
    """A process's state letter and parent pid from /proc, None once it is gone."""
    try:
        fields = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8").rsplit(")", 1)[1].split()
    except (OSError, IndexError):
        return None
    return fields[0], int(fields[1])


def tree_pids(root: int) -> set[int]:
    """`root` and every live descendant, wherever its session or group (GNU timeout, Playwright's servers)."""
    parents = {int(e.name): got[1] for e in Path("/proc").iterdir() if e.name.isdigit() and (got := _stat(int(e.name)))}
    found, todo = {root}, [root]
    while todo:
        at = todo.pop()
        kids = [pid for pid, parent in parents.items() if parent == at and pid not in found]
        found.update(kids)
        todo += kids
    return found


def end_tree(root: int) -> None:
    """SIGTERM to `root`'s tree (taken before any dies, so a reparented one is still known), up to 5 s, then SIGKILL."""
    seen: set[int] = set()
    for sig in (signal.SIGTERM, signal.SIGKILL):
        seen |= tree_pids(root)
        for pid in seen:
            try:
                os.kill(pid, sig)
            except OSError:
                pass
        for _ in range(50 if sig == signal.SIGTERM else 0):
            if all((_stat(pid) or ("Z", 0))[0] in "ZX" for pid in seen):
                break
            SLEEP(0.1)


def _on_term(signum: int, frame: Any) -> None:
    """A stop's SIGTERM: leave through `run_suite`'s and `child`'s cleanup (the suite's tree, the worktree)."""
    raise SystemExit(128 + signum)


def child(head: str, out: Path, root: Path, names: list[str]) -> int:
    """The detached run: a detached worktree of `head`, each named suite in turn, `out/result.json` after each."""
    tree, results, deadline = out / "tree", {}, CLOCK() + LIMIT
    added = subprocess.run(["git", "worktree", "add", "--detach", str(tree), head], cwd=root, capture_output=True, text=True)
    try:
        for name in names:
            left = int(deadline - CLOCK())
            if added.returncode != 0:
                results[name] = {"verdict": "unavailable", "specs": [], "why": added.stderr.strip()[-300:]}
            else:
                results[name] = run_suite(name, tree, out, child_env(root), left) if left > 60 else {"verdict": "timeout", "specs": []}
            (out / "result.json").write_text(json.dumps(results), encoding="utf-8")
    finally:
        subprocess.run(["git", "worktree", "remove", "--force", str(tree)], cwd=root, capture_output=True)
    (out / "result.json").write_text(json.dumps({**results, "done": True}), encoding="utf-8")
    return 0


def launch(record: dict[str, Any], root: Path, head: str, names: list[str]) -> None:
    """Start the child detached (its own session) and keep its run in `record` and in BASE/BG for `stop`."""
    out = BASE / f"{job_id() or 'local'}-{head[:12]}-{uuid.uuid4().hex[:8]}"
    out.mkdir(parents=True, exist_ok=True)
    with (out / "child.log").open("wb") as sink:
        proc = subprocess.Popen([sys.executable, "-m", "runner.handin_suites", "--head", head, "--out", str(out),
                                 "--root", str(root), *names], cwd=RUNNER_ROOT, env=child_env(root),
                                stdin=subprocess.DEVNULL, stdout=sink, stderr=subprocess.STDOUT, start_new_session=True)
    record.update(head=head, run=names, out=str(out), pid=proc.pid, job=job_id(), started=CLOCK(), running=True)
    (BASE / BG).write_text(json.dumps({"job": job_id(), "pid": proc.pid}), encoding="utf-8")


def stop(pid: int | None = None) -> str:
    """Stop this job's suites child: SIGTERM to its process group (its handler ends the suite's tree and removes the
    worktree), up to 10 s, then SIGKILL; `pid` None reads BASE/BG (the workflow's step before the cache save).
    Returns "stopped" or "none"."""
    if pid is None:
        try:
            bg = json.loads((BASE / BG).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return "none"
        pid = bg.get("pid") if isinstance(bg, dict) and bg.get("job") == job_id() and isinstance(bg.get("pid"), int) else None
    if pid is None or not ALIVE(pid):
        return "none"
    for sig in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(pid, sig)
        except (ProcessLookupError, PermissionError):
            break
        for _ in range(10 if sig == signal.SIGTERM else 0):
            if not ALIVE(pid):
                break
            SLEEP(1)
    (BASE / BG).unlink(missing_ok=True)
    return "stopped"


def read_result(record: dict[str, Any]) -> dict[str, Any]:
    """The child's `result.json`, {} while it has written none."""
    try:
        found = json.loads((Path(record["out"]) / "result.json").read_text(encoding="utf-8"))
    except (OSError, ValueError, KeyError):
        return {}
    return found if isinstance(found, dict) else {}


def settle_run(record: dict[str, Any], timed_out: bool) -> None:
    """Keep each run suite's verdict, with the head's SHA, in `record["results"]`; a suite with none is `timeout`
    after LIMIT, else `unavailable` (the child ended without one). The run is over."""
    found = read_result(record)
    results = record.setdefault("results", {})
    for name in record.get("run", []):
        got = found.get(name) if isinstance(found.get(name), dict) else {"verdict": "timeout" if timed_out else "unavailable", "specs": []}
        results[name] = {"sha": record["head"], "verdict": got.get("verdict"), "specs": got.get("specs") or [],
                         **({"why": got["why"]} if got.get("why") else {})}
    record.update(running=False, pid=None)


def wait(record: dict[str, Any]) -> bool:
    """Wait up to WAIT seconds for the running child; True once its run is settled (done, ended or past LIMIT)."""
    end = CLOCK() + WAIT
    while True:
        if read_result(record).get("done") or not ALIVE(int(record["pid"])):
            settle_run(record, timed_out=False)
            return True
        if CLOCK() - float(record["started"]) >= LIMIT:
            stop(int(record["pid"]))
            settle_run(record, timed_out=True)
            return True
        if CLOCK() >= end:
            return False
        SLEEP(POLL)


def to_run(record: dict[str, Any], root: Path, base: Callable[[], str], head: str) -> list[str]:
    """The suites a new head runs: none when main's rule does not match it, else each without a finished non-red
    result on an earlier head of this attempt (Fable: an earlier green is not rerun after a fix commit)."""
    if not needs_suites(root, base(), head):
        return []
    done = record.get("results") or {}
    return [name for name in SUITES if done.get(name, {}).get("verdict") in (None, "red")]


def answer(record: dict[str, Any], root: Path, base: Callable[[], str], head: str) -> tuple[str, str]:
    """`--suites` and `--after`'s step for `head`, `record` (the hand-off's `suites`) updated in place: PENDING while
    the run goes on, HELD for a first red, FAILED for any red once the fix round was used (`fix_used`, D-6103), DONE
    with each verdict, NONE when no suite applies."""
    if record.get("running") and record.get("head") != head:  # an earlier head's run: dropped, never a verdict
        stop(int(record["pid"]))
        record.update(running=False, pid=None, run=[])
    if record.get("head") != head:
        names = to_run(record, root, base, head)
        if names:
            launch(record, root, head, names)
        else:
            record.update(head=head, run=[])
    if record.get("running") and not wait(record):
        return PENDING, f"{PENDING_LOG} on {head[:12]}: {', '.join(record['run'])} (D-6028)"
    return verdicts(record, head)


def verdicts(record: dict[str, Any], head: str) -> tuple[str, str]:
    """The answer from the kept results of `head` (see `answer`)."""
    results = record.get("results") or {}
    reds = [name for name in SUITES if results.get(name, {}).get("verdict") == "red" and results[name].get("sha") == head]
    if reds:
        status = FAILED if record.get("fix_used") else HELD
        record["fix_used"] = True
        return status, red_text(record, head, reds)
    if not results:
        return NONE, f"no hand-in suite on {head[:12]}: main's E2e/Ally rule matches no changed path"
    rows = [f"{name}: {r.get('verdict')} on {str(r.get('sha'))[:12]}" + (f" ({r['why']})" if r.get("why") else "")
            for name, r in results.items()]
    return DONE, f"hand-in suites on {head[:12]}: " + "; ".join(rows) + " (only `Ci` and `Ally` decide the head)"


def red_text(record: dict[str, Any], head: str, reds: list[str]) -> str:
    """The red suites' failing spec names and each one's last TAIL log rows, every row through `_redact_gate_row`."""
    parts = [f"{RED_LOG} on {head[:12]}: {', '.join(reds)} (D-6028)"]
    for name in reds:
        specs = [_redact_gate_row(s)[:EXCERPT_WIDTH] for s in record["results"][name].get("specs", [])]
        parts.append(f"{name} failing specs: {', '.join(specs) or 'none named'}")
        try:
            text = (Path(record["out"]) / f"{name}.log").read_text(encoding="utf-8", errors="replace")
        except (OSError, KeyError):
            text = ""
        parts += [_redact_gate_row(row)[:EXCERPT_WIDTH] for row in text.splitlines()[-TAIL:]]
    return "\n".join(parts)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="python3 -m runner.handin_suites")
    ap.add_argument("--head", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--root", type=Path, required=True)
    ap.add_argument("suites", nargs="+", choices=SUITES)
    args = ap.parse_args(argv)
    signal.signal(signal.SIGTERM, _on_term)
    return child(args.head, args.out, args.root, args.suites)


if __name__ == "__main__":
    sys.exit(main())
