"""Generate kit/prompts/T###.md from kit/tasks.json and kit/prompts/TEMPLATE.md (kit step K7).

Every prompt comes from the one template, so they stay consistent. Gate tasks
have no prompt. Each prompt pastes what its task rests on, so a worker never
loads whole documents to find its slice (plan change P-1, D-485):

- the full sentence of every requirement the task names (from docs/spec, read
  through scripts/trace_spec.py), with its file and line;
- the full row of every test-design entry it names, and the text of any
  journey (J1 to J4) from docs/test-design.md section 5;
- the choice of every decision it names: whole sentences from "Choice" up to 450 characters, the
  question left out; a worker greps the log for the whole entry (D-3530);
- the exact text of every cited source line;
- a "Run your tests" block built from the task's owned test files.

`reads` stay as pointers. A goal equal to the title is an error: every task
says what done looks like.

budget.context_pct is derived, never guessed: the bytes of the generated
prompt, of the owned regular files that exist and of the reads that exist,
over a 200k-token window at about 4 bytes per token, rounded up. A spec file,
the test design and the decisions log count only through the lines the prompt
pastes from them; an owned directory counts nothing and an owned file is never
counted twice through a read (D-1036). A read of docs/architecture.md counts
as its section 2 (the crate layout every prompt points to), every section the
prompt itself cites, and the lines that name the task's module (`<module>` or
app/<module>/), not the whole file: it is over 170k bytes and workers read
only section 2 and line ranges (D-1350). A task that owns it counts it whole. Generating writes the value back into
kit/tasks.json.

With --check, nothing is written: the script exits 1 if a prompt is missing,
stale (differs from what the template and the stored task produce) or
orphaned, and prints each prompt's token estimate. The estimate is
recomputed live, so a value that drifted as files appeared is a note for the
next generation: every merge moves some estimates, and a task branch cannot
rewrite kit/tasks.json, so drift never fails Ci. With --check --strict (a
plan-change session, before it commits) a measurement over the task's limit
(scripts/validate_tasks.py context_limit) is a problem, and so is a stored
value more than CONTEXT_DRIFT_POINTS from the measurement (D-1036, D-1075).
Each estimate line also gives the goal's length in characters. A QUEUED task (by kit/state.json
on claude/kit-state, read only with `git show` as scripts/plan_health.py reads it, or --state PATH;
a task the state does not list yet counts as QUEUED) whose goal is over GOAL_CAP_CHARS and longer
than its goal on --base (default the merge base of HEAD and origin/main, so a branch behind main
never counts main's later trims as its own growth, D-6056) fails --check: a plan change may not grow an over-cap
goal and cites earlier decisions by D-id instead. An over-cap goal that did not grow is a WARN line;
when the state or the base cannot be read the cap only reports (D-6020, D-6055).
Generating keeps a stored value that is still within those points and the
limit, so the steady growth of docs/architecture.md, which almost every task
reads, does not rewrite every prompt at each plan change (D-1075).

Usage: python3 scripts/gen_prompts.py [--root REPO_ROOT] [--check [--strict] [--base REF] [--state PATH]]
"""

from __future__ import annotations

import argparse
import json
import math
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path
from string import Template
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import pii_scan  # sibling scripts, imported after their folder is on the path
import trace_spec
import validate_tasks
from check_file_size import CEILINGS, LIMIT, overflow_folders

TASKS_FILE = Path("kit/tasks.json")
TEMPLATE_FILE = Path("kit/prompts/TEMPLATE.md")
PROMPTS_DIR = Path("kit/prompts")
TEST_DESIGN = Path("docs/test-design.md")
DECISIONS = Path("docs/decisions.md")
NONE_NOTE = "none for this task"
INTRO = "_intro"  # the section 5 paragraph before the journeys: setup and the closing checks
WINDOW_TOKENS = 200_000
BYTES_PER_TOKEN = 4
CONTEXT_DRIFT_POINTS = 3  # how far a stored context_pct may sit from its measurement (D-1075)
DECISION_CHOICE_CHARS = 450  # whole sentences of a decision's choice pasted into a prompt (D-3530)
CHOICE_START = re.compile(r"\bChoice\b")
PART_HEAD = re.compile(r"\*\*\(\d+\)[^*]*\*\*")  # a multi-part choice's "**(n) T###.**" heading (D-3530)
SENTENCE_END = re.compile(r"(?<=[.!?])\s+(?=[A-Z(`\"*])")
SUPERSEDED_FILE = "kit/superseded_decisions.json"
ARCHITECTURE = "docs/architecture.md"
GOAL_CAP_CHARS = 5500  # the 90th percentile of the QUEUED goals on main 1063164 (D-6020)
STATE_REF = "origin/claude/kit-state"  # as scripts/plan_health.py STATE_REF, read only
BASE_REF = "origin/main"
QUEUED = "QUEUED"
# A section heading of docs/architecture.md, and a citation of its sections ("architecture section 8",
# "`docs/architecture.md` sections 2, 4 and 11", "sections 7 to 12"); section 2, the crate layout every
# prompt's start routine names, always counts (D-1350).
SECTION_HEADING = re.compile(r"^## (\d+)\. ")
SECTION_CITE = re.compile(r"architecture(?:\.md`?)? sections? (\d+(?:(?:, | and | to )\d+)*)")
PASTED_READS = ("docs/spec/", "docs/test-design.md", "docs/decisions.md", "docs/brains/")
BRAINS_DIR = "docs/brains/"
BRAINS_NOTE = "none (this task lists no brain under its reads)."
REQUIRED_KEYS = (
    "id",
    "slug",
    "title",
    "goal",
    "type",
    "phase",
    "stage",
    "model",
    "effort",
    "reviewer_model",
    "review_areas",
    "owns",
    "reads",
    "requirements",
    "tests",
    "decisions",
    "cites",
    "budget",
    "checks",
    "branch",
    "prompt",
)
BUDGET_KEYS = ("files", "lines", "context_pct")
TESTS_DONE = "The commands under \"Run your tests\" pass, and every test entry named above has, in a file you own, a test carrying its marker for the cases that fall to your requirements (an entry shared with another task is completed by that task's cases)."
NO_TESTS_DONE = "This task names no test entries: done means its acceptance line holds and the commands under \"Run your tests\" pass."
NO_TEST_FILES = "This task owns no test file. Run `bash scripts/smoke.sh` and whatever its acceptance line names."
COPY_PATH = re.compile(r"(^|/)(templates|static)/|^docs/(copy|legal)/")
COPY_STEPS = (
    "this task owns customer copy, so run `python3 scripts/check_ai_smell.py` and fix every hit by rewriting the line. "
    "Then run the cold read (WORD-028): a reviewer subagent that sees only the finished copy, not this prompt or your "
    "reasoning, reads it aloud as the person receiving it would and flags any line that sounds machine-written or unlike "
    "a local person explaining it to a neighbour (`docs/voice.md`, \"AI smell\"). Rewrite every flagged line. In the same "
    "step, run the copy panel (WORD-029): a reviewer subagent that sees only the finished copy, its reader and the page's "
    "job scores it with the persona and ten tests in `docs/copy/copy-panel.md`; apply every rewrite or say why not in your "
    "report, and run `python3 scripts/check_copy.py`. When a word or pattern would have caught it, log it in "
    "`docs/decisions.md` as \"AI-smell list: add <word or pattern>\" (T161 adds logged items to `docs/ai_smell.yaml`)."
)
COPY_SKIP = (
    "not part of this task, which owns no templates, static files, message files, `docs/copy` or `docs/legal`. "
    "If you find yourself writing words a homeowner or business reads, stop and report."
)
COPY_DONE = (
    "`scripts/check_ai_smell.py` and `scripts/check_copy.py` report 0 problems, and the cold read and the copy panel "
    "find nothing open in any changed customer copy."
)
COPY_DONE_SKIP = "none changed (this task owns no customer copy)."


@dataclass
class Sources:
    """What prompts paste: requirement sentences, test rows, journeys, decisions and source lines."""

    root: Path
    requirements: dict[str, tuple[str, str]] = field(default_factory=dict)
    tests: dict[str, str] = field(default_factory=dict)
    journeys: dict[str, str] = field(default_factory=dict)
    decisions: dict[str, str] = field(default_factory=dict)
    superseded: dict[str, str] = field(default_factory=dict)
    partial: dict[str, tuple[str, str]] = field(default_factory=dict)  # old -> (successor, words it struck, D-4051)
    lines: dict[str, list[str] | None] = field(default_factory=dict)


def load_sources(root: Path) -> Sources:
    """Read the spec, the test design and the decisions log once."""
    src = Sources(root)
    if (root / trace_spec.SPEC_DIR).is_dir():
        for req in trace_spec.run(root).requirements:
            src.requirements[req.req_id] = (req.text, req.where)
    design = root / TEST_DESIGN
    if design.is_file():
        text = design.read_text(encoding="utf-8")
        for line in text.splitlines():
            match = re.match(r"^\| (TD-[A-Z0-9]+-\d{2}) \|", line)
            if match:
                src.tests[match.group(1)] = line
        src.journeys = parse_journeys(text)
    log = root / DECISIONS
    if log.is_file():
        for line in log.read_text(encoding="utf-8").splitlines():
            match = re.match(r"^- \*\*(D-\d{3,})\*\* (.*)$", line)
            if match:
                src.decisions[match.group(1)] = match.group(2)
    extra_path = root / SUPERSEDED_FILE
    listed = json.loads(extra_path.read_text(encoding="utf-8")) if extra_path.is_file() else {}
    src.superseded = superseded_map(src.decisions, listed.get("superseded", {}))
    src.partial = partial_map(src.decisions, listed.get("partial", {}))
    for old in listed.get("partial", {}):
        src.superseded.pop(old, None)  # a listed partial entry overrides a whole one (D-4051)
    return src


def parse_journeys(text: str) -> dict[str, str]:
    """Each journey's paragraphs from docs/test-design.md section 5, keyed J1 to J4."""
    journeys: dict[str, list[str]] = {}
    current: str | None = None
    in_section = False
    for line in text.splitlines():
        if line.startswith("## "):
            in_section, current = line.startswith("## 5."), None
            continue
        match = re.match(r"^\*\*(J\d) ", line)
        if in_section and match:
            current = match.group(1)
        if in_section:
            journeys.setdefault(current or INTRO, []).append(line)
    intro = "\n".join(journeys.pop(INTRO, [])).strip()
    return {k: (intro + "\n\n" if intro else "") + "\n".join(v).strip() for k, v in journeys.items()}


def bullets(items: list[str], empty: str = NONE_NOTE) -> str:
    """Render a list as markdown bullets, or a plain note when empty."""
    if not items:
        return empty
    return "\n".join(f"- `{item}`" for item in items)


def owned_block(owns: list[str]) -> str:
    """The owned paths, then where new code goes for each owned file that has a folder to grow into (D-7627)."""
    room = overflow_folders(owns)
    lines = [f"- You also own `{o}`: change the files already there as the task needs. `{f}` may not pass"
             f" {CEILINGS.get(f, LIMIT)} lines (`wc -l` it first), so put what does not fit in a new module in `{o}`, with one"
             f" `mod` line in the file and a `//!` header. Files there do not count toward the file budget. If everything"
             f" fits, add no file there."
             for o, f in room.items()]
    listed = bullets([o for o in owns if o not in room], "none (no files are owned; report only)")
    return "\n".join([listed, *lines])


def require_keys(task: dict[str, Any]) -> None:
    """Raise a clear error naming the task if a required key is missing or the goal is the title."""
    name = task.get("id", "<no id>")
    missing = [k for k in REQUIRED_KEYS if k not in task]
    budget = task.get("budget")
    if isinstance(budget, dict):
        missing += [f"budget.{k}" for k in BUDGET_KEYS if k not in budget]
    if missing:
        raise ValueError(f"task {name}: missing required key(s): {', '.join(missing)}")
    if str(task["goal"]).strip() == str(task["title"]).strip():
        raise ValueError(f"task {name}: goal repeats the title; write what done looks like (D-485)")


def paste_requirements(src: Sources, ids: list[str]) -> str:
    if not ids:
        return NONE_NOTE
    out = []
    for rid in ids:
        text, where = src.requirements.get(rid, ("(not found in docs/spec)", "?"))
        out.append(f"- **{rid}** {text} (`{where}`)")
    return "\n".join(out)


def paste_tests(src: Sources, ids: list[str]) -> str:
    if not ids:
        return NONE_NOTE
    out = []
    for tid in ids:
        if tid in src.journeys:
            out.append(f"- **{tid}** (docs/test-design.md section 5, with its closing checks):\n\n" + indent(src.journeys[tid]))
            continue
        row = src.tests.get(tid)
        if row is None:
            out.append(f"- **{tid}** (not found in docs/test-design.md)")
            continue
        cells = [c.strip() for c in row.strip().strip("|").split("|")]
        kind, layer, covers, cases = (cells + ["", "", "", ""])[1:5]
        out.append(f"- **{tid}** (kind {kind}; layers {layer}; covers {covers}): {cases}")
    return "\n".join(out)


def indent(text: str) -> str:
    return "\n".join(f"  {line}" if line else "" for line in text.splitlines())


SUPERSEDED_PATTERNS = (
    re.compile(r"\b(D-\d{3,}) (?:is |was |now )?(?:withdrawn|superseded|replaced|reversed)(?: by (D-\d{3,}))?"),
    # "supersedes D-530's sentence" or "replaces D-4000 (4)" takes only a part: PARTIAL_PATTERNS (D-4051).
    re.compile(r"\b(?:withdraws|supersedes|replaces|reverses|retires) (D-\d{3,})(?!\d|'s| \(\d)"),
)
# A later decision that takes only part of an older one: "retires only D-465's price lock", "drops D-3094's
# fallback", "amends D-3334's ...", "amends D-4000 (4)". The older one stays live; its prompt mark says so (D-4051).
PARTIAL_PATTERNS = (
    re.compile(r"\b(?:withdraws|supersedes|replaces|reverses|retires|drops|amends) (?:only )?(D-\d{3,})(?:'s| \(\d)"),
    re.compile(r"\bamends (D-\d{3,})(?!\d|'s| \(\d)"),
)


def superseded_map(decisions: dict[str, str], extra: dict[str, str] | None = None) -> dict[str, str]:
    """old decision -> the decision that withdrew, superseded, replaced or reversed it.

    Read from the decisions' own words (the two sentence shapes above) and from kit/superseded_decisions.json,
    which lists the pairs reviewers found written in other words (D-491). A later entry wins.
    """
    found: dict[str, str] = {}
    for new_id, text in decisions.items():
        for pattern in SUPERSEDED_PATTERNS:
            for match in pattern.finditer(text):
                old = match.group(1)
                by = match.group(2) if match.lastindex and match.lastindex >= 2 and match.group(2) else new_id
                if old != by:
                    found[old] = by
    found.update(extra or {})
    return found


def partial_map(decisions: dict[str, str], listed: dict[str, dict[str, str]]) -> dict[str, tuple[str, str]]:
    """old decision -> (the decision that took part of it, the old words it struck, "" when none are listed).

    Read from the decisions' own words (PARTIAL_PATTERNS) and from kit/superseded_decisions.json's "partial"
    entries, `{"by": "D-1494", "cut": "<the struck words, verbatim>"}`, which win; a listed cut must appear in the
    old decision's text, so a reworded entry fails here instead of pasting a dead rule as live (D-4051)."""
    found: dict[str, tuple[str, str]] = {}
    for new_id, text in decisions.items():
        for pattern in PARTIAL_PATTERNS:
            for match in pattern.finditer(text):
                if match.group(1) != new_id:
                    found[match.group(1)] = (new_id, "")
    for old, entry in listed.items():
        cut = entry.get("cut", "")
        if cut and cut not in decisions.get(old, ""):
            raise ValueError(f"{SUPERSEDED_FILE}: the cut listed for {old} is not in its text in {DECISIONS}")
        found[old] = (entry["by"], cut)
    return found


def successor(src: Sources, did: str) -> str | None:
    """The decision that superseded `did` wholly or in part, if any."""
    return src.superseded.get(did) or (src.partial[did][0] if did in src.partial else None)


def decision_line(src: Sources, did: str, task_id: str) -> str:
    """One pasted decision with its mark: superseded (history only), or partly superseded with the struck words
    replaced by a note, so a dead part is never pasted as a live rule (D-491, D-4051)."""
    text = src.decisions.get(did, "(not found in docs/decisions.md)")
    by = src.superseded.get(did)
    mark = f" **(superseded by {by}; history only, build {by})**" if by else ""
    if did in src.partial and not by:
        by, cut = src.partial[did]
        if cut:
            text = text.replace(cut, f"[struck: superseded by {by}, never build it]")
        mark = f" **(partly superseded by {by}; where they differ, build {by})**"
    return f"- **{did}**{mark} {decision_excerpt(text, task_id)}"


def paste_decisions(src: Sources, ids: list[str], task_id: str = "") -> str:
    """Each decision's excerpt for `task_id`; a superseded one is marked and its successor is pasted too, down the
    chain (D-491, D-4051)."""
    if not ids:
        return NONE_NOTE
    shown = list(ids)
    for did in shown:
        by = successor(src, did)
        if by and by not in shown:
            shown.append(by)
    return "\n".join(decision_line(src, did, task_id) for did in shown)


def _cut(text: str, limit: int) -> str:
    return text if len(text) <= limit else text[:limit].rstrip() + " …"


def decision_excerpt(text: str, task_id: str = "") -> str:
    """The choice alone (D-3530): from "Choice:" (else the first word "Choice", else the entry's start), up to
    DECISION_CHOICE_CHARS (whole_sentences), " …" marking a cut, plus the `**(n) T###.**` part that names
    `task_id` when the cut left it out; the question and the rest stay in the log, where the template tells the
    worker to grep for them."""
    start = text.find("Choice:")
    if start < 0:
        found = CHOICE_START.search(text)
        start = found.start() if found else 0
    excerpt = whole_sentences(text[start:].strip(), DECISION_CHOICE_CHARS)
    head, part = task_part(text, task_id)
    return f"{excerpt} {part}" if part and head not in excerpt else excerpt


def task_part(text: str, task_id: str) -> tuple[str, str]:
    """The first `**(n) ...**` heading of a multi-part choice that names `task_id`, and its part up to the next
    heading, cut by whole_sentences; ("", "") when none names it (D-3530)."""
    heads = list(PART_HEAD.finditer(text)) if task_id else []
    for i, head in enumerate(heads):
        if re.search(rf"\b{re.escape(task_id)}\b", head.group(0)):
            end = heads[i + 1].start() if i + 1 < len(heads) else len(text)
            return head.group(0), whole_sentences(text[head.start() : end].strip(), DECISION_CHOICE_CHARS)
    return "", ""


def whole_sentences(text: str, limit: int) -> str:
    """`text` when it fits `limit`; else its sentences up to the last end within `limit` when that keeps at least
    half of `limit`, else a hard cut at `limit`, so a short opener never stands alone (D-3530 review round 1)."""
    if len(text) <= limit:
        return text
    ends = [m.start() for m in SENTENCE_END.finditer(text) if m.start() <= limit]
    return text[: ends[-1]] + " …" if ends and ends[-1] >= limit // 2 else _cut(text, limit)


def cited_line(src: Sources, cite: str) -> str:
    path, _, number = cite.rpartition(":")
    if path not in src.lines:
        file = src.root / path
        src.lines[path] = file.read_text(encoding="utf-8").splitlines() if file.is_file() else None
    lines = src.lines[path]
    if lines is None or not number.isdigit() or not 0 < int(number) <= len(lines):
        return "(line not found)"
    return lines[int(number) - 1].strip()


def paste_cites(src: Sources, cites: list[str]) -> str:
    if not cites:
        return NONE_NOTE
    return "\n".join(f"- `{c}`: {cited_line(src, c)}" for c in cites)


def brain_sections(text: str) -> list[tuple[str, list[str]]]:
    """A brain's `## ` sections as (heading, lines); text before the first heading is dropped."""
    sections: list[tuple[str, list[str]]] = []
    for line in text.splitlines():
        if line.startswith("## "):
            sections.append((line[3:].strip(), []))
        elif sections:
            sections[-1][1].append(line)
    return sections


def brain_excerpt(text: str, req_ids: list[str]) -> str:
    """The lines of a brain that name one of the task's requirements, plus its review checklist, in full.

    The rest of the brain stays a pointer (the README says to read the sections for your task), so a
    prompt carries the specialist's rules that bind this task without the whole file's bytes.
    """
    pattern = re.compile(r"\b(" + "|".join(re.escape(r) for r in req_ids) + r")\b") if req_ids else None
    out: list[str] = []
    for heading, lines in brain_sections(text):
        lower = heading.lower()
        if "checklist" in lower and "casey" not in lower:  # the review checklist, not a hands-on list for Casey
            out.append(f"### {heading}")
            out.extend(line for line in lines if line.strip())
        elif pattern and "sources" not in lower:
            hits = [line for line in lines if pattern.search(line)]
            if hits:
                out.append(f"### {heading} (lines naming this task's requirements)")
                out.extend(hits)
    return "\n".join(out)


def paste_brains(root: Path, task: dict[str, Any]) -> str:
    """Each brain under the task's reads, excerpted by brain_excerpt."""
    brains = [r for r in task["reads"] if r.startswith(BRAINS_DIR) and not r.endswith("README.md")]
    if not brains:
        return BRAINS_NOTE
    parts = []
    for path in brains:
        target = root / path
        if not target.is_file():
            raise SystemExit(f"{task['id']}: brain {path} does not exist")
        excerpt = brain_excerpt(target.read_text(encoding="utf-8"), task["requirements"])
        if not excerpt:
            raise SystemExit(f"{task['id']}: brain {path} has no checklist and no line naming this task's requirements")
        parts.append(f"From `{path}` (cite its tags in the PR; read other sections only when a design choice needs them):\n\n{excerpt}")
    return "\n\n".join(parts) or BRAINS_NOTE


def test_command(path: str) -> str | None:
    """The command that runs one owned test file, or None for a file run through another."""
    crate = re.match(r"^app/(?P<crate>[a-z_]+)/src/tests/(?P<name>[a-z0-9_]+)\.rs$", path)
    if crate and crate["name"] != "mod":
        return f"cargo test -p laftly-{crate['crate']} tests::{crate['name']}"
    crate_test = re.match(r"^app/(?P<crate>[a-z_]+)/tests/(?P<name>[a-z0-9_]+)\.rs$", path)
    if crate_test:  # a crate's own integration test, such as the rules_bridge contract test (D-491)
        return f"cargo test -p laftly-{crate_test['crate']} --test {crate_test['name']}"
    layer = re.match(r"^tests/(?P<layer>integration|security|recovery|fixtures)/tests/(?P<name>[a-z0-9_]+)\.rs$", path)
    if layer:
        package = "laftly-recovery-tests" if layer["layer"] == "recovery" else f"laftly-{layer['layer']}"
        return f"cargo test -p {package} --test {layer['name']}"
    if re.match(r"^tests/a11y/.+\.spec\.ts$", path):
        return f"npx playwright test --config tests/a11y/playwright.config.ts {path}"
    if re.match(r"^tests/perf/.+\.spec\.ts$", path):  # T418's lab Web Vitals spec has its own config (D-3292)
        return f"npx playwright test --config tests/perf/playwright.config.ts {path}"
    if re.match(r"^tests/.+\.spec\.ts$", path):
        return f"npx playwright test --config tests/e2e/playwright.config.ts {path}"
    if re.match(r"^tests/.+\.py$", path) and Path(path).name.startswith("test_"):
        return f"python3 -m pytest {path} -q -p no:cacheprovider"
    return None


def run_tests_block(task: dict[str, Any]) -> str:
    commands = [c for c in (test_command(p) for p in task["owns"]) if c]
    if not commands:
        return NO_TEST_FILES
    lines = "\n".join(dict.fromkeys(commands))
    return f"Run these from the repository root (each must pass before hand-in):\n\n```bash\n{lines}\n```"


def owns_copy(task: dict[str, Any]) -> bool:
    """A task writes customer words when it owns a copy path or is flagged `copy` (it adds template keys, D-491)."""
    return bool(task.get("copy")) or any(COPY_PATH.search(p) for p in task["owns"])


def render(template: Template, task: dict[str, Any], src: Sources | None = None) -> str:
    """Fill the template for one task."""
    require_keys(task)
    src = src or Sources(Path("."))
    budget = task["budget"]
    copy = owns_copy(task)
    acceptance = str(task.get("acceptance", "")).strip()
    values = {
        "id": task["id"],
        "title": task["title"],
        "type": task["type"],
        "phase": task["phase"],
        "stage": task["stage"],
        "slug": task["slug"],
        "branch": task["branch"],
        "model": task["model"],
        "effort": task["effort"],
        "reviewer_model": task["reviewer_model"],
        "review_areas": ", ".join(task["review_areas"]) or "none",
        "goal": task["goal"],
        "acceptance_section": f"Acceptance: {acceptance}\n\n" if acceptance else "",
        "tests_done": TESTS_DONE if task["tests"] else NO_TESTS_DONE,
        "owns": owned_block(task["owns"]),
        "reads": bullets(task["reads"]),
        "requirements": paste_requirements(src, task["requirements"]),
        "tests": paste_tests(src, task["tests"]),
        "decisions": paste_decisions(src, task["decisions"], task["id"]),
        "cites": paste_cites(src, task["cites"]),
        "brains": paste_brains(src.root, task),
        "run_tests": run_tests_block(task),
        "copy_step": COPY_STEPS if copy else COPY_SKIP,
        "copy_done": COPY_DONE if copy else COPY_DONE_SKIP,
        "budget_files": budget["files"],
        "budget_lines": budget["lines"],
        "budget_context": budget["context_pct"],
        "checks": ", ".join(f"`{c}`" for c in task["checks"]),
    }
    return template.substitute(values)


def path_bytes(root: Path, path: str) -> int:
    """Bytes of a file, or of every file under a directory; 0 when it does not exist yet."""
    target = root / path
    if target.is_file():
        return target.stat().st_size
    if target.is_dir():
        return sum(p.stat().st_size for p in target.rglob("*") if p.is_file() and "__pycache__" not in p.parts)
    return 0


def context_bytes(root: Path, task: dict[str, Any], prompt: str) -> int:
    """Prompt + owned regular files that exist + reads that exist (pasted documents count through the prompt).

    An owned directory (a cleanup or harness task's tree) counts nothing: the worker greps and sweeps it, it
    does not load it. A directory under reads still counts in full, since the worker reads it, but a file the
    task owns is counted once, never again through a read that names it or a directory read holding it
    (D-1036).
    """
    owned = [o for o in task["owns"] if (root / o).is_file()]
    owned_set = set(owned)
    reads = [r for r in task["reads"] if not r.startswith(PASTED_READS) and r not in owned_set]
    total = len(prompt.encode("utf-8")) + sum(path_bytes(root, p) for p in dict.fromkeys(owned))
    sized = (
        architecture_bytes(root, task.get("module"), prompt) if r == ARCHITECTURE else read_bytes(root, r, owned_set)
        for r in dict.fromkeys(reads)
    )
    return total + sum(sized)


def architecture_bytes(root: Path, module: str | None, prompt: str = "") -> int:
    """What a worker loads of docs/architecture.md: section 2 whole and every section the prompt itself cites
    ("architecture section 8", "`docs/architecture.md` sections 7 to 12"), and elsewhere only the lines
    naming its module in backticks or as `app/<module>/` (the module table row, its adapters and runbook
    lines); 0 when the file does not exist (D-1350)."""
    target = root / ARCHITECTURE
    if not target.is_file():
        return 0
    marks = (f"`{module}`", f"app/{module}/") if module else ()
    whole = {2} | cited_sections(prompt)
    total, in_whole = 0, False
    for line in target.read_text(encoding="utf-8").splitlines(keepends=True):
        heading = SECTION_HEADING.match(line)
        if line.startswith("## "):
            in_whole = bool(heading) and int(heading.group(1)) in whole
        if in_whole or any(mark in line for mark in marks):
            total += len(line.encode("utf-8"))
    return total


def cited_sections(text: str) -> set[int]:
    """Section numbers of docs/architecture.md a text cites: "section 8", "sections 2, 4 and 11", "sections 7 to 12"."""
    found: set[int] = set()
    for match in SECTION_CITE.finditer(text):
        numbers = [int(n) for n in re.findall(r"\d+", match.group(1))]
        if " to " in match.group(1) and len(numbers) == 2:
            numbers = list(range(numbers[0], numbers[1] + 1))
        found.update(numbers)
    return found


def read_bytes(root: Path, path: str, owned: set[str]) -> int:
    """Bytes of one read, leaving out the owned files a directory read holds (they already counted)."""
    target = root / path
    if not target.is_dir():
        return path_bytes(root, path)
    return sum(
        p.stat().st_size
        for p in target.rglob("*")
        if p.is_file() and "__pycache__" not in p.parts and p.relative_to(root).as_posix() not in owned
    )


def percent(byte_count: int) -> int:
    return math.ceil(byte_count / BYTES_PER_TOKEN * 100 / WINDOW_TOKENS)


def settled_pct(task: dict[str, Any], measured: int) -> int:
    """The context_pct to store: the stored one while it and the measurement are within the task's limit and
    at most CONTEXT_DRIFT_POINTS apart, else the measurement (D-1075)."""
    stored = task["budget"]["context_pct"]
    if not isinstance(stored, int) or abs(stored - measured) > CONTEXT_DRIFT_POINTS:
        return measured
    return stored if max(stored, measured) <= validate_tasks.context_limit(task) else measured


def derive_context(root: Path, template: Template, task: dict[str, Any], src: Sources) -> str:
    """Settle budget.context_pct (settled_pct) until the prompt that states it agrees; return the prompt."""
    prompt = render(template, task, src)
    for _ in range(5):
        pct = settled_pct(task, percent(context_bytes(root, task, prompt)))
        if pct == task["budget"]["context_pct"]:
            return prompt
        task["budget"]["context_pct"] = pct
        prompt = render(template, task, src)
    return prompt


def prompt_tasks(data: dict[str, Any]) -> list[dict[str, Any]]:
    """Tasks that have a prompt file (gates do not)."""
    return [t for t in data["tasks"] if t.get("prompt")]


def check_task(root: Path, template: Template, task: dict[str, Any], src: Sources) -> list[str]:
    """Return the problems with one task's prompt file."""
    path = root / task["prompt"]
    if not path.is_file():
        return [f"{task['id']}: missing {task['prompt']}"]
    text = path.read_text(encoding="utf-8")
    if text != render(template, task, src):
        return [f"{task['id']}: stale, differs from the template output"]
    return []


def estimate_line(root: Path, task: dict[str, Any], prompt: str) -> str:
    byte_count = context_bytes(root, task, prompt)
    pct = percent(byte_count)
    note = "" if settled_pct(task, pct) == task["budget"]["context_pct"] else f" (stored {task['budget']['context_pct']}%; regenerate to refresh)"
    tokens = byte_count // BYTES_PER_TOKEN
    return f"{task['id']}: about {tokens} tokens, {pct}% of the window, goal {len(task['goal'])} chars{note}"


@dataclass
class GoalCap:
    """What the goal cap judges against (D-6055): task statuses and base goals, None when unreadable."""

    statuses: dict[str, str] | None
    base_goals: dict[str, str] | None

    def queued(self, task_id: str) -> bool:
        """QUEUED in the state; a task the state does not list yet (a new plan task) counts as QUEUED."""
        return (self.statuses or {}).get(task_id, QUEUED) == QUEUED


def git_json(root: Path, ref: str, path: str) -> Any:
    """A JSON file at `ref`, read only with `git show`; None when it cannot be read."""
    try:
        out = subprocess.run(["git", "-C", str(root), "show", f"{ref}:{path}"],
                             check=True, capture_output=True, text=True).stdout
        return json.loads(out)
    except (OSError, subprocess.CalledProcessError, ValueError):
        return None


def merge_base(root: Path) -> str | None:
    """The merge base of HEAD and BASE_REF (D-6056): only this branch's own goal edits count; None when unknown."""
    try:
        return subprocess.run(["git", "-C", str(root), "merge-base", "HEAD", BASE_REF],
                              check=True, capture_output=True, text=True).stdout.strip() or None
    except (OSError, subprocess.CalledProcessError):
        return None


def task_field(plan: dict[str, Any], field: str, default: str | None) -> dict[str, str]:
    """Each listed task's id mapped to `field`; an entry without an id is skipped, never a KeyError."""
    tasks = plan.get("tasks")
    entries = [t for t in tasks if isinstance(t, dict) and "id" in t] if isinstance(tasks, list) else []
    return {str(t["id"]): str(t.get(field, default)) for t in entries}


def load_goal_cap(root: Path, base: str | None, state_path: Path | None) -> GoalCap:
    """Read the state (claude/kit-state or --state) and the base plan (default: merge base, D-6056)."""
    base = base or merge_base(root)
    if state_path is None:
        state = git_json(root, STATE_REF, "kit/state.json")
    else:
        try:
            state = json.loads(state_path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            state = None
    base_plan = git_json(root, base, str(TASKS_FILE)) if base else None
    if not isinstance(state, dict) or not isinstance(base_plan, dict):
        return GoalCap(None, None)
    return GoalCap(task_field(state, "status", None), task_field(base_plan, "goal", ""))


def goal_cap_problems(tasks: list[dict[str, Any]], cap: GoalCap) -> list[str]:
    """Problems for grown over-cap QUEUED goals; WARN lines are printed for the rest (D-6055)."""
    problems: list[str] = []
    for task in tasks:
        size = len(task["goal"])
        if size <= GOAL_CAP_CHARS:
            continue
        if cap.statuses is None or cap.base_goals is None:
            print(f"WARN {task['id']}: goal {size} chars, over the {GOAL_CAP_CHARS} cap (state or base unread)")
            continue
        if not cap.queued(task["id"]):
            continue
        before = len(cap.base_goals.get(task["id"], ""))
        if size > before:
            problems.append(f"{task['id']}: goal {size} chars, over the {GOAL_CAP_CHARS} cap and grown from"
                            f" {before}; cite earlier decisions by D-id instead of restating them")
        else:
            print(f"WARN {task['id']}: goal {size} chars, over the {GOAL_CAP_CHARS} cap (not grown)")
    return problems


def budget_problem(root: Path, task: dict[str, Any], prompt: str) -> list[str]:
    """--strict (D-1036, D-1075): the measurement is within the task's limit and the stored value has settled."""
    pct = percent(context_bytes(root, task, prompt))
    stored = task["budget"]["context_pct"]
    limit = validate_tasks.context_limit(task)
    if pct > limit:
        return [f"{task['id']}: measures {pct}% of the window, over its {limit}% limit; trim its reads or split it"]
    if settled_pct(task, pct) != stored:
        return [f"{task['id']}: stored context_pct {stored}% but it measures {pct}%; regenerate"]
    return []


def check(
    root: Path, data: dict[str, Any], template: Template, src: Sources | None = None, strict: bool = False,
    cap: GoalCap | None = None,
) -> list[str]:
    """Return every problem across all prompts; print each prompt's token estimate and goal length."""
    src = src or load_sources(root)
    problems: list[str] = []
    tasks = prompt_tasks(data)
    for task in tasks:
        problems.extend(check_task(root, template, task, src))
        prompt = render(template, task, src)
        print(estimate_line(root, task, prompt))
        if strict:
            problems.extend(budget_problem(root, task, prompt))
    problems.extend(goal_cap_problems(tasks, cap or GoalCap(None, None)))
    if strict:
        for warning in pii_scan.size_warnings(root):
            print(f"WARNING {warning}")
        problems.extend(pii_scan.size_stops(root))
    expected = {Path(task["prompt"]).name for task in tasks}
    globs = ("T[0-9][0-9][0-9].md", "T[0-9][0-9][0-9][0-9].md")  # T001 to T999, then T1000 on
    found = (p for g in globs for p in (root / PROMPTS_DIR).glob(g))
    for path in sorted(found, key=lambda p: (len(p.name), p.name)):  # number order: T999 before T1000
        if path.name not in expected:
            problems.append(f"orphan prompt with no task: {path.name}")
    return problems


def generate(root: Path, data: dict[str, Any], template: Template, src: Sources | None = None) -> int:
    """Write every prompt, deriving budget.context_pct; return how many were written."""
    src = src or load_sources(root)
    tasks = prompt_tasks(data)
    for task in tasks:
        path = root / task["prompt"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(derive_context(root, template, task, src), encoding="utf-8")
    return len(tasks)


def write_tasks(root: Path, data: dict[str, Any]) -> None:
    """Write kit/tasks.json back in its committed format (one-space indent, UTF-8)."""
    text = json.dumps(data, indent=1, ensure_ascii=False) + "\n"
    (root / TASKS_FILE).write_text(text, encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0] if __doc__ else None)
    parser.add_argument(
        "--root", type=Path, default=Path(__file__).resolve().parent.parent
    )
    parser.add_argument("--check", action="store_true", help="verify, write nothing")
    parser.add_argument("--strict", action="store_true", help="with --check: a stale stored budget fails (D-1036)")
    parser.add_argument("--base", help="with --check: the ref whose goals the cap compares;"
                        " default the merge base of HEAD and origin/main (D-6055, D-6056)")
    parser.add_argument("--state", type=Path, help="with --check: a kit/state.json file instead of claude/kit-state")
    args = parser.parse_args(argv)
    root: Path = args.root
    data = json.loads((root / TASKS_FILE).read_text(encoding="utf-8"))
    template = Template((root / TEMPLATE_FILE).read_text(encoding="utf-8"))
    try:
        cap = load_goal_cap(root, args.base, args.state) if args.check else None
        return run(root, data, template, args.check, args.strict, cap)
    except ValueError as error:
        print(f"ERROR {error}")
        return 1


def run(
    root: Path, data: dict[str, Any], template: Template, check_only: bool, strict: bool = False,
    cap: GoalCap | None = None,
) -> int:
    """Check or generate; ValueError means a malformed task."""
    if check_only:
        problems = check(root, data, template, strict=strict, cap=cap)
        for problem in problems:
            print(f"ERROR {problem}")
        count = len(prompt_tasks(data))
        print(f"checked {count} prompts, {len(problems)} problems")
        return 1 if problems else 0
    written = generate(root, data, template)
    write_tasks(root, data)
    print(f"wrote {written} prompts and their context budgets")
    return 0


if __name__ == "__main__":
    sys.exit(main())
