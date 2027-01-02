"""Validator for kit/tasks.json, the build task graph (kit step K6).

Checks that every task is well formed; dependencies exist and form no cycle;
every requirement in docs/spec/ (read with scripts/trace_spec.py), every
test-design entry (TD-...) and every end-to-end journey is covered by a task;
owned paths stay out of protected paths unless the task is a harness task;
no two tasks that can run in either order own the same path; each task fits
its size budget; models are full IDs from the file's `models` map (Fable, when
named there, counts as Opus, D-4761); money, privacy, security and
recovery tasks (and every harness task) have an Opus reviewer; reads, decisions
and citations resolve; and the owner gates sit where BUILD_BRIEF.md section 6
puts them. Plan change P-1 (D-485) adds: build and harness tasks name tests or an
acceptance line (V1); every "killed by" test of a named mutant in
docs/test-design.md section 4 is owned by an ancestor of the task that writes the
mutant (V3); the coverage, twin and end-to-end harness come before the code they
guard (V4); a goal never just repeats its title (V5); the owner of a cargo-mutants
rules file has an Opus reviewer (V6); a task reads the spec file of every
requirement it names (V7); and migration numbers rise in the runner's serial order
(V9). Prints counts; exits 1 on any error.

Usage: python3 scripts/validate_tasks.py [--root REPO_ROOT] [--tasks PATH]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter
from dataclasses import dataclass, field
from functools import partial
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import trace_spec  # sibling script, imported after its folder is on the path
from check_file_size import overflow_folders

from task_schema import (
    TASKS_FILE, TEST_DESIGN, TASK_ID, SLUG, TD_ROW, DECISION_ID, CITE, MODELS, OPUS, HAIKU, SONNET, REVIEWERS,
    FABLE_KEY, MODEL_ID, EFFORTS, TYPES, UNCOVERED_TYPES, AREAS, OPUS_REVIEW_AREAS, STAGES, CHECKS, PROTECTED,
    KIT_OUTPUTS, SENSITIVE_PREFIXES, FORBIDDEN, CRATE_MODULES, TEST_CRATES, ALLOWED_SHARED, JOURNEYS,
    GATE_KINDS, GATE_WAITS, CONDITIONAL_GATE, EXACT_GATE, PRE_WAR_GAMES_REVIEW, WAR_GAMES_PATHS, NO_DEPENDENTS,
    TWILIO_SANDBOX_PATH, MAX_OWNS, MAX_FILES, MAX_DIR_FILES, SONNET_TRIAL_CAP, MAX_LINES, MAX_CONTEXT_PCT,
    MAX_HARNESS_CONTEXT_PCT, MAX_CLEANUP_CONTEXT_PCT, CONTEXT_LIMIT_HISTORY, CONTEXT_LIMIT_WHOLE_DOC,
    MAX_HISTORY_CONTEXT_PCT, MAX_REQUIREMENTS, MAX_TESTS, NON_BUILD_LIMITS, OPTIONAL_KEYS, MUTANT_RULE_MODULES,
    MUTANTS_FILE, COVERAGE_FLOOR, COVERED_CODE, TWIN_GATE, TWIN_WORKFLOW, E2E_HARNESS, MIGRATION, TD_RANGE,
    TD_TOKEN, MUTANT_OVERRIDE, REQUIRED_KEYS, Task, Models, plan_models, trial_ids, check_sonnet_trial, Graph,
    where, check_shape, check_identity, derived_areas, check_areas, check_models, check_gate_fields,
    check_coverage_fields, check_done_defined, check_goal, check_deletes, check_rules_reviewer, overlaps,
)


# Phase 2 work tasks needing no vendor account; they may run before the account checkpoint (D-7165, D-7271, D-7308)
BEFORE_ACCOUNTS = frozenset(
    {"T236", "T299", "T394", "T498", "T499", "T508", "T511", "T513", "T537", "T551"}
    | {"T552", "T628", "T632", "T685", "T975", "T976", "T977", "T978", "T980", "T985"}
    | {"T1000", "T1006"}
    | {f"T{n}" for n in range(1090, 1157)} | {"T1165", "T1183", "T1191", "T1192", "T1193", "T1194"} | {f"T{n}" for n in (*range(1197, 1219), *range(1220, 1276), *range(1284, 1286), 1293, *range(1287, 1293), *range(1295, 1308), 1309, 1310, *range(1311, 1320))}  # the war-games fixes, their retest, the check on the fix packs and the rebuilt Dec 27 packs (D-7730, D-7731, D-7732, D-7748, D-7749, D-7752, D-7755) and three runner tasks (D-7756)
)
# The one-merge old-name sweep (D-7316): skips check_size's file, line, owned-path and context limits and
# check_ownership; check_rename_sweep keeps it a harness task, Opus-reviewed, before the account checkpoint
RENAME_SWEEP = frozenset({"T1010"})


def context_limit(task: Task) -> int:
    """The most of the context window a task may fill, by type (D-1036)."""
    if task["id"] in CONTEXT_LIMIT_HISTORY or task["id"] in CONTEXT_LIMIT_WHOLE_DOC:
        return MAX_HISTORY_CONTEXT_PCT
    return {"harness": MAX_HARNESS_CONTEXT_PCT, "cleanup": MAX_CLEANUP_CONTEXT_PCT}.get(task["type"], MAX_CONTEXT_PCT)


def check_size(task: Task, models: Models = Models()) -> list[str]:
    """The task fits the size budget: few files, few lines, a small slice of context."""
    errors: list[str] = []
    budget = task["budget"]
    files, lines, ctx = budget.get("files"), budget.get("lines"), budget.get("context_pct")
    if not all(isinstance(v, int) and not isinstance(v, bool) for v in (files, lines, ctx)):
        return [f"{where(task)}: budget needs integer files, lines and context_pct"]
    assert isinstance(files, int) and isinstance(lines, int) and isinstance(ctx, int)
    room = overflow_folders(task["owns"])  # room for an owned file to grow, not counted as a path (D-7627)
    owned = [p for p in task["owns"] if p not in room]
    has_dir = any(p.endswith("/") for p in owned)
    build = task["type"] == "build"
    max_files = MAX_FILES if build else NON_BUILD_LIMITS["files"]
    sized = () if task["id"] in RENAME_SWEEP else (  # the sweep's waiver (D-7316)
        (len(owned), MAX_OWNS if build else NON_BUILD_LIMITS["owns"], "owned paths"),
        (files, MAX_DIR_FILES if has_dir else max_files, "budget files"),
        (lines, MAX_LINES if build else NON_BUILD_LIMITS["lines"], "budget lines"),
        (ctx, context_limit(task), "budget context_pct"),
    )
    limits = sized + (
        (len(task["requirements"]), MAX_REQUIREMENTS if build else NON_BUILD_LIMITS["requirements"], "requirements"),
        (len(task["tests"]), MAX_TESTS, "tests"),
    )
    errors += [
        f"{where(task)}: {name} {value} over the limit of {limit}"
        for value, limit, name in limits
        if value > limit
    ]
    if task["type"] != "gate" and not has_dir and files != len(owned):
        errors.append(
            f"{where(task)}: budget files {files} does not match"
            f" the {len(owned)} owned files"
        )
    if has_dir and task["type"] not in ("cleanup", "harness"):
        errors.append(f"{where(task)}: only cleanup and harness tasks may own a directory")
    if (has_dir or room) and task["reviewer_model"] not in models.opus:
        errors.append(f"{where(task)}: a task owning a directory needs an Opus reviewer")
    return errors


def check_task(task: Task, models: Models = Models()) -> list[str]:
    """All per-task checks; the shape check runs first because the rest rely on it. `models`: the
    tasks file's (plan_models, D-4761)."""
    errors = check_shape(task)
    if errors:
        return errors
    for check in (
        check_identity,
        check_areas,
        partial(check_models, models=models),
        partial(check_size, models=models),
        check_gate_fields,
        check_coverage_fields,
        check_done_defined,
        check_goal,
        check_deletes,
        partial(check_rules_reviewer, models=models),
    ):
        errors += check(task)
    return errors


def build_graph(tasks: list[Task]) -> tuple[Graph, list[str]]:
    """Index tasks; check IDs are unique, deps exist and the graph has no cycle."""
    graph = Graph(tasks)
    errors: list[str] = []
    for task in tasks:
        if task["id"] in graph.by_id:
            errors.append(f"{where(task)}: duplicate id")
        graph.by_id[task["id"]] = task
    slugs = Counter(t["slug"] for t in tasks)
    errors += [f"duplicate slug {s!r}" for s, n in slugs.items() if n > 1]
    for task in tasks:
        for dep in task["deps"]:
            if dep == task["id"]:
                errors.append(f"{where(task)}: depends on itself")
            elif dep not in graph.by_id:
                errors.append(f"{where(task)}: depends on unknown task {dep}")
    if errors:
        return graph, errors
    order, cycle = topo_order(graph)
    if cycle:
        return graph, [f"dependency cycle among {sorted(cycle)}"]
    for tid in order:
        deps = graph.by_id[tid]["deps"]
        graph.ancestors[tid] = set(deps).union(*(graph.ancestors[d] for d in deps))
    return graph, []


def topo_order(graph: Graph) -> tuple[list[str], set[str]]:
    """Kahn's algorithm: an order, or the tasks left on a cycle."""
    indegree = {tid: len(task["deps"]) for tid, task in graph.by_id.items()}
    children: dict[str, list[str]] = {tid: [] for tid in graph.by_id}
    for tid, task in graph.by_id.items():
        for dep in task["deps"]:
            children[dep].append(tid)
    ready = sorted(tid for tid, n in indegree.items() if n == 0)
    order: list[str] = []
    while ready:
        tid = ready.pop(0)
        order.append(tid)
        for child in children[tid]:
            indegree[child] -= 1
            if indegree[child] == 0:
                ready.append(child)
    left = {tid for tid, n in indegree.items() if n > 0}
    return order, left


def check_path_rules(task: Task) -> list[str]:
    """Owned paths are relative, never under sources/, and protected only for harness tasks."""
    errors: list[str] = []
    for path in task["owns"]:
        if path.startswith("/") or ".." in Path(path).parts or not path:
            errors.append(f"{where(task)}: owned path {path!r} must be relative to the repository")
        elif any(path.startswith(f) for f in FORBIDDEN):
            errors.append(f"{where(task)}: owns {path}, but sources/ is read-only")
        elif any(overlaps(path, p) for p in PROTECTED) and task["type"] != "harness":
            errors.append(f"{where(task)}: owns protected path {path} but is not a harness task")
    return errors


def ordered(graph: Graph, a: str, b: str) -> bool:
    return a in graph.ancestors[b] or b in graph.ancestors[a]


def check_ownership(graph: Graph) -> list[str]:
    """No two unordered tasks own a path; only a harness task takes over an earlier task's test.
    A RENAME_SWEEP task is left out: it changes every crate in one merge (D-7316)."""
    errors: list[str] = []
    owners = [
        (t["id"], p)
        for t in graph.tasks
        if t["id"] not in RENAME_SWEEP
        for p in t["owns"]
        if p not in ALLOWED_SHARED
    ]
    for i, (tid_a, path_a) in enumerate(owners):
        for tid_b, path_b in owners[i + 1 :]:
            if tid_a == tid_b or not overlaps(path_a, path_b):
                continue
            if not ordered(graph, tid_a, tid_b):
                errors.append(
                    f"{tid_a} and {tid_b} can run in either order but both own {path_a} / {path_b}"
                )
            elif path_a.startswith("tests/") and path_b.startswith("tests/"):
                later = tid_b if tid_a in graph.ancestors[tid_b] else tid_a
                if graph.by_id[later]["type"] != "harness":
                    errors.append(
                        f"{later}: changes test {path_b} owned by an earlier task;"
                        " only a harness task may"
                    )
    return errors


def from_kit(path: str) -> bool:
    """A directory entry covers what it contains; a file entry only itself."""
    return any(
        (k.endswith("/") and (path.startswith(k) or path == k.rstrip("/"))) or path == k
        for k in KIT_OUTPUTS
    )


def read_known(root: Path, graph: Graph, task: Task, path: str) -> bool:
    """A read path exists, is made by the kit (K7 to K9), or is owned by an ancestor task."""
    if (root / path).exists() or from_kit(path):
        return True
    return any(
        overlaps(path, p) for a in graph.ancestors[task["id"]] for p in graph.by_id[a]["owns"]
    )


def check_reads(root: Path, graph: Graph) -> list[str]:
    return [
        f"{where(task)}: reads {path}, which doesn't exist and no earlier task makes"
        for task in graph.tasks
        for path in task["reads"]
        if not read_known(root, graph, task, path)
    ]


def td_entries(root: Path) -> list[str]:
    path = root / TEST_DESIGN
    if not path.is_file():
        return []
    lines = path.read_text(encoding="utf-8").splitlines()
    return [m.group("id") for line in lines if (m := TD_ROW.match(line))]


def td_covers(root: Path) -> dict[str, list[str]]:
    """Each test-design row's covered requirement IDs."""
    path = root / TEST_DESIGN
    if not path.is_file():
        return {}
    out: dict[str, list[str]] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        m = TD_ROW.match(line)
        if m:
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            out[m.group("id")] = re.findall(r"\b[A-Z]{2,5}-\d{3}\b", cells[3]) if len(cells) > 3 else []
    return out


def check_row_cases_have_a_builder(root: Path, graph: Graph) -> list[str]:
    """V11 (D-491): a test row's case for requirement R is written by a task that owns R.

    When a task lists a row whose covered requirement R is owned only by tasks that run after it and do
    not share the row, nobody writes R's case: the cold reads found this shape about sixty times. The
    rule passes when R's owner is the task itself, one of its ancestors, or another task that lists the
    same row.
    """
    covers = td_covers(root)
    owners: dict[str, set[str]] = {}
    row_tasks: dict[str, set[str]] = {}
    for task in graph.tasks:
        for r in task["requirements"]:
            owners.setdefault(r, set()).add(task["id"])
        for row in task["tests"]:
            row_tasks.setdefault(row, set()).add(task["id"])
    errors = []
    for task in graph.tasks:
        for row in task["tests"]:
            for r in covers.get(row, []):
                who = owners.get(r)
                if not who or task["id"] in who or who & graph.ancestors[task["id"]] or who & row_tasks[row]:
                    continue
                errors.append(
                    f"{where(task)}: {row} covers {r}, owned only by {sorted(who)}, which run after this task and do not list the row (nobody writes that case; V11)"
                )
    return errors


def check_crate_exists_before_its_files(graph: Graph) -> list[str]:
    """V12 (D-493): a path under `app/<crate>/` is owned only by the crate's manifest owner or a task after it.

    The workspace lists `members = ["app/*"]`, so a directory under `app/` with no `Cargo.toml` fails
    every cargo command for every task that runs until the manifest arrives. The fifth cold read found
    a harness task placing data files under two crates that did not exist yet.
    """
    manifest_owners: dict[str, set[str]] = {}
    for task in graph.tasks:
        for path in task["owns"]:
            m = re.fullmatch(r"app/([a-z_]+)/Cargo\.toml", path)
            if m:
                manifest_owners.setdefault(m.group(1), set()).add(task["id"])
    errors = []
    for task in graph.tasks:
        for path in task["owns"]:
            m = re.match(r"app/([a-z_]+)/", path)
            if not m or path.endswith("Cargo.toml"):
                continue
            crate = m.group(1)
            owners = manifest_owners.get(crate, set())
            if not owners:
                if crate in CRATE_MODULES:
                    errors.append(f"{where(task)}: owns {path} but no task owns app/{crate}/Cargo.toml (V12)")
                continue
            if task["id"] in owners or owners & graph.ancestors[task["id"]]:
                continue
            errors.append(
                f"{where(task)}: owns {path} before {sorted(owners)} create app/{crate}/Cargo.toml (cargo fails on the manifest-less member; V12)"
            )
    return errors


def check_coverage(
    graph: Graph, req_ids: set[str], td_ids: set[str], withdrawn: set[str] = frozenset()
) -> list[str]:
    """Every live requirement, TD entry and journey has a task; tasks name only known, live IDs."""
    errors: list[str] = []
    covered_reqs: set[str] = set()
    covered_tests: set[str] = set()
    for task in graph.tasks:
        covered_reqs.update(task["requirements"])
        covered_tests.update(task["tests"])
        errors += [
            f"{where(task)}: unknown requirement {r}"
            for r in task["requirements"]
            if r not in req_ids and r not in withdrawn
        ]
        errors += [
            f"{where(task)}: withdrawn requirement {r} (drop it from the task, D-479)"
            for r in task["requirements"]
            if r in withdrawn
        ]
        errors += [
            f"{where(task)}: unknown test entry {t}"
            for t in task["tests"]
            if t not in td_ids and t not in JOURNEYS
        ]
    errors += [f"requirement {r} is covered by no task" for r in sorted(req_ids - covered_reqs)]
    errors += [f"test entry {t} is covered by no task" for t in sorted(td_ids - covered_tests)]
    errors += [f"journey {j} is covered by no task" for j in JOURNEYS if j not in covered_tests]
    return errors


def check_references(root: Path, graph: Graph) -> list[str]:
    """Decisions exist in docs/decisions.md; citations point at a non-blank repository line."""
    known = trace_spec.known_decisions(root)
    cache: dict[str, list[str] | None] = {}
    errors: list[str] = []
    for task in graph.tasks:
        for ref in task["decisions"]:
            if not DECISION_ID.match(ref) or ref not in known:
                errors.append(f"{where(task)}: decision {ref} is not in docs/decisions.md")
        for cite in task["cites"]:
            match = CITE.match(cite)
            if match is None:
                errors.append(f"{where(task)}: citation {cite!r} is not path:LINE")
                continue
            problem = trace_spec.check_citation(
                root, trace_spec.Citation(match["path"], int(match["line"])), cache
            )
            if problem:
                errors.append(f"{where(task)}: citation {problem}")
    return errors


def check_spec_reads(graph: Graph, req_files: dict[str, str]) -> list[str]:
    """V7: a task reads the spec file of every requirement it names."""
    return [
        f"{where(task)}: names {req} but does not read {req_files[req]}"
        for task in graph.tasks
        for req in task["requirements"]
        if req in req_files and req_files[req] not in task["reads"]
    ]


def expand_tds(cell: str) -> list[str]:
    """TD IDs in a table cell, with 'TD-CON-01 to TD-CON-06' expanded."""
    found: list[str] = []
    for prefix, start, end in TD_RANGE.findall(cell):
        found += [f"{prefix}{n:02d}" for n in range(int(start), int(end) + 1)]
    return found + [t for t in TD_TOKEN.findall(TD_RANGE.sub("", cell)) if t not in found]


def mutant_rows(root: Path) -> list[tuple[str, str, str]]:
    """(rule, mutants cell, killed-by cell) for each row of docs/test-design.md section 4."""
    path = root / TEST_DESIGN
    if not path.is_file():
        return []
    rows: list[tuple[str, str, str]] = []
    in_section = False
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            in_section = line.startswith("## 4.")
        if in_section and line.startswith("| **"):
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) >= 3:
                rule = re.sub(r"\(.*?\)", "", cells[0]).replace("*", "").strip().lower()
                rows.append((rule, cells[1], cells[2]))
    return rows


def killer_problem(graph: Graph, td: str, mutant_task: str) -> str | None:
    owners = [t["id"] for t in graph.tasks if td in t["tests"]]
    allowed = graph.ancestors.get(mutant_task, set())
    if any(o in allowed for o in owners):
        return None
    return f"{td} kills a named mutant of {mutant_task} but no ancestor of {mutant_task} owns it (owners: {owners})"


def check_mutant_killers(root: Path, graph: Graph) -> list[str]:
    """V3: every 'killed by' test is owned by an ancestor of the task that writes the mutant."""
    writers = [t for t in graph.tasks if MUTANTS_FILE in t["owns"]]
    errors: list[str] = []
    for rule, mutants, killers in mutant_rows(root):
        task = next((t for t in writers if rule in t["title"].lower()), None)
        if task is None:
            errors.append(f"test-design section 4: no task owning {MUTANTS_FILE} names '{rule}' in its title")
            continue
        overrides = {m["td"]: m["task"] for m in MUTANT_OVERRIDE.finditer(mutants)}
        for td in dict.fromkeys([*expand_tds(killers), *overrides]):
            owner = overrides.get(td, task["id"])
            problem = killer_problem(graph, td, owner) if owner in graph.by_id else f"{td}: unknown task {owner}"
            if problem:
                errors.append(f"test-design section 4 ({rule}): {problem}")
    return errors


def owners_of(graph: Graph, path: str, harness_only: bool = False) -> list[str]:
    return [
        t["id"]
        for t in graph.tasks
        if any(overlaps(path, p) for p in t["owns"]) and (t["type"] == "harness" or not harness_only)
    ]


def check_harness_order(graph: Graph) -> list[str]:
    """V4: the coverage gate precedes vault, licensing and money code; the twin gate precedes twin work;
    the twin workflow and the end-to-end harness exist."""
    errors: list[str] = []
    floors = set(owners_of(graph, COVERAGE_FLOOR, harness_only=True))
    for task in graph.tasks:
        guarded = [p for p in task["owns"] if not p.endswith("/") and p.startswith(COVERED_CODE)]
        if guarded and not floors & graph.ancestors[task["id"]]:
            errors.append(f"{where(task)}: owns {guarded[0]} but no harness task owning {COVERAGE_FLOOR} comes first")
    gates = set(owners_of(graph, TWIN_GATE))
    for task in graph.tasks:
        if not any(overlaps(p, "twin/") for p in task["owns"]):
            continue
        root_gate = task["id"] in gates and not gates & graph.ancestors[task["id"]]
        if not root_gate and not gates & graph.ancestors[task["id"]]:
            errors.append(f"{where(task)}: changes twin/ before the task owning {TWIN_GATE}")
    if not owners_of(graph, TWIN_WORKFLOW):
        errors.append(f"no task owns {TWIN_WORKFLOW}, so Twin never becomes the gate")
    e2e = [t for t in graph.tasks if t["type"] == "harness" and all(p in t["owns"] for p in E2E_HARNESS)]
    if not e2e:
        errors.append(f"no harness task owns {' and '.join(E2E_HARNESS)} (the e2e and Ally harness)")
    return errors


def serial_order(tasks: list[Task]) -> list[Task]:
    """The order a one-at-a-time runner meets the tasks: the first task in file order whose deps are done."""
    done: set[str] = set()
    order: list[Task] = []
    left = list(tasks)
    while left:
        nxt = next((t for t in left if set(t["deps"]) <= done), None)
        if nxt is None:
            break
        order.append(nxt)
        done.add(nxt["id"])
        left.remove(nxt)
    return order


def check_migration_order(root: Path, graph: Graph) -> list[str]:
    """V9: migration numbers rise in the runner's serial order, so a later task never adds a lower number.

    A migration already on disk keeps its number; only a queued one is asked to move (D-7613)."""
    errors: list[str] = []
    highest, highest_by = -1, ""
    for task in serial_order(graph.tasks):
        for path in task["owns"]:
            match = MIGRATION.match(path)
            if not match:
                continue
            number = int(match["number"])
            if number <= highest and (root / path).is_file():
                continue
            if number <= highest:
                errors.append(
                    f"{where(task)}: migration {path} is numbered at or below {highest:04d}"
                    f" ({highest_by}), which runs earlier; number migrations by serial position"
                )
            else:
                highest, highest_by = number, task["id"]
    return errors


def check_migration_free(root: Path, graph: Graph) -> list[str]:
    """V9: a migration still to be written has a number no file on disk uses, above every one no task owns.

    Fixes merged outside the plan take the next number, so without this a queued task ends up with a taken
    number, or with one that runs before a table change it was written after (D-7613)."""
    owned = {path: where(task) for task in graph.tasks for path in task["owns"] if MIGRATION.match(path)}
    on_disk = {f"migrations/{p.name}": int(p.name[:4]) for p in (root / "migrations").glob("[0-9]*_*.sql")}
    outside = max((n for path, n in on_disk.items() if path not in owned), default=-1)
    taken = {number: path for path, number in on_disk.items()}
    errors: list[str] = []
    for path, who in owned.items():
        number = int(path.removeprefix("migrations/")[:4])
        if path in on_disk:
            continue
        if number in taken:
            errors.append(f"{who}: migration {path} has the number of {taken[number]}; move the queued ones up in a plan change")
        elif number < outside:
            errors.append(
                f"{who}: migration {path} would run before {taken[outside]}, which no task owns; give that file the next"
                " free number below the queued ones, or move the queued ones up in a plan change"
            )
    return errors


def gates_by_kind(graph: Graph) -> tuple[dict[str, str], list[str]]:
    kinds: dict[str, str] = {}
    errors: list[str] = []
    for task in graph.tasks:
        if task["type"] != "gate":
            continue
        kind = task["gate"]["kind"]
        if kind in kinds:
            errors.append(f"{where(task)}: second gate of kind {kind}")
        kinds[kind] = task["id"]
    errors += [f"no gate of kind {k}" for k in GATE_KINDS if k not in kinds]
    return kinds, errors


def check_gate_order(graph: Graph) -> list[str]:
    """Gates sit where BUILD_BRIEF.md section 6 and section 16 put them."""
    kinds, errors = gates_by_kind(graph)
    if errors:
        return errors
    checkpoint, finished = kinds["account-checkpoint"], kinds["finished"]
    for task in graph.tasks:
        tid, is_work = task["id"], task["type"] != "gate"
        if task["phase"] == 1 and tid not in graph.ancestors[checkpoint]:
            errors.append(f"{where(task)}: Phase 1 task must finish before the account checkpoint")
        waived = tid in BEFORE_ACCOUNTS
        if task["phase"] == 2 and is_work and not waived and checkpoint not in graph.ancestors[tid]:
            errors.append(f"{where(task)}: Phase 2 task must come after the account checkpoint")
        if task["phase"] == 2 and is_work and tid not in graph.ancestors[finished]:
            errors.append(f"{where(task)}: Phase 2 task must finish before 'Finished'")
    must_follow = (
        ("stage-0.5-go", "account-checkpoint"),
        ("real-texts-casey-phone", "account-checkpoint"),
        ("war-games-go", "account-checkpoint"),
        ("finished", "war-games-go"),
        ("gate-b", "finished"),
        ("gate-c", "gate-b"),
        ("gate-c", "finished"),
        ("first-live-charge", "gate-c"),
    )
    for later, earlier in must_follow:
        if kinds[earlier] not in graph.ancestors[kinds[later]]:
            errors.append(f"gate {later} must come after gate {earlier}")
    return errors + check_before_accounts(graph) + check_gate_dependents(graph, kinds)


def check_before_accounts(graph: Graph) -> list[str]:
    """Every BEFORE_ACCOUNTS entry is a Phase 2 work task in the graph (D-7165)."""
    return [
        f"{tid}: BEFORE_ACCOUNTS entry is not a Phase 2 work task in the graph (D-7165)"
        for tid in sorted(BEFORE_ACCOUNTS)
        if tid not in graph.by_id
        or graph.by_id[tid]["type"] == "gate"
        or graph.by_id[tid]["phase"] != 2
    ]


def check_rename_sweep(graph: Graph, models: Models = Models()) -> list[str]:
    """Every RENAME_SWEEP entry in the graph is a harness task at stage checkpoint with an Opus reviewer,
    ahead of the account checkpoint (D-7316); an entry not yet in the graph passes."""
    checkpoint = gates_by_kind(graph)[0].get("account-checkpoint")
    return [
        f"{tid}: RENAME_SWEEP entry must be a harness task at stage checkpoint with an Opus reviewer"
        " before the account checkpoint (D-7316)"
        for tid in sorted(RENAME_SWEEP)
        if tid in graph.by_id
        and (
            graph.by_id[tid]["type"] != "harness"
            or graph.by_id[tid]["stage"] != "checkpoint"
            or graph.by_id[tid]["reviewer_model"] not in models.opus
            or checkpoint is None
            or tid not in graph.ancestors[checkpoint]
        )
    ]


def check_gate_dependents(graph: Graph, kinds: dict[str, str]) -> list[str]:
    """Nothing waits on the page go or the first charge; only Gate C waits on Gate B;
    the real-texts question comes after the Twilio sandbox task (D-116)."""
    errors: list[str] = []
    for task in graph.tasks:
        for kind in NO_DEPENDENTS:
            if kinds[kind] in task["deps"]:
                errors.append(f"{where(task)}: nothing may depend on gate {kind}")
        if kinds["gate-b"] in task["deps"] and task["id"] != kinds["gate-c"]:
            errors.append(f"{where(task)}: only gate-c may depend on gate-b")
    sandbox = [t["id"] for t in graph.tasks if TWILIO_SANDBOX_PATH in t["owns"]]
    texts = kinds[CONDITIONAL_GATE]
    if not any(s in graph.ancestors[texts] for s in sandbox):
        errors.append(
            f"gate {CONDITIONAL_GATE} must come after the task owning {TWILIO_SANDBOX_PATH}"
        )
    return errors + check_war_games_gate(graph, kinds[EXACT_GATE])


def check_war_games_gate(graph: Graph, gate: str) -> list[str]:
    """The war-games gate follows the pre-war-games review, and every war-games task follows the gate (D-1473)."""
    review = [t["id"] for t in graph.tasks if PRE_WAR_GAMES_REVIEW in t["owns"]]
    errors = [] if any(r in graph.ancestors[gate] for r in review) else [
        f"gate {EXACT_GATE} must come after the task owning {PRE_WAR_GAMES_REVIEW}"
    ]
    games = [t for t in graph.tasks if any(path.startswith(WAR_GAMES_PATHS) for path in t["owns"])]
    if not games:
        errors.append(f"no task owns a war-games path ({', '.join(WAR_GAMES_PATHS)}) for gate {EXACT_GATE} to hold")
    for task in games:
        if gate not in graph.ancestors[task["id"]]:
            errors.append(f"{where(task)}: a war-games task must come after gate {EXACT_GATE}")
    return errors


def check_stage_order(graph: Graph) -> list[str]:
    """No task depends on a task from a later stage."""
    rank = {stage: i for i, stage in enumerate(STAGES)}
    errors: list[str] = []
    for task in graph.tasks:
        for dep in task["deps"]:
            if rank[graph.by_id[dep]["stage"]] > rank[task["stage"]]:
                errors.append(f"{where(task)}: depends on {dep} from a later stage")
    expected_phase = {
        "1": 1,
        "2": 1,
        "3": 1,
        "4": 1,
        "5": 1,
        "checkpoint": 0,
        "0.5": 0,
        "6": 2,
        "7": 2,
    }
    errors += [
        f"{where(t)}: stage {t['stage']} is phase {expected_phase[t['stage']]}"
        for t in graph.tasks
        if t["phase"] != expected_phase[t["stage"]]
    ]
    return errors


def check_file_header(data: dict[str, Any]) -> list[str]:
    """The file's own lists agree with the constants this script enforces."""
    errors: list[str] = []
    if data.get("schema") != 1:
        errors.append("tasks file: schema must be 1")
    if not set(data.get("protected_paths", [])) >= set(PROTECTED):
        errors.append("tasks file: protected_paths must list every protected path")
    if not set(data.get("shared_paths", [])) <= ALLOWED_SHARED:
        errors.append(f"tasks file: shared_paths may only be {sorted(ALLOWED_SHARED)}")
    if data.get("kit_outputs") != list(KIT_OUTPUTS):
        errors.append(f"tasks file: kit_outputs must be exactly {list(KIT_OUTPUTS)}")
    if not isinstance(data.get("tasks"), list) or not data["tasks"]:
        errors.append("tasks file: 'tasks' must be a non-empty list")
    raw = data.get("models", {})
    if not isinstance(raw, dict) or not all(isinstance(v, str) and MODEL_ID.match(v) for v in raw.values()):
        errors.append("tasks file: 'models' must map each name to a full model ID")
    return errors + check_sonnet_trial(data)


@dataclass
class Report:
    tasks: list[Task]
    requirements: int
    td_entries: int
    errors: list[str]


def load(path: Path) -> tuple[dict[str, Any] | None, str | None]:
    if not path.is_file():
        return None, f"tasks file not found: {path}"
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        return None, f"tasks file is not valid JSON: {exc}"
    if not isinstance(data, dict):
        return None, "tasks file must hold a JSON object"
    return data, None


def check_codes_first(graph: Graph) -> list[str]:
    """T1184 settles where codes go, so every task that sends one waits for it (D-7730)."""
    after = [i for i in ("T1033", "T1035", "T1055", "T1061") if i in graph.ancestors and "T1184" not in graph.ancestors[i]]
    return [f"T1184 must come before {i} (D-7730)" for i in after]


def run(root: Path, tasks_path: Path | None = None) -> Report:
    """Load the task file and run every check."""
    data, problem = load(tasks_path or root / TASKS_FILE)
    if data is None:
        return Report([], 0, 0, [problem or "unreadable tasks file"])
    errors = check_file_header(data)
    if errors:
        return Report([], 0, 0, errors)
    tasks: list[Task] = [t if isinstance(t, dict) else {"id": "?"} for t in data["tasks"]]
    models = plan_models(data)
    for task in tasks:
        errors += check_task(task, models)
    if errors:
        return Report(tasks, 0, 0, errors)
    graph, graph_errors = build_graph(tasks)
    if graph_errors:
        return Report(tasks, 0, 0, graph_errors)
    spec = trace_spec.run(root)
    withdrawn = {r.req_id for r in spec.requirements if r.text.startswith("Withdrawn")}
    req_ids = {r.req_id for r in spec.requirements} - withdrawn
    td_ids = set(td_entries(root))
    errors += [f"spec: {e}" for e in spec.errors]
    errors += [e for t in tasks for e in check_path_rules(t)]
    errors += check_ownership(graph) + check_reads(root, graph)
    errors += check_coverage(graph, req_ids, td_ids, withdrawn) + check_references(root, graph)
    errors += check_gate_order(graph) + check_stage_order(graph) + check_rename_sweep(graph, models)
    req_files = {r.req_id: r.spec_file for r in spec.requirements}
    errors += check_spec_reads(graph, req_files) + check_mutant_killers(root, graph)
    errors += check_harness_order(graph) + check_migration_order(root, graph) + check_migration_free(root, graph)
    errors += check_row_cases_have_a_builder(root, graph) + check_crate_exists_before_its_files(graph) + check_codes_first(graph)
    return Report(tasks, len(req_ids), len(td_ids), errors)


def format_counts(report: Report) -> list[str]:
    tasks = report.tasks
    lines = [f"Tasks: {len(tasks)}"]
    for label, key in (("By type", "type"), ("By stage", "stage"), ("By model", "model")):
        counts = Counter(str(t.get(key)) for t in tasks)
        lines.append(f"{label}: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    opus_reviews = sum(1 for t in tasks if t.get("reviewer_model") == OPUS)
    lines.append(f"Opus reviewer: {opus_reviews}")
    lines.append(f"Requirements in docs/spec: {report.requirements}")
    lines.append(f"Test-design entries: {report.td_entries}")
    lines.append(f"Errors: {len(report.errors)}")
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0] if __doc__ else None)
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="repository root (default: the parent of scripts/)",
    )
    parser.add_argument(
        "--tasks", type=Path, default=None, help="task file (default: ROOT/kit/tasks.json)"
    )
    args = parser.parse_args(argv)
    report = run(args.root, args.tasks)
    for line in format_counts(report):
        print(line)
    for error in report.errors:
        print(f"ERROR {error}", file=sys.stderr)
    return 1 if report.errors else 0


if __name__ == "__main__":
    sys.exit(main())
