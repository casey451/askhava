"""Tests for scripts/gen_prompts.py (fake tasks only)."""

from __future__ import annotations

import importlib.util
import json
import re
import subprocess
import sys
from pathlib import Path
from string import Template
from types import ModuleType
from typing import Any

import pytest

REPO_ROOT = Path(__file__).resolve().parent.parent
SCRIPT = REPO_ROOT / "scripts" / "gen_prompts.py"


def load_script() -> ModuleType:
    spec = importlib.util.spec_from_file_location("gen_prompts", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["gen_prompts"] = module
    spec.loader.exec_module(module)
    return module


gp = load_script()
TEMPLATE_TEXT = (REPO_ROOT / "kit/prompts/TEMPLATE.md").read_text(encoding="utf-8")


def fake_task(**over: Any) -> dict[str, Any]:
    task: dict[str, Any] = {
        "id": "T900",
        "slug": "fake-thing",
        "title": "Fake thing",
        "goal": "Do a fake thing.",
        "type": "build",
        "phase": 1,
        "stage": "2",
        "model": "claude-sonnet-5-5",
        "effort": "medium",
        "reviewer_model": "claude-opus-5-5",
        "review_areas": ["money"],
        "owns": ["app/fake.py"],
        "reads": ["docs/spec/fees.md"],
        "requirements": ["REQ-FAKE-001"],
        "tests": ["TD-FAKE-01", "J1"],
        "decisions": ["D-001"],
        "cites": ["BUILD_BRIEF.md:61"],
        "budget": {"files": 1, "lines": 50, "context_pct": 8},
        "checks": ["Ci", "Twin", "Ally"],
        "branch": "claude/task/T900-fake-thing",
        "prompt": "kit/prompts/T900.md",
    }
    task.update(over)
    return task


def gate_task() -> dict[str, Any]:
    return fake_task(id="T901", prompt=None, model=None, type="gate")


def make_repo(tmp_path: Path, tasks: list[dict[str, Any]]) -> Path:
    (tmp_path / "kit/prompts").mkdir(parents=True)
    (tmp_path / "kit/tasks.json").write_text(
        json.dumps({"tasks": tasks}), encoding="utf-8"
    )
    (tmp_path / "kit/prompts/TEMPLATE.md").write_text(TEMPLATE_TEXT, encoding="utf-8")
    return tmp_path


def test_render_names_everything() -> None:
    task = fake_task()
    text = gp.render(Template(TEMPLATE_TEXT), task)
    for item in (
        "claude-sonnet-5-5",
        "app/fake.py",
        "TD-FAKE-01",
        "J1",
        "REQ-FAKE-001",
        "claude/task/T900-fake-thing",
        "BUILD_BRIEF.md:61",
        "D-001",
    ):
        assert item in text


def test_render_empty_lists_use_note() -> None:
    text = gp.render(
        Template(TEMPLATE_TEXT), fake_task(reads=[], tests=[], review_areas=[])
    )
    assert gp.NONE_NOTE in text
    assert "areas: none" in text


def test_a_file_with_a_folder_says_where_new_code_goes(monkeypatch: pytest.MonkeyPatch) -> None:
    """D-7627: the folder beside an owned file is shown as room to grow, not as a file to change."""
    order = "app/example/src/order"
    monkeypatch.setitem(gp.CEILINGS, order + ".rs", 950)
    text = gp.owned_block([f"{order}.rs", f"{order}/", "tests/x.rs"])
    assert text.startswith(f"- `{order}.rs`\n- `tests/x.rs`\n- You also own `{order}/`: change the files already there")
    assert f"`{order}.rs` may not pass {gp.CEILINGS[order + '.rs']} lines" in text
    assert "do not count toward the file budget" in text
    assert "`app/x/src/y.rs` may not pass 800 lines" in gp.owned_block(["app/x/src/y.rs", "app/x/src/y/"])
    assert gp.owned_block(["app/x/"]) == "- `app/x/`"


def test_template_wording_rules() -> None:
    lowered = TEMPLATE_TEXT.lower()
    assert "introduction fee" in lowered and "by job size" not in lowered
    for banned in ("commission", "vetted", "best"):
        assert re.search(rf"\b{banned}\b", lowered) is None


def test_generate_skips_gates_and_check_passes(tmp_path: Path) -> None:
    root = make_repo(tmp_path, [fake_task(), gate_task()])
    assert gp.main(["--root", str(root)]) == 0
    assert (root / "kit/prompts/T900.md").is_file()
    assert not (root / "kit/prompts/T901.md").exists()
    assert gp.main(["--root", str(root), "--check"]) == 0


def test_check_fails_when_missing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path, [fake_task()])
    assert gp.main(["--root", str(root), "--check"]) == 1
    assert "missing" in capsys.readouterr().out


def test_check_fails_when_stale(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path, [fake_task()])
    gp.main(["--root", str(root)])
    path = root / "kit/prompts/T900.md"
    path.write_text(path.read_text(encoding="utf-8") + "\nextra\n", encoding="utf-8")
    assert gp.main(["--root", str(root), "--check"]) == 1
    assert "stale" in capsys.readouterr().out


def test_check_fails_when_tasks_change(tmp_path: Path) -> None:
    root = make_repo(tmp_path, [fake_task()])
    gp.main(["--root", str(root)])
    (root / "kit/tasks.json").write_text(
        json.dumps({"tasks": [fake_task(model="claude-opus-5-5")]}), encoding="utf-8"
    )
    assert gp.main(["--root", str(root), "--check"]) == 1


def test_check_fails_when_test_id_dropped(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path, [fake_task()])
    gp.main(["--root", str(root)])
    path = root / "kit/prompts/T900.md"
    text = path.read_text(encoding="utf-8").replace("TD-FAKE-01", "TD-REDACTED")
    path.write_text(text, encoding="utf-8")
    assert gp.main(["--root", str(root), "--check"]) == 1
    assert "stale" in capsys.readouterr().out


def test_real_prompts_are_current() -> None:
    assert gp.main(["--root", str(REPO_ROOT), "--check"]) == 0


def test_check_fails_on_orphan_prompt(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path, [fake_task()])
    gp.main(["--root", str(root)])
    (root / "kit/prompts/T777.md").write_text("old", encoding="utf-8")
    assert gp.main(["--root", str(root), "--check"]) == 1
    assert "orphan prompt with no task: T777.md" in capsys.readouterr().out


def test_missing_key_names_the_task(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    broken = fake_task()
    del broken["tests"]
    del broken["budget"]["lines"]
    root = make_repo(tmp_path, [broken])
    with pytest.raises(
        ValueError, match=r"task T900: missing required key\(s\): tests, budget.lines"
    ):
        gp.render(Template(TEMPLATE_TEXT), broken)
    assert gp.main(["--root", str(root)]) == 1
    assert "T900" in capsys.readouterr().out


def test_template_keeps_safety_rules() -> None:
    for phrase in (
        "Do not mark this task done",
        "Do not touch `claude/kit-state`",
        "do not force-push",
        "Fake data only",
        "Protected paths",
        "## Start routine",
        "## End routine",
        "matches the next task in `kit/state.json`",
        "Never weaken a test",
    ):
        assert phrase in TEMPLATE_TEXT


def test_fees_render_and_no_placeholder_left() -> None:
    text = gp.render(Template(TEMPLATE_TEXT), fake_task())
    assert "7% of the quote, $25 minimum, $299 maximum" in text
    assert "$$" not in text
    assert "${" not in text


def test_goal_equal_to_title_is_an_error() -> None:
    with pytest.raises(ValueError, match="goal repeats the title"):
        gp.render(Template(TEMPLATE_TEXT), fake_task(goal="Fake thing"))
    assert "## Goal\n\nDo a fake thing." in gp.render(Template(TEMPLATE_TEXT), fake_task())


def test_no_tests_changes_definition_of_done() -> None:
    text = gp.render(Template(TEMPLATE_TEXT), fake_task(tests=[], acceptance="The fake thing works."))
    assert gp.NO_TESTS_DONE in text
    assert gp.TESTS_DONE not in text
    assert "Acceptance: The fake thing works." in text
    assert gp.TESTS_DONE in gp.render(Template(TEMPLATE_TEXT), fake_task())


# --- P-1 (D-485): pasted sources, test commands, copy steps, derived context ---------------

SPEC_TEXT = (
    "# Spec: fake\n\nPrefix: `REQ`\n\n"
    "- **REQ-001** The fake rule holds at 9:00 sharp. Source: `src.md:1`.\n"
)
DESIGN_TEXT = (
    "# Test design\n\n## 5. The four end-to-end journeys\n\nEvery journey ends with the fake closing checks.\n\n"
    "**J1 Homeowner** (INT).\n1. A fake step.\n\n"
    "## 7. Catalog\n\n| ID | Kind | Layer | Covers | Cases |\n|---|---|---|---|---|\n"
    "| TD-REQ-01 | E | U | REQ-001 | 8:59:59 refused, 9:00:00 accepted |\n"
)
DECISION_TEXT = "# Decisions\n\n- **D-001** Question: " + "q" * 300 + " Choice: " + "x" * 900 + "\n"


def sourced_repo(tmp_path: Path, task: dict[str, Any]) -> Path:
    root = make_repo(tmp_path, [task])
    (root / "docs" / "spec").mkdir(parents=True)
    (root / "docs" / "spec" / "fake.md").write_text(SPEC_TEXT, encoding="utf-8")
    (root / "docs" / "test-design.md").write_text(DESIGN_TEXT, encoding="utf-8")
    (root / "docs" / "decisions.md").write_text(DECISION_TEXT, encoding="utf-8")
    (root / "src.md").write_text("The cited source line.\n", encoding="utf-8")
    return root


def pasted_task() -> dict[str, Any]:
    return fake_task(
        requirements=["REQ-001"], tests=["TD-REQ-01", "J1"], decisions=["D-001"], cites=["src.md:1"],
        reads=["docs/spec/fake.md"],
    )


def test_prompt_pastes_requirements_tests_journeys_decisions_and_cites(tmp_path: Path) -> None:
    root = sourced_repo(tmp_path, pasted_task())
    text = gp.render(Template(TEMPLATE_TEXT), pasted_task(), gp.load_sources(root))
    assert "**REQ-001** The fake rule holds at 9:00 sharp. (`docs/spec/fake.md:5`)" in text
    assert "**TD-REQ-01** (kind E; layers U; covers REQ-001): 8:59:59 refused, 9:00:00 accepted" in text
    assert "1. A fake step." in text and "Every journey ends with the fake closing checks." in text
    excerpt = "- **D-001** Choice: " + "x" * (gp.DECISION_CHOICE_CHARS - len("Choice: ")) + " …\n"
    assert excerpt in text  # only the choice is pasted, cut at its limit when it has no sentence end (D-3530)
    assert "Question:" not in text and "q" * 10 not in text  # the question stays in the log
    assert "- `src.md:1`: The cited source line." in text


def test_decision_excerpt_keeps_whole_sentences_of_the_choice() -> None:
    """D-3530: from "Choice:", whole sentences up to the limit; a "Choice," entry and one with no choice too."""
    opener = "Choice: " + "A" * 300 + ". "
    long_text = "Question: why? " + opener + "Then B. " + "Y" * gp.DECISION_CHOICE_CHARS + "."
    assert gp.decision_excerpt(long_text) == opener + "Then B. …"
    assert gp.decision_excerpt("Question: q. Choice, two parts. (1) A.") == "Choice, two parts. (1) A."
    assert gp.decision_excerpt("Question: short, no choice word.") == "Question: short, no choice word."
    assert gp.decision_excerpt("Choice: " + "z" * 900).endswith(" …")


def test_a_short_opener_never_stands_alone() -> None:
    """D-3530 review round 1: "Choice: no." before a long sentence is cut hard at the limit, not at "no."."""
    text = "Choice: no. The rule stays " + "w" * gp.DECISION_CHOICE_CHARS + "."
    excerpt = gp.decision_excerpt(text)
    assert excerpt == text[: gp.DECISION_CHOICE_CHARS].rstrip() + " …"
    assert len(excerpt) > gp.DECISION_CHOICE_CHARS // 2


def test_the_part_naming_the_task_is_pasted() -> None:
    """D-3530 review round 1: a multi-part choice also pastes the `**(n) T###.**` part naming the prompt's task."""
    text = "Choice. **(1) T001.** " + "Do one. " * 80 + "**(2) T002.** Do two for T002. **(3) T003.** Do three."
    excerpt = gp.decision_excerpt(text, "T002")
    assert excerpt.endswith(" **(2) T002.** Do two for T002.")
    assert "**(2) T002.**" not in gp.decision_excerpt(text, "T009")
    assert gp.decision_excerpt("Choice. **(1) T001.** Short.", "T001") == "Choice. **(1) T001.** Short."


def test_run_tests_block_maps_each_test_layer() -> None:
    owns = [
        "app/fake/src/rules.rs",
        "app/fake/src/tests/fee_tiers.rs",
        "tests/integration/tests/outbox.rs",
        "tests/security/ui/forge.rs",
        "tests/e2e/pick_flow.spec.ts",
        "tests/a11y/pick_forms.spec.ts",
        "tests/docs/test_terms.py",
    ]
    block = gp.run_tests_block(fake_task(owns=owns))
    assert "cargo test -p laftly-fake tests::fee_tiers" in block
    assert "cargo test -p laftly-integration --test outbox" in block
    assert "npx playwright test --config tests/e2e/playwright.config.ts tests/e2e/pick_flow.spec.ts" in block
    assert "npx playwright test --config tests/a11y/playwright.config.ts tests/a11y/pick_forms.spec.ts" in block
    assert "python3 -m pytest tests/docs/test_terms.py" in block
    assert "forge" not in block and "rules.rs" not in block
    assert gp.run_tests_block(fake_task(owns=["app/fake/src/rules.rs"])) == gp.NO_TEST_FILES


def test_copy_steps_only_for_tasks_that_own_copy() -> None:
    plain = gp.render(Template(TEMPLATE_TEXT), fake_task(owns=["app/fake/src/rules.rs"]))
    assert gp.COPY_SKIP in plain and gp.COPY_STEPS not in plain
    for path in ("app/site/templates/home.html", "app/site/static/site.css", "docs/legal/terms.md", "docs/copy/site.md"):
        text = gp.render(Template(TEMPLATE_TEXT), fake_task(owns=[path]))
        assert gp.COPY_STEPS in text, path
    assert "cold read (WORD-028)" in plain


def test_definition_of_done_has_no_unverifiable_items() -> None:
    text = gp.render(Template(TEMPLATE_TEXT), fake_task())
    assert "`bash scripts/smoke.sh` is green on your branch" in text
    for gone in ("Required checks pass on your commit", "Coverage does not drop", "A fresh-eyes review of the diff"):
        assert gone not in text
    assert "docs/architecture.md` section 2" in text and "docs/code-docs.md" in text


def test_context_is_derived_from_bytes_and_written_back(tmp_path: Path) -> None:
    task = pasted_task()
    task["owns"] = ["app/fake.rs"]
    task["reads"] = ["docs/spec/fake.md", "big.md"]
    root = sourced_repo(tmp_path, task)
    (root / "big.md").write_text("y" * 400_000, encoding="utf-8")
    (root / "app").mkdir()
    (root / "app" / "fake.rs").write_text("z" * 80_000, encoding="utf-8")
    assert gp.main(["--root", str(root)]) == 0
    stored = json.loads((root / "kit/tasks.json").read_text(encoding="utf-8"))["tasks"][0]["budget"]["context_pct"]
    prompt = (root / "kit/prompts/T900.md").read_text(encoding="utf-8")
    expected = -(-(len(prompt.encode()) + 480_000) * 100 // (4 * 200_000))
    assert stored == expected and f"{stored}% of the context window" in prompt
    assert gp.main(["--root", str(root), "--check"]) == 0


def test_check_prints_token_estimates_and_notes_drift(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path, [fake_task()])
    assert gp.main(["--root", str(root)]) == 0
    capsys.readouterr()
    (root / "app").mkdir()
    (root / "app" / "fake.py").write_text("q" * 200_000, encoding="utf-8")
    assert gp.main(["--root", str(root), "--check"]) == 0
    out = capsys.readouterr().out
    assert "T900: about" in out and "tokens" in out and "regenerate to refresh" in out


def test_strict_check_fails_a_stale_stored_budget(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """D-1036: --check notes drift, --check --strict fails it until the budgets are regenerated."""
    root = make_repo(tmp_path, [fake_task()])
    assert gp.main(["--root", str(root)]) == 0
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 0
    (root / "app").mkdir()
    (root / "app" / "fake.py").write_text("q" * 200_000, encoding="utf-8")
    capsys.readouterr()
    assert gp.main(["--root", str(root), "--check"]) == 0
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 1
    out = capsys.readouterr().out
    assert "ERROR T900: stored context_pct" in out and "regenerate" in out and "1 problems" in out
    assert gp.main(["--root", str(root)]) == 0
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 0


def test_settled_pct_keeps_a_close_stored_value_within_the_limit() -> None:
    """D-1075: within 3 points and the limit the stored value stays; otherwise the measurement is stored."""
    assert gp.settled_pct(fake_task(), 11) == 8 and gp.settled_pct(fake_task(), 5) == 8
    assert gp.settled_pct(fake_task(), 12) == 12 and gp.settled_pct(fake_task(), 4) == 4
    near = {"files": 1, "lines": 50}
    assert gp.settled_pct(fake_task(budget={**near, "context_pct": 44}), 46) == 46  # measured over build's 45
    assert gp.settled_pct(fake_task(budget={**near, "context_pct": 47}), 45) == 45  # stored over the limit
    assert gp.settled_pct(fake_task(type="harness", budget={**near, "context_pct": 47}), 45) == 47


def test_small_drift_neither_fails_strict_nor_rewrites_a_prompt(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """D-1075: growth within 3 points is no plan-change churn; past 3 points strict fails until regenerated."""
    root = make_repo(tmp_path, [fake_task()])
    assert gp.main(["--root", str(root)]) == 0
    tasks, prompt = (root / "kit/tasks.json").read_text(), (root / "kit/prompts/T900.md").read_text()
    (root / "app").mkdir()
    (root / "app" / "fake.py").write_text("q" * 16_000, encoding="utf-8")  # 4,000 tokens, 2 points
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 0
    assert gp.main(["--root", str(root)]) == 0
    assert (root / "kit/tasks.json").read_text() == tasks and (root / "kit/prompts/T900.md").read_text() == prompt
    (root / "app" / "fake.py").write_text("q" * 40_000, encoding="utf-8")  # 5 points
    capsys.readouterr()
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 1
    assert "ERROR T900: stored context_pct" in capsys.readouterr().out


def test_strict_fails_a_measurement_over_the_limit_even_when_stored(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """D-1075: the limit binds the measurement, not only the stored number validate_tasks reads."""
    root = make_repo(tmp_path, [fake_task()])
    (root / "app").mkdir()
    (root / "app" / "fake.py").write_text("q" * 400_000, encoding="utf-8")  # 50 points
    assert gp.main(["--root", str(root)]) == 0
    capsys.readouterr()
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 1
    assert "over its 45% limit" in capsys.readouterr().out


def test_strict_warns_when_the_decisions_log_nears_the_scan_limit(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """D-1075: the plan-change check prints pii_scan's size warning; it is a warning, not a problem."""
    root = make_repo(tmp_path, [fake_task()])
    (root / "docs").mkdir()
    (root / "docs" / "decisions.md").write_text("- **D-001** x\n" + "y" * 800, encoding="utf-8")
    monkeypatch.setattr(gp.pii_scan, "MAX_BYTES", 1_000)
    assert gp.main(["--root", str(root)]) == 0
    capsys.readouterr()
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 0
    assert "WARNING docs/decisions.md is 814 bytes" in capsys.readouterr().out


def test_owned_directories_count_nothing_and_owned_files_count_once(tmp_path: Path) -> None:
    """D-1036: a swept tree is not loaded; a directory read leaves out the owned files it holds."""
    root = make_repo(tmp_path, [fake_task()])
    (root / "tree").mkdir()
    (root / "tree" / "own.py").write_text("o" * 1_000, encoding="utf-8")
    (root / "tree" / "other.py").write_text("r" * 300, encoding="utf-8")
    (root / "swept").mkdir()
    (root / "swept" / "big.rs").write_text("s" * 50_000, encoding="utf-8")
    task = fake_task(owns=["swept/", "tree/own.py", "missing.py"], reads=["tree/", "tree/own.py", "docs/spec/x.md"])
    assert gp.context_bytes(root, task, "p" * 7) == 7 + 1_000 + 300
    reread = fake_task(owns=["tree/"], reads=["tree/"])
    assert gp.context_bytes(root, reread, "") == 1_300  # an owned directory is no reason to skip reading it


def test_four_digit_decisions_are_read_and_superseded(tmp_path: Path) -> None:
    """D-930: a D-1000 entry is pasted like any other and may supersede an older one; D-99 is no entry."""
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs" / "decisions.md").write_text(
        "- **D-001** Old.\n- **D-1000** New; it supersedes D-001.\n- **D-99** Too short.\n", encoding="utf-8"
    )
    src = gp.load_sources(tmp_path)
    assert set(src.decisions) == {"D-001", "D-1000"}
    assert src.superseded == {"D-001": "D-1000"}


def write_log(root: Path, entries: str, listed: dict[str, Any] | None = None) -> Any:
    """A decisions log and, when given, kit/superseded_decisions.json; the loaded sources."""
    (root / "docs").mkdir(exist_ok=True)
    (root / "docs" / "decisions.md").write_text(entries, encoding="utf-8")
    if listed is not None:
        (root / "kit").mkdir(exist_ok=True)
        (root / "kit" / "superseded_decisions.json").write_text(json.dumps(listed), encoding="utf-8")
    return gp.load_sources(root)


def test_a_partial_supersession_strikes_the_listed_words_and_pastes_the_successor(tmp_path: Path) -> None:
    """D-4051: a listed partial entry overrides a whole one, strikes its words, chains and keeps the rest live."""
    src = write_log(
        tmp_path,
        "- **D-100** Choice: (1) a 6-month price lock; (2) a refund rule stays.\n"
        "- **D-050** Choice: a 12-month lock.\n- **D-200** Choice: no price lock.\n",
        {
            "superseded": {"D-100": "D-200", "D-050": "D-100"},
            "partial": {"D-100": {"by": "D-200", "cut": "a 6-month price lock"}},
        },
    )
    assert src.superseded == {"D-050": "D-100"}
    assert src.partial == {"D-100": ("D-200", "a 6-month price lock")}
    pasted = gp.paste_decisions(src, ["D-050"])
    assert "**D-050** **(superseded by D-100;" in pasted
    assert "**D-100** **(partly superseded by D-200;" in pasted and "(2) a refund rule stays" in pasted
    assert "6-month" not in pasted and "[struck: superseded by D-200, never build it]" in pasted
    assert "**D-200** Choice: no price lock." in pasted  # the chain reaches the last successor


def test_a_listed_cut_that_is_not_in_the_decision_fails(tmp_path: Path) -> None:
    """D-4051: a reworded entry never silently pastes the dead rule as live."""
    with pytest.raises(ValueError, match="the cut listed for D-100"):
        write_log(tmp_path, "- **D-100** Choice: x.\n", {"partial": {"D-100": {"by": "D-200", "cut": "gone"}}})


@pytest.mark.parametrize(
    ("text", "whole", "partial"),
    [
        ("- **D-900** This supersedes D-530's sentence.\n", {}, {"D-530": ("D-900", "")}),
        ("- **D-900** It retires only D-465's lock.\n", {}, {"D-465": ("D-900", "")}),
        ("- **D-900** T368 drops D-3094's fallback.\n", {}, {"D-3094": ("D-900", "")}),
        ("- **D-900** Choice (amends D-4000 (4)): x.\n", {}, {"D-4000": ("D-900", "")}),
        ("- **D-900** This amends D-3334.\n", {}, {"D-3334": ("D-900", "")}),
        ("- **D-900** This retires D-123.\n", {"D-123": "D-900"}, {}),
        ("- **D-900** This supersedes D-123.\n", {"D-123": "D-900"}, {}),
    ],
)
def test_partial_and_whole_wording_is_read(
    tmp_path: Path, text: str, whole: dict[str, str], partial: dict[str, tuple[str, str]]
) -> None:
    """D-4051: "retires", "drops" and "amends" are read; a possessive or a part number is a partial supersession."""
    src = write_log(tmp_path, text)
    assert src.superseded == whole
    assert src.partial == partial


def test_strict_fails_when_the_decisions_log_is_within_a_tenth_of_the_scan_limit(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """D-1075: past 90% of MAX_BYTES the plan-change check fails, so the one session that can act must act."""
    root = make_repo(tmp_path, [fake_task()])
    (root / "docs").mkdir()
    (root / "docs" / "decisions.md").write_text("- **D-001** x\n" + "y" * 950, encoding="utf-8")
    monkeypatch.setattr(gp.pii_scan, "MAX_BYTES", 1_000)
    assert gp.main(["--root", str(root)]) == 0
    capsys.readouterr()
    assert gp.main(["--root", str(root), "--check", "--strict"]) == 1
    assert "over 90% of MAX_BYTES" in capsys.readouterr().out


def test_architecture_counts_its_layout_section_and_the_module_lines(tmp_path: Path) -> None:
    """D-1350: a read of docs/architecture.md counts section 2 and the lines naming the task's module."""
    root = make_repo(tmp_path, [fake_task()])
    (root / "docs").mkdir()
    layout = "## 2. Processes and code layout\nlayout line\n"
    other = "## 3. Modules\n| `fake` | owns things |\n| `other` | " + "x" * 5_000 + " |\nsee app/fake/src\n"
    (root / "docs/architecture.md").write_text("# Title\n" + layout + other, encoding="utf-8")
    module_lines = len("| `fake` | owns things |\n") + len("see app/fake/src\n")
    assert gp.architecture_bytes(root, "fake") == len(layout) + module_lines
    assert gp.architecture_bytes(root, None) == len(layout)
    task = fake_task(owns=[], reads=["docs/architecture.md"], module="fake")
    assert gp.context_bytes(root, task, "") == len(layout) + module_lines
    owner = fake_task(owns=["docs/architecture.md"], reads=["docs/architecture.md"])
    assert gp.context_bytes(root, owner, "") == (root / "docs/architecture.md").stat().st_size
    assert gp.architecture_bytes(tmp_path / "nowhere", "fake") == 0


def test_architecture_sections_a_prompt_cites_count_whole(tmp_path: Path) -> None:
    """D-1350 review: a prompt citing "architecture section 8" or "sections 7 to 9" counts those sections."""
    root = tmp_path
    (root / "docs").mkdir()
    sections = [f"## {n}. Part {n}\n" + "x" * (100 * n) + "\n" for n in range(1, 11)]
    (root / "docs/architecture.md").write_text("# Title\n" + "".join(sections), encoding="utf-8")
    size = {n: len(sections[n - 1]) for n in range(1, 11)}
    assert gp.cited_sections("`docs/architecture.md` sections 2, 4 and 10; architecture section 8") == {2, 4, 8, 10}
    assert gp.cited_sections("docs/architecture.md sections 7 to 9 brought up to date") == {7, 8, 9}
    assert gp.cited_sections("see section 5 of the brief") == set()
    assert gp.architecture_bytes(root, None, "architecture section 8") == size[2] + size[8]
    assert gp.architecture_bytes(root, None, "architecture.md sections 7 to 9") == size[2] + size[7] + size[8] + size[9]


LONG_GOAL = "Do a fake thing. " * 400  # 6,800 characters, over GOAL_CAP_CHARS (D-6055)


def capped_repo(tmp_path: Path, base_goal: str, goal: str, status: str = "QUEUED") -> tuple[Path, Path]:
    """A git repo whose committed plan has `base_goal`, with `goal` in the working tree, and a state file."""
    root = make_repo(tmp_path / "repo", [fake_task(goal=base_goal)])
    assert gp.main(["--root", str(root)]) == 0
    git = ["git", "-C", str(root), "-c", "user.name=Fake", "-c", "user.email=fake@example.invalid"]
    subprocess.run([*git, "init", "-q"], check=True)
    subprocess.run([*git, "add", "-A"], check=True)
    subprocess.run([*git, "commit", "-q", "-m", "base"], check=True)
    (root / "kit/tasks.json").write_text(json.dumps({"tasks": [fake_task(goal=goal)]}), encoding="utf-8")
    assert gp.main(["--root", str(root)]) == 0
    state = tmp_path / "state.json"
    state.write_text(json.dumps({"tasks": [{"id": "T900", "status": status}]}), encoding="utf-8")
    return root, state


def capped_check(root: Path, state: Path | str) -> int:
    return gp.main(["--root", str(root), "--check", "--base", "HEAD", "--state", str(state)])


def test_check_prints_each_goal_length(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(tmp_path, [fake_task(goal="Twelve chars")])
    assert gp.main(["--root", str(root)]) == 0
    capsys.readouterr()
    assert gp.main(["--root", str(root), "--check"]) == 0
    assert "% of the window, goal 12 chars" in capsys.readouterr().out


def test_a_grown_over_cap_queued_goal_fails(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root, state = capped_repo(tmp_path, LONG_GOAL, LONG_GOAL + "More.")
    capsys.readouterr()
    assert capped_check(root, state) == 1
    out = capsys.readouterr().out
    assert f"ERROR T900: goal {len(LONG_GOAL) + 5} chars, over the 5500 cap and grown from {len(LONG_GOAL)}" in out


def test_a_goal_crossing_the_cap_fails_and_one_at_the_cap_passes(tmp_path: Path) -> None:
    at_cap = "x" * gp.GOAL_CAP_CHARS
    root, state = capped_repo(tmp_path / "a", "short", at_cap)
    assert capped_check(root, state) == 0
    root, state = capped_repo(tmp_path / "b", "short", at_cap + "x")
    assert capped_check(root, state) == 1


def test_a_new_over_cap_task_the_state_does_not_list_fails(tmp_path: Path) -> None:
    root, state = capped_repo(tmp_path, "short", LONG_GOAL)
    state.write_text(json.dumps({"tasks": []}), encoding="utf-8")
    assert capped_check(root, state) == 1


def test_an_unchanged_or_shrunk_over_cap_goal_only_warns(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root, state = capped_repo(tmp_path / "a", LONG_GOAL, LONG_GOAL)
    capsys.readouterr()
    assert capped_check(root, state) == 0
    assert f"WARN T900: goal {len(LONG_GOAL)} chars, over the 5500 cap (not grown)" in capsys.readouterr().out
    root, state = capped_repo(tmp_path / "b", LONG_GOAL + "More.", LONG_GOAL)
    assert capped_check(root, state) == 0


def test_a_done_task_over_the_cap_is_ignored(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root, state = capped_repo(tmp_path, "short", LONG_GOAL, status="DONE")
    capsys.readouterr()
    assert capped_check(root, state) == 0
    assert "WARN" not in capsys.readouterr().out


def test_an_unreadable_state_or_base_only_reports(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root, state = capped_repo(tmp_path, "short", LONG_GOAL)
    capsys.readouterr()
    assert capped_check(root, tmp_path / "missing.json") == 0
    out = capsys.readouterr().out
    assert f"WARN T900: goal {len(LONG_GOAL)} chars, over the 5500 cap (state or base unread)" in out
    assert gp.main(["--root", str(root), "--check", "--base", "no-such-ref", "--state", str(state)]) == 0
    assert "state or base unread" in capsys.readouterr().out


def test_the_goal_cap_leaves_every_prompt_byte_identical(tmp_path: Path) -> None:
    root, state = capped_repo(tmp_path, LONG_GOAL, LONG_GOAL)
    task = json.loads((root / "kit/tasks.json").read_text(encoding="utf-8"))["tasks"][0]
    assert capped_check(root, state) == 0
    rendered = gp.render(Template(TEMPLATE_TEXT), task, gp.load_sources(root))
    assert (root / "kit/prompts/T900.md").read_text(encoding="utf-8") == rendered
    assert "chars" not in rendered.replace(LONG_GOAL, "")


def test_a_branch_behind_main_is_judged_against_its_merge_base(tmp_path: Path) -> None:
    """main trims an over-cap goal after this branch forked: the default base (merge base, D-6056) passes."""
    root, state = capped_repo(tmp_path, LONG_GOAL + "More.", LONG_GOAL + "More.")
    git = ["git", "-C", str(root), "-c", "user.name=Fake", "-c", "user.email=fake@example.invalid"]
    subprocess.run([*git, "commit", "-q", "--allow-empty", "-am", "branch"], check=True)
    fork = subprocess.run([*git, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
    subprocess.run([*git, "checkout", "-q", "-b", "main-side"], check=True)
    (root / "kit/tasks.json").write_text(json.dumps({"tasks": [fake_task(goal=LONG_GOAL)]}), encoding="utf-8")
    assert gp.main(["--root", str(root)]) == 0
    subprocess.run([*git, "commit", "-q", "-am", "trim"], check=True)
    subprocess.run([*git, "update-ref", "refs/remotes/origin/main", "HEAD"], check=True)
    subprocess.run([*git, "checkout", "-q", fork], check=True)
    assert gp.merge_base(root) == fork
    assert gp.main(["--root", str(root), "--check", "--state", str(state)]) == 0
    assert gp.main(["--root", str(root), "--check", "--base", "origin/main", "--state", str(state)]) == 1


def test_the_default_base_still_fails_this_branchs_own_growth(tmp_path: Path) -> None:
    root, state = capped_repo(tmp_path, LONG_GOAL, LONG_GOAL + "More.")
    git = ["git", "-C", str(root)]
    subprocess.run([*git, "update-ref", "refs/remotes/origin/main", "HEAD"], check=True)
    assert gp.main(["--root", str(root), "--check", "--state", str(state)]) == 1


def test_no_merge_base_or_malformed_entries_only_report(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root, state = capped_repo(tmp_path, "short", LONG_GOAL)
    assert gp.merge_base(root) is None
    capsys.readouterr()
    assert gp.main(["--root", str(root), "--check", "--state", str(state)]) == 0
    assert "state or base unread" in capsys.readouterr().out
    state.write_text(json.dumps({"tasks": [{"status": "DONE"}, "junk", {"id": "T900", "status": "DONE"}]}),
                     encoding="utf-8")
    assert capped_check(root, state) == 0
    assert "WARN" not in capsys.readouterr().out


def test_check_reads_four_digit_prompts_in_number_order(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path / "a", [fake_task()])
    gp.main(["--root", str(root)])
    for name in ("T1000.md", "T999.md", "T10000.md", "T12.md"):
        (root / "kit/prompts" / name).write_text("old", encoding="utf-8")
    assert gp.main(["--root", str(root), "--check"]) == 1
    out = capsys.readouterr().out
    assert out.index("orphan prompt with no task: T999.md") < out.index("orphan prompt with no task: T1000.md")
    assert "T10000.md" not in out and "T12.md" not in out
    later = make_repo(tmp_path / "b", [fake_task(id="T1000", branch="claude/task/T1000-fake-thing", prompt="kit/prompts/T1000.md")])
    gp.main(["--root", str(later)])
    assert gp.main(["--root", str(later), "--check"]) == 0
