---
id: T1020-plan-gap
title: T1020: plan gap reported, blocked for a plan fix
kind: blocked
---
T1020's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: runner/hermes_intake.py
T1020 needs git write methods push_task_branch and delete_ready on HermesGit (runner/hermes_intake.py ~95-121) and CliGit (~531-589); the file is owned by T1019/T1021, not T1020. D-7430 (docs/decisions.md:3868) says they come with T1020. grep shows neither method exists in runner/, tests/ or scripts/. Existing Env methods (push_branch, delete_train_ref, delete_wip_ref) cannot build the patch commit or delete with --force-with-lease. Smallest fix: add runner/hermes_intake.py (and possibly tests/test_runner_hermes_intake.py) to T1020's owned paths. Reviewer confirmed.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1020 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T1020 --reason "..."` brings it back with the attempts it has left (D-2859).
