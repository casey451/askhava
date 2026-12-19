---
id: T1021-plan-gap
title: T1021: plan gap reported, blocked for a plan fix
kind: blocked
---
T1021's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: docs/reviews/hermes-intake-design.md
Whitespace inside an attribute slips past rule 6e(i) (`# [ignore]`, `#[ ignore]`, `#[cfg (any())]`, `cfg! (test)`). Section 7 line 80 matches exact strings with no whitespace allowance, so code alone cannot fix it without contradicting the doc. Fix needs a section 7 amendment (match 6d/6e against the line with whitespace removed) plus a decisions entry; the design doc is read-only for T1021 (kit/prompts/T1021.md:40-42). Reviewer confirmed (kit/prompts/T1021.md:35-45,86; docs/reviews/hermes-intake-design.md:77,80).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1021 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T1021 --reason "..."` brings it back with the attempts it has left (D-2859).
