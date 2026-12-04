"""The gate's merge wait (D-500, D-6053, D-6061, T902), standard library only.

`.github/workflows/backup-runner.yml`'s wait step asks this module every 15 seconds whether the backup job
runs now, keeps waiting for the task's auto-merge, or is skipped. An open pull request that is `dirty` (a
conflict) or `behind` main cannot merge until the runner's update merge or resync moves it, so the gate runs
at once instead of holding the full fifteen minutes. Anything unexpected waits; the step's cap still runs.

Command line: `python3 -m runner.merge_wait CONCLUSION STATE MERGED MERGEABLE_STATE` prints the answer.
"""

from __future__ import annotations

import sys

RUN_NOW = ("dirty", "behind")


def decision(conclusion: str, state: str, merged: str, mergeable_state: str) -> str:
    """Answers `run`, `wait` or `skip` for one round of the gate's merge wait (D-500, D-6053, D-6061).

    A cancelled check run is `skip` (superseded by a newer push, D-5554); any other non-success `run`.
    A merged or closed pull request is `run`; an open one `run` on `dirty` or `behind`, else `wait`
    (`unknown`, `blocked`, `clean`, `unstable`, empty or any other value).
    """
    if conclusion == "cancelled":
        return "skip"
    if conclusion != "success":
        return "run"
    if merged == "true" or state == "closed":
        return "run"
    if state == "open" and mergeable_state in RUN_NOW:
        return "run"
    return "wait"


def main(argv: list[str]) -> int:
    """Prints `decision` for exactly four arguments and returns 0; any other count prints nothing, returns 2."""
    if len(argv) != 4:
        return 2
    print(decision(*argv))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
