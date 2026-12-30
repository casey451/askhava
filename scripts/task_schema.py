"""Task plan schema, model selection, and per-task field validation."""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any


TASKS_FILE = Path("kit/tasks.json")
TEST_DESIGN = Path("docs/test-design.md")
TASK_ID = re.compile(r"^T\d{3,4}$")
SLUG = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
TD_ROW = re.compile(r"^\| (?P<id>TD-[A-Z0-9]+-\d{2}) \|")
DECISION_ID = re.compile(r"^D-\d{3,}$")
CITE = re.compile(r"^(?P<path>[^\s:]+):(?P<line>\d+)$")

MODELS = frozenset({"claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-5-5"})
OPUS = "claude-opus-5-5"
HAIKU = "claude-haiku-5-5"
SONNET = "claude-sonnet-5-5"
REVIEWERS = frozenset({"claude-sonnet-5-5", OPUS})
FABLE_KEY = "fable"  # the `models` key naming Fable, an Opus-class model wherever a rule asks for Opus (D-4761)
MODEL_ID = re.compile(r"^claude-[a-z]+(-[0-9]+)+$")
EFFORTS = frozenset({"low", "medium", "high"})
TYPES = frozenset({"build", "harness", "docs", "cleanup", "audit", "gate"})
UNCOVERED_TYPES = frozenset({"cleanup", "gate"})
AREAS = frozenset(
    {
        "money",
        "privacy",
        "security",
        "recovery",
        "licensing",
        "compliance",
        "accessibility",
        "docs",
        "harness",
    }
)
OPUS_REVIEW_AREAS = frozenset({"money", "privacy", "security", "recovery"})
STAGES = ("1", "2", "3", "4", "5", "checkpoint", "0.5", "6", "7")
CHECKS = ("Ci", "Twin", "Ally")

# Fixed here, not read from the file, so the task file can't loosen them.
PROTECTED = (
    ".github/",
    ".claude/",
    "runner/",
    "stand_ins/",
    "sources/",
    "twin/",
    "tests/twin/",
    "tests/mutation/",
    "tests/test_trace_spec.py",
    "tests/test_check_catalog.py",
    "scripts/validate_tasks.py",
    "scripts/trace_spec.py",
    "tests/test_validate_tasks.py",
    "kit/layers.json",  # the machine-readable layer table (D-479)
    "kit/allowed_crates.txt",  # the approved-crate list (D-479)
)
# Paths K7 to K9 create; a task may read them before any task in this file makes them.
KIT_OUTPUTS = (
    "kit/prompts/",
    "runner/",
    "stand_ins/",
    "twin/",
    "tests/twin/",
    "tests/mutation/",
    "tests/contract/",
    "tests/coverage_floor.json",
    "Cargo.lock",
)
# Owned paths that make a task money, privacy, security or recovery work, whatever it declares.
SENSITIVE_PREFIXES = {
    "app/payments/": "money",
    "app/privacy/": "privacy",
    "app/picks/": "privacy",
    "app/portals/": "security",
    "app/core/": "security",
    "app/adapters/": "security",
    "app/recovery/": "recovery",
}
FORBIDDEN = ("sources/",)
# Crate manifests are shared: a module or test crate gains a path dependency when a later task needs it (D-453).
CRATE_MODULES = (
    "core",
    "ops",
    "adapters",
    "catalog",
    "privacy",
    "ai",
    "messaging",
    "payments",
    "licensing",
    "businesses",
    "jobs",
    "calls",
    "quotes",
    "picks",
    "intake",
    "recovery",
    "portals",
    "site",
    "server",
)
TEST_CRATES = ("integration", "security", "recovery", "fixtures")  # unit and property tests are in-crate (D-481)
ALLOWED_SHARED = frozenset(
    {
        "docs/architecture.md",
        "docs/architecture/",  # the part files D-6022 split out of docs/architecture.md, a prefix as `.sqlx/` is (D-6022)
        "docs/decisions.md",
        "docs/for-casey-review.md",
        "app/server/src/main.rs",
        "app/server/src/bin/worker.rs",  # the claim loop (T013) and the SIGTERM drain (T019) edit the worker binary T009 created (D-491)
        # the composition, split out of the server crate's lib.rs, which every task may add routes and handlers to (D-7624)
        "app/server/src/registry.rs",
        "app/server/src/registry_calls.rs",
        "app/server/src/registry_emails.rs",
        "app/server/src/registry_licensing.rs",
        "app/server/src/registry_notices.rs",
        "app/server/src/registry_pictures.rs",
        "app/server/src/registry_purges.rs",
        "app/server/src/registry_recovery.rs",
        "app/server/src/registry_texts.rs",
        "app/server/src/router.rs",
        "app/server/src/router/pages.rs",
        "app/server/src/router/parts.rs",
        "app/server/src/startup_parts.rs",
        "Cargo.toml",
        "Cargo.lock",
        ".sqlx/",
        "package.json",
        "package-lock.json",
        "kit/plan.lock",  # the blueprint fingerprint, rewritten by any PR that changes a locked file (D-479)
        "app/core/src/settings.rs",  # typed settings: T011 creates it, each later task adds its own keys (D-493)
        "app/core/src/settings/keys.rs",  # the key names and defaults, split out of settings.rs (D-7621)
        "app/core/src/settings/parse.rs",  # the value checks, split out of settings.rs (D-7621)
        "tests/a11y/fixtures.ts",  # the Ally page-state registry until T267 moves it out (D-1772); dropped after T267 (D-1788)
        "tests/a11y/page_states.ts",  # the Ally page-state registry after T267: a task adding a GET route appends its PAGE_STATES entry (D-1788)
    }
    | {f"app/{m}/Cargo.toml" for m in CRATE_MODULES}
    | {f"app/{m}/CLAUDE.md" for m in CRATE_MODULES}  # crate docs any task updates (D-473)
    | {f"app/{m}/src/tests/mod.rs" for m in CRATE_MODULES}  # in-crate test module list, one `mod` line per task (D-481)
    | {f"app/{m}/src/lib.rs" for m in CRATE_MODULES}  # hand-written module list, one `mod` line per task (D-481, D-484)
    | {f"app/{m}/src/api.rs" for m in CRATE_MODULES}  # each task adds its own public functions (D-484)
    | {f"tests/{layer}/Cargo.toml" for layer in TEST_CRATES}
    | {f"app/{m}/sqlx.toml" for m in CRATE_MODULES}  # query-macro type overrides, added by a module's first database task (D-488)
    | {f"app/{m}/askama.toml" for m in CRATE_MODULES}  # template `dirs` pointing at the shared layout, added by a crate's first template task (D-491)
    | {f"app/{m}/src/status.rs" for m in CRATE_MODULES}  # the crate's status enums; each task adds its own (SEC-031, D-491)
    | {"app/messaging/templates/en.json", "app/messaging/templates/es.json"}  # every texting task adds only its own keys (D-491)
    | {"kit/prompts/"}  # regenerated by any task that changes a pasted sentence (D-491)
    | {f"tests/{layer}/sqlx.toml" for layer in TEST_CRATES}
)
JOURNEYS = ("J1", "J2", "J3", "J4")
GATE_KINDS = (
    "account-checkpoint",
    "stage-0.5-go",
    "real-texts-casey-phone",
    "war-games-go",
    "finished",
    "gate-b",
    "gate-c",
    "first-live-charge",
)
# Whether each gate waits for Casey (BUILD_BRIEF.md:546-553; war-games-go is Casey's added stop, D-1339, D-1473).
# Only the real-texts gate is conditional; only the war-games gate clears on its exact phrase alone.
GATE_WAITS = {
    "account-checkpoint": True,
    "stage-0.5-go": True,
    "real-texts-casey-phone": True,
    "war-games-go": True,
    "finished": False,
    "gate-b": True,
    "gate-c": True,
    "first-live-charge": True,
}
CONDITIONAL_GATE = "real-texts-casey-phone"
# The war games wait for Casey's decision on the pre-war-games review's P0 items (D-1339): the gate follows
# the task owning the review, every war-games task follows the gate, and only a reply that is exactly the
# phrase clears it, so a reply naming items to build never starts the war games (D-1473).
EXACT_GATE = "war-games-go"
PRE_WAR_GAMES_REVIEW = "docs/reviews/pre-war-games-review.md"
WAR_GAMES_PATHS = ("wargames/", "tests/wargames/", "docs/phase2/war-games.md")  # a war-games task owns one
NO_DEPENDENTS = ("stage-0.5-go", "first-live-charge")
TWILIO_SANDBOX_PATH = "app/adapters/src/twilio_sms.rs"
MAX_OWNS = 10  # P-1 (D-485): one session's work; was 14 (D-119)
MAX_FILES = 10
MAX_DIR_FILES = 14  # a cleanup or harness task owning a directory; the runner holds its diff to budget.files
SONNET_TRIAL_CAP = 3  # task IDs a `sonnet_trial` may list (D-5981)
MAX_LINES = 600  # was 800 (D-119)
# budget.context_pct is derived from bytes by scripts/gen_prompts.py. The limits sit where the re-measured
# tasks are (D-1036; were 20 and 30, D-485): build, docs and audit tasks reach 39, so 45.
MAX_CONTEXT_PCT = 45
# A harness task edits existing tooling it must read whole (its owned files count in full), so it may use
# up to 50% (D-1036).
MAX_HARNESS_CONTEXT_PCT = 50
# A cleanup task's owned directories count nothing (it sweeps them), but T126 reads the whole twin for its
# chaos run (D-1036).
MAX_CLEANUP_CONTEXT_PCT = 65
# Harness tasks finished before D-1036 that edited the twin's two largest files whole (63 to 69%); their
# measured budgets are history, stored honestly under a limit of their own rather than trimmed (D-1036).
# T170 finished (October 30) reading the whole brief at 51% of the window; its record is history too (D-1350).
CONTEXT_LIMIT_HISTORY = frozenset({"T005", "T006", "T007", "T170"})
# T511 owns docs/test-design.md (about 514 KB) and compacts it in place, so the whole file counts (about 65%
# alone, 70% with its prompt and read); it alone may use the history limit (PF-GROK-4).
CONTEXT_LIMIT_WHOLE_DOC = frozenset({"T511"})
MAX_HISTORY_CONTEXT_PCT = 75
MAX_REQUIREMENTS = 12  # was 25 (D-119)
MAX_TESTS = 6
# Harness, docs, audit and cleanup work keeps the D-119 limits; the P-1 limits above bind build tasks,
# the ones a single worker session writes application code for (D-485).
NON_BUILD_LIMITS = {"owns": 14, "files": 14, "lines": 800, "requirements": 25}
OPTIONAL_KEYS: dict[str, type] = {"acceptance": str, "gate": dict, "deletes": list}
# cargo-mutants targets (docs/test-design.md section 4): their owners need an Opus reviewer (V6).
MUTANT_RULE_MODULES = ("payments", "catalog", "licensing", "quotes", "messaging", "intake")
MUTANTS_FILE = "tests/mutation/mutants.toml"
COVERAGE_FLOOR = "tests/coverage_floor.json"
COVERED_CODE = ("app/privacy/", "app/licensing/", "app/payments/")
TWIN_GATE = "twin/gate.py"
TWIN_WORKFLOW = ".github/workflows/twin.yml"
E2E_HARNESS = (".github/workflows/a11y.yml", "tests/e2e/playwright.config.ts")
MIGRATION = re.compile(r"^migrations/(?P<number>\d{4})_[a-z0-9_]+\.sql$")
TD_RANGE = re.compile(r"(TD-[A-Z0-9]+-)(\d{2}) to TD-[A-Z0-9]+-(\d{2})")
TD_TOKEN = re.compile(r"TD-[A-Z0-9]+-\d{2}")
MUTANT_OVERRIDE = re.compile(r"killed by (?P<td>TD-[A-Z0-9]+-\d{2}), owned by (?P<task>T\d{3,4})(?!\d)")

REQUIRED_KEYS: dict[str, type | tuple[type, ...]] = {
    "id": str,
    "slug": str,
    "title": str,
    "goal": str,
    "type": str,
    "phase": int,
    "stage": str,
    "module": (str, type(None)),
    "deps": list,
    "model": (str, type(None)),
    "effort": (str, type(None)),
    "reviewer_model": (str, type(None)),
    "review_areas": list,
    "owns": list,
    "reads": list,
    "requirements": list,
    "tests": list,
    "decisions": list,
    "cites": list,
    "budget": dict,
    "checks": list,
    "branch": (str, type(None)),
    "prompt": (str, type(None)),
}

Task = dict[str, Any]


@dataclass(frozen=True)
class Models:
    """The full model IDs a task may name: every value of the file's `models` map (D-4761), the fixed three
    without one. `opus` holds the Opus-class IDs: Opus and the map's Fable entry, if any."""

    ids: frozenset[str] = MODELS
    opus: frozenset[str] = frozenset({OPUS})
    trial: frozenset[str] = frozenset()  # `sonnet_trial` task IDs (D-5981)
    sonnet: str = SONNET  # the Sonnet ID a trial task must name (D-5981)


def plan_models(data: dict[str, Any]) -> Models:
    """The Models of a tasks file; the fixed three when it has no `models` map or no full ID in it."""
    raw = data.get("models")
    if not isinstance(raw, dict):
        return Models(trial=trial_ids(data))
    ids = frozenset(v for v in raw.values() if isinstance(v, str) and MODEL_ID.match(v))
    fable = raw.get(FABLE_KEY)
    sonnet = raw.get("sonnet") if raw.get("sonnet") in ids else SONNET
    opus = frozenset({OPUS} | ({fable} if fable in ids else set()))
    return Models(ids or MODELS, opus, trial_ids(data), str(sonnet))


def trial_ids(data: dict[str, Any]) -> frozenset[str]:
    """The task IDs of a well-formed `sonnet_trial` (D-5981); none when it is missing or malformed."""
    trial = data.get("sonnet_trial")
    tasks = trial.get("tasks") if isinstance(trial, dict) else None
    if not isinstance(tasks, list) or not all(isinstance(t, str) for t in tasks):
        return frozenset()
    return frozenset(tasks)


def check_sonnet_trial(data: dict[str, Any]) -> list[str]:
    """D-5981: an optional `sonnet_trial` names its decision and at most SONNET_TRIAL_CAP task IDs."""
    trial = data.get("sonnet_trial")
    if trial is None:
        return []
    tasks = trial.get("tasks") if isinstance(trial, dict) else None
    ok = (
        isinstance(trial, dict)
        and isinstance(trial.get("decision"), str)
        and DECISION_ID.match(trial["decision"]) is not None
        and isinstance(tasks, list)
        and all(isinstance(t, str) for t in tasks)
        and len(tasks) <= SONNET_TRIAL_CAP
    )
    if ok:
        return []
    return [f"tasks file: 'sonnet_trial' must be {{decision: D-###, tasks: at most {SONNET_TRIAL_CAP} task IDs}}"]


@dataclass
class Graph:
    tasks: list[Task]
    by_id: dict[str, Task] = field(default_factory=dict)
    ancestors: dict[str, set[str]] = field(default_factory=dict)


def where(task: Task) -> str:
    return f"{task.get('id', '?')} ({task.get('slug', '?')})"


def check_shape(task: Task) -> list[str]:
    """Every key present with the right JSON type."""
    errors = [
        f"{where(task)}: '{key}' missing or not {kind}"
        for key, kind in REQUIRED_KEYS.items()
        if not isinstance(task.get(key), kind) or isinstance(task.get(key), bool)
    ]
    errors += [
        f"{where(task)}: '{key}' must be {kind.__name__}"
        for key, kind in OPTIONAL_KEYS.items()
        if key in task and not isinstance(task[key], kind)
    ]
    for key in (
        "deps",
        "review_areas",
        "owns",
        "reads",
        "requirements",
        "tests",
        "decisions",
        "cites",
        "checks",
        "deletes",
    ):
        if isinstance(task.get(key), list) and not all(isinstance(v, str) for v in task[key]):
            errors.append(f"{where(task)}: '{key}' must list strings")
    return errors


def check_identity(task: Task) -> list[str]:
    """ID, slug, type, stage, branch and prompt follow the conventions."""
    tid, slug = task["id"], task["slug"]
    errors: list[str] = []
    if not TASK_ID.match(tid):
        errors.append(f"{where(task)}: id must look like T001")
    if not SLUG.match(slug):
        errors.append(f"{where(task)}: slug must be lower-case words joined by hyphens")
    if task["type"] not in TYPES:
        errors.append(f"{where(task)}: unknown type {task['type']!r}")
    if task["stage"] not in STAGES:
        errors.append(f"{where(task)}: unknown stage {task['stage']!r}")
    is_gate = task["type"] == "gate"
    branch = None if is_gate else f"claude/task/{tid}-{slug}"
    prompt = None if is_gate else f"kit/prompts/{tid}.md"
    if task["branch"] != branch:
        errors.append(f"{where(task)}: branch must be {branch!r}")
    if task["prompt"] != prompt:
        errors.append(f"{where(task)}: prompt must be {prompt!r}")
    return errors


def derived_areas(task: Task) -> set[str]:
    """Sensitive areas implied by the owned paths (a directory implies all it contains)."""
    return {
        area
        for path in task["owns"]
        for prefix, area in SENSITIVE_PREFIXES.items()
        if overlaps(path, prefix)
    }


def check_areas(task: Task) -> list[str]:
    """Review areas are known and include every area the owned paths imply."""
    errors: list[str] = []
    derived = derived_areas(task)
    unknown = sorted((set(task["review_areas"]) | derived) - AREAS)
    if unknown:
        errors.append(f"{where(task)}: unknown review areas {unknown}")
    missing = sorted(derived - set(task["review_areas"]))
    if missing:
        errors.append(f"{where(task)}: review_areas must include {missing} (from owned paths)")
    return errors


def check_models(task: Task, models: Models = Models()) -> list[str]:
    """Full model IDs (`models.ids`); Opus-class (`models.opus`, Fable included, D-4761) for money, privacy,
    security and recovery work; effort rules."""
    errors: list[str] = []
    areas = set(task["review_areas"]) | derived_areas(task)
    if task["type"] == "gate":
        if task["model"] or task["effort"] or task["reviewer_model"]:
            errors.append(f"{where(task)}: a gate runs no model")
        return errors
    if task["model"] not in models.ids:
        errors.append(f"{where(task)}: model {task['model']!r} is not a full model ID")
    if task["reviewer_model"] not in REVIEWERS | models.opus:
        errors.append(
            f"{where(task)}: reviewer_model {task['reviewer_model']!r} is not Sonnet or Opus"
        )
    if task["effort"] not in EFFORTS:
        errors.append(f"{where(task)}: effort {task['effort']!r} is not low, medium or high")
    needs_opus = areas & OPUS_REVIEW_AREAS or task["type"] == "harness"
    if needs_opus and task["reviewer_model"] not in models.opus:
        errors.append(
            f"{where(task)}: money, privacy, security, recovery and harness tasks"
            " need an Opus reviewer"
        )
    # The Opus *model* is required for money, privacy, security and recovery application code
    # (owned paths under the sensitive prefixes); docs, harness, audit and test-only work in those
    # areas needs the Opus *reviewer* above, and Sonnet may write it (D-483 narrows BUILD_BRIEF.md:498).
    owns_app_code = any(
        o.startswith(("app/", "migrations/")) and "/src/tests/" not in o for o in task["owns"]
    )
    writes_sensitive_code = task["type"] == "build" and owns_app_code and bool(
        derived_areas(task) or areas & OPUS_REVIEW_AREAS
    )
    # D-5981: a listed trial task may run on Sonnet (the map's ID), only with an Opus reviewer.
    trial = task["id"] in models.trial and task["model"] == models.sonnet and task["reviewer_model"] in models.opus
    if writes_sensitive_code and task["model"] not in models.opus and not trial:
        errors.append(
            f"{where(task)}: money, privacy, security and recovery application code"
            " runs on Opus (BUILD_BRIEF.md:498); test-only, docs and harness work in those areas may"
            " run on Sonnet with an Opus reviewer (D-483)"
        )
    if task["effort"] == "high" and task["model"] not in models.opus:
        errors.append(f"{where(task)}: high effort is only for Opus tasks")
    if task["model"] == HAIKU and areas & OPUS_REVIEW_AREAS:
        errors.append(f"{where(task)}: Haiku may not do money, privacy, security or recovery work")
    return errors


def check_gate_fields(task: Task) -> list[str]:
    """Gates own nothing and carry their kind; work tasks pass all three required checks."""
    if task["type"] != "gate":
        missing = [c for c in CHECKS if c not in task["checks"]]
        extra = "gate" in task
        work = [f"{where(task)}: checks must include {missing}"] if missing else []
        return work + ([f"{where(task)}: only a gate task has 'gate'"] if extra else [])
    gate = task.get("gate")
    if not isinstance(gate, dict) or gate.get("kind") not in GATE_KINDS:
        return [f"{where(task)}: a gate needs 'gate.kind', one of {list(GATE_KINDS)}"]
    kind = gate["kind"]
    errors: list[str] = []
    if gate.get("waits_on_owner") is not GATE_WAITS[kind]:
        errors.append(f"{where(task)}: gate {kind} must have waits_on_owner {GATE_WAITS[kind]}")
    if gate.get("conditional", False) is not (kind == CONDITIONAL_GATE):
        errors.append(f"{where(task)}: only gate {CONDITIONAL_GATE} is conditional, and it must be")
    if gate.get("exact", False) is not (kind == EXACT_GATE):
        errors.append(f"{where(task)}: only gate {EXACT_GATE} clears on its exact phrase, and it must")
    if task["owns"] or task["checks"]:
        errors.append(f"{where(task)}: a gate owns no paths and runs no checks")
    return errors


def check_coverage_fields(task: Task) -> list[str]:
    """Each task says why it exists: requirements, tests, decisions or citations."""
    if task["type"] in UNCOVERED_TYPES:
        return [] if task["goal"].strip() else [f"{where(task)}: goal is empty"]
    if task["type"] == "build" and not (task["requirements"] or task["tests"]):
        return [f"{where(task)}: a build task must cover at least one requirement or test entry"]
    if not (task["requirements"] or task["tests"] or task["decisions"] or task["cites"]):
        return [f"{where(task)}: names no requirement, test, decision or citation"]
    return []


def check_done_defined(task: Task) -> list[str]:
    """V1: a build or harness task names its tests or says in 'acceptance' what done means."""
    if task["type"] not in ("build", "harness") or task["tests"]:
        return []
    if str(task.get("acceptance", "")).strip():
        return []
    return [f"{where(task)}: a {task['type']} task with no tests needs an 'acceptance' line"]


def check_goal(task: Task) -> list[str]:
    """V5: the goal says what done looks like; a copy of the title says nothing."""
    if task["goal"].strip() == task["title"].strip():
        return [f"{where(task)}: goal repeats the title; write what done looks like"]
    return []


def check_deletes(task: Task) -> list[str]:
    """D-2922: each file a task lists under the optional 'deletes' (files its goal removes from main, so
    scripts/plan_health.py and the runner's owned-file check do not call their absence a gap) is one of
    its own owned files, never a folder."""
    return [
        f"{where(task)}: deletes {path}, which is not one of its owned files"
        for path in task.get("deletes", [])
        if path.endswith("/") or path not in task["owns"]
    ]


def check_rules_reviewer(task: Task, models: Models = Models()) -> list[str]:
    """V6: the owner of a cargo-mutants rules file has an Opus reviewer."""
    targets = [f"app/{m}/src/rules.rs" for m in MUTANT_RULE_MODULES]
    owned = [t for t in targets if any(overlaps(t, p) for p in task["owns"])]
    if owned and task["type"] != "gate" and task["reviewer_model"] not in models.opus:
        return [f"{where(task)}: owns {owned[0]}, a cargo-mutants target, and needs an Opus reviewer"]
    return []


def overlaps(a: str, b: str) -> bool:
    """Same path, or one is a directory (ending in '/') that contains the other."""
    if a == b:
        return True
    return (a.endswith("/") and b.startswith(a)) or (b.endswith("/") and a.startswith(b))
