---
id: T809-plan-gap
title: T809: plan gap reported, blocked for a plan fix
kind: blocked
---
T809's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/e2e/web_chat.spec.ts. Line 122 asserts spanish < english (test TD-CON-10 TD-WEB-01 CON-025 WEB-006 WEB-014 AI-026, owner T594), so the reorder T809 asks for fails it. Smallest plan change: give T809 that file and change only that check to english < spanish < adult (title: English consent text, Spanish draft, ...), logged under D-7035. Reviewer confirmed: tests/e2e/web_chat.spec.ts:117-122, app/site/templates/request.html:48 and :52; T809 owns only request.html in kit/tasks.json.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T809 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T809 --reason "..."` brings it back with the attempts it has left (D-2859).
