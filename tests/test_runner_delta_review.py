"""The delta re-review after a findings round behind kit/runner.json `delta_review` (D-6060, D-6061, D-6101, T903):
the switch is on only for JSON `true`; off, the hand-off and every runner-log row are today's (no new key); on, the
hand-off carries `"delta_review": true`; the workflow's delta sentences (steps 4, 4b and 4c) are read only when the
hand-off carries it, scoped to the NEW reviewer after `REVIEW-VERDICT: FINDINGS`, and every other reviewer keeps the
whole diff. Pure: fake data, no network, no git."""

from __future__ import annotations

import json
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest
import yaml

from runner import __main__ as entry, state as st
from test_runner_after_smoke import WORKFLOW, _step
from test_runner_live import NOW

ROOT = Path(__file__).resolve().parent.parent
TODAY_KEYS = {"session", "task", "branch", "prompt", "model", "reviewer_model", "last_failure", "goal", "resync",
              "decision_ids", "branch_ready", "base", "branch_note", "continued_from", "branch_prepared",
              "remote_at_start", "branch_start", "hand_in_by", "smoke", "budget"}
ROW_KEYS = {"result", "session", "starter", "runner_sha", "changed", "log"}
MAIN_ARGS = ("--model ${{ steps.session-model.outputs.model || 'claude-sonnet-5-5' }} --allowedTools "
             "\"Bash,Read,Write,Edit,MultiEdit,Glob,Grep,Agent,TodoWrite,WebFetch,WebSearch\" --disallowedTools \"SendMessage\"")
ON = "when the handoff carries `delta_review`"


def _settings(root: Path, text: str | None) -> Path:
    path = root / "kit" / "runner.json"
    if text is not None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return path


@pytest.mark.parametrize("text", [
    None, "{}", '{"delta_review": false}', '{"delta_review": null}', '{"delta_review": 1}', '{"delta_review": "true"}',
    '{"delta_review": []}', '[true]', "{not json", '{"delta_review": "yes"}',
])
def test_the_switch_is_off_unless_the_value_is_json_true(text: str | None, tmp_path: Path) -> None:
    assert entry.delta_review(_settings(tmp_path, text)) is False


def test_the_switch_is_on_for_json_true(tmp_path: Path) -> None:
    assert entry.delta_review(_settings(tmp_path, '{"delta_review": true, "lanes": 2}')) is True


def test_the_kit_setting_is_on_with_its_note() -> None:
    settings = json.loads((ROOT / "kit" / "runner.json").read_text(encoding="utf-8"))
    assert settings["delta_review"] is True and "D-6060" in settings["delta_review_note"]  # on since D-6173
    assert entry.delta_review(ROOT / "kit" / "runner.json") is True


def _env(rows: list[dict[str, Any]], **fields: Any) -> SimpleNamespace:  # fields: K10's state entry only
    state = st.claim(st.with_task({"schema": 1, "lease": None, "tasks": []}, "K10", **fields), "K10", "a", NOW)
    return SimpleNamespace(last_state=state, first_state=state, dry_run=True, prepared={}, starter="actions",
                           runner_sha="x", log=[], write_cycle_log=rows.append, branch_for=lambda tid: f"claude/task/{tid}-x")


def _cfg() -> SimpleNamespace:
    return SimpleNamespace(session="a", graph=[{"id": "K10", "deps": []}], models={}, lanes=1)


# T921 (D-6175 item 1, D-6188): on, only a task whose graph record's `review_areas` are a nonempty list of
# accessibility, docs or harness gets the key; every other, unknown, mixed or missing list has none.
ON_JSON = '{"delta_review": true}'
ALLOWED = [["accessibility"], ["docs"], ["harness"], ["accessibility", "docs", "harness"], ["docs", "harness"]]
# Each excluded area, aliases (compliance covers consent), mixed lists, unknown, case and space variants, malformed.
DENIED = ([[area] for area in ("money", "privacy", "security", "recovery", "licensing", "compliance", "safety",
                               "child safety", "child_safety", "consent", "unknown", "Harness", "DOCS", " docs", "docs ", "")]
          + [["harness", "security"], ["docs", "money"], ["accessibility", "compliance"], ["harness", "Docs"], [],
             ["harness", 1], [None], [["harness"]], [{"area": "docs"}], None, "harness", {"harness": True}, 1, True])


def _areas_cfg(**fields: Any) -> SimpleNamespace:
    """K10's graph record with `fields`; `_cfg()` above is the original fixture with no `review_areas` (denied)."""
    return SimpleNamespace(session="a", graph=[{"id": "K10", "deps": [], **fields}], models={}, lanes=1)


def _claim(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, text: str | None,
           cfg: SimpleNamespace | None = None, env: SimpleNamespace | None = None) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    """A real `main` claim (run stubbed to `handed_off`) with `text` as kit/runner.json: the hand-off main printed on
    stdout (checked equal to a direct write_handoff) and the rows. Default task: an explicitly allowed area."""
    _settings(tmp_path, text)
    monkeypatch.setattr(entry, "ROOT", tmp_path)
    rows: list[dict[str, Any]] = []
    cfg = cfg or _areas_cfg(review_areas=["harness"])
    env = env or _env([])
    env.write_cycle_log = rows.append
    monkeypatch.setattr(entry, "build", lambda args, outbox: (cfg, env))
    monkeypatch.setattr(entry, "run", lambda args, c, e: "handed_off")
    lines: list[str] = []
    monkeypatch.setattr(entry, "print", lines.append, raising=False)  # main's stdout, line by line
    assert entry.main(["--dry-run"]) == 0
    printed = json.loads(lines[-1])["handoff"]
    assert printed == entry.write_handoff(cfg, env)  # type: ignore[arg-type]  # reason: stand-ins for Config and GitHubEnv
    return printed, rows


@pytest.mark.parametrize("text", [None, '{"delta_review": false}', '{"delta_review": "true"}'])
def test_off_the_hand_off_and_the_row_are_todays(text: str | None, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    info, rows = _claim(tmp_path, monkeypatch, text)
    assert set(info) == TODAY_KEYS and "delta_review" not in json.dumps(info)
    assert [set(row) for row in rows] == [ROW_KEYS]


def test_on_the_hand_off_carries_it_and_the_row_gains_no_key(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    info, rows = _claim(tmp_path, monkeypatch, '{"delta_review": true}')
    assert info["delta_review"] is True and set(info) == TODAY_KEYS | {"delta_review"}
    assert [set(row) for row in rows] == [ROW_KEYS]
    _settings(tmp_path, '{"delta_review": false}')
    assert "delta_review" not in entry.write_handoff(_areas_cfg(review_areas=["harness"]), _env([])), "a later claim with the switch off has no key"  # type: ignore[arg-type]  # reason: stand-ins


def test_the_hand_off_file_carries_the_key_only_when_on(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(entry, "ROOT", tmp_path)
    (tmp_path / ".git").mkdir()
    env = _env([])
    env.dry_run = False
    for text, areas, on in ((ON_JSON, ["harness"], True), ("{}", ["harness"], False), (ON_JSON, None, False),
                            (ON_JSON, ["harness", "security"], False), (ON_JSON, ["Docs"], False)):
        _settings(tmp_path, text)
        entry.write_handoff(_areas_cfg(review_areas=areas), env)  # type: ignore[arg-type]  # reason: stand-ins for Config and GitHubEnv
        written = json.loads((tmp_path / entry.HANDOFF).read_text(encoding="utf-8"))
        assert ("delta_review" in written) is on and written.get("delta_review", True) is True, (text, areas)


@pytest.mark.parametrize("areas", ALLOWED)
def test_on_an_allowed_area_list_carries_the_key(areas: list[str], tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    info, rows = _claim(tmp_path, monkeypatch, ON_JSON, _areas_cfg(review_areas=areas))
    assert info["delta_review"] is True and set(info) == TODAY_KEYS | {"delta_review"}
    assert [set(row) for row in rows] == [ROW_KEYS]


@pytest.mark.parametrize("areas", DENIED)
def test_on_a_denied_unknown_or_malformed_list_has_no_key(areas: Any, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    off, off_rows = _claim(tmp_path, monkeypatch, "{}", _areas_cfg(review_areas=areas))
    info, rows = _claim(tmp_path, monkeypatch, ON_JSON, _areas_cfg(review_areas=areas))
    assert set(info) == TODAY_KEYS and info == off, "absent, never false; every other field as with the switch off"
    assert [set(row) for row in rows] == [ROW_KEYS] and rows == off_rows


@pytest.mark.parametrize("cfg, env", [
    (_cfg(), _env([])),  # the original fixture: no review_areas at all
    (_cfg(), _env([], review_areas=["docs"])),  # state-only areas never clear it
    (SimpleNamespace(session="a", graph=[{"id": "K11", "deps": [], "review_areas": ["docs"]}], models={}, lanes=1),
     _env([], review_areas=["docs"])),  # no graph record: non-plan work
    (SimpleNamespace(session="a", graph=[], models={}, lanes=1), _env([])),
])
def test_on_a_missing_record_or_area_has_no_key(cfg: SimpleNamespace, env: SimpleNamespace, tmp_path: Path,
                                                 monkeypatch: pytest.MonkeyPatch) -> None:
    info, rows = _claim(tmp_path, monkeypatch, ON_JSON, cfg, env)
    assert set(info) == TODAY_KEYS and [set(row) for row in rows] == [ROW_KEYS]


@pytest.mark.parametrize("text", [None, '{"delta_review": false}', '{"delta_review": "true"}', "{not json", "dir"])
@pytest.mark.parametrize("areas", [["harness"], ["accessibility", "docs"], ["security"], None])
def test_off_no_task_carries_the_key(text: str | None, areas: Any, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    if text == "dir":  # unreadable: kit/runner.json is a directory
        (tmp_path / "kit" / "runner.json").mkdir(parents=True)
    info, rows = _claim(tmp_path, monkeypatch, None if text == "dir" else text, _areas_cfg(review_areas=areas))
    assert set(info) == TODAY_KEYS and [set(row) for row in rows] == [ROW_KEYS]


def test_the_allowed_set_is_inside_the_validators_areas() -> None:
    from validate_tasks import AREAS  # scripts/ is on sys.path (conftest)

    assert entry.DELTA_REVIEW_AREAS == {"accessibility", "docs", "harness"} and entry.DELTA_REVIEW_AREAS < AREAS
    assert not entry.DELTA_REVIEW_AREAS & {"money", "privacy", "security", "recovery", "licensing", "compliance"}


# ---- the session prompt


def test_every_delta_sentence_is_read_only_when_the_hand_off_carries_it() -> None:
    text = WORKFLOW.read_text(encoding="utf-8")
    four, four_b, four_c = _step(text, "4."), _step(text, "4b."), _step(text, "4c.")
    for label, step in (("4.", four), ("4b.", four_b), ("4c.", four_c)):
        assert ON in step, label
    assert "The one exception, only when the handoff carries `delta_review`" in four
    assert four.index("reviews the whole diff against main as usual (D-4720).") < four.index("The one exception")
    assert "Name in your report the 40-hex head your own `git rev-parse HEAD` printed." in four
    told = four[four.index("The one exception"):four.index("Name in your report the 40-hex head")]
    assert "tell every reviewer of step 4, before it runs (reviewer 1 and each NEW reviewer" in told
    assert "reviewer of the findings round" not in told, "reviewer 1 must be told before its verdict"
    assert "reads the delta and the touched files' whole diffs as step 4c says instead" in four_b
    assert four_c.index("every gate of steps 5 and 5b still applies.") < four_c.index(ON), "an insertion after today's text"
    assert ON in four_c.split("every gate of steps 5 and 5b still applies.")[1].split(". ")[0], "the first delta sentence is gated"


def test_the_delta_text_is_scoped_and_names_every_rule() -> None:
    four_c = _step(WORKFLOW.read_text(encoding="utf-8"), "4c.")
    delta = four_c[four_c.index(ON):]
    for words in ("only for the NEW reviewer of steps 4 and 4c after a `REVIEW-VERDICT: FINDINGS`",
                  "the reviewed head is the 40-hex head reviewer 1's own `git rev-parse HEAD` printed",
                  "before the fix-round worker starts, run `git rev-parse HEAD` on the task branch only as a mismatch check",
                  "give reviewer 1's head and its report to the NEW reviewer", "verify each finding as fixed or not fixed",
                  "`git diff <reviewed head>..HEAD`", "`git diff --name-status <reviewed head>..HEAD`",
                  "deletions and renames included, both paths", "that file's whole current diff against main",
                  "On any mismatch or missing value (no recorded reviewed head)", "`git rev-list --merges <reviewed head>..HEAD`",
                  "the NEW reviewer reviews the whole diff against main as usual",
                  "it still runs `git rev-parse HEAD` itself and approves the new head",
                  "the `--after` proof (D-3728) and step 4's DOC-ONLY rule are unchanged"):
        assert words in delta, words


def test_every_other_reviewer_keeps_the_whole_diff() -> None:
    text = WORKFLOW.read_text(encoding="utf-8")
    delta = _step(text, "4c.")[_step(text, "4c.").index(ON):]
    assert ("The reviewers of step 3c, step 5a, step 5b, a `review_missing` hold and a `suites_red` fix round, and every "
            "reviewer while the handoff has no `delta_review`, review the whole diff.") in delta
    for label in ("3c.", "5.", "5a.", "5b."):
        assert "delta_review" not in _step(text, label), label
    assert "it reviews the whole diff against main as usual (D-4720)" in _step(text, "4.")


def test_claude_args_are_mains() -> None:
    steps = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))["jobs"]
    claude = next(s for job in steps.values() for s in job.get("steps", []) if s.get("id") == "claude")
    assert claude["with"]["claude_args"] == MAIN_ARGS
