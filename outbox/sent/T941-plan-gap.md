---
id: T941-plan-gap
title: T941: plan gap reported, blocked for a plan fix
kind: blocked
---
T941's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: kit/prompts/T941.md. The T941 edit rewrites tests/e2e/j3.ts:323 (`const mark = psql("SELECT clock_timestamp()");`), which kit/prompts/T941.md quotes word for word in its Source lines. So `gen_prompts.py --check` (part of scripts/prehandin.sh) reports `ERROR T941: stale, differs from the template output` once the task's own edit is in; it passes at origin/main. The task cannot regenerate its own protected prompt. Reviewer (opus, head 0ed3954811d789d81390d8a39840f157da4522e2) confirmed the cause. The j3.ts change itself is approved. Fix: plan task regenerates T941's prompt, or the prompt stops quoting that line.; the last pre-hand-in gate before it: pre-hand-in gate red on df93ea3c91fa (bash scripts/prehandin.sh, D-1300):
T938: about 33889 tokens, 17% of the window, goal 575 chars
T939: about 60709 tokens, 31% of the window, goal 800 chars
T940: about 23445 tokens, 12% of the window, goal 769 chars
T941: about 21092 tokens, 11% of the window, goal 718 chars
T920: about 52425 tokens, 27% of the window, goal 738 chars
T921: about 82491 tokens, 42% of the window, goal 2174 chars
T924: about 51547 tokens, 26% of the window, goal 2423 chars
T925: about 64454 tokens, 33% of the window, goal 2351 chars
T926: about 58437 tokens, 30% of the window, goal 2089 chars
T927: about 25935 tokens, 13% of the window, goal 1799 chars
T928: about 33443 tokens, 17% of the window, goal 1338 chars
T929: about 54847 tokens, 28% of the window, goal 2732 chars
T930: about 23143 tokens, 12% of the window, goal 2199 chars
T931: about 37359 tokens, 19% of the window, goal 1987 chars
T932: about 28993 tokens, 15% of the window, goal 2422 chars
T933: about 26421 tokens, 14% of the window, goal 1905 chars
WARN T548: goal 5941 chars, over the 5500 cap (not grown)
WARN T242: g

This attempt's work is kept on `claude/wip/T941-a1` at `0ed3954811d789d81390d8a39840f157da4522e2`; a `--plan-fix` requeue offers it to the next attempt (D-6020).

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T941 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T941 --reason "..."` brings it back with the attempts it has left (D-2859).
