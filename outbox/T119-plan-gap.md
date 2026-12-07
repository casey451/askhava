---
id: T119-plan-gap
title: T119: plan gap reported, blocked for a plan fix
kind: blocked
dispatched: 2026-12-07
---
T119's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: app/server/src/inbound_text.rs:675 (paused_emergency is called only from the inbound-text path at :622, :998, :1004; the web-chat path in app/intake/src/web_dispatch.rs never calls it or show_banner, and T119 owns neither file) contradicts docs/spec/messaging.md:28 (TXT-024: critical alert and site banner in the web chat while texting is off or suspended). Evidence: j4_outage.spec.ts --no-deps fails at j4.ts safety() critical-alert count (Expected >0, Received 0) and the WEB-007 banner check; step 4 sparks check hits the same gap. Reviewer (agent ae8be5906593a15e9) CONFIRMED. Smallest fix: a build task makes the web-chat emergency path raise messaging.paused_emergency (critical) and show_banner. Reviewer's other findings on head 501ecd176e: step 5 does not switch texting back on; reconcile check narrowed to this pick; privacy sentinels cover only step-1 homeowners; webserver.ts ASKHAVA_HOMEOWNER_NUMBER effect on other keyed specs unchecked. Not run: j4_keyboard, prehandin.

This attempt's work is kept on `claude/wip/T119-a3` at `501ecd176e85fe6a378bf404d9be8c0c6237a14b`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T119 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T119 --reason "..."` brings it back with the attempts it has left (D-2859).
