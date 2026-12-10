---
id: T818-plan-gap
title: T818: plan gap reported, blocked for a plan fix
kind: blocked
---
T818's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/portals/src/business_portal.rs:405, tests/integration/tests/no_business_calls.rs:219 outside T818 ownership. The portal copy "calling on an {name}" lives in app/portals/src/business_portal.rs:405 (not the owned app/server/src/business_portal.rs, which has no such text) and is pinned by tests/integration/tests/no_business_calls.rs:219. Smallest plan change: replace app/server/src/business_portal.rs with app/portals/src/business_portal.rs and add tests/integration/tests/no_business_calls.rs to T818 scope (5 owned files; raise size budget). Reviewer confirmed with grep -rn 'calling on an' app tests docs/spec.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T818 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T818 --reason "..."` brings it back with the attempts it has left (D-2859).
