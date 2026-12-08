---
id: T533-plan-gap
title: T533: plan gap reported, blocked for a plan fix
kind: blocked
---
T533's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: tests/e2e/j1_full.ts, tests/e2e/j2_full.ts. j2_full.ts:533 PICKED requires the /webhooks/twilio/sms route in captureStage (j2.pay :265), which web-and-email J2 never posts; j1_full.ts:715 webMarker needs private proofState trace (:91-100) only postForm sends, so j1.pay capturePreRelease fails on the web channel. Smallest plan change: j1_full.ts exports its trace or accepts a web marker; j2_full.ts captureStage accepts the keyed-web activity marker. Reviewer confirmed (head d13e1899ac7364da56046cb84d875c929aabbddf). Also unresolved: axe incomplete at 320px on /request, and request sent before SEND after email-updates answer (unconfirmed whether app or spec is wrong).

This attempt's work is kept on `claude/wip/T533-a2` at `d13e1899ac7364da56046cb84d875c929aabbddf`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T533 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T533 --reason "..."` brings it back with the attempts it has left (D-2859).
