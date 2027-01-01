#!/usr/bin/env python3
"""The proven-parent pass of `Ci` (D-4281, T638): may a `changes` step of `.github/workflows/ci.yml` set a
compile flag that D-489's rule set true back to false, because the same job already passed on a commit whose
compiled inputs for that job are byte-identical?

Usage (inside a `changes` step, after the rule ran): `python3 -I scripts/ci_proven.py --job <job name> --flag
<rust|npm|run> --step-script "$0"`. `$0` is the file the runner wrote the step's script to, so the rule is read
from the very `grep -Eq '<rule>' ... && <flag>=true` the step just ran, never from a second copy.

Candidates: C = HEAD^1, and on a `claude/task/T###-` branch every tip of a `claude/train/T###-<12 hex>` ref of the
same task (the merge train, D-4281, T640: the runner's update merge X of this head's reviewed commit with the turn
holder's head), listed with `git ls-remote` and fetched with `git fetch --no-tags --depth=1`, the job token in an
`http.extraheader` set through git's environment, never in a URL or argv. A listing error, or a malformed name,
drops only train candidates; a failed fetch drops only that one. A train tip needs no parent relation: rule (3)
compares the job's compiled inputs byte for byte, and its runs are found by SHA as C's are. On a `claude/train/`
ref nothing is proven. The first proven candidate wins.

Proven only when ALL hold for C = HEAD^1: HEAD has exactly two parents and HEAD^2 is on origin/main's
first-parent line (the runner's update merge, `runner/update_merge.py` `commit`); every push run of this
repository's ci.yml on C has the job of that exact name completed with `success` in every attempt, and at least
one such job exists; and `git diff --no-renames C HEAD` touches neither the rule nor `EXTRA`. Anything else,
including any git, HTTP, timeout, JSON or paging doubt, is unproven and the flag stays true.

A second, narrower mode serves the required check `Ally` (D-7647), in the `changes` step of a11y.yml only:
`python3 -I scripts/ci_proven.py --job Ally --identical-tree .github/workflows/a11y.yml`. It reads no rule and no
`EXTRA`, because the trees must be the same: proven only when HEAD has exactly two parents, HEAD^2 is on
origin/main's first-parent line, HEAD^{tree} equals HEAD^1^{tree}, and every push run of that workflow on HEAD^1 has
the job of that exact name completed with `success` in every attempt, at least one such run existing. HEAD^1 is the
only candidate (no train tips), and it proves nothing outside a push run of that workflow itself (GITHUB_EVENT_NAME,
and GITHUB_WORKFLOW_REF, which names the caller under workflow_call), on main or on a `claude/train/` ref.

Prints exactly one line, `proven=<40-hex sha>` or `unproven: <why>`, and always exits 0. Standard library only;
the token (GH_TOKEN) is sent in a header and never printed.
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from collections.abc import Callable
from typing import Any

WORKFLOW = ".github/workflows/ci.yml"
# Inputs of the skippable steps that no job rule names (D-4321 lists each step's inputs): the coverage floor and
# its script (Coverage compares against origin/main), cargo's config and cargo-audit's ignore list (`.cargo/`),
# every workflow (the steps and pins themselves; app/privacy's scrub test reads them), this script, the npm audit
# script, rustfmt's config, and the files the Rust tests read at run time: kit/tasks.json (route_wiring,
# architecture_migrations), the Dockerfile (image_pinned, static_files_route), tests/task_kinds_deferred.json
# (task_registry) and scripts/check_rust_rules.py (status_enums). Every path in a subdirectory of tests/ and every
# Cargo.toml, Cargo.lock, rust-toolchain, clippy.toml and deny.toml anywhere: any workspace member or its manifest
# can be compiled or loaded by a cargo step (cargo reads every member's manifest on any build; E2e's feature-on
# security tests link tests/fixtures/), tsc includes tests/perf/ and E2e axes the pages tests/integration/ writes;
# only the top-level tests/*.py stay outside (pytest runs in the Python job, never skipped). For tsc and eslint: every
# .js/.mjs/.cjs/.ts/.mts/.cts/.jsx/.tsx path anywhere (eslint parses each one its ignores do not drop, e.g. the
# prototype .js under sources/). For every job: scripts/brand.py (stand_ins/ai.py loads it for the short name;
# Rust tests and E2e start the stand-ins).
EXTRA = re.compile(r"^(tests/coverage_floor\.json|scripts/coverage_floor\.py|\.cargo/|\.github/workflows/"
                   r"|scripts/ci_proven\.py|scripts/npm_audit\.py|tests/[^/]+/|\.?rustfmt\.toml"
                   r"|kit/tasks\.json|Dockerfile|tests/task_kinds_deferred\.json|scripts/check_rust_rules\.py"
                   r"|scripts/brand\.py|.*\.[cm]?[jt]sx?\Z"
                   r"|(.*/)?(Cargo\.(toml|lock)|rust-toolchain(\.toml)?|\.?clippy\.toml|deny\.toml)\Z)", re.DOTALL)
TIMEOUT = 10
PER_PAGE = 100
SHA = re.compile(r"^[0-9a-f]{40}$")
TASK_BRANCH = re.compile(r"^claude/task/(T[0-9]+)-")
TRAIN_REF = re.compile(r"^refs/heads/claude/train/(T[0-9]+)-[0-9a-f]{12}\Z")


class Unproven(Exception):
    """Why the flag stays true."""


def git(*args: str, env: dict[str, str] | None = None) -> bytes:
    """Run git in the current directory; any failure is Unproven (git's stderr is never kept)."""
    try:
        done = subprocess.run(["git", *args], capture_output=True, timeout=60, check=False, env=env)
    except (OSError, subprocess.SubprocessError) as err:
        raise Unproven(f"git failed: {type(err).__name__}") from err
    if done.returncode != 0:
        raise Unproven(f"git {args[0]} failed (exit {done.returncode})")
    return done.stdout


def candidate() -> tuple[str, str]:
    """(C = HEAD^1, HEAD) when HEAD is a two-parent merge whose second parent is on main's first-parent line."""
    head, *parents = git("rev-list", "--parents", "-n", "1", "HEAD").decode().split()
    if len(parents) != 2:
        raise Unproven(f"HEAD has {len(parents)} parent(s), not 2")
    main_line = set(git("rev-list", "--first-parent", "origin/main").decode().split())
    if parents[1] not in main_line:
        raise Unproven("HEAD^2 is not on origin/main's first-parent line (or beyond the fetch)")
    if not SHA.match(parents[0]):
        raise Unproven("HEAD^1 is not a full sha")
    return parents[0], head


def rule_of(script: str, flag: str) -> str:
    """The step's own rule for `flag`: the one `grep -Eq '<rule>' ... && <flag>=true` in its script file."""
    try:
        with open(script, encoding="utf-8") as handle:
            text = handle.read()
    except OSError as err:
        raise Unproven(f"cannot read the step script: {type(err).__name__}") from err
    found = re.findall(rf"grep -Eq '([^']+)'\s*&&\s*{re.escape(flag)}=true", text)
    if len(found) != 1:
        raise Unproven(f"{len(found)} rules for {flag} in the step script, not 1")
    return found[0]


def check_diff(parent: str, rule: str) -> None:
    """Unproven when a path changed between C and HEAD matches the job's rule or the extra paths."""
    try:
        pattern = re.compile(rule)
    except re.error as err:
        raise Unproven("the rule does not compile") from err
    out = git("-c", "core.quotepath=off", "diff", "-z", "--no-renames", "--name-only", parent, "HEAD")
    for path in out.decode("utf-8", "surrogateescape").split("\0"):
        if path and pattern.search(path):
            raise Unproven(f"{path!r} changed since C and matches the job's rule")
        if path and EXTRA.search(path):
            raise Unproven(f"{path!r} changed since C and is a proof input")


def get(url: str, token: str) -> dict[str, Any]:
    """One REST call (10 s); any HTTP error, timeout or non-object JSON is Unproven."""
    request = urllib.request.Request(url, headers={
        "Accept": "application/vnd.github+json", "Authorization": f"Bearer {token}",
        "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "ci-proven"})
    try:
        with urllib.request.urlopen(request, timeout=TIMEOUT) as response:
            body = response.read()
    except urllib.error.HTTPError as err:
        raise Unproven(f"HTTP {err.code}") from err
    except (urllib.error.URLError, OSError) as err:
        raise Unproven(f"request failed: {type(err).__name__}") from err
    try:
        data = json.loads(body)
    except ValueError as err:
        raise Unproven("malformed JSON") from err
    if not isinstance(data, dict):
        raise Unproven("malformed JSON")
    return data


def listed(data: dict[str, Any], key: str) -> list[dict[str, Any]]:
    """The items of one page, Unproven when the page may be incomplete or is malformed."""
    items, total = data.get(key), data.get("total_count")
    if not isinstance(items, list) or not isinstance(total, int) or not all(isinstance(i, dict) for i in items):
        raise Unproven("malformed JSON")
    if total != len(items) or len(items) >= PER_PAGE:
        raise Unproven(f"a page of {key} may be incomplete")
    return items


def ours(run: dict[str, Any], workflow_id: Any, repo: str, workflow: str = WORKFLOW) -> bool:
    """A push run of this repository's `workflow` (by id or exact path), from this repository."""
    return ((run.get("workflow_id") == workflow_id or run.get("path") == workflow) and run.get("event") == "push"
            and (run.get("repository") or {}).get("full_name") == repo
            and (run.get("head_repository") or {}).get("full_name") == repo)


def green_jobs(api: str, repo: str, token: str, run: dict[str, Any], job: str, workflow: str = WORKFLOW,
               each_attempt: bool = False) -> int:
    """How many jobs named `job` the run has over every attempt; Unproven unless each one succeeded and, with
    `each_attempt` (D-7647), unless each of the run's attempts has one."""
    if run.get("status") != "completed":
        raise Unproven(f"a {os.path.basename(workflow)} run on C is {run.get('status')}")
    jobs = listed(get(f"{api}/repos/{repo}/actions/runs/{run.get('id')}/jobs?filter=all&per_page={PER_PAGE}",
                      token), "jobs")
    named = [j for j in jobs if j.get("name") == job]
    for item in named:
        if item.get("status") != "completed" or item.get("conclusion") != "success":
            raise Unproven(f"{job} on C is {item.get('status')}/{item.get('conclusion')}")
    attempts = run.get("run_attempt")
    if each_attempt and (not isinstance(attempts, int) or attempts < 1
                         or {j.get("run_attempt") for j in named} != set(range(1, attempts + 1))):
        raise Unproven(f"an attempt of a {os.path.basename(workflow)} run on C has no {job} job")
    return len(named)


def proven_on(api: str, repo: str, token: str, sha: str, job: str, workflow: str = WORKFLOW,
              each_attempt: bool = False) -> None:
    """Unproven unless every push run of `workflow` on `sha` has `job` green and at least one such job exists."""
    name = os.path.basename(workflow)
    workflow_id = get(f"{api}/repos/{repo}/actions/workflows/{name}", token).get("id")
    if not isinstance(workflow_id, int):
        raise Unproven("malformed JSON")
    runs = listed(get(f"{api}/repos/{repo}/actions/runs?head_sha={sha}&per_page={PER_PAGE}", token),
                  "workflow_runs")
    count = 0
    for run in runs:
        if ours(run, workflow_id, repo, workflow):
            if run.get("head_sha") != sha:
                raise Unproven("a run answered for another commit")
            count += green_jobs(api, repo, token, run, job, workflow, each_attempt)
    if count == 0:
        raise Unproven(f"no {job} job in a {name} push run on C")


def git_env(env: dict[str, str]) -> dict[str, str]:
    """This process's environment plus one `http.extraheader` carrying the job token, added through git's
    GIT_CONFIG_COUNT keys so the token is in neither a URL nor argv."""
    out = dict(os.environ)
    count = int(out.get("GIT_CONFIG_COUNT", "0") or "0")
    basic = base64.b64encode(f"x-access-token:{env['GH_TOKEN']}".encode()).decode()
    out.update({"GIT_CONFIG_COUNT": str(count + 1), f"GIT_CONFIG_KEY_{count}": "http.extraheader",
                f"GIT_CONFIG_VALUE_{count}": f"AUTHORIZATION: basic {basic}", "GIT_TERMINAL_PROMPT": "0"})
    return out


def train_tips(env: dict[str, str]) -> tuple[list[tuple[str, str]], str]:
    """([(ref, sha)] of this task's train refs, why none were listed or ""); never raises."""
    task = TASK_BRANCH.match(env.get("GITHUB_REF_NAME", ""))
    if not task:
        return [], ""
    url = f"{env.get('GITHUB_SERVER_URL', 'https://github.com')}/{env['GITHUB_REPOSITORY']}"
    try:
        out = git("ls-remote", url, "refs/heads/claude/train/*", env=git_env(env)).decode()
    except (Unproven, ValueError) as why:
        return [], f"train refs: {why}"
    tips = []
    for line in out.splitlines():
        sha, _, ref = line.partition("\t")
        name = TRAIN_REF.match(ref)
        if SHA.match(sha) and name and name.group(1) == task.group(1):
            tips.append((ref.removeprefix("refs/heads/"), sha))
    return sorted(tips), ""


def judge_train(ref: str, sha: str, rule: str, job: str, env: dict[str, str]) -> None:
    """Unproven unless the train tip, fetched into this shallow clone, proves the job by rules (2) and (3)."""
    url = f"{env.get('GITHUB_SERVER_URL', 'https://github.com')}/{env['GITHUB_REPOSITORY']}"
    try:
        git("fetch", "--no-tags", "--depth=1", url, f"refs/heads/{ref}", env=git_env(env))
    except Unproven as why:
        raise Unproven(f"fetch failed{str(why).partition('failed')[2]}") from why
    git("cat-file", "-e", f"{sha}^{{commit}}")
    check_diff(sha, rule)
    proven_on(env.get("GITHUB_API_URL", "https://api.github.com"), env["GITHUB_REPOSITORY"], env["GH_TOKEN"], sha, job)


def judge_parent(rule: str, job: str, env: dict[str, str]) -> str:
    """C = HEAD^1 when it proves the job by T638's rules (1) to (3)."""
    parent, _head = candidate()
    check_diff(parent, rule)
    proven_on(env.get("GITHUB_API_URL", "https://api.github.com"), env["GITHUB_REPOSITORY"], env["GH_TOKEN"], parent,
              job)
    return parent


def judge(job: str, flag: str, script: str, env: dict[str, str]) -> str:
    """The proven sha; Unproven with every candidate's reason (C's alone when there is no train candidate)."""
    if not env.get("GITHUB_REPOSITORY") or not env.get("GH_TOKEN"):
        raise Unproven("GITHUB_REPOSITORY or GH_TOKEN is not set")
    if env.get("GITHUB_REF_NAME", "").startswith("claude/train/"):
        raise Unproven("a claude/train/ ref proves nothing")
    rule = rule_of(script, flag)
    try:
        return judge_parent(rule, job, env)
    except Unproven as why:
        reasons = [str(why)]
    tips, listing = train_tips(env)
    reasons += [listing] if listing else []
    for ref, sha in tips:
        try:
            judge_train(ref, sha, rule, job, env)
            return sha
        except Unproven as why:
            reasons.append(f"{ref}: {why}")
    raise Unproven("; ".join(reasons))


def judge_tree(job: str, workflow: str, env: dict[str, str]) -> str:
    """HEAD^1 when HEAD is an update merge with the very same tree and `workflow` passed on it (D-7647)."""
    repo, ref = env.get("GITHUB_REPOSITORY"), env.get("GITHUB_REF_NAME", "")
    if not repo or not env.get("GH_TOKEN"):
        raise Unproven("GITHUB_REPOSITORY or GH_TOKEN is not set")
    if env.get("GITHUB_EVENT_NAME") != "push" or not env.get("GITHUB_WORKFLOW_REF", "").startswith(f"{repo}/{workflow}@"):
        raise Unproven(f"not a push run of {os.path.basename(workflow)} itself")
    if ref in ("", "main") or ref.startswith("claude/train/"):
        raise Unproven("main, a claude/train/ ref or an unnamed ref proves nothing")
    parent, head = candidate()
    trees = [git("rev-parse", "--verify", f"{sha}^{{tree}}").decode().strip() for sha in (parent, head)]
    if not SHA.match(trees[0]) or trees[0] != trees[1]:
        raise Unproven("HEAD's tree is not HEAD^1's")
    proven_on(env.get("GITHUB_API_URL", "https://api.github.com"), repo, env["GH_TOKEN"], parent, job, workflow,
              each_attempt=True)
    return parent


def answer(prove: Callable[[], str]) -> str:
    """The one line this script prints."""
    try:
        sha = prove()
    except Unproven as why:
        return f"unproven: {why}"
    except Exception as err:  # noqa: BLE001  # reason: any surprise must leave the flag true, never fail the step
        return f"unproven: unexpected {type(err).__name__}"
    return f"proven={sha}"


def decide(job: str, flag: str, script: str, env: dict[str, str]) -> str:
    """The line for a flag of ci.yml."""
    return answer(lambda: judge(job, flag, script, env))


def decide_tree(job: str, workflow: str, env: dict[str, str]) -> str:
    """The line for a whole job of `workflow` on an identical tree (D-7647)."""
    return answer(lambda: judge_tree(job, workflow, env))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--job", required=True, help="the job's exact name, e.g. Checks")
    parser.add_argument("--flag", help="the flag the step's rule sets: rust, npm or run")
    parser.add_argument("--step-script", help='the step\'s own script file ("$0")')
    parser.add_argument("--identical-tree", metavar="WORKFLOW", help="instead of --flag and --step-script (D-7647)")
    try:
        args = parser.parse_args(argv)
        given = [args.flag is not None, args.step_script is not None]
        if any(given) if args.identical_tree is not None else not all(given):
            parser.error("give --flag and --step-script, or --identical-tree alone")
    except SystemExit:
        print("unproven: bad arguments")
        return 0
    if args.identical_tree is not None:
        print(decide_tree(args.job, args.identical_tree, dict(os.environ)))
    else:
        print(decide(args.job, args.flag, args.step_script, dict(os.environ)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
