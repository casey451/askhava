"""Tests for scripts/plan_health.py and the runner's plan-health pass before a claim (D-1350). Fake tasks only."""

from __future__ import annotations

import dataclasses
import json
from datetime import timedelta
from pathlib import Path
from typing import Any

import plan_health as ph
from test_failure_drills import NOW, FakeEnv, config, make_task

from runner import __main__ as entry
from runner import cycle
from runner import state as st
from runner.github_env import render_status

ROW = "| TD-FAKE-01 | B | In | REQ-FAKE-001 | The case lives in `tests/integration/test_fake.py` (D-001) |\n"


def plan_task(tid: str, deps: list[str] | None = None, **over: Any) -> dict[str, Any]:
    task: dict[str, Any] = {
        "id": tid, "type": "build", "deps": deps or [], "owns": [f"app/{tid.lower()}.rs"], "reads": [],
        "requirements": [], "tests": [], "decisions": [], "prompt": f"kit/prompts/{tid}.md",
    }
    task.update(over)
    return task


def make_repo(tmp_path: Path, tasks: list[dict[str, Any]], decisions: str = "") -> Path:
    graph = {"tasks": tasks, "shared_paths": ["docs/decisions.md"], "protected_paths": [".github/"]}
    (tmp_path / "kit/prompts").mkdir(parents=True)
    (tmp_path / "kit/tasks.json").write_text(json.dumps(graph), encoding="utf-8")
    for task in tasks:
        (tmp_path / task["prompt"]).write_text("prompt " * 10, encoding="utf-8")
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs/test-design.md").write_text(ROW, encoding="utf-8")
    (tmp_path / "docs/decisions.md").write_text(decisions, encoding="utf-8")
    return tmp_path


def problems(root: Path, state: st.State, tid: str, pending_ok: bool = False) -> list[str]:
    doc = json.loads((root / "kit/tasks.json").read_text(encoding="utf-8"))
    return ph.checker(root, doc, pending_ok)(state, tid)


def done(*ids: str) -> st.State:
    state = st.new_state()
    for tid in ids:
        state = st.with_task(state, tid, status=st.DONE)
    return state


def test_a_sound_task_has_no_problems(tmp_path: Path) -> None:
    """The cited test file is owned by a dependency; the read exists; the DONE dependency's file is on disk."""
    tasks = [plan_task("T001", owns=["tests/integration/test_fake.py"]), plan_task("T002", ["T001"], tests=["TD-FAKE-01"], reads=["docs/test-design.md"])]
    root = make_repo(tmp_path, tasks)
    (root / "tests/integration").mkdir(parents=True)
    (root / "tests/integration/test_fake.py").write_text("x", encoding="utf-8")
    assert problems(root, done("T001"), "T002") == []
    assert ph.main(["--root", str(root), "--state", str(write_state(root, done("T001"))), "T002"]) == 0


def test_a_cited_path_no_one_owns_is_a_gap(tmp_path: Path) -> None:
    root = make_repo(tmp_path, [plan_task("T001", tests=["TD-FAKE-01"]), plan_task("T009", owns=["tests/integration/test_fake.py"])])
    found = problems(root, st.new_state(), "T001")
    assert found == [("T001: tests/integration/test_fake.py is named by its requirements, tests or reads, but neither "
                      "it nor a dependency owns it and it does not exist yet")]
    (root / "tests/integration").mkdir(parents=True)
    (root / "tests/integration/test_fake.py").write_text("x", encoding="utf-8")
    assert problems(root, st.new_state(), "T001") == []  # it exists now: an earlier task wrote it


def test_a_path_a_decision_names_is_a_gap_only_when_no_task_owns_it(tmp_path: Path) -> None:
    log = "- **D-001** Question: x? Choice: `tests/integration/test_orphan.py` and `docs/later.md`.\n"
    tasks = [plan_task("T001", decisions=["D-001"]), plan_task("T005", owns=["docs/later.md"])]
    root = make_repo(tmp_path, tasks, log)
    assert problems(root, st.new_state(), "T001") == [
        "T001: tests/integration/test_orphan.py is named by D-001, but no task owns it and it does not exist"
    ]


def test_a_superseded_decision_never_holds_a_task(tmp_path: Path) -> None:
    """D-1350 review: D-001 withdrawn by D-002 is pasted as history only, so what it names is no gap."""
    log = ("- **D-001** Question: x? Choice: `tests/integration/test_orphan.py`.\n"
           "- **D-002** Question: y? Choice: D-001 is superseded by D-002; build `app/t001.rs`.\n")
    root = make_repo(tmp_path, [plan_task("T001", decisions=["D-001"])], log)
    assert problems(root, st.new_state(), "T001") == []


def test_shared_paths_and_gates_are_never_gaps(tmp_path: Path) -> None:
    row = "| TD-FAKE-02 | B | In | REQ-FAKE-001 | Notes go to `docs/decisions.md` and `docs/nowhere.md` |\n"
    root = make_repo(tmp_path, [plan_task("T001", tests=["TD-FAKE-02"]), plan_task("T127", ["T001"], type="gate")])
    (root / "docs/test-design.md").write_text(ROW + row, encoding="utf-8")
    (root / "docs/decisions.md").unlink()  # missing, yet shared: any task may write it
    found = problems(root, st.new_state(), "T001")
    assert len(found) == 1 and found[0].startswith("T001: docs/nowhere.md is named by")
    assert problems(root, st.new_state(), "T127") == []  # a gate has no prompt and no plan to check


def test_a_done_dependency_missing_its_file_and_an_unfinished_one_are_gaps(tmp_path: Path) -> None:
    root = make_repo(tmp_path, [plan_task("T001"), plan_task("T002"), plan_task("T003", ["T001", "T002"])])
    found = problems(root, done("T001"), "T003")
    assert found == ["T003: dependency T001 is DONE but its owned file app/t001.rs is not on main",
                     "T003: dependency T002 is QUEUED, not DONE"]
    assert problems(root, done("T001"), "T003", pending_ok=True) == found[:1]


BASELINE = "tests/brand_literal_baseline.json"


def brand_chain(deleter_deletes: list[str]) -> list[dict[str, Any]]:
    """T291 writes the baseline, T292 shrinks it, T295 owns it and (with `deleter_deletes`) deletes it;
    T313 waits on T292 and T295 (D-2922)."""
    return [plan_task("T291", owns=[BASELINE]), plan_task("T292", ["T291"], owns=[BASELINE]),
            plan_task("T295", ["T292"], owns=[BASELINE], deletes=deleter_deletes),
            plan_task("T313", ["T292", "T295"], owns=["app/t313.rs"])]


def test_a_file_a_done_task_deletes_as_planned_is_no_gap(tmp_path: Path, capsys: Any) -> None:
    """D-2922: T295 deleted the brand baseline as its goal said; no dependent is held and --all is clean."""
    root = make_repo(tmp_path, brand_chain([BASELINE]))
    state = done("T291", "T292", "T295")
    assert problems(root, state, "T313") == []
    assert ph.main(["--root", str(root), "--state", str(write_state(root, state)), "--all", "--json"]) == 0
    assert json.loads(capsys.readouterr().out) == {"T313": [], "DONE tasks": []}


def test_a_missing_file_with_no_done_deleter_is_still_a_gap(tmp_path: Path) -> None:
    """With no `deletes`, or with the deleter not yet DONE, or brought back by a later DONE owner, the
    missing file stays a gap (D-2922)."""
    root = make_repo(tmp_path / "none", brand_chain([]))
    assert problems(root, done("T291", "T292", "T295"), "T313") == [
        f"T313: dependency {d} is DONE but its owned file {BASELINE} is not on main" for d in ("T292", "T295")]
    root = make_repo(tmp_path / "pending", brand_chain([BASELINE]))
    assert problems(root, done("T291", "T292"), "T313", pending_ok=True) == [
        f"T313: dependency T292 is DONE but its owned file {BASELINE} is not on main"]
    later = plan_task("T400", ["T295"], owns=[BASELINE])
    root = make_repo(tmp_path / "back", [*brand_chain([BASELINE]), later, plan_task("T401", ["T400"])])
    assert problems(root, done("T291", "T292", "T295", "T400"), "T401") == [
        f"T401: dependency T400 is DONE but its owned file {BASELINE} is not on main"]


def test_a_context_over_the_limit_is_a_gap(tmp_path: Path) -> None:
    root = make_repo(tmp_path, [plan_task("T001")])
    (root / "app").mkdir()
    (root / "app/t001.rs").write_text("x" * 400_000, encoding="utf-8")  # 100k tokens: 51% of the window
    assert problems(root, st.new_state(), "T001") == ["T001: measures 51% of the context window, over its 45% limit"]
    (root / "kit/prompts/T001.md").unlink()
    assert "prompt kit/prompts/T001.md is missing" in problems(root, st.new_state(), "T001")[0]


def test_the_command_line_reports_and_exits_one_on_gaps(tmp_path: Path, capsys: Any) -> None:
    root = make_repo(tmp_path, [plan_task("T001"), plan_task("T002", ["T001"])])
    state_file = write_state(root, done("T001"))
    assert ph.main(["--root", str(root), "--state", str(state_file), "--all", "--json"]) == 1
    out = json.loads(capsys.readouterr().out)
    assert out == {"T002": ["T002: dependency T001 is DONE but its owned file app/t001.rs is not on main"],
                   "DONE tasks": ["T001: DONE but its owned file app/t001.rs is not on main"]}
    assert ph.main(["--root", str(root), "--state", str(root / "nowhere.json"), "T001"]) == 2


def write_state(root: Path, state: st.State) -> Path:
    path = root / "state.json"
    path.write_text(json.dumps(state), encoding="utf-8")
    return path


# ---- the runner: a plan gap is passed over before the claim, with no attempt used


def gaps(bad: dict[str, list[str]]) -> Any:
    return lambda state, tid: list(bad.get(tid, []))


def test_a_plan_gap_task_is_passed_over_with_no_attempt_and_the_next_is_claimed(tmp_path: Path) -> None:
    cfg = config([make_task("T001"), make_task("T002")], tmp_path)
    cfg.plan_health = gaps({"T001": ["T001: tests/x.py is named by its tests, but no one owns it"]})
    env = FakeEnv()
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING
    first = st.entry(env.store, "T001")
    assert first["status"] == st.QUEUED and first["attempts"] == 0 and "history" not in first
    assert first["plan_gap"] == {"at": "2026-11-01T12:00:00Z", "problems": ["T001: tests/x.py is named by its tests, but no one owns it"]}
    assert [r[0] for r in env.runs] == ["T002"]
    assert "PLAN GAP T001 (since 2026-11-01T12:00:00Z, no attempt used" in render_status(env.store, "", NOW)


def test_a_fixed_plan_clears_the_mark_and_the_task_is_claimed(tmp_path: Path) -> None:
    cfg = config([make_task("T001")], tmp_path)
    cfg.plan_health = gaps({"T001": ["T001: gap"]})
    env = FakeEnv()
    assert cycle.run_cycle(cfg, env, NOW) == "idle" and env.runs == []
    pushes = env.pushes
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=5)) == "idle" and env.pushes == pushes  # unchanged: no write
    cfg.plan_health = gaps({})
    assert cycle.run_cycle(cfg, env, NOW + timedelta(minutes=10)) == st.MERGE_PENDING
    assert "plan_gap" not in st.entry(env.store, "T001") and st.entry(env.store, "T001")["attempts"] == 0


def test_a_failing_check_holds_nothing_and_long_lists_are_cut(tmp_path: Path) -> None:
    def broken(state: st.State, tid: str) -> list[str]:
        raise RuntimeError("tasks.json unreadable")

    cfg = config([make_task("T001")], tmp_path)
    cfg.plan_health = broken
    env = FakeEnv()
    env.store = st.with_task(st.sync_graph(env.store, cfg.graph), "T001", plan_gap={"at": "2026-11-01T11:00:00Z", "problems": ["old"]})
    assert cycle.run_cycle(cfg, env, NOW) == st.MERGE_PENDING  # claimed as before D-1350
    assert st.entry(env.store, "T001")["plan_gap"] == {"at": "2026-11-01T11:00:00Z", "problems": ["old"]}  # no evidence of a fix
    many = [f"gap {i}" for i in range(14)]
    sound, marked = cycle.plan_health_pass(dataclasses.replace(cfg, plan_health=gaps({"T001": many})), st.new_state(), ["T001", "T002"], NOW)
    assert sound == ["T002"]
    kept = st.entry(marked, "T001")["plan_gap"]["problems"]
    assert kept[:10] == many[:10] and kept[10] == "and 4 more (python3 scripts/plan_health.py T001)" and len(kept) == 11


def test_fix_main_is_never_checked_and_a_later_gap_is_marked_beside_a_sound_first() -> None:
    cfg = config([make_task("T001"), make_task("T002")], Path("."))
    asked: list[str] = []

    def check(state: st.State, tid: str) -> list[str]:
        asked.append(tid)
        return ["T002: gap"] if tid == "T002" else []

    cfg.plan_health = check
    sound, marked = cycle.plan_health_pass(cfg, st.new_state(), [st.FIX_MAIN, "T001", "T002"], NOW)
    assert sound == [st.FIX_MAIN, "T001"] and asked == ["T001", "T002"]
    assert st.entry(marked, "T002")["plan_gap"]["problems"] == ["T002: gap"]


def test_a_changed_problem_list_keeps_the_time_the_hold_began() -> None:
    cfg = dataclasses.replace(config([make_task("T001")], Path(".")), plan_health=gaps({"T001": ["first"]}))
    _, held = cycle.plan_health_pass(cfg, st.new_state(), ["T001"], NOW)
    later = dataclasses.replace(cfg, plan_health=gaps({"T001": ["first", "second"]}))
    _, held = cycle.plan_health_pass(later, held, ["T001"], NOW + timedelta(hours=2))
    assert st.entry(held, "T001")["plan_gap"] == {"at": "2026-11-01T12:00:00Z", "problems": ["first", "second"]}


def test_an_unbuildable_checker_leaves_the_runner_without_the_check(tmp_path: Path, capsys: Any, monkeypatch: Any) -> None:
    """D-1350 review: a spec or test design that cannot be read must not stop the runner."""
    def boom(root: Path) -> Any:
        raise ValueError("test design unreadable")

    monkeypatch.setattr(ph.gen_prompts, "load_sources", boom)
    assert entry.plan_health_checker(tmp_path, {"tasks": []}) is None
    monkeypatch.undo()
    assert "runner: plan health unavailable: test design unreadable" in capsys.readouterr().out
    assert callable(entry.plan_health_checker(make_repo(tmp_path / "ok", [plan_task("T001")]), {"tasks": [plan_task("T001")]}))


# ---- check (e), unowned users, report-only (D-3496)


def symbol_repo(tmp_path: Path, goal: str, files: dict[str, str], **over: Any) -> Path:
    """T001 owns `app/core/src/rename.rs`; T002 owns the test the fixture names as its own."""
    tasks = [plan_task("T001", owns=["app/core/src/rename.rs"], goal=goal, **over),
             plan_task("T002", owns=["tests/integration/tests/theirs.rs"])]
    root = make_repo(tmp_path, tasks)
    for rel, text in {"app/core/src/rename.rs": "pub fn rename_me_now() {}\npub struct Widget;\n", **files}.items():
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).write_text(text, encoding="utf-8")
    return root


def test_e_an_unowned_file_that_uses_a_symbol_the_goal_renames_is_warned(tmp_path: Path) -> None:
    import plan_symbols

    root = symbol_repo(tmp_path, "It renames `rename_me_now` to `renamed`.", {
        "tests/integration/tests/theirs.rs": "use core::api;\nfn t() { core::api::rename_me_now(); }\n",
        "tests/integration/tests/comment.rs": "use core::api;\n// rename_me_now is named in a comment only\n",
        "tests/integration/tests/other_crate.rs": "fn t() { rename_me_now(); }\n",
        "app/core/src/api.rs": "pub use crate::rename::rename_me_now;\nfn t() { rename_me_now(); }\n",
    })
    (root / "kit/tasks.json").write_text(json.dumps({**json.loads((root / "kit/tasks.json").read_text()),
                                                     "shared_paths": ["app/core/src/api.rs"]}), encoding="utf-8")
    found = plan_symbols.warnings(root, None, ["T001"])
    assert len(found) == 1 and "fn `rename_me_now`" in found[0]
    assert "tests/integration/tests/theirs.rs (T002)" in found[0]
    assert "comment.rs" not in found[0] and "other_crate.rs" not in found[0] and "api.rs" not in found[0]


def test_e_a_keep_sentence_a_common_name_or_an_unfinished_owner_is_no_warning(tmp_path: Path) -> None:
    import plan_symbols

    user = {"tests/integration/tests/theirs.rs": "fn t() { core::api::rename_me_now(); let _ = core::Widget; }\n"}
    root = symbol_repo(tmp_path, "It changes nothing: `rename_me_now` keeps its signature.", user)
    assert plan_symbols.warnings(root, None, ["T001"]) == []
    root = symbol_repo(tmp_path / "b", "It renames `Widget`.", user, deps=["T002"])
    assert len(plan_symbols.warnings(root, None, ["T001"])) == 1
    assert plan_symbols.warnings(root, st.new_state(), ["T001"]) == []  # T002, a dependency, is not DONE yet
    assert plan_symbols.warnings(root, done("T002"), ["T001"]) != []


def test_e_a_pinned_value_the_goal_changes_and_a_named_test_are_warned(tmp_path: Path) -> None:
    import plan_symbols

    goal = ("It pins `actions/cache/restore@v4` and `Confirm and pay` to a SHA. "
            "`tests/integration/tests/theirs.rs` passes unchanged.")
    tag = 'uses = "actions/cache/restore@v4"\n'
    root = symbol_repo(tmp_path, goal, {"tests/test_runner_x.py": tag, "tests/integration/tests/theirs.rs": "fn t() {}\n"})
    found = plan_symbols.warnings(root, None, ["T001"])
    assert any("'actions/cache/restore@v4'" in w and "tests/test_runner_x.py (no task by name)" in w for w in found)
    assert not any("Confirm and pay" in w for w in found)  # words with spaces match prose, not pins
    assert any("names 1 test(s)" in w and "theirs.rs pass unchanged" in w for w in found)
    many = {f"tests/test_x{n}.py": tag for n in range(plan_symbols.MAX_LITERAL_FILES + 1)}
    crowded = symbol_repo(tmp_path / "b", goal, many)
    assert not any("restore@v4" in w for w in plan_symbols.warnings(crowded, None, ["T001"]))


def test_e_plan_health_prints_it_report_only_and_survives_a_fault(tmp_path: Path, capsys: Any, monkeypatch: Any) -> None:
    import plan_symbols

    root = symbol_repo(tmp_path, "It removes `Widget`.", {"tests/integration/tests/theirs.rs": "use core::Widget;\n"})
    state_file = write_state(root, st.new_state())
    assert ph.main(["--root", str(root), "--state", str(state_file), "T001", "--symbols"]) == 0
    out = capsys.readouterr().out
    assert "WARN T001: its goal changes struct `Widget`" in out and "1 report-only unowned-user warning(s) (D-3496)" in out
    assert ph.main(["--root", str(root), "--state", str(state_file), "T001", "--symbols", "--json"]) == 0
    assert len(json.loads(capsys.readouterr().out)[ph.SYMBOLS_KEY]) == 1
    monkeypatch.setattr(plan_symbols, "warnings", lambda *a: 1 / 0)
    assert ph.main(["--root", str(root), "--state", str(state_file), "T001", "--symbols"]) == 0
    assert "check (e) unavailable: ZeroDivisionError" in capsys.readouterr().out


def test_e_precision_spans_arguments_methods_and_new_variants(tmp_path: Path) -> None:
    """D-3496 review: a verb inside a span, an argument name, `.name` on another receiver and a new variant
    a wildcard arm absorbs are no warnings; a new variant matched exhaustively is, as a risk."""
    import plan_symbols

    owned = "pub enum Kind { A, B }\npub struct Seal;\nimpl Seal {\n    pub fn rotate_me(&self) {}\n}\npub fn seal_it() {}\n"
    user = "use core::Kind;\nfn t(k: Kind) { match k { Kind::A => {}, Kind::B => {} } }\nfn u(x: X) { x.rotate_me(); }\n"
    goal = ("It checks `X-Twilio-Signature` on `seal_it`. `run(db, seal_it)` moves rows. "
            "It renames `rotate_me`. It adds a new variant, `Kind::C`.")
    root = symbol_repo(tmp_path, goal, {"app/core/src/rename.rs": owned, "tests/integration/tests/theirs.rs": user})
    found = [w for w in plan_symbols.warnings(root, None, ["T001"]) if "goal changes" in w]
    assert len(found) == 1 and "enum `Kind`" in found[0] and "risk: exhaustive match" in found[0]
    (root / "tests/integration/tests/theirs.rs").write_text(user.replace("Kind::B => {}", "_ => {}"), encoding="utf-8")
    assert not any("goal changes" in w for w in plan_symbols.warnings(root, None, ["T001"]))


# ---- (f) pages without states (D-3837)

ROUTES_13 = ("## 12. Keeping this file true\n\n## 13. Routes\n\n| Method | Path | Module | Wired |\n|---|---|---|---|\n"
             "| GET | /q/{token} | portals | yes |\n| GET | /b/picks/{pick}/confirm | portals | T002 |\n"
             "| POST | /b/picks/{pick}/confirm | portals | T002 |\n| GET | /healthz | server | T003 |\n")
STATES_TS = 'const QUOTE_ROUTE = "/q/{token}";\nexport const PAGE_ENTRIES = [{ route: QUOTE_ROUTE }];\n'
FIXTURES_TS = 'const NOT_PAGES: readonly (readonly [string, string])[] = [\n  ["/b/billing/statement.csv", "a download"],\n];\n'


def pages_repo(tmp_path: Path, tasks: list[dict[str, Any]], states: str = STATES_TS) -> Path:
    root = make_repo(tmp_path, tasks)
    (root / "docs/architecture.md").write_text(ROUTES_13, encoding="utf-8")
    (root / "tests/a11y").mkdir(parents=True)
    (root / "tests/a11y/page_states.ts").write_text(states, encoding="utf-8")
    (root / "tests/a11y/fixtures.ts").write_text(FIXTURES_TS, encoding="utf-8")
    return root


def test_f_a_route_row_with_no_page_states_and_no_plan_for_them_is_warned(tmp_path: Path) -> None:
    """T261 before D-3836: its section 13 row turns `yes` in its change, the entry was a later task's."""
    import plan_pages

    later = plan_task("T004", deps=["T002"], goal="It adds the Confirm page's `PAGE_STATES` entry for `/b/picks/{pick}/confirm`.")
    root = pages_repo(tmp_path, [plan_task("T002", goal="It serves the Confirm page."), later,
                                 plan_task("T003", goal="It serves the health check.")])
    found = plan_pages.warnings(root, ["T002", "T003", "T004"])
    assert len(found) == 2 and "T002: serves `GET /b/picks/{pick}/confirm` (its section 13 row)" in found[0]
    assert "T003: serves `GET /healthz`" in found[1]  # NOT_PAGES is the way out for a route that is no page
    assert not any("POST" in w or "/q/{token}" in w for w in found)  # only GET rows; a `yes` row is main's


def test_f_its_own_plan_an_earlier_task_or_an_existing_entry_clears_it(tmp_path: Path) -> None:
    import plan_pages

    own = plan_task("T002", goal="It serves the Confirm page and adds its `PAGE_STATES` entry in `tests/a11y/page_states.ts`.")
    assert plan_pages.warnings(pages_repo(tmp_path / "a", [own]), ["T002"]) == []
    declines = plan_task("T002", goal="It serves the Confirm page. The route's `PAGE_STATES` entry is T004's; this task adds none.")
    assert len(plan_pages.warnings(pages_repo(tmp_path / "b", [declines]), ["T002"])) == 1
    first = plan_task("T001", goal="It adds `PAGE_STATES` for `/b/picks/{pick}/confirm` ahead of the route.")
    other = plan_task("T001", goal="It adds `PAGE_STATES` for `/q/{token}`.")
    serve = plan_task("T002", deps=["T001"], goal="It serves the Confirm page.")
    assert plan_pages.warnings(pages_repo(tmp_path / "c", [first, serve]), ["T002"]) == []
    assert len(plan_pages.warnings(pages_repo(tmp_path / "d", [other, serve]), ["T002"])) == 1
    covered = STATES_TS + 'const CONFIRM_ROUTE = "/b/picks/{pick}/confirm";\n'
    assert plan_pages.warnings(pages_repo(tmp_path / "e", [serve], covered), ["T002"]) == []


def test_f_a_get_route_a_goal_quotes_counts_unless_listed_a_stand_in_or_a_call(tmp_path: Path) -> None:
    import plan_pages

    goal = ("It serves `GET /terms` from `site`. The stand-in serves `GET /_stand_in/twilio/code`. "
            "`stand_ins/stripe.py` serves `GET /v1/refunds?payment_intent=`. It links `GET /q/{token}` and `GET /healthz`. "
            "It lists charges through Stripe's `GET /charges/list`. It reads `GET /v1/charges` after a dispute. "
            "Twilio's `GET /Accounts/x` stays.")
    root = pages_repo(tmp_path, [plan_task("T005", goal=goal)])
    found = plan_pages.warnings(root, ["T005"])
    assert len(found) == 1 and "T005: serves `GET /terms` (its goal)" in found[0]
    assert plan_pages.warnings(root, ["T999", "kit"]) == []


def test_f_plan_health_prints_it_report_only_and_survives_a_fault(tmp_path: Path, capsys: Any, monkeypatch: Any) -> None:
    import plan_pages

    root = pages_repo(tmp_path, [plan_task("T002", goal="It serves the Confirm page.")])
    state_file = write_state(root, st.new_state())
    assert ph.main(["--root", str(root), "--state", str(state_file), "T002", "--pages"]) == 0
    out = capsys.readouterr().out
    assert "WARN T002: serves `GET /b/picks/{pick}/confirm`" in out and "1 report-only page-states warning(s) (D-3837)" in out
    assert ph.main(["--root", str(root), "--state", str(state_file), "T002", "--pages", "--json"]) == 0
    assert len(json.loads(capsys.readouterr().out)[ph.PAGES_KEY]) == 1
    assert ph.main(["--root", str(root), "--state", str(state_file), "T002"]) == 0
    assert "page-states" not in capsys.readouterr().out  # only under --all or --pages
    monkeypatch.setattr(plan_pages, "warnings", lambda *a: 1 / 0)
    assert ph.main(["--root", str(root), "--state", str(state_file), "T002", "--pages"]) == 0
    assert "check (f) unavailable: ZeroDivisionError" in capsys.readouterr().out


def test_f_four_digit_task_ids_are_read(tmp_path: Path) -> None:
    import plan_pages

    assert plan_pages.TASK_ID.match("T1000") and plan_pages.TASK_ID.match("T999")
    assert plan_pages.TASK_ID.match("T10000") is None and plan_pages.TASK_ID.match("T12") is None
    assert plan_pages.DECLINES.search("The entry is T1000's; this task skips it.")
    assert plan_pages.DECLINES.search("The entry is T10000's; this task skips it.") is None
    root = pages_repo(tmp_path, [plan_task("T1000", goal="It serves `GET /terms` from `site`.")])
    found = plan_pages.warnings(root, ["T1000"])
    assert len(found) == 1 and "T1000: serves `GET /terms` (its goal)" in found[0]


def test_archived_reviews_resolve_only_in_pasted_decisions(tmp_path: Path) -> None:
    name = "2026-11-10-model-tiering.md"
    old = f"docs/reviews/{name}"
    moved = f"docs/archive/reviews/{name}"
    log = f"- **D-2506** Review `{old}` and `{old}:1`.\n"
    tasks = [plan_task("T001", decisions=["D-2506"]), plan_task("T002", reads=[old])]
    root = make_repo(tmp_path, tasks, log)
    assert problems(root, st.new_state(), "T001") == [
        f"T001: {moved} is named by D-2506, but no task owns it and it does not exist"
    ]
    (root / moved).parent.mkdir(parents=True)
    (root / moved).write_text("original review\n", encoding="utf-8")
    assert problems(root, st.new_state(), "T001") == []
    assert old in problems(root, st.new_state(), "T002")[0]
    sources = ph.gen_prompts.load_sources(root)
    assert f"`{moved}:1`" in ph.gen_prompts.decision_line(sources, "D-2506", "T001")
    assert (root / "docs/decisions.md").read_text(encoding="utf-8") == log
