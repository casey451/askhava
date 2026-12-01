"""The worker budget per attempt (T887, D-6028, D-6035, D-6101, D-6103): `runner/budget.py`'s caps and transcript
reading, `--renew`'s `budget:` line and its hand-off latch, `--after`'s `over_budget` for a safety hand-in after a
stop, the hold guard, and the session prompt's budget sentences in backup-runner.yml. Fake data only."""

from __future__ import annotations

import json
import re
from datetime import timedelta
from pathlib import Path
from typing import Any

import pytest

from runner import __main__ as entry, budget, cycle, state as st, verify
from runner.github_env import AFTER_SMOKE_PENDING, PREHANDIN_RED, GitHubEnv
from tests.test_runner_live import MODELS, NOW, TASK, claimed_on_origin, repo  # noqa: F401  # reason: `repo` is the fixture
from tests.test_runner_over_budget import attempt, setup
from tests.test_runner_wip import result

WORKFLOW = Path(__file__).resolve().parents[1] / ".github" / "workflows" / "backup-runner.yml"
REVIEWER_RENEW = "cd /repo && python3 -m runner --renew --role reviewer"
M = 1_000_000


def reply(mid: str, tokens: int = 10, command: str | None = None) -> str:
    """One assistant reply line: `tokens` split over input and output, with a Bash call when `command` is given."""
    content: list[dict[str, Any]] = [{"type": "text", "text": "fake work"}]
    if command is not None:
        content.append({"type": "tool_use", "name": "Bash", "input": {"command": command}})
    usage = {"input_tokens": tokens - tokens // 2, "output_tokens": tokens // 2}
    return json.dumps({"message": {"id": mid, "role": "assistant", "usage": usage, "content": content}}) + "\n"


def folder(home: Path) -> Path:
    found = home / ".claude" / "projects" / "-repo" / "sess-1" / "subagents"
    found.mkdir(parents=True, exist_ok=True)
    return found


def write(home: Path, agent: str, text: str, mode: str = "w") -> Path:
    path = folder(home) / f"agent-{agent}.jsonl"
    with path.open(mode, encoding="utf-8") as out:
        out.write(text)
    return path


# ---- caps and verdicts


@pytest.mark.parametrize(("tokens", "turns", "word"), [
    (8 * M - 1, 0, "ok"), (8 * M, 0, "wrap_up"), (12 * M - 1, 0, "wrap_up"), (12 * M, 0, "stop"),
    (0, 79, "ok"), (0, 80, "wrap_up"), (0, 109, "wrap_up"), (0, 110, "stop"),
    (12 * M, 80, "stop"), (8 * M, 110, "stop"), (8 * M - 1, 79, "ok"),
])
def test_default_caps_give_ok_wrap_up_and_stop_at_each_threshold(tokens: int, turns: int, word: str) -> None:
    assert budget.verdict(tokens, turns, {}) == word


def test_a_task_override_raises_the_hard_cap_and_soft_is_two_thirds_never_below_default() -> None:
    assert budget.limits(15 * M, budget.SOFT_TOKENS, budget.HARD_TOKENS) == (10 * M, 15 * M)
    caps = {"attempt_tokens": 15 * M}
    assert [budget.verdict(t, 0, caps) for t in (10 * M - 1, 10 * M, 15 * M - 1, 15 * M)] == ["ok", "wrap_up", "wrap_up", "stop"]
    assert budget.verdict(0, 80, caps) == "wrap_up" and budget.verdict(0, 110, caps) == "stop"  # turns keep their default
    assert budget.limits(150, budget.SOFT_TURNS, budget.HARD_TURNS) == (100, 150)
    assert budget.verdict(0, 110, {"attempt_turns": 150}) == "wrap_up" and budget.verdict(12 * M, 0, {"attempt_turns": 150}) == "stop"
    pins = {n: budget.limits(n, budget.SOFT_TURNS, budget.HARD_TURNS) for n in (110, 111, 120, 121)}
    assert pins == {110: (80, 110), 111: (80, 111), 120: (80, 120), 121: (80, 121)}  # D-6103: never 74


@pytest.mark.parametrize("value", [True, False, 0, -1, -15 * M, 9 * M, 12 * M, "15000000", 15e6, None])
def test_bool_non_positive_below_default_and_non_int_overrides_are_ignored(value: object) -> None:
    assert budget.limits(value, budget.SOFT_TOKENS, budget.HARD_TOKENS) == (8 * M, 12 * M)
    assert budget.verdict(12 * M, 0, {"attempt_tokens": value}) == "stop"


# ---- reading transcripts


def test_reading_counts_as_verify_does_and_skips_transcripts_present_at_the_claim(tmp_path: Path) -> None:
    usage = {"input_tokens": 1, "output_tokens": 2, "cache_read_input_tokens": 30, "cache_creation_input_tokens": 400}
    dup = json.dumps({"message": {"id": "m1", "role": "assistant", "usage": usage}}) + "\n"
    anon = json.dumps({"message": {"usage": {"input_tokens": 5}}}) + "\n"
    write(tmp_path, "w1", dup + dup + anon + "not json\n" + "[1]\n")
    write(tmp_path, "old", reply("o1", 9 * M))
    got = budget.reading(["old"], [], home=tmp_path)
    lines = (folder(tmp_path) / "agent-w1.jsonl").read_text(encoding="utf-8").splitlines()
    assert got.tokens == sum(verify.usage_in_transcript(lines).values()) == 438
    assert got.turns == verify.turns_in_transcript(lines) == 2 and got.workers == ["w1"] and got.reviewers == []


def test_a_reviewer_transcript_is_not_counted_and_prose_quoting_the_command_is(tmp_path: Path) -> None:
    write(tmp_path, "rev", reply("r1", 5 * M) + reply("r2", 5 * M, REVIEWER_RENEW))
    quoted = json.dumps({"message": {"id": "q1", "role": "assistant", "usage": {"input_tokens": 7},
                                     "content": [{"type": "text", "text": f"I will run `{REVIEWER_RENEW}`"}]}}) + "\n"
    user = json.dumps({"message": {"role": "user", "content": [{"type": "tool_use", "name": "Bash",
                                                               "input": {"command": REVIEWER_RENEW}}]}}) + "\n"
    write(tmp_path, "wrk", quoted + user)
    write(tmp_path, "other", reply("x1", 3, "python3 -m runner --renew --note 'role reviewer'"))
    got = budget.reading([], [], home=tmp_path)
    assert got.reviewers == ["rev"] and sorted(got.workers) == ["other", "wrk"] and got.tokens == 10 and got.turns == 2


def test_the_reviewer_marks_are_shell_tokens() -> None:
    assert budget.renews_as_reviewer("python3 -m runner --role=reviewer --renew")
    assert not budget.renews_as_reviewer("python3 -m runner --renew --role worker")
    assert not budget.renews_as_reviewer("python3 -m runner_x --renew --role reviewer")
    assert not budget.renews_as_reviewer("python3 -m runner --after --role reviewer")
    assert not budget.renews_as_reviewer("echo 'unterminated")


@pytest.mark.parametrize("op", [";", "&&", "|", " ;", " &&", " |"])
def test_a_shell_operator_glued_to_the_reviewer_renew_still_marks_a_reviewer(op: str) -> None:
    assert budget.renews_as_reviewer(f"{REVIEWER_RENEW}{op} git rev-parse HEAD")
    assert budget.renews_as_reviewer(f"git status{op} python3 -m runner --renew --role=reviewer{op} true")
    assert not budget.renews_as_reviewer(f"echo 'python3 -m runner --renew --role reviewer{op}' && true")
    assert not budget.renews_as_reviewer(f"python3 -m runner --renew --role worker{op} echo reviewer")


def test_a_reviewer_chaining_its_first_command_is_not_counted(tmp_path: Path) -> None:
    write(tmp_path, "rev", reply("r1", 5 * M, f"{REVIEWER_RENEW}; git rev-parse HEAD"))
    write(tmp_path, "wrk", reply("w1", 3, 'echo "python3 -m runner --renew --role reviewer;"'))
    got = budget.reading([], [], home=tmp_path)
    assert got.reviewers == ["rev"] and got.workers == ["wrk"] and got.tokens == 3


def test_a_short_reviewer_with_one_renew_stays_out_on_later_reads(tmp_path: Path) -> None:
    write(tmp_path, "short", reply("s1", 4, REVIEWER_RENEW))
    first = budget.reading([], [], home=tmp_path)
    assert first.reviewers == ["short"] and first.workers == [] and (first.tokens, first.turns) == (0, 0)
    write(tmp_path, "short", reply("s2", 6))  # whatever the file holds later, the kept id keeps it out
    assert budget.reading([], first.reviewers, home=tmp_path).workers == []
    assert budget.reading([], [], home=tmp_path).workers == ["short"]


def test_an_unfinished_last_line_waits_including_a_cut_utf8_character(tmp_path: Path) -> None:
    whole = reply("u1", 20).replace("fake work", "café work").encode("utf-8")
    path = folder(tmp_path) / "agent-w.jsonl"
    cut = whole.index("é".encode("utf-8")) + 1
    path.write_bytes(reply("u0", 4).encode("utf-8") + whole[:cut])
    assert (budget.reading([], [], home=tmp_path).tokens, budget.reading([], [], home=tmp_path).turns) == (4, 1)
    path.write_bytes(reply("u0", 4).encode("utf-8") + whole)
    assert (budget.reading([], [], home=tmp_path).tokens, budget.reading([], [], home=tmp_path).turns) == (24, 2)


# ---- --renew: the budget line, the hand-off record and the latch


@pytest.fixture()
def hand(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A fake checkout root for the hand-off file and a fake HOME for the transcripts."""
    root, home = tmp_path / "root", tmp_path / "home"
    (root / ".git").mkdir(parents=True)
    home.mkdir()
    monkeypatch.setattr(entry, "ROOT", root)
    monkeypatch.setenv("HOME", str(home))
    return home


def handoff(**extra: Any) -> dict[str, Any]:
    found = {"session": "session-a", "task": "K10", "after_smoke": {"head": "a" * 40}, "prehandin_holds": 1,
             "budget": {"attempt": 1, "before": ["old"]}, **extra}
    (entry.ROOT / entry.HANDOFF).write_text(json.dumps(found), encoding="utf-8")
    return found


def renew(env: GitHubEnv, minutes: int, capsys: pytest.CaptureFixture[str], session: str = "session-a",
          graph: list[dict[str, Any]] | None = None) -> tuple[str, list[str]]:
    later = NOW + timedelta(minutes=minutes)
    cfg = cycle.Config(graph or [TASK], MODELS, [], [], env.outbox_dir, session, lambda: later)
    out = entry.renew(cfg, env)
    return out, [ln for ln in capsys.readouterr().out.splitlines() if ln.startswith("budget:")]


def test_renew_sees_a_transcript_appended_between_two_calls(repo: dict[str, Path], tmp_path: Path, hand: Path,  # noqa: F811
                                                            capsys: pytest.CaptureFixture[str]) -> None:
    env = claimed_on_origin(repo, tmp_path)
    handoff()
    write(hand, "old", reply("o1", 20 * M))
    write(hand, "w1", reply("a1", 100) + '{"message": {"id": "a2", "usa')
    assert renew(env, 5, capsys) == ("renewed", ["budget: ok 100/1"])
    write(hand, "w1", 'ge": {"input_tokens": 50}}}\n', "a")
    assert renew(env, 10, capsys) == ("renewed", ["budget: ok 150/2"])
    kept = entry.read_handoff()
    assert kept["budget"] == {"attempt": 1, "before": ["old"], "reviewers": [], "workers": ["w1"]}
    assert kept["after_smoke"] == {"head": "a" * 40} and kept["prehandin_holds"] == 1 and "budget_stop" not in kept


def test_renew_by_the_reviewer_does_not_count_its_transcript(repo: dict[str, Path], tmp_path: Path, hand: Path,  # noqa: F811
                                                             capsys: pytest.CaptureFixture[str]) -> None:
    env = claimed_on_origin(repo, tmp_path)
    handoff()
    write(hand, "w1", reply("a1", 7 * M))
    write(hand, "rev", reply("r1", 9 * M, REVIEWER_RENEW))
    assert entry.parse_args(["--renew", "--role", "reviewer"]).role == "reviewer"
    assert renew(env, 5, capsys) == ("renewed", ["budget: ok 7000000/1"])
    assert entry.read_handoff()["budget"]["reviewers"] == ["rev"]


def test_role_needs_renew_and_only_reviewer_is_a_role(capsys: pytest.CaptureFixture[str]) -> None:
    for argv in (["--role", "reviewer"], ["--renew", "--role", "worker"]):
        with pytest.raises(SystemExit):
            entry.parse_args(argv)
    assert "--role needs --renew" in capsys.readouterr().err


def test_no_budget_line_for_a_stranger_or_another_sessions_handoff(repo: dict[str, Path], tmp_path: Path, hand: Path,  # noqa: F811
                                                                   capsys: pytest.CaptureFixture[str]) -> None:
    env = claimed_on_origin(repo, tmp_path)
    handoff(session="session-z")
    write(hand, "w1", reply("a1", 13 * M))
    assert renew(env, 5, capsys) == ("renewed", [])
    out, lines = renew(env, 6, capsys, session="nobody")
    assert out.startswith("renew_refused") and lines == []
    assert "budget_stop" not in entry.read_handoff()


def test_a_task_budget_from_the_graph_sets_the_caps(repo: dict[str, Path], tmp_path: Path, hand: Path,  # noqa: F811
                                                    capsys: pytest.CaptureFixture[str]) -> None:
    env = claimed_on_origin(repo, tmp_path)
    handoff()
    write(hand, "w1", reply("a1", 12 * M))
    big = [dict(TASK, budget={"files": 4, "attempt_tokens": 18 * M})]
    assert renew(env, 5, capsys, graph=big) == ("renewed", ["budget: wrap_up 12000000/1"])
    assert renew(env, 6, capsys) == ("renewed", ["budget: stop 12000000/1"])


def test_a_stop_is_latched_and_a_failed_read_never_clears_it(repo: dict[str, Path], tmp_path: Path, hand: Path,  # noqa: F811
                                                             capsys: pytest.CaptureFixture[str]) -> None:
    env = claimed_on_origin(repo, tmp_path)
    handoff()
    path = write(hand, "w1", reply("a1", 6 * M) + reply("a2", 6 * M))
    assert renew(env, 5, capsys) == ("renewed", ["budget: stop 12000000/2"])
    assert entry.read_handoff()["budget_stop"] == {"attempt": 1, "reading": "12000000/2"}
    path.write_text(reply("a1", 6 * M), encoding="utf-8")  # a lower count later still reads stop
    assert renew(env, 6, capsys) == ("renewed", ["budget: stop 6000000/1"])
    (folder(hand) / "agent-broken.jsonl").mkdir()  # an unreadable transcript
    assert renew(env, 7, capsys) == ("renewed", ["budget: stop"])  # the latch wins over a failed read (D-6111)
    assert entry.budget_latched(entry.read_handoff())


def test_a_failed_read_without_a_stop_prints_unknown_and_latches_nothing(repo: dict[str, Path], tmp_path: Path,  # noqa: F811
                                                                         hand: Path, capsys: pytest.CaptureFixture[str]) -> None:
    env = claimed_on_origin(repo, tmp_path)
    handoff()
    (folder(hand) / "agent-broken.jsonl").mkdir()
    assert renew(env, 5, capsys) == ("renewed", ["budget: unknown"])
    assert not entry.budget_latched(entry.read_handoff())


def test_a_claim_starts_a_fresh_budget_record(hand: Path) -> None:
    write(hand, "earlier", reply("e1", 3))

    class _Env:
        last_state = st.claim(st.with_task(st.new_state(), "K10"), "K10", "session-a", NOW)
        dry_run = True
        prepared: dict[str, Any] = {}

        def branch_for(self, tid: str) -> str:
            return "claude/task/K10-practice"

    cfg = cycle.Config([TASK], MODELS, [], [], hand, "session-a", lambda: NOW)
    info = entry.write_handoff(cfg, _Env())  # type: ignore[arg-type]  # reason: a stand-in env with only what the hand-off reads
    assert info["budget"] == {"attempt": 0, "before": ["earlier"]} and "budget_stop" not in info


# ---- --after: the latched stop, its precedence and the hold guard

SAFETY = cycle.SAFETY_HAND_IN
LATCHED = {"budget": {"attempt": 2}, "budget_stop": {"attempt": 2, "reading": "12000001/90"}}


def test_a_latched_stop_turns_the_safety_hand_in_into_over_budget() -> None:
    for log in (SAFETY, f"{SAFETY}; the last pre-hand-in gate before it: red"):
        outcome, kept = entry.budget_outcome("tests_failed", log, LATCHED)
        assert outcome == cycle.OVER_BUDGET and kept.endswith(log) and "12000001/90" in kept
    assert entry.budget_outcome("tests_failed", SAFETY, {}) == ("tests_failed", SAFETY)
    other = {**LATCHED, "budget": {"attempt": 3}}  # a latch of an earlier attempt
    assert entry.budget_outcome("tests_failed", SAFETY, other) == ("tests_failed", SAFETY)
    assert entry.budget_outcome("tests_failed", f"{SAFETY}x", LATCHED) == ("tests_failed", f"{SAFETY}x")
    assert entry.budget_outcome("tests_failed", "worker summary", LATCHED) == ("tests_failed", "worker summary")


def test_usage_limit_and_api_error_keep_precedence_over_a_latched_stop() -> None:
    for outcome, log in (("usage_limit", "session stopped at the plan's usage limit"),
                         ("api_error", "session died of an Anthropic API error: API Error 529"),
                         ("tests_failed", f"{SAFETY.replace('ended', 'died')}; the attempt counts")):
        assert entry.budget_outcome(outcome, log, LATCHED) == (outcome, log)


def test_a_crash_after_a_stop_read_ends_the_attempt_over_budget(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    outcome, log = entry.budget_outcome("tests_failed", SAFETY, LATCHED)
    found = attempt(env, cfg, clock, result(outcome, log, reviewer_evidence=[]), 5)
    assert found["status"] == st.BLOCKED and found["reason"].startswith(cycle.OVER_BUDGET_REASON)
    assert found["attempts"] == 1


def test_findings_past_the_budget_end_over_budget_and_are_kept_as_last_failure(tmp_path: Path) -> None:
    env, cfg, clock = setup(tmp_path)
    findings = "REVIEW-VERDICT: FINDINGS app/t001/x.py:3 off by one"
    found = attempt(env, cfg, clock, result(cycle.OVER_BUDGET, findings), 5)
    assert found["status"] == st.BLOCKED and findings in found["last_failure"]


def test_an_over_budget_hand_in_is_never_held(hand: Path) -> None:
    handoff()
    for log, held in ((f"{AFTER_SMOKE_PENDING} on abc", entry.SMOKE_PENDING), (f"{PREHANDIN_RED}: x failed", entry.PREHANDIN_HELD)):
        assert entry.hold_hand_in(cycle.WorkerResult(cycle.OVER_BUDGET, log=log)) == ""
        assert entry.hold_hand_in(cycle.WorkerResult("tests_failed", log=log)) == held


# ---- the session prompt's sentences

BUDGET_SENTENCE = ('"On `budget: wrap_up`, finish the current step, commit, and start no new scope; on `budget: stop`, '
                   'commit, write the progress note and return at once."')


def steps() -> dict[str, str]:
    """The session prompt's numbered steps by number (`3`, `4c`), each its first line of that number."""
    found: dict[str, str] = {}
    for line in WORKFLOW.read_text(encoding="utf-8").splitlines():
        step = re.match(r"\s*(\d[a-d]?)\. ", line)
        if step:
            found.setdefault(step.group(1), line.strip())
    return found


def test_steps_3_and_4c_tell_every_worker_the_budget_sentence_word_for_word() -> None:
    found = steps()
    assert BUDGET_SENTENCE in found["3"] and BUDGET_SENTENCE in found["4c"]


def test_step_6_acts_on_the_budget_line_and_a_stop_starts_no_further_worker() -> None:
    six = steps()["6"]
    assert "no customer data; act on its `budget:` line as below; ignore the rest.\"" in six
    assert "ignore its result and go on" not in six
    assert "After each worker or fix-round worker returns, run `python3 -m runner --renew --note` yourself" in six
    assert "On `budget: stop`, start no further worker of this task; run step 5 with `--outcome over_budget --log " \
           "<the worker's progress note>`, unless the work was complete and handed in at the cap" in six
    assert "Steps 5a and 5b, and a red hand-in suite, start a fix worker only when the last `--renew` read is not " \
           "`budget: stop` (no read yet counts as not `stop`" in six
    assert "otherwise run step 5 with `--outcome over_budget --log <the held output>` and start no worker" in six


def test_step_4_gives_the_reviewer_its_own_renew_and_ends_findings_past_the_budget_over_budget() -> None:
    four, five = steps()["4"], steps()["5"]
    assert '"Run `python3 -m runner --renew --role reviewer` from the repository root as your first command, before ' \
           'any other;' in four and "ignore the result.\"" in four
    assert "When the last `--renew` read is `budget: stop` and a reviewer ends with `REVIEW-VERDICT: FINDINGS`, start " \
           "no fix round: run step 5 with `--outcome over_budget --log <the findings>`" in four
    assert "`--outcome over_budget --log <the note>` at a budget stop" in five
