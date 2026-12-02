---
id: T932-plan-gap
title: T932: plan gap reported, blocked for a plan fix
kind: blocked
---
T932's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/core/src/db.rs, app/server/src/inbound_voice.rs
The parent-CallSid advisory lock (app/calls/src/models.rs lock_parent) leaks when a turn future is dropped (request timeout or Twilio hangup); D-6343 Q4/N08 require release on every path or a PLAN GAP. No fix inside T932's owned files: vault read refuses inside a transaction, calls only gets a borrowed PgConnection, a claim row needs a marker table (forbidden). Fix needs an after_release hook running pg_advisory_unlock_all() in app/core/src/db.rs::app_pool, or close_on_drop() in app/server/src/inbound_voice.rs, plus a bounded lock wait (lock_timeout) in models.rs. Reviewer 2 confirmed the plan gap. Also: task is over the 450-line budget (about 574 lines, D-6367); overseer should raise budget.lines.

This attempt's work is kept on `claude/wip/T932-a1` at `a5c8cfb5d531c48d39ddf3aac02ef64e2931e003`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T932 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T932 --reason "..."` brings it back with the attempts it has left (D-2859).
