---
id: T1092-plan-gap
title: T1092: plan gap reported, blocked for a plan fix
kind: blocked
---
T1092's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/intake/src/service/screening.rs, app/intake/src/service.rs
Rule 3 (tree on a power line, check Clear, line sent through the existing sink for text and web chat, consent guard) can only be wired in the Check::Clear arm of screen (screening.rs:123-133, clear_reply at :132) and in the first-message path (service.rs:441-450, Check::Clear => Screened::Clear). Neither file is owned or shared by T1092. A new Check variant would break the exhaustive matches in both; a new Hazard would write emergency_event and start a SAFE hold, which rule 3 forbids. processing.rs is text-only and has no request id, sink or consent guard; timing.rs only runs at the question stage. Reviewer confirmed.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1092 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T1092 --reason "..."` brings it back with the attempts it has left (D-2859).
