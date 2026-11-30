"""The worker-only effort behind kit/runner.json `effort_tasks` (D-6060, D-6061, D-6101, T904): the list is `[]`
unless it is a list of strings; empty, the hand-off and every runner-log row are today's (no new key); a listed task
on a first attempt (`attempts` 0, a free requeue included) that is not a resync carries its `effort`, and each
`--after` row of that attempt records `effort_applied` (the passed level, else `unknown`); no claim or `--renew` row
gains a key; the workflow applies it to step 3's worker only. Pure: fake data, no network, no git."""

from __future__ import annotations

import json
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest

from runner import __main__ as entry, state as st
from test_runner_after_smoke import WORKFLOW, _step
from test_runner_delta_review import MAIN_ARGS, ROW_KEYS, TODAY_KEYS
from test_runner_delta_review import test_claude_args_are_mains as _claude_args_are_mains
from test_runner_live import NOW

ROOT = Path(__file__).resolve().parent.parent
LISTED = '{"effort_tasks": ["K10"]}'
ON = "Only when the handoff carries `effort`"


def _settings(root: Path, text: str | None) -> Path:
    path = root / "kit" / "runner.json"
    if text is not None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return path


@pytest.mark.parametrize("text", [
    None, "{}", '{"effort_tasks": null}', '{"effort_tasks": "K10"}', '{"effort_tasks": ["K10", 1]}',
    '{"effort_tasks": {"K10": true}}', '["K10"]', "{not json", '{"effort_tasks": [null]}',
])
def test_the_list_is_empty_unless_a_list_of_strings(text: str | None, tmp_path: Path) -> None:
    assert entry.effort_tasks(_settings(tmp_path, text)) == []


def test_a_list_of_strings_is_kept(tmp_path: Path) -> None:
    assert entry.effort_tasks(_settings(tmp_path, '{"effort_tasks": ["K10", "T001"], "lanes": 2}')) == ["K10", "T001"]


def test_the_kit_setting_ships_empty_with_its_note() -> None:
    settings = json.loads((ROOT / "kit" / "runner.json").read_text(encoding="utf-8"))
    assert settings["effort_tasks"] == [] and "D-6060" in settings["effort_tasks_note"]
    assert entry.effort_tasks(ROOT / "kit" / "runner.json") == []


def _state(attempts: int = 0) -> dict[str, Any]:
    return st.claim(st.with_task({"schema": 1, "lease": None, "tasks": []}, "K10", attempts=attempts), "K10", "a", NOW)


def _env(rows: list[dict[str, Any]], state: dict[str, Any] | None = None, **prepared: Any) -> SimpleNamespace:
    state = state or _state()
    return SimpleNamespace(last_state=state, first_state=state, dry_run=True, prepared=prepared, starter="actions",
                           runner_sha="x", log=[], write_cycle_log=rows.append, branch_for=lambda tid: f"claude/task/{tid}-x")


def _cfg(session: str = "a", effort: str = "low") -> SimpleNamespace:
    return SimpleNamespace(session=session, graph=[{"id": "K10", "deps": [], "effort": effort}], models={}, lanes=1)


def _handoff(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, text: str | None, env: SimpleNamespace,
             cfg: SimpleNamespace | None = None) -> dict[str, Any]:
    _settings(tmp_path, text)
    monkeypatch.setattr(entry, "ROOT", tmp_path)
    info: dict[str, Any] = entry.write_handoff(cfg or _cfg(), env)  # type: ignore[arg-type]  # reason: stand-ins
    return info


def _main(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, argv: list[str], result: str,
          handoff: dict[str, Any] | None) -> list[dict[str, Any]]:
    """A real `main` (build and run stubbed) with `handoff` as the hand-off file: the runner-log rows."""
    monkeypatch.setattr(entry, "ROOT", tmp_path)
    if handoff is not None:
        (tmp_path / ".git").mkdir(exist_ok=True)
        (tmp_path / entry.HANDOFF).write_text(json.dumps(handoff), encoding="utf-8")
    rows: list[dict[str, Any]] = []
    env, cfg = _env(rows), _cfg()
    monkeypatch.setattr(entry, "build", lambda args, outbox: (cfg, env))
    monkeypatch.setattr(entry, "run", lambda args, c, e: result)
    assert entry.main(argv) == 0
    return rows


# ---- off: today's hand-off and rows


@pytest.mark.parametrize("text", [None, "{}", '{"effort_tasks": []}', '{"effort_tasks": ["K10", 2]}'])
def test_off_the_hand_off_is_todays(text: str | None, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    info = _handoff(tmp_path, monkeypatch, text, _env([]))
    assert set(info) == TODAY_KEYS and "effort" not in json.dumps(info)
    plain = _handoff(tmp_path / "plain", monkeypatch, None, _env([]))
    assert {k: v for k, v in info.items() if k != "budget"} == {k: v for k, v in plain.items() if k != "budget"}


@pytest.mark.parametrize("argv,result", [
    (["--dry-run"], "handed_off"), (["--after", "--dry-run"], "handed_in"), (["--after", "--dry-run"], "prehandin_red"),
    (["--after"], "handed_in"), (["--renew", "--dry-run"], "renewed"),
])
def test_off_no_row_gains_a_key(argv: list[str], result: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    rows = _main(tmp_path, monkeypatch, argv, result, {"session": "a", "task": "K10"})
    assert [set(row) for row in rows] == [ROW_KEYS]


def test_off_after_with_an_argument_still_adds_no_key(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    rows = _main(tmp_path, monkeypatch, ["--after", "--dry-run", "--effort-applied", "low"], "handed_in", {"session": "a"})
    assert [set(row) for row in rows] == [ROW_KEYS]


# ---- on: who carries `effort`


def test_a_listed_first_attempt_carries_its_effort(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    info = _handoff(tmp_path, monkeypatch, LISTED, _env([]))
    assert info["effort"] == "low" and set(info) == TODAY_KEYS | {"effort"}
    assert _handoff(tmp_path, monkeypatch, LISTED, _env([]), _cfg(effort="high"))["effort"] == "high"


def test_a_listed_free_requeue_keeps_it(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    freed = st.release_dead(_state(), {"a"})
    assert int(st.entry(freed, "K10")["attempts"]) == 0
    again = st.claim(freed, "K10", "b", NOW)
    assert _handoff(tmp_path, monkeypatch, LISTED, _env([], again), _cfg(session="b"))["effort"] == "low"


@pytest.mark.parametrize("case", ["retry", "resync", "unlisted", "bad_label"])
def test_a_retry_a_resync_an_unlisted_task_and_a_bad_label_carry_none(
        case: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = {"retry": _env([], _state(attempts=1)), "resync": _env([], resync=True)}.get(case, _env([]))
    text = '{"effort_tasks": ["T001"]}' if case == "unlisted" else LISTED
    info = _handoff(tmp_path, monkeypatch, text, env, _cfg(effort="xhigh" if case == "bad_label" else "low"))
    assert "effort" not in info


def test_the_hand_off_file_carries_the_key_only_when_listed(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    (tmp_path / ".git").mkdir()
    env = _env([])
    env.dry_run = False
    for text, on in ((LISTED, True), ('{"effort_tasks": []}', False)):
        _handoff(tmp_path, monkeypatch, text, env)
        assert ("effort" in json.loads((tmp_path / entry.HANDOFF).read_text(encoding="utf-8"))) is on


# ---- on: the --after rows


@pytest.mark.parametrize("argv,result,applied", [
    (["--after", "--dry-run", "--effort-applied", "low"], "handed_in", "low"),
    (["--after", "--dry-run", "--effort-applied", "max"], "prehandin_red", "max"),
    (["--after", "--dry-run"], "handed_in", "unknown"),
    (["--after", "--dry-run", "--effort-applied", "lowest; rm"], "handed_in", "unknown"),
    (["--after", "--effort-applied", "medium"], "handed_in", "medium"),
])
def test_each_after_row_records_effort_applied(argv: list[str], result: str, applied: str, tmp_path: Path,
                                               monkeypatch: pytest.MonkeyPatch) -> None:
    rows = _main(tmp_path, monkeypatch, argv, result, {"session": "a", "task": "K10", "effort": "low"})
    assert rows == [{**rows[0], "effort_applied": applied}] and set(rows[0]) == ROW_KEYS | {"effort_applied"}


def test_the_final_row_reads_the_hand_off_before_it_is_removed(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    rows = _main(tmp_path, monkeypatch, ["--after", "--effort-applied", "high"], "handed_in", {"effort": "low"})
    assert not (tmp_path / entry.HANDOFF).exists() and rows[0]["effort_applied"] == "high"


@pytest.mark.parametrize("argv,result", [(["--dry-run"], "handed_off"), (["--renew", "--dry-run"], "renewed")])
def test_no_claim_or_renew_row_gains_a_key(argv: list[str], result: str, tmp_path: Path,
                                           monkeypatch: pytest.MonkeyPatch) -> None:
    _settings(tmp_path, LISTED)
    rows = _main(tmp_path, monkeypatch, argv, result, {"session": "a", "task": "K10", "effort": "low"})
    assert [set(row) for row in rows] == [ROW_KEYS]


def test_effort_applied_needs_after(capsys: pytest.CaptureFixture[str]) -> None:
    with pytest.raises(SystemExit):
        entry.parse_args(["--renew", "--effort-applied", "low"])
    assert "--effort-applied needs --after" in capsys.readouterr().err
    assert entry.parse_args(["--after", "--effort-applied", "low"]).effort_applied == "low"


# ---- the session prompt


def test_the_effort_sentence_is_read_only_when_the_hand_off_carries_it() -> None:
    three = _step(WORKFLOW.read_text(encoding="utf-8"), "3.")
    last = 'commit, write the progress note and return at once." (D-6028).'
    assert three.index(last) < three.index(ON), "an insertion after today's text"
    assert three.count("effort") == three[three.index(ON):].count("effort"), "no effort text before the gate"


def test_the_effort_sentence_names_the_worker_only() -> None:
    text = WORKFLOW.read_text(encoding="utf-8")
    sentence = _step(text, "3.")[_step(text, "3.").index(ON):]
    assert "on this step's worker subagent call, and on its step 3d replacement after a refused model" in sentence
    assert "and on no other subagent; the session itself keeps its effort" in sentence
    assert "reviewer" not in sentence and "claude_args" not in sentence and "fix-round" not in sentence
    for label in ("3d.", "4.", "4b.", "4c.", "5a.", "5b."):
        assert "effort" not in _step(text, label), label


def test_step_5_names_effort_applied() -> None:
    five = _step(WORKFLOW.read_text(encoding="utf-8"), "5.")
    gated = five[five.index(ON):]
    assert "add `--effort-applied <the effort step 3's worker ran at, or unknown>` to every `--after`" in gated
    assert five.index("is handled the same way (D-6028).") < five.index(ON)


def test_claude_args_stay_mains() -> None:
    assert "effort" not in MAIN_ARGS
    _claude_args_are_mains()
