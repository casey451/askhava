# Ask Hava build status

Updated 2026-12-16T06:12:39Z by runner 58123b6de25d (actions).

**Idle since 05:58Z; 890 of 998 done; week 90% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 890 of 998 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 05:58Z (no task in progress)
- **Week:** 90% used, 14.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 05:48Z, 24 min before this update
- **Keeper:** last ran 05:48Z, next wake 11:28Z

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1012 (since 2026-12-16T06:05:13Z, no attempt used; a plan change fixes it): T1012: prompt kit/prompts/T1012.md is missing; run scripts/gen_prompts.py; T1012: branch claude/task/T1012-plan-health is named by its requirements, tests or reads, but neither it nor a dependency owns it and it does not exist yet
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 14 problem(s) on tasks still to run (+100 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1008 | old-name rename tool (harness): a deterministic tool that sw | done | 1 | 80 min | 04:50Z |  |
| T1005 | runner (harness): the pre-session smoke cap rises from 35 to | done | 1 | 39 min | 01:25Z |  |
| T1007 | validate_tasks (harness): T1006 joins the before-accounts li | done | 1 | 42 min | 22:38Z |  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 5 | 49 min | 20:43Z | Reviewer (head 2062749942cc5dc7b32e1dcbf391bf84e4d2e13e) FINDINGS: / 1. app/intake/src/order_dispatch.rs:219-244 ai_answ |
| T1001 | validate_tasks (harness): T1000 joins the before-accounts li | done | 1 | 43 min | 13:13Z |  |
| T632 | privacy and messaging: a send-time reader of her conversatio | done | 1 | 64 min | 11:19Z |  |
| T537 | messaging: the owner-reply email notice (D-6594) | done | 1 | 76 min | 08:55Z |  |
| T685 | businesses, quotes and picks: the monthly missed-cards email | done | 3 | 72 min | 06:20Z | Ally: failure / Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing) /  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 731 · unstarted 5
**Tasks merged (throughput only):** 890 of 992

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 0 | 35 |
| ai | 0 | 28 | 1 | 29 |
| businesses | 0 | 57 | 1 | 58 |
| calls | 0 | 25 | 0 | 25 |
| consent | 0 | 35 | 0 | 35 |
| fees | 0 | 52 | 0 | 52 |
| intake | 0 | 44 | 0 | 44 |
| job-cards | 0 | 24 | 0 | 24 |
| licensing | 0 | 48 | 0 | 48 |
| lifecycle | 0 | 28 | 0 | 28 |
| messaging | 0 | 45 | 0 | 45 |
| ops-recovery | 0 | 53 | 1 | 54 |
| privacy | 0 | 31 | 0 | 31 |
| quiet-hours | 0 | 9 | 0 | 9 |
| quotes-pick | 0 | 56 | 0 | 56 |
| recurring | 0 | 11 | 0 | 11 |
| security | 0 | 53 | 2 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-16T03:20:05Z (week)): week: 180.0M used, 14.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-29T16:48:14Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 18 of 127 done
- stage 7: 0 of 2 done
- stage checkpoint: 5 of 10 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T1008", "at": "2026-12-16T04:50:45Z", "input_tokens": 130, "cache_read_input_tokens": 3542872, "cache_creation_input_tokens": 199350, "output_tokens": 56386}
