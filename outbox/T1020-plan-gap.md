---
id: T1020-plan-gap
title: T1020: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-20
---
T1020's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: tests/test_runner_hermes_intake.py:175 owned by T1019/T1021, not T1020, asserts hermes_switch(kit/runner.json) is False. T1020 Goal item (4) sets kit/runner.json hermes_intake to true and requires existing runner tests to pass unchanged; both cannot hold. Reviewer confirmed (kit/prompts/T1020.md:9, kit/runner.json:161, tests/test_runner_hermes_intake.py:174-175; D-7458 says that test stays unowned and unchanged). Smallest fix: give T1020 ownership of tests/test_runner_hermes_intake.py only to change line 175 to is True and rename the test. Worker also noted: cycle.Config cannot gain hermes_intake/hermes_git fields (with_hermes in runner/__main__.py passes them as extra keywords; use getattr in cycle.py); HermesGit has no way to read the batch row or patch text for handoff_prompt; kit/state_schema.json may need to admit new entry fields (T1020 does not own it).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1020 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T1020 --reason "..."` brings it back with the attempts it has left (D-2859).
